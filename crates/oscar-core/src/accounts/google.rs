//! Google, through the owner's own desktop OAuth client: Gmail and Calendar to read, and Drive
//! for the files OSCAR saves (drive.file). The tools run in-process as an MCP server, so the
//! permission gate, the activity log and the tool offer treat them like any other server.
//!
//! Google keeps refresh tokens for 7 days while an app is in "Testing" (unless it asks only
//! for name and email), and answers `invalid_grant` after that: the connection then reads
//! "Connect again", and connecting again signs in as the same account.
use super::{loopback::Loopback, Account};
use crate::store::Store;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio_util::sync::CancellationToken;

pub const ID: &str = "google";
pub const SERVER: &str = "google";
pub const DRIVE_FILE: &str = "https://www.googleapis.com/auth/drive.file";
pub const GMAIL_READ: &str = "https://www.googleapis.com/auth/gmail.readonly";
pub const CALENDAR_READ: &str = "https://www.googleapis.com/auth/calendar.readonly";
const SCOPES: &[&str] = &["openid", "email", DRIVE_FILE, GMAIL_READ, CALENDAR_READ];
/// Testing-mode refresh tokens last 7 days (Google's OAuth docs, checked 2026-12-01).
pub const TESTING_DAYS: i64 = 7;

/// The owner's OAuth client. A desktop client's secret is not confidential (Google says so),
/// but it is still kept sealed and never shown.
#[derive(Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    pub secret: String,
}

/// Where Google is. Tests point this at a local fake; release builds always use Google.
#[derive(Clone)]
pub struct Endpoints {
    pub authorize: String,
    pub token: String,
    pub revoke: String,
    pub userinfo: String,
    pub gmail: String,
    pub calendar: String,
    pub drive: String,
    pub upload: String,
}

impl Endpoints {
    pub fn google() -> Self {
        Self {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            revoke: "https://oauth2.googleapis.com/revoke".into(),
            userinfo: "https://openidconnect.googleapis.com/v1/userinfo".into(),
            gmail: "https://gmail.googleapis.com/gmail/v1".into(),
            calendar: "https://www.googleapis.com/calendar/v3".into(),
            drive: "https://www.googleapis.com/drive/v3".into(),
            upload: "https://www.googleapis.com/upload/drive/v3".into(),
        }
    }
    /// A local fake at `base` (http://127.0.0.1:port). Debug builds only, loopback only.
    pub fn at(base: &str) -> Result<Self> {
        let u = url::Url::parse(base)?;
        if !cfg!(debug_assertions) || !matches!(u.host_str(), Some("127.0.0.1" | "localhost")) {
            return Err(anyhow!("Google can only be redirected to a local test server."));
        }
        let b = base.trim_end_matches('/');
        Ok(Self {
            authorize: format!("{b}/o/oauth2/v2/auth"),
            token: format!("{b}/token"),
            revoke: format!("{b}/revoke"),
            userinfo: format!("{b}/v1/userinfo"),
            gmail: format!("{b}/gmail/v1"),
            calendar: format!("{b}/calendar/v3"),
            drive: format!("{b}/drive/v3"),
            upload: format!("{b}/upload/drive/v3"),
        })
    }
}

/// The sealed token. Never serialised anywhere but the sealed column.
#[derive(Clone, Serialize, Deserialize)]
struct Token {
    access: String,
    refresh: Option<String>,
    /// Unix seconds when the access token lapses.
    expires_at: i64,
}

#[derive(Deserialize)]
struct Granted {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    scope: Option<String>,
}

const CLIENT_KEY: &str = "google_client";

impl Store {
    /// The owner's Google OAuth client, from Settings (sealed).
    pub fn google_client(&self) -> Option<Client> {
        let sealed = self.get(CLIENT_KEY, "");
        if sealed.is_empty() {
            return None;
        }
        crate::providers::secure::unprotect(&sealed)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
    }
    pub fn set_google_client(&self, client: Option<&Client>) -> Result<()> {
        match client {
            Some(c) => {
                if c.id.trim().is_empty() || c.secret.trim().is_empty() {
                    return Err(anyhow!("Enter both the client ID and the client secret."));
                }
                let raw = serde_json::to_string(c)?;
                self.set(CLIENT_KEY, crate::providers::secure::protect(&raw)?)
            }
            None => self.set(CLIENT_KEY, ""),
        }
    }
}

