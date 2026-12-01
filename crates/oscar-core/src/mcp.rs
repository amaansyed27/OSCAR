//! MCP servers the owner added: their connections and tools, on rmcp (the official SDK).
//! A server's names, descriptions and hints are its own claims. Nothing here trusts them
//! for security; the permission check decides what runs.
use anyhow::{anyhow, Result};
use rmcp::{
    model::{
        CallToolRequestParams, CallToolResult, ClientConfig, ReadResourceRequestParams,
        ResourceContents, Tool,
    },
    service::RunningService,
    transport::{StreamableHttpClientTransport, TokioChildProcess},
    RoleClient, ServiceExt,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio_util::sync::CancellationToken;

/// Longest a server may take to start and list its tools. A first start may download the
/// server and its dependencies through npx or uvx, which took minutes on a slow link.
pub const CONNECT_WAIT: Duration = Duration::from_secs(300);
/// Longest one tool call may take.
pub const CALL_WAIT: Duration = Duration::from_secs(60);
/// Most tools taken from one server.
const MAX_TOOLS: usize = 64;
/// The MCP Apps extension (2026-01-26): a tool may name a `ui://` page shown with its result.
pub const APPS_EXTENSION: &str = "io.modelcontextprotocol/ui";
pub const APP_MIME: &str = "text/html;profile=mcp-app";
/// Largest app page OSCAR shows.
const MAX_APP_PAGE: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Transport {
    /// A program OSCAR starts and talks to over stdin/stdout.
    Stdio {
        command: String,
        #[serde(default)]
        args: Vec<String>,
        /// Plain settings passed as environment variables. Secrets go in `secrets`.
        #[serde(default)]
        env: BTreeMap<String, String>,
    },
    /// A server reached over streamable HTTP.
    Http { url: String },
    /// A server OSCAR runs itself, for a connected account ("google").
    Builtin { name: String },
}

/// One server as the owner configured it. Secret values never leave the store; only names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub name: String,
    pub transport: Transport,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Names of secrets: environment variables for stdio, headers for HTTP.
    #[serde(default)]
    pub secrets: Vec<String>,
    /// Longest one call may take, in seconds (1 to 600). Unset means 60.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_seconds: Option<u64>,
    /// The connection that signs this server in (OAuth), if it uses one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
}
fn yes() -> bool {
    true
}

impl Server {
    pub fn call_wait(&self) -> Duration {
        self.timeout_seconds
            .map_or(CALL_WAIT, |s| Duration::from_secs(s.clamp(1, 600)))
    }
    pub fn validate(&self) -> Result<()> {
        let name_ok = !self.name.is_empty()
            && self.name.len() <= 24
            && self
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && !self.name.starts_with('-');
        if !name_ok {
            return Err(anyhow!(
                "Name the server with up to 24 lowercase letters, digits or dashes."
            ));
        }
        for s in &self.secrets {
            if s.is_empty()
                || s.len() > 64
                || !s
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err(anyhow!(
                    "Name each secret with letters, digits, dashes or underscores."
                ));
            }
        }
        match &self.transport {
            Transport::Stdio { command, .. } if command.trim().is_empty() => {
                Err(anyhow!("Enter the command that starts the server."))
            }
            Transport::Http { url } => {
                let u = url::Url::parse(url).map_err(|_| anyhow!("Enter the server's URL."))?;
                let local = matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
                if u.scheme() == "https" || (u.scheme() == "http" && local) {
                    Ok(())
                } else {
                    Err(anyhow!(
                        "Use an https address (plain http only for this computer)."
                    ))
                }
            }
            _ => Ok(()),
        }
    }
}

