//! What each key has used and has left. Three sources, each labelled: a provider's own
//! headers or usage endpoint ("measured"), OSCAR's ledger of its own requests ("counted"),
//! and token figures OSCAR worked out itself ("estimated"). A key that is out of room is
//! set aside before the next request, not after a refusal.
use super::{network, Platform};
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};

/// How each provider tells a client about usage, checked live on 2026-11-27.
pub const MECHANISMS: &[(&str, &str)] = &[
    ("groq", "headers: x-ratelimit-* on every reply (requests per day, tokens per minute)"),
    ("openrouter", "endpoint: GET /api/v1/key (free-model requests per day); 20 requests a minute on :free models, not reported"),
    ("nvidia", "none: no limit headers or usage endpoint; OSCAR counts its own requests"),
    ("gemini", "none: limits shown only in AI Studio; OSCAR counts its own requests"),
    ("zai", "none: no limit headers or usage endpoint; OSCAR counts its own requests"),
    ("ollama", "endpoint: GET /api/usage and /api/balance (requests, tokens, USD)"),
    ("tavily", "endpoint: GET /usage (plan credits and key credits)"),
    ("cloudflare", "none: a free daily allowance of neurons; OSCAR works them out from tokens and the published rates"),
];

/// A limit a provider publishes but does not report. Kept with where and when it was read,
/// so a stale figure can be found and checked again. Nothing here is guessed: a provider or
/// model that is not listed shows "not published".
pub struct Published {
    pub provider: &'static str,
    /// The model's name at the provider, or a suffix starting with ':' for a family.
    pub model: &'static str,
    pub rpm: Option<i64>,
    pub rpd: Option<i64>,
    pub tpm: Option<i64>,
    pub tpd: Option<i64>,
    /// Cloudflare: neurons per million input and output tokens.
    pub neurons: Option<(i64, i64)>,
    pub note: &'static str,
    pub source: &'static str,
    pub read: &'static str,
}

const GROQ: &str = "https://console.groq.com/docs/rate-limits";
const OPENROUTER: &str = "https://openrouter.ai/docs/api-reference/limits";
const CF_PRICING: &str = "https://developers.cloudflare.com/workers-ai/platform/pricing/";
const fn groq(model: &'static str, rpm: i64, tpm: i64) -> Published {
    Published { provider: "groq", model, rpm: Some(rpm), rpd: Some(1000), tpm: Some(tpm), tpd: Some(200_000), neurons: None, note: "per model, per account", source: GROQ, read: "2026-12-02" }
}
const fn cloudflare(model: &'static str, input: i64, output: i64) -> Published {
    Published { provider: "cloudflare", model, rpm: Some(300), rpd: None, tpm: None, tpd: None, neurons: Some((input, output)), note: "300 requests a minute is the text-generation default", source: CF_PRICING, read: "2026-12-02" }
}
pub const PUBLISHED: &[Published] = &[
    groq("openai/gpt-oss-120b", 30, 8_000),
    groq("openai/gpt-oss-20b", 30, 8_000),
    groq("qwen/qwen3.8-27b", 30, 8_000),
    groq("openai/gpt-oss-safeguard-20b", 3, 2_000),
    Published { provider: "openrouter", model: ":free", rpm: Some(20), rpd: Some(50), tpm: None, tpd: None, neurons: None, note: "a day's 50 requests are shared by every free model; 1,000 once the account has bought 10 credits", source: OPENROUTER, read: "2026-12-02" },
    cloudflare("@cf/qwen/qwen3.8-27b", 40_909, 290_909),
    cloudflare("@cf/openai/gpt-oss-120b", 31_818, 68_182),
    cloudflare("@cf/openai/gpt-oss-20b", 18_182, 27_273),
    cloudflare("@cf/meta/llama-3.3-70b-instruct-fp8-fast", 26_668, 204_805),
    cloudflare("@cf/qwen/qwen3-30b-a3b-fp8", 4_625, 30_475),
];
/// Cloudflare's free allowance: neurons a day for the account, reset at 00:00 UTC.
pub const CLOUDFLARE_FREE_NEURONS: i64 = 10_000;

pub fn published(provider: &str, model: &str) -> Option<&'static Published> {
    PUBLISHED.iter().find(|p| {
        p.provider == provider
            && if p.model.starts_with(':') { model.ends_with(p.model) } else { model == p.model }
    })
}

