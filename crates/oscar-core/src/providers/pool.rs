//! Usage v2: how much free capacity the Auto pool has left, and OSCAR's own windows.
//! Only what a provider reported counts toward "left" (measured). Providers that report
//! nothing are listed with OSCAR's count of its own requests, never a guessed allowance.
use super::{usage::reset_seconds, Platform};
use anyhow::Result;
use rusqlite::params;
use serde_json::{json, Value};

// Below the owner's "keep for chat" share (limits.rs, 15% by default), automations wait.
/// At or below this, automations pause until the owner resumes them.
pub const PAUSE_AT: f64 = 0.05;

impl Platform {
    /// The free models Auto can use here, each with what its provider last said is left.
    pub fn pool(&self) -> Result<Value> {
        let now = chrono::Utc::now().timestamp();
        let reports: Value = self.store().json("usage_reports");
        let mut members = vec![];
        let (mut left, mut limit) = (0i64, 0i64);
        let mut openrouter_counted = false;
        for m in self.models(None)? {
            // The same models Auto draws on (see routing): enabled, checked live, free here.
            if !(m.enabled && m.free_here && (m.verified || m.spec.provider == "fixture")) {
                continue;
            }
            let spec = &m.spec;
            // Header figures (Groq) are per model; a figure past its reset is history.
            let quota = m.quota.filter(|q| {
                let updated = q["updated"].as_i64().unwrap_or_default();
                let window = q["resets"]
                    .as_str()
                    .and_then(reset_seconds)
                    .unwrap_or(86_400);
                updated + window as i64 > now
            });
            let (l, cap, source, resets) = if let Some(q) = quota
                .as_ref()
                .filter(|q| q["requests_limit"].as_i64().is_some())
            {
                (
                    q["requests_left"].as_i64(),
                    q["requests_limit"].as_i64(),
                    "measured",
                    q["resets"].clone(),
                )
            } else if spec.provider == "openrouter" && spec.id.ends_with(":free") {
                // One daily allowance shared by every :free model on the key.
                let d = &reports["openrouter"]["key"]["data"]["free_model_daily_requests"];
                match (d["remaining"].as_i64(), d["limit"].as_i64()) {
                    (Some(r), Some(c)) => (Some(r), Some(c), "measured, shared", json!("daily")),
                    _ => (None, None, "not reported", Value::Null),
                }
            } else {
                (None, None, "not reported", Value::Null)
            };
            let shared = source == "measured, shared";
            if let (Some(l), Some(c)) = (l, cap) {
                if !shared || !openrouter_counted {
                    left += l.max(0);
                    limit += c.max(0);
                }
                openrouter_counted |= shared;
            }
            let today: i64 = self.store().number(
                "SELECT count(*) FROM usage_ledger WHERE model=? AND at>=?",
                params![spec.id, now - now.rem_euclid(86_400)],
            )?;
            members.push(json!({
                "model": spec.id, "name": spec.name, "provider": spec.provider,
                "left": l, "limit": cap, "source": source, "resets": resets,
                "countedToday": today,
            }));
        }
        let fraction = (limit > 0).then(|| left as f64 / limit as f64);
        Ok(json!({
            "members": members,
            "left": left,
            "limit": limit,
            "fraction": fraction,
            "label": if limit > 0 { "measured: what providers reported is left today" } else { "no provider in the pool reports what is left" },
        }))
    }
}

/// What is left for a run that may use only `models`, as (left, limit). None when any of
/// them reports nothing: OSCAR can't tell it is short, so a run is never held back on a
/// guess, nor because some other provider in the pool is low. A shared allowance counts once.
pub fn share_for(pool: &Value, models: &[String]) -> Option<(i64, i64)> {
    let mut members = pool["members"]
        .as_array()?
        .iter()
        .filter(|m| models.iter().any(|id| m["model"] == id.as_str()))
        .peekable();
    members.peek()?;
    let (mut left, mut limit, mut shared) = (0, 0, false);
    for m in members {
        let (l, c) = (m["left"].as_i64()?, m["limit"].as_i64()?);
        if m["source"] == "measured, shared" {
            if shared {
                continue;
            }
            shared = true;
        }
        left += l.max(0);
        limit += c.max(0);
    }
    (limit > 0).then_some((left, limit))
}

