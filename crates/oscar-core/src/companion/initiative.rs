//! Initiative: OSCAR speaks first, rarely and for a reason it states.
//!
//! Sources turn what OSCAR can see into signals; one pure rule picks at most one. Today the
//! sources are chat (follow-ups on dated things the owner mentioned), time (the owner's rhythm)
//! and OSCAR's own work (automations that need the owner). Mail, calendar, voice and the phone
//! add sources later; the rule and the limits stay the same.
//!
//! Limits: at most one unprompted message a local day, never while the owner is mid-task,
//! nothing a hushed kind would say, and the same thing is never said twice.
use super::patterns::{clock_of, day_minutes, parse_time, Rhythm};
use crate::{domain::*, store::Store};
use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Why OSCAR might speak. Each kind is hushed on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Work OSCAR did, or an automation that needs the owner.
    Done,
    /// Something dated the owner mentioned has happened.
    FollowUp,
    /// Unusually late, or quiet for days.
    Rhythm,
}
impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Done => "done",
            Kind::FollowUp => "follow-up",
            Kind::Rhythm => "rhythm",
        }
    }
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "done" => Kind::Done,
            "follow-up" => Kind::FollowUp,
            "rhythm" => Kind::Rhythm,
            _ => return Err(anyhow!("Unknown kind: {s}")),
        })
    }
    pub const ALL: [Kind; 3] = [Kind::Done, Kind::FollowUp, Kind::Rhythm];
}

/// Something OSCAR could say, with why.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Signal {
    pub kind: Kind,
    /// The same key is never said twice.
    pub key: String,
    /// Why it spoke, shown with the message.
    pub reason: String,
    pub text: String,
    /// The owner's message it came from, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<i64>,
}

/// What OSCAR already said and what the owner hushed.
#[derive(Clone, Debug, Default)]
pub struct Ledger {
    pub said_today: bool,
    pub said: HashSet<String>,
    /// Hushed kinds: until when, or None for good.
    pub hushed: HashMap<Kind, Option<DateTime<Utc>>>,
}

/// The one rule. `busy` is true while the owner is mid-task.
pub fn choose(mut signals: Vec<Signal>, ledger: &Ledger, now: DateTime<Utc>, busy: bool) -> Option<Signal> {
    if busy || ledger.said_today {
        return None;
    }
    signals.retain(|s| {
        !ledger.said.contains(&s.key)
            && !ledger.hushed.get(&s.kind).is_some_and(|until| until.is_none_or(|u| u > now))
    });
    // Work that needs the owner first, then what they told OSCAR, then the clock.
    signals.sort_by_key(|s| s.kind);
    signals.into_iter().next()
}

/// "my viva on Thursday" → "your viva on Thursday".
pub fn second_person(text: &str) -> String {
    let swap = |w: &str| -> Option<&'static str> {
        Some(match w {
            "my" => "your",
            "My" => "your",
            "I" => "you",
            "I'm" => "you're",
            "I've" => "you've",
            "me" => "you",
            "mine" => "yours",
            "myself" => "yourself",
            "our" => "your",
            "we" => "you",
            _ => return None,
        })
    };
    text.split(' ').map(|w| {
        let core = w.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '\'');
        match swap(core) {
            Some(s) => format!("{s}{}", &w[core.len()..]),
            None => w.to_string(),
        }
    }).collect::<Vec<_>>().join(" ")
}

fn local_day(t: DateTime<Utc>, tz: FixedOffset) -> NaiveDate {
    t.with_timezone(&tz).date_naive()
}
fn said_on(stamp: &str, tz: FixedOffset) -> String {
    parse_time(stamp).map(|t| t.with_timezone(&tz).format("%-d %b").to_string()).unwrap_or_default()
}

