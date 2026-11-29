//! The owner's own limits: what OSCAR may spend and send in a day or a month, and how much
//! of the free pool automations leave for conversation. Spending is worked out from the
//! usage ledger and each model's listed price; a free account on a provider that can't
//! bill it costs nothing. Days and months follow the owner's local clock.
use super::{routing, Platform};
use anyhow::{anyhow, Result};
use chrono::{Datelike, Local, TimeZone};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    /// Dollars a day across paid keys; None is no limit.
    pub day_dollars: Option<f64>,
    /// Dollars a calendar month across paid keys; None is no limit.
    pub month_dollars: Option<f64>,
    /// Requests a day to any model, free or paid; None is no limit.
    pub day_requests: Option<u32>,
    /// Percent of the measured free pool automations leave for conversation.
    pub keep_for_chat: u8,
    /// At a spending limit: "free" keeps answering with free models, "stop" stops.
    pub at_limit: String,
}

impl Default for Limits {
    fn default() -> Self {
        Self { day_dollars: None, month_dollars: None, day_requests: None, keep_for_chat: 15, at_limit: "free".into() }
    }
}

impl Limits {
    pub fn validate(&self) -> Result<()> {
        for d in [self.day_dollars, self.month_dollars].into_iter().flatten() {
            if !(d.is_finite() && d >= 0.) {
                return Err(anyhow!("A spending limit must be zero or more dollars."));
            }
        }
        if self.day_requests.is_some_and(|n| n > 100_000) {
            return Err(anyhow!("Use at most 100,000 requests a day."));
        }
        if self.keep_for_chat > 90 {
            return Err(anyhow!("Keep at most 90% of the free pool for conversation."));
        }
        if !["free", "stop"].contains(&self.at_limit.as_str()) {
            return Err(anyhow!("At a spending limit OSCAR either uses free models or stops."));
        }
        Ok(())
    }
}

/// Unix seconds at the start of the owner's local day and month.
pub fn day_and_month_start() -> (i64, i64) {
    let now = Local::now();
    let day = Local
        .with_ymd_and_hms(now.year(), now.month(), now.day(), 0, 0, 0)
        .earliest()
        .map_or(now.timestamp(), |t| t.timestamp());
    let month = Local
        .with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
        .earliest()
        .map_or(day, |t| t.timestamp());
    (day, month)
}

/// What the limits leave for one turn.
#[derive(Debug)]
pub struct Room {
    /// Dollars still allowed now (the smaller of the day and month), when a limit is set.
    pub dollars: Option<f64>,
}