/// Documented limits no provider reports, enforced from the ledger.
/// (provider, model suffix, requests per minute)
const LOCAL_LIMITS: &[(&str, &str, i64)] = &[("openrouter", ":free", 20)];

/// Seconds in a provider reset such as "1m26.4s", "592ms" or "2h0m0s".
pub fn reset_seconds(text: &str) -> Option<u64> {
    let mut total = 0f64;
    let mut number = String::new();
    let mut chars = text.trim().chars().peekable();
    let mut any = false;
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() || c == '.' {
            number.push(c);
            continue;
        }
        let value: f64 = number.parse().ok()?;
        number.clear();
        total += match c {
            'h' => value * 3600.,
            'm' if chars.peek() == Some(&'s') => {
                chars.next();
                value / 1000.
            }
            'm' => value * 60.,
            's' => value,
            _ => return None,
        };
        any = true;
    }
    if !number.is_empty() {
        total += number.parse::<f64>().ok()?;
        any = true;
    }
    any.then(|| total.ceil().max(1.) as u64)
}

/// Token counts a provider sent back, in any of the shapes the protocols use.
pub fn reported_tokens(usage: &Value) -> Option<(i64, i64)> {
    let n = |k: &str| usage[k].as_i64();
    let input = n("prompt_tokens")
        .or(n("input_tokens"))
        .or(n("promptTokenCount"))
        .or(n("prompt_eval_count"))?;
    let output = n("completion_tokens")
        .or(n("output_tokens"))
        .or(n("candidatesTokenCount"))
        .or(n("eval_count"))
        .unwrap_or(0);
    Some((input, output))
}

#[derive(Debug, Serialize)]
pub struct ModelUsage {
    pub model: String,
    /// OSCAR's own requests through this key.
    pub minute: i64,
    /// A documented per-minute limit the provider does not report, when there is one.
    pub minute_limit: Option<i64>,
    pub day: i64,
    pub limited_today: i64,
    pub tokens_in_today: i64,
    pub tokens_out_today: i64,
    /// Whether every token figure today came from the provider.
    pub tokens_measured: bool,
    /// What the provider's headers last said, when they say anything.
    pub reported: Option<Value>,
    pub cooldown_seconds: Option<u64>,
}

