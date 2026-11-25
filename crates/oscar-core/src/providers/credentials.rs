//! Keys. Secrets stay in the environment or sealed by Windows, and never leave here
//! except inside a request to their own provider.
use super::{secure, Auth, Platform, Protocol, Provider};
use crate::{
    action::{CredentialChange, CredentialForm},
    text::truncate,
};
use anyhow::{anyhow, Result};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use rusqlite::params;
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize)]
pub struct CredentialSummary {
    pub id: String,
    pub nickname: String,
    pub source: String,
    pub enabled: i64,
    pub cooldown_until: i64,
    pub last_success: Option<String>,
    pub last_error: Option<String>,
    pub duplicate: i64,
    pub free_account: bool,
}

fn fingerprint(secret: &str) -> String {
    format!("{:x}", Sha256::digest(secret.as_bytes()))
}
fn is_environment(source: &str) -> bool {
    source.starts_with("environment:")
}

impl Platform {
    /// Registers keys found in the environment without storing their values.
    pub(super) fn seed_credentials(&self, provider: &Provider) -> Result<()> {
        if provider.env.is_empty() {
            return Ok(());
        }
        let numbered = format!("{}_", provider.env);
        let mut vars: Vec<_> = self
            .env
            .iter()
            .filter(|(k, v)| {
                !v.trim().is_empty()
                    && (**k == provider.env
                        || k.strip_prefix(&numbered)
                            .is_some_and(|n| n.parse::<usize>().is_ok()))
            })
            .collect();
        vars.sort_by_key(|(k, _)| *k);
        for (name, secret) in vars {
            self.store().db.execute(
                "INSERT INTO cloud_credentials(id,provider,nickname,source,fingerprint) VALUES(?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET free_account=free_account AND fingerprint=excluded.fingerprint,fingerprint=excluded.fingerprint",
                params![
                    format!("{}:{name}", provider.id),
                    provider.id,
                    name,
                    format!("environment:{name}"),
                    fingerprint(secret)
                ],
            )?;
        }
        Ok(())
    }
    pub fn credentials(&self, provider: &str) -> Result<Vec<CredentialSummary>> {
        self.store().rows(
            "SELECT c.id,c.nickname,c.source,c.enabled,c.cooldown_until,c.last_success,c.last_error,(SELECT count(*) FROM cloud_credentials d WHERE d.provider=c.provider AND d.fingerprint=c.fingerprint)>1,c.free_account FROM cloud_credentials c WHERE c.provider=? ORDER BY c.id",
            [provider],
            |r| {
                Ok(CredentialSummary {
                    id: r.get(0)?,
                    nickname: r.get(1)?,
                    source: r.get(2)?,
                    enabled: r.get(3)?,
                    cooldown_until: r.get(4)?,
                    last_success: r.get(5)?,
                    last_error: r.get(6)?,
                    duplicate: r.get(7)?,
                    free_account: r.get(8)?,
                })
            },
        )
    }
    /// An enabled key that is not cooling down, with its ID.
    pub fn credential(&self, provider: &str, preferred: Option<&str>) -> Result<(String, String)> {
        if self.provider(provider).is_ok_and(|p| p.auth == Auth::None) {
            return Ok(("anonymous".into(), String::new()));
        }
        let candidates: Vec<(String, String, Option<String>)> = self.store().rows(
            "SELECT id,source,secret FROM cloud_credentials WHERE provider=? AND enabled=1 AND cooldown_until<=? ORDER BY last_success DESC,id",
            params![provider, chrono::Utc::now().timestamp()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        for (id, source, sealed) in candidates {
            if preferred.is_some_and(|p| p != id) {
                continue;
            }
            let secret = match source.strip_prefix("environment:") {
                Some(name) => self.env.get(name).cloned().unwrap_or_default(),
                None => secure::unprotect(&sealed.unwrap_or_default()).unwrap_or_default(),
            };
            if !secret.is_empty() {
                return Ok((id, secret));
            }
        }
        Err(anyhow!("No enabled credential is available for this provider. Check AI Providers or its cooldown."))
    }
    pub fn save_credential(&self, form: &CredentialForm) -> Result<String> {
        self.provider(&form.provider)?;
        if !(8..=16000).contains(&form.secret.len()) {
            return Err(anyhow!("Enter a valid credential."));
        }
        let mut nickname = truncate(&form.nickname, 80);
        if nickname.is_empty() {
            nickname = "Personal credential".into();
        }
        let mut id = form
            .id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let print = fingerprint(&form.secret);
        let sealed = secure::protect(&form.secret)?;
        let s = self.store();
        if s.exists(
            "SELECT 1 FROM cloud_credentials WHERE provider=? AND fingerprint=? AND id!=?",
            params![form.provider, print, id],
        )? {
            return Err(anyhow!(
                "This credential is already configured for this provider."
            ));
        }
        let old: Option<(String, String)> = s.row(
            "SELECT source,provider FROM cloud_credentials WHERE id=?",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if old.as_ref().is_some_and(|(_, p)| *p != form.provider) {
            return Err(anyhow!("Credential belongs to another provider."));
        }
        if form.provider != "zai-coding"
            && s.exists(
                "SELECT 1 FROM cloud_credentials WHERE provider='zai-coding' AND fingerprint=?",
                [&print],
            )?
        {
            return Err(anyhow!(
                "A restricted Coding Plan credential cannot be used for general inference."
            ));
        }
        s.transaction(|| {
            if old.is_some_and(|(source, _)| is_environment(&source)) {
                // The environment file is the owner's; replacing a key only disables it here.
                s.db.execute("UPDATE cloud_credentials SET enabled=0 WHERE id=?", [&id])?;
                id = uuid::Uuid::new_v4().to_string();
            }
            s.db.execute(
                "INSERT INTO cloud_credentials(id,provider,nickname,source,secret,enabled,fingerprint) VALUES(?,?,?,'settings',?,1,?) ON CONFLICT(id) DO UPDATE SET secret=excluded.secret,nickname=excluded.nickname,fingerprint=excluded.fingerprint,enabled=1,free_account=0",
                params![id, form.provider, nickname, sealed, print],
            )?;
            Ok(id)
        })
    }
    pub fn change_credential(&self, change: &CredentialChange) -> Result<()> {
        let s = self.store();
        if let Some(free) = change.free_account {
            s.db.execute(
                "UPDATE cloud_credentials SET free_account=?1 WHERE id=?2 OR (?2='environment' AND source LIKE 'environment:%')",
                params![free, change.id],
            )?;
        }
        let source: Option<String> = s.row(
            "SELECT source FROM cloud_credentials WHERE id=?",
            [&change.id],
            |r| r.get(0),
        )?;
        if change.remove && source.is_some_and(|s| !is_environment(&s)) {
            s.db.execute("DELETE FROM cloud_credentials WHERE id=?", [&change.id])?;
        } else if change.remove || change.enabled.is_some() {
            s.db.execute(
                "UPDATE cloud_credentials SET enabled=? WHERE id=?",
                params![!change.remove && change.enabled == Some(true), change.id],
            )?;
        }
        Ok(())
    }
    /// Keys on accounts the owner says cannot be charged.
    pub(super) fn free_credentials(&self, provider: &str) -> Result<Vec<String>> {
        self.store().rows(
            "SELECT id FROM cloud_credentials WHERE provider=? AND free_account=1 AND enabled=1",
            [provider],
            |r| r.get(0),
        )
    }
    pub fn record_status(&self, id: &str, status: u16, retry: u64) -> Result<()> {
        let s = self.store();
        let now = chrono::Utc::now().timestamp();
        match status {
            // The limit belongs to the account. Rotating keys to evade it is not allowed.
            429 => s.db.execute(
                "UPDATE cloud_credentials SET cooldown_until=?,last_error='Rate limited' WHERE provider=(SELECT provider FROM cloud_credentials WHERE id=?)",
                params![now + retry.max(1) as i64, id],
            )?,
            401 | 403 => s.db.execute(
                "UPDATE cloud_credentials SET last_error='Credential rejected',cooldown_until=? WHERE id=?",
                params![now + 300, id],
            )?,
            200..=299 => s.db.execute(
                "UPDATE cloud_credentials SET last_success=datetime('now'),last_error=NULL WHERE id=?",
                [id],
            )?,
            _ => 0,
        };
        Ok(())
    }
    pub fn headers(&self, p: &Provider, key: &str) -> Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        let (name, value) = match p.auth {
            Auth::None => return Ok(headers),
            Auth::AnthropicKey => ("x-api-key", key.to_owned()),
            Auth::GoogleKey => ("x-goog-api-key", key.to_owned()),
            Auth::AzureKey => ("api-key", key.to_owned()),
            Auth::ApiKey => ("authorization", format!("Api-Key {key}")),
            _ => ("authorization", format!("Bearer {key}")),
        };
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_str(&value)
                .map_err(|_| anyhow!("Credential contains invalid header characters."))?,
        );
        for (name, value) in &p.headers {
            headers.insert(
                HeaderName::from_bytes(name.as_bytes())?,
                HeaderValue::from_str(value).map_err(|_| anyhow!("Invalid connection header."))?,
            );
        }
        if p.protocol == Protocol::Anthropic {
            headers.insert("anthropic-version", HeaderValue::from_static("2023-06-01"));
        }
        Ok(headers)
    }
}
