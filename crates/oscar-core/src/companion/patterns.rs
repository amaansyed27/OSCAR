//! Pattern learning: the owner's rhythms, read from when they already talk to OSCAR. Nothing
//! new is collected. Every pattern names the messages it came from, and the owner can correct
//! it (their words win and are never relearned over) or forget it (never learned again).
use crate::store::Store;
use anyhow::{anyhow, Result};
use chrono::{DateTime, Datelike, FixedOffset, Duration, NaiveDate, Timelike, Utc};
use rusqlite::params;
use serde::Serialize;
use std::collections::BTreeMap;

/// A day with OSCAR starts at 05:00, so a night owl's 02:00 belongs to the evening before.
const DAY_STARTS: i64 = 5 * 60;
/// How far back patterns look.
pub const WINDOW_DAYS: i64 = 60;
/// Below this there is no pattern to claim.
const MIN_MESSAGES: usize = 20;
const MIN_DAYS: usize = 5;
/// Messages kept as a pattern's evidence.
const EVIDENCE: usize = 6;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Learned {
    pub key: String,
    pub text: String,
    /// The owner's messages it was read from (a sample).
    pub evidence: Vec<i64>,
    /// How many messages or days support it.
    pub count: usize,
}

/// A pattern as the owner sees it.
#[derive(Clone, Debug, Serialize)]
pub struct Pattern {
    pub key: String,
    /// What OSCAR learned, or the owner's correction.
    pub text: String,
    pub learned: String,
    pub evidence: Vec<i64>,
    pub count: usize,
    /// "learned", "corrected" or "forgotten".
    pub state: String,
    pub updated: String,
}

/// The owner's rhythm in numbers, for the initiative engine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rhythm {
    /// When the owner's day with OSCAR usually ends, in minutes after 05:00 local.
    pub usual_end: Option<i64>,
    /// Active days per week, over the window.
    pub days_per_week: f64,
}