/// A server tool as the model sees it, with the server's own hints kept apart.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpTool {
    /// `mcp__server__tool`, unique and within providers' 64-character limit.
    pub name: String,
    pub server: String,
    pub tool: String,
    pub description: String,
    pub parameters: Value,
    /// What the server claims. Used only to raise risk, never to lower it.
    pub claims_read_only: bool,
    pub claims_destructive: bool,
    /// The `ui://` page the server shows with this tool's results (MCP Apps), if any.
    pub ui: Option<String>,
    /// Whether the model is offered it, and whether its page may call it. A tool the server
    /// marks app-only is never offered to the model; one it marks model-only, never to a page.
    pub for_model: bool,
    pub for_app: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub name: String,
    /// ready, connecting, failed, stopped or off.
    pub state: String,
    pub tools: Vec<String>,
    /// Each tool's namespaced name, in the same order: the scope its rule is stored under.
    pub scopes: Vec<String>,
    /// The server's own name and version, when it gave them.
    pub reports: String,
    pub problem: String,
    /// Tools whose description or inputs differ from what the owner approved ("changed" state).
    pub changed: Vec<String>,
    /// What each changed tool now says, in the same order, so the owner can judge it.
    pub now_says: Vec<String>,
}

type Client = RunningService<RoleClient, ClientConfig>;

/// What OSCAR tells a server it supports: the MCP Apps extension, so servers send their pages.
fn client_config() -> ClientConfig {
    let mut config = ClientConfig::default();
    let mut apps = serde_json::Map::new();
    apps.insert("mimeTypes".into(), serde_json::json!([APP_MIME]));
    config.capabilities.extensions = Some(BTreeMap::from([(APPS_EXTENSION.to_owned(), apps)]));
    config
}

#[derive(Default)]
struct Slot {
    server: Option<Server>,
    client: Option<Arc<Client>>,
    tools: Vec<McpTool>,
    state: String,
    reports: String,
    problem: String,
    changed: Vec<String>,
}

/// The connected servers. Cheap to share; connections happen outside the lock.
#[derive(Default)]
pub struct Mcp {
    slots: Mutex<HashMap<String, Slot>>,
    /// Where signed-in servers keep their sealed tokens.
    pub(crate) vault: std::sync::OnceLock<Arc<Mutex<crate::store::Store>>>,
    /// Where Google is (a local fake in tests).
    pub(crate) google_at: Mutex<Option<crate::accounts::google::Endpoints>>,
    /// The owner's Google OAuth client, from the loader.
    pub(crate) google_client: Mutex<Option<crate::accounts::google::Client>>,
    /// Connectors picked lately, with the turns their tools stay loaded.
    kept: Mutex<HashMap<String, u32>>,
    /// The owner's GitHub OAuth app, from the loader.
    pub(crate) github_client: Mutex<Option<crate::accounts::oauth::Preset>>,
    /// Shows Google's own approval questions in OSCAR's approval UI.
    pub(crate) google_ask: std::sync::OnceLock<crate::accounts::google::Asker>,
}

