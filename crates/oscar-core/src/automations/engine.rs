//! Runs automations: on their schedule, on a change, or when the owner says "run now".
//! One run per automation at a time; hard limits; retries with backoff; paused after
//! repeated failures; every tool call tagged with the automation and run.
use super::{schedule, Automation, Missed, Notify, Save, Trigger};
use crate::{
    event::Event,
    providers::pool,
    runtime::Runtime,
    store::Finish,
    turn::unattended::{Limit, Spend},
};
use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration as Span, SecondsFormat, Utc};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

/// Consecutive failed runs before an automation pauses itself.
pub const PAUSE_AFTER: i64 = 3;
/// Attempts per run when a provider fails (not when a limit or the owner stops it).
const ATTEMPTS: u32 = 3;
/// A run this late is still run as scheduled, not treated as missed.
const GRACE_MINUTES: i64 = 5;

tokio::task_local! {
    static RUN: Tag;
}

/// The automation a piece of work belongs to, visible to the permission gate and the audit log.
#[derive(Clone, Debug)]
pub struct Tag {
    pub automation: i64,
    pub run: i64,
    pub name: String,
    /// Grants confirmed on the automation, plus any the owner gives during this run.
    pub grants: Arc<Mutex<Vec<String>>>,
    /// Time spent waiting for the owner, which the run's time limit doesn't count.
    pub held: Arc<Mutex<Held>>,
    /// A call that changes something was let through: a retry would repeat it.
    pub changed: Arc<std::sync::atomic::AtomicBool>,
}
#[derive(Debug, Default)]
pub struct Held {
    since: Option<Instant>,
    total: Duration,
}
impl Held {
    /// Time held so far, and whether it is still waiting.
    fn now(&self) -> (Duration, bool) {
        let open = self.since.map(|s| s.elapsed()).unwrap_or_default();
        (self.total + open, self.since.is_some())
    }
}
impl Tag {
    pub fn granted(&self, scope: &str, group: &str) -> bool {
        let g = self.grants.lock().unwrap();
        g.iter().any(|x| x == scope || x == group)
    }
    pub fn origin(&self) -> String {
        format!("automation:{}:{}", self.automation, self.run)
    }
}
/// A watch's check: tagged with the automation and run 0, with no grants, so the gate
/// treats it as unattended and the audit log says which automation it was.
pub(crate) async fn checking<F: std::future::Future>(a: &Automation, f: F) -> F::Output {
    let tag = Tag {
        automation: a.id,
        run: 0,
        name: a.draft.name.clone(),
        grants: Default::default(),
        held: Default::default(),
        changed: Default::default(),
    };
    RUN.scope(tag, f).await
}
/// The run this task is part of, if it is one.
pub fn current() -> Option<Tag> {
    RUN.try_with(|t| t.clone()).ok()
}

pub struct Automations {
    /// automation id → (run id, its stop token).
    running: Mutex<HashMap<i64, (i64, CancellationToken)>>,
    /// Seconds added to the real clock: the simulated sleep/wake test jumps it forward.
    offset: AtomicI64,
    /// How long an unattended run waits for the owner's approval.
    pub approval_wait: Mutex<Duration>,
    /// First retry delay; doubles each time.
    pub retry_base: Mutex<Duration>,
    pub(crate) watches: Mutex<HashMap<i64, super::watch::Watch>>,
    /// automation id → when its last run ended, so a folder watch can ignore its own writes.
    ended: Mutex<HashMap<i64, std::time::Instant>>,
    /// The automation clock and a monotonic instant at the last tick, to notice the wall
    /// clock moving backwards (a manual change or a time sync).
    last_tick: Mutex<Option<(DateTime<Utc>, std::time::Instant)>>,
}
impl Automations {
    /// automation id → its run in progress.
    pub fn running_now(&self) -> HashMap<i64, i64> {
        self.running
            .lock()
            .unwrap()
            .iter()
            .map(|(a, (r, _))| (*a, *r))
            .collect()
    }
    /// True while the automation runs and for `after` once its run ended: file changes then
    /// are most likely its own.
    pub(crate) fn busy(&self, id: i64, after: Duration) -> bool {
        self.running.lock().unwrap().contains_key(&id)
            || self
                .ended
                .lock()
                .unwrap()
                .get(&id)
                .is_some_and(|at| at.elapsed() < after)
    }
}
impl Default for Automations {
    fn default() -> Self {
        Automations {
            running: Default::default(),
            offset: AtomicI64::new(0),
            approval_wait: Mutex::new(Duration::from_secs(30 * 60)),
            retry_base: Mutex::new(Duration::from_secs(30)),
            watches: Default::default(),
            ended: Default::default(),
            last_tick: Default::default(),
        }
    }
}

fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

impl Runtime {
    /// The automation clock: real time, plus any simulated jump.
    pub fn now(&self) -> DateTime<Utc> {
        Utc::now() + Span::seconds(self.automations.offset.load(Ordering::SeqCst))
    }
    /// Moves the automation clock forward, as if the PC had slept. For tests.
    pub fn jump_clock(&self, seconds: i64) {
        self.automations.offset.fetch_add(seconds, Ordering::SeqCst);
    }

    /// At startup: runs left open by a crash are closed, and watches start.
    pub async fn start_automations(&self) -> Result<()> {
        let now = stamp(self.now());
        self.db(move |s| s.close_interrupted_runs(&now)).await?;
        self.realign_schedules().await?;
        for a in self.read(|s| s.automations()).await? {
            if a.state == "active" {
                self.watch(&a);
            }
        }
        Ok(())
    }

    /// Starts whatever is due. Called every couple of seconds while OSCAR runs.
    pub async fn automation_tick(&self) -> Result<()> {
        let now = self.now();
        let went_back = {
            let mut last = self.automations.last_tick.lock().unwrap();
            let back = last.is_some_and(|(wall, mono)| {
                let expected = wall + Span::from_std(mono.elapsed()).unwrap_or_default();
                now < expected - Span::seconds(30)
            });
            *last = Some((now, std::time::Instant::now()));
            back
        };
        if went_back {
            self.realign_schedules().await?;
        }
        let due = {
            let at = stamp(now);
            self.read(move |s| s.due_automations(&at)).await?
        };
        for (id, when) in due {
            let a = self.read(move |s| s.automation(id)).await?;
            let due_at = DateTime::parse_from_rfc3339(&when)?.with_timezone(&Utc);
            let late = schedule::missed(due_at, now, Span::minutes(GRACE_MINUTES));
            // The next time is counted from now, so a long absence never replays a backlog.
            let zone = schedule::zone(&a.draft.zone)?;
            let next = schedule::next(&a.draft.trigger, zone, now)?.map(stamp);
            self.db(move |s| s.set_next_run(id, next.as_deref()))
                .await?;
            if late && a.draft.missed == Missed::Skip {
                let (at, said) = (
                    stamp(now),
                    format!("Missed at {when} while OSCAR wasn't running; skipped as set."),
                );
                self.db(move |s| {
                    let run = s.start_run(id, &at, "missed", "missed")?;
                    s.finish_run(
                        run,
                        &at,
                        &Finish {
                            status: "missed".into(),
                            error: said,
                            ..Default::default()
                        },
                    )
                })
                .await?;
                continue;
            }
            let cause = if late { "missed" } else { "schedule" };
            if let Trigger::Poll { .. } = a.draft.trigger {
                self.spawn_poll(a, cause);
            } else {
                self.spawn_run(id, cause, None);
            }
        }
        Ok(())
    }

    /// After the clock moved back, stored next runs lie too far ahead. A stored time later
    /// than the trigger's next time from now can only mean that, so it is recomputed.
    pub async fn realign_schedules(&self) -> Result<()> {
        let now = self.now();
        for a in self.read(|s| s.automations()).await? {
            let Some(stored) = a.next_run.as_deref() else {
                continue;
            };
            let Ok(stored) = DateTime::parse_from_rfc3339(stored) else {
                continue;
            };
            let zone = schedule::zone(&a.draft.zone)?;
            let Some(fresh) = schedule::next(&a.draft.trigger, zone, now)? else {
                continue;
            };
            if stored.with_timezone(&Utc) > fresh {
                let (id, next) = (a.id, stamp(fresh));
                self.db(move |s| s.set_next_run(id, Some(&next))).await?;
            }
        }
        Ok(())
    }

