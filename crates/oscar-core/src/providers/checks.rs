//! Live checks of keys and models, free inference only. Results are stored with the time
//! they were taken, so the owner sees what is verified and nothing is re-checked needlessly.
use super::{
    adapters::{self, rate_limited},
    tools::{object, supports_tools, ToolSpec},
    Kind, Platform, Protocol, Target,
};
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// A check younger than this is not repeated unless the owner asks.
const FRESH_FOR: i64 = 7 * 86_400;
/// Most models checked per provider in one run.
const MODELS_PER_PROVIDER: usize = 40;
/// Bumped when listings carry something new to read (2: thinking levels), so each is fetched again once.
const LEVELS_LISTED: &str = "2";
/// Pause between requests, well under free per-minute limits.
const PAUSE: Duration = Duration::from_millis(2_500);
const SQUARE: &[u8] = include_bytes!("../../../../tests/attachments/square.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Works,
    /// Busy for now: a per-minute limit or a provider saying it is overloaded.
    RateLimited,
    AuthFailed,
    /// Refused the request for a reason none of the others name.
    Unsupported,
    /// The provider wanted payment, or the model needs a paid plan. Nothing further is tried.
    Billing,
    /// OpenRouter's privacy setting leaves no host for this model.
    PolicyBlocked,
    /// The provider no longer serves it, or no longer for free.
    Gone,
    /// The host behind the provider failed: try later.
    ProviderDown,
    /// Answers only when given tools.
    ToolOnly,
    /// A plan's allowance is used up until it resets.
    QuotaUsed,
    Failed,
}
impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Works => "works",
            Self::RateLimited => "rate-limited",
            Self::AuthFailed => "auth-failed",
            Self::Unsupported => "unsupported",
            Self::Billing => "billing",
            Self::PolicyBlocked => "policy-blocked",
            Self::Gone => "gone",
            Self::ProviderDown => "provider-down",
            Self::ToolOnly => "tool-only",
            Self::QuotaUsed => "quota-used",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub probe: String,
    pub status: String,
    pub detail: String,
    pub checked: i64,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub keys: Vec<Value>,
    pub models: Vec<Value>,
    pub skipped_fresh: usize,
    pub stopped: Vec<String>,
}

/// Runs its closure when dropped, however the scope ends.
struct Release<F: FnMut()>(F);
impl<F: FnMut()> Drop for Release<F> {
    fn drop(&mut self) {
        (self.0)()
    }
}

pub fn classify(error: &anyhow::Error) -> Status {
    if rate_limited(error).is_some() {
        return Status::RateLimited;
    }
    classify_text(&error.to_string())
}

/// What an error's words say happened. Order matters: the specific reasons come before the
/// HTTP codes that carry them.
pub fn classify_text(text: &str) -> Status {
    let text = text.to_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| text.contains(w));
    // Z.ai's own codes, in the body of an HTTP 429 (docs.z.ai/api-reference/api-code).
    let zai = |codes: &[&str]| codes.iter().any(|c| text.contains(&format!("code {c}")) || text.contains(&format!("\"code\":\"{c}\"")) || text.contains(&format!("\"code\":{c}")));
    if any(&["data policy", "privacy setting"]) {
        Status::PolicyBlocked
    } else if zai(&["1113", "1311"]) {
        Status::Billing
    } else if zai(&["1308", "1310"]) || any(&["quota used up", "usage limit reached"]) {
        Status::QuotaUsed
    } else if zai(&["1302", "1303", "1305"]) || any(&["overloaded", "too many requests"]) {
        Status::RateLimited
    } else if any(&["no longer available", "no provider serves", "unavailable for free", "is not a valid model", "model not found", "model does not exist", "no endpoints found"]) {
        Status::Gone
    } else if any(&["non-empty 'tools'", "non-empty \"tools\"", "tools array"]) {
        Status::ToolOnly
    } else if any(&["http 402", "billing", "payment", "insufficient", "credit", "balance", "free plan", "paid plan"]) {
        // Credits or a plan: this model costs money here. A relay that never bills a free key
        // only marks the model; the run goes on.
        Status::Billing
    } else if any(&["not allowed", "model agreement", "does not have access", "access to model", "access to this model", "model access", "no access"]) {
        // The key works; this model is closed to the account (Cloudflare answers these with 403).
        Status::Unsupported
    } else if any(&["http 401", "http 403", "check this credential"]) {
        Status::AuthFailed
    } else if any(&["provider returned error", "http 500", "http 502", "http 503", "http 504", "http 529", "could not be reached", "dropped the stream", "before a word"]) {
        Status::ProviderDown
    } else if any(&["http 404", "not found"]) {
        Status::Gone
    } else if any(&["http 400", "http 422", "not support", "invalid model"]) {
        Status::Unsupported
    } else {
        Status::Failed
    }
}

