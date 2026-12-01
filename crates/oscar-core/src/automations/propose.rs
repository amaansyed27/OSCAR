//! Automations made in chat. The model proposes one; the reply shows a card with exactly
//! what will run, when, with which permissions and budget; nothing exists until the owner
//! confirms it. Anything the proposal asks to change starts unticked.
use super::{schedule, Budget, Draft, Missed, Notify, PollSource, Trigger};
use crate::{providers::tools::ToolSpec, runtime::Runtime};
use anyhow::{anyhow, bail, Result};
use serde::Deserialize;
use serde_json::{json, Value};

pub const TOOL: &str = "propose_automation";

pub fn spec() -> ToolSpec {
    let s = |d: &str| json!({"type": "string", "description": d});
    ToolSpec {
        name: TOOL.into(),
        description: "Propose an automation when the owner asks for something to happen later, repeatedly, or when something changes (a reminder, a schedule, a folder or a web page to watch). The owner sees a card and nothing is created until they confirm it, so never say it is set up. Runs happen only while OSCAR is running on this PC, with read-only tools unless the owner ticks more.".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "name": s("a short name, such as Morning news"),
                "instructions": s("what OSCAR should do on each run, written as a task; for a reminder, the reminder text"),
                "kind": {"type": "string", "enum": ["reminder", "schedule", "files", "url", "search"], "description": "reminder: once at a time; schedule: repeats; files: when a folder changes; url: when a web page changes; search: when search results change"},
                "at": s("for a reminder: local date and time, 2026-12-01T09:00"),
                "cron": s("for a schedule: a 5-field cron pattern in local time, e.g. 0 8 * * 1-5 for weekdays at 08:00"),
                "folder": s("for files: the full folder path"),
                "url": s("for url: the page address"),
                "query": s("for search: the search query"),
                "every_minutes": {"type": "integer", "description": "for url or search: how often to check, at least 5"},
                "notify": {"type": "string", "enum": ["always", "problems", "never"]},
                "missed": {"type": "string", "enum": ["once", "skip"], "description": "a run missed while OSCAR was closed: run once on return, or skip"},
                "may_change": {"type": "array", "items": {"type": "string"}, "description": "full tool names it would need to change things with; the owner decides"},
            },
            "required": ["name", "instructions", "kind"],
        }),
    }
}

#[derive(Deserialize)]
struct Args {
    name: String,
    instructions: String,
    kind: String,
    #[serde(default)]
    at: String,
    #[serde(default)]
    cron: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    query: String,
    #[serde(default)]
    every_minutes: Option<u32>,
    #[serde(default)]
    notify: Option<Notify>,
    #[serde(default)]
    missed: Option<Missed>,
    #[serde(default)]
    may_change: Vec<String>,
}

/// The fields a proposal may carry.
pub(super) const FIELDS: &[&str] = &[
    "name", "instructions", "kind", "at", "cron", "folder", "url", "query", "every_minutes", "notify", "missed",
    "may_change",
];

/// A checked draft from a proposal's arguments.
pub(super) fn draft_from(arguments: &str) -> Result<(Draft, Vec<String>)> {
    let args: Args = serde_json::from_str(arguments).map_err(|e| anyhow!("Those arguments don't fit: {e}"))?;
    draft(args)
}

fn draft(a: Args) -> Result<(Draft, Vec<String>)> {
    let every = a.every_minutes.unwrap_or(60);
    let trigger = match a.kind.as_str() {
        "reminder" => Trigger::Reminder { at: a.at },
        "schedule" => Trigger::Schedule { cron: a.cron },
        "files" => Trigger::Files { folder: a.folder },
        "url" => Trigger::Poll {
            source: PollSource::Url { url: a.url },
            every_minutes: every,
        },
        "search" => Trigger::Poll {
            source: PollSource::Search { query: a.query },
            every_minutes: every,
        },
        other => bail!("{other} isn't a kind of automation."),
    };
    let d = Draft {
        name: a.name.trim().to_owned(),
        instructions: a.instructions.trim().to_owned(),
        trigger,
        zone: schedule::local_zone(),
        grants: vec![],
        budget: Budget::default(),
        notify: a.notify.unwrap_or_default(),
        missed: a.missed.unwrap_or_default(),
        model: String::new(),
    };
    super::check(&d)?;
    let mut asked = a.may_change;
    asked.sort();
    asked.dedup();
    asked.truncate(8);
    Ok((d, asked))
}

impl Runtime {
    /// The tool: validates and stores a proposal for the reply's card.
    pub(crate) async fn propose_automation(
        &self,
        arguments: &str,
        message: i64,
        tainted: bool,
    ) -> Result<Value> {
        let args: Args = serde_json::from_str(arguments)
            .map_err(|e| anyhow!("Those arguments don't fit: {e}"))?;
        let (d, asked) = draft(args)?;
        let zone = schedule::zone(&d.zone)?;
        let when = schedule::upcoming(&d.trigger, zone, self.now(), 3)?;
        if matches!(d.trigger, Trigger::Reminder { .. }) && when.is_empty() {
            bail!("That time has already passed.");
        }
        let stored = json!({"draft": d, "asked": asked});
        let id = self
            .db(move |s| s.add_proposal(message, &stored.to_string(), tainted))
            .await?;
        Ok(json!({
            "proposal": id,
            "status": "Shown to the owner as a card. Nothing is created until they confirm it. Tell them briefly what it will do and that they can confirm, edit or dismiss it.",
            "next_runs": when,
        }))
    }

