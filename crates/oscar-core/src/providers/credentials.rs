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
    pub last_check: Option<i64>,
    pub last_check_status: Option<String>,
}

/// How long a rejected key waits before it is tried again on its own.
const DEAD_FOR: i64 = 30 * 86_400;
/// A limit not tied to one model.
const ANY_MODEL: &str = "*";

fn fingerprint(secret: &str) -> String {
    format!("{:x}", Sha256::digest(secret.as_bytes()))
}
fn is_environment(source: &str) -> bool {
    source.starts_with("environment:")
}
/// Dev-only key slots. Debug builds use one numbered key of each provider: 2 by default (the
/// owner's `npm start`), 1 when a test harness or builder run sets `OSCAR_KEY_SLOT=1`; "0" or
/// "all" uses every key. Release builds ignore the variable: every key, as normal.
pub fn slot_setting(value: Option<&str>, debug: bool) -> Option<usize> {
    if !debug {
        return None;
    }
    match value.map(str::trim) {
        None | Some("") => Some(2),
        Some("0") | Some("all") => None,
        // Anything unreadable means the safe slot: the builder's.
        Some(v) => Some(v.parse::<usize>().ok().filter(|n| *n >= 1).unwrap_or(1)),
    }
}
/// Key `n` among (id, source) rows: `<ENV>_n` (key 1 also the bare `<ENV>` or the first
/// saved), else the n-th key saved in Settings. A missing key 2+ falls back to key 1
/// (the bool says so).
fn slot_of(env: &str, rows: &[(String, String)], n: usize) -> Option<(String, bool)> {
    if n <= 1 {
        return slot_one_of(env, rows).map(|id| (id, false));
    }
    let named = (!env.is_empty())
        .then(|| rows.iter().find(|(_, s)| *s == format!("environment:{env}_{n}")))
        .flatten();
    let saved = || rows.iter().filter(|(_, s)| !s.starts_with("environment:")).nth(n - 1);
    match named.or_else(saved) {
        Some((id, _)) => Some((id.clone(), false)),
        None => slot_one_of(env, rows).map(|id| (id, true)),
    }
}
/// Key 1 among (id, source) rows in the order they were added.
fn slot_one_of(env: &str, rows: &[(String, String)]) -> Option<String> {
    let named = |name: String| rows.iter().find(|(_, s)| *s == format!("environment:{name}"));
    (!env.is_empty())
        .then(|| named(format!("{env}_1")).or_else(|| named(env.to_owned())))
        .flatten()
        .or_else(|| rows.first())
        .map(|(id, _)| id.clone())
}

