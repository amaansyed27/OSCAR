//! Automations: routines OSCAR runs on its own while it is running on this PC.
//! An automation is a trigger, instructions, the tools it may change things with, a budget,
//! when to tell the owner, and what to do about runs missed while OSCAR was closed.
pub mod describe;
pub mod engine;
pub mod propose;
pub mod schedule;
pub mod watch;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Trigger {
    /// Once, at a local date and time ("2026-12-01T09:00") in the automation's zone.
    Reminder { at: String },
    /// Repeats on a cron pattern read in the automation's zone.
    Schedule { cron: String },
    /// When files in a folder change (debounced; OSCAR's own writes are ignored).
    Files { folder: String },
    /// Checks a source on an interval and runs when what it returns changes.
    #[serde(rename_all = "camelCase")]
    Poll {
        source: PollSource,
        every_minutes: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PollSource {
    /// A web page, fetched through the same guard as every other fetch.
    Url { url: String },
    /// A web search (counts against the search budget).
    Search { query: String },
    /// A tool on one of the owner's servers. Only tools that read are polled.
    Tool { tool: String, arguments: Value },
}

/// Hard limits on one run. A run that reaches one stops and says which.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Budget {
    /// Rounds of tool use.
    pub steps: u32,
    pub seconds: u32,
    /// Prompt plus completion tokens across the run.
    pub tokens: u64,
    /// Estimated US dollars. 0 means free models only.
    pub cost: f64,
    /// Runs a day, counting every cause.
    pub runs_per_day: u32,
}
impl Default for Budget {
    fn default() -> Self {
        Budget {
            steps: 4,
            seconds: 120,
            tokens: 40_000,
            cost: 0.,
            runs_per_day: 24,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Notify {
    /// Every finished run.
    #[default]
    Always,
    /// Only runs that failed, stopped at a limit, or need an approval.
    Problems,
    Never,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Missed {
    /// Run once when OSCAR is back, however many times were missed.
    #[default]
    Once,
    Skip,
}

/// What the owner confirms: everything except the bookkeeping.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub name: String,
    pub instructions: String,
    pub trigger: Trigger,
    /// An IANA zone such as Asia/Kolkata.
    pub zone: String,
    /// Tools (or "server:<name>") this automation may use to change things without asking.
    #[serde(default)]
    pub grants: Vec<String>,
    #[serde(default)]
    pub budget: Budget,
    #[serde(default)]
    pub notify: Notify,
    #[serde(default)]
    pub missed: Missed,
    /// A model for this automation's runs; empty uses the chat's model or Auto mode.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Automation {
    pub id: i64,
    #[serde(flatten)]
    pub draft: Draft,
    /// active or paused.
    pub state: String,
    /// Why it is paused, in plain words.
    pub reason: String,
    pub failures: i64,
    /// UTC, RFC 3339.
    pub next_run: Option<String>,
    pub last_run: Option<Run>,
    pub created: String,
    /// The project it was set up in, if any.
    pub project: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: i64,
    pub automation: i64,
    pub started: String,
    pub finished: Option<String>,
    /// running, waiting, done, failed, stopped, limit, skipped, missed.
    pub status: String,
    /// schedule, manual, change, missed, retry.
    pub cause: String,
    pub output: String,
    pub error: String,
    pub ms: i64,
    pub tokens: i64,
    pub requests: i64,
    pub cost: f64,
    pub model: String,
    /// The conversation item that shows this run.
    pub message: Option<i64>,
}

/// One call to the automations surface.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Save {
    #[serde(default)]
    pub id: Option<i64>,
    pub draft: Draft,
}

pub fn check(d: &Draft) -> anyhow::Result<()> {
    use anyhow::bail;
    if d.name.trim().is_empty() {
        bail!("Give the automation a name.");
    }
    if d.instructions.trim().is_empty() && !matches!(d.trigger, Trigger::Reminder { .. }) {
        bail!("Say what OSCAR should do when it runs.");
    }
    schedule::zone(&d.zone)?;
    match &d.trigger {
        Trigger::Reminder { at } => {
            schedule::parse_local(at)?;
        }
        Trigger::Schedule { cron } => {
            schedule::cron(cron)?;
        }
        Trigger::Files { folder } => {
            if !std::path::Path::new(folder).is_dir() {
                bail!("{folder} isn't a folder on this PC.");
            }
        }
        Trigger::Poll {
            every_minutes,
            source,
        } => {
            if *every_minutes < 5 {
                bail!("Check at most every 5 minutes.");
            }
            if let PollSource::Url { url } = source {
                let parsed = url::Url::parse(url)
                    .map_err(|_| anyhow::anyhow!("{url} isn't a web address."))?;
                if parsed.scheme() != "https" && !crate::providers::network::is_fixture(url) {
                    bail!("Only https pages can be watched.");
                }
            }
        }
    }
    let b = &d.budget;
    if b.steps > 8 || b.seconds > 900 || b.tokens > 400_000 || b.runs_per_day > 288 {
        bail!("That budget is above OSCAR's limits (8 steps, 15 minutes, 400k tokens, 288 runs a day).");
    }
    Ok(())
}
