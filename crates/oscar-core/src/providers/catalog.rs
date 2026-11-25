//! Which providers and models exist, and what is known about them.
use super::{
    credentials::CredentialSummary, network, Auth, Kind, Platform, Protocol, Provider, Spec,
};
use crate::{
    action::{ModelForm, ProviderForm},
    text::truncate,
};
use anyhow::{anyhow, Result};
use rusqlite::{params, Row};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct ProviderSummary {
    #[serde(flatten)]
    pub provider: Provider,
    pub credentials: Vec<CredentialSummary>,
    pub model_count: i64,
    /// What the provider publishes about content sent to it.
    pub data_policy: &'static str,
}

/// Read from the providers' own pages on 2026-11-26, unless marked otherwise.
fn data_policy(provider: &str) -> &'static str {
    match provider {
        "groq" => "Agreement bars training on requests. Content is not kept by default.",
        "ollama" => "Does not train on requests or store content after answering.",
        "gemini" => {
            "Unpaid use: Google may use content to improve products, and people may review it."
        }
        "openrouter" => "Depends on the host. OSCAR asks for hosts that do not collect data.",
        "nvidia" => "Trial terms are reported to allow using content to improve products.",
        _ => "No policy checked.",
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct CatalogModel {
    #[serde(flatten)]
    pub spec: Spec,
    pub enabled: bool,
    pub updated: String,
}

const ALLOWED_HEADERS: [&str; 10] = [
    "x-project-id",
    "openai-organization",
    "openai-project",
    "anthropic-version",
    "x-goog-user-project",
    "x-client-name",
    "x-region",
    "x-api-version",
    "http-referer",
    "x-title",
];
const REASONING_LEVELS: [&str; 9] = [
    "none", "minimal", "low", "medium", "high", "xhigh", "max", "on", "off",
];

fn decode<T: serde::de::DeserializeOwned>(r: &Row<'_>) -> rusqlite::Result<T> {
    let text: String = r.get(0)?;
    serde_json::from_str(&text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into())
    })
}

