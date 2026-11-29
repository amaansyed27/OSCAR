//! When an automation runs next. Times are stored in UTC; schedules are read in the
//! automation's own time zone, so a daily 08:00 stays 08:00 across daylight saving.
//! Cron rules (croner, OCPS): a fixed time inside a spring-forward gap runs at the first real
//! instant after the gap; a fixed time inside a fall-back overlap runs once, at the earlier one.
use super::Trigger;
use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, LocalResult, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use croner::Cron;
use std::str::FromStr;

pub fn zone(name: &str) -> Result<Tz> {
    name.parse::<Tz>()
        .map_err(|_| anyhow!("Unknown time zone {name:?}. Use a name like Asia/Kolkata."))
}

pub fn cron(pattern: &str) -> Result<Cron> {
    Cron::from_str(pattern.trim()).map_err(|e| anyhow!("That schedule doesn't read as cron ({e})."))
}

/// A wall-clock time in `zone` as one real instant. A time the clocks skip becomes the first
/// instant after the jump; a time they repeat becomes its first occurrence.
pub fn resolve(zone: Tz, local: NaiveDateTime) -> DateTime<Utc> {
    match zone.from_local_datetime(&local) {
        LocalResult::Single(t) => t.with_timezone(&Utc),
        LocalResult::Ambiguous(earlier, _) => earlier.with_timezone(&Utc),
        LocalResult::None => {
            // Gaps are at most a few hours; walk to the first wall-clock minute that exists.
            let mut at = local;
            for _ in 0..(24 * 60) {
                at += Duration::minutes(1);
                if let Some(t) = zone.from_local_datetime(&at).earliest() {
                    return t.with_timezone(&Utc);
                }
            }
            Utc.from_utc_datetime(&local)
        }
    }
}

pub fn parse_local(text: &str) -> Result<NaiveDateTime> {
    let text = text.trim();
    for format in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M"] {
        if let Ok(t) = NaiveDateTime::parse_from_str(text, format) {
            return Ok(t);
        }
    }
    Err(anyhow!(
        "{text:?} isn't a date and time like 2026-12-01T09:00."
    ))
}

/// The first run strictly after `after`, or None when nothing more is scheduled
/// (a reminder that has passed, or a folder watch, which runs on changes).
pub fn next(trigger: &Trigger, zone: Tz, after: DateTime<Utc>) -> Result<Option<DateTime<Utc>>> {
    Ok(match trigger {
        Trigger::Reminder { at } => {
            let at = resolve(zone, parse_local(at)?);
            (at > after).then_some(at)
        }
        Trigger::Schedule { cron: pattern } => {
            let local = after.with_timezone(&zone);
            let found = cron(pattern)?
                .find_next_occurrence(&local, false)
                .map_err(|e| anyhow!("No next run for that schedule ({e})."))?;
            Some(found.with_timezone(&Utc))
        }
        Trigger::Files { .. } => None,
        Trigger::Poll { every_minutes, .. } => {
            Some(after + Duration::minutes(i64::from((*every_minutes).max(1))))
        }
    })
}

/// The next few runs, in the automation's zone, so the owner sees exactly when.
pub fn upcoming(
    trigger: &Trigger,
    zone: Tz,
    after: DateTime<Utc>,
    n: usize,
) -> Result<Vec<String>> {
    let mut out = vec![];
    let mut at = after;
    while out.len() < n {
        let Some(t) = next(trigger, zone, at)? else {
            break;
        };
        out.push(
            t.with_timezone(&zone)
                .format("%a %-d %b %Y, %H:%M")
                .to_string(),
        );
        if matches!(trigger, Trigger::Reminder { .. }) {
            break;
        }
        at = t;
    }
    Ok(out)
}

/// The zone this PC is set to, as an IANA name; UTC if Windows won't say.
pub fn local_zone() -> String {
    iana_time_zone::get_timezone()
        .ok()
        .filter(|z| zone(z).is_ok())
        .unwrap_or_else(|| "UTC".into())
}