impl Platform {
    pub fn checks(&self, model: &str) -> Result<Vec<Check>> {
        self.store().rows(
            "SELECT probe,status,detail,checked FROM model_checks WHERE model=? ORDER BY probe",
            [model],
            |r| {
                Ok(Check {
                    probe: r.get(0)?,
                    status: r.get(1)?,
                    detail: r.get(2)?,
                    checked: r.get(3)?,
                })
            },
        )
    }
    /// True when the model answered its last chat check.
    pub fn verified(&self, model: &str) -> bool {
        self.store()
            .exists(
                "SELECT 1 FROM model_checks WHERE model=? AND probe='chat' AND status='works'",
                [model],
            )
            .unwrap_or(false)
    }
    /// Providers with at least one model that answered its chat check.
    pub fn proven_providers(&self) -> std::collections::HashSet<String> {
        self.store()
            .rows("SELECT DISTINCT model FROM model_checks WHERE probe='chat' AND status='works'", [], |r| r.get::<_, String>(0))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|m| m.split_once("::").map(|(p, _)| p.to_owned()))
            .collect()
    }
    /// True when this provider's model list is more than a day old (or was never fetched).
    pub fn listing_stale(&self, provider: &str) -> bool {
        !self
            .store()
            .exists("SELECT 1 FROM cloud_models WHERE provider=? AND updated > datetime('now','-1 day')", [provider])
            .unwrap_or(false)
    }
    /// Keeps Auto current with whatever providers have keys: refreshes stale model lists,
    /// then checks new or stale models (free inference only, paced). One run per scope at a
    /// time: a key saved during the full run still gets its own provider's run at once.
    pub async fn refresh(&self, only: Option<&str>, relist: bool, cancel: &CancellationToken, progress: impl Fn(&str)) -> Result<()> {
        static RUNNING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        let scope = only.unwrap_or("*").to_owned();
        {
            let mut running = RUNNING.lock().unwrap();
            if running.contains(&scope) {
                return Ok(());
            }
            running.push(scope.clone());
        }
        // Thinking levels now come from each listing: every list is fetched again once (a free
        // request per provider), so levels show without the owner refreshing anything. Marked
        // per provider once its list came back (one whose key is off is listed when it's on).
        let listed = |id: &str| self.store().get(&format!("levels_listed:{id}"), "0") == LEVELS_LISTED;
        let result = async {
            for provider in self.all_providers()? {
                let conversational = provider.kind == Kind::Inference && provider.protocol.converses() && provider.enabled;
                if only.is_some_and(|p| p != provider.id) || !conversational || self.credentials(&provider.id)?.is_empty() {
                    continue;
                }
                crate::turn::stopped(cancel)?;
                if relist || !listed(&provider.id) || self.listing_stale(&provider.id) {
                    progress(&format!("Updating {} models", provider.name));
                    if self.discover(&provider.id, None).await.is_ok() {
                        self.store().set(&format!("levels_listed:{}", provider.id), LEVELS_LISTED)?;
                    }
                }
            }
            self.check(only, None, false, cancel, |message, _| progress(message)).await.map(|_| ())
        }
        .await;
        RUNNING.lock().unwrap().retain(|s| *s != scope);
        result
    }
    /// One short reply from each model of the owner's own endpoint. Only when nothing can
    /// cost money: a server on this computer, or a key the owner marked as a free account.
    pub async fn check_endpoint(&self, id: &str, cancel: &CancellationToken) -> Result<Value> {
        let provider = self.provider(id)?;
        if !super::catalog::is_custom(id) {
            return Err(anyhow!("Use Check models for this provider."));
        }
        let local = super::network::loopback_url(&provider.base).is_some();
        let (credential, _) = self.credential(id, None)?;
        if !local && !self.free_credentials(id)?.contains(&credential) {
            return Err(anyhow!("A check sends a short request, which may cost money on this endpoint. Mark its key as a free account first, or just try a model in chat."));
        }
        let mut results = vec![];
        for (i, model) in self.models(Some(id))?.into_iter().filter(|m| m.enabled).take(MODELS_PER_PROVIDER).enumerate() {
            crate::turn::stopped(cancel)?;
            if i > 0 && !local {
                tokio::time::sleep(PAUSE).await;
            }
            let mut target = Target { spec: model.spec.clone(), provider: provider.clone(), credential: Some(credential.clone()), reasoning: probe_level(&model.spec), private: false };
            target.spec.input_price = Some(0.);
            target.spec.output_price = Some(0.);
            target.spec.free = true;
            target.spec.context = target.spec.context.or(Some(super::routing::PROVEN_CONTEXT));
            target.spec.output = Some(probe_room(&target));
            let probing = super::levels::unconfirmed(model.spec.levels_source.as_deref()) && target.reasoning.is_some();
            let chat = self.probe_chat(&target, cancel).await;
            if probing {
                if let Ok((_, thought)) = &chat {
                    self.record_thinking(&model.spec.id, &credential, *thought)?;
                }
            }
            let chat = chat.map(|(ms, _)| ms);
            let status = chat.as_ref().map_or_else(classify, |_| Status::Works);
            let detail = chat.as_ref().err().map(|e| e.to_string()).unwrap_or_default();
            self.record(&model.spec.id, &credential, "chat", status, &detail)?;
            results.push(json!({"model": model.spec.model, "status": status, "detail": detail}));
        }
        Ok(json!({"provider": id, "checked": results.len(), "works": results.iter().filter(|r| r["status"] == "works").count(), "models": results}))
    }
    pub(crate) fn record(
        &self,
        model: &str,
        credential: &str,
        probe: &str,
        status: Status,
        detail: &str,
    ) -> Result<()> {
        self.store().db.execute(
            "INSERT OR REPLACE INTO model_checks(model,credential,probe,status,detail,checked) VALUES(?,?,?,?,?,?)",
            params![model, credential, probe, status.as_str(), crate::text::truncate(detail, 200), chrono::Utc::now().timestamp()],
        )?;
        Ok(())
    }
    /// Whether the model also takes private or background work (the strict path), without
    /// another request: elsewhere it is the same path as chat; on OpenRouter only an error
    /// already seen on the strict path, or the account's own policy, says it is blocked.
    fn record_private(&self, model: &str, credential: &str, openrouter: bool, chat: Status, was_blocked: bool) -> Result<()> {
        let blocked = chat == Status::PolicyBlocked || (openrouter && was_blocked);
        if blocked {
            return self.record(model, credential, "private", Status::PolicyBlocked, "No host for this model meets the no-data-collection rule.");
        }
        if !openrouter && matches!(chat, Status::Works) {
            return self.record(model, credential, "private", Status::Works, "Same path as chat on this provider.");
        }
        Ok(())
    }
    /// A request on the strict path answered or was refused for data policy: remember it.
    pub(crate) fn note_private(&self, model: &str, credential: &str, works: bool) -> Result<()> {
        if works {
            self.record(model, credential, "private", Status::Works, "Answered on the strict path in use.")
        } else {
            self.record(model, credential, "private", Status::PolicyBlocked, "Refused on the strict path in use: no host meets the no-data-collection rule.")
        }
    }
    /// False only when the strict path is known to be refused for this model.
    pub fn private_allowed(&self, model: &str) -> bool {
        !self
            .store()
            .exists("SELECT 1 FROM model_checks WHERE model=? AND probe='private' AND status='policy-blocked'", [model])
            .unwrap_or(false)
    }
    /// Older checks forced the strict path and lumped every refusal together as
    /// "unsupported". The strict-path refusals move to the private probe, where they belong,
    /// and the rest are named again from their own words.
    pub fn relabel_checks(&self) -> Result<()> {
        let s = self.store();
        s.db.execute(
            "UPDATE OR REPLACE model_checks SET probe='private',status='policy-blocked' WHERE probe='chat' AND status='unsupported' AND detail LIKE '%data policy%'",
            [],
        )?;
        let old: Vec<(String, String, String)> = s.rows(
            "SELECT model,probe,detail FROM model_checks WHERE status IN ('unsupported','failed') AND detail!=''",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        for (model, probe, detail) in old {
            s.db.execute(
                "UPDATE model_checks SET status=? WHERE model=? AND probe=?",
                params![classify_text(&detail).as_str(), model, probe],
            )?;
        }
        Ok(())
    }
    fn fresh(&self, model: &str) -> bool {
        let since = chrono::Utc::now().timestamp() - FRESH_FOR;
        self.store()
            .exists("SELECT 1 FROM model_checks WHERE model=? AND probe='chat' AND checked>? AND status NOT IN ('rate-limited','failed','provider-down','quota-used')", params![model, since])
            .unwrap_or(false)
    }
    /// Checks keys, then models, serially. `force` re-checks fresh results. `model` (a full
    /// id) checks that one model only, fresh or not. One check per provider at a time, so a
    /// key never gets two; different providers check side by side. `progress` gets each step,
    /// and for a model step the provider with how many of its models are done out of how many.
    pub async fn check(
        &self,
        only: Option<&str>,
        model: Option<&str>,
        force: bool,
        cancel: &CancellationToken,
        progress: impl Fn(&str, Option<(&str, usize, usize)>),
    ) -> Result<Report> {
        static CHECKING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        let only = only.or_else(|| model.and_then(|m| m.split_once("::")).map(|(p, _)| p));
        let force = force || model.is_some();
        let mut report = Report::default();
        for provider in self.all_providers()? {
            let conversational = provider.kind == Kind::Inference
                && provider.protocol.converses()
                && provider.enabled;
            if only.is_some_and(|p| p != provider.id) {
                continue;
            }
            if !conversational {
                if only.is_some() && provider.kind == Kind::Inference {
                    report.stopped.push(format!("{}: switched off in Providers", provider.name));
                }
                continue;
            }
            {
                let mut running = CHECKING.lock().unwrap();
                if running.contains(&provider.id) {
                    report.stopped.push(format!("{}: already being checked", provider.name));
                    continue;
                }
                running.push(provider.id.clone());
            }
            let id = provider.id.clone();
            let _done = Release(move || CHECKING.lock().unwrap().retain(|p| *p != id));
            let mut keys = self.credentials(&provider.id)?;
            if self.key_slot().is_some() {
                let one = self.key_in_use(&provider.id)?;
                keys.retain(|k| Some(&k.id) == one.as_ref());
            }
            // A resting key would only be refused again: say so instead of asking it.
            let wanted = model.unwrap_or("*");
            let mut resting = vec![];
            for key in std::mem::take(&mut keys) {
                match self.unavailable(&key.id, wanted)? {
                    Some(why) => resting.push(why),
                    None => keys.push(key),
                }
            }
            if keys.is_empty() {
                if let Some(why) = resting.first() {
                    report.stopped.push(format!("{}: key {why}", provider.name));
                } else if only.is_some() {
                    report.stopped.push(format!("{}: no key loaded; add one in Providers", provider.name));
                }
                continue;
            }
            progress(&format!("Checking {} keys", provider.name), Some((&provider.id, 0, 0)));
            // Keys that answered the listing. Some providers list models without checking
            // the key, so a key can still be refused on its first real request.
            let mut healthy: Vec<String> = vec![];
            for key in &keys {
                crate::turn::stopped(cancel)?;
                let status = match self.discover(&provider.id, Some(&key.id)).await {
                    Ok(_) => Status::Works,
                    Err(e) => classify(&e),
                };
                self.store().db.execute(
                    "UPDATE cloud_credentials SET last_check=?,last_check_status=? WHERE id=?",
                    params![chrono::Utc::now().timestamp(), status.as_str(), key.id],
                )?;
                report
                    .keys
                    .push(json!({"provider": provider.id, "key": key.nickname, "status": status}));
                if status == Status::Works {
                    healthy.push(key.id.clone());
                }
                tokio::time::sleep(PAUSE).await;
            }
            if healthy.is_empty() {
                report.stopped.push(format!("{}: its key didn't answer, check it in Providers", provider.name));
                continue;
            }
            let mut credential = healthy.remove(0);
            // Switched-on free chat models; a model the owner asks for by name is checked even
            // when switched off. Nothing to check is said, never silently skipped.
            let chat: Vec<_> = self
                .models(Some(&provider.id))?
                .into_iter()
                .filter(|m| m.spec.kind.as_deref().is_none_or(|k| k == "chat") && looks_like_chat(&m.spec))
                .filter(|m| model.is_none_or(|one| m.spec.id == one))
                .collect();
            let on = chat.iter().filter(|m| m.enabled || model.is_some()).count();
            let mut candidates: Vec<_> = chat
                .into_iter()
                .filter(|m| m.enabled || model.is_some())
                .filter(|m| self.free_here(&m.spec))
                .collect();
            if candidates.is_empty() {
                report.stopped.push(format!(
                    "{}: {}",
                    provider.name,
                    if model.is_some() && on == 0 {
                        "only chat models are checked"
                    } else if model.is_some() {
                        "it may cost money on this key, so it isn't checked"
                    } else if on == 0 {
                        "every model is switched off; switch some on to check them"
                    } else {
                        "no switched-on model is free on this key"
                    }
                ));
            }
            // Models likeliest to be free on a billable provider go first.
            candidates.sort_by_key(|m| !m.spec.model.contains("flash") && !m.spec.free);
            candidates.truncate(MODELS_PER_PROVIDER);
            let total = candidates.len();
            let mut limited_in_a_row = 0;
            for (done, model) in candidates.into_iter().enumerate() {
                // An account-wide limit shows as every model being limited: stop asking.
                if limited_in_a_row >= 5 {
                    report.stopped.push(format!(
                        "{}: rate-limited on five models in a row",
                        provider.id
                    ));
                    break;
                }
                crate::turn::stopped(cancel)?;
                if !force && self.fresh(&model.spec.id) {
                    report.skipped_fresh += 1;
                    continue;
                }
                progress(&format!("Checking {}", model.spec.name), Some((&provider.id, done, total)));
                let mut target = Target {
                    spec: model.spec.clone(),
                    provider: provider.clone(),
                    credential: Some(credential.clone()),
                    // Low where it has it; a guessed on/off field is sent switched on, so the
                    // check learns whether the model takes it (no extra request).
                    reasoning: probe_level(&model.spec),
                    // The way a chat calls it. Forcing the strict path here hid models the
                    // owner's own account policy allows (OpenRouter data_collection: deny).
                    private: false,
                };
                // What the strict path said last time, before this check overwrites it.
                let was_blocked = self.checks(&model.spec.id)?.iter().any(|c| c.probe == "chat" && c.detail.to_lowercase().contains("data policy"));
                // Candidates are free through these keys (a free account on a provider that
                // can't bill one costs nothing whatever its list price), so the check must
                // not be refused by a $0 spending limit.
                target.spec.input_price = Some(0.);
                target.spec.output_price = Some(0.);
                target.spec.free = true;
                if target.spec.context.is_none() {
                    // Enough to answer one word, whatever the real window is.
                    target.spec.context = Some(super::routing::PROVEN_CONTEXT);
                }
                // Anthropic's thinking budget (1024) needs more room than one word.
                target.spec.output = Some(probe_room(&target));
                let probing = super::levels::unconfirmed(model.spec.levels_source.as_deref()) && target.reasoning.is_some();
                let mut outcome = json!({"model": model.spec.id});
                let mut chat = self.probe_chat(&target, cancel).await;
                // A refused key is set aside by the adapter; carry on with the next one.
                while chat
                    .as_ref()
                    .err()
                    .is_some_and(|e| classify(e) == Status::AuthFailed)
                    && !healthy.is_empty()
                {
                    self.record(
                        &model.spec.id,
                        &credential,
                        "chat",
                        Status::AuthFailed,
                        &chat
                            .as_ref()
                            .err()
                            .map(|e| e.to_string())
                            .unwrap_or_default(),
                    )?;
                    report.keys.push(json!({"provider": provider.id, "key": credential, "status": Status::AuthFailed}));
                    credential = healthy.remove(0);
                    target.credential = Some(credential.clone());
                    tokio::time::sleep(PAUSE).await;
                    chat = self.probe_chat(&target, cancel).await;
                }
                if self.stop_for(
                    &chat,
                    &provider.id,
                    &model.spec.id,
                    &credential,
                    "chat",
                    &mut report,
                )? {
                    break;
                }
                if probing && chat.is_ok() {
                    self.record_thinking(&model.spec.id, &credential, chat.as_ref().is_ok_and(|(_, thought)| *thought))?;
                    outcome["thinking"] = json!(self.spec(&model.spec.id)?.levels_source);
                }
                let chat = chat.map(|(ms, _)| ms);
                let status = chat.as_ref().map_or_else(classify, |_| Status::Works);
                self.record_private(&model.spec.id, &credential, provider.id == "openrouter", status, was_blocked)?;
                limited_in_a_row = if status == Status::RateLimited {
                    limited_in_a_row + 1
                } else {
                    0
                };
                outcome["chat"] = json!(status);
                if let Ok(ms) = &chat {
                    {
                        self.store().db.execute(
                            "UPDATE cloud_models SET definition=json_set(definition,'$.latency_ms',?) WHERE id=?",
                            params![ms, model.spec.id],
                        )?;
                    }
                    if supports_tools(provider.protocol) && model.spec.tools != Some(false) {
                        tokio::time::sleep(PAUSE).await;
                        let tools = self.probe_tools(&target, cancel).await;
                        if self.stop_for(
                            &tools,
                            &provider.id,
                            &model.spec.id,
                            &credential,
                            "tools",
                            &mut report,
                        )? {
                            break;
                        }
                        let works = tools.is_ok();
                        self.set_capability(&model.spec.id, "tools", works)?;
                        outcome["tools"] = json!(works);
                    }
                    if model.spec.vision != Some(false) && provider.protocol != Protocol::Cohere {
                        tokio::time::sleep(PAUSE).await;
                        let vision = self.probe_vision(&target, cancel).await;
                        if self.stop_for(
                            &vision,
                            &provider.id,
                            &model.spec.id,
                            &credential,
                            "vision",
                            &mut report,
                        )? {
                            break;
                        }
                        let works = vision.is_ok();
                        self.set_capability(&model.spec.id, "vision", works)?;
                        outcome["vision"] = json!(works);
                    }
                }
                report.models.push(outcome);
                if done + 1 < total {
                    tokio::time::sleep(PAUSE).await;
                }
            }
            progress(&format!("Checked {}", provider.name), Some((&provider.id, total, total)));
        }
        // A check can change a model's levels: the hand-picked one keeps a level it has.
        self.heal_reasoning()?;
        Ok(report)
    }
    /// Records a probe. Returns true when the provider must not be tried further.
    fn stop_for<T>(
        &self,
        result: &Result<T>,
        provider: &str,
        model: &str,
        credential: &str,
        probe: &str,
        report: &mut Report,
    ) -> Result<bool> {
        let (status, detail) = match result {
            Ok(_) => (Status::Works, String::new()),
            Err(e) => (classify(e), e.to_string()),
        };
        self.record(model, credential, probe, status, &detail)?;
        // Payment wanted where a key could pay: stop. Elsewhere it marks one model only.
        let stop = status == Status::Billing && self.bills_free(provider);
        if stop {
            report
                .stopped
                .push(format!("{provider}: {} at {model}", status.as_str()));
        }
        Ok(stop)
    }
    fn set_capability(&self, model: &str, field: &str, works: bool) -> Result<()> {
        self.store().db.execute(
            &format!("UPDATE cloud_models SET definition=json_set(definition,'$.{field}',json(?)) WHERE id=?"),
            params![if works { "true" } else { "false" }, model],
        )?;
        Ok(())
    }
    /// What the check's call said about a guessed thinking field: refused (the adapter already
    /// dropped it and asked again without), thought shown, or a quiet 200.
    fn record_thinking(&self, model: &str, credential: &str, thought: bool) -> Result<()> {
        let spec = self.spec(model)?;
        let (source, status, detail) = if spec.levels_source.as_deref() == Some("refused") {
            ("refused", Status::Unsupported, "Refused the thinking field; no levels.")
        } else if thought {
            ("confirmed", Status::Works, "Thought when asked.")
        } else {
            ("unconfirmed", Status::Works, "Took the thinking field without showing thought.")
        };
        self.store().db.execute(
            "UPDATE cloud_models SET definition=json_set(definition,'$.levels_source',?) WHERE id=?",
            params![source, model],
        )?;
        self.record(model, credential, "thinking", status, detail)
    }
    /// One word back: how long it took and whether any thinking showed.
    async fn probe_chat(&self, target: &Target, cancel: &CancellationToken) -> Result<(f64, bool)> {
        let started = std::time::Instant::now();
        let messages = json!([{"role": "user", "content": "Reply with the single word: ready"}]);
        let (text, usage) = adapters::stream(
            self,
            std::slice::from_ref(target),
            messages,
            cancel,
            |_, _| Ok(()),
        )
        .await?;
        if text.trim().is_empty() {
            return Err(anyhow!("No text came back."));
        }
        Ok((started.elapsed().as_secs_f64() * 1000., super::levels::thought_seen(&usage)))
    }
    async fn probe_tools(&self, target: &Target, cancel: &CancellationToken) -> Result<()> {
        let tool = ToolSpec {
            name: "get_time".into(),
            description: "Returns the current time.".into(),
            parameters: object(&[], &[]),
        };
        let messages = json!([{"role": "user", "content": "Call the get_time tool now. Do not answer in text."}]);
        let mut calling = target.clone();
        calling.spec.tools = Some(true);
        let done = adapters::stream_with(
            self,
            &[calling],
            messages,
            &[tool],
            cancel,
            |_, _| Ok(()),
            |_, _| true,
        )
        .await?;
        if done.calls.iter().any(|c| c.name == "get_time") {
            Ok(())
        } else {
            Err(anyhow!(
                "The model answered without calling the tool; tools not supported."
            ))
        }
    }
    async fn probe_vision(&self, target: &Target, cancel: &CancellationToken) -> Result<()> {
        use base64::Engine;
        let url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(SQUARE)
        );
        let messages = json!([{"role": "user", "content": [
            {"type": "text", "text": "In one word, what colour fills this image?"},
            {"type": "image_url", "image_url": {"url": url}}
        ]}]);
        let mut seeing = target.clone();
        seeing.spec.vision = Some(true);
        let (text, _) = adapters::stream(self, &[seeing], messages, cancel, |_, _| Ok(())).await?;
        if text.trim().is_empty() {
            Err(anyhow!("No text came back; images not supported."))
        } else {
            Ok(())
        }
    }
}