impl Platform {
    pub(super) fn seed_catalog(&self) -> Result<()> {
        let shipped: Vec<Provider> = serde_json::from_str(include_str!("providers.json"))?;
        for provider in shipped {
            self.store().db.execute(
                "INSERT OR IGNORE INTO cloud_providers VALUES(?,?)",
                params![provider.id, serde_json::to_string(&provider)?],
            )?;
            self.seed_credentials(&provider)?;
        }
        for name in ["openai/gpt-oss-20b", "openai/gpt-oss-120b"] {
            let mut m = Spec::manual("groq", name);
            m.context = Some(131072);
            m.output = Some(4000);
            m.vision = Some(false);
            m.streaming = Some(true);
            m.structured = Some(true);
            m.reasoning = vec!["low".into(), "medium".into(), "high".into()];
            m.reasoning_parameter = Some("reasoning_effort".into());
            m.evidence = "https://console.groq.com/docs/reasoning; Slice 01 live verified".into();
            self.store().db.execute(
                "INSERT OR IGNORE INTO cloud_models VALUES(?,?,?,1,datetime('now'))",
                params![m.id, m.provider, serde_json::to_string(&m)?],
            )?;
        }
        Ok(())
    }
    pub fn provider(&self, id: &str) -> Result<Provider> {
        self.store()
            .row(
                "SELECT definition FROM cloud_providers WHERE id=?",
                [id],
                decode,
            )?
            .ok_or_else(|| anyhow!("Provider not found."))
    }
    pub fn all_providers(&self) -> Result<Vec<Provider>> {
        self.store().rows(
            "SELECT definition FROM cloud_providers ORDER BY rowid",
            [],
            decode,
        )
    }
    pub fn providers(&self) -> Result<Vec<ProviderSummary>> {
        self.all_providers()?
            .into_iter()
            .map(|provider| {
                Ok(ProviderSummary {
                    data_policy: data_policy(&provider.id),
                    credentials: self.credentials(&provider.id)?,
                    model_count: self.store().number(
                        "SELECT count(*) FROM cloud_models WHERE provider=?",
                        [&provider.id],
                    )?,
                    provider,
                })
            })
            .collect()
    }
    pub(super) fn write_provider(&self, provider: &Provider) -> Result<()> {
        self.store().db.execute(
            "INSERT OR REPLACE INTO cloud_providers VALUES(?,?)",
            params![provider.id, serde_json::to_string(provider)?],
        )?;
        Ok(())
    }
    pub fn models(&self, provider: Option<&str>) -> Result<Vec<CatalogModel>> {
        self.store().rows(
            "SELECT definition,enabled,updated FROM cloud_models WHERE ?1 IS NULL OR provider=?1 ORDER BY provider,enabled DESC,id",
            [provider],
            |r| {
                Ok(CatalogModel {
                    spec: decode(r)?,
                    enabled: r.get(1)?,
                    updated: r.get(2)?,
                })
            },
        )
    }
    pub fn spec(&self, id: &str) -> Result<Spec> {
        let id = if id.contains("::") {
            id.to_owned()
        } else {
            format!("groq::{id}")
        };
        self.store()
            .row(
                "SELECT definition FROM cloud_models WHERE id=? AND enabled=1",
                [&id],
                decode,
            )?
            .ok_or_else(|| {
                anyhow!("Model is disabled or unavailable. Enable or register it in AI Providers.")
            })
    }
    pub fn persist(&self, spec: &Spec, enabled: bool) -> Result<()> {
        self.store().db.execute(
            "INSERT INTO cloud_models VALUES(?,?,?,?,datetime('now')) ON CONFLICT(id) DO UPDATE SET definition=excluded.definition,updated=excluded.updated",
            params![spec.id, spec.provider, serde_json::to_string(spec)?, enabled],
        )?;
        Ok(())
    }
    pub fn toggle_model(&self, id: &str, enabled: bool) -> Result<()> {
        self.store().db.execute(
            "UPDATE cloud_models SET enabled=? WHERE id=?",
            params![enabled, id],
        )?;
        Ok(())
    }
    pub fn save_provider(&self, form: &ProviderForm) -> Result<Provider> {
        let id = if form.id.is_empty() {
            format!("custom-{}", uuid::Uuid::new_v4())
        } else {
            form.id.clone()
        };
        let existing = self.provider(&id).ok();
        if id == "zai-coding"
            || existing
                .as_ref()
                .is_some_and(|p| p.protocol == Protocol::Restricted)
        {
            return Err(anyhow!(
                "Coding Plan access cannot be converted to general inference."
            ));
        }
        let protocol: Protocol = serde_json::from_value(json!(form.protocol))
            .ok()
            .filter(|p: &Protocol| p.converses())
            .ok_or_else(|| anyhow!("Choose a supported API protocol."))?;
        let base = form.base.trim_end_matches('/');
        let url = network::cloud_url(base)?;
        if let Some(old) = existing.as_ref().filter(|p| !p.base.is_empty()) {
            let moved = reqwest::Url::parse(&old.base)?.host_str() != url.host_str();
            if moved && !self.credentials(&id)?.is_empty() {
                return Err(anyhow!(
                    "Create a new provider to change the host while credentials exist."
                ));
            }
        }
        let auth = match &form.auth {
            Some(name) => serde_json::from_value(json!(name))
                .ok()
                .filter(|a| *a != Auth::RestrictedProduct)
                .ok_or_else(|| anyhow!("Unsupported authentication scheme."))?,
            None if protocol == Protocol::Anthropic => Auth::AnthropicKey,
            None => Auth::Bearer,
        };
        let mut provider = existing.unwrap_or_else(|| Provider {
            id: id.clone(),
            name: String::new(),
            base: String::new(),
            protocol,
            auth,
            kind: Kind::Inference,
            enabled: true,
            env: String::new(),
            headers: Default::default(),
            account: String::new(),
            region: String::new(),
            discovery: String::new(),
            about: Default::default(),
        });
        if let Some(headers) = &form.headers {
            if headers.len() > 8 {
                return Err(anyhow!("At most eight connection headers are allowed."));
            }
            for (name, value) in headers {
                if !ALLOWED_HEADERS.contains(&name.to_lowercase().as_str()) || !plain(value) {
                    return Err(anyhow!("Unsupported or unsafe connection header."));
                }
            }
            provider.headers = headers.clone();
        }
        for (field, value) in [
            (&mut provider.account, &form.account),
            (&mut provider.region, &form.region),
            (&mut provider.discovery, &form.discovery),
        ] {
            if let Some(v) = value {
                if !plain(v) {
                    return Err(anyhow!("Invalid connection option."));
                }
                *field = v.clone();
            }
        }
        for (key, value) in [("project", &form.project), ("location", &form.location)] {
            if let Some(v) = value {
                if !plain(v) {
                    return Err(anyhow!("Invalid connection option."));
                }
                provider.about.insert(key.into(), json!(v));
            }
        }
        provider.name = truncate(&form.name, 80);
        provider.base = base.into();
        provider.protocol = protocol;
        provider.auth = auth;
        self.write_provider(&provider)?;
        Ok(provider)
    }
    /// Owner-supplied facts about a model the provider does not describe.
    pub fn register(&self, form: &ModelForm) -> Result<Spec> {
        let provider = self.provider(&form.provider)?;
        if provider.protocol == Protocol::Restricted {
            return Err(anyhow!(
                "Restricted Coding Plan cannot be used for general conversation."
            ));
        }
        if form.model.is_empty()
            || form.model.len() > 200
            || form.model.contains(['\r', '\n', '?', '#', '%'])
            || form.model.split('/').any(|p| p == ".." || p == ".")
        {
            return Err(anyhow!("Invalid model identifier."));
        }
        let fresh = Spec::manual(&form.provider, &form.model);
        let mut spec = self
            .store()
            .row(
                "SELECT definition FROM cloud_models WHERE id=?",
                [&fresh.id],
                decode,
            )?
            .unwrap_or(fresh);
        if let Some(context) = form.context {
            if !(2048..=10_000_000).contains(&context) {
                return Err(anyhow!("Invalid context limit."));
            }
            spec.context = Some(context as usize);
        }
        spec.output = form.output.map(|n| n.min(200_000) as usize).or(spec.output);
        spec.vision = form.vision.or(spec.vision);
        spec.streaming = form.streaming.or(spec.streaming);
        spec.structured = form.structured.or(spec.structured);
        spec.tools = form.tools.or(spec.tools);
        if form.quality.is_some() {
            spec.quality = form.quality.filter(|n| (0.0..=100.0).contains(n));
        }
        if let Some(ratings) = &form.task_quality {
            if ratings.len() > 10 || form.evaluation_evidence.trim().is_empty() {
                return Err(anyhow!(
                    "Task ratings require evaluation evidence and at most ten tasks."
                ));
            }
            for (task, score) in ratings {
                if !super::routing::TASKS.contains(&task.as_str()) {
                    return Err(anyhow!("Unknown evaluation task."));
                }
                if !(0.0..=100.0).contains(score) {
                    return Err(anyhow!("Evaluation scores must be between zero and 100."));
                }
                spec.task_quality.insert(task.clone(), *score);
            }
            spec.task_evidence = truncate(&form.evaluation_evidence, 2000);
        }
        let price = |p: Option<f64>, old: Option<f64>| match p {
            Some(v) => Some(v).filter(|n| *n >= 0. && n.is_finite()),
            None => old,
        };
        spec.input_price = price(form.input_price, spec.input_price);
        spec.output_price = price(form.output_price, spec.output_price);
        if let Some(levels) = &form.reasoning {
            if levels
                .iter()
                .any(|l| !REASONING_LEVELS.contains(&l.as_str()))
            {
                return Err(anyhow!("Invalid reasoning option."));
            }
            spec.reasoning = levels.clone();
            spec.reasoning_parameter = if levels.is_empty() {
                None
            } else {
                Some(reasoning_parameter(&provider, &form.reasoning_parameter)?)
            };
        }
        spec.free &= spec.input_price == Some(0.)
            && spec.output_price == Some(0.)
            && spec.model.ends_with(":free");
        self.persist(&spec, true)?;
        Ok(spec)
    }
    pub async fn discover(&self, id: &str, credential: Option<&str>) -> Result<Value> {
        let p = self.provider(id)?;
        if p.protocol == Protocol::Restricted {
            return Err(anyhow!("Coding Plan is excluded from unrestricted chat."));
        }
        if p.base.is_empty() {
            return Err(anyhow!(
                "Set this provider's cloud endpoint and required project/account options first."
            ));
        }
        if ["bedrock", "vertex"].contains(&id) {
            return Err(anyhow!("Register a model with its documented limits. Account-specific catalog discovery is not available through this inference endpoint."));
        }
        if p.protocol == Protocol::Search {
            let usage = super::search::usage(self, id, credential).await?;
            return Ok(json!({"models": 0, "provider": id, "usage": usage}));
        }
        let url = discovery_url(&p)?;
        let client = network::client_for(&url).await?;
        let (cid, key) = self.credential(id, credential)?;
        let response = client
            .get(&url)
            .headers(self.headers(&p, &key)?)
            .send()
            .await
            .map_err(|_| anyhow!("Provider could not be reached."))?;
        let status = response.status().as_u16();
        self.record_status(&cid, status, 60)?;
        if !(200..300).contains(&status) {
            return Err(anyhow!("Model discovery returned HTTP {status}. Check this provider's connection options or register a model manually."));
        }
        let raw: Value = serde_json::from_slice(&network::bounded(response, 8_000_000).await?)?;
        let list = ["data", "models", "results", "result"]
            .iter()
            .find_map(|k| raw[k].as_array())
            .ok_or_else(|| {
                anyhow!("Provider did not return a model list. Use manual registration.")
            })?;
        let known: HashMap<String, Spec> = self
            .models(Some(id))?
            .into_iter()
            .map(|m| (m.spec.id.clone(), m.spec))
            .collect();
        let mut count = 0;
        for item in list.iter().take(3000) {
            let Some(mut spec) = described(id, item, &known) else {
                continue;
            };
            spec.evidence = format!(
                "{url}; provider API metadata {}",
                chrono::Utc::now().to_rfc3339()
            );
            self.persist(&spec, id == "groq")?;
            count += 1;
        }
        Ok(json!({"models": count, "provider": id}))
    }
}

