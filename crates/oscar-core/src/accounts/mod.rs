//! Connections: what OSCAR can reach. A connection is a sign-in (OAuth) and the MCP servers it
//! opens, with what they may do in plain words. Chat, Memory, Search and Automations all read
//! this one object. Tokens are sealed with Windows DPAPI and never leave this module.
pub mod actions;
pub mod chat;
pub mod google;
pub mod loopback;
pub mod oauth;

use crate::{
    mcp::{McpTool, ServerStatus},
    permission::{Mode, Risk},
    providers::secure,
    store::{Store, ToolCallRecord},
};
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// A sign-in as stored. The sealed token never appears here.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// "google", or the MCP server's name for a server that signs in itself.
    pub id: String,
    /// "google" or "mcp".
    pub kind: String,
    pub label: String,
    /// Who it signed in as, when the provider says (an email address).
    pub who: String,
    pub scopes: Vec<String>,
    /// The MCP servers this sign-in opens.
    pub servers: Vec<String>,
    pub connected: String,
    /// When the sign-in is expected to lapse (Google testing-mode apps: 7 days).
    pub expires: Option<String>,
    /// "connected", "expired" (sign in again) or "revoked".
    pub state: String,
}

/// One connection as the owner sees it, everywhere: Settings, chat and Automations.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: String,
    /// "google", "mcp" (signs in) or "server" (the owner's own, with typed secrets).
    pub kind: String,
    pub label: String,
    pub who: String,
    /// "connected", "connecting", "expired", "failed", "off" or "held".
    pub state: String,
    /// What it can reach, in plain words ("Gmail, read only").
    pub reaches: Vec<String>,
    /// What it may do under the current permission mode ("Can read", "Asks before changing").
    pub trust: Vec<String>,
    pub servers: Vec<String>,
    pub tools: Vec<String>,
    pub expires: Option<String>,
    pub problem: String,
    /// Whose account it is (Slice 09): "oscar" (OSCAR's own), "personal" (the owner's
    /// personal one) or "other" (the owner's other accounts). Empty until the owner says.
    pub role: String,
    /// The latest calls through it, already redacted.
    pub activity: Vec<ToolCallRecord>,
}

/// What a set of tools may do under `mode`, in at most three short phrases.
pub fn trust_words(risks: &[Risk], mode: Mode) -> Vec<String> {
    let has = |r: Risk| risks.contains(&r);
    let mut words = vec![];
    if has(Risk::Read) || has(Risk::Egress) {
        words.push("Can read".to_string());
    }
    if has(Risk::Write) {
        words.push(match mode {
            Mode::Full => "Changes without asking",
            _ => "Asks before changing",
        }
        .into());
    }
    words.push(
        if has(Risk::Destructive) {
            if mode == Mode::Full {
                "Can delete"
            } else {
                "Asks before deleting"
            }
        } else {
            "Never deletes"
        }
        .into(),
    );
    words
}

/// Plain words for a granted scope; unknown scopes are shown as they are.
pub fn scope_words(scope: &str) -> String {
    let short = scope.trim_start_matches("https://www.googleapis.com/auth/");
    let product = short.split('.').next().unwrap_or(short);
    match product {
        "openid" | "email" | "profile" | "userinfo" => "Your name and email".into(),
        "gmail" => "Gmail".into(),
        "drive" => "Drive".into(),
        "calendar" => "Calendar".into(),
        "tasks" => "Tasks".into(),
        "contacts" | "directory" => "Contacts".into(),
        _ => scope.to_string(),
    }
}

impl Store {
    pub fn accounts(&self) -> Result<Vec<Account>> {
        self.rows(
            "SELECT id,kind,label,who,scopes,servers,connected,expires,state FROM accounts ORDER BY label",
            [],
            read_account,
        )
    }
    pub fn account(&self, id: &str) -> Result<Option<Account>> {
        self.row(
            "SELECT id,kind,label,who,scopes,servers,connected,expires,state FROM accounts WHERE id=?",
            [id],
            read_account,
        )
    }
    /// Saves an account and, when given, its token (sealed first).
    pub fn save_account(&self, account: &Account, token: Option<&str>) -> Result<()> {
        let sealed = token.map(secure::protect).transpose()?;
        self.db.execute(
            "INSERT INTO accounts(id,kind,label,who,scopes,servers,connected,expires,state,sealed)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(id) DO UPDATE SET kind=excluded.kind,label=excluded.label,who=excluded.who,
               scopes=excluded.scopes,servers=excluded.servers,connected=excluded.connected,
               expires=excluded.expires,state=excluded.state,sealed=COALESCE(excluded.sealed,accounts.sealed)",
            params![
                account.id,
                account.kind,
                account.label,
                account.who,
                serde_json::to_string(&account.scopes)?,
                serde_json::to_string(&account.servers)?,
                account.connected,
                account.expires,
                account.state,
                sealed
            ],
        )?;
        Ok(())
    }
    /// The account's token, unsealed. Only the OAuth code in this module calls it.
    pub(crate) fn account_token(&self, id: &str) -> Result<Option<String>> {
        let sealed: Option<Option<String>> =
            self.row("SELECT sealed FROM accounts WHERE id=?", [id], |r| r.get(0))?;
        sealed.flatten().map(|s| secure::unprotect(&s)).transpose()
    }
    pub(crate) fn seal_account_token(&self, id: &str, token: Option<&str>) -> Result<()> {
        let sealed = token.map(secure::protect).transpose()?;
        let n = self
            .db
            .execute("UPDATE accounts SET sealed=?2 WHERE id=?1", params![id, sealed])?;
        if n == 0 {
            return Err(anyhow!("There is no connection called {id}."));
        }
        Ok(())
    }
    pub fn set_account_state(&self, id: &str, state: &str) -> Result<()> {
        self.db
            .execute("UPDATE accounts SET state=?2 WHERE id=?1", params![id, state])?;
        Ok(())
    }
    /// Whose an account is, and the owner's own name for it. A new sign-in never resets them.
    pub fn set_account_identity(&self, id: &str, role: Option<&str>, label: Option<&str>) -> Result<()> {
        if let Some(role) = role {
            if !["oscar", "personal", "other", ""].contains(&role) {
                return Err(anyhow!("An account is OSCAR's, your personal one, or another of yours."));
            }
            // One personal account: choosing a new one moves the old one to the others.
            if role == "personal" {
                self.db.execute("UPDATE accounts SET role='other' WHERE role='personal' AND id!=?", [id])?;
            }
            self.db.execute("UPDATE accounts SET role=?2 WHERE id=?1", params![id, role])?;
        }
        if let Some(label) = label {
            let label = label.trim();
            if label.chars().count() > 40 {
                return Err(anyhow!("Keep the label under 40 characters."));
            }
            self.db.execute("UPDATE accounts SET own_label=?2 WHERE id=?1", params![id, label])?;
        }
        Ok(())
    }
    /// id → (role, the owner's label).
    pub fn account_identities(&self) -> Result<std::collections::HashMap<String, (String, String)>> {
        Ok(self
            .rows("SELECT id,role,own_label FROM accounts", [], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))?
            .into_iter()
            .collect())
    }
    pub fn remove_account(&self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM accounts WHERE id=?", [id])?;
        Ok(())
    }
}