    pub(crate) fn spawn_run(&self, id: i64, cause: &'static str, note: Option<String>) {
        let Some(me) = self.me.upgrade() else { return };
        tokio::spawn(async move {
            let _ = me.run_automation(id, cause, note).await;
        });
    }

    /// Runs one automation now and returns the run's id once it has finished.
    pub async fn run_automation(&self, id: i64, cause: &str, note: Option<String>) -> Result<i64> {
        let a = self.read(move |s| s.automation(id)).await?;
        let started_at = self.now();
        let at = stamp(started_at);
        let cause_owned = cause.to_owned();
        let cancel = CancellationToken::new();
        let skip = |why: String| {
            let (at, cause) = (at.clone(), cause_owned.clone());
            move |s: &crate::store::Store| {
                let run = s.start_run(id, &at, "skipped", &cause)?;
                s.finish_run(
                    run,
                    &at,
                    &Finish {
                        status: "skipped".into(),
                        error: why,
                        ..Default::default()
                    },
                )?;
                Ok(run)
            }
        };
        if let Some(why) = self.held_back(&a).await {
            return self.db(skip(why)).await;
        }
        let run = {
            let mut running = self.automations.running.lock().unwrap();
            if running.contains_key(&id) {
                drop(running);
                let why = "Skipped: the previous run was still going.".to_owned();
                let (at2, c2) = (at.clone(), cause_owned.clone());
                let s = self.store.clone();
                let s = s.lock().unwrap();
                let run = s.start_run(id, &at2, "skipped", &c2)?;
                s.finish_run(
                    run,
                    &at2,
                    &Finish {
                        status: "skipped".into(),
                        error: why,
                        ..Default::default()
                    },
                )?;
                return Ok(run);
            }
            let s = self.store.lock().unwrap();
            let run = s.start_run(id, &at, "running", cause)?;
            running.insert(id, (run, cancel.clone()));
            run
        };
        self.emit(Event::AutomationRun {
            automation: id,
            run,
            status: "running".into(),
        });
        let tag = Tag {
            automation: id,
            run,
            name: a.draft.name.clone(),
            grants: Arc::new(Mutex::new(a.draft.grants.clone())),
            held: Default::default(),
            changed: Default::default(),
        };
        let clock = Instant::now();
        let mut spend = Spend::default();
        let outcome = RUN
            .scope(
                tag,
                self.attempts(&a, run, note.as_deref(), &cancel, &mut spend),
            )
            .await;
        self.automations.running.lock().unwrap().remove(&id);
        self.automations
            .ended
            .lock()
            .unwrap()
            .insert(id, std::time::Instant::now());
        let (status, output, error) = match outcome {
            Ok(text) => ("done", text, String::new()),
            // A time limit cancels too, so a limit is checked before a stop.
            Err(e) if e.downcast_ref::<Limit>().is_some() => {
                ("limit", String::new(), e.to_string())
            }
            Err(_) if cancel.is_cancelled() => (
                "stopped",
                String::new(),
                "Stopped before it finished.".to_owned(),
            ),
            Err(e) => ("failed", String::new(), e.to_string()),
        };
        let finish = Finish {
            status: status.into(),
            output: output.clone(),
            error: error.clone(),
            ms: clock.elapsed().as_millis() as i64,
            tokens: spend.tokens,
            requests: spend.requests,
            cost: spend.cost,
            model: spend.model.clone(),
        };
        let (end, steps) = (stamp(self.now()), spend.steps.clone());
        let failed = matches!(status, "failed" | "limit");
        let failures = self
            .db(move |s| {
                s.finish_run(run, &end, &finish)?;
                if status == "stopped" {
                    return s.count_failure(id, false).map(|_| 0);
                }
                s.count_failure(id, failed)
            })
            .await?;
        if failures >= PAUSE_AFTER {
            let reason = format!("Paused after {failures} failed runs in a row. Last: {error}");
            let r = reason.clone();
            self.db(move |s| s.set_automation_state(id, "paused", &r))
                .await?;
            self.unwatch(id);
            self.notify(&a, run, "Automation paused", &reason, true);
        }
        // The run shows in the conversation as something OSCAR did on its own.
        let body = item(status, &output, &error, &steps);
        let origin = format!("automation:{id}:{run}");
        let message = self
            .db(move |s| {
                let m = s.add_initiated(&body, &origin)?;
                s.set_run_message(run, m)?;
                s.message(m)
            })
            .await?;
        self.emit(Event::Initiated { message });
        self.emit(Event::AutomationRun {
            automation: id,
            run,
            status: status.into(),
        });
        let summary = match status {
            "done" => crate::text::truncate(&output, 180),
            _ => error.clone(),
        };
        self.notify(&a, run, &a.draft.name, &summary, status != "done");
        Ok(run)
    }