    /// The cards for one reply.
    pub async fn proposals(&self, message: i64) -> Result<Value> {
        let rows = self.read(move |s| s.proposals(message)).await?;
        let now = self.now();
        let cards: Vec<Value> = rows
            .into_iter()
            .map(|(id, stored, tainted, state, automation)| {
                let v: Value = serde_json::from_str(&stored).unwrap_or_default();
                let d: Option<Draft> = serde_json::from_value(v["draft"].clone()).ok();
                let when = d
                    .as_ref()
                    .and_then(|d| schedule::zone(&d.zone).ok().map(|z| (d, z)))
                    .and_then(|(d, z)| schedule::upcoming(&d.trigger, z, now, 3).ok())
                    .unwrap_or_default();
                json!({"id": id, "draft": v["draft"], "asked": v["asked"], "tainted": tainted,
                       "state": state, "automation": automation, "nextRuns": when})
            })
            .collect();
        Ok(json!(cards))
    }

    /// The owner confirmed a card, perhaps after editing it, with the grants they ticked.
    /// Only tools the proposal asked for can be ticked here; anything else is edited later.
    pub async fn confirm_proposal(
        &self,
        id: i64,
        grants: Vec<String>,
        edited: Option<Draft>,
    ) -> Result<Value> {
        let (stored, state) = self
            .read(move |s| s.proposal(id))
            .await?
            .ok_or_else(|| anyhow!("That proposal is gone."))?;
        if state != "open" {
            bail!("That proposal was already {state}.");
        }
        let v: Value = serde_json::from_str(&stored)?;
        let asked: Vec<String> = serde_json::from_value(v["asked"].clone()).unwrap_or_default();
        let mut d = match edited {
            Some(d) => d,
            None => serde_json::from_value(v["draft"].clone())?,
        };
        let edits = v["edits"].as_i64();
        if let Some(a) = edits {
            let old = self.read(move |s| s.automation(a)).await?;
            (d.grants, d.budget, d.model, d.zone) = (old.draft.grants, old.draft.budget, old.draft.model, old.draft.zone);
        } else {
            d.grants = grants.into_iter().filter(|g| asked.contains(g)).collect();
        }
        if !self
            .db(move |s| s.move_proposal(id, "open", "creating"))
            .await?
        {
            bail!("That proposal is already being created.");
        }
        let saved = match self
            .save_automation(super::Save { id: edits, draft: d })
            .await
        {
            Ok(v) => v,
            Err(e) => {
                // Hand the card back so the owner can fix it and try again.
                self.db(move |s| s.move_proposal(id, "creating", "open"))
                    .await?;
                return Err(e);
            }
        };
        let automation = saved["id"].as_i64();
        self.db(move |s| s.set_proposal(id, "created", automation))
            .await?;
        Ok(saved)
    }
    pub async fn dismiss_proposal(&self, id: i64) -> Result<Value> {
        self.db(move |s| s.set_proposal(id, "dismissed", None))
            .await?;
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(v: Value) -> Result<(Draft, Vec<String>)> {
        draft(serde_json::from_value(v).unwrap())
    }
    #[test]
    fn a_proposal_becomes_a_checked_draft_with_no_grants() {
        let (d, asked) = args(
            json!({"name": "News", "instructions": "Summarise the news", "kind": "schedule",
            "cron": "0 8 * * 1-5", "may_change": ["mcp__fs__write_file", "mcp__fs__write_file"]}),
        )
        .unwrap();
        assert_eq!(
            d.trigger,
            Trigger::Schedule {
                cron: "0 8 * * 1-5".into()
            }
        );
        assert!(d.grants.is_empty(), "nothing is granted by a proposal");
        assert_eq!(asked, vec!["mcp__fs__write_file"]);
        assert_eq!(d.budget, Budget::default());
        let (d, _) = args(
            json!({"name": "Price", "instructions": "Tell me the new price", "kind": "url",
            "url": "https://example.com/item?id=1", "every_minutes": 30}),
        )
        .unwrap();
        assert!(matches!(
            d.trigger,
            Trigger::Poll {
                every_minutes: 30,
                ..
            }
        ));
    }
    #[test]
    fn bad_proposals_are_refused_in_plain_words() {
        assert!(args(
            json!({"name": "x", "instructions": "y", "kind": "schedule", "cron": "every day"})
        )
        .is_err());
        assert!(
            args(json!({"name": "x", "instructions": "y", "kind": "url", "url": "ftp://a/b"}))
                .is_err()
        );
        assert!(args(json!({"name": "x", "instructions": "y", "kind": "url", "url": "https://a.b", "every_minutes": 1})).is_err());
        assert!(args(json!({"name": "x", "instructions": "y", "kind": "teleport"})).is_err());
    }
}
