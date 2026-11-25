//! The archive: every original turn, searchable and never rewritten.
use super::Store;
use crate::{
    action::HistoryQuery,
    domain::*,
    text::{fts, re},
};
use anyhow::{anyhow, Result};
use regex::Regex;
use rusqlite::{params, OptionalExtension, Row, ToSql};
use serde::Serialize;

const COLUMNS: &str = "m.id,m.role,m.content,m.created,m.status";

fn message(r: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        role: r.get(1)?,
        content: r.get(2)?,
        created: r.get(3)?,
        status: r.get(4)?,
        score: None,
        elapsed_ms: None,
        attachments: vec![],
    })
}

/// A memory offered as evidence, with the messages an answer may cite for it.
pub struct ClaimBasis {
    pub memory: i64,
    pub value: String,
    pub references: Vec<i64>,
}

impl Store {
    pub fn add(&self, role: Role, content: &str, status: MessageStatus) -> Result<i64> {
        self.db.execute(
            "INSERT INTO messages(role,content,status) VALUES(?,?,?)",
            params![role, content, status],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn find_message(&self, id: i64) -> Result<Option<Message>> {
        Ok(self
            .db
            .query_row(
                &format!("SELECT {COLUMNS} FROM messages m WHERE m.id=?"),
                [id],
                message,
            )
            .optional()?)
    }
    pub fn message(&self, id: i64) -> Result<Message> {
        self.find_message(id)?
            .ok_or_else(|| anyhow!("That message is not available."))
    }
    pub fn set_status(&self, id: i64, status: MessageStatus) -> Result<()> {
        self.db.execute(
            "UPDATE messages SET status=? WHERE id=?",
            params![status, id],
        )?;
        Ok(())
    }
    /// Stores a reply's text. Finished replies are never overwritten by a late checkpoint.
    pub fn write_reply(&self, id: i64, content: &str, status: MessageStatus) -> Result<()> {
        self.db.execute(
            "UPDATE messages SET content=?,status=? WHERE id=? AND status='pending'",
            params![content, status, id],
        )?;
        Ok(())
    }
    pub fn messages_where(
        &self,
        clause: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<Message>> {
        self.rows(
            &format!("SELECT {COLUMNS} FROM messages m {clause}"),
            params,
            message,
        )
    }
    pub fn around(&self, id: i64, limit: i64) -> Result<Vec<Message>> {
        let mut rows =
            self.messages_where("WHERE m.id<=? ORDER BY m.id DESC LIMIT ?", [id, limit])?;
        rows.reverse();
        rows.extend(self.messages_where("WHERE m.id>? ORDER BY m.id LIMIT ?", [id, limit])?);
        Ok(rows)
    }
    /// Completed messages matching the words, best first.
    pub fn matching(&self, query: &str, limit: i64) -> Result<Vec<Message>> {
        if query.is_empty() {
            return Ok(vec![]);
        }
        self.rows(
            &format!("SELECT {COLUMNS} FROM history_fts f JOIN messages m ON m.id=f.rowid WHERE history_fts MATCH ? AND m.status='complete' ORDER BY rank LIMIT ?"),
            params![query, limit],
            message,
        )
    }
    pub fn recent(&self, limit: i64) -> Result<Vec<Message>> {
        let start: i64 = self.value("context_start", 0);
        self.messages_where(
            "WHERE m.id>=? AND m.status='complete' ORDER BY m.id DESC LIMIT ?",
            [start, limit],
        )
    }
    pub fn history(&self, query: &HistoryQuery) -> Result<Vec<Message>> {
        let words = fts(&query.search);
        if !query.search.is_empty() && words.is_empty() {
            return Ok(vec![]);
        }
        let before = query.before.unwrap_or(i64::MAX);
        let mut after = query.after.unwrap_or(0);
        if query.visible {
            after = after.max(self.value("display_start", 0) - 1);
        }
        let from = day(&query.from, false)?.unwrap_or_else(|| "0000".into());
        let to = day(&query.to, true)?.unwrap_or_else(|| "9999".into());
        let ranked = query.sort == "relevance" && !words.is_empty();
        let filters = "m.id<? AND m.id>? AND m.created>=? AND m.created<=? AND (m.role!='assistant' OR m.content!='')";
        let mut args: Vec<&dyn ToSql> = vec![&before, &after, &from, &to];
        let mut rows = if words.is_empty() {
            self.rows(
                &format!(
                    "SELECT {COLUMNS} FROM messages m WHERE {filters} ORDER BY m.id DESC LIMIT 50"
                ),
                args.as_slice(),
                message,
            )?
        } else {
            args.insert(0, &words);
            let page = match &query.cursor {
                Some(c) if ranked && c.id > 0 => {
                    args.extend([&c.score as &dyn ToSql, &c.score, &c.id]);
                    "AND (f.rank>? OR (f.rank=? AND m.id<?))"
                }
                _ => "",
            };
            let order = if ranked { "rank," } else { "" };
            self.rows(
                &format!("SELECT {COLUMNS},f.rank FROM history_fts f JOIN messages m ON m.id=f.rowid WHERE history_fts MATCH ? AND {filters} {page} ORDER BY {order} m.id DESC LIMIT 50"),
                args.as_slice(),
                |r| Ok(Message { score: r.get(5)?, ..message(r)? }),
            )?
        };
        if !ranked {
            rows.reverse();
        }
        for row in &mut rows {
            self.decorate(row)?;
        }
        Ok(rows)
    }
    /// Adds what a surface needs to draw the message.
    pub fn decorate(&self, message: &mut Message) -> Result<()> {
        message.attachments = self.rows(
            "SELECT a.id,a.name,a.mime,a.bytes FROM message_attachments l JOIN attachments a ON a.id=l.attachment WHERE l.message=?",
            [message.id],
            |r| Ok(AttachmentRef { id: r.get(0)?, name: r.get(1)?, mime: r.get(2)?, bytes: r.get(3)? }),
        )?;
        if message.role == Role::Assistant && message.status == MessageStatus::Complete {
            message.elapsed_ms = self
                .row(
                    "SELECT json_extract(metadata,'$.elapsed_ms') FROM response_details WHERE message=?",
                    [message.id],
                    |r| r.get(0),
                )?
                .flatten();
        }
        Ok(())
    }
    pub fn message_attachments(&self, id: i64) -> Result<Vec<String>> {
        self.rows(
            "SELECT attachment FROM message_attachments WHERE message=?",
            [id],
            |r| r.get(0),
        )
    }
    /// The memories earlier replies were built from.
    pub fn dependencies(&self, message: i64) -> Result<Vec<i64>> {
        self.rows(
            "SELECT DISTINCT memory FROM derived_claims WHERE message=? LIMIT 24",
            [message],
            |r| r.get(0),
        )
    }
    /// Records which spans of a reply came from which memories, so a later
    /// correction or forget can act on exactly those spans.
    pub fn record_claims(&self, id: i64, text: &str, basis: &[ClaimBasis]) -> Result<()> {
        for sentence in re(r"[^.!?\n]+[.!?]?(?:\s*\[#\d+\])*").find_iter(text) {
            let part = sentence.as_str();
            for claim in basis {
                let stated = Regex::new(&format!("(?i){}", regex::escape(&claim.value)))?
                    .find(part)
                    .filter(|_| !claim.value.is_empty());
                let cited = claim
                    .references
                    .iter()
                    .any(|r| part.contains(&format!("[#{r}]")));
                let (a, b) = match stated {
                    Some(v) => (sentence.start() + v.start(), sentence.start() + v.end()),
                    None if cited => (sentence.start(), sentence.end()),
                    None => continue,
                };
                // Offsets are UTF-16 so existing databases stay readable.
                self.db.execute(
                    "INSERT INTO derived_claims(message,first_offset,last_offset,memory) VALUES(?,?,?,?)",
                    params![
                        id,
                        text[..a].encode_utf16().count() as i64,
                        text[..b].encode_utf16().count() as i64,
                        claim.memory
                    ],
                )?;
            }
        }
        Ok(())
    }
    pub fn save_details(&self, message: i64, details: &impl Serialize) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO response_details VALUES(?,?)",
            params![message, serde_json::to_string(details)?],
        )?;
        Ok(())
    }
    pub fn details(&self, message: i64) -> Result<Option<serde_json::Value>> {
        let text: Option<String> = self.row(
            "SELECT metadata FROM response_details WHERE message=?",
            [message],
            |r| r.get(0),
        )?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
    }
    pub fn component_state(
        &self,
        message: i64,
        component: &str,
    ) -> Result<Option<serde_json::Value>> {
        let text: Option<String> = self.row(
            "SELECT state FROM component_state WHERE message=? AND component=?",
            params![message, component],
            |r| r.get(0),
        )?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
    }
    pub fn save_component_state(
        &self,
        message: i64,
        component: &str,
        state: &serde_json::Value,
    ) -> Result<()> {
        let state = state.to_string();
        if state.len() > 32000 || component.len() > 100 {
            return Err(anyhow!("Component state is too large."));
        }
        self.db.execute(
            "INSERT OR REPLACE INTO component_state VALUES(?,?,?)",
            params![message, component, state],
        )?;
        Ok(())
    }
}

/// A local calendar day as the UTC instant it starts or ends.
fn day(s: &str, end: bool) -> Result<Option<String>> {
    use chrono::{Local, NaiveDate, SecondsFormat, TimeZone};
    if s.is_empty() {
        return Ok(None);
    }
    let date = NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| anyhow!("Invalid date."))?;
    let time = if end {
        date.and_hms_milli_opt(23, 59, 59, 999)
    } else {
        date.and_hms_opt(0, 0, 0)
    };
    let local = time
        .and_then(|t| Local.from_local_datetime(&t).earliest())
        .ok_or_else(|| anyhow!("Invalid date."))?;
    Ok(Some(
        local.to_utc().to_rfc3339_opts(SecondsFormat::Millis, true),
    ))
}