impl Platform {
    /// One request leaves a row as soon as the provider answers; tokens follow when known.
    pub fn ledger_open(
        &self,
        provider: &str,
        credential: &str,
        model: &str,
        status: u16,
        input_estimate: usize,
        retry: Option<u64>,
    ) -> Result<i64> {
        let s = self.store();
        s.db.execute(
            "INSERT INTO usage_ledger(at,provider,credential,model,status,input,output,measured,retry) VALUES(?,?,?,?,?,?,0,0,?)",
            params![chrono::Utc::now().timestamp(), provider, credential, model, status, input_estimate as i64, retry.map(|r| r as i64)],
        )?;
        Ok(s.db.last_insert_rowid())
    }
    /// The reply finished: record its token counts, measured when the provider sent them.
    pub fn ledger_close(&self, row: i64, usage: &Value, output_estimate: usize) -> Result<()> {
        crate::trace::done(row, usage);
        let (input, output, measured) = match reported_tokens(usage) {
            Some((i, o)) => (Some(i), o, true),
            None => (None, output_estimate as i64, false),
        };
        self.store().db.execute(
            "UPDATE usage_ledger SET input=coalesce(?2,input),output=?3,measured=?4 WHERE id=?1",
            params![row, input, output, measured],
        )?;
        Ok(())
    }
    /// Sets a key aside before it is refused: the provider said nothing is left, or OSCAR
    /// is at a documented limit the provider does not report.
    pub(crate) fn hold_if_spent(
        &self,
        credential: &str,
        provider: &str,
        model: &str,
        headers: &reqwest::header::HeaderMap,
    ) -> Result<()> {
        let text = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
        let left = |n: &str| text(n).and_then(|v| v.parse::<i64>().ok());
        for (remaining, reset) in [
            (
                "x-ratelimit-remaining-requests",
                "x-ratelimit-reset-requests",
            ),
            ("x-ratelimit-remaining-tokens", "x-ratelimit-reset-tokens"),
        ] {
            if left(remaining) == Some(0) {
                let wait = text(reset).and_then(reset_seconds).unwrap_or(60);
                self.record_limit(credential, model, wait)?;
            }
        }
        for (p, suffix, per_minute) in LOCAL_LIMITS {
            if provider == *p && model.ends_with(suffix) {
                let now = chrono::Utc::now().timestamp();
                let (count, oldest): (i64, Option<i64>) = self.store().db.query_row(
                    "SELECT count(*),min(at) FROM usage_ledger WHERE credential=?1 AND model LIKE ?2 AND at>?3",
                    params![credential, format!("%{suffix}"), now - 60],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                if count >= *per_minute {
                    let wait = (oldest.unwrap_or(now) + 61 - now).max(1) as u64;
                    self.record_limit(credential, model, wait)?;
                }
            }
        }
        Ok(())
    }
    fn models_used(&self, provider: &str, credential: &str) -> Result<Vec<ModelUsage>> {
        let now = chrono::Utc::now().timestamp();
        let day_start = now - now.rem_euclid(86_400);
        let rows: Vec<(String, i64, i64, i64, i64, i64, i64)> = self.store().rows(
            "SELECT model, sum(at>?2), sum(at>=?3), sum(at>=?3 AND status=429), sum(CASE WHEN at>=?3 AND status<400 THEN input END), sum(CASE WHEN at>=?3 AND status<400 THEN output END), min(CASE WHEN at>=?3 AND status<400 THEN measured END) FROM usage_ledger WHERE credential=?1 AND provider=?4 GROUP BY model ORDER BY max(at) DESC",
            params![credential, now - 60, day_start, provider],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, Option<i64>>(4)?.unwrap_or(0), r.get::<_, Option<i64>>(5)?.unwrap_or(0), r.get::<_, Option<i64>>(6)?.unwrap_or(1))),
        )?;
        Ok(rows
            .into_iter()
            .map(
                |(model, minute, day, limited, tin, tout, measured)| ModelUsage {
                    reported: self.reported_quota(credential, &model),
                    cooldown_seconds: self.limit_left(credential, &model),
                    minute_limit: LOCAL_LIMITS
                        .iter()
                        .find(|(p, suffix, _)| *p == provider && model.ends_with(suffix))
                        .map(|(_, _, n)| *n),
                    model,
                    minute,
                    day,
                    limited_today: limited,
                    tokens_in_today: tin,
                    tokens_out_today: tout,
                    tokens_measured: measured == 1,
                },
            )
            .collect())
    }
    fn reported_quota(&self, credential: &str, model: &str) -> Option<Value> {
        self.store()
            .row(
                "SELECT json_object('requests_left',requests_left,'requests_limit',requests_limit,'tokens_left',tokens_left,'tokens_limit',tokens_limit,'resets',resets,'updated',updated) FROM quota WHERE credential=? AND model=?",
                params![credential, model],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .flatten()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            // Once its window has reset the figure is history, not "what is left".
            .filter(|q| {
                let updated = q["updated"].as_i64().unwrap_or_default();
                let window = q["resets"].as_str().and_then(reset_seconds).unwrap_or(86_400);
                updated + window as i64 > chrono::Utc::now().timestamp()
            })
    }
    /// The key in use's (key 1, or this dev run's slot) use of each enabled chat model against its limits: requests and tokens per
    /// minute and per day. A limit comes from the provider's headers, else the published
    /// table, else it is "not published" (null). Use is the provider's own count where its
    /// headers give one, else OSCAR's ledger.
    pub fn limits(&self, provider: &str) -> Result<Value> {
        let key = match self.key_in_use(provider)? {
            Some(k) => k,
            None => match self.credentials(provider)?.into_iter().next() {
                Some(k) => k.id,
                None => "anonymous".into(),
            },
        };
        let now = chrono::Utc::now().timestamp();
        let day = now - now.rem_euclid(86_400);
        let used: std::collections::HashMap<String, (i64, i64, i64, i64, i64, i64)> = self
            .store()
            .rows(
                "SELECT model, sum(at>?2), sum(at>=?3), coalesce(sum(CASE WHEN at>?2 AND status<400 THEN input+output END),0), coalesce(sum(CASE WHEN at>=?3 AND status<400 THEN input+output END),0), coalesce(sum(CASE WHEN at>=?3 AND status<400 THEN input END),0), coalesce(sum(CASE WHEN at>=?3 AND status<400 THEN output END),0) FROM usage_ledger WHERE credential=?1 AND provider=?4 GROUP BY model",
                params![key, now - 60, day, provider],
                |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))),
            )?
            .into_iter()
            .collect();
        let mut neurons_today = 0f64;
        let mut rows = vec![];
        for m in self.models(Some(provider))? {
            if !m.enabled || m.spec.kind.as_deref().is_some_and(|k| k != "chat") {
                continue;
            }
            let (rpm, rpd, tpm, tpd, tin, tout) = used.get(&m.spec.id).copied().unwrap_or_default();
            let docs = published(provider, &m.spec.model);
            let mut limit = json!({
                "rpm": docs.and_then(|d| d.rpm), "rpd": docs.and_then(|d| d.rpd),
                "tpm": docs.and_then(|d| d.tpm), "tpd": docs.and_then(|d| d.tpd),
            });
            let mut source = json!({});
            for k in ["rpm", "rpd", "tpm", "tpd"] {
                if !limit[k].is_null() {
                    source[k] = json!("docs");
                }
            }
            let mut use_ = json!({"rpm": rpm, "rpd": rpd, "tpm": tpm, "tpd": tpd});
            // Groq's headers: requests are per day, tokens per minute.
            if let (Some(q), "groq") = (self.reported_quota(&key, &m.spec.id), provider) {
                for (count, left, max) in [("rpd", "requests_left", "requests_limit"), ("tpm", "tokens_left", "tokens_limit")] {
                    if let (Some(l), Some(n)) = (q[left].as_i64(), q[max].as_i64()) {
                        limit[count] = json!(n);
                        use_[count] = json!((n - l).max(0));
                        source[count] = json!("headers");
                    }
                }
            }
            let neurons = docs.and_then(|d| d.neurons).map(|(i, o)| {
                let n = (tin as f64 * i as f64 + tout as f64 * o as f64) / 1e6;
                neurons_today += n;
                json!({"today": n.round() as i64, "perMillionIn": i, "perMillionOut": o})
            });
            rows.push(json!({
                "id": m.spec.id, "name": m.spec.name, "used": use_, "limit": limit, "source": source,
                "neurons": neurons, "note": docs.map(|d| d.note),
                "docs": docs.map(|d| json!({"url": d.source, "read": d.read})),
                "active": rpd > 0,
            }));
        }
        rows.sort_by_key(|r| (!r["active"].as_bool().unwrap_or(false), r["docs"].is_null(), r["name"].as_str().unwrap_or("").to_lowercase()));
        let nickname = self.credentials(provider)?.into_iter().find(|k| k.id == key).map(|k| k.nickname);
        Ok(json!({
            "key": nickname,
            "models": rows,
            "neurons": (provider == "cloudflare").then(|| json!({
                "used": neurons_today.round() as i64, "limit": CLOUDFLARE_FREE_NEURONS, "reset": "00:00 UTC",
                "source": CF_PRICING, "read": "2026-12-02",
            })),
        }))
    }
    /// Every provider with a key: how it reports usage, each key's use, and the last report.
    pub fn usage(&self) -> Result<Value> {
        let reports: Value = self.store().json("usage_reports");
        let mut out = vec![];
        for p in self.all_providers()? {
            let keys = self.credentials(&p.id)?;
            let now = chrono::Utc::now().timestamp();
            let mut listed = vec![];
            // A provider without keys (local, or a test server) still shows what OSCAR sent it.
            if keys.is_empty() {
                let models = self.models_used(&p.id, "anonymous")?;
                if models.is_empty() {
                    continue;
                }
                listed.push(json!({"id": "anonymous", "nickname": "No key", "enabled": true, "models": models}));
            }
            for k in keys {
                listed.push(json!({
                    "id": k.id,
                    "nickname": k.nickname,
                    "enabled": k.enabled == 1,
                    "freeAccount": k.free_account,
                    "rejected": k.last_error.is_some() && k.cooldown_until > now,
                    "cooldownSeconds": (k.cooldown_until > now).then(|| k.cooldown_until - now),
                    "models": self.models_used(&p.id, &k.id)?,
                }));
            }
            let mechanism = MECHANISMS
                .iter()
                .find(|(id, _)| *id == p.id)
                .map(|(_, m)| *m);
            out.push(json!({
                "provider": p.id,
                "name": p.name,
                "mechanism": mechanism.unwrap_or("not researched: OSCAR counts its own requests"),
                "keys": listed,
                "report": reports.get(&p.id).cloned().unwrap_or(Value::Null),
                "limits": self.limits(&p.id)?,
            }));
        }
        Ok(json!(out))
    }
    /// Asks a provider with a usage endpoint what it has recorded. Numbers only are kept.
    pub async fn refresh_usage(&self, provider: &str) -> Result<Value> {
        let reports: Value = self.store().json("usage_reports");
        let last = reports[provider]["fetched"].as_i64().unwrap_or(0);
        if chrono::Utc::now().timestamp() - last < 60 {
            return Ok(reports[provider].clone());
        }
        let urls: &[&str] = match provider {
            "openrouter" => &["https://openrouter.ai/api/v1/key"],
            "ollama" => &[
                "https://ollama.com/api/usage?range=24h",
                "https://ollama.com/api/balance",
            ],
            "tavily" => &["https://api.tavily.com/usage"],
            _ => {
                return Err(anyhow!(
                    "This provider has no usage endpoint; OSCAR counts its own requests."
                ))
            }
        };
        let (cid, key) = self.credential(provider, None)?;
        let mut report = json!({"fetched": chrono::Utc::now().timestamp(), "measured": true});
        for url in urls {
            let response = network::client_for(url)
                .await?
                .get(*url)
                .bearer_auth(&key)
                .send()
                .await
                .map_err(|_| anyhow!("The usage endpoint could not be reached."))?;
            let status = response.status().as_u16();
            self.record_status(&cid, status, 60)?;
            if status != 200 {
                return Err(anyhow!("The usage endpoint returned HTTP {status}."));
            }
            let body: Value = serde_json::from_slice(&network::bounded(response, 200_000).await?)?;
            let part = url
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .split('?')
                .next()
                .unwrap_or_default();
            report[part] = numbers_only(&body);
        }
        if provider == "openrouter" {
            self.hold_free_models_if_spent(
                &cid,
                &report["key"]["data"]["free_model_daily_requests"],
            )?;
        }
        // Hourly buckets are dropped; the totals are what the bars show.
        if let Some(usage) = report["usage"].as_object_mut() {
            usage.remove("buckets");
        }
        let mut reports: Value = self.store().json("usage_reports");
        reports[provider] = report.clone();
        self.store().set_json("usage_reports", &reports)?;
        Ok(report)
    }
    /// OpenRouter says no free-model requests are left today: every :free model waits.
    fn hold_free_models_if_spent(&self, credential: &str, daily: &Value) -> Result<()> {
        if daily["remaining"].as_i64() != Some(0) {
            return Ok(());
        }
        let now = chrono::Utc::now().timestamp();
        let wait = (86_400 - now.rem_euclid(86_400)) as u64;
        for m in self.models(Some("openrouter"))? {
            if m.spec.id.ends_with(":free") {
                self.record_limit(credential, &m.spec.id, wait)?;
            }
        }
        Ok(())
    }
}

