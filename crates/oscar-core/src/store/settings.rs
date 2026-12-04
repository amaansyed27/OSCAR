//! Owner preferences and small pieces of state.
use super::Store;
use crate::permission::Mode;
use crate::{action::SettingsPatch, domain::*};
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::{de::DeserializeOwned, Serialize};

pub const DEFAULT_MODEL: &str = "groq::openai/gpt-oss-20b";
/// Providers whose own published terms, read on 2026-11-26, rule out training on requests
/// and keep no content by default: console.groq.com/docs/legal/services-agreement and
/// ollama.com/privacy. The owner can change the list.
const BACKGROUND_PROVIDERS: [&str; 2] = ["groq", "ollama"];
const CONTEXT_SIZES: [usize; 3] = [8000, 16000, 32000];

/// Field names and text-typed numbers are the surface contract.
#[derive(Clone, Debug, Serialize)]
pub struct Settings {
    pub model: String,
    pub reasoning: String,
    /// How hard waterfalls think: off, auto or deep. A chosen model uses `reasoning`.
    pub waterfall_thinking: String,
    pub waterfall: Vec<Fallback>,
    pub waterfall_profiles: Vec<Waterfall>,
    pub spending_ceiling: String,
    pub search_mode: SearchMode,
    pub search_paid_credits: String,
    /// Which search provider web search uses; empty is the first with a key.
    pub search_provider: String,
    /// Sources OSCAR Search asks, comma-separated; empty turns it off.
    pub oscar_sources: String,
    /// The owner's own SearXNG, if they run one.
    pub searxng_url: String,
    pub personalization: Personalization,
    pub rich_ui: bool,
    pub theme: Theme,
    pub learn: bool,
    /// Lets approved free models learn and summarise between turns.
    pub background_models: bool,
    pub background_providers: Vec<String>,
    /// Move to another key of the same provider when one hits its rate limit.
    pub rotate_keys: bool,
    /// Most tokens background work may spend in a day.
    pub background_daily_tokens: usize,
    /// What OSCAR may spend and send in a day or month (Usage and limits).
    pub limits: crate::providers::limits::Limits,
    #[serde(rename = "inputTokens")]
    pub input_tokens: usize,
    /// How recall finds memories: by meaning with a local model, or by words alone.
    pub recall: Recall,
    /// How much tools may do without asking.
    pub permission_mode: crate::permission::Mode,
    /// How OSCAR listens: wake, listen, push or off. Stored now; voice arrives with Slice 13
    /// and nothing opens a microphone before then.
    pub mic_mode: String,
}

/// The semantic model in use, for the owner to see. Filled in by the runtime.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Recall {
    /// The model's name and revision; empty means word search only.
    pub model: String,
    pub folder: String,
    pub megabytes: f64,
    /// Why the model is not in use, when it was looked for and could not load.
    pub problem: String,
    pub memories_indexed: i64,
}

impl Settings {
    /// Dollars one answer may cost, when the owner set a limit.
    pub fn ceiling(&self) -> Option<f64> {
        self.spending_ceiling.parse().ok()
    }
}

