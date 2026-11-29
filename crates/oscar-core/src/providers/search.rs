//! Web search, bounded to credits the owner allowed. Tavily reports its own credits; Brave and
//! Exa don't, so OSCAR counts its own searches a month and stops at their free allowance.
use super::{network, oscar_search, Platform};
use crate::text::re;
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;
const USAGE: &str = "https://api.tavily.com/usage";

/// Plan and key usage, as the search provider reports it.
pub async fn usage(platform: &Platform, provider: &str, credential: Option<&str>) -> Result<Value> {
    if provider != "tavily" {
        platform.credential(provider, credential)?;
        let used = searched_this_month(platform, provider);
        return Ok(json!({"key": {"usage": used, "limit": free_allowance(provider)}, "counted": "by OSCAR"}));
    }
    let (cid, key) = platform.credential(provider, credential).map_err(|_| {
        anyhow!("Add a Tavily key in Settings → Providers and keys to search the web, or set web search to Never.")
    })?;
    let response = network::client_for(USAGE)
        .await?
        .get(USAGE)
        .bearer_auth(key)
        .send()
        .await
        .map_err(|_| anyhow!("Search quota could not be verified."))?;
    let status = response.status().as_u16();
    platform.record_status(&cid, status, 60)?;
    if status != 200 {
        return Err(anyhow!("Search quota check returned HTTP {status}."));
    }
    let body = network::bounded(response, 50000).await?;
    Ok(serde_json::from_slice(&body)?)
}

/// The search providers OSCAR can use, in the order Auto tries them.
pub const ENGINES: [&str; 3] = ["tavily", "brave", "exa"];

/// Searches a month inside each provider's free allowance. Brave includes $5 of credit a month
/// at $5 per 1,000 searches; Exa resets to $10 a month, and a search with five pages of text
/// costs about $12 per 1,000. Tavily reports its own plan, so it has none here.
pub fn free_allowance(provider: &str) -> Option<i64> {
    match provider {
        "brave" => Some(1000),
        "exa" => Some(800),
        _ => None,
    }
}
fn month_key(provider: &str) -> String {
    format!("search_count:{provider}:{}", chrono::Local::now().format("%Y-%m"))
}
pub fn searched_this_month(platform: &Platform, provider: &str) -> i64 {
    platform.store().value(&month_key(provider), 0)
}
fn count_search(platform: &Platform, provider: &str) -> Result<()> {
    let s = platform.store();
    let n: i64 = s.value(&month_key(provider), 0);
    s.set(&month_key(provider), n + 1)
}
/// The provider web search will use: the owner's choice, else the first with a key, else
/// OSCAR Search, OSCAR's own engine, which needs no key.
pub fn engine(platform: &Platform) -> Option<String> {
    let chosen = platform.store().settings().search_provider;
    let has = |p: &str| if p == "oscar" { oscar_search::available(platform) } else { platform.credential(p, None).is_ok() };
    if !chosen.is_empty() && has(&chosen) {
        return Some(chosen);
    }
    ENGINES.iter().find(|p| has(p)).map(|p| p.to_string()).or_else(|| has("oscar").then(|| "oscar".into()))
}

