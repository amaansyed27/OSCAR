//! Which providers and models exist, and what is known about them.
use super::{
    credentials::CredentialSummary, network, Auth, Kind, Platform, Protocol, Provider, Spec, Thinking,
};
use crate::{
    action::{CustomModels, ModelForm, ProviderForm},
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
    /// Whether a priced model could be charged on a free-flagged key here.
    pub bills_free_accounts: bool,
    /// The account ID comes from the loader (CLOUDFLARE_ACCOUNT_ID); its value isn't sent.
    pub account_from_environment: bool,
    /// Whether Auto Free, Efficient and Super use this provider (a relay can be switched off).
    pub in_waterfalls: bool,
    /// Dev builds only: the key slot this run uses here, and whether it fell back to key 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_slot: Option<serde_json::Value>,
}

/// Read from the providers' own pages on 2026-11-26, unless marked otherwise.
fn data_policy(provider: &str) -> &'static str {
    match provider {
        "groq" => "Agreement bars training on requests. Content is not kept by default.",
        "ollama" => "Does not train on requests or store content after answering.",
        "gemini" => {
            "Unpaid use: Google may use content to improve products, and people may review it."
        }
        "openrouter" => "Follows your OpenRouter privacy setting. Background work asks for hosts that don't collect data.",
        "nvidia" => "Trial terms are reported to allow using content to improve products.",
        // Unofficial relays: nothing published that OSCAR could check (2026-12-03).
        "moonmath" | "apinex" | "orcarouter" | "infron" => "Unofficial relay. The owner says it doesn't sell data (2026-12-04); OSCAR checked no published policy.",
        _ => "No policy checked.",
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct CatalogModel {
    #[serde(flatten)]
    pub spec: Spec,
    pub enabled: bool,
    pub updated: String,
    /// Costs nothing through the owner's keys.
    pub free_here: bool,
    pub verified: bool,
    pub checks: Vec<super::Check>,
    pub quota: Option<Value>,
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
        // The old empty "Custom OpenAI/Anthropic-compatible" rows could never connect; the
        // owner adds real endpoints now. Gone unless something was set on them.
        for old in ["custom-openai", "custom-anthropic"] {
            self.store().db.execute(
                "DELETE FROM cloud_providers WHERE id=?1 AND json_extract(definition,'$.base')='' AND NOT EXISTS (SELECT 1 FROM cloud_credentials WHERE provider=?1) AND NOT EXISTS (SELECT 1 FROM cloud_models WHERE provider=?1)",
                [old],
            )?;
        }
        for name in ["openai/gpt-oss-20b", "openai/gpt-oss-120b"] {
            let mut m = Spec::manual("groq", name);
            m.context = Some(131072);
            m.output = Some(4000);
            m.vision = Some(false);
            m.streaming = Some(true);
            m.structured = Some(true);
            // Documented at console.groq.com/docs/tool-use for both models.
            m.tools = Some(true);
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
            .map(|p| self.with_environment(p))
            .ok_or_else(|| anyhow!("Provider not found."))
    }
    pub fn all_providers(&self) -> Result<Vec<Provider>> {
        Ok(self
            .stored_providers()?
            .into_iter()
            .map(|p| self.with_environment(p))
            .collect())
    }
    fn stored_providers(&self) -> Result<Vec<Provider>> {
        self.store().rows(
            "SELECT definition FROM cloud_providers ORDER BY rowid",
            [],
            decode,
        )
    }
    /// Options the loader holds and the stored provider leaves empty: Cloudflare's account
    /// ID from CLOUDFLARE_ACCOUNT_ID. Filled when read, never stored or shown.
    fn with_environment(&self, mut p: Provider) -> Provider {
        // An endpoint the owner added on this computer may be reached.
        if is_custom(&p.id) {
            network::allow_local(&p.base);
        }
        if p.protocol == Protocol::Cloudflare && p.account.is_empty() {
            if let Some(id) = self.env.get("CLOUDFLARE_ACCOUNT_ID").map(|v| v.trim()).filter(|v| plain(v) && !v.is_empty()) {
                p.account = id.to_owned();
            }
        }
        p
    }
    pub fn providers(&self) -> Result<Vec<ProviderSummary>> {
        self.stored_providers()?
            .into_iter()
            .map(|provider| {
                Ok(ProviderSummary {
                    account_from_environment: provider.protocol == Protocol::Cloudflare
                        && provider.account.is_empty()
                        && !self.with_environment(provider.clone()).account.is_empty(),
                    data_policy: data_policy(&provider.id),
                    in_waterfalls: self.in_waterfalls(&provider),
                    key_slot: match self.key_slot() {
                        Some(n) => self
                            .slot_key(&provider.id, n)?
                            .map(|(_, fell_back)| json!({"wanted": n, "using": if fell_back { 1 } else { n }})),
                        None => None,
                    },
                    bills_free_accounts: self.bills_free(&provider.id),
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
        // Rows first, then the lookups that lock the store again.
        let models: Vec<CatalogModel> = self.store().rows(
            "SELECT definition,enabled,updated FROM cloud_models WHERE ?1 IS NULL OR provider=?1 ORDER BY provider,enabled DESC,id",
            [provider],
            |r| {
                Ok(CatalogModel {
                    spec: decode(r)?,
                    enabled: r.get(1)?,
                    updated: r.get(2)?,
                    free_here: false,
                    verified: false,
                    checks: vec![],
                    quota: None,
                })
            },
        )?;
        let mut models = models;
        {
            for m in &mut models {
                m.free_here = self.free_here(&m.spec);
                m.checks = self.checks(&m.spec.id).unwrap_or_default();
                m.verified = m
                    .checks
                    .iter()
                    .any(|c| c.probe == "chat" && c.status == "works");
                m.quota = self.quota(&m.spec.id);
            }
        }
        Ok(models)
    }
    /// What the provider last said was left for this model, on any key.
    pub fn quota(&self, model: &str) -> Option<Value> {
        self.store()
            .row(
                "SELECT json_object('requests_left',requests_left,'requests_limit',requests_limit,'tokens_left',tokens_left,'tokens_limit',tokens_limit,'resets',resets,'updated',updated) FROM quota WHERE model=? ORDER BY updated DESC LIMIT 1",
                [model],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .flatten()
            .and_then(|t| serde_json::from_str(&t).ok())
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
                anyhow!("Model is disabled or unavailable. Turn it on in Settings → Models.")
            })
    }
    /// Saved models with no levels take their provider's documented ones, once at start, so
    /// they show without waiting for the next listing (no request is made).
    pub fn rederive_levels(&self) -> Result<()> {
        let protocols: HashMap<String, Protocol> = self.all_providers()?.into_iter().map(|p| (p.id, p.protocol)).collect();
        let s = self.store();
        let saved: Vec<(String, String)> = s.rows("SELECT id,definition FROM cloud_models", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        for (id, definition) in saved {
            let Ok(mut spec) = serde_json::from_str::<Spec>(&definition) else { continue };
            if !spec.reasoning.is_empty() || spec.reasoning_parameter.is_some() || spec.levels_source.is_some() {
                continue;
            }
            let protocol = protocols.get(&spec.provider).copied();
            if automatic(&mut spec, protocol) {
                s.db.execute("UPDATE cloud_models SET definition=? WHERE id=?", params![serde_json::to_string(&spec)?, id])?;
            }
        }
        Ok(())
    }
    /// The provider refused this thinking level for the model: it is no longer offered.
    pub fn drop_level(&self, model: &str, level: &str) -> Result<()> {
        let mut spec = self.spec(model)?;
        // The owner's own setting stays; the turn is still asked again without a level.
        if spec.thinking.is_some() {
            return Ok(());
        }
        // A guessed field refused: the model takes none of it.
        if super::levels::unconfirmed(spec.levels_source.as_deref()) {
            spec.reasoning.clear();
            spec.levels_source = Some("refused".into());
        }
        spec.reasoning.retain(|l| l != level);
        if spec.reasoning.is_empty() {
            spec.reasoning_parameter = None;
        }
        self.store().db.execute(
            "UPDATE cloud_models SET definition=? WHERE id=?",
            params![serde_json::to_string(&spec)?, model],
        )?;
        self.heal_reasoning()?;
        Ok(())
    }
    /// The owner's Thinking setting for a model: "auto" hands it back to OSCAR (docs, then the
    /// protocol's guess), anything else is kept as given and wins over every other source.
    pub(crate) fn set_hand(&self, spec: &mut Spec, provider: &Provider, t: &Thinking) -> Result<()> {
        if t.mode == "auto" {
            if spec.thinking.take().is_some() || spec.levels_source.as_deref() == Some("hand") {
                spec.reasoning.clear();
                spec.reasoning_parameter = None;
                spec.levels_source = None;
                automatic(spec, Some(provider.protocol));
            }
            return Ok(());
        }
        // Checked now, so a bad setting is refused rather than saved.
        super::levels::hand(provider.protocol, &t.mode, &t.levels, &t.field)?;
        spec.thinking = Some(t.clone());
        Ok(())
    }
    /// Sets one model's Thinking from Settings → Models.
    pub fn set_thinking(&self, id: &str, t: &Thinking) -> Result<Spec> {
        let mut spec = self.spec(id)?;
        let provider = self.provider(&spec.provider)?;
        self.set_hand(&mut spec, &provider, t)?;
        let enabled = self.store().exists("SELECT 1 FROM cloud_models WHERE id=? AND enabled=1", [id])?;
        self.persist(&spec, enabled)?;
        self.heal_reasoning()?;
        self.spec(id)
    }
    /// Whether Auto Free, Efficient and Super may use this provider: every provider but an
    /// unofficial relay the owner switched off (relays are on by default, owner 2026-12-04).
    pub fn in_waterfalls(&self, p: &Provider) -> bool {
        !p.is_relay() || self.store().get(&format!("relay_waterfalls:{}", p.id), "1") == "1"
    }
    pub fn set_relay_waterfalls(&self, id: &str, on: bool) -> Result<()> {
        if !self.provider(id)?.is_relay() {
            return Err(anyhow!("Only relays are kept out of waterfalls."));
        }
        self.store().set(&format!("relay_waterfalls:{id}"), if on { "1" } else { "0" })
    }
    /// Providers the automatic waterfalls leave out.
    pub fn kept_from_waterfalls(&self) -> Result<std::collections::HashSet<String>> {
        Ok(self.all_providers()?.into_iter().filter(|p| !self.in_waterfalls(p)).map(|p| p.id).collect())
    }
    pub fn persist(&self, spec: &Spec, enabled: bool) -> Result<()> {
        let mut spec = spec.clone();
        if let Some(t) = spec.thinking.clone() {
            let protocol = self.provider(&spec.provider)?.protocol;
            let (levels, parameter) = super::levels::hand(protocol, &t.mode, &t.levels, &t.field)?;
            spec.reasoning = levels;
            spec.reasoning_parameter = parameter;
            spec.levels_source = Some("hand".into());
        }
        let spec = &spec;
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
    /// Switches every chat model on or off: one provider's, or all of them. Embeddings and
    /// other kinds are left as they are.
    pub fn toggle_models(&self, provider: Option<&str>, enabled: bool) -> Result<usize> {
        Ok(self.store().db.execute(
            "UPDATE cloud_models SET enabled=?1 WHERE (?2 IS NULL OR provider=?2) AND coalesce(json_extract(definition,'$.kind'),'chat')='chat'",
            params![enabled, provider],
        )?)
    }
    pub fn save_provider(&self, form: &ProviderForm) -> Result<Provider> {
        let id = if form.id.is_empty() {
            format!("custom-{}", uuid::Uuid::new_v4())
        } else {
            form.id.clone()
        };
        // As stored: an account ID from the loader is not written into the database.
        let existing = self.stored_providers()?.into_iter().find(|p| p.id == id);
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
        let base = form.base.trim().trim_end_matches('/');
        // An endpoint the owner adds may be a server on this computer; shipped ones are cloud.
        let url = match network::loopback_url(base) {
            Some(url) if is_custom(&id) => url,
            _ => network::cloud_url(base)?,
        };
        if is_custom(&id) && form.name.trim().is_empty() {
            return Err(anyhow!("Give the endpoint a name."));
        }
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
        provider.name = truncate(form.name.trim(), 80);
        provider.base = base.into();
        provider.protocol = protocol;
        provider.auth = auth;
        self.write_provider(&provider)?;
        Ok(self.with_environment(provider))
    }
    /// What an endpoint lists, without keeping any of it: the owner picks from this.
    pub async fn list_models(&self, id: &str) -> Result<Vec<Value>> {
        let p = self.provider(id)?;
        let list = self.fetch_list(&p, None).await?;
        let known: Vec<String> = self.models(Some(id))?.into_iter().map(|m| m.spec.model).collect();
        let mut out: Vec<Value> = list
            .iter()
            .take(3000)
            .filter_map(|item| described(id, Some(p.protocol), item, &HashMap::new()))
            .filter(|s| s.kind.as_deref().is_none_or(|k| k == "chat"))
            .map(|s| json!({"model": s.model, "name": s.name, "context": s.context, "reasoning": s.reasoning, "levels_source": s.levels_source, "added": known.contains(&s.model)}))
            .collect();
        out.sort_by(|a, b| a["model"].as_str().cmp(&b["model"].as_str()));
        Ok(out)
    }
    /// A custom endpoint's models are exactly the ones the owner picked or added by ID.
    pub fn set_models(&self, form: &CustomModels) -> Result<Vec<Spec>> {
        if !is_custom(&form.provider) {
            return Err(anyhow!("Only your own endpoints take a hand-picked model list."));
        }
        let p = self.provider(&form.provider)?;
        // A server on this computer costs nothing per request.
        let local = network::loopback_url(&p.base).is_some().then_some(0.);
        if form.models.len() > 500 {
            return Err(anyhow!("At most 500 models per endpoint."));
        }
        let mut kept = vec![];
        for m in &form.models {
            let spec = self.register(&ModelForm {
                provider: form.provider.clone(),
                model: m.model.trim().to_owned(),
                context: m.context,
                // Automatic clears an earlier hand setting.
                thinking: Some(m.thinking.clone().unwrap_or_else(|| Thinking { mode: "auto".into(), ..Default::default() })),
                streaming: Some(true),
                input_price: local,
                output_price: local,
                ..Default::default()
            })?;
            kept.push(spec);
        }
        let ids: Vec<String> = kept.iter().map(|s| s.id.clone()).collect();
        let ids = serde_json::to_string(&ids)?;
        let s = self.store();
        s.db.execute(
            "DELETE FROM model_checks WHERE model IN (SELECT id FROM cloud_models WHERE provider=?1 AND id NOT IN (SELECT value FROM json_each(?2)))",
            params![form.provider, ids],
        )?;
        s.db.execute(
            "DELETE FROM cloud_models WHERE provider=?1 AND id NOT IN (SELECT value FROM json_each(?2))",
            params![form.provider, ids],
        )?;
        Ok(kept)
    }
    /// Deletes one of the owner's own endpoints with its keys and models.
    pub fn remove_provider(&self, id: &str) -> Result<()> {
        if !is_custom(id) {
            return Err(anyhow!("Only your own endpoints can be deleted."));
        }
        let s = self.store();
        s.transaction(|| {
            s.db.execute("DELETE FROM model_checks WHERE model IN (SELECT id FROM cloud_models WHERE provider=?)", [id])?;
            s.db.execute("DELETE FROM model_cooldowns WHERE credential IN (SELECT id FROM cloud_credentials WHERE provider=?)", [id])?;
            s.db.execute("DELETE FROM cloud_models WHERE provider=?", [id])?;
            s.db.execute("DELETE FROM cloud_credentials WHERE provider=?", [id])?;
            s.db.execute("DELETE FROM cloud_providers WHERE id=?", [id])?;
            Ok(())
        })
    }
    /// The model list an endpoint returns, as raw items.
    async fn fetch_list(&self, p: &Provider, credential: Option<&str>) -> Result<Vec<Value>> {
        if p.base.is_empty() {
            return Err(anyhow!("Set this provider's endpoint first."));
        }
        let url = discovery_url(p)?;
        let client = network::client_for(&url).await?;
        let (cid, key) = self.credential(&p.id, credential)?;
        let response = client
            .get(&url)
            .headers(self.headers(p, &key)?)
            .send()
            .await
            .map_err(|_| anyhow!("The endpoint could not be reached. Is it running?"))?;
        let status = response.status().as_u16();
        if cid != "anonymous" {
            self.record_status(&cid, status, 60)?;
        }
        if !(200..300).contains(&status) {
            return Err(anyhow!("Listing models returned HTTP {status}. Check the URL and key, or add a model by its ID."));
        }
        let raw: Value = serde_json::from_slice(&network::bounded(response, 8_000_000).await?)?;
        ["data", "models", "results", "result"]
            .iter()
            .find_map(|k| raw[k].as_array().cloned())
            .ok_or_else(|| anyhow!("The endpoint did not return a model list. Add a model by its ID."))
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
        if let Some(t) = &form.thinking {
            self.set_hand(&mut spec, &provider, t)?;
        }
        if spec.thinking.is_none() && spec.reasoning.is_empty() && spec.reasoning_parameter.is_none() && spec.levels_source.is_none() {
            automatic(&mut spec, Some(provider.protocol));
        }
        spec.free &= spec.input_price == Some(0.)
            && spec.output_price == Some(0.)
            && spec.model.ends_with(":free");
        self.persist(&spec, true)?;
        self.spec(&spec.id)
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
        // The owner's own endpoint keeps the models he picked: a listing only says it answers.
        if is_custom(id) {
            let listed = self.fetch_list(&p, credential).await?.len();
            let kept = self.store().number("SELECT count(*) FROM cloud_models WHERE provider=?", [id])?;
            return Ok(json!({"models": kept, "listed": listed, "removed": 0, "provider": id}));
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
        let mut listed: Vec<String> = vec![];
        for item in list.iter().take(3000) {
            let Some(mut spec) = described(id, Some(p.protocol), item, &known) else {
                continue;
            };
            listed.push(spec.id.clone());
            // Ollama lists neither context nor thinking; its show endpoint has both. Asked once
            // per model (a set parameter, even with no levels, means it was asked).
            if p.protocol == Protocol::Ollama && (spec.context.is_none() || spec.reasoning_parameter.is_none()) {
                if let Some(show) = self.ollama_show(&p, &key, &spec.model).await {
                    spec.context = spec.context.or_else(|| {
                        show["model_info"].as_object()?.iter().find(|(k, _)| k.ends_with("context_length")).and_then(|(_, v)| v.as_u64()).map(|n| n as usize)
                    });
                    let (levels, parameter) = super::levels::ollama(&show).unwrap_or((vec![], "ollama.think"));
                    spec.reasoning = levels;
                    spec.reasoning_parameter = Some(parameter.into());
                }
            }
            // The account ID stays with the loader, out of the stored evidence.
            let shown = if p.account.is_empty() { url.clone() } else { url.replace(&p.account, "{account}") };
            spec.evidence = format!(
                "{shown}; provider API metadata {}",
                chrono::Utc::now().to_rfc3339()
            );
            let chat = spec.kind.as_deref().is_none_or(|k| k == "chat");
            self.persist(&spec, chat)?;
            count += 1;
        }
        // A full list replaces the old one: what the provider no longer lists is gone.
        // Rows the owner registered by hand stay; choices on models still listed are kept.
        let removed = if list.len() < 3000 && !listed.is_empty() {
            self.drop_unlisted(id, &listed)?
        } else {
            0
        };
        Ok(json!({"models": count, "removed": removed, "provider": id}))
    }
    pub fn drop_unlisted(&self, provider: &str, listed: &[String]) -> Result<usize> {
        let listed = serde_json::to_string(listed)?;
        let s = self.store();
        s.db.execute(
            "DELETE FROM model_checks WHERE model IN (SELECT id FROM cloud_models WHERE provider=?1 AND id NOT IN (SELECT value FROM json_each(?2)) AND json_extract(definition,'$.evidence') NOT LIKE 'manual registration%')",
            params![provider, listed],
        )?;
        Ok(s.db.execute(
            "DELETE FROM cloud_models WHERE provider=?1 AND id NOT IN (SELECT value FROM json_each(?2)) AND json_extract(definition,'$.evidence') NOT LIKE 'manual registration%'",
            params![provider, listed],
        )?)
    }
}

impl Platform {
    /// Ollama's show endpoint: a model's context window and thinking, which its list lacks.
    async fn ollama_show(&self, p: &Provider, key: &str, model: &str) -> Option<Value> {
        let url = format!("{}/show", p.base);
        let client = network::client_for(&url).await.ok()?;
        let response = client
            .post(&url)
            .headers(self.headers(p, key).ok()?)
            .json(&json!({"model": model}))
            .send()
            .await
            .ok()?;
        serde_json::from_slice(&network::bounded(response, 2_000_000).await.ok()?).ok()
    }
}

/// One of the owner's own endpoints, made in Settings (each has its own generated id).
pub fn is_custom(id: &str) -> bool {
    id.starts_with("custom-") && !["custom-openai", "custom-anthropic"].contains(&id)
}

/// Short, single-line and safe to place in a header or URL option.
fn plain(value: &str) -> bool {
    value.len() <= 300 && !value.contains(['\r', '\n'])
}

fn reasoning_parameter(p: &Provider, parameter: &str) -> Result<String> {
    use Protocol::*;
    if let Some(path) = parameter.strip_prefix("field:") {
        if matches!(p.protocol, Bedrock | Replicate | Search | Restricted) {
            return Err(anyhow!("Reasoning parameter does not match this API protocol."));
        }
        return super::levels::custom_field(path);
    }
    let fits = match parameter {
        "thinking.budget" | "thinking.level" => p.protocol == Gemini,
        "thinking.adaptive" | "thinking.enabled" => p.protocol == Anthropic,
        "reasoning.effort" => p.protocol == Responses,
        "reasoning.effort.openrouter" => p.id == "openrouter",
        "ollama.think" => p.protocol == Ollama,
        "bedrock.thinking" => p.protocol == Bedrock,
        "reasoning_effort" => matches!(p.protocol, OpenAi | Cloudflare | Cohere),
        "chat_template_kwargs.enable_thinking" => matches!(p.protocol, OpenAi | Cloudflare),
        "zai.thinking" => p.protocol == OpenAi,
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
pub fn describe(provider: &str, item: &Value) -> Option<Spec> {
    described(provider, None, item, &HashMap::new())
}

/// No levels from a listing: the provider's documented ones, else (for a provider OSCAR has
/// no reader or table for) the protocol's usual field as a guess the check confirms.
/// True when it found any.
fn automatic(spec: &mut Spec, protocol: Option<Protocol>) -> bool {
    let (found, source) = match super::levels::documented(&spec.provider, &spec.model) {
        Some(found) => (found, None),
        None => match protocol.and_then(|p| super::levels::guess(&spec.provider, p)) {
            Some(found) => (found, Some("guess")),
            None => return false,
        },
    };
    spec.reasoning = found.0;
    spec.reasoning_parameter = Some(found.1.into());
    spec.levels_source = source.map(String::from);
    true
}

/// Gemini models and the thinkingLevel values each takes, from Google's thinking docs
/// (aistudio.google.com/docs/thinking, "Levels Supported", read 2026-12-03).
const GEMINI_LEVELS: [(&str, &[&str]); 13] = [
    ("gemini-4-carbon", &["low", "medium", "high"]),
    ("gemini-4-argon", &["low", "medium", "high"]),
    ("gemini-4-neon", &["low", "medium", "high", "xhigh"]),
    ("gemini-4-hydrogen", &["low", "medium", "high", "xhigh"]),
    ("gemini-3.8-flash", &["low", "medium", "high"]),
    ("gemini-3.6-flash", &["minimal", "low", "medium", "high"]),
    ("gemini-3.5-flash-lite", &["minimal", "low", "medium", "high"]),
    ("gemini-3.1-pro-preview", &["low", "medium", "high"]),
    ("gemini-3.1-flash-lite", &["minimal", "low", "medium", "high"]),
    ("gemini-3.1-flash-lite-image", &["minimal", "high"]),
    ("gemini-3-flash-preview", &["minimal", "low", "medium", "high"]),
    ("gemini-3-pro-preview", &["low", "high"]),
    ("gemini-robotics-er-2-preview", &["minimal", "low", "medium", "high"]),
];

/// A Gemini model's thinking levels and how they are sent. Google's model listing says
/// whether a model thinks (`thinking`); thinkingLevel is for Gemini 3 and later (earlier
/// models refuse it), thinkingBudget for 2.x. A 3+ model missing from the docs' table gets
/// the levels every 3+ model there takes. None: it doesn't think, or nothing says it does.
pub fn gemini_thinking(model: &str, thinks: Option<bool>) -> Option<(Vec<String>, &'static str)> {
    if thinks == Some(false) {
        return None;
    }
    let own = |levels: &[&str]| levels.iter().map(|l| l.to_string()).collect::<Vec<_>>();
    if let Some((_, levels)) = GEMINI_LEVELS
        .iter()
        .filter(|(name, _)| model == *name || model.starts_with(&format!("{name}-")))
        .max_by_key(|(name, _)| name.len())
    {
        return Some((own(levels), "thinking.level"));
    }
    let major: u32 = crate::text::re(r"^gemini-(\d+)").captures(model)?[1].parse().ok()?;
    match major {
        3.. => Some((own(&["low", "medium", "high"]), "thinking.level")),
        // 2.x thinkers take a budget; only the listing's own flag says one thinks.
        2 if thinks == Some(true) => Some((own(&["off", "low", "high"]), "thinking.budget")),
        _ => None,
    }
}

fn described(provider: &str, protocol: Option<Protocol>, item: &Value, known: &HashMap<String, Spec>) -> Option<Spec> {
    // Cloudflare's id is a UUID; requests name the model ("@cf/…"), and its task says the kind.
    let cloudflare = item["task"].is_object();
    let fields: &[&str] = if cloudflare { &["name"] } else { &["id", "name", "model"] };
    let model = fields
        .iter()
        .find_map(|k| item[*k].as_str())?
        .trim_start_matches("models/");
    if model.is_empty() || item["active"] == false {
        return None;
    }
    let mut spec = Spec::manual(provider, model);
    if let Some(old) = known.get(&spec.id) {
        spec = old.clone();
    }
    let size = |v: &Value| v.as_u64().map(|n| n as usize);
    let has = |list: &Value, name: &str| list.as_array().map(|a| a.iter().any(|v| v == name));
    // A negative price means "varies by request" (OpenRouter's routers): unknown, not free.
    let per_million = |v: &Value| {
        v.as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .or(v.as_f64())
            .filter(|n| *n >= 0.)
            .map(|n| n * 1_000_000.)
    };
    // Gemini's "name" is the resource path ("models/…"); its readable name is displayName.
    spec.name = item["displayName"]
        .as_str()
        .or(item["name"].as_str().filter(|n| !n.starts_with("models/")))
        .unwrap_or(model)
        .to_owned();
    if cloudflare {
        spec.name = model.rsplit('/').next().unwrap_or(model).to_owned();
        spec.kind = Some(
            match item["task"]["name"].as_str().unwrap_or_default() {
                "Text Generation" => "chat",
                "Text Embeddings" => "embedding",
                "Text-to-Image" => "image",
                "Automatic Speech Recognition" | "Text-to-Speech" => "audio",
                _ => "other",
            }
            .into(),
        );
        let property = |id: &str| {
            item["properties"].as_array().and_then(|a| {
                a.iter().find(|p| p["property_id"] == id).map(|p| p["value"].clone())
            })
        };
        let number = |v: Value| v.as_u64().or(v.as_str().and_then(|s| s.parse().ok()));
        spec.context = property("context_window").and_then(number).map(|n| n as usize).or(spec.context);
        if let Some(v) = property("function_calling") {
            spec.tools = Some(v == true || v == "true");
        }
        spec.streaming = Some(true);
    }
    spec.context = size(&item["context_window"])
        .or(size(&item["context_length"]))
        .or(size(&item["inputTokenLimit"]))
        .or(spec.context);
    spec.output = size(&item["max_completion_tokens"])
        .or(size(&item["top_provider"]["max_completion_tokens"]))
        .or(size(&item["outputTokenLimit"]))
        .or(spec.output);

    // Modalities say what goes in and what comes out (Groq, OpenRouter).
    let inputs = if item["input_modalities"].is_array() {
        &item["input_modalities"]
    } else {
        &item["architecture"]["input_modalities"]
    };
    let outputs = if item["output_modalities"].is_array() {
        &item["output_modalities"]
    } else {
        &item["architecture"]["output_modalities"]
    };
    if inputs.is_array() {
        spec.vision = has(inputs, "image");
    }
    if outputs.is_array() {
        spec.kind = Some(if has(outputs, "text") == Some(true) {
            "chat".into()
        } else if has(outputs, "image") == Some(true) {
            "image".into()
        } else {
            "audio".into()
        });
        spec.streaming = Some(true);
    }
    // NVIDIA states a type and some capabilities directly.
    if let Some(kind) = item["model_type"].as_str() {
        spec.kind = Some(if kind == "chat" { "chat" } else { kind }.into());
    }
    for (field, value) in [
        (&mut spec.tools, &item["supports_tools"]),
        (&mut spec.structured, &item["supports_structured_output"]),
    ] {
        if let Some(v) = value.as_bool() {
            *field = Some(v);
        }
    }
    // Gemini lists what each model can be called for.
    if let Some(methods) = item["supportedGenerationMethods"].as_array() {
        let generates = methods.iter().any(|m| m == "generateContent");
        let embeds = methods.iter().any(|m| m == "embedContent");
        spec.kind = Some(
            if generates {
                "chat"
            } else if embeds {
                "embedding"
            } else {
                "other"
            }
            .into(),
        );
        spec.streaming = Some(generates);
        // Its thinking levels, unless a refusal already taught OSCAR which ones it takes.
        if generates && spec.reasoning.is_empty() {
            if let Some((levels, parameter)) = gemini_thinking(model, item["thinking"].as_bool()) {
                spec.reasoning = levels;
                spec.reasoning_parameter = Some(parameter.into());
            }
        }
    }
    // Ollama lists capabilities.
    if let Some(caps) = item["capabilities"].as_array() {
        let can = |c: &str| Some(caps.iter().any(|v| v == c));
        spec.tools = can("tools");
        spec.vision = can("vision");
        spec.kind = Some(
            if can("completion") == Some(true) {
                "chat"
            } else {
                "other"
            }
            .into(),
        );
        spec.streaming = Some(true);
    }
    // Groq lists features.
    if let Some(features) = item["supported_features"].as_array() {
        let can = |c: &str| Some(features.iter().any(|v| v == c));
        spec.tools = can("tools");
        spec.structured = can("structured_outputs")
            .zip(can("json_mode"))
            .map(|(a, b)| a || b);
        if can("reasoning") == Some(true) && model.contains("gpt-oss") {
            spec.reasoning = vec!["low".into(), "medium".into(), "high".into()];
            spec.reasoning_parameter = Some("reasoning_effort".into());
        }
        // console.groq.com/docs/reasoning, read 2026-11-29: Qwen 3.8 27B takes these five.
        if model == "qwen/qwen3.8-27b" {
            spec.reasoning = ["none", "default", "low", "medium", "high"]
                .map(String::from)
                .into();
            spec.reasoning_parameter = Some("reasoning_effort".into());
        }
    }
    // Prices per token, where listed (Groq, OpenRouter).
    if item["pricing"].is_object() {
        spec.input_price = per_million(&item["pricing"]["prompt"]);
        spec.output_price = per_million(&item["pricing"]["completion"]);
    }
    if provider == "openrouter" {
        let parameters = &item["supported_parameters"];
        spec.tools = has(parameters, "tools");
        spec.structured = has(parameters, "response_format")
            .zip(has(parameters, "structured_outputs"))
            .map(|(a, b)| a || b);
        let (levels, parameter) = super::levels::openrouter(item).map_or((vec![], None), |(l, p)| (l, Some(p.to_owned())));
        spec.reasoning = levels;
        spec.reasoning_parameter = parameter;
    }
    // Elsewhere, a model the listing said nothing about takes its provider's documented levels.
    if spec.reasoning.is_empty() && spec.reasoning_parameter.is_none() && provider != "gemini" {
        if let Some((levels, parameter)) = super::levels::documented(provider, model) {
            spec.reasoning = levels;
            spec.reasoning_parameter = Some(parameter.into());
        }
    }
    // Any other provider: what its listing says about reasoning, else the protocol's guess.
    // A model the check already settled keeps what it found.
    if let Some(protocol) = protocol.filter(|_| !super::levels::DESCRIBED.contains(&provider)) {
        let open = spec.levels_source.is_none() || spec.levels_source.as_deref() == Some("guess");
        if open {
            if let Some((levels, parameter)) = super::levels::listed(item, protocol) {
                spec.reasoning = levels;
                spec.reasoning_parameter = Some(parameter.into());
                spec.levels_source = Some("listed".into());
            }
        }
        if spec.reasoning.is_empty() && spec.reasoning_parameter.is_none() && spec.levels_source.is_none() {
            automatic(&mut spec, Some(protocol));
        }
    }
    spec.free = spec.input_price == Some(0.) && spec.output_price == Some(0.);
    spec.free_verified_at = spec.free.then(|| chrono::Utc::now().timestamp());
    Some(spec)
}
