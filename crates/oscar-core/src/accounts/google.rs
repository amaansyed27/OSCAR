//! Google, through Google's own Workspace MCP servers (Gmail, Drive, Calendar, Tasks, People),
//! signed in with the owner's own desktop OAuth client ("Use this client for an AI-powered
//! agent"). The client loads only from OSCAR's loader. One sign-in per Google account covers
//! all five servers; each account keeps its own sealed token.
//!
//! Google's servers are stateless JSON-RPC over HTTPS. OSCAR serves each one in-process as an
//! MCP server (so the permission gate, activity and the tool offer treat it like any other) and
//! forwards calls with the token of the account the call names.
use super::{loopback::Loopback, Account};
use crate::{permission::Risk, store::Store};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio_util::sync::CancellationToken;

/// The first Google account's id; later ones are google-2, google-3…
pub const ID: &str = "google";
/// What OSCAR says on the wire. Google's servers answered 2025-11-25 (checked 2026-12-01;
/// the 2026-07-28 header its guide shows was refused as unsupported).
const PROTOCOL: &str = "2026-07-28";

/// Google's servers as OSCAR names them: (server, label, endpoint host).
pub const PRODUCTS: &[(&str, &str, &str)] = &[
    ("gmail", "Gmail", "gmailmcp.googleapis.com"),
    ("drive", "Drive", "drivemcp.googleapis.com"),
    ("calendar", "Calendar", "calendarmcp.googleapis.com"),
    ("tasks", "Tasks", "tasksmcp.googleapis.com"),
    ("contacts", "Contacts", "people.googleapis.com"),
];
pub fn is_product(server: &str) -> bool {
    PRODUCTS.iter().any(|p| p.0 == server)
}
pub fn servers() -> Vec<String> {
    PRODUCTS.iter().map(|p| p.0.to_string()).collect()
}

const G: &str = "https://www.googleapis.com/auth/";
/// The one consent the owner gives per account. Never https://mail.google.com/ (it allows
/// permanent delete).
pub fn scopes() -> Vec<String> {
    let mut out: Vec<String> = vec!["openid".into()];
    for s in [
        "userinfo.email", "userinfo.profile",
        "gmail.readonly", "gmail.compose", "gmail.modify", "gmail.settings.basic",
        "drive", "drive.readonly", "drive.file",
        "calendar", "calendar.calendarlist.readonly", "calendar.events.freebusy",
        "calendar.events.readonly", "calendar.events",
        "tasks.readonly", "tasks",
        "contacts", "contacts.readonly", "directory.readonly",
    ] {
        out.push(format!("{G}{s}"));
    }
    out
}

/// The owner's OAuth client, from the loader. A desktop client's secret is not confidential
/// (Google says so), but it is still never shown or logged.
#[derive(Clone)]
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
    /// A fake's base for the MCP servers (`{base}/gmcp/{server}`); None means Google's hosts.
    fake_mcp: Option<String>,
}