/// Short, single-line and safe to place in a header or URL option.
fn plain(value: &str) -> bool {
    value.len() <= 300 && !value.contains(['\r', '\n'])
}

fn reasoning_parameter(p: &Provider, parameter: &str) -> Result<String> {
    use Protocol::*;
    let fits = match parameter {
        "thinking.budget" | "thinking.level" => p.protocol == Gemini,
        "thinking.adaptive" | "thinking.enabled" => p.protocol == Anthropic,
        "reasoning.effort" => p.protocol == Responses,
        "reasoning.effort.openrouter" => p.id == "openrouter",
        "ollama.think" => p.protocol == Ollama,
        "bedrock.thinking" => p.protocol == Bedrock,
        "reasoning_effort" => matches!(p.protocol, OpenAi | Cloudflare | Cohere),
        _ => {
            return Err(anyhow!(
                "Choose the provider's documented reasoning parameter."
            ))
        }
    };
    if !fits {
        return Err(anyhow!(
            "Reasoning parameter does not match this API protocol."
        ));
    }
    Ok(parameter.into())
}

fn discovery_url(p: &Provider) -> Result<String> {
    let path = match p.discovery.as_str() {
        "" if p.protocol == Protocol::Ollama => "tags",
        "" => "models",
        path => path,
    };
    if path.starts_with('/') || path.contains("..") || path.contains("://") {
        return Err(anyhow!("Discovery must be a relative API path."));
    }
    Ok(match p.protocol {
        _ if p.id == "cohere" => "https://api.cohere.com/v1/models".into(),
        Protocol::Cloudflare => format!("{}/accounts/{}/ai/models/search", p.base, p.account),
        _ => format!("{}/{path}", p.base),
    })
}

