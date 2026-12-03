//! Access to intelligence the owner has connected: who provides it, what it can
//! do, what it costs, and how to speak its protocol.
pub mod adapters;
mod auth;
mod catalog;
pub use catalog::describe;
pub mod checks;
mod credentials;
pub mod levels;
pub mod limits;
pub mod network;
pub mod pool;
pub mod research;
pub mod routing;
pub(crate) mod oscar_search;
pub(crate) mod search;
pub mod searxng;
pub(crate) mod secure;
pub use checks::{Check, Report};
pub mod tools;
pub mod usage;
mod wire;

use crate::store::Store;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    OpenAi,
    Responses,
    Anthropic,
    Gemini,
    Cohere,
    Ollama,
    Bedrock,
    Replicate,
    Cloudflare,
    Search,
    /// A product whose terms exclude general conversation.
    Restricted,
}
impl Protocol {
    pub fn converses(self) -> bool {
        !matches!(self, Self::Search | Self::Restricted)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Auth {
    Bearer,
    AnthropicKey,
    GoogleKey,
    AzureKey,
    ApiKey,
    AccountToken,
    BedrockKeyOrIam,
    OauthProject,
    Configurable,
    RestrictedProduct,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Inference,
    Search,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base: String,
    pub protocol: Protocol,
    pub auth: Auth,
    pub kind: Kind,
    pub enabled: bool,
    /// Environment variable prefix that may hold keys.
    #[serde(default)]
    pub env: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub discovery: String,
    /// Documentation links and notes shown to the owner.
    #[serde(flatten)]
    pub about: serde_json::Map<String, Value>,
}

impl Provider {
    /// An unofficial relay reselling other providers' models (providers.json "relay").
    pub fn is_relay(&self) -> bool {
        self.about.get("relay") == Some(&Value::Bool(true))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spec {
    pub id: String,
    pub provider: String,
    pub model: String,
    pub name: String,
    pub context: Option<usize>,
    pub output: Option<usize>,
    pub vision: Option<bool>,
    pub tools: Option<bool>,
    pub structured: Option<bool>,
    pub streaming: Option<bool>,
    pub reasoning: Vec<String>,
    pub reasoning_parameter: Option<String>,
    pub input_price: Option<f64>,
    pub output_price: Option<f64>,
    pub free: bool,
    #[serde(default)]
    pub free_verified_at: Option<i64>,
    #[serde(default)]
    pub latency_ms: Option<f64>,
    pub quality: Option<f64>,
    #[serde(default)]
    pub task_quality: HashMap<String, f64>,
    #[serde(default)]
    pub task_evidence: String,
    /// chat, embedding, audio, image or safety. Unknown until a provider or a check says.
    #[serde(default)]
    pub kind: Option<String>,
    pub evidence: String,
    /// Where its thinking levels came from when OSCAR had to work them out: "guess" (the
    /// protocol's usual field), "listed" (a listing said it reasons), then what the model check
    /// found: "confirmed", "unconfirmed" or "refused". "hand" is the owner's own setting.
    #[serde(default)]
    pub levels_source: Option<String>,
    /// The owner's Thinking setting for this model. Wins over everything else.
    #[serde(default)]
    pub thinking: Option<Thinking>,
}

/// The owner's Thinking setting: none, offon, lmh or custom (named levels and a field).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Thinking {
    pub mode: String,
    #[serde(default)]
    pub levels: Vec<String>,
    #[serde(default)]
    pub field: String,
}
impl Spec {
    pub fn manual(provider: &str, model: &str) -> Self {
        Self {
            id: format!("{provider}::{model}"),
            provider: provider.into(),
            model: model.into(),
            name: model.into(),
            context: None,
            output: None,
            vision: None,
            tools: None,
            structured: None,
            streaming: None,
            reasoning: vec![],
            reasoning_parameter: None,
            input_price: None,
            output_price: None,
            free: false,
            free_verified_at: None,
            latency_ms: None,
            quality: None,
            task_quality: HashMap::new(),
            task_evidence: String::new(),
            kind: None,
            levels_source: None,
            thinking: None,
            evidence: "manual registration; limits/capabilities unknown until supplied or tested"
                .into(),
        }
    }
    /// Most tokens one reply may use.
    pub fn output_limit(&self) -> usize {
        self.output.unwrap_or(4000).min(16000)
    }
    /// Tokens of evidence this model can read while leaving room to answer.
    pub fn input_budget(&self) -> usize {
        self.context
            .unwrap_or(8192)
            .saturating_sub(self.output_limit() + 1024)
            .clamp(1024, 32000)
    }
}

/// One concrete way to answer: a model, its provider and how to run it.
#[derive(Clone, Debug)]
pub struct Target {
    pub spec: Spec,
    pub provider: Provider,
    pub credential: Option<String>,
    pub reasoning: Option<String>,
    /// Carries personal conversation in the background: refuse hosts that collect data.
    pub private: bool,
}

pub struct Platform {
    pub store: Arc<Mutex<Store>>,
    env: HashMap<String, String>,
}

impl Platform {
    pub fn new(root: &Path, store: Arc<Mutex<Store>>) -> Result<Arc<Self>> {
        let platform = Arc::new(Self {
            store,
            env: environment(root)?,
        });
        platform.seed_catalog()?;
        platform.relabel_checks()?;
        platform.rederive_levels()?;
        platform.seed_fixture()?;
        Ok(platform)
    }
    pub(crate) fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap()
    }
    /// The owner's Google OAuth client from the loader, if they put it there.
    pub(crate) fn google_client(&self) -> Option<crate::accounts::google::Client> {
        let id = self.env.get("OSCAR_GOOGLE_CLIENT_ID")?.trim().to_string();
        let secret = self.env.get("OSCAR_GOOGLE_CLIENT_SECRET")?.trim().to_string();
        (!id.is_empty() && !secret.is_empty()).then_some(crate::accounts::google::Client { id, secret })
    }
    /// The owner's GitHub OAuth app (GitHub's MCP server has no dynamic registration).
    pub(crate) fn github_client(&self) -> Option<crate::accounts::oauth::Preset> {
        let id = self.env.get("OSCAR_GITHUB_CLIENT_ID")?.trim().to_string();
        let secret = self.env.get("OSCAR_GITHUB_CLIENT_SECRET")?.trim().to_string();
        (!id.is_empty() && !secret.is_empty()).then(|| crate::accounts::oauth::Preset {
            id,
            secret,
            scopes: crate::accounts::oauth::github_scopes(),
        })
    }
    /// A local fake Google for tests (OSCAR_GOOGLE_BASE). Debug builds, loopback only.
    pub(crate) fn google_endpoints(&self) -> Option<crate::accounts::google::Endpoints> {
        let base = self.env.get("OSCAR_GOOGLE_BASE")?;
        crate::accounts::google::Endpoints::at(base).ok()
    }
    /// A local stand-in for skills.sh and GitHub archives (OSCAR_SKILLS_BASE). Debug, loopback.
    pub(crate) fn skills_base(&self) -> Option<crate::market::Bases> {
        crate::market::Bases::at(self.env.get("OSCAR_SKILLS_BASE")?).ok()
    }
    pub(crate) fn is_fixture(&self) -> bool {
        self.env.contains_key("OSCAR_FIXTURE_ENDPOINT")
    }
    /// True once at least one conversation provider can be reached.
    pub fn configured(&self) -> Result<bool> {
        Ok(self.all_providers()?.iter().any(|p| {
            p.kind == Kind::Inference
                && p.protocol.converses()
                && self.credential(&p.id, None).is_ok()
        }))
    }
    /// Debug builds may route a "fixture" provider to a local test server.
    /// Nothing else can ever reach a loopback address.
    fn seed_fixture(&self) -> Result<()> {
        let Some(endpoint) = self.env.get("OSCAR_FIXTURE_ENDPOINT") else {
            return Ok(());
        };
        if !cfg!(debug_assertions) {
            return Err(anyhow!("Test fixtures are available only in debug builds."));
        }
        network::allow_fixture(endpoint)?;
        let provider = Provider {
            id: "fixture".into(),
            name: "Fixture".into(),
            base: endpoint.trim_end_matches('/').into(),
            protocol: Protocol::OpenAi,
            auth: Auth::None,
            kind: Kind::Inference,
            enabled: true,
            env: String::new(),
            headers: BTreeMap::new(),
            account: String::new(),
            region: String::new(),
            discovery: String::new(),
            about: Default::default(),
        };
        self.write_provider(&provider)?;
        let mut spec = Spec::manual("fixture", "fixture");
        spec.context = Some(131072);
        spec.output = Some(4000);
        spec.streaming = Some(true);
        spec.structured = Some(true);
        spec.tools = Some(true);
        spec.input_price = Some(0.);
        spec.output_price = Some(0.);
        spec.free = true;
        spec.free_verified_at = Some(chrono::Utc::now().timestamp());
        self.persist(&spec, true)?;
        self.store().set("model", &spec.id)
    }
}

pub fn environment(root: &Path) -> Result<HashMap<String, String>> {
    let mut env: HashMap<_, _> = std::env::vars().collect();
    for name in [".env", ".env.local"] {
        let path = root.join(name);
        if path.exists() {
            for entry in dotenvy::from_path_iter(path)? {
                let (k, v) = entry?;
                env.insert(k, v);
            }
        }
    }
    // The run's own key slot (a test harness's OSCAR_KEY_SLOT=1) wins over the files.
    if let Ok(slot) = std::env::var("OSCAR_KEY_SLOT") {
        env.insert("OSCAR_KEY_SLOT".into(), slot);
    }
    Ok(env)
}