/// Keeps numbers, flags and short words; drops labels, names and anything long, which can
/// carry a masked key or personal data.
fn numbers_only(v: &Value) -> Value {
    match v {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| !matches!(k.as_str(), "label" | "name" | "email" | "user" | "id"))
                .map(|(k, v)| (k.clone(), numbers_only(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().take(60).map(numbers_only).collect()),
        Value::String(s) if s.len() <= 32 && !s.contains(' ') => v.clone(),
        Value::String(_) => Value::Null,
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{action::CredentialForm, store::Store};
    use reqwest::header::{HeaderMap, HeaderValue};

    fn platform(d: &tempfile::TempDir) -> std::sync::Arc<Platform> {
        let store = Store::open(&d.path().join("oscar.sqlite")).unwrap();
        Platform::new(d.path(), std::sync::Arc::new(std::sync::Mutex::new(store))).unwrap()
    }
    fn key(p: &Platform, provider: &str, secret: &str) -> String {
        p.save_credential(&CredentialForm {
            id: None,
            provider: provider.into(),
            nickname: "test".into(),
            secret: secret.into(),
        })
        .unwrap()
    }

    fn add(p: &Platform, provider: &str, model: &str) -> String {
        let spec = crate::providers::Spec::manual(provider, model);
        p.store().db.execute(
            "INSERT OR REPLACE INTO cloud_models(id,provider,definition,enabled,updated) VALUES(?,?,?,1,'now')",
            params![spec.id, provider, serde_json::to_string(&spec).unwrap()],
        ).unwrap();
        spec.id
    }

    #[test]
    fn limits_come_from_headers_then_the_docs_and_never_from_a_guess() {
        let d = tempfile::tempdir().unwrap();
        let p = platform(&d);
        let id = key(&p, "groq", "test-secret-0009");
        let known = add(&p, "groq", "openai/gpt-oss-120b");
        let unknown = add(&p, "groq", "someone/unlisted-model");
        let row = p.ledger_open("groq", &id, &known, 200, 100, None).unwrap();
        p.ledger_close(row, &json!({"prompt_tokens": 100, "completion_tokens": 20}), 0).unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("x-ratelimit-remaining-requests", HeaderValue::from_static("990"));
        headers.insert("x-ratelimit-limit-requests", HeaderValue::from_static("1000"));
        headers.insert("x-ratelimit-reset-requests", HeaderValue::from_static("1h"));
        p.record_quota(&id, &known, &headers).unwrap();
        let out = p.limits("groq").unwrap();
        let rows = out["models"].as_array().unwrap();
        let k = rows.iter().find(|r| r["id"] == known.as_str()).unwrap();
        assert_eq!(k["limit"]["rpd"], 1000);
        assert_eq!(k["used"]["rpd"], 10, "the provider's own count");
        assert_eq!(k["source"]["rpd"], "headers");
        assert_eq!(k["limit"]["tpd"], 200_000);
        assert_eq!(k["source"]["tpd"], "docs");
        assert_eq!(k["used"]["tpd"], 120);
        assert_eq!(k["docs"]["read"], "2026-12-02");
        let u = rows.iter().find(|r| r["id"] == unknown.as_str()).unwrap();
        for f in ["rpm", "rpd", "tpm", "tpd"] {
            assert!(u["limit"][f].is_null(), "{f} is not published");
        }
        assert_eq!(rows[0]["id"], known.as_str(), "models in use come first");
    }

    #[test]
    fn cloudflare_counts_neurons_from_tokens() {
        let d = tempfile::tempdir().unwrap();
        let p = platform(&d);
        let model = add(&p, "cloudflare", "@cf/openai/gpt-oss-20b");
        let row = p.ledger_open("cloudflare", "anonymous", &model, 200, 0, None).unwrap();
        p.ledger_close(row, &json!({"prompt_tokens": 1000, "completion_tokens": 1000}), 0).unwrap();
        let out = p.limits("cloudflare").unwrap();
        // 1000 × 18,182 / 1M + 1000 × 27,273 / 1M = 45.5 neurons.
        assert_eq!(out["models"][0]["neurons"]["today"], 45);
        assert_eq!(out["neurons"]["used"], 45);
        assert_eq!(out["neurons"]["limit"], 10_000);
    }

    #[test]
    fn a_key_the_provider_says_is_spent_waits_before_it_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let p = platform(&d);
        let id = key(&p, "groq", "test-secret-0001");
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-ratelimit-remaining-requests",
            HeaderValue::from_static("0"),
        );
        headers.insert(
            "x-ratelimit-reset-requests",
            HeaderValue::from_static("2m3s"),
        );
        p.hold_if_spent(&id, "groq", "groq::openai/gpt-oss-20b", &headers)
            .unwrap();
        assert!(
            p.credential_for("groq", None, Some("groq::openai/gpt-oss-20b"))
                .is_err(),
            "the spent model is skipped"
        );
        let left = p.limit_left(&id, "groq::openai/gpt-oss-20b").unwrap();
        assert!((120..=123).contains(&left), "{left}");
        assert!(
            p.credential_for("groq", None, Some("groq::qwen/qwen3-32b"))
                .is_ok(),
            "other models keep their own limits"
        );
        headers.insert(
            "x-ratelimit-remaining-requests",
            HeaderValue::from_static("5"),
        );
        p.hold_if_spent(&id, "groq", "groq::qwen/qwen3-32b", &headers)
            .unwrap();
        assert!(p
            .credential_for("groq", None, Some("groq::qwen/qwen3-32b"))
            .is_ok());
    }

    #[test]
    fn openrouter_free_models_stop_at_twenty_a_minute_from_the_ledger() {
        let d = tempfile::tempdir().unwrap();
        let p = platform(&d);
        let id = key(&p, "openrouter", "test-secret-0002");
        let model = "openrouter::some/model:free";
        for n in 0..20 {
            p.hold_if_spent(&id, "openrouter", model, &HeaderMap::new())
                .unwrap();
            assert!(p.limit_left(&id, model).is_none(), "held after {n}");
            p.ledger_open("openrouter", &id, model, 200, 10, None)
                .unwrap();
        }
        p.hold_if_spent(&id, "openrouter", model, &HeaderMap::new())
            .unwrap();
        assert!(p.limit_left(&id, model).is_some_and(|s| s <= 61));
        // A paid model on the same key is not held by the free-model rule.
        assert!(p.limit_left(&id, "openrouter::some/model").is_none());
    }

    #[test]
    fn the_ledger_marks_which_token_counts_came_from_the_provider() {
        let d = tempfile::tempdir().unwrap();
        let p = platform(&d);
        let id = key(&p, "zai", "test-secret-0003");
        let a = p
            .ledger_open("zai", &id, "zai::glm-4.5-flash", 200, 100, None)
            .unwrap();
        p.ledger_close(a, &json!({"prompt_tokens": 8, "completion_tokens": 5}), 99)
            .unwrap();
        let usage = p.usage().unwrap();
        let zai = usage
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["provider"] == "zai")
            .unwrap();
        let m = &zai["keys"][0]["models"][0];
        assert_eq!(
            (
                m["day"].as_i64(),
                m["tokens_in_today"].as_i64(),
                m["tokens_out_today"].as_i64()
            ),
            (Some(1), Some(8), Some(5))
        );
        assert_eq!(m["tokens_measured"], true);
        assert!(zai["mechanism"].as_str().unwrap().starts_with("none"));
        let b = p
            .ledger_open("zai", &id, "zai::glm-4.5-flash", 429, 40, Some(30))
            .unwrap();
        p.ledger_close(b, &Value::Null, 0).unwrap();
        let usage = p.usage().unwrap();
        let m = &usage
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["provider"] == "zai")
            .unwrap()["keys"][0]["models"][0];
        assert_eq!(
            (
                m["day"].as_i64(),
                m["limited_today"].as_i64(),
                m["tokens_in_today"].as_i64()
            ),
            (Some(2), Some(1), Some(8)),
            "a refused request sent nothing the provider counted"
        );
        assert_eq!(m["tokens_measured"], true);
        let c = p
            .ledger_open("zai", &id, "zai::glm-4.5-flash", 200, 40, None)
            .unwrap();
        p.ledger_close(c, &Value::Null, 6).unwrap();
        let usage = p.usage().unwrap();
        let m = &usage
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["provider"] == "zai")
            .unwrap()["keys"][0]["models"][0];
        assert_eq!(m["tokens_in_today"].as_i64(), Some(48));
        assert_eq!(
            m["tokens_measured"], false,
            "one estimate makes the day's figure an estimate"
        );
    }

    #[test]
    fn ollama_cloud_is_no_longer_assumed_free() {
        assert!(super::super::routing::bills_free_accounts("ollama"));
        assert!(!super::super::routing::bills_free_accounts("groq"));
    }

    #[test]
    fn provider_reset_times_read_as_seconds() {
        assert_eq!(reset_seconds("1m26.4s"), Some(87));
        assert_eq!(reset_seconds("592ms"), Some(1));
        assert_eq!(reset_seconds("2h0m0s"), Some(7200));
        assert_eq!(reset_seconds("7.66s"), Some(8));
        assert_eq!(reset_seconds("30"), Some(30));
        assert_eq!(reset_seconds("soon"), None);
    }
    #[test]
    fn usage_reports_keep_numbers_not_labels() {
        let kept = numbers_only(
            &json!({"data": {"label": "sk-or-v1-abc...xyz", "usage": 0.5, "is_free_tier": true, "limit_reset": "daily", "note": "a long sentence here"}}),
        );
        assert_eq!(
            kept,
            json!({"data": {"usage": 0.5, "is_free_tier": true, "limit_reset": "daily", "note": null}})
        );
    }
}
