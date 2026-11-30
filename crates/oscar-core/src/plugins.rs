//! Plugins in the existing Claude Code shape: `.claude-plugin/plugin.json`, `skills/`, and
//! `.mcp.json`. OSCAR uses the skills and MCP servers; it never runs hooks, commands or
//! agents, and refuses a plugin that ships native code. The owner sees what a plugin brings
//! before it is installed.
use crate::{
    mcp::{Server, Transport},
    runtime::Runtime,
    skills,
    store::ServerForm,
};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const NATIVE: &[&str] = &[
    "exe", "dll", "node", "so", "dylib", "bin", "com", "msi", "msp", "scr", "sys", "bat", "cmd",
    "pyd", "jar", "class", "wasm", "vbs", "vbe", "wsf", "wsh", "hta", "cpl", "ocx", "lnk", "pif",
    "ps1", "psm1", "reg", "appx", "msix",
];
const MAX_FILES: usize = 2000;
const MAX_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRecord {
    pub name: String,
    pub version: String,
    pub description: String,
    /// The OSCAR server names it added.
    pub servers: Vec<String>,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedServer {
    /// The name it is saved under in OSCAR.
    pub name: String,
    /// What will run, or where it connects.
    pub runs: String,
    /// Secrets the owner must add before it can start.
    pub needs: Vec<String>,
    #[serde(skip)]
    pub server: Option<Server>,
}

/// What installing would bring, shown to the owner first.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSummary {
    pub name: String,
    pub version: String,
    pub description: String,
    pub skills: Vec<Value>,
    pub servers: Vec<PlannedServer>,
    /// Parts OSCAR will not use.
    pub ignored: Vec<String>,
    /// Why it cannot be installed, if it cannot.
    pub refused: Option<String>,
    /// A hash of every file reviewed; install refuses a folder that has changed since.
    pub digest: String,
}

#[derive(Debug, Deserialize)]
pub struct InstallForm {
    pub folder: String,
    pub digest: String,
}

#[derive(Deserialize, Default)]
struct Manifest {
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default, rename = "mcpServers")]
    mcp_servers: Option<Value>,
}

fn slug(text: &str, max: usize) -> String {
    let s: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s.trim_matches('-').to_owned();
    s.chars()
        .take(max)
        .collect::<String>()
        .trim_matches('-')
        .to_owned()
}

/// Reads a plugin folder without changing anything. `root` is where it would be installed.
pub fn inspect(folder: &Path, root: Option<&Path>) -> Result<PluginSummary> {
    let manifest_file = [".claude-plugin/plugin.json", "plugin.json"]
        .iter()
        .map(|p| folder.join(p))
        .find(|p| p.is_file())
        .ok_or_else(|| anyhow!("This folder has no .claude-plugin/plugin.json."))?;
    let manifest: Manifest = serde_json::from_str(&std::fs::read_to_string(manifest_file)?)
        .map_err(|_| anyhow!("plugin.json could not be read."))?;
    let name = slug(manifest.name.as_deref().unwrap_or_default(), 32);
    if name.is_empty() {
        return Err(anyhow!("plugin.json has no name."));
    }
    let mut refused = None;
    let (mut count, mut bytes) = (0usize, 0u64);
    let mut stack = vec![folder.to_owned()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)?.flatten() {
            let p = e.path();
            let meta = std::fs::symlink_metadata(&p)?;
            if meta.file_type().is_symlink() {
                refused.get_or_insert_with(|| {
                    "It contains a link to somewhere outside it.".to_owned()
                });
            } else if meta.is_dir() {
                stack.push(p);
            } else {
                count += 1;
                bytes += meta.len();
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if NATIVE.contains(&ext.as_str()) {
                    let rel = p
                        .strip_prefix(folder)
                        .unwrap_or(&p)
                        .to_string_lossy()
                        .replace('\\', "/");
                    refused.get_or_insert_with(|| format!("It ships native code ({rel})."));
                }
            }
        }
        if count > MAX_FILES || bytes > MAX_BYTES {
            refused.get_or_insert_with(|| "It is larger than 2000 files or 50 MB.".to_owned());
            break;
        }
    }
    let disabled = Default::default();
    let skills = skills::discover(&[(folder.join("skills"), format!("plugin:{name}"))], &disabled)
        .into_iter()
        .map(|s| json!({"name": s.name, "description": s.description, "scripts": s.scripts, "problem": s.problem}))
        .collect();
    let installed = root.map_or_else(|| folder.to_owned(), |r| r.join(&name));
    let mut servers = vec![];
    let declared = match std::fs::read_to_string(folder.join(".mcp.json")) {
        Ok(text) => Some(
            serde_json::from_str::<Value>(&text)
                .map_err(|_| anyhow!(".mcp.json could not be read."))?,
        ),
        Err(_) => manifest.mcp_servers.clone().filter(Value::is_object),
    };
    if let Some(declared) = declared {
        let map = declared.get("mcpServers").cloned().unwrap_or(declared);
        for (key, config) in map.as_object().into_iter().flatten() {
            servers.push(plan(&name, key, config, &installed)?);
        }
    }
    let mut ignored = vec![];
    for part in ["hooks", "commands", "agents", "output-styles"] {
        if folder.join(part).exists() {
            ignored.push(part.to_owned());
        }
    }
    Ok(PluginSummary {
        name,
        version: manifest.version.unwrap_or_default(),
        description: manifest.description.unwrap_or_default(),
        skills,
        servers,
        ignored,
        refused,
        digest: digest(folder)?,
    })
}