fn clock(minutes: i64) -> String {
    // Rounded to the half hour: patterns are habits, not timestamps.
    let m = ((minutes + DAY_STARTS + 15) / 30 * 30).rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Minutes after the day's 05:00 start, and that day's date.
fn place(at: DateTime<Utc>, tz: FixedOffset) -> (NaiveDate, i64) {
    let local = at.with_timezone(&tz);
    let minutes = local.hour() as i64 * 60 + local.minute() as i64;
    if minutes < DAY_STARTS {
        (local.date_naive() - Duration::days(1), minutes + 24 * 60 - DAY_STARTS)
    } else {
        (local.date_naive(), minutes - DAY_STARTS)
    }
}

fn median(mut v: Vec<i64>) -> i64 {
    v.sort_unstable();
    v[v.len() / 2]
}

const WEEKDAYS: [&str; 7] = ["Mondays", "Tuesdays", "Wednesdays", "Thursdays", "Fridays", "Saturdays", "Sundays"];

/// What the owner's own messages say about their rhythm. `said` is (message id, when).
pub fn learn(said: &[(i64, DateTime<Utc>)], tz: FixedOffset) -> (Vec<Learned>, Rhythm) {
    let mut days: BTreeMap<NaiveDate, Vec<(i64, i64)>> = BTreeMap::new();
    for (id, at) in said {
        let (day, m) = place(*at, tz);
        days.entry(day).or_default().push((m, *id));
    }
    for v in days.values_mut() {
        v.sort_unstable();
    }
    let span_days = match (days.keys().next(), days.keys().next_back()) {
        (Some(a), Some(b)) => (*b - *a).num_days() + 1,
        _ => 0,
    };
    let rhythm = Rhythm {
        usual_end: None,
        days_per_week: if span_days > 0 { days.len() as f64 * 7.0 / span_days.max(7) as f64 } else { 0.0 },
    };
    if said.len() < MIN_MESSAGES || days.len() < MIN_DAYS {
        return (vec![], rhythm);
    }
    let mut out = vec![];
    // Start and end of the day.
    let firsts: Vec<i64> = days.values().map(|v| v[0].0).collect();
    let lasts: Vec<i64> = days.values().map(|v| v[v.len() - 1].0).collect();
    let (start, end) = (median(firsts), median(lasts));
    let evidence: Vec<i64> = days.values().rev().take(EVIDENCE / 2).flat_map(|v| [v[0].1, v[v.len() - 1].1]).collect();
    out.push(Learned {
        key: "rhythm.day".into(),
        text: format!("Your day with OSCAR usually runs from about {} to {}.", clock(start), clock(end)),
        evidence,
        count: days.len(),
    });
    // Late nights: anything between midnight and 05:00.
    let late_from = 19 * 60; // 00:00 is 19 hours after 05:00
    let late: Vec<(&NaiveDate, i64)> = days
        .iter()
        .filter_map(|(d, v)| v.iter().rev().find(|(m, _)| *m >= late_from).map(|(_, id)| (d, *id)))
        .collect();
    if late.len() * 10 >= days.len() * 4 {
        out.push(Learned {
            key: "rhythm.late".into(),
            text: format!("You're often up past midnight ({} of {} days).", late.len(), days.len()),
            evidence: late.iter().rev().take(EVIDENCE).map(|(_, id)| *id).collect(),
            count: late.len(),
        });
    }
    // Busiest weekdays: clearly above the average day.
    let mut per = [0usize; 7];
    let mut ids: [Vec<i64>; 7] = Default::default();
    for (d, v) in &days {
        let w = d.weekday().num_days_from_monday() as usize;
        per[w] += v.len();
        ids[w].extend(v.iter().map(|(_, id)| *id));
    }
    let average = said.len() as f64 / 7.0;
    let mut busy: Vec<usize> = (0..7).filter(|&w| per[w] as f64 >= average * 1.5).collect();
    busy.sort_by_key(|&w| std::cmp::Reverse(per[w]));
    busy.truncate(2);
    if !busy.is_empty() && span_days >= 14 {
        busy.sort_unstable();
        let names: Vec<&str> = busy.iter().map(|&w| WEEKDAYS[w]).collect();
        out.push(Learned {
            key: "rhythm.week".into(),
            text: format!("You talk with OSCAR most on {}.", names.join(" and ")),
            evidence: busy.iter().flat_map(|&w| ids[w].iter().rev().take(EVIDENCE / busy.len()).copied()).collect(),
            count: busy.iter().map(|&w| per[w]).sum(),
        });
    }
    // How often.
    if span_days >= 14 {
        let n = rhythm.days_per_week.round().clamp(1.0, 7.0) as i64;
        out.push(Learned {
            key: "rhythm.often".into(),
            text: if n >= 7 { "You talk with OSCAR almost every day.".into() } else { format!("You talk with OSCAR on about {n} days a week.") },
            evidence: days.values().rev().take(EVIDENCE).map(|v| v[0].1).collect(),
            count: days.len(),
        });
    }
    (out, Rhythm { usual_end: Some(end), ..rhythm })
}

/// The minutes-after-05:00 of a moment, for comparing with `Rhythm::usual_end`.
pub fn day_minutes(at: DateTime<Utc>, tz: FixedOffset) -> i64 {
    place(at, tz).1
}
/// A clock time from minutes after 05:00, rounded to the half hour.
pub fn clock_of(minutes: i64) -> String {
    clock(minutes)
}

impl Store {
    /// The owner's own messages in the window: (id, when). OSCAR's posts and imports are left out.
    pub fn owner_times(&self, since: DateTime<Utc>) -> Result<Vec<(i64, DateTime<Utc>)>> {
        let since = since.format("%Y-%m-%dT%H:%M:%S").to_string();
        let rows: Vec<(i64, String)> = self.rows(
            "SELECT id,created FROM messages WHERE role='user' AND COALESCE(origin,'')='' AND chat>=0 AND content NOT LIKE 'Memory correction:%' AND created>=? ORDER BY id",
            [since],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(rows.into_iter().filter_map(|(id, c)| parse_time(&c).map(|t| (id, t))).collect())
    }
    /// Learns again from the window and keeps what changed. Corrected and forgotten patterns
    /// stay as the owner left them; a learned one that no longer holds goes.
    pub fn relearn_patterns(&self, now: DateTime<Utc>, tz: FixedOffset) -> Result<Rhythm> {
        let said = self.owner_times(now - Duration::days(WINDOW_DAYS))?;
        let (learned, rhythm) = learn(&said, tz);
        self.atomic(|| {
            let keys: Vec<&str> = learned.iter().map(|l| l.key.as_str()).collect();
            for old in self.patterns(true)? {
                if old.state == "learned" && !keys.contains(&old.key.as_str()) {
                    self.db.execute("DELETE FROM patterns WHERE key=?", [&old.key])?;
                }
            }
            for l in &learned {
                self.db.execute(
                    "INSERT INTO patterns(key,learned,evidence,count) VALUES(?1,?2,?3,?4)
                     ON CONFLICT(key) DO UPDATE SET learned=excluded.learned,evidence=excluded.evidence,count=excluded.count,updated=strftime('%Y-%m-%dT%H:%M:%fZ','now')
                     WHERE patterns.state='learned' AND (patterns.learned!=excluded.learned OR patterns.count!=excluded.count)",
                    params![l.key, l.text, serde_json::to_string(&l.evidence)?, l.count as i64],
                )?;
            }
            self.set("patterns_learned", now.timestamp())?;
            Ok(())
        })?;
        Ok(rhythm)
    }
    /// Patterns, newest change first. Forgotten ones only when asked (they hold no text).
    pub fn patterns(&self, with_forgotten: bool) -> Result<Vec<Pattern>> {
        self.rows(
            "SELECT key,COALESCE(NULLIF(correction,''),learned),learned,evidence,count,state,updated FROM patterns WHERE ?1 OR state!='forgotten' ORDER BY updated DESC,key",
            [with_forgotten],
            |r| {
                Ok(Pattern {
                    key: r.get(0)?,
                    text: r.get(1)?,
                    learned: r.get(2)?,
                    evidence: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                    count: r.get::<_, i64>(4)? as usize,
                    state: r.get(5)?,
                    updated: r.get(6)?,
                })
            },
        )
    }
    /// The owner's words replace what OSCAR learned; relearning never overwrites them.
    pub fn correct_pattern(&self, key: &str, text: &str) -> Result<()> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 300 {
            return Err(anyhow!("Use 1–300 characters."));
        }
        let n = self.db.execute(
            "UPDATE patterns SET correction=?,state='corrected',updated=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE key=? AND state!='forgotten'",
            params![text, key],
        )?;
        if n == 0 {
            return Err(anyhow!("That pattern is gone."));
        }
        Ok(())
    }
    /// Forgets a pattern: its words and evidence go, and it is never learned again.
    pub fn forget_pattern(&self, key: &str) -> Result<()> {
        self.db.execute(
            "UPDATE patterns SET state='forgotten',learned='',correction='',evidence='[]',count=0,updated=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE key=?",
            [key],
        )?;
        Ok(())
    }
}

/// SQLite's UTC stamps ("2026-12-04T05:43:01.123Z" or "2026-12-04 05:43:01").
pub fn parse_time(s: &str) -> Option<DateTime<Utc>> {
    let s = s.trim().trim_end_matches('Z').replace(' ', "T");
    chrono::NaiveDateTime::parse_from_str(&s, "%Y-%m-%dT%H:%M:%S%.f")
        .ok()
        .map(|n| n.and_utc())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: u32, h: u32, m: u32) -> DateTime<Utc> {
        // A fixed IST-like offset; times are local.
        let tz = FixedOffset::east_opt(5 * 3600 + 1800).unwrap();
        chrono::NaiveDate::from_ymd_opt(2026, 11, day).unwrap().and_hms_opt(h, m, 0).unwrap().and_local_timezone(tz).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn a_night_owl_day_ends_after_midnight() {
        let tz = FixedOffset::east_opt(5 * 3600 + 1800).unwrap();
        let mut said = vec![];
        let mut id = 0;
        for day in 1..=21 {
            for (h, m) in [(11, 5), (15, 0), (22, 30)] {
                id += 1;
                said.push((id, at(day, h, m)));
            }
            // Past midnight on most days: belongs to the day before.
            if day % 3 != 0 {
                id += 1;
                said.push((id, at(day + 1, 1, 40)));
            }
        }
        let (got, rhythm) = learn(&said, tz);
        let day = got.iter().find(|l| l.key == "rhythm.day").unwrap();
        assert_eq!(day.text, "Your day with OSCAR usually runs from about 11:00 to 01:30.", "{got:?}");
        assert!(got.iter().any(|l| l.key == "rhythm.late"), "{got:?}");
        assert_eq!(clock_of(rhythm.usual_end.unwrap()), "01:30");
        assert!(rhythm.days_per_week > 6.5);
        assert!(day.evidence.len() <= EVIDENCE && !day.evidence.is_empty());
    }

    #[test]
    fn too_little_activity_claims_nothing() {
        let tz = FixedOffset::east_opt(0).unwrap();
        let said: Vec<_> = (1..=10).map(|i| (i, at(1 + (i as u32 % 3), 10, 0))).collect();
        assert!(learn(&said, tz).0.is_empty());
    }
}
