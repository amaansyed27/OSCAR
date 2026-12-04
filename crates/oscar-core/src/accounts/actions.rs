//! Connecting, listing and revoking accounts, for every surface (Settings, chat, automations).
use super::{google, oauth, Account};
use crate::{
    event::Event,
    mcp::{Server, Transport},
    permission,
    runtime::Runtime,
    store::ServerForm,
};
use anyhow::{anyhow, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectForm {
    /// "google", or "mcp" for an MCP server that signs in.
    pub kind: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}

/// A name for a server from its address: "mcp.linear.app" → "linear".
fn name_from(url: &str) -> String {
    let host = url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    if host == "localhost" || host.parse::<std::net::IpAddr>().is_ok() || host.starts_with('[') {
        return "local".into();
    }
    let parts: Vec<&str> = host.split('.').filter(|p| !matches!(*p, "mcp" | "api" | "www")).collect();
    let pick = if parts.len() >= 2 { parts[parts.len() - 2] } else { parts.first().copied().unwrap_or("server") };
    let clean: String = pick
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .take(24)
        .collect();
    if clean.is_empty() || clean.starts_with('-') { "server".into() } else { clean }
}

impl Runtime {
    /// Google, when the owner's OAuth client is on this machine (the loader's
    /// OSCAR_GOOGLE_CLIENT_ID and OSCAR_GOOGLE_CLIENT_SECRET).
    pub(crate) fn google(&self) -> Result<google::Google> {
        let client = self
            .mcp
            .google_client
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| anyhow!("Google is not set up on this machine."))?;
        let at = self.mcp.google_at.lock().unwrap().clone().unwrap_or_else(google::Endpoints::google);
        google::Google::new(self.store.clone(), client, at)
    }

    /// Removes one of the default account's Gmail drafts. Gmail's MCP server can make drafts
    /// but can't remove one; Gmail's own API can, under the compose access OSCAR already
    /// holds. Used by the live test to clean up after itself.
    #[doc(hidden)]
    pub async fn google_delete_draft(&self, draft: &str) -> Result<()> {
        let g = self.google()?;
        let account = google::accounts(&self.store.lock().unwrap())
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("No Google account is signed in."))?;
        let token = g.access(&account.id).await?;
        let r = reqwest::Client::new()
            .delete(format!("https://gmail.googleapis.com/gmail/v1/users/me/drafts/{draft}"))
            .bearer_auth(token)
            .send()
            .await?;
        if !r.status().is_success() {
            return Err(anyhow!("Gmail answered {} removing the draft.", r.status()));
        }
        Ok(())
    }

    /// Google's five apps with their tools as Google lists them, and whether this machine
    /// can sign in. Listing needs no sign-in, so it works before the first account.
    pub(crate) async fn google_apps(&self) -> Result<Value> {
        let ready = self.mcp.google_client.lock().unwrap().is_some();
        let at = self.mcp.google_at.lock().unwrap().clone().unwrap_or_else(google::Endpoints::google);
        let client = google::Client { id: String::new(), secret: String::new() };
        let g = google::Google::new(self.store.clone(), client, at)?;
        let lists = futures_util::future::join_all(google::PRODUCTS.iter().map(|(id, _, _)| g.list_tools(id, None))).await;
        let apps: Vec<Value> = google::PRODUCTS
            .iter()
            .zip(lists)
            .map(|((id, name, _), tools)| {
                let tools: Vec<Value> = tools
                    .unwrap_or_default()
                    .iter()
                    .map(|t| {
                        let n = t["name"].as_str().unwrap_or("");
                        json!({ "name": n, "risk": google::risk(id, n).as_str() })
                    })
                    .collect();
                json!({ "id": id, "name": name, "tools": tools })
            })
            .collect();
        // Each account with whose it is and the owner's own label, if set.
        let accounts = self
            .read(|s| {
                let ids = s.account_identities()?;
                google::accounts(s)
                    .into_iter()
                    .map(|a| {
                        let mut v = serde_json::to_value(&a)?;
                        if let Some((role, label)) = ids.get(&a.id) {
                            v["role"] = json!(role);
                            if !label.is_empty() {
                                v["label"] = json!(label);
                            }
                        }
                        Ok(v)
                    })
                    .collect::<Result<Vec<Value>>>()
            })
            .await?;
        Ok(json!({ "ready": ready, "apps": apps, "accounts": accounts }))
    }

    /// Every connection, as the owner sees it.
    pub(crate) async fn connections(&self) -> Result<Value> {
        let status = self.mcp.status();
        let tools = self.mcp.tools();
        let has_client = self.mcp.google_client.lock().unwrap().is_some();
        let signing = self.signing.lock().unwrap().as_ref().map(|(id, _)| id.clone());
        self.read(move |s| {
            let mode = s.settings().permission_mode;
            let risk = |t: &crate::mcp::McpTool| {
                let known = s.mcp_server(&t.server).ok().and_then(|srv| crate::catalog::known_risk(&srv, &t.tool));
                permission::mcp_risk(known, t.claims_destructive)
            };
            let list = super::connections(s, &status, &tools, risk, mode)?;
            Ok(json!({ "connections": list, "googleClient": has_client, "signingIn": signing }))
        })
        .await
    }

    /// Starts signing in, in the background; `sign-in` events say how it goes.
    pub(crate) async fn connect_account(&self, form: ConnectForm) -> Result<Value> {
        let me = self.me.upgrade().ok_or_else(|| anyhow!("OSCAR is closing."))?;
        let (id, cancel) = self.begin_sign_in(&form)?;
        tokio::spawn(async move {
            let _ = me.sign_in(form, id, cancel).await;
        });
        self.connections().await
    }

    /// Reserves the one sign-in that may run at a time.
    pub(crate) fn begin_sign_in(&self, form: &ConnectForm) -> Result<(String, CancellationToken)> {
        let id = match form.kind.as_str() {
            "google" => {
                self.google()?;
                google::ID.to_string()
            }
            "mcp" => form
                .name
                .clone()
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| name_from(form.url.as_deref().unwrap_or(""))),
            other => return Err(anyhow!("OSCAR can't connect to {other} yet.")),
        };
        let mut slot = self.signing.lock().unwrap();
        if let Some((other, _)) = slot.as_ref() {
            return Err(anyhow!("Finish connecting {other} first."));
        }
        self.name_is_free(&id, form)?;
        let cancel = self.shutdown.child_token();
        *slot = Some((id.clone(), cancel.clone()));
        Ok((id, cancel))
    }

    /// A new connection never takes the name of a server or account that is something else.
    fn name_is_free(&self, id: &str, form: &ConnectForm) -> Result<()> {
        let s = self.store.lock().unwrap();
        let server = s.mcp_server(id).ok();
        let account = s.account(id)?;
        let ours = match form.kind.as_str() {
            "google" => {
                let _ = &server;
                account.as_ref().is_none_or(|a| a.kind == "google")
            }
            _ => {
                let url = form.url.as_deref().unwrap_or("");
                !id.starts_with(google::ID)
                    && !google::is_product(id)
                    && server.as_ref().is_none_or(|v| {
                        v.account.as_deref() == Some(id) && matches!(&v.transport, Transport::Http { url: u } if u == url)
                    })
                    && account.as_ref().is_none_or(|a| a.kind == "mcp")
            }
        };
        if ours {
            Ok(())
        } else {
            Err(anyhow!("Something called {id} is already connected. Give this one another name."))
        }
    }

    pub(crate) fn cancel_sign_in(&self) {
        if let Some((_, c)) = self.signing.lock().unwrap().take() {
            c.cancel();
        }
    }

    /// Signs in and starts the account's server. Returns the connection's id.
    pub(crate) async fn sign_in(&self, form: ConnectForm, id: String, cancel: CancellationToken) -> Result<String> {
        let wait = *self.sign_in_wait.lock().unwrap();
        let outcome = self.signing_in(&form, &id, &cancel, wait).await;
        // A cancelled sign-in already gave up its slot, maybe to a newer one: leave that be.
        if !cancel.is_cancelled() {
            self.signing.lock().unwrap().take();
        }
        match &outcome {
            Ok(()) => self.emit(Event::SignIn { id: id.clone(), state: "connected".into(), url: None, problem: String::new() }),
            Err(e) => self.emit(Event::SignIn { id: id.clone(), state: "failed".into(), url: None, problem: e.to_string() }),
        }
        if !cancel.is_cancelled() {
            let problem = outcome.as_ref().err().map(|e| e.to_string()).unwrap_or_default();
            let _ = self.signed.send((id.clone(), outcome.is_ok(), problem));
        }
        outcome.map(|_| id)
    }

    async fn signing_in(&self, form: &ConnectForm, id: &str, cancel: &CancellationToken, wait: Duration) -> Result<()> {
        let shown = |url: String| {
            self.emit(Event::SignIn { id: id.to_string(), state: "waiting".into(), url: Some(url), problem: String::new() })
        };
        let server = match form.kind.as_str() {
            "google" => {
                let g = self.google()?;
                g.sign_in(shown, cancel, wait).await?;
                // One sign-in opens all five of Google's servers; they serve every account.
                for name in google::servers() {
                    let server = Server {
                        name: name.clone(),
                        transport: Transport::Builtin { name: name.clone() },
                        enabled: true,
                        secrets: vec![],
                        timeout_seconds: None,
                        account: None,
                    };
                    self.db(move |s| s.save_mcp_server(&ServerForm { server, secrets: Some(vec![]), previous: None }))
                        .await?;
                    self.mcp.starting(&name);
                }
                let started = futures_util::future::join_all(google::servers().into_iter().map(|n| self.connect_server(n))).await;
                return started.into_iter().collect::<Result<Vec<_>>>().map(|_| ());
            }
            _ => {
                let url = form.url.clone().unwrap_or_default();
                let server = Server {
                    name: id.into(),
                    transport: Transport::Http { url: url.clone() },
                    enabled: true,
                    secrets: vec![],
                    timeout_seconds: None,
                    account: Some(id.into()),
                };
                server.validate()?;
                let old = self.read({
                    let id = id.to_string();
                    move |s| s.account(&id)
                })
                .await?;
                let mut account: Account = oauth::account(id, &crate::text::truncate(&url, 60), id);
                if let Some(old) = &old {
                    account.label = old.label.clone();
                }
                {
                    let a = account.clone();
                    self.db(move |s| s.save_account(&a, None)).await?;
                }
                let preset = self.mcp.preset(&url)?;
                let signed = oauth::sign_in(self.store.clone(), id, &url, preset.as_ref(), shown, cancel, wait).await;
                if let Err(e) = signed {
                    // A failed reconnect leaves the connection as it was.
                    let id = id.to_string();
                    let _ = match old {
                        Some(old) => self.db(move |s| s.save_account(&old, None)).await,
                        None => self.db(move |s| s.remove_account(&id)).await,
                    };
                    return Err(e);
                }
                account.state = "connected".into();
                account.connected = chrono::Utc::now().to_rfc3339();
                self.db(move |s| s.save_account(&account, None)).await?;
                server
            }
        };
        let name = server.name.clone();
        self.db(move |s| s.save_mcp_server(&ServerForm { server, secrets: Some(vec![]), previous: None }))
            .await?;
        self.mcp.starting(&name);
        self.connect_server(name).await
    }

    /// Ends a connection: tells the provider where it can, forgets the tokens and stops its servers.
    pub(crate) async fn revoke_connection(&self, id: String) -> Result<Value> {
        let account = self.read({
            let id = id.clone();
            move |s| s.account(&id)
        })
        .await?;
        let servers = match account {
            Some(a) => {
                if a.kind == "google" {
                    // Google can be told; if the client is gone, forget it here anyway.
                    let gone = id.clone();
                    match self.google() {
                        Ok(g) => g.revoke(&id).await?,
                        Err(_) => self.db(move |s| s.remove_account(&gone)).await?,
                    }
                    // Google's servers stay while another Google account uses them; they
                    // restart so their account choice is current.
                    if self.read(|s| Ok(google::accounts(s).len())).await? > 0 {
                        for name in google::servers() {
                            let _ = self.connect_server(name).await;
                        }
                        return self.connections().await;
                    }
                } else {
                    let id = id.clone();
                    self.db(move |s| s.remove_account(&id)).await?;
                }
                a.servers
            }
            None => vec![id],
        };
        for name in servers {
            let _ = self.remove_server(name).await;
        }
        self.connections().await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_server_is_named_from_its_address() {
        assert_eq!(super::name_from("https://mcp.linear.app/sse"), "linear");
        assert_eq!(super::name_from("http://127.0.0.1:4000/mcp"), "local");
        assert_eq!(super::name_from("https://api.notion.com/mcp"), "notion");
    }
}