/// What a provider's own listing says about one model.
fn described(provider: &str, item: &Value, known: &HashMap<String, Spec>) -> Option<Spec> {
    let model = ["id", "name", "model"]
        .iter()
        .find_map(|k| item[k].as_str())?
        .trim_start_matches("models/");
    let generates = item["supportedGenerationMethods"]
        .as_array()
        .is_none_or(|methods| methods.iter().any(|m| m == "generateContent"));
    if model.is_empty() || !generates {
        return None;
    }
    let mut spec = Spec::manual(provider, model);
    if let Some(old) = known.get(&spec.id) {
        spec = old.clone();
    }
    let size = |v: &Value| v.as_u64().map(|n| n as usize);
    spec.name = item["name"].as_str().unwrap_or(model).to_owned();
    spec.context = size(&item["context_length"])
        .or(size(&item["inputTokenLimit"]))
        .or(spec.context);
    spec.output = size(&item["top_provider"]["max_completion_tokens"])
        .or(size(&item["outputTokenLimit"]))
        .or(spec.output);
    if provider == "openrouter" {
        let has = |list: &Value, name: &str| list.as_array().map(|a| a.iter().any(|v| v == name));
        let price = |k: &str| {
            item["pricing"][k]
                .as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .map(|n| n * 1_000_000.)
        };
        spec.vision = has(&item["architecture"]["input_modalities"], "image");
        spec.input_price = price("prompt");
        spec.output_price = price("completion");
        spec.free = spec.input_price == Some(0.)
            && spec.output_price == Some(0.)
            && model.ends_with(":free");
        spec.free_verified_at = spec.free.then(|| chrono::Utc::now().timestamp());
        let parameters = &item["supported_parameters"];
        spec.tools = has(parameters, "tools");
        spec.structured = has(parameters, "response_format")
            .zip(has(parameters, "structured_outputs"))
            .map(|(a, b)| a || b);
        if has(&item["architecture"]["output_modalities"], "text") == Some(true) {
            spec.streaming = Some(true);
        }
    }
    Some(spec)
}
