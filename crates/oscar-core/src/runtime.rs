//! OSCAR, running. Any surface holds one of these, asks it to act and listens.
use crate::{
    action::*,
    event::{Emitter, Event},
    providers::{adapters, Platform},
    store::{Settings, Store},
};
use anyhow::{anyhow, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio_util::sync::CancellationToken;

pub struct Runtime {
    pub store: Arc<Mutex<Store>>,
    reader: Arc<Mutex<Store>>,
    pub platform: Arc<Platform>,
    data: PathBuf,
    /// Where OSCAR's insides, the OSCAR folder and the box live.
    pub(crate) homes: Mutex<crate::home::Homes>,
    /// Where code and the wizards run: the OSCAR Box, or a fake in tests.
    pub(crate) runner: Mutex<crate::runner::Shared>,
    /// Where local configuration lives (and, in development, the box image beside it).
    pub(crate) root: PathBuf,
    pub(crate) emitter: Emitter,
    /// The turn being answered, if any.
    turn: Mutex<Option<CancellationToken>>,
    maintenance: Mutex<CancellationToken>,
    pub(crate) maintaining: AtomicBool,
    pub shutdown: CancellationToken,
    /// Turns text into meaning for recall. None means word search alone.
    pub(crate) embedder: Mutex<Option<crate::embed::Shared>>,
    /// Where the local model was looked for, and why it did not load, if it did not.
    pub(crate) model_source: Mutex<(String, f64, String)>,
    /// The owner's MCP servers and their tools.
    pub mcp: crate::mcp::Mcp,
    pub(crate) approvals: crate::connections::Approvals,
    pub(crate) connects: crate::connections::Connects,
    /// Itself, for work that outlives the request that started it.
    pub(crate) me: std::sync::Weak<Runtime>,
    /// Skills shipped with the app, if the surface has a folder for them.
    pub(crate) app_skills: Mutex<Option<PathBuf>>,
    pub automations: crate::automations::engine::Automations,
    /// The one sign-in under way: its connection and how to stop it.
    pub(crate) signing: Mutex<Option<(String, CancellationToken)>>,
    pub(crate) sign_in_wait: Mutex<Duration>,
    /// Each finished sign-in: (connection, connected, problem). A turn waiting on a Connect
    /// card listens here.
    pub(crate) signed: tokio::sync::broadcast::Sender<(String, bool, String)>,
    /// When this Runtime opened (unix seconds), for the session usage window.
    pub opened: i64,
}

/// Holds the conversation while one turn is answered.
pub(crate) struct ActiveTurn<'a> {
    runtime: &'a Runtime,
    pub cancel: CancellationToken,
}
impl Drop for ActiveTurn<'_> {
    fn drop(&mut self) {
        *self.runtime.turn.lock().unwrap() = None;
    }
}

fn output(value: impl Serialize) -> Result<Value> {
    Ok(serde_json::to_value(value)?)
}