/// Every file's path and bytes, in order, hashed: what the owner reviewed, exactly.
fn digest(folder: &Path) -> Result<String> {
    use sha2::Digest;
    let mut files = vec![];
    let mut stack = vec![folder.to_owned()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)?.flatten() {
            let meta = std::fs::symlink_metadata(e.path())?;
            if meta.is_dir() && e.file_name() != ".git" {
                stack.push(e.path());
            } else if meta.is_file() {
                files.push(e.path());
            }
        }
    }
    files.sort();
    let mut hash = sha2::Sha256::new();
    for f in files {
        let rel = f
            .strip_prefix(folder)
            .unwrap_or(&f)
            .to_string_lossy()
            .replace('\\', "/");
        hash.update(rel.as_bytes());
        hash.update([0]);
        hash.update(std::fs::read(&f)?);
        hash.update([0]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// One declared server as OSCAR would save it. `${VAR}` values become secrets to fill in.
fn plan(plugin: &str, key: &str, config: &Value, installed: &Path) -> Result<PlannedServer> {
    let root = installed.to_string_lossy().replace('\\', "/");
    let fill = |v: &str| v.replace("${CLAUDE_PLUGIN_ROOT}", &root);
    let name = slug(&format!("{plugin}-{key}"), 24);
    let mut needs = vec![];
    let transport = if let Some(url) = config["url"].as_str() {
        for (h, v) in config["headers"].as_object().into_iter().flatten() {
            if v.is_string() {
                needs.push(h.clone());
            }
        }
        Transport::Http { url: fill(url) }
    } else {
        let command = fill(
            config["command"]
                .as_str()
                .ok_or_else(|| anyhow!("{key} has no command."))?,
        );
        let args = config["args"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(fill)
            .collect();
        let mut env = BTreeMap::new();
        for (k, v) in config["env"].as_object().into_iter().flatten() {
            let v = v.as_str().unwrap_or_default();
            if v.contains("${") {
                needs.push(k.clone());
            } else {
                env.insert(k.clone(), fill(v));
            }
        }
        Transport::Stdio { command, args, env }
    };
    let runs = match &transport {
        Transport::Stdio { command, args, .. } => format!("{command} {}", args.join(" ")),
        Transport::Http { url } => url.clone(),
        Transport::Builtin { name } => name.clone(),
    };
    let server = Server {
        name: name.clone(),
        transport,
        enabled: needs.is_empty(),
        secrets: vec![],
        timeout_seconds: None,
        account: None,
    };
    server.validate()?;
    Ok(PlannedServer {
        name,
        runs,
        needs,
        server: Some(server),
    })
}

/// Copies files and folders only; a link is never followed.
fn copy(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let target = to.join(e.file_name());
        let kind = e.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if e.file_name() == ".git" {
                continue;
            }
            copy(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

impl Runtime {
    fn plugins_root(&self) -> PathBuf {
        self.data_dir().join("plugins")
    }
    pub(crate) async fn plugins(&self) -> Result<Vec<PluginRecord>> {
        self.read(|s| Ok(s.json::<Vec<PluginRecord>>("plugins")))
            .await
    }
    pub(crate) fn inspect_plugin(&self, folder: &str) -> Result<PluginSummary> {
        inspect(Path::new(folder), Some(&self.plugins_root()))
    }
    /// Installs a plugin the owner has reviewed: copies it, then adds its servers.
    pub(crate) async fn install_plugin(&self, form: InstallForm) -> Result<PluginSummary> {
        let folder = form.folder;
        let summary = self.inspect_plugin(&folder)?;
        if let Some(why) = &summary.refused {
            return Err(anyhow!("OSCAR will not install this plugin. {why}"));
        }
        if summary.digest != form.digest {
            return Err(anyhow!(
                "The plugin folder changed after you reviewed it. Review it again."
            ));
        }
        let mut names: Vec<&str> = summary.servers.iter().map(|p| p.name.as_str()).collect();
        names.sort();
        if let Some(pair) = names.windows(2).find(|w| w[0] == w[1]) {
            return Err(anyhow!(
                "Two of this plugin's servers would both be called {}.",
                pair[0]
            ));
        }
        if self.plugins().await?.iter().any(|p| p.name == summary.name) {
            return Err(anyhow!(
                "{} is already installed. Remove it first.",
                summary.name
            ));
        }
        let existing = self.read(|s| s.mcp_servers()).await?;
        if let Some(clash) = summary
            .servers
            .iter()
            .find(|p| existing.iter().any(|s| s.name == p.name))
        {
            return Err(anyhow!("A server called {} already exists.", clash.name));
        }
        let target = self.plugins_root().join(&summary.name);
        copy(Path::new(&folder), &target)?;
        // What landed must be what was reviewed, byte for byte.
        if digest(&target)? != summary.digest {
            let _ = std::fs::remove_dir_all(&target);
            return Err(anyhow!(
                "The plugin folder changed while it was being copied. Review it again."
            ));
        }
        for planned in &summary.servers {
            let server = planned.server.clone().unwrap();
            self.db(move |s| {
                s.save_mcp_server(&ServerForm {
                    server,
                    secrets: Some(vec![]),
                    previous: None,
                })
            })
            .await?;
        }
        let record = PluginRecord {
            name: summary.name.clone(),
            version: summary.version.clone(),
            description: summary.description.clone(),
            servers: summary.servers.iter().map(|p| p.name.clone()).collect(),
            enabled: true,
        };
        self.db(move |s| {
            let mut all: Vec<PluginRecord> = s.json("plugins");
            all.push(record);
            s.set_json("plugins", &all)
        })
        .await?;
        for planned in summary.servers.iter().filter(|p| p.needs.is_empty()) {
            self.mcp.starting(&planned.name);
            if let Some(me) = self.me.upgrade() {
                let name = planned.name.clone();
                tokio::spawn(async move {
                    let _ = me.connect_server(name).await;
                });
            }
        }
        Ok(summary)
    }
    /// Turning a plugin off hides its skills and stops its servers.
    pub(crate) async fn set_plugin_enabled(&self, name: String, enabled: bool) -> Result<()> {
        let mut all = self.plugins().await?;
        let plugin = all
            .iter_mut()
            .find(|p| p.name == name)
            .ok_or_else(|| anyhow!("There is no plugin called {name}."))?;
        plugin.enabled = enabled;
        let servers = plugin.servers.clone();
        self.db(move |s| s.set_json("plugins", &all)).await?;
        for server in servers {
            let Ok(mut config) = self
                .read({
                    let server = server.clone();
                    move |s| s.mcp_server(&server)
                })
                .await
            else {
                continue;
            };
            // A server still waiting for its secrets stays off until the owner fills them in.
            let missing = enabled && {
                let (server, names) = (server.clone(), config.secrets.clone());
                self.read(move |s| {
                    let have: Vec<String> = s
                        .mcp_secrets(&server)?
                        .into_iter()
                        .map(|(n, _)| n)
                        .collect();
                    Ok(names.iter().any(|n| !have.contains(n)))
                })
                .await
                .unwrap_or(true)
            };
            config.enabled = enabled && !missing;
            let secrets = config.secrets.iter().map(|n| (n.clone(), None)).collect();
            if self
                .db(move |s| {
                    s.save_mcp_server(&ServerForm {
                        server: config,
                        secrets: Some(secrets),
                        previous: None,
                    })
                })
                .await
                .is_ok()
            {
                if enabled && !missing {
                    let _ = self.connect_server(server).await;
                } else {
                    self.mcp.stop(&server).await;
                }
            }
        }
        Ok(())
    }
    pub(crate) async fn remove_plugin(&self, name: String) -> Result<()> {
        let mut all = self.plugins().await?;
        let at = all
            .iter()
            .position(|p| p.name == name)
            .ok_or_else(|| anyhow!("There is no plugin called {name}."))?;
        let plugin = all.remove(at);
        for server in &plugin.servers {
            self.remove_server(server.clone()).await?;
        }
        self.db(move |s| s.set_json("plugins", &all)).await?;
        // Only OSCAR's own copy is deleted; the folder it came from is untouched.
        let copy = self.plugins_root().join(&plugin.name);
        if copy.starts_with(self.plugins_root()) && copy.is_dir() {
            std::fs::remove_dir_all(copy)?;
        }
        Ok(())
    }
}