impl Endpoints {
    pub fn google() -> Self {
        Self {
            authorize: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            revoke: "https://oauth2.googleapis.com/revoke".into(),
            userinfo: "https://openidconnect.googleapis.com/v1/userinfo".into(),
            fake_mcp: None,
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
            fake_mcp: Some(b.to_string()),
        })
    }
    pub fn mcp(&self, server: &str) -> Result<String> {
        let (_, _, host) = PRODUCTS
            .iter()
            .find(|p| p.0 == server)
            .ok_or_else(|| anyhow!("Google has no server called {server}."))?;
        Ok(match &self.fake_mcp {
            Some(b) => format!("{b}/gmcp/{server}"),
            None => format!("https://{host}/mcp/v1"),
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

/// Shows Google's own approval question in OSCAR's approval UI: (account, tool, Google's
/// message, the choices Google offers) → the choice taken, or None to decline.
pub type Asker = Arc<
    dyn Fn(String, String, String, Vec<(String, String)>) -> Pin<Box<dyn Future<Output = Option<String>> + Send>>
        + Send
        + Sync,
>;

/// The Google accounts that are signed in, oldest first (the first is the default).
pub fn accounts(store: &Store) -> Vec<Account> {
    let mut list: Vec<Account> = store
        .accounts()
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.kind == "google")
        .collect();
    list.sort_by(|a, b| a.connected.cmp(&b.connected));
    list
}

/// A short name for an account the model and the owner can both say: "personal" for a
/// gmail.com address, else the organisation in the domain ("vitbhopal").
pub fn nickname(email: &str) -> String {
    let domain = email.rsplit('@').next().unwrap_or("").to_lowercase();
    if domain.is_empty() || domain == "gmail.com" || domain == "googlemail.com" {
        return "personal".into();
    }
    domain
        .split('.')
        .find(|p| !matches!(*p, "mail" | "email" | "students" | "student" | "edu"))
        .unwrap_or("work")
        .to_string()
}

/// Google, as the owner's signed-in accounts.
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
        return anyhow!("Google didn't accept OSCAR's OAuth client on this machine.");
    }
    if status.as_u16() == 401 {
        return anyhow!("Google refused the sign-in. Connect again.");
    }
    if status.as_u16() == 403 {
        let said = body["error"]["message"].as_str().unwrap_or("not allowed");
        return anyhow!("Google said no: {}", crate::text::truncate(said, 160));
    }
    let said = body["error"]["message"].as_str().map(|m| format!(": {}", crate::text::truncate(m, 160))).unwrap_or_default();
    anyhow!("Google answered {status}{}{said}", if code.is_empty() { String::new() } else { format!(" ({code})") })
}

/// A JSON-RPC answer, from a JSON body or the first message of an event stream.
fn answer(content_type: &str, text: &str) -> Result<Value> {
    if content_type.contains("text/event-stream") {
        for line in text.lines() {
            if let Some(data) = line.strip_prefix("data:") {
                let v: Value = serde_json::from_str(data.trim())?;
                if v.get("id").is_some() && (v.get("result").is_some() || v.get("error").is_some()) {
                    return Ok(v);
                }
            }
        }
        return Err(anyhow!("Google sent no answer."));
    }
    Ok(serde_json::from_str(text)?)
}

