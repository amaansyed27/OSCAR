//! OSCAR as a companion (Slices 09 and 10): it speaks first for a stated reason, knows the
//! owner as a person, learns their rhythm, and takes memories from other assistants.
pub mod import;
pub mod initiative;
pub mod patterns;
pub mod you;

use crate::{event::Event, runtime::Runtime};
use anyhow::Result;
use chrono::{DateTime, FixedOffset, Local, Utc};

/// How often OSCAR looks for something worth saying.
pub const LOOK_EVERY_SECS: i64 = 60;
/// The owner sent something this recently: they're mid-task.
pub const MID_TASK_MINUTES: i64 = 10;

/// The owner's local offset now. `OSCAR_TZ_OFFSET` (seconds east) fixes it for tests.
pub fn local_offset() -> FixedOffset {
    std::env::var("OSCAR_TZ_OFFSET")
        .ok()
        .and_then(|s| s.parse().ok())
        .and_then(FixedOffset::east_opt)
        .unwrap_or_else(|| *Local::now().offset())
}

impl Runtime {
    /// Looks once for something worth saying and posts it if the rule allows. Returns what it
    /// said. Patterns are relearned first, at most every six hours.
    pub async fn initiative_tick(&self) -> Result<Option<crate::domain::Message>> {
        let now: DateTime<Utc> = self.now();
        let tz = local_offset();
        let answering = self.answering();
        let posted = self
            .db(move |s| {
                let due = now.timestamp() - s.value("patterns_learned", 0i64) >= 6 * 3600;
                let rhythm = if due { s.relearn_patterns(now, tz)? } else { s.rhythm(now, tz)? };
                let last_active: i64 = s.value("last_active", 0);
                let busy = answering || now.timestamp_millis() - last_active < MID_TASK_MINUTES * 60_000;
                let ledger = s.initiative_ledger(now, tz)?;
                if busy || ledger.said_today {
                    return Ok(None);
                }
                let mut signals = s.done_signals()?;
                signals.extend(s.follow_up_signals(now, tz)?);
                signals.extend(s.rhythm_signals(now, tz, &rhythm)?);
                match initiative::choose(signals, &ledger, now, busy) {
                    Some(signal) => Ok(Some(s.post_initiative(&signal)?)),
                    None => Ok(None),
                }
            })
            .await?;
        if let Some(m) = &posted {
            self.emit(Event::Initiated { message: m.clone() });
        }
        Ok(posted)
    }
}

impl crate::store::Store {
    /// The rhythm from the window, without saving anything.
    pub fn rhythm(&self, now: DateTime<Utc>, tz: FixedOffset) -> Result<patterns::Rhythm> {
        let said = self.owner_times(now - chrono::Duration::days(patterns::WINDOW_DAYS))?;
        Ok(patterns::learn(&said, tz).1)
    }
}
