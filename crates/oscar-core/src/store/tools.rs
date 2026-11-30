//! MCP servers, the owner's tool rules, and the audit log of every tool call.
use super::Store;
use crate::{mcp::Server, providers::secure};
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// A server as the owner saves it. A secret left as None keeps its stored value.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerForm {
    pub server: Server,
    /// The complete set of secrets, or None to keep what is stored (the on/off switch).
    #[serde(default)]
    pub secrets: Option<Vec<(String, Option<String>)>>,
    /// The name it had before, when renaming.
    #[serde(default)]
    pub previous: Option<String>,
}

/// One logged tool call, already redacted.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallRecord {
    pub id: i64,
    pub created: String,
    /// "turn" or "automation:<id>".
    pub origin: String,
    pub turn: Option<i64>,
    pub server: String,
    pub tool: String,
    pub arguments: String,
    pub result: String,
    pub ok: bool,
    pub ms: i64,
    pub risk: String,
    pub decision: String,
}

fn pin_key(server: &str) -> String {
    format!("mcp_pin:{server}")
}

impl Store {
    pub fn mcp_servers(&self) -> Result<Vec<Server>> {
        let raw: Vec<String> =
            self.rows("SELECT config FROM mcp_servers ORDER BY name", [], |r| {
                r.get(0)
            })?;
        Ok(raw
            .iter()
            .filter_map(|c| serde_json::from_str(c).ok())
            .collect())
    }
    pub fn mcp_server(&self, name: &str) -> Result<Server> {
        let raw: Option<String> =
            self.row("SELECT config FROM mcp_servers WHERE name=?", [name], |r| {
                r.get(0)
            })?;
        Ok(serde_json::from_str(&raw.ok_or_else(|| {
            anyhow!("There is no server called {name}.")
        })?)?)
    }
    /// Saves a server and its secrets. Secrets no longer named are deleted.
    pub fn save_mcp_server(&self, form: &ServerForm) -> Result<()> {
        let mut server = form.server.clone();
        let name = server.name.clone();
        let previous = form.previous.clone().unwrap_or_else(|| name.clone());
        let secrets: Vec<(String, Option<String>)> = match &form.secrets {
            Some(list) => list.clone(),
            None => self
                .mcp_server(&previous)
                .map(|s| s.secrets)
                .unwrap_or_default()
                .into_iter()
                .map(|n| (n, None))
                .collect(),
        };
        server.secrets = secrets.iter().map(|(n, _)| n.clone()).collect();
        server.validate()?;
        // An owner edit to how the server runs is a fresh approval of what it then offers.
        let rerun = self
            .mcp_server(&previous)
            .map_or(true, |old| old.transport != server.transport);
        self.transaction(|| {
            if rerun {
                self.db.execute(
                    "DELETE FROM settings WHERE key IN (?1, ?2)",
                    params![pin_key(&previous), pin_key(&name)],
                )?;
            } else if previous != name {
                self.db.execute(
                    "UPDATE settings SET key=?1 WHERE key=?2",
                    params![pin_key(&name), pin_key(&previous)],
                )?;
            }
            if previous != name {
                if self.exists("SELECT 1 FROM mcp_servers WHERE name=?", [&name])? {
                    return Err(anyhow!("A server called {name} already exists."));
                }
                self.db.execute(
                    "UPDATE mcp_secrets SET server=?1 WHERE server=?2",
                    params![name, previous],
                )?;
                self.db
                    .execute("DELETE FROM mcp_servers WHERE name=?", [&previous])?;
                // The owner's rules follow the server, so a new server with the old name starts clean.
                self.db.execute(
                    "UPDATE tool_rules SET scope=?1 WHERE scope=?2",
                    params![format!("server:{name}"), format!("server:{previous}")],
                )?;
                let (old, new) = (format!("mcp__{previous}__"), format!("mcp__{name}__"));
                self.db.execute(
                    "UPDATE tool_rules SET scope=?2 || substr(scope, length(?1) + 1) WHERE substr(scope, 1, length(?1))=?1",
                    params![old, new],
                )?;
            }
            for (secret, value) in &secrets {
                match value {
                    Some(v) if !v.is_empty() => {
                        self.db.execute(
                            "INSERT INTO mcp_secrets(server,name,sealed) VALUES(?1,?2,?3) ON CONFLICT(server,name) DO UPDATE SET sealed=excluded.sealed",
                            params![name, secret, secure::protect(v)?],
                        )?;
                    }
                    _ => {
                        if !self.exists(
                            "SELECT 1 FROM mcp_secrets WHERE server=? AND name=?",
                            params![name, secret],
                        )? {
                            return Err(anyhow!("Enter a value for {secret}."));
                        }
                    }
                }
            }
            let kept = serde_json::to_string(&server.secrets)?;
            self.db.execute(
                "DELETE FROM mcp_secrets WHERE server=?1 AND name NOT IN (SELECT value FROM json_each(?2))",
                params![name, kept],
            )?;
            self.db.execute(
                "INSERT INTO mcp_servers(name,config) VALUES(?1,?2) ON CONFLICT(name) DO UPDATE SET config=excluded.config",
                params![name, serde_json::to_string(&server)?],
            )?;
            Ok(())
        })
    }
    /// The tool fingerprint the owner approved for a server, if any.
    pub fn mcp_pin(&self, name: &str) -> Option<std::collections::BTreeMap<String, String>> {
        let raw = self.get(&pin_key(name), "");
        serde_json::from_str(&raw).ok()
    }
    pub fn set_mcp_pin(
        &self,
        name: &str,
        pin: &std::collections::BTreeMap<String, String>,
    ) -> Result<()> {
        self.set(&pin_key(name), serde_json::to_string(pin)?)
    }
    pub fn remove_mcp_server(&self, name: &str) -> Result<()> {
        self.transaction(|| {
            self.db
                .execute("DELETE FROM settings WHERE key=?", [pin_key(name)])?;
            self.db
                .execute("DELETE FROM mcp_secrets WHERE server=?", [name])?;
            self.db
                .execute("DELETE FROM mcp_servers WHERE name=?", [name])?;
            self.db.execute(
                // A literal prefix: LIKE would read `_` as a wildcard and catch similar names.
                "DELETE FROM tool_rules WHERE scope=?1 OR substr(scope, 1, length(?2))=?2",
                params![format!("server:{name}"), format!("mcp__{name}__")],
            )?;
            Ok(())
        })
    }
    /// A server's secret values, for starting it. Never sent to a surface.
    pub fn mcp_secrets(&self, server: &str) -> Result<Vec<(String, String)>> {
        let sealed: Vec<(String, String)> = self.rows(
            "SELECT name,sealed FROM mcp_secrets WHERE server=? ORDER BY name",
            [server],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        sealed
            .into_iter()
            .map(|(n, s)| Ok((n, secure::unprotect(&s)?)))
            .collect()
    }
    /// The owner's rule for a scope: allow, ask or block.
    pub fn tool_rule(&self, scope: &str) -> Result<Option<String>> {
        self.row("SELECT rule FROM tool_rules WHERE scope=?", [scope], |r| {
            r.get(0)
        })
    }
    pub fn tool_rules(&self) -> Result<Vec<(String, String)>> {
        self.rows(
            "SELECT scope,rule FROM tool_rules ORDER BY scope",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    }
    pub fn set_tool_rule(&self, scope: &str, rule: Option<&str>) -> Result<()> {
        match rule {
            Some(r) if ["allow", "ask", "block"].contains(&r) => {
                self.db.execute(
                    "INSERT INTO tool_rules(scope,rule) VALUES(?1,?2) ON CONFLICT(scope) DO UPDATE SET rule=excluded.rule",
                    params![scope, r],
                )?;
            }
            Some(_) => return Err(anyhow!("Use allow, ask or block.")),
            None => {
                self.db
                    .execute("DELETE FROM tool_rules WHERE scope=?", [scope])?;
            }
        }
        Ok(())
    }
    pub fn log_tool_call(&self, r: &ToolCallRecord) -> Result<i64> {
        self.db.execute(
            "INSERT INTO tool_calls(origin,turn,server,tool,arguments,result,ok,ms,risk,decision) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![r.origin, r.turn, r.server, r.tool, r.arguments, r.result, r.ok, r.ms, r.risk, r.decision],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    /// Newest first; `search` matches tool, server, arguments, result or decision.
    pub fn tool_calls(
        &self,
        search: &str,
        before: Option<i64>,
        limit: i64,
    ) -> Result<Vec<ToolCallRecord>> {
        let like = format!("%{}%", search.replace(['%', '_'], ""));
        self.rows(
            "SELECT id,created,origin,turn,server,tool,arguments,result,ok,ms,risk,decision FROM tool_calls
             WHERE id < ?1 AND (?2='%%' OR tool LIKE ?2 OR server LIKE ?2 OR arguments LIKE ?2 OR result LIKE ?2 OR decision LIKE ?2)
             ORDER BY id DESC LIMIT ?3",
            params![before.unwrap_or(i64::MAX), like, limit.clamp(1, 200)],
            read_call,
        )
    }
    /// The latest calls through these servers: one connection's activity.
    pub fn activity_for(&self, servers: &[String], limit: i64) -> Result<Vec<ToolCallRecord>> {
        if servers.is_empty() {
            return Ok(vec![]);
        }
        self.rows(
            "SELECT id,created,origin,turn,server,tool,arguments,result,ok,ms,risk,decision FROM tool_calls
             WHERE server IN (SELECT value FROM json_each(?1)) ORDER BY id DESC LIMIT ?2",
            params![serde_json::to_string(servers)?, limit.clamp(1, 200)],
            read_call,
        )
    }
}

fn read_call(r: &rusqlite::Row<'_>) -> rusqlite::Result<ToolCallRecord> {
    Ok(ToolCallRecord {
        id: r.get(0)?,
        created: r.get(1)?,
        origin: r.get(2)?,
        turn: r.get(3)?,
        server: r.get(4)?,
        tool: r.get(5)?,
        arguments: r.get(6)?,
        result: r.get(7)?,
        ok: r.get(8)?,
        ms: r.get(9)?,
        risk: r.get(10)?,
        decision: r.get(11)?,
    })
}