impl Google {
    pub fn new(store: Arc<Mutex<Store>>, client: Client, at: Endpoints) -> Result<Self> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(60))
            .build()?;
        Ok(Self { store, client, at, http })
    }

    /// Opens Google's consent page, waits for the owner and seals what Google grants under
    /// the account it signed in as: the same address again updates that account, a new one
    /// becomes another account.
    pub async fn sign_in(&self, open: impl FnOnce(String), cancel: &CancellationToken, wait: Duration) -> Result<Account> {
        let loopback = Loopback::open().await?;
        let (verifier, challenge, state) = super::loopback::pkce();
        let mut url = url::Url::parse(&self.at.authorize)?;
        url.query_pairs_mut()
            .append_pair("client_id", &self.client.id)
            .append_pair("redirect_uri", &loopback.redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", &scopes().join(" "))
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state)
            .append_pair("include_granted_scopes", "true")
            // A refresh token every time, so connecting again always works; the account
            // chooser, so a second account can be picked.
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent select_account");
        let redirect = loopback.redirect.clone();
        open(url.to_string());
        let back = url::Url::parse(&loopback.wait(cancel, wait).await?)?;
        let pairs: std::collections::HashMap<_, _> = back.query_pairs().into_owned().collect();
        if pairs.get("state") != Some(&state) {
            return Err(anyhow!("That sign-in didn't come from OSCAR. Try again."));
        }
        if let Some(e) = pairs.get("error") {
            return Err(anyhow!(if e == "access_denied" { "Google sign-in was cancelled.".to_string() } else { format!("Google said: {e}") }));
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
        let scopes: Vec<String> = granted.scope.as_deref().unwrap_or("").split_whitespace().map(String::from).collect();
        let token = Token {
            access: granted.access_token,
            refresh: granted.refresh_token,
            expires_at: now() + granted.expires_in.unwrap_or(3600) - 60,
        };
        let who = self.who(&token.access).await?;
        let id = {
            let s = self.store.lock().unwrap();
            let mine = accounts(&s);
            match mine.iter().find(|a| a.who.eq_ignore_ascii_case(&who)) {
                Some(a) => a.id.clone(),
                None if mine.iter().all(|a| a.id != ID) => ID.to_string(),
                None => (2..)
                    .map(|n| format!("{ID}-{n}"))
                    .find(|c| mine.iter().all(|a| &a.id != c) && s.account(c).ok().flatten().is_none())
                    .unwrap(),
            }
        };
        let previous = self.store.lock().unwrap().account(&id)?;
        let account = Account {
            id,
            kind: "google".into(),
            label: nickname(&who),
            who,
            scopes,
            servers: servers(),
            // Keeps its place (and default) when signing in again.
            connected: previous.map(|p| p.connected).unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
            // Published "In production": Google no longer ends the sign-in after 7 days.
            expires: None,
            state: "connected".into(),
        };
        self.store.lock().unwrap().save_account(&account, Some(&serde_json::to_string(&token)?))?;
        Ok(account)
    }

    async fn who(&self, access: &str) -> Result<String> {
        let r = self.http.get(&self.at.userinfo).bearer_auth(access).send().await?;
        if !r.status().is_success() {
            return Err(fail(r).await);
        }
        let v: Value = r.json().await?;
        v["email"].as_str().map(String::from).ok_or_else(|| anyhow!("Google didn't say which account signed in."))
    }

    /// A live access token for an account, refreshed when it is about to lapse.
    pub async fn access(&self, id: &str) -> Result<String> {
        let raw = self
            .store
            .lock()
            .unwrap()
            .account_token(id)?
            .ok_or_else(|| anyhow!("That Google account isn't connected. Connect it in Orbit."))?;
        let mut token: Token = serde_json::from_str(&raw)?;
        if token.expires_at > now() {
            return Ok(token.access);
        }
        let refresh = token.refresh.clone().ok_or_else(|| anyhow!("Google's sign-in has lapsed. Connect again."))?;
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
            if e.to_string().contains("ended this sign-in") {
                let s = self.store.lock().unwrap();
                s.seal_account_token(id, None)?;
                s.set_account_state(id, "expired")?;
            }
            return Err(e);
        }
        let granted: Granted = response.json().await?;
        token.access = granted.access_token;
        token.expires_at = now() + granted.expires_in.unwrap_or(3600) - 60;
        if granted.refresh_token.is_some() {
            token.refresh = granted.refresh_token;
        }
        self.store.lock().unwrap().seal_account_token(id, Some(&serde_json::to_string(&token)?))?;
        Ok(token.access)
    }

    /// Tells Google to end one account's sign-in, then forgets it here. Forgetting happens even
    /// when Google can't be reached, so the owner is never stuck connected.
    pub async fn revoke(&self, id: &str) -> Result<()> {
        let raw = self.store.lock().unwrap().account_token(id).ok().flatten();
        if let Some(t) = raw.and_then(|r| serde_json::from_str::<Token>(&r).ok()) {
            let which = t.refresh.unwrap_or(t.access);
            let _ = self.http.post(&self.at.revoke).form(&[("token", which.as_str())]).send().await;
        }
        self.store.lock().unwrap().remove_account(id)
    }

    /// One JSON-RPC request to a Google server. With an account, its token goes along; a 401
    /// refreshes once and tries again.
    async fn rpc(&self, server: &str, account: Option<&str>, method: &str, params: Value) -> Result<Value> {
        let url = self.at.mcp(server)?;
        // A retry with answers must not reuse the first request's id (MCP's multi round-trip rule).
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Google's servers are stateless (MCP 2026-07-28): no session, so every request says
        // who it is and what it can do in its own _meta.
        let mut params = params;
        let meta = params["_meta"].as_object().cloned().unwrap_or_default();
        let mut meta = Value::Object(meta);
        meta["io.modelcontextprotocol/protocolVersion"] = json!(PROTOCOL);
        meta["io.modelcontextprotocol/clientInfo"] = json!({"name": "OSCAR", "version": env!("CARGO_PKG_VERSION")});
        meta["io.modelcontextprotocol/clientCapabilities"] = json!({"elicitation": {"form": {}}});
        params["_meta"] = meta;
        let body = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let send = |token: Option<String>| {
            let mut r = self
                .http
                .post(&url)
                .header("Accept", "application/json, text/event-stream")
                .header("MCP-Protocol-Version", PROTOCOL)
                // The method and tool name ride in headers too, and must match the body.
                .header("Mcp-Method", method)
                .json(&body);
            if let Some(name) = body["params"]["name"].as_str().filter(|_| method == "tools/call") {
                r = r.header("Mcp-Name", name);
            }
            if let Some(t) = token {
                r = r.bearer_auth(t);
            }
            r.send()
        };
        let token = match account {
            Some(a) => Some(self.access(a).await?),
            None => None,
        };
        let mut r = send(token).await?;
        if r.status().as_u16() == 401 {
            if let Some(a) = account {
                let held = self.store.lock().unwrap().account_token(a)?;
                if let Some(mut t) = held.and_then(|r| serde_json::from_str::<Token>(&r).ok()) {
                    t.expires_at = 0;
                    self.store.lock().unwrap().seal_account_token(a, Some(&serde_json::to_string(&t)?))?;
                }
                r = send(Some(self.access(a).await?)).await?;
            }
        }
        if !r.status().is_success() {
            return Err(fail(r).await);
        }
        let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let v = answer(&kind, &r.text().await?)?;
        if let Some(e) = v.get("error") {
            let code = e["code"].as_i64().unwrap_or(0);
            let message = e["message"].as_str().unwrap_or("error");
            return Err(match code {
                -32021 => anyhow!("Google wants the owner to confirm this, and the confirmation didn't reach them."),
                _ => anyhow!("Google: {}", crate::text::truncate(message, 200)),
            });
        }
        Ok(v["result"].clone())
    }

    /// A server's tools as Google describes them. Google answers this without a sign-in;
    /// a signed-in account is used when there is one.
    pub async fn list_tools(&self, server: &str, account: Option<&str>) -> Result<Vec<Value>> {
        let r = self.rpc(server, account, "tools/list", json!({})).await?;
        Ok(r["tools"].as_array().cloned().unwrap_or_default())
    }

    /// Calls one tool for one account. When Google asks for the owner's approval (form
    /// elicitation), `ask` shows it in OSCAR's own approval UI and the call is retried with
    /// the answer; a decline is Google's "denied".
    pub async fn call_tool(&self, server: &str, account: &str, tool: &str, args: Map<String, Value>, ask: &Asker) -> Result<Value> {
        let mut params = json!({"name": tool, "arguments": args});
        for _ in 0..3 {
            let r = self.rpc(server, Some(account), "tools/call", params.clone()).await?;
            // The spec's shape, or Google's live one (2026-12): a plain result whose
            // structuredContent holds `inputRequiredResult`, with `RESULT_TYPE_INPUT_REQUIRED`
            // and each request under `elicitRequest`.
            let r = r["structuredContent"]
                .get("inputRequiredResult")
                .or_else(|| r.get("inputRequiredResult"))
                .cloned()
                .unwrap_or(r);
            if !matches!(r["resultType"].as_str(), Some("input_required" | "RESULT_TYPE_INPUT_REQUIRED")) {
                return Ok(r);
            }
            let mut responses = Map::new();
            for (key, request) in r["inputRequests"].as_object().cloned().unwrap_or_default() {
                let p = request.get("elicitRequest").unwrap_or(&request["params"]);
                let message = p["message"].as_str().unwrap_or("Google asks you to confirm this.").to_string();
                // The first property of the form is the question; its enum is the choice.
                let (field, prop) = p["requestedSchema"]
                    .get("properties")
                    .unwrap_or(&p["requestedSchema"])
                    .as_object()
                    .and_then(|m| m.iter().next().map(|(k, v)| (k.clone(), v.clone())))
                    .unwrap_or_default();
                let list = |spec: &str, live: &str| -> Vec<String> {
                    prop[spec].as_array().or_else(|| prop["enumSchema"][live].as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect()
                };
                let (values, names) = (list("enum", "enumList"), list("enumNames", "enumNames"));
                let choices: Vec<(String, String)> = values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (v.clone(), names.get(i).cloned().unwrap_or_else(|| v.clone())))
                    .collect();
                let who = self.store.lock().unwrap().account(account)?.map(|a| a.who).unwrap_or_default();
                let picked = ask(who, format!("{server}.{tool}"), message, choices).await;
                responses.insert(
                    key,
                    match picked {
                        Some(v) => json!({"action": "accept", "content": {field: v}}),
                        None => json!({"action": "decline"}),
                    },
                );
            }
            params["requestState"] = r["requestState"].clone();
            params["inputResponses"] = Value::Object(responses);
        }
        Err(anyhow!("Google kept asking for confirmation; the call was stopped."))
    }
}

