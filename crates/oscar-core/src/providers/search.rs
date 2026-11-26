//! Web search, bounded to credits the owner allowed.
use super::{network, Platform};
use crate::text::re;
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;
const USAGE: &str = "https://api.tavily.com/usage";

/// Plan and key usage, as the search provider reports it.
pub async fn usage(platform: &Platform, provider: &str, credential: Option<&str>) -> Result<Value> {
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

pub struct Tavily<'a> {
    platform: &'a Platform,
    client: reqwest::Client,
    credential: String,
    key: String,
}
impl<'a> Tavily<'a> {
    /// Reserves room for `calls` searches before making any of them.
    pub async fn connect(platform: &'a Platform, calls: usize) -> Result<Self> {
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
        })
    }
}
impl Tavily<'_> {
    pub async fn query(&self, query: &str, cancel: &CancellationToken) -> Result<Value> {
        let time_range = if re(r"(?i)\b(today|past 24 hours)\b").is_match(query) {
            Some("d")
        } else if re(r"(?i)\b(this week|past week)\b").is_match(query) {
            Some("w")
        } else {
            None
        };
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