impl Store {
    pub fn get(&self, key: &str, fallback: &str) -> String {
        self.db
            .query_row("SELECT value FROM settings WHERE key=?", [key], |r| {
                r.get(0)
            })
            .unwrap_or_else(|_| fallback.to_owned())
    }
    pub fn set(&self, key: &str, value: impl ToString) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO settings VALUES(?,?)",
            params![key, value.to_string()],
        )?;
        Ok(())
    }
    /// A setting that parses, or the fallback.
    pub fn value<T: std::str::FromStr>(&self, key: &str, fallback: T) -> T {
        self.get(key, "").parse().unwrap_or(fallback)
    }
    pub fn json<T: DeserializeOwned + Default>(&self, key: &str) -> T {
        serde_json::from_str(&self.get(key, "")).unwrap_or_default()
    }
    pub fn set_json(&self, key: &str, value: &impl Serialize) -> Result<()> {
        let text = serde_json::to_string(value)?;
        if text.len() > 12000 {
            return Err(anyhow!("Setting is too large."));
        }
        self.set(key, text)
    }
    pub fn settings(&self) -> Settings {
        let mut model = self.get("model", DEFAULT_MODEL);
        // Early versions stored bare Groq model names.
        if !model.contains("::") && !model.contains(':') {
            model = format!("groq::{model}");
        }
        Settings {
            model,
            reasoning: self.get("reasoning", "auto"),
            waterfall_thinking: self.get("waterfall_thinking", "auto"),
            waterfall: self.json("waterfall"),
            waterfall_profiles: self.json("waterfall_profiles"),
            spending_ceiling: self.get("spending_ceiling", ""),
            search_mode: self.value("search_mode", SearchMode::Auto),
            search_paid_credits: self.get("search_paid_credits", "0"),
            search_provider: self.get("search_provider", ""),
            oscar_sources: self.get("oscar_sources", crate::providers::oscar_search::DEFAULT),
            searxng_url: self.get("searxng_url", ""),
            personalization: self.json("personalization"),
            rich_ui: self.value("rich_ui", true),
            theme: self.value("theme", Theme::System),
            learn: self.value("learn", true),
            background_models: self.value("background_models", true),
            rotate_keys: self.value("rotate_keys", false),
            background_daily_tokens: self.value("background_daily_tokens", 60_000),
            limits: self.json("limits"),
            background_providers: match self.get("background_providers", "") {
                saved if saved.is_empty() => BACKGROUND_PROVIDERS.map(String::from).into(),
                saved => serde_json::from_str(&saved).unwrap_or_default(),
            },
            input_tokens: self.value("input_tokens", 16000),
            recall: Recall::default(),
            permission_mode: self.json("permission_mode"),
            mic_mode: self.get("mic_mode", "off"),
        }
    }
    /// A chosen model no longer falls back silently. Fallbacks saved the old way become a
    /// waterfall the owner can pick, so nothing they set up is lost.
    pub(super) fn fold_fallbacks(&self) -> Result<()> {
        let fallbacks: Vec<Fallback> = self.json("waterfall");
        if fallbacks.is_empty() {
            return Ok(());
        }
        let mut profiles: Vec<Waterfall> = self.json("waterfall_profiles");
        if !profiles.iter().any(|p| p.id == "fallbacks") {
            let mut models = vec![];
            let chosen = self.get("model", "");
            if chosen.contains("::") {
                models.push(Fallback {
                    model: chosen,
                    enabled: true,
                    credential: None,
                    reasoning: None,
                });
            }
            for f in fallbacks {
                if !models.iter().any(|m| m.model == f.model) {
                    models.push(f);
                }
            }
            profiles.push(Waterfall {
                id: "fallbacks".into(),
                name: "My fallbacks".into(),
                models,
            });
            self.set_json("waterfall_profiles", &profiles)?;
        }
        self.set_json("waterfall", &Vec::<Fallback>::new())
    }
    pub fn draft_attachments(&self) -> Vec<String> {
        self.json("draft_attachments")
    }
    /// Full access never outlives a restart: OSCAR starts again in the mode the owner had before.
    pub fn end_full_access(&self) -> Result<()> {
        if self.json::<Mode>("permission_mode") == Mode::Full {
            let before: Mode = self.json("permission_mode_before_full");
            let before = if before == Mode::Full {
                Mode::Secure
            } else {
                before
            };
            self.set_json("permission_mode", &before)?;
        }
        Ok(())
    }
    /// Applies every change or none of them.
    pub fn apply_settings(&self, patch: &SettingsPatch) -> Result<()> {
        patch.validate()?;
        self.transaction(|| {
            if let Some(v) = patch.search_mode {
                self.set("search_mode", v.as_str())?;
            }
            if let Some(v) = patch.theme {
                self.set("theme", v.as_str())?;
            }
            for (key, value) in [
                ("search_paid_credits", &patch.search_paid_credits),
                ("search_provider", &patch.search_provider),
                ("oscar_sources", &patch.oscar_sources),
                ("searxng_url", &patch.searxng_url),
                ("reasoning", &patch.reasoning),
                ("waterfall_thinking", &patch.waterfall_thinking),
                ("spending_ceiling", &patch.spending_ceiling),
                ("model", &patch.model),
                ("mic_mode", &patch.mic_mode),
            ] {
                if let Some(v) = value {
                    self.set(key, v)?;
                }
            }
            if let Some(v) = &patch.waterfall {
                self.set_json("waterfall", v)?;
            }
            if let Some(v) = &patch.waterfall_profiles {
                self.set_json("waterfall_profiles", v)?;
            }
            if let Some(v) = &patch.personalization {
                self.set_json("personalization", v)?;
            }
            if let Some(v) = patch.permission_mode {
                let now: Mode = self.json("permission_mode");
                if v == Mode::Full && now != Mode::Full {
                    // Full access lasts until OSCAR restarts; remember what to go back to.
                    self.set_json("permission_mode_before_full", &now)?;
                }
                self.set_json("permission_mode", &v)?;
            }
            if let Some(v) = patch.rich_ui {
                self.set("rich_ui", v)?;
            }
            if let Some(v) = patch.input_tokens {
                self.set("input_tokens", v)?;
            }
            if let Some(v) = patch.learn {
                self.set("learn", v)?;
            }
            if let Some(v) = &patch.limits {
                self.set_json("limits", v)?;
            }
            if let Some(v) = patch.background_daily_tokens {
                self.set("background_daily_tokens", v)?;
            }
            if let Some(v) = patch.rotate_keys {
                self.set("rotate_keys", v)?;
            }
            if let Some(v) = patch.background_models {
                self.set("background_models", v)?;
            }
            if let Some(v) = &patch.background_providers {
                self.set_json("background_providers", v)?;
            }
            if patch.learn == Some(false) || patch.background_models == Some(false) {
                // Turns waiting now are never sent later.
                self.db
                    .execute("UPDATE jobs SET state='disabled' WHERE state='pending'", [])?;
            }
            Ok(())
        })
    }
}