    /// Why a run can't start now: its daily limit, or a low free pool. Shared by runs and
    /// by watch checks, which test it before fetching anything.
    pub(crate) async fn held_back(&self, a: &Automation) -> Option<String> {
        let id = a.id;
        let since = stamp(self.now() - Span::days(1));
        let today = self
            .read(move |s| s.runs_since(id, &since))
            .await
            .unwrap_or(0);
        if today >= i64::from(a.draft.budget.runs_per_day) {
            return Some(format!(
                "Skipped: it already ran {today} times in the last day, its limit."
            ));
        }
        self.usage_guard(a).await
    }

    /// A watch whose check failed: a failed run with no model call, and the same pausing.
    pub(crate) async fn failed_check(
        &self,
        a: &Automation,
        cause: &str,
        error: &str,
    ) -> Result<()> {
        let (id, at, cause, error) = (a.id, stamp(self.now()), cause.to_owned(), error.to_owned());
        let e = error.clone();
        let (run, failures) = self
            .db(move |s| {
                let run = s.start_run(id, &at, "failed", &cause)?;
                s.finish_run(
                    run,
                    &at,
                    &Finish {
                        status: "failed".into(),
                        error: e,
                        ..Default::default()
                    },
                )?;
                Ok((run, s.count_failure(id, true)?))
            })
            .await?;
        self.emit(Event::AutomationRun {
            automation: id,
            run,
            status: "failed".into(),
        });
        if failures >= PAUSE_AFTER {
            let reason = format!("Paused after {failures} failed checks in a row. Last: {error}");
            let r = reason.clone();
            self.db(move |s| s.set_automation_state(id, "paused", &r))
                .await?;
            self.unwatch(id);
            self.notify(a, run, "Automation paused", &reason, true);
        } else {
            self.notify(a, run, &a.draft.name, &error, true);
        }
        Ok(())
    }