/// Google, as one connection to the owner's account.
#[derive(Clone)]
pub struct Google {
    pub store: Arc<Mutex<Store>>,
    pub client: Client,
    pub at: Endpoints,
    http: reqwest::Client,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Plain words for Google's errors. Never echoes a token.
async fn fail(response: reqwest::Response) -> anyhow::Error {
    let status = response.status();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    let code = body["error"]
        .as_str()
        .or_else(|| body["error"]["status"].as_str())
        .unwrap_or("")
        .to_string();
    if code == "invalid_grant" {
        return anyhow!("Google ended this sign-in. Connect again.");
    }
    if code == "invalid_client" || code == "unauthorized_client" {
        return anyhow!("Google didn't accept the OAuth client. Check it in Settings, Accounts.");
    }
    if status.as_u16() == 401 {
        return anyhow!("Google refused the sign-in. Connect again.");
    }
    if status.as_u16() == 403 {
        let said = body["error"]["message"].as_str().unwrap_or("not allowed");
        return anyhow!("Google said no: {}", crate::text::truncate(said, 160));
    }
    anyhow!("Google answered {status}{}", if code.is_empty() { String::new() } else { format!(" ({code})") })
}

impl Google {
    pub fn new(store: Arc<Mutex<Store>>, client: Client, at: Endpoints) -> Result<Self> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self { store, client, at, http })
    }

    /// Opens the sign-in page, waits for the owner and seals what Google grants.
    pub async fn sign_in(
        &self,
        open: impl FnOnce(String),
        cancel: &CancellationToken,
        wait: Duration,
    ) -> Result<Account> {
        let loopback = Loopback::open().await?;
        let (verifier, challenge, state) = super::loopback::pkce();
        let hint = self
            .store
            .lock()
            .unwrap()
            .account(ID)?
            .map(|a| a.who)
            .unwrap_or_default();
        let mut url = url::Url::parse(&self.at.authorize)?;
        url.query_pairs_mut()
            .append_pair("client_id", &self.client.id)
            .append_pair("redirect_uri", &loopback.redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", &SCOPES.join(" "))
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state)
            // A refresh token every time, so connecting again always works.
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");
        if !hint.is_empty() {
            url.query_pairs_mut().append_pair("login_hint", &hint);
        }
        let redirect = loopback.redirect.clone();
        open(url.to_string());
        let back = url::Url::parse(&loopback.wait(cancel, wait).await?)?;
        let pairs: std::collections::HashMap<_, _> = back.query_pairs().into_owned().collect();
        if pairs.get("state") != Some(&state) {
            return Err(anyhow!("That sign-in didn't come from OSCAR. Try again."));
        }
        let code = pairs.get("code").ok_or_else(|| anyhow!("Google sent no code."))?;
        let response = self
            .http
            .post(&self.at.token)
            .form(&[
                ("client_id", self.client.id.as_str()),
                ("client_secret", self.client.secret.as_str()),
                ("code", code),
                ("code_verifier", &verifier),
                ("grant_type", "authorization_code"),
                ("redirect_uri", &redirect),
            ])
            .send()
            .await?;
        if !response.status().is_success() {
            return Err(fail(response).await);
        }
        let granted: Granted = response.json().await?;
        let scopes: Vec<String> = granted
            .scope
            .as_deref()
            .unwrap_or("")
            .split_whitespace()
            .map(String::from)
            .collect();
        let token = Token {
            access: granted.access_token,
            refresh: granted.refresh_token,
            expires_at: now() + granted.expires_in.unwrap_or(3600) - 60,
        };
        let who = self.who(&token.access).await.unwrap_or_default();
        let connected = chrono::Utc::now();
        let account = Account {
            id: ID.into(),
            kind: "google".into(),
            label: "Google".into(),
            who,
            scopes,
            servers: vec![SERVER.into()],
            connected: connected.to_rfc3339(),
            expires: token
                .refresh
                .as_ref()
                .map(|_| (connected + chrono::Duration::days(TESTING_DAYS)).to_rfc3339()),
            state: "connected".into(),
        };
        self.store
            .lock()
            .unwrap()
            .save_account(&account, Some(&serde_json::to_string(&token)?))?;
        Ok(account)
    }

    async fn who(&self, access: &str) -> Result<String> {
        let r = self.http.get(&self.at.userinfo).bearer_auth(access).send().await?;
        let v: Value = r.error_for_status()?.json().await?;
        Ok(v["email"].as_str().unwrap_or("").to_string())
    }

    /// A live access token, refreshed when it is about to lapse.
    pub async fn access(&self) -> Result<String> {
        let raw = self
            .store
            .lock()
            .unwrap()
            .account_token(ID)?
            .ok_or_else(|| anyhow!("Google isn't connected. Connect it in Settings, Accounts."))?;
        let mut token: Token = serde_json::from_str(&raw)?;
        if token.expires_at > now() {
            return Ok(token.access);
        }
        let refresh = token
            .refresh
            .clone()
            .ok_or_else(|| anyhow!("Google's sign-in has lapsed. Connect again."))?;
        let response = self
            .http
            .post(&self.at.token)
            .form(&[
                ("client_id", self.client.id.as_str()),
                ("client_secret", self.client.secret.as_str()),
                ("refresh_token", refresh.as_str()),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await?;
        if !response.status().is_success() {
            let e = fail(response).await;
            // Only Google ending the sign-in forgets it; a mistyped client keeps the token.
            if e.to_string().contains("ended this sign-in") {
                let s = self.store.lock().unwrap();
                s.seal_account_token(ID, None)?;
                s.set_account_state(ID, "expired")?;
            }
            return Err(e);
        }
        let granted: Granted = response.json().await?;
        token.access = granted.access_token;
        token.expires_at = now() + granted.expires_in.unwrap_or(3600) - 60;
        if granted.refresh_token.is_some() {
            token.refresh = granted.refresh_token;
        }
        self.store
            .lock()
            .unwrap()
            .seal_account_token(ID, Some(&serde_json::to_string(&token)?))?;
        Ok(token.access)
    }

    /// Tells Google to end the sign-in, then forgets it here. Forgetting happens even when
    /// Google can't be reached, so the owner is never stuck connected.
    pub async fn revoke(&self) -> Result<()> {
        // A token that can't be unsealed (another Windows user) is still forgotten.
        let raw = self.store.lock().unwrap().account_token(ID).ok().flatten();
        if let Some(t) = raw.and_then(|r| serde_json::from_str::<Token>(&r).ok()) {
            let which = t.refresh.unwrap_or(t.access);
            let _ = self
                .http
                .post(&self.at.revoke)
                .form(&[("token", which.as_str())])
                .send()
                .await;
        }
        self.store.lock().unwrap().remove_account(ID)
    }

    /// Sends with a live token; a 401 refreshes once and tries again (a revoked or lapsed
    /// sign-in then reads "Connect again").
    async fn authed(&self, build: impl Fn(&str) -> reqwest::RequestBuilder) -> Result<reqwest::Response> {
        let r = build(&self.access().await?).send().await?;
        if r.status().as_u16() != 401 {
            return Ok(r);
        }
        let raw = self.store.lock().unwrap().account_token(ID)?;
        if let Some(mut t) = raw.and_then(|r| serde_json::from_str::<Token>(&r).ok()) {
            t.expires_at = 0;
            self.store.lock().unwrap().seal_account_token(ID, Some(&serde_json::to_string(&t)?))?;
        }
        Ok(build(&self.access().await?).send().await?)
    }

    async fn get(&self, url: &str, query: &[(&str, String)]) -> Result<Value> {
        let mut url = url::Url::parse(url)?;
        for (k, v) in query {
            if !v.is_empty() {
                url.query_pairs_mut().append_pair(k, v);
            }
        }
        let r = self.authed(|t| self.http.get(url.clone()).bearer_auth(t)).await?;
        if !r.status().is_success() {
            return Err(fail(r).await);
        }
        Ok(r.json().await?)
    }

    // ---- Tools ----

    pub async fn call(&self, tool: &str, args: &Map<String, Value>) -> Result<String> {
        let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        let count = |k: &str, d: u64| args.get(k).and_then(Value::as_u64).unwrap_or(d).clamp(1, 25);
        match tool {
            "gmail_search" => {
                let list = self
                    .get(
                        &format!("{}/users/me/messages", self.at.gmail),
                        &[("q", text("query")), ("maxResults", count("limit", 10).to_string())],
                    )
                    .await?;
                let mut out = vec![];
                for m in list["messages"].as_array().cloned().unwrap_or_default() {
                    let id = m["id"].as_str().unwrap_or("");
                    let one = self
                        .get(
                            &format!("{}/users/me/messages/{id}", self.at.gmail),
                            &[
                                ("format", "metadata".into()),
                                ("metadataHeaders", "From".into()),
                                ("metadataHeaders", "Subject".into()),
                                ("metadataHeaders", "Date".into()),
                            ],
                        )
                        .await?;
                    let header = |n: &str| {
                        one["payload"]["headers"]
                            .as_array()
                            .and_then(|h| h.iter().find(|x| x["name"] == n))
                            .and_then(|x| x["value"].as_str())
                            .unwrap_or("")
                            .to_string()
                    };
                    out.push(json!({"id": id, "from": header("From"), "subject": header("Subject"),
                        "date": header("Date"), "snippet": one["snippet"]}));
                }
                Ok(serde_json::to_string_pretty(&out)?)
            }
            "gmail_read" => {
                let id = text("id");
                if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return Err(anyhow!("Give the message id from gmail_search."));
                }
                let one = self
                    .get(&format!("{}/users/me/messages/{id}", self.at.gmail), &[("format", "full".into())])
                    .await?;
                Ok(crate::text::truncate(&message_text(&one), 12_000))
            }
            "calendar_events" => {
                let from = chrono::Utc::now();
                let days = count("days", 7) as i64;
                let list = self
                    .get(
                        &format!("{}/calendars/primary/events", self.at.calendar),
                        &[
                            ("timeMin", from.to_rfc3339()),
                            ("timeMax", (from + chrono::Duration::days(days)).to_rfc3339()),
                            ("singleEvents", "true".into()),
                            ("orderBy", "startTime".into()),
                            ("maxResults", "50".into()),
                            ("q", text("query")),
                        ],
                    )
                    .await?;
                let events: Vec<Value> = list["items"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|e| json!({"title": e["summary"], "start": e["start"], "end": e["end"],
                        "where": e["location"], "link": e["htmlLink"]}))
                    .collect();
                Ok(serde_json::to_string_pretty(&events)?)
            }
            "drive_list" => {
                let list = self
                    .get(
                        &format!("{}/files", self.at.drive),
                        &[
                            ("pageSize", count("limit", 20).to_string()),
                            ("fields", "files(id,name,mimeType,modifiedTime,webViewLink)".into()),
                            ("orderBy", "modifiedTime desc".into()),
                        ],
                    )
                    .await?;
                Ok(serde_json::to_string_pretty(&list["files"])?)
            }
            "drive_save" => {
                let name = text("name");
                let content = args.get("content").and_then(Value::as_str).unwrap_or("");
                if name.is_empty() || name.len() > 200 {
                    return Err(anyhow!("Name the file (up to 200 characters)."));
                }
                if content.len() > 5_000_000 {
                    return Err(anyhow!("That file is too large to save from a conversation."));
                }
                let boundary = format!("oscar{}", uuid::Uuid::new_v4().simple());
                let meta = json!({"name": name});
                let mime = if name.ends_with(".md") { "text/markdown" } else { "text/plain" };
                let body = format!(
                    "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: {mime}; charset=UTF-8\r\n\r\n{content}\r\n--{boundary}--"
                );
                let to = format!("{}/files?uploadType=multipart&fields=id,name,webViewLink", self.at.upload);
                let r = self
                    .authed(|t| {
                        self.http
                            .post(&to)
                            .bearer_auth(t)
                            .header("Content-Type", format!("multipart/related; boundary={boundary}"))
                            .body(body.clone())
                    })
                    .await?;
                if !r.status().is_success() {
                    return Err(fail(r).await);
                }
                let v: Value = r.json().await?;
                Ok(format!(
                    "Saved {} to Drive. {}",
                    v["name"].as_str().unwrap_or(&name),
                    v["webViewLink"].as_str().unwrap_or("")
                ))
            }
            other => Err(anyhow!("Google has no tool called {other}.")),
        }
    }
}

