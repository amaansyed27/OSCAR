//! Work OSCAR does for itself between turns, on free models the owner approved.
use crate::{event::Event, providers::adapters, runtime::Runtime, store::Settings, text::count};
use anyhow::{anyhow, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use tokio_util::sync::CancellationToken;

/// Quiet time after a turn before background work starts.
const SETTLE_MS: i64 = 6_000;
/// Least time between background requests.
const PAUSE_MS: i64 = 30_000;
const OUTPUT_TOKENS: usize = 2200;

#[derive(Default, Serialize, Deserialize)]
struct Usage {
    day: String,
    tokens: usize,
    last: i64,
    /// When a provider asked background work to come back; nothing is asked before then.
    #[serde(default)]
    resume: i64,
}

impl Runtime {
    /// One unit of background work, yielding to the conversation.
    pub async fn maintain(&self) -> Result<()> {
        let now = chrono::Utc::now().timestamp_millis();
        let quiet = self
            .read(move |s| Ok(now - s.value("last_active", 0i64) >= SETTLE_MS))
            .await?;
        if !quiet {
            return Ok(());
        }
        self.maintain_now().await
    }
    /// As `maintain`, without waiting for a quiet moment.
    pub async fn maintain_now(&self) -> Result<()> {
        if self.answering()
            || self.shutdown.is_cancelled()
            || self.maintaining.swap(true, Ordering::SeqCst)
        {
            return Ok(());
        }
        let result = self.maintain_once().await;
        self.maintaining.store(false, Ordering::SeqCst);
        result
    }
    async fn maintain_once(&self) -> Result<()> {
        let cancel = self.begin_maintenance();
        let now = chrono::Utc::now().timestamp_millis();
        self.db(move |s| s.compact_if_due(now)).await?;
        if self.answering() || !self.may_spend(now).await? {
            return Ok(());
        }
        let settings = self.settings().await?;
        let worked = if settings.learn && self.read(|s| s.pending_jobs()).await? > 0 {
            self.learn(&cancel).await
        } else {
            self.summarise_oldest(&cancel).await
        };
        match worked {
            Ok(true) => self.emit(Event::Memory),
            Ok(false) => {}
            // Yielding to the owner, or waiting out a free tier's limit, is not a failure.
            Err(_) if cancel.is_cancelled() => {}
            Err(e) if adapters::rate_limited(&e).is_some() => {}
            Err(e) => {
                self.emit(Event::MaintenanceError {
                    message: "Memory learning is delayed. You can still use the conversation."
                        .into(),
                });
                return Err(e);
            }
        }
        Ok(())
    }
    async fn may_spend(&self, now: i64) -> Result<bool> {
        let settings = self.settings().await?;
        if !settings.background_models || self.platform.background_targets().is_err() {
            return Ok(false);
        }
        let pause = if self.platform.is_fixture() {
            0
        } else {
            PAUSE_MS
        };
        let daily = settings.background_daily_tokens;
        self.read(move |s| {
            let usage: Usage = s.json("background_usage");
            Ok(now - usage.last >= pause
                && now >= usage.resume
                && (usage.day != today() || usage.tokens < daily))
        })
        .await
    }
    async fn note_usage(&self, tokens: usize, rest: Option<u64>) -> Result<()> {
        self.db(move |s| {
            let mut usage: Usage = s.json("background_usage");
            if usage.day != today() {
                usage = Usage {
                    day: today(),
                    ..Default::default()
                };
            }
            usage.tokens += tokens;
            usage.last = chrono::Utc::now().timestamp_millis();
            if let Some(seconds) = rest {
                usage.resume = usage.resume.max(usage.last + seconds as i64 * 1000);
            }
            s.set_json("background_usage", &usage)
        })
        .await
    }
    /// Asks an approved free model for JSON. Tries another only if one fails.
    pub(crate) async fn ask<T: DeserializeOwned>(
        &self,
        instructions: &str,
        data: &Value,
        cancel: &CancellationToken,
    ) -> Result<T> {
        let data = data.to_string();
        let mut last = anyhow!("No approved free model is available.");
        let mut limited = None;
        let (mut tried, mut waits) = (0, vec![]);
        for mut target in self.platform.background_targets()?.into_iter().take(3) {
            tried += 1;
            crate::turn::stopped(cancel)?;
            target.spec.output = Some(OUTPUT_TOKENS);
            let messages = json!([
                {"role": "system", "content": instructions},
                {"role": "user", "content": data}
            ]);
            let answer = adapters::complete(&self.platform, &target, messages, cancel).await;
            // A refused or held request sent nothing the provider counted; it only restarts the pause.
            let rest = answer.as_ref().err().and_then(adapters::rate_limited);
            let spent = match &answer {
                Ok(text) => count(instructions) + count(&data) + count(text),
                Err(_) if rest.is_some() => 0,
                Err(_) => count(instructions) + count(&data),
            };
            self.note_usage(spent, None).await?;
            if let Some(r) = &rest {
                waits.push(r.seconds);
            }
            match answer {
                Ok(text) => match serde_json::from_str(unfenced(&text)) {
                    Ok(value) => return Ok(value),
                    Err(e) => last = e.into(),
                },
                Err(e) if adapters::rate_limited(&e).is_some() => limited = Some(e),
                Err(e) => last = e,
            }
        }
        // Learning pauses only when every model it tried is limited, and only for the shortest
        // wait among them; one resting model never stops the others.
        if tried > 0 && waits.len() == tried {
            self.note_usage(0, waits.iter().min().copied()).await?;
        }
        Err(limited.unwrap_or(last))
    }
}

impl Settings {
    /// Whether the owner lets this provider read personal conversation in the background.
    pub fn background_allows(&self, provider: &str) -> bool {
        self.background_models && self.background_providers.iter().any(|p| p == provider)
    }
}

fn today() -> String {
    chrono::Utc::now().date_naive().to_string()
}

fn unfenced(text: &str) -> &str {
    text.trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim()
}