/// OSCAR's own rolling windows, counted from its ledger (not the providers' windows), with
/// the part automations used. Tokens are "measured" only when every reply in the window
/// carried the provider's counts.
pub fn windows(store: &crate::store::Store, now: i64, session_start: i64) -> Result<Value> {
    let mut out = vec![];
    for (name, label, since) in [
        ("session", "Since OSCAR opened", session_start),
        ("five_hours", "Last 5 hours", now - 5 * 3600),
        ("day", "Last 24 hours", now - 86_400),
        ("week", "Last 7 days", now - 7 * 86_400),
    ] {
        let (requests, limited, tokens, measured): (i64, i64, i64, i64) = store.db.query_row(
            "SELECT count(*), coalesce(sum(status=429),0), coalesce(sum(CASE WHEN status<400 THEN input+output END),0), coalesce(min(CASE WHEN status<400 THEN measured END),1) FROM usage_ledger WHERE at>=?",
            [since],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let stamp = chrono::DateTime::from_timestamp(since, 0)
            .unwrap_or_default()
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let (auto_requests, auto_tokens): (i64, i64) = store.db.query_row(
            "SELECT coalesce(sum(requests),0), coalesce(sum(tokens),0) FROM automation_runs WHERE started>=?",
            [stamp],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        out.push(json!({
            "window": name, "label": label, "since": since,
            "requests": requests, "rateLimited": limited,
            "tokens": tokens, "tokensSource": if measured == 1 { "measured" } else { "estimated" },
            "automationRequests": auto_requests, "automationTokens": auto_tokens,
        }));
    }
    Ok(json!(out))
}

/// One row a day, newest first, for the history view.
pub fn history(store: &crate::store::Store, now: i64, days: i64) -> Result<Value> {
    let start = now - now.rem_euclid(86_400) - (days - 1) * 86_400;
    let rows: Vec<(i64, i64, i64, i64, i64)> = store.rows(
        "SELECT (at - (at % 86400)) AS day, count(*), coalesce(sum(status=429),0), coalesce(sum(CASE WHEN status<400 THEN input+output END),0), coalesce(min(CASE WHEN status<400 THEN measured END),1) FROM usage_ledger WHERE at>=? GROUP BY day ORDER BY day DESC",
        [start],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    let mut out = vec![];
    for (day, requests, limited, tokens, measured) in rows {
        let date = chrono::DateTime::from_timestamp(day, 0).unwrap_or_default();
        let (from, to) = (
            date.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            (date + chrono::Duration::days(1)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        );
        let (runs, auto_requests): (i64, i64) = store.db.query_row(
            "SELECT count(*), coalesce(sum(requests),0) FROM automation_runs WHERE started>=? AND started<? AND status NOT IN ('skipped','missed')",
            params![from, to],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let providers: serde_json::Map<String, Value> = store
            .rows(
                "SELECT provider, count(*) FROM usage_ledger WHERE at>=? AND at<? GROUP BY provider",
                [day, day + 86_400],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )?
            .into_iter()
            .map(|(p, n)| (p, json!(n)))
            .collect();
        out.push(json!({
            "day": date.format("%Y-%m-%d").to_string(), "requests": requests, "rateLimited": limited, "providers": providers,
            "tokens": tokens, "tokensSource": if measured == 1 { "measured" } else { "estimated" },
            "automationRuns": runs, "automationRequests": auto_requests,
        }));
    }
    Ok(json!(out))
}

/// Providers in the order they were first used, so each keeps its colour for good, and the
/// models that answered most over the last `days`.
pub fn breakdown(store: &crate::store::Store, now: i64, days: i64) -> Result<Value> {
    let start = now - now.rem_euclid(86_400) - (days - 1) * 86_400;
    let order: Vec<String> = store.rows(
        "SELECT provider FROM usage_ledger GROUP BY provider ORDER BY min(id)",
        [],
        |r| r.get(0),
    )?;
    let top: Vec<Value> = store.rows(
        "SELECT provider, model, count(*) AS n FROM usage_ledger WHERE at>=? AND status<400 GROUP BY provider, model ORDER BY n DESC LIMIT 6",
        [start],
        |r| Ok(json!({"provider": r.get::<_, String>(0)?, "model": r.get::<_, String>(1)?, "requests": r.get::<_, i64>(2)?})),
    )?;
    Ok(json!({"order": order, "topModels": top, "days": days}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pool() -> Value {
        json!({"members": [
            {"model": "groq-a", "left": 2, "limit": 1000, "source": "measured"},
            {"model": "nvidia-b", "left": null, "limit": null, "source": "not reported"},
            {"model": "or-c", "left": 40, "limit": 50, "source": "measured, shared"},
            {"model": "or-d", "left": 40, "limit": 50, "source": "measured, shared"},
        ]})
    }
    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn only_the_runs_own_models_count_and_unknown_never_holds_a_run() {
        let p = pool();
        // Groq alone is nearly empty: hold.
        assert_eq!(share_for(&p, &ids(&["groq-a"])), Some((2, 1000)));
        // Groq low but NVIDIA (reports nothing) can take the run: never held on a guess.
        assert_eq!(share_for(&p, &ids(&["groq-a", "nvidia-b"])), None);
        // OpenRouter's shared allowance counts once.
        assert_eq!(share_for(&p, &ids(&["or-c", "or-d"])), Some((40, 50)));
        // Models outside the pool say nothing.
        assert_eq!(share_for(&p, &ids(&["elsewhere"])), None);
    }
}