/// The readable text of a Gmail message: headers, then the plain-text parts.
fn message_text(m: &Value) -> String {
    use base64::Engine;
    fn parts(p: &Value, out: &mut String) {
        if p["mimeType"] == "text/plain" {
            if let Some(data) = p["body"]["data"].as_str() {
                let padded = data.trim_end_matches('=');
                let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
                    .decode(padded)
                    .ok()
                    .and_then(|b| String::from_utf8(b).ok());
                if let Some(t) = decoded {
                    out.push_str(&t);
                    out.push('\n');
                }
            }
        }
        for child in p["parts"].as_array().into_iter().flatten() {
            parts(child, out);
        }
    }
    let header = |n: &str| {
        m["payload"]["headers"]
            .as_array()
            .and_then(|h| h.iter().find(|x| x["name"] == n))
            .and_then(|x| x["value"].as_str())
            .unwrap_or("")
            .to_string()
    };
    let mut body = String::new();
    parts(&m["payload"], &mut body);
    if body.trim().is_empty() {
        body = m["snippet"].as_str().unwrap_or("").to_string();
    }
    format!(
        "From: {}\nTo: {}\nDate: {}\nSubject: {}\n\n{}",
        header("From"),
        header("To"),
        header("Date"),
        header("Subject"),
        body.trim()
    )
}