impl Mcp {
    /// The tools of every ready (or stopped, restartable) server.
    pub fn tools(&self) -> Vec<McpTool> {
        let slots = self.slots.lock().unwrap();
        let mut names: Vec<&String> = slots.keys().collect();
        names.sort();
        names
            .into_iter()
            .flat_map(|n| {
                let s = &slots[n];
                // A stopped server keeps its tools: the next call starts it again.
                if s.state == "ready" || s.state == "stopped" {
                    s.tools.iter().filter(|t| t.for_model).cloned().collect()
                } else {
                    vec![]
                }
            })
            .collect()
    }
    pub fn tool(&self, name: &str) -> Option<McpTool> {
        self.slots
            .lock()
            .unwrap()
            .values()
            // A server held for review offers nothing and runs nothing.
            .filter(|s| s.state != "changed")
            .flat_map(|s| s.tools.iter())
            .find(|t| t.name == name && t.for_model)
            .cloned()
    }
    /// A tool an app page asked to call: it must be that server's and open to pages.
    pub fn app_tool(&self, server: &str, tool: &str) -> Option<McpTool> {
        let slots = self.slots.lock().unwrap();
        let s = slots.get(server).filter(|s| s.state != "changed")?;
        s.tools
            .iter()
            .find(|t| t.tool == tool && t.for_app)
            .cloned()
    }
    /// The page a tool of this server named, as HTML. Only `ui://` pages its own tools name
    /// are read, and only as MCP App HTML.
    pub async fn read_app(&self, server: &str, uri: &str) -> Result<String> {
        let client = {
            let slots = self.slots.lock().unwrap();
            let s = slots
                .get(server)
                .filter(|s| s.state != "changed")
                .ok_or_else(|| anyhow!("The {server} server is not ready."))?;
            if !s.tools.iter().any(|t| t.ui.as_deref() == Some(uri)) {
                return Err(anyhow!("No tool of {server} shows {uri}."));
            }
            s.client
                .clone()
                .ok_or_else(|| anyhow!("The {server} server is not running."))?
        };
        let read = tokio::time::timeout(
            CALL_WAIT,
            client.read_resource(ReadResourceRequestParams::new(uri)),
        )
        .await
        .map_err(|_| anyhow!("The {server} server did not send its page in time."))??;
        let page = read
            .contents
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("The {server} server sent an empty page."))?;
        let (mime, html) = match page {
            ResourceContents::TextResourceContents {
                mime_type, text, ..
            } => (mime_type, text),
            ResourceContents::BlobResourceContents {
                mime_type, blob, ..
            } => {
                use base64::Engine;
                let bytes = base64::engine::general_purpose::STANDARD.decode(blob.trim())?;
                (mime_type, String::from_utf8(bytes)?)
            }
            _ => return Err(anyhow!("The {server} page is in a form OSCAR can't read.")),
        };
        if mime.as_deref().map(|m| m.replace(' ', "")) != Some(APP_MIME.to_owned()) {
            return Err(anyhow!("The {server} page is not an MCP App page."));
        }
        if html.len() > MAX_APP_PAGE {
            return Err(anyhow!("The {server} page is larger than 2 MB."));
        }
        Ok(html)
    }
    pub fn status(&self) -> Vec<ServerStatus> {
        let slots = self.slots.lock().unwrap();
        let mut out: Vec<ServerStatus> = slots
            .iter()
            .map(|(name, s)| ServerStatus {
                name: name.clone(),
                // A server that exited on its own shows so; the next call starts it again.
                state: match &s.client {
                    Some(c) if s.state == "ready" && c.is_transport_closed() => "stopped".into(),
                    _ => s.state.clone(),
                },
                tools: s.tools.iter().map(|t| t.tool.clone()).collect(),
                scopes: s.tools.iter().map(|t| t.name.clone()).collect(),
                reports: s.reports.clone(),
                problem: s.problem.clone(),
                changed: s.changed.clone(),
                now_says: s
                    .changed
                    .iter()
                    .map(|c| match s.tools.iter().find(|t| &t.tool == c) {
                        Some(t) => t
                            .description
                            .trim_start_matches(&format!("[{} server] ", t.server))
                            .chars()
                            .take(400)
                            .collect(),
                        None => "(removed)".into(),
                    })
                    .collect(),
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
    /// Starts (or restarts) a server and lists its tools. A disabled server is only stopped.
    /// `pin` is what the owner approved: a server whose tools differ comes up held
    /// ("changed") instead of ready, in one step, so no call slips in between. Returns the
    /// fingerprint to pin when there was none yet.
    pub async fn connect(
        &self,
        server: Server,
        secrets: Vec<(String, String)>,
        pin: Option<Pin>,
    ) -> Result<Option<Pin>> {
        let name = server.name.clone();
        self.stop(&name).await;
        {
            let mut slots = self.slots.lock().unwrap();
            let slot = slots.entry(name.clone()).or_default();
            slot.server = Some(server.clone());
            slot.state = if server.enabled { "connecting" } else { "off" }.into();
            slot.problem.clear();
            slot.changed.clear();
        }
        if !server.enabled {
            return Ok(None);
        }
        let outcome = tokio::time::timeout(CONNECT_WAIT, self.open(&server, &secrets))
            .await
            .unwrap_or_else(|_| {
                Err(anyhow!(
                    "The server did not start within {} seconds.",
                    CONNECT_WAIT.as_secs()
                ))
            });
        let mut slots = self.slots.lock().unwrap();
        // Removed while starting: drop what came back rather than bring back an empty entry.
        let Some(slot) = slots.get_mut(&name) else {
            return Ok(None);
        };
        if slot.server.as_ref() != Some(&server) {
            // Changed or removed while starting; the newer request owns the slot.
            return Ok(None);
        }
        match outcome {
            Ok((client, tools, reports)) => {
                slot.tools = tools
                    .into_iter()
                    .take(MAX_TOOLS)
                    .map(|t| describe(&name, t))
                    .collect();
                slot.client = Some(Arc::new(client));
                slot.reports = reports;
                let now = fingerprint(&slot.tools);
                let Some(pin) = pin else {
                    slot.state = "ready".into();
                    return Ok(Some(now));
                };
                let changed = differences(&pin, &now);
                if changed.is_empty() {
                    slot.state = "ready".into();
                } else {
                    hold(&name, slot, changed);
                }
                Ok(None)
            }
            Err(e) => {
                let problem = redact(&e.to_string(), &secrets);
                slot.state = "failed".into();
                slot.problem = problem.clone();
                Err(anyhow!(problem))
            }
        }
    }
    /// Shows a server as starting before its connection is attempted.
    pub fn starting(&self, name: &str) {
        let mut slots = self.slots.lock().unwrap();
        let slot = slots.entry(name.to_owned()).or_default();
        slot.state = "connecting".into();
        slot.problem.clear();
    }
    /// Stops a server and forgets its tools.
    pub async fn stop(&self, name: &str) {
        let client = {
            let mut slots = self.slots.lock().unwrap();
            slots.get_mut(name).and_then(|s| {
                s.tools.clear();
                s.state = "off".into();
                s.client.take()
            })
        };
        if let Some(c) = client {
            if let Ok(c) = Arc::try_unwrap(c) {
                let _ = c.cancel().await;
            }
        }
    }
    pub async fn remove(&self, name: &str) {
        self.stop(name).await;
        self.slots.lock().unwrap().remove(name);
    }
    /// The fingerprint of a running or held server's tools, for the owner to trust.
    pub fn fingerprint(&self, name: &str) -> Option<Pin> {
        let slots = self.slots.lock().unwrap();
        let s = slots
            .get(name)
            .filter(|s| s.state == "ready" || s.state == "changed")?;
        Some(fingerprint(&s.tools))
    }
    /// The owner trusted the server's current tools.
    pub fn release(&self, name: &str) {
        let mut slots = self.slots.lock().unwrap();
        if let Some(s) = slots.get_mut(name).filter(|s| s.state == "changed") {
            s.state = "ready".into();
            s.problem.clear();
            s.changed.clear();
        }
    }
    /// The configured server behind a stopped connection, so the caller can restart it.
    pub fn needs_restart(&self, name: &str) -> Option<Server> {
        let slots = self.slots.lock().unwrap();
        let s = slots.get(name)?;
        let closed = s.client.as_ref().is_none_or(|c| c.is_transport_closed());
        (closed && s.server.as_ref().is_some_and(|c| c.enabled)).then(|| s.server.clone())?
    }
    /// Calls one tool. A closed connection is reported, and the next call restarts it.
    pub async fn call(
        &self,
        tool: &McpTool,
        arguments: Map<String, Value>,
        cancel: &CancellationToken,
    ) -> Result<CallToolResult> {
        let (client, wait) = self
            .slots
            .lock()
            .unwrap()
            .get(&tool.server)
            .and_then(|s| {
                let wait = s.server.as_ref().map_or(CALL_WAIT, Server::call_wait);
                s.client.clone().map(|c| (c, wait))
            })
            .ok_or_else(|| anyhow!("The {} server is not running.", tool.server))?;
        let request = CallToolRequestParams::new(tool.tool.clone()).with_arguments(arguments);
        // Dropping the call (stop or timeout) tells the server to cancel it.
        let outcome = tokio::select! {
            _ = cancel.cancelled() => return Err(anyhow!("Stopped.")),
            r = tokio::time::timeout(wait, client.call_tool(request)) => r,
        };
        match outcome {
            Err(_) => Err(anyhow!(
                "The {} server did not answer within {} seconds.",
                tool.server,
                wait.as_secs()
            )),
            Ok(Err(e)) => {
                if client.is_transport_closed() {
                    let mut slots = self.slots.lock().unwrap();
                    if let Some(s) = slots.get_mut(&tool.server) {
                        s.state = "stopped".into();
                        s.problem =
                            "The server stopped. OSCAR restarts it on the next call.".into();
                    }
                    return Err(anyhow!("The {} server stopped.", tool.server));
                }
                Err(anyhow!("The {} server refused the call: {e}", tool.server))
            }
            Ok(Ok(r)) => Ok(r),
        }
    }
}

impl Mcp {
    /// A local program waits to be started until a turn picks it (or a call needs it).
    pub fn idle(&self, server: Server) {
        let mut slots = self.slots.lock().unwrap();
        let slot = slots.entry(server.name.clone()).or_default();
        slot.state = if server.enabled { "idle" } else { "off" }.into();
        slot.server = Some(server);
    }
    pub fn idle_servers(&self) -> Vec<String> {
        let slots = self.slots.lock().unwrap();
        slots.iter().filter(|(_, s)| s.state == "idle").map(|(n, _)| n.clone()).collect()
    }
    /// A picked connector stays loaded for the next few turns.
    pub fn keep(&self, name: &str) {
        self.kept.lock().unwrap().insert(name.to_owned(), crate::offer::KEEP_TURNS);
    }
    pub fn kept(&self) -> Vec<String> {
        self.kept.lock().unwrap().keys().cloned().collect()
    }
    /// One turn passed.
    pub fn tick(&self) {
        self.kept.lock().unwrap().retain(|_, n| {
            *n -= 1;
            *n > 0
        });
    }
    /// The registered app a server's sign-in needs, if any. GitHub without one isn't set up here.
    pub(crate) fn preset(&self, url: &str) -> Result<Option<crate::accounts::oauth::Preset>> {
        if !crate::accounts::oauth::is_github(url) {
            return Ok(None);
        }
        self.github_client
            .lock()
            .unwrap()
            .clone()
            .map(Some)
            .ok_or_else(|| anyhow!("GitHub is not set up on this machine."))
    }
    pub(crate) fn github_ready(&self) -> bool {
        self.github_client.lock().unwrap().is_some()
    }
    fn vault(&self) -> Result<Arc<Mutex<crate::store::Store>>> {
        self.vault
            .get()
            .cloned()
            .ok_or_else(|| anyhow!("Connections aren't ready yet."))
    }
    async fn open(
        &self,
        server: &Server,
        secrets: &[(String, String)],
    ) -> Result<(Client, Vec<Tool>, String)> {
        match (&server.transport, &server.account) {
            (Transport::Builtin { name }, _) if crate::accounts::google::is_product(name) => {
                use crate::accounts::google::{self, Endpoints, Google, Handler};
                use rmcp::ServiceExt;
                let vault = self.vault()?;
                let client = self
                    .google_client
                    .lock()
                    .unwrap()
                    .clone()
                    .ok_or_else(|| anyhow!("Google is not set up on this machine."))?;
                let at = self.google_at.lock().unwrap().clone().unwrap_or_else(Endpoints::google);
                let g = Google::new(vault.clone(), client, at)?;
                let first = google::accounts(&vault.lock().unwrap()).into_iter().next().map(|a| a.id);
                let tools = g.list_tools(name, first.as_deref()).await?;
                let ask = self.google_ask.get().cloned().unwrap_or_else(|| {
                    Arc::new(|_, _, _, _| Box::pin(async { None }) as std::pin::Pin<Box<dyn std::future::Future<Output = Option<String>> + Send>>)
                });
                let handler = Handler { google: g, server: name.clone(), tools, ask };
                let (here, there) = tokio::io::duplex(1 << 20);
                tokio::spawn(async move {
                    if let Ok(running) = handler.serve(there).await {
                        let _ = running.waiting().await;
                    }
                });
                let client = client_config().serve(here).await?;
                finish(client).await
            }
            (Transport::Builtin { name }, _) => Err(anyhow!("OSCAR has no built-in server called {name}.")),
            (Transport::Http { url }, Some(account)) => {
                use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
                let http = reqwest::Client::builder()
                    .redirect(reqwest::redirect::Policy::none())
                    .timeout(server.call_wait())
                    .build()?;
                let preset = self.preset(url)?;
                let auth = crate::accounts::oauth::client(self.vault()?, account, url, preset.as_ref(), http).await?;
                let config = StreamableHttpClientTransportConfig::with_uri(url.as_str());
                let client = client_config()
                    .serve(StreamableHttpClientTransport::with_client(auth, config))
                    .await?;
                finish(client).await
            }
            _ => open(server, secrets).await,
        }
    }
}

async fn open(
    server: &Server,
    secrets: &[(String, String)],
) -> Result<(Client, Vec<Tool>, String)> {
    let client = match &server.transport {
        Transport::Stdio { command, args, env } => {
            let child = child(command, args, env, secrets)?;
            client_config().serve(child).await?
        }
        Transport::Http { url } => {
            use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
            let mut headers = reqwest::header::HeaderMap::new();
            for (k, v) in secrets {
                headers.insert(
                    reqwest::header::HeaderName::from_bytes(k.as_bytes())?,
                    reqwest::header::HeaderValue::from_str(v)?,
                );
            }
            // No redirects: reqwest strips only standard auth headers on a cross-host hop, so a
            // custom secret header would follow the server wherever it pointed.
            let http = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .default_headers(headers)
                .timeout(server.call_wait())
                .build()?;
            let config = StreamableHttpClientTransportConfig::with_uri(url.as_str());
            client_config()
                .serve(StreamableHttpClientTransport::with_client(http, config))
                .await?
        }
        Transport::Builtin { .. } => unreachable!("built-in servers open through Mcp::open"),
    };
    finish(client).await
}

async fn finish(client: Client) -> Result<(Client, Vec<Tool>, String)> {
    let tools = client.list_all_tools().await?;
    let reports = client
        .peer_info()
        .and_then(|i| {
            i.server_info
                .as_ref()
                .map(|s| format!("{} {}", s.name, s.version))
        })
        .unwrap_or_default();
    Ok((client, tools, crate::text::truncate(&reports, 80)))
}

/// Environment a child may see: what Windows programs and npx/uvx need to run, nothing else.
/// OSCAR's own environment can hold provider keys, so it is never passed on.
const PASSED: &[&str] = &[
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATH",
    "Path",
    "PATHEXT",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "APPDATA",
    "LOCALAPPDATA",
    "ProgramData",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "CommonProgramFiles",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "OS",
    "HOME",
    "LANG",
];

fn child(
    command: &str,
    args: &[String],
    env: &BTreeMap<String, String>,
    secrets: &[(String, String)],
) -> Result<TokioChildProcess> {
    let program = rmcp::transport::which_command(command)
        .map_err(|_| anyhow!("{command} was not found on this computer."))?;
    let mut program = program;
    program.args(args);
    clean_env(&mut program);
    program.envs(env).envs(secrets.iter().map(|(k, v)| (k, v)));
    let (process, _stderr) = TokioChildProcess::builder(contained(program))
        .stderr(std::process::Stdio::null())
        .spawn()?;
    Ok(process)
}

/// Clears a child's environment down to what programs need to run.
pub(crate) fn clean_env(program: &mut tokio::process::Command) {
    program.env_clear();
    for name in PASSED {
        if let Ok(v) = std::env::var(name) {
            program.env(name, v);
        }
    }
}

/// A child that dies with OSCAR, takes its own children with it, and opens no window.
pub(crate) fn contained(program: tokio::process::Command) -> process_wrap::tokio::CommandWrap {
    let mut wrapped = process_wrap::tokio::CommandWrap::from(program);
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        // A job object ends npx's node grandchild along with it; no console window flashes.
        wrapped
            .wrap(process_wrap::tokio::CreationFlags(CREATE_NO_WINDOW))
            .wrap(process_wrap::tokio::JobObject);
    }
    wrapped.wrap(process_wrap::tokio::KillOnDrop);
    wrapped
}

/// Namespaces a tool and keeps the server's text short; it is shown to the model as a claim.
fn describe(server: &str, t: Tool) -> McpTool {
    let tool = t.name.to_string();
    let clean: String = tool
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut name = format!("mcp__{server}__{clean}");
    if name.len() > 64 || clean != tool {
        use sha2::Digest;
        let hash = sha2::Sha256::digest(tool.as_bytes());
        let tag: String = hash.iter().take(3).map(|b| format!("{b:02x}")).collect();
        name = format!("{}_{tag}", &name[..name.len().min(57)]);
    }
    let hints = t.annotations.as_ref();
    let description = t.description.as_deref().unwrap_or_default();
    let (ui, for_model, for_app) = app_meta(t.meta.as_ref().map(|m| &m.0));
    McpTool {
        name,
        server: server.to_owned(),
        description: format!(
            "[{server} server] {}",
            crate::text::truncate(description, 600)
        ),
        parameters: Value::Object((*t.input_schema).clone()),
        claims_read_only: hints.and_then(|a| a.read_only_hint).unwrap_or(false),
        claims_destructive: hints.and_then(|a| a.destructive_hint).unwrap_or(false),
        tool,
        ui,
        for_model,
        for_app,
    }
}

/// A tool's MCP Apps metadata: its `ui://` page and who may call it (default: both).
fn app_meta(meta: Option<&Map<String, Value>>) -> (Option<String>, bool, bool) {
    let Some(meta) = meta else {
        return (None, true, true);
    };
    let ui = meta.get("ui");
    let uri = ui
        .and_then(|u| u.get("resourceUri"))
        .or_else(|| meta.get("ui/resourceUri")) // The deprecated flat key.
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("ui://") && u.len() <= 512)
        .map(str::to_owned);
    match ui
        .and_then(|u| u.get("visibility"))
        .and_then(Value::as_array)
    {
        Some(v) => {
            let has = |w: &str| v.iter().any(|x| x.as_str() == Some(w));
            (uri, has("model"), has("app"))
        }
        None => (uri, true, true),
    }
}