fn read_account(r: &rusqlite::Row<'_>) -> rusqlite::Result<Account> {
    let list = |s: String| serde_json::from_str::<Vec<String>>(&s).unwrap_or_default();
    Ok(Account {
        id: r.get(0)?,
        kind: r.get(1)?,
        label: r.get(2)?,
        who: r.get(3)?,
        scopes: list(r.get(4)?),
        servers: list(r.get(5)?),
        connected: r.get(6)?,
        expires: r.get(7)?,
        state: r.get(8)?,
    })
}

/// Builds the owner-facing connections from accounts, their servers' live state and tools.
pub fn connections(
    store: &Store,
    status: &[ServerStatus],
    tools: &[McpTool],
    risk: impl Fn(&McpTool) -> Risk,
    mode: Mode,
) -> Result<Vec<Connection>> {
    let accounts = store.accounts()?;
    let owned: Vec<&String> = accounts.iter().flat_map(|a| &a.servers).collect();
    let view = |id: &str, kind: &str, label: &str, servers: Vec<String>| -> Result<Connection> {
        let mine: Vec<&McpTool> = tools.iter().filter(|t| servers.contains(&t.server)).collect();
        let mut risks: Vec<Risk> = mine.iter().map(|t| risk(t)).collect();
        risks.dedup();
        let live: Vec<&ServerStatus> = status.iter().filter(|s| servers.contains(&s.name)).collect();
        let state = live
            .iter()
            .map(|s| s.state.as_str())
            .find(|s| *s != "ready")
            .unwrap_or(if live.is_empty() { "off" } else { "ready" });
        Ok(Connection {
            id: id.into(),
            kind: kind.into(),
            label: label.into(),
            who: String::new(),
            state: if state == "ready" { "connected" } else { state }.into(),
            reaches: vec![],
            trust: if mine.is_empty() { vec![] } else { trust_words(&risks, mode) },
            tools: mine.iter().map(|t| t.tool.clone()).collect(),
            problem: live.iter().map(|s| s.problem.clone()).find(|p| !p.is_empty()).unwrap_or_default(),
            activity: store.activity_for(&servers, 5)?,
            servers,
            expires: None,
            role: String::new(),
        })
    };
    let mut out = vec![];
    let identities = store.account_identities()?;
    for a in &accounts {
        let (role, own) = identities.get(&a.id).cloned().unwrap_or_default();
        let label = if own.is_empty() { a.label.clone() } else { own };
        let mut c = view(&a.id, &a.kind, &label, a.servers.clone())?;
        c.role = role;
        c.who = a.who.clone();
        c.reaches = a.scopes.iter().map(|s| scope_words(s)).filter(|w| w != "Your name and email").fold(vec![], |mut v, w| { if !v.contains(&w) { v.push(w) } v });
        c.expires = a.expires.clone();
        if a.state != "connected" {
            c.state = a.state.clone();
        }
        out.push(c);
    }
    for s in store.mcp_servers()? {
        if owned.contains(&&s.name) {
            continue;
        }
        let mut c = view(&s.name, "server", &s.name, vec![s.name.clone()])?;
        if !s.enabled {
            c.state = "off".into();
        }
        out.push(c);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trust_reads_in_plain_words() {
        assert_eq!(
            trust_words(&[Risk::Read, Risk::Write], Mode::Secure),
            ["Can read", "Asks before changing", "Never deletes"]
        );
        assert_eq!(trust_words(&[Risk::Read], Mode::Ask), ["Can read", "Never deletes"]);
        assert_eq!(
            trust_words(&[Risk::Destructive], Mode::Full),
            ["Can delete"]
        );
    }
}