impl Store {
    /// Follow-ups: things the owner said would happen, which now have. Asked the day after
    /// (or that evening), at most two days on, and not if the owner already brought it up.
    pub fn follow_up_signals(&self, now: DateTime<Utc>, tz: FixedOffset) -> Result<Vec<Signal>> {
        let today = local_day(now, tz);
        let evening = now.with_timezone(&tz).format("%H").to_string().parse::<u32>().unwrap_or(0) >= 18;
        let from = (today - Duration::days(2)).to_string();
        let to = today.to_string();
        let mut out = vec![];
        for m in self.memories_where("m.state='active' AND m.occurred IS NOT NULL AND substr(m.occurred,1,10)>=?1 AND substr(m.occurred,1,10)<=?2 ORDER BY m.occurred", params![from, to])? {
            let occurred = m.occurred.clone().unwrap_or_default();
            let Ok(day) = NaiveDate::parse_from_str(occurred.get(..10).unwrap_or(&occurred), "%Y-%m-%d") else { continue };
            if day == today && !evening {
                continue;
            }
            // Already talked about since: the owner's own words after it happened.
            let words = if m.value.trim().is_empty() { &m.quote } else { &m.value };
            let since = day.and_hms_opt(0, 0, 0).unwrap().and_local_timezone(tz).single().map(|d| d.with_timezone(&Utc)).unwrap_or(now);
            let since = since.format("%Y-%m-%dT%H:%M:%S").to_string();
            let topic = words.split_whitespace().filter(|w| w.len() > 3).map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).filter(|w| !["about", "that", "this", "with", "have", "will", "going"].contains(&w.as_str())).collect::<Vec<_>>();
            let mentioned = !topic.is_empty()
                && self.rows("SELECT content FROM messages WHERE role='user' AND COALESCE(origin,'')='' AND chat>=0 AND id>? AND created>=?", params![m.source, since], |r| r.get::<_, String>(0))?
                    .iter()
                    .any(|c| { let c = c.to_lowercase(); topic.iter().any(|w| c.contains(w.as_str())) });
            if mentioned {
                continue;
            }
            let what = second_person(words.trim().trim_end_matches(['.', '!']));
            let when = if day == today { "today" } else if day == today - Duration::days(1) { "yesterday" } else { "the other day" };
            out.push(Signal {
                kind: Kind::FollowUp,
                key: format!("follow-up:{}:{}", m.key, day),
                reason: format!("On {} you said: “{}”", said_on(&m.created, tz), crate::text::truncate(&m.quote, 140)),
                text: format!("You mentioned {what}, {when}. How did it go?"),
                source: Some(m.source),
                memory: Some(m.id),
            });
        }
        Ok(out)
    }

    /// Rhythm: quiet for days when the owner usually talks often, or up unusually late.
    pub fn rhythm_signals(&self, now: DateTime<Utc>, tz: FixedOffset, rhythm: &Rhythm) -> Result<Vec<Signal>> {
        let mut out = vec![];
        let last = self.row(
            "SELECT id,created FROM messages WHERE role='user' AND COALESCE(origin,'')='' AND chat>=0 ORDER BY created DESC,id DESC LIMIT 1",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )?;
        let Some((last_id, last_at)) = last else { return Ok(out) };
        let Some(last_at) = parse_time(&last_at) else { return Ok(out) };
        let gap = now - last_at;
        if gap >= Duration::days(3) && rhythm.days_per_week >= 3.0 {
            let days = gap.num_days();
            out.push(Signal {
                kind: Kind::Rhythm,
                key: format!("rhythm:quiet:{}", local_day(last_at, tz)),
                reason: format!("You usually talk with me on about {} days a week; the last time was {}.", rhythm.days_per_week.round() as i64, last_at.with_timezone(&tz).format("%-d %b")),
                text: format!("It's been {days} days. No agenda, just checking you're alright. If you've been out with people instead, even better."),
                source: Some(last_id),
                memory: None,
            });
        }
        if let Some(end) = rhythm.usual_end {
            let minutes = day_minutes(now, tz);
            // Active within the hour, an hour past the usual end, and not the small hours of a
            // new day that started on time.
            if gap <= Duration::minutes(60) && minutes >= end + 60 && minutes > 15 * 60 {
                out.push(Signal {
                    kind: Kind::Rhythm,
                    key: format!("rhythm:late:{}", local_day(now - Duration::hours(5), tz)),
                    reason: format!("You usually wind down around {}.", clock_of(end)),
                    text: format!("It's {}, later than your usual {}. Whatever this is, it'll still be here after some sleep.", now.with_timezone(&tz).format("%H:%M"), clock_of(end)),
                    source: Some(last_id),
                    memory: None,
                });
            }
        }
        Ok(out)
    }

    /// Done: automations that stopped on their own and need the owner.
    pub fn done_signals(&self) -> Result<Vec<Signal>> {
        let rows: Vec<(i64, String, String, i64)> = self.rows(
            "SELECT id,draft,reason,failures FROM automations WHERE state='paused' AND reason!='' AND reason NOT LIKE 'Paused by you%'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        Ok(rows
            .into_iter()
            .map(|(id, draft, reason, failures)| {
                let name = serde_json::from_str::<serde_json::Value>(&draft).ok().and_then(|d| d["name"].as_str().map(String::from)).unwrap_or_else(|| "An automation".into());
                Signal {
                    kind: Kind::Done,
                    key: format!("done:automation:{id}:{failures}:{}", crate::text::truncate(&reason, 40)),
                    reason: "An automation you set up stopped and needs you.".into(),
                    text: format!("“{name}” stopped: {}. Want to look at it together?", reason.trim_end_matches('.')),
                    source: None,
                    memory: None,
                }
            })
            .collect())
    }

    pub fn initiative_ledger(&self, now: DateTime<Utc>, tz: FixedOffset) -> Result<Ledger> {
        let today = local_day(now, tz);
        let said: Vec<(String, String)> = self.rows("SELECT key,created FROM initiatives", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let hushed = self.rows("SELECT kind,until FROM hushes", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))?;
        Ok(Ledger {
            said_today: said.iter().any(|(_, c)| parse_time(c).is_some_and(|t| local_day(t, tz) == today)),
            said: said.into_iter().map(|(k, _)| k).collect(),
            hushed: hushed
                .into_iter()
                .filter_map(|(k, u)| Some((Kind::parse(&k).ok()?, u.and_then(|u| parse_time(&u)))))
                .collect(),
        })
    }

    /// Posts what OSCAR chose to say at home, as a normal message with its reason kept.
    pub fn post_initiative(&self, s: &Signal) -> Result<Message> {
        self.atomic(|| {
            self.db.execute(
                "INSERT INTO initiatives(kind,key,reason,text,source,memory) VALUES(?,?,?,?,?,?)",
                params![s.kind.as_str(), s.key, s.reason, s.text, s.source, s.memory],
            )?;
            let id = self.db.last_insert_rowid();
            let message = self.add_with_origin(Role::Assistant, &s.text, MessageStatus::Complete, Some(&format!("initiative:{}:{id}", s.kind.as_str())))?;
            self.db.execute("UPDATE initiatives SET message=? WHERE id=?", params![message, id])?;
            self.save_details(message, &serde_json::json!({ "initiative": { "kind": s.kind, "reason": s.reason, "source": s.source, "memory": s.memory } }))?;
            let mut m = self.message(message)?;
            self.decorate(&mut m)?;
            Ok(m)
        })
    }

    /// Hushes a kind for a day, a week or for good ("day", "week", "forever"). "off" lifts it.
    pub fn hush(&self, kind: Kind, span: &str, now: DateTime<Utc>) -> Result<()> {
        let until = match span {
            "hour" => Some(now + Duration::hours(1)),
            // Until 7 tomorrow morning, the owner's time.
            "tomorrow" => {
                let local = now.with_timezone(&chrono::Local).date_naive() + Duration::days(1);
                local.and_hms_opt(7, 0, 0).and_then(|t| t.and_local_timezone(chrono::Local).earliest()).map(|t| t.with_timezone(&Utc))
            }
            "day" => Some(now + Duration::days(1)),
            "week" => Some(now + Duration::days(7)),
            "forever" => None,
            "off" => {
                self.db.execute("DELETE FROM hushes WHERE kind=?", [kind.as_str()])?;
                return Ok(());
            }
            _ => return Err(anyhow!("Hush for an hour, until tomorrow, a day, a week or for good.")),
        };
        self.db.execute(
            "INSERT INTO hushes(kind,until) VALUES(?,?) ON CONFLICT(kind) DO UPDATE SET until=excluded.until",
            params![kind.as_str(), until.map(|u| u.format("%Y-%m-%dT%H:%M:%SZ").to_string())],
        )?;
        Ok(())
    }

    /// The hushes still in force: kind → until (None for good).
    pub fn hushes(&self, now: DateTime<Utc>) -> Result<Vec<(Kind, Option<String>)>> {
        let rows = self.rows("SELECT kind,until FROM hushes ORDER BY kind", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))?;
        Ok(rows
            .into_iter()
            .filter(|(_, u)| match u {
                None => true,
                Some(s) => parse_time(s).is_some_and(|t| t > now),
            })
            .filter_map(|(k, u)| Some((Kind::parse(&k).ok()?, u)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(kind: Kind, key: &str) -> Signal {
        Signal { kind, key: key.into(), reason: "why".into(), text: "hi".into(), source: None, memory: None }
    }

    #[test]
    fn one_rule_picks_at_most_one_and_respects_every_limit() {
        let now = Utc::now();
        let all = || vec![sig(Kind::Rhythm, "r"), sig(Kind::FollowUp, "f"), sig(Kind::Done, "d")];
        let mut ledger = Ledger::default();
        assert_eq!(choose(all(), &ledger, now, false).unwrap().key, "d", "work that needs the owner first");
        assert!(choose(all(), &ledger, now, true).is_none(), "never mid-task");
        ledger.said.insert("d".into());
        assert_eq!(choose(all(), &ledger, now, false).unwrap().key, "f", "never the same thing twice");
        ledger.hushed.insert(Kind::FollowUp, Some(now + Duration::hours(3)));
        assert_eq!(choose(all(), &ledger, now, false).unwrap().key, "r", "a hushed kind stays quiet");
        ledger.hushed.insert(Kind::FollowUp, Some(now - Duration::hours(3)));
        assert_eq!(choose(all(), &ledger, now, false).unwrap().key, "f", "a lapsed hush lifts");
        ledger.hushed.insert(Kind::Rhythm, None);
        ledger.hushed.insert(Kind::FollowUp, None);
        assert!(choose(all(), &ledger, now, false).is_none(), "hushed for good");
        let fresh = Ledger { said_today: true, ..Default::default() };
        assert!(choose(all(), &fresh, now, false).is_none(), "one a day");
    }

    #[test]
    fn the_owners_words_turn_to_second_person() {
        assert_eq!(second_person("my viva on Thursday"), "your viva on Thursday");
        assert_eq!(second_person("I'm presenting our demo to my mentor."), "you're presenting your demo to your mentor.");
    }
}