/// Some provider lists call speech, image, embedding and guard models "chat". Their names
/// give them away; skipping them saves free requests in checks and keeps them out of Auto.
/// The level a check sends: low where the model has it; a guessed on/off field switched on,
/// so the check's one call also learns whether the model takes it.
fn probe_level(spec: &super::Spec) -> Option<String> {
    let has = |l: &str| spec.reasoning.iter().find(|x| *x == l).cloned();
    has("low").or_else(|| super::levels::unconfirmed(spec.levels_source.as_deref()).then(|| has("on")).flatten())
}
/// Room for one word, or for Anthropic's 1024-token thinking budget when that is sent.
fn probe_room(target: &Target) -> usize {
    if target.reasoning.is_some() && target.spec.reasoning_parameter.as_deref() == Some("thinking.enabled") { 2048 } else { 400 }
}

pub fn looks_like_chat(spec: &super::Spec) -> bool {
    const NOT_CHAT: [&str; 16] = [
        "embed", "tts", "clip", "rerank", "retriever", "detector", "lyria", "banana", "imagen",
        "whisper", "transcrib", "prompt-guard", "prompt guard", "nemoguard", "-pii", "starcoder",
    ];
    let name = format!("{} {}", spec.model, spec.name).to_lowercase();
    !NOT_CHAT.iter().any(|w| name.contains(w))
}