impl SettingsPatch {
    fn validate(&self) -> Result<()> {
        if let Some(v) = &self.spending_ceiling {
            if !v.is_empty() && !v.parse::<f64>().is_ok_and(|v| v.is_finite() && v >= 0.) {
                return Err(anyhow!("Spending ceiling must be a nonnegative number."));
            }
        }
        if let Some(v) = &self.limits {
            v.validate()?;
        }
        if self.background_daily_tokens.is_some_and(|n| n > 2_000_000) {
            return Err(anyhow!("Background work may use at most 2,000,000 tokens a day."));
        }
        if let Some(v) = &self.search_provider {
            if !["", "tavily", "brave", "exa", "oscar"].contains(&v.as_str()) {
                return Err(anyhow!("Search provider is Tavily, Brave, Exa or OSCAR Search."));
            }
        }
        if let Some(v) = &self.oscar_sources {
            let known = crate::providers::oscar_search::SOURCES;
            if v.split(',').map(str::trim).any(|s| !s.is_empty() && !known.contains(&s)) {
                return Err(anyhow!("OSCAR Search sources are {}.", known.join(", ")));
            }
        }
        if let Some(v) = &self.searxng_url {
            if !v.is_empty() {
                crate::providers::oscar_search::searxng_base(v)?;
            }
        }
        if let Some(v) = &self.search_paid_credits {
            if !v.parse::<usize>().is_ok_and(|v| v <= 3) {
                return Err(anyhow!("Search budget must be 0–3 credits."));
            }
        }
        if let Some(v) = &self.mic_mode {
            if !["wake", "listen", "push", "off"].contains(&v.as_str()) {
                return Err(anyhow!("Mic mode is wake word, always listening, push to talk or off."));
            }
        }
        if let Some(v) = &self.waterfall_thinking {
            if !["off", "auto", "deep"].contains(&v.as_str()) {
                return Err(anyhow!("Waterfall thinking is off, auto or deep."));
            }
        }
        if let Some(v) = &self.waterfall {
            if v.len() > 7 {
                return Err(anyhow!("Use at most seven fallbacks."));
            }
            if v.iter().any(|f| f.model.is_empty()) {
                return Err(anyhow!("Invalid fallback entry."));
            }
        }
        if let Some(v) = &self.waterfall_profiles {
            if v.len() > 12 || !v.iter().all(Waterfall::valid) {
                return Err(anyhow!("Invalid custom waterfall."));
            }
        }
        if self
            .input_tokens
            .is_some_and(|t| !CONTEXT_SIZES.contains(&t))
        {
            return Err(anyhow!("Invalid context size."));
        }
        Ok(())
    }
}

impl Waterfall {
    fn valid(&self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= 64
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 48
            && self.models.len() <= 8
            && self.models.iter().all(|m| !m.model.is_empty())
    }
}