/// What happens to a run whose time passed while OSCAR was not running (or the PC slept).
/// Within `grace` it is simply late, not missed.
pub fn missed(due: DateTime<Utc>, now: DateTime<Utc>, grace: Duration) -> bool {
    now - due > grace
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automations::{PollSource, Trigger};

    fn utc(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .with_timezone(&Utc)
    }
    fn daily(pattern: &str) -> Trigger {
        Trigger::Schedule {
            cron: pattern.into(),
        }
    }
    fn runs(trigger: &Trigger, zone: &str, from: &str, n: usize) -> Vec<String> {
        let zone = super::zone(zone).unwrap();
        let mut at = utc(from);
        let mut out = vec![];
        for _ in 0..n {
            at = next(trigger, zone, at).unwrap().unwrap();
            out.push(at.with_timezone(&zone).to_rfc3339());
        }
        out
    }

    #[test]
    fn a_daily_time_stays_at_the_same_wall_clock_time_across_both_changes() {
        // New York: clocks go forward 2026-03-08 02:00 and back 2026-11-01 02:00.
        let t = daily("0 8 * * *");
        assert_eq!(
            runs(&t, "America/New_York", "2026-03-06T20:00:00Z", 4),
            [
                "2026-03-07T08:00:00-05:00",
                "2026-03-08T08:00:00-04:00",
                "2026-03-09T08:00:00-04:00",
                "2026-03-10T08:00:00-04:00"
            ]
        );
        assert_eq!(
            runs(&t, "America/New_York", "2026-10-30T20:00:00Z", 3),
            [
                "2026-10-31T08:00:00-04:00",
                "2026-11-01T08:00:00-05:00",
                "2026-11-02T08:00:00-05:00"
            ]
        );
    }

    #[test]
    fn a_time_the_clocks_skip_runs_once_right_after_the_jump() {
        // 02:30 does not exist on 2026-03-08 in New York; the run moves to 03:00 that day.
        let t = daily("30 2 * * *");
        assert_eq!(
            runs(&t, "America/New_York", "2026-03-07T12:00:00Z", 3),
            [
                "2026-03-08T03:00:00-04:00",
                "2026-03-09T02:30:00-04:00",
                "2026-03-10T02:30:00-04:00"
            ]
        );
        let reminder = Trigger::Reminder {
            at: "2026-03-08T02:30".into(),
        };
        let zone = zone("America/New_York").unwrap();
        let at = next(&reminder, zone, utc("2026-03-01T00:00:00Z"))
            .unwrap()
            .unwrap();
        assert_eq!(
            at.with_timezone(&zone).to_rfc3339(),
            "2026-03-08T03:00:00-04:00"
        );
    }

    #[test]
    fn a_time_the_clocks_repeat_runs_once_at_the_first_occurrence() {
        // 01:30 happens twice on 2026-11-01 in New York (EDT, then EST).
        let t = daily("30 1 * * *");
        assert_eq!(
            runs(&t, "America/New_York", "2026-10-31T12:00:00Z", 3),
            [
                "2026-11-01T01:30:00-04:00",
                "2026-11-02T01:30:00-05:00",
                "2026-11-03T01:30:00-05:00"
            ]
        );
        let reminder = Trigger::Reminder {
            at: "2026-11-01T01:30".into(),
        };
        let zone = zone("America/New_York").unwrap();
        let at = next(&reminder, zone, utc("2026-10-01T00:00:00Z"))
            .unwrap()
            .unwrap();
        assert_eq!(
            at.with_timezone(&zone).to_rfc3339(),
            "2026-11-01T01:30:00-04:00"
        );
    }

    #[test]
    fn an_hourly_schedule_counts_real_hours_through_both_changes() {
        // Every hour on the hour: 23 runs on the short day, 25 on the long one.
        let t = daily("0 * * * *");
        let zone = zone("Europe/London").unwrap();
        let count = |from: &str, to: &str| {
            let (mut at, end, mut n) = (utc(from), utc(to), 0);
            loop {
                at = next(&t, zone, at).unwrap().unwrap();
                if at >= end {
                    return n;
                }
                n += 1;
            }
        };
        // London local midnight to midnight: 2026-03-29 (BST starts), 2026-10-25 (BST ends).
        assert_eq!(count("2026-03-28T23:59:00Z", "2026-03-29T23:00:00Z"), 23);
        assert_eq!(count("2026-10-24T22:59:00Z", "2026-10-25T23:59:00Z"), 25);
    }

    #[test]
    fn zones_without_daylight_saving_and_weekday_patterns() {
        let t = daily("0 9 * * 1-5");
        assert_eq!(
            runs(&t, "Asia/Kolkata", "2026-11-27T12:00:00Z", 3),
            [
                "2026-11-30T09:00:00+05:30",
                "2026-12-01T09:00:00+05:30",
                "2026-12-02T09:00:00+05:30"
            ]
        );
    }

    #[test]
    fn reminders_fire_once_and_bad_input_is_refused_in_plain_words() {
        let zone = zone("Asia/Kolkata").unwrap();
        let r = Trigger::Reminder {
            at: "2026-12-01T09:00".into(),
        };
        let at = next(&r, zone, utc("2026-11-28T00:00:00Z"))
            .unwrap()
            .unwrap();
        assert_eq!(at, utc("2026-12-01T03:30:00Z"));
        assert_eq!(next(&r, zone, at).unwrap(), None, "a reminder runs once");
        assert!(super::zone("Mars/Olympus").is_err());
        assert!(next(&daily("every morning"), zone, at).is_err());
        assert!(parse_local("tomorrow").is_err());
    }

    #[test]
    fn polls_repeat_on_their_interval_and_folder_watches_have_no_clock() {
        let zone = zone("UTC").unwrap();
        let p = Trigger::Poll {
            source: PollSource::Url {
                url: "https://example.com".into(),
            },
            every_minutes: 30,
        };
        let at = utc("2026-11-28T00:00:00Z");
        assert_eq!(
            next(&p, zone, at).unwrap(),
            Some(utc("2026-11-28T00:30:00Z"))
        );
        let f = Trigger::Files {
            folder: "C:/x".into(),
        };
        assert_eq!(next(&f, zone, at).unwrap(), None);
    }

    #[test]
    fn late_is_not_missed_until_past_the_grace() {
        let due = utc("2026-11-28T08:00:00Z");
        let grace = Duration::minutes(5);
        assert!(!missed(due, utc("2026-11-28T08:04:00Z"), grace));
        assert!(missed(due, utc("2026-11-28T11:00:00Z"), grace));
    }
}