/// How much a Google tool may do, by its name. Google's servers are known, so OSCAR keeps its
/// own table instead of trusting hints. Anything that reaches other people or can't be undone
/// is destructive, so it always asks outside Full mode; unknown names are writes.
pub fn risk(server: &str, tool: &str) -> Risk {
    let reads = ["list_", "get_", "search_", "read_", "download_", "suggest_"];
    if reads.iter().any(|p| tool.starts_with(p)) {
        return Risk::Read;
    }
    let outward = ["send_message", "reply", "forward", "create_filter", "respond_to_event", "request_access"];
    if outward.contains(&tool) || tool.starts_with("trash_") || tool.starts_with("delete_") {
        return Risk::Destructive;
    }
    // Calendar events with guests send invitations: an event change is never a quiet write.
    if server == "calendar" && (tool == "create_event" || tool == "update_event") {
        return Risk::Destructive;
    }
    Risk::Write
}

/// One Google server, served in-process: Google's tools, each with an `account` input when
/// more than one account is signed in, forwarded with that account's token.
pub struct Handler {
    pub google: Google,
    pub server: String,
    pub tools: Vec<Value>,
    pub ask: Asker,
}

impl Handler {
    /// Google's tool, without its output schema (the model never needs it) and with the
    /// account choice added.
    fn tool(&self, t: &Value, accounts: &[Account]) -> rmcp::model::Tool {
        let mut schema = t["inputSchema"].as_object().cloned().unwrap_or_default();
        if accounts.len() > 1 {
            let names: Vec<String> = accounts.iter().map(|a| a.who.clone()).collect();
            let said: Vec<String> = accounts
                .iter()
                .enumerate()
                .map(|(i, a)| format!("{} ({}{})", a.who, a.label, if i == 0 { ", default" } else { "" }))
                .collect();
            let props = schema.entry("properties").or_insert_with(|| json!({}));
            if let Some(p) = props.as_object_mut() {
                p.insert(
                    "account".into(),
                    json!({"type": "string", "enum": names,
                        "description": format!("Which Google account: {}. Pick the one the owner names (\"my college mail\").", said.join("; "))}),
                );
            }
        }
        let read = risk(&self.server, t["name"].as_str().unwrap_or("")) == Risk::Read;
        rmcp::model::Tool::new(
            t["name"].as_str().unwrap_or("").to_string(),
            t["description"].as_str().unwrap_or("").to_string(),
            Arc::new(schema),
        )
        .with_annotations(rmcp::model::ToolAnnotations::new().read_only(read).destructive(!read && risk(&self.server, t["name"].as_str().unwrap_or("")) == Risk::Destructive))
    }