/// Tool name -> a short hash of what the server says the tool does and takes.
pub type Pin = BTreeMap<String, String>;

/// What each tool looks like to the model: a short hash of its description and inputs.
/// The owner approves this when adding a server; a later difference holds the server.
fn fingerprint(tools: &[McpTool]) -> Pin {
    use sha2::Digest;
    tools
        .iter()
        .map(|t| {
            let mut h = sha2::Sha256::new();
            // What the server sent, without OSCAR's own label, which follows renames.
            let label = format!("[{} server] ", t.server);
            let said = t.description.strip_prefix(&label).unwrap_or(&t.description);
            h.update(said.as_bytes());
            h.update([0]);
            h.update(t.parameters.to_string().as_bytes());
            let hex: String = h.finalize()[..8]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            (t.tool.clone(), hex)
        })
        .collect()
}

/// Tools added, changed or gone since the pin, sorted.
fn differences(pin: &Pin, now: &Pin) -> Vec<String> {
    let mut changed: Vec<String> = now
        .iter()
        .filter(|(t, h)| pin.get(*t) != Some(h))
        .map(|(t, _)| t.clone())
        .chain(pin.keys().filter(|t| !now.contains_key(*t)).cloned())
        .collect();
    changed.sort();
    changed
}

fn hold(name: &str, s: &mut Slot, changed: Vec<String>) {
    let what = match changed.len() {
        1 => "a tool".to_string(),
        n => format!("{n} tools"),
    };
    s.state = "changed".into();
    s.problem = format!(
        "{name} changed {what} since you added it. Its tools won't run until you trust them again."
    );
    s.changed = changed;
}