impl Runtime {
    /// Opens OSCAR over `file`. `root` is where the owner keeps local configuration.
    pub fn open(
        root: &Path,
        file: &Path,
        emit: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Arc<Self>> {
        let store = Store::open(file)?;
        store.end_full_access()?;
        let root = configuration(&store, root)?;
        let store = Arc::new(Mutex::new(store));
        let platform = Platform::new(&root, store.clone())?;
        let reader = Arc::new(Mutex::new(Store::reader(file)?));
        let runtime = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            reader,
            store,
            platform,
            data: file.parent().unwrap_or(Path::new(".")).to_owned(),
            homes: Mutex::new(crate::home::Homes::at(file.parent().unwrap_or(Path::new(".")))),
            runner: Mutex::new(Arc::new(crate::runner::WslBox)),
            root: root.clone(),
            emitter: Arc::new(emit),
            turn: Mutex::new(None),
            maintenance: Mutex::new(CancellationToken::new()),
            maintaining: AtomicBool::new(false),
            shutdown: CancellationToken::new(),
            embedder: Mutex::new(None),
            model_source: Mutex::new(Default::default()),
            mcp: Default::default(),
            approvals: Default::default(),
            connects: Default::default(),
            app_skills: Mutex::new(None),
            automations: Default::default(),
            signing: Mutex::new(None),
            sign_in_wait: Mutex::new(crate::accounts::loopback::SIGN_IN_WAIT),
            signed: tokio::sync::broadcast::channel(8).0,
            opened: chrono::Utc::now().timestamp(),
        });
        let _ = runtime.mcp.vault.set(runtime.store.clone());
        *runtime.mcp.google_at.lock().unwrap() = runtime.platform.google_endpoints();
        *runtime.mcp.google_client.lock().unwrap() = runtime.platform.google_client();
        *runtime.mcp.github_client.lock().unwrap() = runtime.platform.github_client();
        let me = runtime.me.clone();
        let _ = runtime.mcp.google_ask.set(std::sync::Arc::new(move |who, key, message, choices| {
            let me = me.clone();
            Box::pin(async move { me.upgrade()?.answer_google(who, key, message, choices).await })
        }));
        Ok(runtime)
    }
    /// Keeps learning and compacting until shutdown. Spawn this once.
    pub async fn run(self: Arc<Self>) {
        // Auto follows the providers with keys: shortly after start and every six hours,
        // stale model lists are refreshed and new or stale models checked, in the background.
        if !self.platform.is_fixture() {
            let me = self.clone();
            tokio::spawn(async move {
                let mut wait = Duration::from_secs(20);
                loop {
                    tokio::select! {
                        _ = me.shutdown.cancelled() => break,
                        _ = tokio::time::sleep(wait) => {}
                    }
                    let cancel = me.shutdown.child_token();
                    let _ = me.platform.refresh(None, false, &cancel, |message| me.emit(Event::Checking { message: message.into(), provider: None, done: 0, total: 0 })).await;
                    // OSCAR_REFRESH_EVERY (seconds) shortens the wait for tests.
                    let every = std::env::var("OSCAR_REFRESH_EVERY").ok().and_then(|s| s.parse().ok()).unwrap_or(6 * 3600);
                    wait = Duration::from_secs(every);
                }
            });
        }
        // Automations keep their own clock so a long learning pass never delays them.
        let me = self.clone();
        tokio::spawn(async move {
            let _ = me.start_automations().await;
            let mut looked = 0i64;
            loop {
                tokio::select! {
                    _ = me.shutdown.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_secs(2)) => {
                        let _ = me.automation_tick().await;
                        // OSCAR looks for something worth saying once a minute.
                        let now = me.now().timestamp();
                        if now - looked >= crate::companion::LOOK_EVERY_SECS {
                            looked = now;
                            let _ = me.initiative_tick().await;
                        }
                    }
                }
            }
        });
        loop {
            tokio::select! {
                _ = self.shutdown.cancelled() => break,
                _ = tokio::time::sleep(Duration::from_secs(2)) => {
                    let _ = self.index_now().await;
                    let _ = self.maintain().await;
                }
            }
        }
    }
    /// Writes. Everything that changes the store goes through here.
    pub async fn db<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Store) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        with(self.store.clone(), f).await
    }
    /// Reads, never waiting behind a turn.
    pub async fn read<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Store) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        with(self.reader.clone(), f).await
    }
    /// Changes projects or chats, tells surfaces, and returns the sidebar's new view.
    async fn projects_after(&self, f: impl FnOnce(&Store) -> Result<()> + Send + 'static) -> Result<Value> {
        self.db(f).await?;
        self.emit(Event::Projects);
        output(self.read(|s| s.projects_view()).await?)
    }
    pub(crate) fn reader_store(&self) -> Arc<Mutex<Store>> {
        self.reader.clone()
    }
    pub async fn settings(&self) -> Result<Settings> {
        let mut settings = self.read(|s| Ok(s.settings())).await?;
        settings.recall = self.recall_status().await;
        Ok(settings)
    }
    /// The folder beside the database: attachments, skills, plugins, models.
    pub(crate) fn data_dir(&self) -> &Path {
        &self.data
    }
    pub fn homes(&self) -> crate::home::Homes {
        self.homes.lock().unwrap().clone()
    }
    pub(crate) fn emit(&self, event: Event) {
        (self.emitter)(event);
    }

    // ---- Lifecycle ----

    pub(crate) fn begin_turn(&self) -> Result<ActiveTurn<'_>> {
        let mut turn = self.turn.lock().unwrap();
        if turn.is_some() {
            return Err(anyhow!("OSCAR is already answering."));
        }
        let cancel = self.shutdown.child_token();
        *turn = Some(cancel.clone());
        self.maintenance.lock().unwrap().cancel();
        Ok(ActiveTurn {
            runtime: self,
            cancel,
        })
    }
    pub(crate) fn begin_maintenance(&self) -> CancellationToken {
        let cancel = self.shutdown.child_token();
        *self.maintenance.lock().unwrap() = cancel.clone();
        cancel
    }
    pub(crate) fn answering(&self) -> bool {
        self.turn.lock().unwrap().is_some()
    }
    pub fn stop(&self) {
        if let Some(cancel) = self.turn.lock().unwrap().as_ref() {
            cancel.cancel();
        }
    }
    /// Memory is about to change: work based on the old memory stops.
    fn interrupt(&self) {
        self.stop();
        self.maintenance.lock().unwrap().cancel();
    }
    pub async fn close(&self) {
        self.shutdown.cancel();
        for _ in 0..180 {
            if !self.answering() && !self.maintaining.load(Ordering::SeqCst) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let _ = self
            .db(|s| Ok(s.db.execute_batch("PRAGMA wal_checkpoint(PASSIVE)")?))
            .await;
    }

    // ---- Actions ----

    pub async fn act(&self, action: Action) -> Result<Value> {
        match action {
            Action::Status => {
                let answering = self.answering();
                let configured = self.platform.configured()?;
                let background = self.platform.background_targets().is_ok();
                self.read(move |s| {
                    Ok(json!({
                        "configured": configured,
                        "model": s.settings().model,
                        "busy": answering,
                        "learningDelayed": s.learning_delayed()?,
                        "memories": s.number("SELECT count(*) FROM memories WHERE state='active'", [])?,
                        "backgroundReady": background,
                    }))
                })
                .await
            }
            Action::Send(request) => output(self.send(request).await?),
            Action::Cancel => {
                self.stop();
                Ok(Value::Null)
            }
            Action::ClearChat => {
                self.forget_all_session_approvals();
                let boundary = self.db(|s| s.clear_display()).await?;
                Ok(json!({ "boundary": boundary }))
            }
            Action::Branch(reply) => {
                if self.answering() {
                    return Err(anyhow!("Wait for the reply to finish, then branch."));
                }
                let n = self
                    .db(move |s| {
                        if s.message(reply)?.role != crate::domain::Role::Assistant {
                            return Err(anyhow!("Branch from one of OSCAR's replies."));
                        }
                        s.supersede_from(reply + 1, reply, "branch")
                    })
                    .await?;
                Ok(json!({ "setAside": n }))
            }
            Action::RestoreSuperseded(by) => {
                if self.answering() {
                    return Err(anyhow!("Wait for the reply to finish, then restore."));
                }
                let n = self.db(move |s| s.restore_superseded(by)).await?;
                Ok(json!({ "restored": n }))
            }
            Action::ExportMarkdown => output(self.read(|s| s.export_markdown()).await?),
            Action::CanvasOpen(c) => output(
                self.db(move |s| {
                    if s.message(c.reply)?.role != crate::domain::Role::Assistant {
                        return Err(anyhow!("Open a piece of one of OSCAR's replies."));
                    }
                    s.canvas_open(c.reply, &c.title, &c.lang, &c.content)
                })
                .await?,
            ),
            Action::CanvasSave(c) => output(
                self.db(move |s| {
                    s.canvas_save(c.canvas, &c.content, &c.note)?;
                    s.canvas(c.canvas)
                })
                .await?,
            ),
            Action::History(query) => output(self.read(move |s| s.history(&query)).await?),
            Action::Around(id) => output(self.read(move |s| s.around(id, 12)).await?),
            Action::Source(id) => output(self.read(move |s| s.find_message(id)).await?),
            Action::ResponseDetails(id) => output(self.read(move |s| s.details(id)).await?),
            Action::TurnTrace(id) => output(self.read(move |s| s.trace(id)).await?),
            Action::Alternative(limited) => {
                // Another free model that isn't resting, on another provider when one has room.
                let provider = limited.split("::").next().unwrap_or_default().to_owned();
                let (targets, _) = self.platform.targets("auto:free", "Answer one message", false, false, None)?;
                let pick = targets
                    .iter()
                    .filter(|t| t.spec.id != limited && t.spec.free)
                    .min_by_key(|t| t.spec.provider == provider);
                output(pick.map(|t| json!({"model": t.spec.id, "name": t.spec.name})))
            }
            Action::Draft => output(self.read(|s| Ok(s.get("draft", ""))).await?),
            Action::SaveDraft(text) => {
                self.db(move |s| {
                    if text.chars().count() <= 24000 {
                        s.set("draft", text)?;
                    }
                    Ok(Value::Null)
                })
                .await
            }
            Action::DraftAttachments => output(self.read(|s| Ok(s.draft_attachments())).await?),
            Action::SaveDraftAttachments(ids) => {
                if ids.len() > 8 {
                    return Err(anyhow!("Attach at most eight files."));
                }
                output(
                    self.db(move |s| s.set_json("draft_attachments", &ids))
                        .await?,
                )
            }
            Action::ComponentState(k) => output(
                self.read(move |s| s.component_state(k.message, &k.component))
                    .await?,
            ),
            Action::SaveComponentState(c) => output(
                self.db(move |s| s.save_component_state(c.message, &c.component, &c.state))
                    .await?,
            ),

            Action::Memories(query) => output(self.read(move |s| s.memories(&query)).await?),
            Action::You => {
                let (now, tz) = (self.now(), crate::companion::local_offset());
                // Patterns are fresh when the owner looks.
                self.db(move |s| s.relearn_patterns(now, tz).map(|_| ())).await?;
                output(self.read(move |s| s.you(now, tz)).await?)
            }
            Action::CorrectPattern(c) => {
                self.db(move |s| s.correct_pattern(&c.key, &c.text)).await?;
                self.emit(Event::Memory);
                Ok(Value::Null)
            }
            Action::ForgetPattern(key) => {
                self.db(move |s| s.forget_pattern(&key)).await?;
                self.emit(Event::Memory);
                Ok(Value::Null)
            }
            Action::Hush(h) => {
                let kind = crate::companion::initiative::Kind::parse(&h.kind)?;
                let now = self.now();
                self.db(move |s| s.hush(kind, &h.span, now)).await?;
                let now = self.now();
                output(self.read(move |s| s.hushes(now)).await?)
            }
            Action::Hushes => {
                let now = self.now();
                output(self.read(move |s| s.hushes(now)).await?)
            }
            Action::LookAround => output(self.initiative_tick().await?),
            Action::ImportMemories(i) => {
                use base64::Engine;
                let bytes = match (&i.data, &i.text) {
                    (Some(d), _) => base64::engine::general_purpose::STANDARD.decode(d).map_err(|_| anyhow!("That file couldn't be read."))?,
                    (None, Some(t)) => t.clone().into_bytes(),
                    _ => return Err(anyhow!("Give OSCAR a file or paste the answer.")),
                };
                let drafts = crate::companion::import::parse(&i.name, &bytes)?;
                let source = i.source.trim().to_lowercase();
                let source = if source.is_empty() { "another assistant".into() } else { source };
                output(self.db(move |s| s.stage_import(&source, &i.name, &drafts)).await?)
            }
            Action::Imports => output(self.read(|s| s.open_imports()).await?),
            Action::ReviewImport(r) => {
                self.interrupt();
                let done = self.db(move |s| s.review_import(r.id, &r.decisions)).await?;
                self.emit(Event::Memory);
                output(done)
            }
            Action::ImportPrompt => Ok(json!(crate::companion::import::DEEP_PROMPT)),
            Action::SetAccount(a) => {
                self.db(move |s| s.set_account_identity(&a.id, a.role.as_deref(), a.label.as_deref())).await?;
                self.connections().await
            }
            Action::Edit(edit) => {
                self.interrupt();
                self.db(move |s| match (edit.id, edit.source) {
                    (Some(id), _) if id > 0 => s.correct_memory(id, &edit.text),
                    (_, Some(source)) => s.remember_message(source),
                    _ => Err(anyhow!("Choose a memory or a message.")),
                })
                .await?;
                self.emit(Event::Memory);
                Ok(Value::Null)
            }
            Action::Forget(id) => {
                self.interrupt();
                self.forget_memory(id, &self.shutdown.child_token()).await?;
                self.emit(Event::Memory);
                Ok(Value::Null)
            }
            Action::Clear => {
                self.interrupt();
                self.db(|s| s.reset_context()).await?;
                self.emit(Event::Memory);
                Ok(Value::Null)
            }
            Action::Maintenance => {
                self.maintain_now().await?;
                let pending = self.read(|s| s.pending_jobs()).await?;
                Ok(json!({ "pending": pending }))
            }
            Action::McpServers => self.mcp_overview().await,
            Action::Connectors => Ok(json!({
                "connectors": crate::catalog::CONNECTORS,
                "shelf": crate::catalog::SHELF,
                "runtimes": crate::catalog::runtimes(),
                "githubReady": self.mcp.github_ready(),
            })),
            Action::AddConnector(c) => {
                let server = crate::catalog::server(&c.id, &c.name, c.folder.as_deref())?;
                self.save_server(crate::store::ServerForm {
                    server,
                    secrets: Some(vec![]),
                    previous: None,
                })
                .await
            }
            Action::AppPage(p) => output(self.mcp.read_app(&p.server, &p.uri).await?),
            Action::CanvasPage(p) => output(
                self.read(move |s| {
                    let c = s.canvas(p.canvas)?;
                    if c.lang != "html" {
                        return Err(anyhow!("Only an HTML canvas has a preview."));
                    }
                    let v = match p.version {
                        Some(id) => c.versions.into_iter().find(|v| v.id == id),
                        None => c.versions.into_iter().next(),
                    };
                    v.map(|v| v.content)
                        .ok_or_else(|| anyhow!("That version isn't there."))
                })
                .await?,
            ),
            Action::AppCall(c) => output(
                self.app_call(c.reply, &c.server, &c.tool, c.arguments)
                    .await?,
            ),
            Action::SaveMcpServer(form) => self.save_server(form).await,
            Action::RemoveMcpServer(name) => self.remove_server(name).await,
            Action::TrustMcpServer(name) => self.trust_server(name).await,
            Action::Connections => self.connections().await,
            Action::ConnectAccount(form) => self.connect_account(form).await,
            Action::CancelSignIn => {
                self.cancel_sign_in();
                self.connections().await
            }
            Action::DeclineConnect(turn) => {
                let _ = self.signed.send((format!("decline:{turn}"), false, "The owner said not now.".into()));
                self.connections().await
            }
            Action::RevokeConnection(id) => self.revoke_connection(id).await,
            Action::UsagePool => {
                let platform = self.platform.clone();
                let (pool, spending) = tokio::task::spawn_blocking(move || {
                    anyhow::Ok((platform.pool()?, platform.spending()?))
                })
                .await??;
                let (now, opened) = (chrono::Utc::now().timestamp(), self.opened);
                let (windows, history, breakdown) = self
                    .read(move |s| {
                        Ok((
                            crate::providers::pool::windows(s, now, opened)?,
                            crate::providers::pool::history(s, now, 30)?,
                            crate::providers::pool::breakdown(s, now, 30)?,
                        ))
                    })
                    .await?;
                Ok(json!({"pool": pool, "spending": spending, "windows": windows, "history": history, "breakdown": breakdown,
                    "windowsLabel": "OSCAR's own windows, counted from its ledger, not the providers' windows"}))
            }
            Action::DescribeAutomation(d) => self.describe_automation(d).await,
            Action::AutomationThread(id) => self.automation_thread(id).await,
            Action::AutomationDay => self.automation_day().await,
            Action::AutomationSuggestions => self.automation_suggestions().await,
            Action::Automations => Ok(json!({
                "automations": self.read(|s| s.automations()).await?,
                "running": self.automations.running_now(),
            })),
            Action::SaveAutomation(save) => self.save_automation(save).await,
            Action::SetAutomationPaused(p) => self.set_paused(p.id, p.paused).await,
            Action::RunAutomation(id) => {
                self.read(move |s| s.automation(id)).await?;
                self.spawn_run(id, "manual", None);
                Ok(Value::Null)
            }
            Action::StopAutomationRun(id) => Ok(json!({"stopped": self.stop_run(id)})),
            Action::DeleteAutomation(id) => self.delete_automation(id).await,
            Action::AutomationRuns(q) => output(
                self.read(move |s| s.runs(q.automation, q.limit.clamp(1, 500)))
                    .await?,
            ),
            Action::AutomationProposals(message) => self.proposals(message).await,
            Action::ConfirmProposal(c) => self.confirm_proposal(c.id, c.grants, c.draft).await,
            Action::DismissProposal(id) => self.dismiss_proposal(id).await,
            Action::JumpClock(seconds) => {
                if !cfg!(debug_assertions) {
                    return Err(anyhow!("The clock can only be moved in a test build."));
                }
                self.jump_clock(seconds);
                self.automation_tick().await?;
                Ok(json!({"now": self.now().to_rfc3339()}))
            }
            Action::ToolBudget(ask) => {
                let o = self.mcp_offer(&ask, true).await;
                Ok(
                    json!({"before": o.before, "after": o.after, "sent": o.specs.len(), "held": o.held.keys().collect::<Vec<_>>()}),
                )
            }
            Action::SetToolRule(r) => {
                self.db(move |s| s.set_tool_rule(&r.scope, r.rule.as_deref()))
                    .await?;
                self.mcp_overview().await
            }
            Action::ToolCalls(q) => output(
                self.read(move |s| s.tool_calls(&q.search, q.before, 60))
                    .await?,
            ),
            Action::AnswerApproval(a) => {
                self.answer_approval(a)?;
                Ok(Value::Null)
            }
            Action::Skills => output(self.skills().await),
            Action::SetSkillEnabled(t) => {
                self.set_skill_enabled(t.name, t.enabled).await?;
                output(self.skills().await)
            }
            Action::DraftSkill => self.draft_skill().await,
            Action::SearchSkills(q) => self.search_skills(q).await,
            Action::GoogleApps => self.google_apps().await,
            Action::SearchRegistry(q) => crate::catalog::search_registry(&q).await,
            Action::InstallSkill(form) => self.install_skill(form).await,
            Action::ImportSkill(folder) => self.import_skill(folder).await,
            Action::SaveSkill(form) => {
                self.save_skill(form).await?;
                output(self.skills().await)
            }
            Action::Plugins => output(self.plugins().await?),
            Action::InspectPlugin(folder) => output(self.inspect_plugin(&folder)?),
            Action::InstallPlugin(folder) => output(self.install_plugin(folder).await?),
            Action::SetPluginEnabled(t) => {
                self.set_plugin_enabled(t.name, t.enabled).await?;
                output(self.plugins().await?)
            }
            Action::RemovePlugin(name) => {
                self.remove_plugin(name).await?;
                output(self.plugins().await?)
            }
            Action::Usage => self.platform.usage(),
            Action::RefreshUsage(provider) => self.platform.refresh_usage(&provider).await,
            Action::SearchUsage => {
                use crate::providers::search;
                let mut keys = vec![];
                for provider in search::ENGINES {
                    for c in self.platform.credentials(provider)? {
                        let on = c.enabled != 0;
                        let usage = if on { search::usage(&self.platform, provider, Some(&c.id)).await } else { Err(anyhow::anyhow!("Switched off")) };
                        keys.push(match usage {
                            Ok(u) => json!({"provider": provider, "id": c.id, "nickname": c.nickname, "enabled": on,
                                "used": u["key"]["usage"], "limit": u["key"]["limit"],
                                "planUsed": u["account"]["plan_usage"], "planLimit": u["account"]["plan_limit"],
                                "counted": u["counted"].as_str().unwrap_or("by the provider")}),
                            Err(e) => json!({"provider": provider, "id": c.id, "nickname": c.nickname, "enabled": on, "problem": e.to_string()}),
                        });
                    }
                }
                let mut oscar = crate::providers::oscar_search::status(&self.platform);
                oscar["searched"] = json!(search::searched_this_month(&self.platform, "oscar"));
                Ok(json!({"engine": search::engine(&self.platform), "keys": keys, "oscar": oscar}))
            }
            Action::TryOscarSearch(query) => {
                let query = crate::text::truncate(query.trim(), 300);
                if query.is_empty() {
                    return Err(anyhow::anyhow!("Type something to search for."));
                }
                crate::providers::oscar_search::search(&self.platform, &query, None, &tokio_util::sync::CancellationToken::new()).await
            }
            Action::SearxngStatus => Ok(crate::providers::searxng::status().await),
            Action::SearxngSetup => {
                let url = crate::providers::searxng::setup(&self.data_dir().join("searxng")).await?;
                let mut sources: Vec<String> = self.settings().await?.oscar_sources.split(',').filter(|s| !s.is_empty() && *s != "searxng").map(String::from).collect();
                sources.push("searxng".into());
                let patch = crate::action::SettingsPatch { searxng_url: Some(url), oscar_sources: Some(sources.join(",")), ..Default::default() };
                self.db(move |s| s.apply_settings(&patch)).await?;
                Ok(crate::providers::searxng::status().await)
            }
            Action::SearxngRemove => {
                crate::providers::searxng::remove().await?;
                let sources: Vec<String> = self.settings().await?.oscar_sources.split(',').filter(|s| !s.is_empty() && *s != "searxng").map(String::from).collect();
                let patch = crate::action::SettingsPatch { searxng_url: Some(String::new()), oscar_sources: Some(sources.join(",")), ..Default::default() };
                self.db(move |s| s.apply_settings(&patch)).await?;
                Ok(crate::providers::searxng::status().await)
            }
            Action::Tasks => output(self.read(|s| s.tasks(true, 12)).await?),
            Action::Diagnostics => output(self.read(|s| s.diagnostics()).await?),

            Action::Storage => self.storage().await,
            Action::SetUpBox => self.set_up_box().await,
            Action::ResetBox => self.reset_box().await,
            Action::MoveBox(to) => self.move_box(to.into()).await,
            Action::MoveOscarFolder(to) => self.move_oscar_folder(to.into()).await,
            Action::DriveSpace(at) => Ok(crate::storage::space_at(std::path::Path::new(&at))),
            Action::Artifact(id) => output(self.read(move |s| s.artifact(id)).await?),
            Action::ArtifactsOf(turn) => {
                let ids = self.read(move |s| s.artifacts_of(turn)).await?;
                let mut all = vec![];
                for id in ids {
                    all.push(self.read(move |s| s.artifact(id)).await?);
                }
                output(all)
            }
            Action::Made => output(self.made().await?),
            Action::RenameArtifact(r) => output(self.rename_artifact(r.artifact, &r.name).await?),
            Action::Projects => output(self.read(|s| s.projects_view()).await?),
            Action::ArchivedProjects(_) => output(self.read(|s| s.projects(true)).await?),
            Action::CreateProject(name) => self.projects_after(move |s| s.create_project(&name).map(drop)).await,
            Action::RenameProject(n) => self.projects_after(move |s| s.rename_project(n.id, &n.name)).await,
            Action::ArchiveProject(a) => self.projects_after(move |s| s.archive_project(a.id, a.archived)).await,
            Action::Chats(project) => output(self.read(move |s| s.chats(project, false)).await?),
            Action::OpenChat(id) => self.projects_after(move |s| s.open_chat(id)).await,
            Action::NewChat(project) => self.projects_after(move |s| s.new_chat(project).map(drop)).await,
            Action::RenameChat(n) => self.projects_after(move |s| s.rename_chat(n.id, &n.name)).await,
            Action::ArchiveChat(a) => self.projects_after(move |s| s.archive_chat(a.id, a.archived)).await,
            Action::MoveChat(m) => self.projects_after(move |s| s.move_chat(m.chat, m.project)).await,
            Action::MoveHomeTail(m) => {
                if self.answering() {
                    return Err(anyhow!("Wait for the reply to finish, then move it."));
                }
                self.projects_after(move |s| s.move_home_tail(m.from, m.project).map(drop)).await
            }
            Action::UseFolder(folder) => {
                let path = std::path::PathBuf::from(folder.trim());
                if !path.is_dir() {
                    return Err(anyhow!("{} is not a folder.", path.display()));
                }
                let folder = path.to_string_lossy().into_owned();
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| folder.clone());
                self.projects_after(move |s| s.use_folder(&folder, &name)).await
            }
            Action::WorkFiles(rel) => {
                let root = self.work_root(self.read(|s| Ok(s.chat())).await?).await?;
                let rel = rel.unwrap_or_default();
                output(tokio::task::spawn_blocking(move || crate::work::list(&root, &rel)).await??)
            }
            Action::WorkRead(rel) => {
                let root = self.work_root(self.read(|s| Ok(s.chat())).await?).await?;
                output(tokio::task::spawn_blocking(move || crate::work::read(&root, &rel)).await??)
            }
            Action::WorkChanges => {
                let changes = self.read(|s| s.work_changes(s.chat(), 100)).await?;
                output(
                    changes
                        .into_iter()
                        .map(|c| json!({ "id": c.id, "path": c.path, "by": c.by, "created": c.created, "created_file": c.before.is_none(), "removed": c.after.is_none(), "diff": crate::work::diff(&c.path, c.before.as_deref(), c.after.as_deref()) }))
                        .collect::<Vec<_>>(),
                )
            }
            Action::WorkTouched => output(
                self.read(|s| s.touched(s.chat(), 60))
                    .await?
                    .into_iter()
                    .map(|(path, how, created)| json!({ "path": path, "how": how, "created": created }))
                    .collect::<Vec<_>>(),
            ),
            Action::WorkRuns => output(self.read(|s| s.work_runs(s.chat(), 100)).await?),
            Action::WorkRun(command) => {
                let command = command.trim().to_owned();
                if command.is_empty() {
                    return Err(anyhow!("Type a command to run."));
                }
                let chat = self.read(|s| Ok(s.chat())).await?;
                output(self.work_run(chat, &command, "owner", None, &self.shutdown.child_token()).await?)
            }
            Action::ArtifactFile(f) => {
                let path = self.artifact_file(f.artifact, f.version, &f.file).await?;
                let bytes = tokio::task::spawn_blocking(move || std::fs::read(path)).await??;
                use base64::Engine;
                Ok(json!({"name": f.file, "bytes": bytes.len(), "base64": base64::engine::general_purpose::STANDARD.encode(bytes)}))
            }
            Action::ImportAttachment(file) => {
                // A dropped file is the owner's: it lands in the OSCAR folder's Received.
                let dir = self.homes().received()?;
                let staged =
                    tokio::task::spawn_blocking(move || crate::documents::stage(&dir, &file))
                        .await??;
                output(
                    self.db(move |s| crate::documents::commit(s, staged))
                        .await?,
                )
            }
            Action::AttachmentInfo(id) => output(self.read(move |s| s.attachment_info(&id)).await?),
            Action::AttachmentPreview(preview) => {
                let (id, chunk) = match preview {
                    Preview::Id(id) => (id, 0),
                    Preview::Chunk { id, chunk } => (id, chunk),
                };
                self.read(move |s| s.attachment_preview(&id, chunk)).await
            }

            Action::Settings => output(self.settings().await?),
            Action::SetSettings(patch) => self.set_settings(patch).await,
            Action::CloudProviders => output(self.platform.providers()?),
            Action::CloudModels(q) => output(self.platform.models(q.provider.as_deref())?),
            Action::AutoFree => self.platform.auto_free(),
            Action::DiscoverModels(d) => {
                self.platform
                    .discover(&d.provider, d.credential.as_deref())
                    .await
            }
            Action::SaveProvider(form) => output(self.platform.save_provider(&form)?),
            Action::SaveCredential(form) => {
                let id = self.platform.save_credential(&form)?;
                // A new key: list and check that provider's models now, so Auto can use them.
                if let (false, Some(me)) = (self.platform.is_fixture(), self.me.upgrade()) {
                    let provider = form.provider.clone();
                    tokio::spawn(async move {
                        let cancel = me.shutdown.child_token();
                        let _ = me.platform.refresh(Some(&provider), true, &cancel, |message| me.emit(Event::Checking { message: message.into(), provider: None, done: 0, total: 0 })).await;
                    });
                }
                Ok(json!({"id": id, "saved": true}))
            }
            Action::CredentialAction(change) => output(self.platform.change_credential(&change)?),
            Action::RegisterModel(form) => output(self.platform.register(&form)?),
            Action::ListModels(d) => output(self.platform.list_models(&d.provider).await?),
            Action::SetCustomModels(form) => output(self.platform.set_models(&form)?),
            Action::RemoveProvider(id) => output(self.platform.remove_provider(&id)?),
            Action::CheckEndpoint(id) => self.platform.check_endpoint(&id, &self.shutdown.child_token()).await,
            Action::ToggleModel(t) => output(self.platform.toggle_model(&t.id, t.enabled)?),
            Action::ToggleModels(t) => output(self.platform.toggle_models(t.provider.as_deref(), t.enabled)?),
            Action::SetNeverBills(b) => output(self.platform.set_never_bills(&b.provider, b.on)?),
            Action::SetThinking(t) => output(self.platform.set_thinking(&t.id, &t.thinking)?),
            Action::SetRelayWaterfalls(r) => output(self.platform.set_relay_waterfalls(&r.provider, r.on)?),
            Action::TestConnection(test) => self.test_connection(test).await,
            Action::CheckModels(run) => {
                let cancel = self.shutdown.child_token();
                let report = self
                    .platform
                    .check(run.provider.as_deref(), run.model.as_deref(), run.force, &cancel, |message, step| {
                        let (provider, done, total) = step.map_or((None, 0, 0), |(p, d, t)| (Some(p.to_owned()), d, t));
                        self.emit(Event::Checking {
                            message: message.into(),
                            provider,
                            done,
                            total,
                        })
                    })
                    .await?;
                output(report)
            }
        }
    }
    async fn set_settings(&self, mut patch: SettingsPatch) -> Result<Value> {
        if let Some(model) = &patch.model {
            self.check_selection(model, &patch).await?;
            self.interrupt();
            // A level the new model doesn't offer: keep it if it has it, else its usual one
            // (medium, default or low, else its first), as the picker shows. A model with no
            // levels goes back to auto.
            let wanted = match &patch.reasoning {
                Some(level) => level.clone(),
                None => self.settings().await?.reasoning,
            };
            if let Ok(spec) = self.platform.spec(model) {
                if wanted != "auto" && !spec.reasoning.contains(&wanted) {
                    patch.reasoning = Some(crate::providers::routing::usual_level(&spec).unwrap_or_else(|| "auto".into()));
                }
            }
        }
        if patch.learn == Some(false) || patch.background_models == Some(false) {
            self.maintenance.lock().unwrap().cancel();
        }
        self.db(move |s| s.apply_settings(&patch)).await?;
        output(self.settings().await?)
    }
    async fn check_selection(&self, model: &str, patch: &SettingsPatch) -> Result<()> {
        if let Some(id) = model.strip_prefix("waterfall:") {
            let profiles = match &patch.waterfall_profiles {
                Some(profiles) => profiles.clone(),
                None => self.settings().await?.waterfall_profiles,
            };
            let ready = profiles
                .iter()
                .any(|p| p.id == id && p.models.iter().any(|m| m.enabled));
            if !ready {
                return Err(anyhow!(
                    "Add an enabled model to this waterfall before selecting it."
                ));
            }
        } else if let Some(mode) = model.strip_prefix("auto:") {
            if !["efficient", "free", "super"].contains(&mode) {
                return Err(anyhow!("Unknown automatic mode."));
            }
        } else {
            self.platform.spec(model)?;
        }
        Ok(())
    }
    async fn test_connection(&self, test: TestConnection) -> Result<Value> {
        let mut spec = self.platform.spec(&test.model)?;
        if !test.allow_billable && !spec.free {
            return Err(anyhow!("This model is not verified free. Explicitly allow this connection-test inference, or validate model discovery without generating."));
        }
        spec.output = Some(256);
        let target = crate::providers::Target {
            provider: self.platform.provider(&spec.provider)?,
            spec,
            credential: test.credential,
            reasoning: None,
            private: false,
        };
        let mut chunks = 0;
        let (answer, usage) = adapters::stream(
            &self.platform,
            &[target],
            json!([{"role": "user", "content": "Reply with exactly: connection works."}]),
            &self.shutdown.child_token(),
            |_, _| {
                chunks += 1;
                Ok(())
            },
        )
        .await?;
        Ok(json!({"success": !answer.is_empty(), "stream_chunks": chunks, "usage": usage}))
    }
}

async fn with<T: Send + 'static>(
    store: Arc<Mutex<Store>>,
    f: impl FnOnce(&Store) -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(move || {
        let store = store
            .lock()
            .map_err(|_| anyhow!("Local storage needs a restart."))?;
        f(&store)
    })
    .await?
}

/// Where local configuration was last found, so a moved executable still finds it.
fn configuration(store: &Store, root: &Path) -> Result<PathBuf> {
    if root.join(".env.local").exists() || root.join(".env").exists() {
        store.set("configuration_directory", root.to_string_lossy())?;
        return Ok(root.to_owned());
    }
    if std::env::var_os("OSCAR_CONFIG_DIR").is_some() {
        return Ok(root.to_owned());
    }
    Ok(store
        .get("configuration_directory", &root.to_string_lossy())
        .into())
}