    /// The account a call names (by address or nickname), else the default.
    fn pick(&self, args: &mut Map<String, Value>) -> Result<Account> {
        let list = accounts(&self.google.store.lock().unwrap());
        let named = args.remove("account").and_then(|v| v.as_str().map(|s| s.trim().to_lowercase()));
        let found = match &named {
            Some(n) if !n.is_empty() => list.iter().find(|a| a.who.to_lowercase() == *n || a.label.to_lowercase() == *n || a.id == *n).cloned(),
            _ => list.first().cloned(),
        };
        found.ok_or_else(|| match named {
            Some(n) => anyhow!("No Google account called {n} is connected."),
            None => anyhow!("No Google account is connected. Connect one in Orbit."),
        })
    }
}

impl rmcp::ServerHandler for Handler {
    fn get_info(&self) -> rmcp::model::ServerConfig {
        let mut info = rmcp::model::ServerConfig::new(rmcp::model::ServerCapabilities::builder().enable_tools().build());
        info.server_info = rmcp::model::Implementation::new(format!("google-{}", self.server), "mcp/v1");
        info
    }
    async fn list_tools(
        &self,
        _: Option<rmcp::model::PaginatedRequestParams>,
        _: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        let list = accounts(&self.google.store.lock().unwrap());
        Ok(rmcp::model::ListToolsResult {
            tools: self.tools.iter().map(|t| self.tool(t, &list)).collect(),
            ..Default::default()
        })
    }
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        _: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        use rmcp::model::{CallToolResult, ContentBlock};
        let mut args = request.arguments.clone().unwrap_or_default();
        let account = match self.pick(&mut args) {
            Ok(a) => a,
            Err(e) => return Ok(CallToolResult::error(vec![ContentBlock::text(e.to_string())]).into()),
        };
        let used = format!("[Google account: {}]", account.who);
        Ok(match self.google.call_tool(&self.server, &account.id, &request.name, args, &self.ask).await {
            Ok(r) => {
                let mut blocks = vec![ContentBlock::text(used)];
                let mut any = false;
                for c in r["content"].as_array().into_iter().flatten() {
                    if let Some(t) = c["text"].as_str() {
                        blocks.push(ContentBlock::text(t.to_string()));
                        any = true;
                    }
                }
                if !any && !r["structuredContent"].is_null() {
                    blocks.push(ContentBlock::text(r["structuredContent"].to_string()));
                }
                if r["isError"] == true {
                    CallToolResult::error(blocks)
                } else {
                    CallToolResult::success(blocks)
                }
            }
            Err(e) => CallToolResult::error(vec![ContentBlock::text(format!("{used} {e}"))]),
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accounts_get_names_people_say() {
        assert_eq!(nickname("amaan@gmail.com"), "personal");
        assert_eq!(nickname("amaan.2022@vitbhopal.ac.in"), "vitbhopal");
    }
    #[test]
    fn sending_and_trashing_always_ask_reads_run() {
        assert_eq!(risk("gmail", "search_threads"), Risk::Read);
        assert_eq!(risk("gmail", "create_draft"), Risk::Write);
        assert_eq!(risk("gmail", "send_message"), Risk::Destructive);
        assert_eq!(risk("drive", "trash_file"), Risk::Destructive);
        assert_eq!(risk("tasks", "complete_task"), Risk::Write);
    }
    #[test]
    fn never_the_permanent_delete_scope() {
        assert!(!scopes().iter().any(|s| s == "https://mail.google.com/"));
        assert_eq!(scopes().len(), 20);
    }
    #[test]
    fn an_event_stream_answer_is_read() {
        let v = answer("text/event-stream", "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"ok\":true}}\n\n").unwrap();
        assert_eq!(v["result"]["ok"], true);
    }
}
