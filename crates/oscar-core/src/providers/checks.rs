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
/// Pause between requests, well under free per-minute limits.
const PAUSE: Duration = Duration::from_millis(2_500);
const SQUARE: &[u8] = include_bytes!("../../../../tests/attachments/square.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Works,
    RateLimited,
    AuthFailed,
    Unsupported,
    /// The provider wanted payment. Nothing further is tried on it.
    Billing,
    Failed,
}
impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Works => "works",
            Self::RateLimited => "rate-limited",
            Self::AuthFailed => "auth-failed",
            Self::Unsupported => "unsupported",
            Self::Billing => "billing",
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

pub fn classify(error: &anyhow::Error) -> Status {
    if rate_limited(error).is_some() {
        return Status::RateLimited;
    }
    let text = error.to_string().to_lowercase();
    if [
        "402",
        "billing",
        "payment",
        "insufficient balance",
        "insufficient credit",
        "add credits",
    ]
    .iter()
    .any(|w| text.contains(w))
    {
        Status::Billing
    } else if text.contains("401") || text.contains("403") || text.contains("check this credential")
    {
        Status::AuthFailed
    } else if [
        "404",
        "400",
        "422",
        "not support",
        "does not support",
        "not found",
        "invalid model",
    ]
    .iter()
    .any(|w| text.contains(w))
    {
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
        let result = async {
            for provider in self.all_providers()? {
                let conversational = provider.kind == Kind::Inference && provider.protocol.converses() && provider.enabled;
                if only.is_some_and(|p| p != provider.id) || !conversational || self.credentials(&provider.id)?.is_empty() {
                    continue;
                }
                crate::turn::stopped(cancel)?;
                if relist || self.listing_stale(&provider.id) {
                    progress(&format!("Updating {} models", provider.name));
                    let _ = self.discover(&provider.id, None).await;
                }
            }
            self.check(only, false, cancel, progress).await.map(|_| ())
        }
        .await;
        RUNNING.lock().unwrap().retain(|s| *s != scope);
        result
    }
    fn record(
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
    fn fresh(&self, model: &str) -> bool {
        let since = chrono::Utc::now().timestamp() - FRESH_FOR;
        self.store()
            .exists("SELECT 1 FROM model_checks WHERE model=? AND probe='chat' AND checked>? AND status NOT IN ('rate-limited','failed')", params![model, since])
            .unwrap_or(false)
    }
    /// Checks keys, then models, serially. `force` re-checks fresh results.
    pub async fn check(
        &self,
        only: Option<&str>,
        force: bool,
        cancel: &CancellationToken,
        progress: impl Fn(&str),
    ) -> Result<Report> {
        let mut report = Report::default();
        for provider in self.all_providers()? {
            let conversational = provider.kind == Kind::Inference
                && provider.protocol.converses()
                && provider.enabled;
            if only.is_some_and(|p| p != provider.id) || !conversational {
                continue;
            }
            let keys = self.credentials(&provider.id)?;
            if keys.is_empty() {
                continue;
            }
            progress(&format!("Checking {} keys", provider.name));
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
                continue;
            }
            let mut credential = healthy.remove(0);
            let mut candidates: Vec<_> = self
                .models(Some(&provider.id))?
                .into_iter()
                .filter(|m| m.enabled && m.spec.kind.as_deref().is_none_or(|k| k == "chat") && looks_like_chat(&m.spec))
                .filter(|m| self.free_here(&m.spec))
                .collect();
            // Models likeliest to be free on a billable provider go first.
            candidates.sort_by_key(|m| !m.spec.model.contains("flash") && !m.spec.free);
            let mut limited_in_a_row = 0;
            for model in candidates.into_iter().take(MODELS_PER_PROVIDER) {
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
                progress(&format!("Checking {}", model.spec.name));
                let mut target = Target {
                    spec: model.spec.clone(),
                    provider: provider.clone(),
                    credential: Some(credential.clone()),
                    reasoning: model.spec.reasoning.iter().find(|l| *l == "low").cloned(),
                    private: true,
                };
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
                target.spec.output = Some(400);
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
                let status = chat.as_ref().map_or_else(classify, |_| Status::Works);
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
                tokio::time::sleep(PAUSE).await;
            }
        }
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
        let stop = status == Status::Billing && super::routing::bills_free_accounts(provider);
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
    async fn probe_chat(&self, target: &Target, cancel: &CancellationToken) -> Result<f64> {
        let started = std::time::Instant::now();
        let messages = json!([{"role": "user", "content": "Reply with the single word: ready"}]);
        let (text, _) = adapters::stream(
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
        Ok(started.elapsed().as_secs_f64() * 1000.)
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
            |_, _| {},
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
pub fn looks_like_chat(spec: &super::Spec) -> bool {
    const NOT_CHAT: [&str; 16] = [
        "embed", "tts", "clip", "rerank", "retriever", "detector", "lyria", "banana", "imagen",
        "whisper", "transcrib", "prompt-guard", "prompt guard", "nemoguard", "-pii", "starcoder",
    ];
    let name = format!("{} {}", spec.model, spec.name).to_lowercase();
    !NOT_CHAT.iter().any(|w| name.contains(w))
}