/// The tools Google offers, as MCP tools: (name, description, input schema, read only).
pub fn tools() -> Vec<(&'static str, &'static str, Value, bool)> {
    vec![
        ("gmail_search", "Search the owner's Gmail (Gmail search syntax, e.g. 'from:ana newer_than:7d'). Returns sender, subject, date and a snippet per message.",
            json!({"type":"object","properties":{"query":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":25}},"required":["query"]}), true),
        ("gmail_read", "Read one Gmail message in full, by the id gmail_search returned.",
            json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}), true),
        ("calendar_events", "The owner's upcoming Google Calendar events for the next few days, optionally matching words.",
            json!({"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":25},"query":{"type":"string"}}}), true),
        ("drive_list", "Files in Google Drive that OSCAR saved or the owner opened with OSCAR, newest first.",
            json!({"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":25}}}), true),
        ("drive_save", "Save a text or Markdown file to the owner's Google Drive.",
            json!({"type":"object","properties":{"name":{"type":"string"},"content":{"type":"string"}},"required":["name","content"]}), false),
    ]
}

/// Google's tools, served in-process over MCP.
pub struct Handler(pub Google);

impl rmcp::ServerHandler for Handler {
    fn get_info(&self) -> rmcp::model::ServerConfig {
        let mut info = rmcp::model::ServerConfig::new(
            rmcp::model::ServerCapabilities::builder().enable_tools().build(),
        );
        info.server_info = rmcp::model::Implementation::new("oscar-google", "1");
        info
    }
    async fn list_tools(
        &self,
        _: Option<rmcp::model::PaginatedRequestParams>,
        _: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        let tools = tools()
            .into_iter()
            .map(|(name, description, schema, read)| {
                let schema = schema.as_object().cloned().unwrap_or_default();
                rmcp::model::Tool::new(name, description, Arc::new(schema)).with_annotations(
                    rmcp::model::ToolAnnotations::new()
                        .read_only(read)
                        .destructive(false),
                )
            })
            .collect();
        Ok(rmcp::model::ListToolsResult {
            tools,
            ..Default::default()
        })
    }
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        _: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        use rmcp::model::{CallToolResult, ContentBlock};
        let args = request.arguments.clone().unwrap_or_default();
        Ok(match self.0.call(&request.name, &args).await {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(e.to_string())]),
        }
        .into())
    }
}