impl Platform {
    /// Dollars spent since `since`, and whether some of it was on a model with no price.
    pub fn spent_since(&self, since: i64) -> Result<(f64, bool)> {
        let (by, unpriced) = self.spent_by_provider(since)?;
        Ok((by.values().sum(), unpriced))
    }
    /// Spending since `since`, provider by provider, and whether any model had no listed price.
    pub fn spent_by_provider(&self, since: i64) -> Result<(std::collections::BTreeMap<String, f64>, bool)> {
        let rows: Vec<(String, String, i64, i64, bool)> = {
            let s = self.store();
            let mut q = s.db.prepare(
                "SELECT l.model, l.provider, sum(l.input), sum(l.output), coalesce(max(c.free_account),0)
                 FROM usage_ledger l LEFT JOIN cloud_credentials c ON c.id=l.credential
                 WHERE l.at>=? AND l.status<400 GROUP BY l.model, l.credential",
            )?;
            let rows = q
                .query_map([since], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .collect::<rusqlite::Result<_>>()?;
            rows
        };
        let (mut dollars, mut unpriced) = (std::collections::BTreeMap::new(), false);
        for (model, provider, input, output, free_account) in rows {
            if free_account && !routing::bills_free_accounts(&provider) {
                continue;
            }
            match self.spec(&model).ok().and_then(|s| routing::estimate(&s, input.max(0) as usize, output.max(0) as usize)) {
                Some(d) => *dollars.entry(provider).or_insert(0.) += d,
                None => unpriced = true,
            }
        }
        Ok((dollars, unpriced))
    }
    /// Requests sent since `since` that a provider answered.
    pub fn requests_since(&self, since: i64) -> Result<i64> {
        self.store().number("SELECT count(*) FROM usage_ledger WHERE at>=? AND status<400", params![since])
    }
    /// Today and this month, against the owner's limits, for the Usage page and the rail.
    pub fn spending(&self) -> Result<Value> {
        let (day, month) = day_and_month_start();
        let (by_today, unpriced_today) = self.spent_by_provider(day)?;
        let (by_month, unpriced_month) = self.spent_by_provider(month)?;
        let (today, this_month): (f64, f64) = (by_today.values().sum(), by_month.values().sum());
        let paid_keys: i64 = self.store().number(
            "SELECT count(*) FROM cloud_credentials WHERE enabled=1 AND free_account=0",
            params![],
        )?;
        Ok(json!({
            "today": today, "month": this_month, "unpriced": unpriced_today || unpriced_month,
            "requestsToday": self.requests_since(day)?, "paidKeys": paid_keys,
            "limits": self.store().settings().limits,
            "byProvider": {"today": by_today, "month": by_month},
        }))
    }
    /// Before a turn: refuses when a limit is reached and says which; otherwise what's left.
    pub fn room(&self) -> Result<Room> {
        let limits = self.store().settings().limits;
        let (day, month) = day_and_month_start();
        if let Some(cap) = limits.day_requests {
            if self.requests_since(day)? >= cap as i64 {
                return Err(anyhow!("You've reached your limit of {cap} requests today. Raise it in Settings, Usage and limits, or wait until tomorrow."));
            }
        }
        let mut dollars: Option<f64> = None;
        for (cap, since) in [(limits.day_dollars, day), (limits.month_dollars, month)] {
            if let Some(cap) = cap {
                let left = (cap - self.spent_since(since)?.0).max(0.);
                dollars = Some(dollars.map_or(left, |d: f64| d.min(left)));
            }
        }
        if dollars == Some(0.) && limits.at_limit == "stop" {
            return Err(anyhow!("You've reached your spending limit. Raise it in Settings, Usage and limits."));
        }
        Ok(Room { dollars })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_refuse_nonsense() {
        assert!(Limits::default().validate().is_ok());
        assert!(Limits { day_dollars: Some(-1.), ..Default::default() }.validate().is_err());
        assert!(Limits { keep_for_chat: 95, ..Default::default() }.validate().is_err());
        assert!(Limits { at_limit: "maybe".into(), ..Default::default() }.validate().is_err());
    }

    fn platform(d: &tempfile::TempDir) -> std::sync::Arc<Platform> {
        let store = crate::store::Store::open(&d.path().join("oscar.sqlite")).unwrap();
        Platform::new(d.path(), std::sync::Arc::new(std::sync::Mutex::new(store))).unwrap()
    }
    fn set(p: &Platform, limits: Limits) {
        p.store().set_json("limits", &limits).unwrap();
    }

    #[test]
    fn a_request_cap_refuses_the_next_turn() {
        let d = tempfile::tempdir().unwrap();
        let p = platform(&d);
        set(&p, Limits { day_requests: Some(2), ..Default::default() });
        p.ledger_open("groq", "k", "groq::m", 200, 10, None).unwrap();
        assert!(p.room().is_ok());
        p.ledger_open("groq", "k", "groq::m", 429, 10, None).unwrap();
        assert!(p.room().is_ok(), "a refused request doesn't count");
        p.ledger_open("groq", "k", "groq::m", 200, 10, None).unwrap();
        assert!(p.room().unwrap_err().to_string().contains("2 requests today"));
    }

    #[test]
    fn a_spent_limit_stops_or_keeps_free_models() {
        let d = tempfile::tempdir().unwrap();
        let p = platform(&d);
        set(&p, Limits { day_dollars: Some(0.), ..Default::default() });
        assert_eq!(p.room().unwrap().dollars, Some(0.), "free models may still answer");
        set(&p, Limits { day_dollars: Some(0.), at_limit: "stop".into(), ..Default::default() });
        assert!(p.room().is_err());
        set(&p, Limits { day_dollars: Some(5.), month_dollars: Some(2.), ..Default::default() });
        assert_eq!(p.room().unwrap().dollars, Some(2.), "the tighter limit wins");
    }

    #[test]
    fn the_day_starts_before_the_month_ends() {
        let (day, month) = day_and_month_start();
        assert!(month <= day && day <= chrono::Utc::now().timestamp());
    }
}
