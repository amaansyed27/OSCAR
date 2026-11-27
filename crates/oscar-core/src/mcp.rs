//! MCP servers the owner added: their connections and tools, on rmcp (the official SDK).
//! A server's names, descriptions and hints are its own claims. Nothing here trusts them
//! for security; the permission check decides what runs.
use anyhow::{anyhow, Result};
use rmcp::{
    model::{CallToolRequestParams, CallToolResult, Tool},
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

type Client = RunningService<RoleClient, ()>;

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
                    s.tools.clone()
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
            .find(|t| t.name == name)
            .cloned()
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
        let outcome = tokio::time::timeout(CONNECT_WAIT, open(&server, &secrets))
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

async fn open(
    server: &Server,
    secrets: &[(String, String)],
) -> Result<(Client, Vec<Tool>, String)> {
    let client = match &server.transport {
        Transport::Stdio { command, args, env } => {
            let child = child(command, args, env, secrets)?;
            ().serve(child).await?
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
            ().serve(StreamableHttpClientTransport::with_client(http, config))
                .await?
        }
    };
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