    /// Retries what a provider failed, with backoff. Limits, stops and refusals are final.
    async fn attempts(
        &self,
        a: &Automation,
        run: i64,
        note: Option<&str>,
        cancel: &CancellationToken,
        spend: &mut Spend,
    ) -> Result<String> {
        if let Trigger::Reminder { .. } = a.draft.trigger {
            let text = a.draft.instructions.trim();
            return Ok(if text.is_empty() {
                a.draft.name.clone()
            } else {
                text.to_owned()
            });
        }
        let limit = Duration::from_secs(u64::from(a.draft.budget.seconds));
        let start = Instant::now();
        let tag = current();
        // The limit counts working time: a wait for the owner's answer doesn't use it up.
        let deadline = || {
            let held = tag
                .as_ref()
                .map(|t| t.held.lock().unwrap().now())
                .unwrap_or_default();
            (start + limit + held.0, held.1)
        };
        let expired = async {
            loop {
                let (at, waiting) = deadline();
                if !waiting && Instant::now() >= at {
                    return;
                }
                let nap = at.saturating_duration_since(Instant::now());
                tokio::time::sleep(if waiting {
                    Duration::from_millis(500)
                } else {
                    nap.max(Duration::from_millis(50))
                })
                .await;
            }
        };
        tokio::pin!(expired);
        let mut wait = *self.automations.retry_base.lock().unwrap();
        let mut last = anyhow!("No attempt was made.");
        for attempt in 0..ATTEMPTS {
            let result = tokio::select! {
                r = self.unattended(a, run, note, cancel, spend) => r,
                _ = &mut expired => {
                    cancel.cancel();
                    return Err(Limit(format!("Stopped at its time limit of {} seconds.", limit.as_secs())).into());
                }
            };
            match result {
                Ok(text) => return Ok(text),
                Err(e) if cancel.is_cancelled() || e.downcast_ref::<Limit>().is_some() => {
                    return Err(e)
                }
                Err(e) => last = e,
            }
            // Once something was changed, trying again would change it twice.
            let changed = tag
                .as_ref()
                .is_some_and(|t| t.changed.load(Ordering::SeqCst));
            if changed || attempt + 1 == ATTEMPTS || Instant::now() + wait > deadline().0 {
                break;
            }
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = cancel.cancelled() => return Err(anyhow!("Stopped")),
            }
            wait *= 2;
        }
        Err(last)
    }

    fn notify(&self, a: &Automation, run: i64, title: &str, body: &str, problem: bool) {
        let tell = match a.draft.notify {
            Notify::Always => true,
            Notify::Problems => problem,
            Notify::Never => false,
        };
        if tell {
            self.emit(Event::Notify {
                title: title.into(),
                body: body.into(),
                automation: a.id,
                run,
            });
        }
    }

    /// A run waiting on the owner says so, and tells them even if OSCAR is in the background.
    pub(crate) async fn waiting_for_owner(&self, tag: &Tag, tool: &str, waiting: bool) {
        {
            let mut held = tag.held.lock().unwrap();
            if waiting {
                held.since = Some(Instant::now());
            } else if let Some(since) = held.since.take() {
                held.total += since.elapsed();
            }
        }
        let (run, status) = (tag.run, if waiting { "waiting" } else { "running" });
        let _ = self.db(move |s| s.set_run_status(run, status)).await;
        self.emit(Event::AutomationRun {
            automation: tag.automation,
            run,
            status: status.into(),
        });
        if waiting {
            self.emit(Event::Notify {
                title: format!("{} needs your OK", tag.name),
                body: format!("It wants to use {tool}. Open OSCAR to allow or deny it."),
                automation: tag.automation,
                run,
            });
        }
    }
    /// The owner said "always" during an unattended run: it becomes a grant on that automation.
    pub(crate) async fn grant(&self, tag: &Tag, scope: &str) -> Result<()> {
        tag.grants.lock().unwrap().push(scope.to_owned());
        let (id, scope) = (tag.automation, scope.to_owned());
        self.db(move |s| {
            let mut a = s.automation(id)?;
            if !a.draft.grants.contains(&scope) {
                a.draft.grants.push(scope);
            }
            s.db.execute(
                "UPDATE automations SET draft=? WHERE id=?",
                rusqlite::params![serde_json::to_string(&a.draft)?, id],
            )?;
            Ok(())
        })
        .await
    }

    // ---- What the surfaces call ----

    pub async fn save_automation(&self, save: Save) -> Result<Value> {
        super::check(&save.draft)?;
        let zone = schedule::zone(&save.draft.zone)?;
        let next = schedule::next(&save.draft.trigger, zone, self.now())?.map(stamp);
        if matches!(save.draft.trigger, Trigger::Reminder { .. }) && next.is_none() {
            return Err(anyhow!("That time has already passed."));
        }
        if let Trigger::Poll {
            source: super::PollSource::Tool { tool, .. },
            ..
        } = &save.draft.trigger
        {
            match self.mcp_tool_risk(tool).await {
                Some(crate::permission::Risk::Read) => {}
                Some(_) => {
                    return Err(anyhow!(
                        "Only a tool that reads can be watched; {tool} may change things."
                    ))
                }
                None => return Err(anyhow!("There is no tool called {tool} right now.")),
            }
        }
        let draft = save.draft.clone();
        let id = match save.id {
            Some(id) => {
                self.db(move |s| s.update_automation(id, &draft, next.as_deref()))
                    .await?;
                id
            }
            None => {
                self.db(move |s| s.add_automation(&draft, next.as_deref()))
                    .await?
            }
        };
        self.unwatch(id);
        let a = self.read(move |s| s.automation(id)).await?;
        if a.state == "active" {
            self.watch(&a);
        }
        Ok(json!(a))
    }
    pub async fn set_paused(&self, id: i64, paused: bool) -> Result<Value> {
        let a = self.read(move |s| s.automation(id)).await?;
        let zone = schedule::zone(&a.draft.zone)?;
        let next = schedule::next(&a.draft.trigger, zone, self.now())?.map(stamp);
        self.db(move |s| {
            if paused {
                s.set_automation_state(id, "paused", "Paused by you.")
            } else {
                s.count_failure(id, false)?;
                s.set_next_run(id, next.as_deref())?;
                s.set_automation_state(id, "active", "")
            }
        })
        .await?;
        let a = self.read(move |s| s.automation(id)).await?;
        if paused {
            self.unwatch(id);
        } else {
            self.watch(&a);
        }
        Ok(json!(a))
    }
    pub async fn delete_automation(&self, id: i64) -> Result<Value> {
        self.stop_run(id);
        self.unwatch(id);
        self.db(move |s| s.delete_automation(id)).await?;
        Ok(json!({"deleted": id}))
    }
    /// Stops an automation's current run, if it has one.
    pub fn stop_run(&self, id: i64) -> bool {
        match self.automations.running.lock().unwrap().get(&id) {
            Some((_, cancel)) => {
                cancel.cancel();
                true
            }
            None => false,
        }
    }
    /// Whether closing the window should keep OSCAR in the tray.
    pub fn has_active_automations(&self) -> bool {
        self.reader_store()
            .lock()
            .unwrap()
            .number("SELECT count(*) FROM automations WHERE state='active'", [])
            .unwrap_or(0)
            > 0
    }
    pub fn running_run(&self, id: i64) -> Option<i64> {
        self.automations
            .running
            .lock()
            .unwrap()
            .get(&id)
            .map(|(r, _)| *r)
    }

    /// Before a run: is the free pool too low to spend on unattended work? (Usage v2.)
    /// Only measured figures count: with none, the automation's own budget is the limit.
    /// Low: the run waits (told once a day). Nearly gone: the automation pauses and says so.
    async fn usage_guard(&self, a: &Automation) -> Option<String> {
        if matches!(a.draft.trigger, super::Trigger::Reminder { .. }) {
            return None; // a reminder makes no model call
        }
        // Judge only the models this run may use; see `pool::share_for`.
        let platform = self.platform.clone();
        let settings = self.settings().await.ok()?;
        let settings_keep = settings.limits.keep_for_chat;
        let d = a.draft.clone();
        let (left, limit) = tokio::task::spawn_blocking(move || {
            let model = if d.model.is_empty() {
                &settings.model
            } else {
                &d.model
            };
            let (targets, _) = platform
                .targets(model, &d.instructions, false, false, None)
                .ok()?;
            let models: Vec<String> = targets
                .iter()
                .filter(|t| d.budget.cost > 0. || t.spec.free)
                .map(|t| t.spec.id.clone())
                .collect();
            pool::share_for(&platform.pool().ok()?, &models)
        })
        .await
        .ok()??;
        let fraction = left as f64 / limit as f64;
        let figures = format!("{left} of {limit} requests left, measured");
        let id = a.id;
        if fraction <= pool::PAUSE_AT {
            let why = format!("Paused: the free pool is nearly used up ({figures}). Resume it when there is room.");
            let reason = why.clone();
            let _ = self
                .db(move |s| s.set_automation_state(id, "paused", &reason))
                .await;
            self.unwatch(id);
            self.emit(Event::Notify {
                title: format!("{} paused", a.draft.name),
                body: why.clone(),
                automation: id,
                run: 0,
            });
            return Some(why);
        }
        let keep = settings_keep as f64 / 100.;
        if fraction < keep {
            let why =
                format!("Deferred: the free pool is low ({figures}), so chat keeps the rest.");
            let since = stamp(self.now() - Span::days(1));
            let told = self
                .read(move |s| {
                    s.number(
                        "SELECT count(*) FROM automation_runs WHERE automation=? AND started>=? AND error LIKE 'Deferred:%'",
                        rusqlite::params![id, since],
                    )
                })
                .await
                .unwrap_or(1);
            if told == 0 {
                self.notify(a, 0, &format!("{} is waiting", a.draft.name), &why, true);
            }
            return Some(why);
        }
        None
    }
}

/// The conversation item for a finished run: short, with what it did.
fn item(status: &str, output: &str, error: &str, steps: &[String]) -> String {
    let mut text = match status {
        "done" => output.trim().to_owned(),
        "failed" => format!("This run failed: {error}"),
        _ => error.to_owned(),
    };
    if !steps.is_empty() {
        text.push_str(&format!("\n\nSteps: {}", steps.join(" · ")));
    }
    text
}