pub struct Tavily<'a> {
    platform: &'a Platform,
    client: reqwest::Client,
    credential: String,
    key: String,
    provider: String,
}
impl<'a> Tavily<'a> {
    /// Reserves room for `calls` searches before making any of them, on whichever provider
    /// web search uses.
    /// Reserves room for `calls` searches. If the chosen engine can't search (credits used
    /// up, a bad key, unreachable), OSCAR Search takes over when it's on.
    pub async fn connect(platform: &'a Platform, calls: usize) -> Result<Self> {
        match Self::connect_engine(platform, calls).await {
            Err(_) if engine(platform).as_deref() != Some("oscar") && oscar_search::available(platform) => {
                Ok(Self::oscar(platform))
            }
            r => r,
        }
    }
    fn oscar(platform: &'a Platform) -> Self {
        Self { platform, client: reqwest::Client::new(), credential: String::new(), key: String::new(), provider: "oscar".into() }
    }
    /// The engine search would use, or OSCAR Search in its place when that one fails mid-way.
    pub fn fallback(&self) -> Option<Self> {
        (self.provider != "oscar" && oscar_search::available(self.platform)).then(|| Self::oscar(self.platform))
    }
    async fn connect_engine(platform: &'a Platform, calls: usize) -> Result<Self> {
        let provider = engine(platform).ok_or_else(|| {
            anyhow!("Add a search key in Settings → Search to search the web, or set web search to Never.")
        })?;
        if provider == "oscar" {
            return Ok(Self::oscar(platform));
        }
        if provider != "tavily" {
            let paid: i64 = platform.store().settings().search_paid_credits.parse().unwrap_or(0);
            let room = free_allowance(&provider).unwrap_or(0) - searched_this_month(platform, &provider);
            if room < calls as i64 && paid < calls as i64 {
                return Err(anyhow!("This month's free searches on this provider are used up. Allow paid search credits in Settings → Search, or switch provider."));
            }
            let (credential, key) = platform.credential(&provider, None)?;
            let url = if provider == "brave" { BRAVE } else { EXA };
            return Ok(Self { platform, client: network::client_for(url).await?, credential, key, provider });
        }
        let usage = usage(platform, "tavily", None).await?;
        let number = |v: &Value| v.as_i64().unwrap_or(0);
        let account = &usage["account"];
        let remaining = number(&account["plan_limit"]) - number(&account["plan_usage"]);
        let settings = platform.store().settings();
        let paid: usize = settings.search_paid_credits.parse().unwrap_or(0);
        if (remaining < calls as i64 || number(&account["paygo_limit"]) > 0) && paid < calls {
            return Err(anyhow!("Search billing cannot be bounded to included credits with this account configuration. Disable pay-as-you-go or explicitly allow a per-answer search-credit budget in Settings."));
        }
        let limit = number(&usage["key"]["limit"]);
        if limit > 0 && limit - number(&usage["key"]["usage"]) < calls as i64 {
            return Err(anyhow!("This search credential has insufficient remaining quota. Other keys will not be used to bypass the account limit."));
        }
        let (credential, key) = platform.credential("tavily", None)?;
        Ok(Self {
            platform,
            client: network::client_for(USAGE).await?,
            credential,
            key,
            provider,
        })
    }
}
const BRAVE: &str = "https://api.search.brave.com/res/v1/web/search";
const EXA: &str = "https://api.exa.ai/search";
impl Tavily<'_> {
    /// One search. Every provider's answer comes back in Tavily's shape: `results` with
    /// url, title, content, published_date and score.
    pub async fn query(&self, query: &str, cancel: &CancellationToken) -> Result<Value> {
        let time_range = if re(r"(?i)\b(today|past 24 hours)\b").is_match(query) {
            Some("d")
        } else if re(r"(?i)\b(this week|past week)\b").is_match(query) {
            Some("w")
        } else {
            None
        };
        if self.provider == "oscar" {
            count_search(self.platform, "oscar")?;
            return oscar_search::search(self.platform, query, time_range, cancel).await;
        }
        let request = match self.provider.as_str() {
            "brave" => self
                .client
                .get(reqwest::Url::parse_with_params(BRAVE, [("q", query), ("count", "5")].into_iter().chain(time_range.map(|r| ("freshness", if r == "d" { "pd" } else { "pw" }))))?)
                .header("X-Subscription-Token", &self.key)
                .header("Accept", "application/json"),
            "exa" => {
                let since = time_range.map(|r| (chrono::Utc::now() - chrono::Duration::days(if r == "d" { 1 } else { 7 })).to_rfc3339());
                self.client.post(EXA).header("x-api-key", &self.key).json(&json!({"query": query, "numResults": 5, "contents": {"text": {"maxCharacters": 2200}}, "startPublishedDate": since}))
            }
            _ => return self.tavily(query, time_range, cancel).await,
        };
        let response = tokio::select! {_=cancel.cancelled()=>return Err(anyhow!("Stopped")),r=request.send()=>r.map_err(|_|anyhow!("Search could not be reached."))?};
        let status = response.status().as_u16();
        self.platform.record_status(&self.credential, status, 60)?;
        count_search(self.platform, &self.provider)?;
        if !(200..300).contains(&status) {
            return Err(anyhow!("Search returned HTTP {status}; no sources were invented."));
        }
        let value: Value = serde_json::from_slice(&network::bounded(response, 2_000_000).await?)?;
        Ok(normalise(&self.provider, &value))
    }
    async fn tavily(&self, query: &str, time_range: Option<&str>, cancel: &CancellationToken) -> Result<Value> {
        let response = tokio::select! {_=cancel.cancelled()=>return Err(anyhow!("Stopped")),r=self.client.post("https://api.tavily.com/search").bearer_auth(&self.key).json(&json!({"query":query,"search_depth":"basic","max_results":5,"include_raw_content":false,"include_answer":false,"include_usage":true,"include_published_date":true,"time_range":time_range})).send()=>r.map_err(|_|anyhow!("Search could not be reached."))?};
        let status = response.status().as_u16();
        self.platform.record_status(&self.credential, status, 60)?;
        if !(200..300).contains(&status) {
            return Err(anyhow!(
                "Search returned HTTP {status}; no sources were invented."
            ));
        }
        let value: Value = serde_json::from_slice(&network::bounded(response, 2_000_000).await?)?;
        Ok(value)
    }
}

/// Brave and Exa results in Tavily's shape, so research reads one format.
fn normalise(provider: &str, v: &Value) -> Value {
    let st = |r: &Value, k: &str| r[k].as_str().unwrap_or("").to_owned();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let rows: Vec<Value> = match provider {
        "brave" => list(&v["web"]["results"]).iter().enumerate()
            .map(|(i, r)| json!({"url": st(r, "url"), "title": st(r, "title"), "content": st(r, "description"), "published_date": r["page_age"], "score": 1. - i as f64 * 0.1}))
            .collect(),
        _ => list(&v["results"]).iter().enumerate()
            .map(|(i, r)| json!({"url": st(r, "url"), "title": st(r, "title"), "content": st(r, "text"), "published_date": r["publishedDate"], "score": r["score"].as_f64().unwrap_or(1. - i as f64 * 0.1)}))
            .collect(),
    };
    json!({"results": rows})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brave_and_exa_read_as_tavily() {
        let brave = json!({"web": {"results": [{"url": "https://a.example", "title": "A", "description": "about a", "page_age": "2026-11-01T10:00:00"}]}});
        let r = &normalise("brave", &brave)["results"][0];
        assert_eq!((r["url"].as_str(), r["content"].as_str()), (Some("https://a.example"), Some("about a")));
        let exa = json!({"results": [{"url": "https://b.example", "title": "B", "text": "body", "publishedDate": "2026-11-02"}], "costDollars": {"total": 0.012}});
        let r = &normalise("exa", &exa)["results"][0];
        assert_eq!((r["content"].as_str(), r["published_date"].as_str()), (Some("body"), Some("2026-11-02")));
        assert!(normalise("exa", &json!({}))["results"].as_array().unwrap().is_empty());
    }
}