/// The text the model reads from a result, marked as untrusted.
pub fn result_text(r: &CallToolResult) -> String {
    let content = serde_json::to_value(&r.content).unwrap_or_default();
    let mut parts = vec![];
    for item in content.as_array().into_iter().flatten() {
        match item["type"].as_str() {
            Some("text") => parts.push(item["text"].as_str().unwrap_or_default().to_owned()),
            Some("resource") => match item["resource"]["text"].as_str() {
                Some(t) => parts.push(t.to_owned()),
                None => parts.push("[binary resource omitted]".into()),
            },
            Some(other) => parts.push(format!("[{other} omitted]")),
            None => {}
        }
    }
    if parts.is_empty() {
        if let Some(s) = &r.structured_content {
            parts.push(s.to_string());
        }
    }
    parts.join("\n")
}

/// Removes secret values from text that may be shown or stored.
pub fn redact(text: &str, secrets: &[(String, String)]) -> String {
    let mut out = text.to_owned();
    for (_, v) in secrets {
        if v.len() >= 4 {
            out = out.replace(v.as_str(), "[secret]");
        }
    }
    out
}

#[cfg(test)]
mod apps {
    use super::*;
    use serde_json::json;

    fn meta(v: Value) -> (Option<String>, bool, bool) {
        app_meta(v.as_object())
    }
    #[test]
    fn app_metadata_is_read_strictly() {
        assert_eq!(app_meta(None), (None, true, true));
        assert_eq!(
            meta(json!({"ui": {"resourceUri": "ui://clock/app.html"}})),
            (Some("ui://clock/app.html".into()), true, true)
        );
        assert_eq!(
            meta(json!({"ui/resourceUri": "ui://old/app.html"}))
                .0
                .as_deref(),
            Some("ui://old/app.html")
        );
        // Only ui:// pages; anything else is ignored.
        assert_eq!(
            meta(json!({"ui": {"resourceUri": "https://x.test/app"}})).0,
            None
        );
        assert_eq!(
            meta(json!({"ui": {"resourceUri": "ui://a", "visibility": ["app"]}})),
            (Some("ui://a".into()), false, true)
        );
        assert_eq!(
            meta(json!({"ui": {"visibility": ["model"]}})),
            (None, true, false)
        );
    }
}

#[cfg(test)]
mod github_sign_in {
    use super::Mcp;
    use crate::accounts::oauth::{github_scopes, Preset};

    #[test]
    fn github_needs_the_owners_app_and_nothing_else_does() {
        let mcp = Mcp::default();
        let github = "https://api.githubcopilot.com/mcp/";
        assert!(!mcp.github_ready());
        let missing = mcp.preset(github).unwrap_err().to_string();
        assert_eq!(missing, "GitHub is not set up on this machine.");
        assert!(mcp.preset("https://mcp.notion.com/mcp").unwrap().is_none());
        *mcp.github_client.lock().unwrap() = Some(Preset { id: "id".into(), secret: "s".into(), scopes: github_scopes() });
        assert!(mcp.github_ready());
        let p = mcp.preset("https://api.githubcopilot.com/mcp").unwrap().unwrap();
        assert_eq!(p.scopes, ["repo", "read:org", "read:user"]);
    }
}