#[cfg(test)]
mod tests {
    use super::{slot_of, slot_one_of, slot_setting};
    #[test]
    fn key_slots_are_dev_only() {
        assert_eq!(slot_setting(None, true), Some(2), "npm start uses key 2");
        assert_eq!(slot_setting(Some("1"), true), Some(1));
        assert_eq!(slot_setting(Some("all"), true), None);
        assert_eq!(slot_setting(Some("nonsense"), true), Some(1));
        for v in [None, Some("1"), Some("2"), Some("0")] {
            assert_eq!(slot_setting(v, false), None, "a release build ignores {v:?}");
        }
    }
    #[test]
    fn slot_two_falls_back_to_key_one() {
        let rows = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let r = rows(&[("g:K_1", "environment:K_1"), ("g:K_2", "environment:K_2")]);
        assert_eq!(slot_of("K", &r, 1), Some(("g:K_1".into(), false)));
        assert_eq!(slot_of("K", &r, 2), Some(("g:K_2".into(), false)));
        let r = rows(&[("g:K_1", "environment:K_1")]);
        assert_eq!(slot_of("K", &r, 2), Some(("g:K_1".into(), true)));
        let r = rows(&[("u1", "settings"), ("u2", "settings")]);
        assert_eq!(slot_of("K", &r, 2), Some(("u2".into(), false)));
    }
    #[test]
    fn key_one_is_the_numbered_one_then_the_bare_one_then_the_first() {
        let rows = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let r = rows(&[("g:K_2", "environment:K_2"), ("g:K_1", "environment:K_1"), ("g:K", "environment:K")]);
        assert_eq!(slot_one_of("K", &r).as_deref(), Some("g:K_1"));
        let r = rows(&[("g:K_3", "environment:K_3"), ("g:K", "environment:K")]);
        assert_eq!(slot_one_of("K", &r).as_deref(), Some("g:K"));
        let r = rows(&[("u1", "settings"), ("u2", "settings")]);
        assert_eq!(slot_one_of("K", &r).as_deref(), Some("u1"));
        assert_eq!(slot_one_of("K", &[]), None);
    }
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
                // A new key joins the owner's answer for the others: free if every loader key is.
                "INSERT INTO cloud_credentials(id,provider,nickname,source,fingerprint,free_account) VALUES(?,?,?,?,?,(SELECT coalesce(min(free_account),0) FROM cloud_credentials WHERE source LIKE 'environment:%')) ON CONFLICT(id) DO UPDATE SET free_account=free_account AND fingerprint=excluded.fingerprint,fingerprint=excluded.fingerprint",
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
            "SELECT c.id,c.nickname,c.source,c.enabled,c.cooldown_until,c.last_success,c.last_error,(SELECT count(*) FROM cloud_credentials d WHERE d.provider=c.provider AND d.fingerprint=c.fingerprint)>1,c.free_account,c.last_check,c.last_check_status FROM cloud_credentials c WHERE c.provider=? ORDER BY c.id",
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
                    last_check: r.get(9)?,
                    last_check_status: r.get(10)?,
                })
            },
        )
    }
    /// An enabled key that is not cooling down, with its ID.
    pub fn credential(&self, provider: &str, preferred: Option<&str>) -> Result<(String, String)> {
        self.credential_for(provider, preferred, None)
    }
    /// As `credential`, skipping keys that are waiting out a limit on this model.
    pub fn credential_for(
        &self,
        provider: &str,
        preferred: Option<&str>,
        model: Option<&str>,
    ) -> Result<(String, String)> {
        if self.provider(provider).is_ok_and(|p| p.auth == Auth::None) {
            return Ok(("anonymous".into(), String::new()));
        }
        // Dev builds use one key slot (tests key 1, the owner's app key 2). No falling through.
        let pinned = if let Some(n) = self.key_slot() {
            let Some((one, fell_back)) = self.slot_key(provider, n)? else {
                return Err(anyhow!("No key {n} or key 1 is set for this provider."));
            };
            let used = if fell_back { 1 } else { n };
            if preferred.is_some_and(|p| p != one) {
                return Err(anyhow!("This run uses key {used} only, so this route's other key is not used."));
            }
            if let Some(why) = self.unavailable(&one, model.unwrap_or(ANY_MODEL))? {
                return Err(anyhow!("Key {used} for this provider is {why}. This run uses key {used} only, so other keys are not tried."));
            }
            Some(one)
        } else {
            None
        };
        let rotate = self.store().settings().rotate_keys;
        let candidates: Vec<(String, String, Option<String>)> = self.store().rows(
            "SELECT id,source,secret FROM cloud_credentials WHERE provider=?1 AND enabled=1 AND cooldown_until<=?2 ORDER BY CASE WHEN ?3 THEN coalesce(last_used,'') END, last_success DESC, id",
            params![provider, chrono::Utc::now().timestamp(), rotate],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        for (id, source, sealed) in candidates {
            if pinned.as_ref().is_some_and(|one| *one != id) {
                continue;
            }
            if preferred.is_some_and(|p| p != id) {
                continue;
            }
            if self.limit_left(&id, model.unwrap_or(ANY_MODEL)).is_some() {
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
        Err(anyhow!("No enabled credential is available for this provider. Check its keys in Settings → Providers and keys; a key may be resting after a limit."))
    }
    /// The one key slot this run may use (see `slot_setting`); None in release builds.
    pub fn key_slot(&self) -> Option<usize> {
        slot_setting(self.env.get("OSCAR_KEY_SLOT").map(String::as_str), cfg!(debug_assertions))
    }
    /// A provider's key in slot `n` and whether it fell back to key 1 (no key `n`).
    pub fn slot_key(&self, provider: &str, n: usize) -> Result<Option<(String, bool)>> {
        let env = self.provider(provider).map(|p| p.env).unwrap_or_default();
        let rows: Vec<(String, String)> = self.store().rows(
            "SELECT id,source FROM cloud_credentials WHERE provider=? ORDER BY rowid",
            [provider],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(slot_of(&env, &rows, n))
    }
    /// The key this run uses for a provider: its slot's key in dev builds, else key 1.
    pub fn key_in_use(&self, provider: &str) -> Result<Option<String>> {
        match self.key_slot() {
            Some(n) => Ok(self.slot_key(provider, n)?.map(|(id, _)| id)),
            None => self.slot_one(provider),
        }
    }
    /// A provider's key 1: `<ENV>_1`, else the bare `<ENV>`, else the first key saved.
    pub fn slot_one(&self, provider: &str) -> Result<Option<String>> {
        let env = self.provider(provider).map(|p| p.env).unwrap_or_default();
        let rows: Vec<(String, String)> = self.store().rows(
            "SELECT id,source FROM cloud_credentials WHERE provider=? ORDER BY rowid",
            [provider],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(slot_one_of(&env, &rows))
    }
    /// Why a key can't be used now, in a few words; None when it can.
    pub(crate) fn unavailable(&self, id: &str, model: &str) -> Result<Option<String>> {
        let row: Option<(i64, i64)> = self.store().row(
            "SELECT enabled,cooldown_until FROM cloud_credentials WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let now = chrono::Utc::now().timestamp();
        Ok(match row {
            None => Some("missing".into()),
            Some((0, _)) => Some("switched off".into()),
            Some((_, until)) if until > now => Some(format!("resting for {} s after an error", until - now)),
            _ => self
                .limit_left(id, model)
                .map(|s| format!("waiting out a limit for {s} s")),
        })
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
            let enabled = !change.remove && change.enabled == Some(true);
            if enabled {
                s.db.execute(
                    "DELETE FROM model_cooldowns WHERE credential=?",
                    [&change.id],
                )?;
            }
            // Re-enabling is how the owner says a set-aside key is worth trying again.
            s.db.execute(
                "UPDATE cloud_credentials SET enabled=?1,cooldown_until=CASE WHEN ?1 THEN 0 ELSE cooldown_until END,last_error=CASE WHEN ?1 THEN NULL ELSE last_error END WHERE id=?2",
                params![enabled, change.id],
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
    /// What a response says about the key that made it.
    pub fn record_status(&self, id: &str, status: u16, retry: u64) -> Result<()> {
        let s = self.store();
        let now = chrono::Utc::now().timestamp();
        match status {
            // A rate limit belongs to the account. Other accounts' keys are not used to get
            // around it unless the owner turned that on; providers' terms often forbid it.
            // Outside model calls (listing, search) a limit holds the whole key.
            429 => {
                drop(s);
                return self.record_limit(id, ANY_MODEL, retry);
            }
            // A rejected key is set aside until the owner replaces or re-enables it.
            401 | 403 => s.db.execute(
                "UPDATE cloud_credentials SET last_error='Rejected by the provider',cooldown_until=? WHERE id=?",
                params![now + DEAD_FOR, id],
            )?,
            200..=299 => s.db.execute(
                "UPDATE cloud_credentials SET last_success=datetime('now'),last_used=datetime('now'),last_error=NULL WHERE id=?",
                [id],
            )?,
            _ => s.db.execute(
                "UPDATE cloud_credentials SET last_used=datetime('now') WHERE id=?",
                [id],
            )?,
        };
        Ok(())
    }
    /// A model hit its limit on this key. A limit belongs to the account: other keys of the
    /// provider wait too, unless the owner allowed moving to another key.
    pub fn record_limit(&self, id: &str, model: &str, retry: u64) -> Result<()> {
        let s = self.store();
        let rotate = s.settings().rotate_keys;
        let until = chrono::Utc::now().timestamp() + retry.max(1) as i64;
        s.db.execute(
            "INSERT OR REPLACE INTO model_cooldowns SELECT id,?2,?3 FROM cloud_credentials WHERE id=?1 OR (?4=0 AND provider=(SELECT provider FROM cloud_credentials WHERE id=?1))",
            params![id, model, until, rotate],
        )?;
        Ok(())
    }
    /// Seconds until this model may be asked again on this key.
    pub fn limit_left(&self, id: &str, model: &str) -> Option<u64> {
        let until: Option<i64> = self
            .store()
            .row(
                "SELECT max(until) FROM model_cooldowns WHERE credential=?1 AND model IN (?2,'*')",
                params![id, model],
                |r| r.get(0),
            )
            .ok()
            .flatten()
            .flatten();
        let left = until? - chrono::Utc::now().timestamp();
        (left > 0).then_some(left as u64)
    }
    /// Remembers what the provider says is left, when it says so.
    pub fn record_quota(&self, credential: &str, model: &str, headers: &HeaderMap) -> Result<()> {
        let number = |name: &str| {
            headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<i64>().ok())
        };
        let requests_left = number("x-ratelimit-remaining-requests");
        let tokens_left = number("x-ratelimit-remaining-tokens");
        if requests_left.is_none() && tokens_left.is_none() {
            return Ok(());
        }
        let resets = headers
            .get("x-ratelimit-reset-requests")
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        self.store().db.execute(
            "INSERT OR REPLACE INTO quota VALUES(?,?,?,?,?,?,?,?)",
            params![
                credential,
                model,
                requests_left,
                number("x-ratelimit-limit-requests"),
                tokens_left,
                number("x-ratelimit-limit-tokens"),
                resets,
                chrono::Utc::now().timestamp()
            ],
        )?;
        Ok(())
    }
    pub fn headers(&self, p: &Provider, key: &str) -> Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        let (name, value) = match p.auth {
            // No key (a server on this computer): its connection headers still go.
            Auth::None => ("", String::new()),
            Auth::AnthropicKey => ("x-api-key", key.to_owned()),
            Auth::GoogleKey => ("x-goog-api-key", key.to_owned()),
            Auth::AzureKey => ("api-key", key.to_owned()),
            Auth::ApiKey => ("authorization", format!("Api-Key {key}")),
            _ => ("authorization", format!("Bearer {key}")),
        };
        if !name.is_empty() {
            headers.insert(
                HeaderName::from_static(name),
                HeaderValue::from_str(&value)
                    .map_err(|_| anyhow!("Credential contains invalid header characters."))?,
            );
        }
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
