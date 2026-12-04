//! The archive: every original turn, searchable and never rewritten.
const TRACE_DAYS: i64 = 30;
const TRACE_BYTES: i64 = 20_000_000;
use super::{chats::chat_key, Store};
use crate::{action::HistoryQuery, domain::*, text::fts};
use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension, Row, ToSql};
use serde::Serialize;

const COLUMNS: &str = "m.id,m.role,m.content,m.created,m.status,m.origin,(SELECT replaced_by FROM superseded x WHERE x.message=m.id),(SELECT kind FROM superseded x WHERE x.message=m.id),m.chat";
/// Messages that chat context reads: complete, the owner's or OSCAR's replies (not its own
/// posts or asides), and not set aside.
// OSCAR's own first words (an initiative) are part of the talk; automation reports are not.
pub(crate) const IN_CONTEXT: &str = "m.status='complete' AND (COALESCE(m.origin,'')='' OR m.origin LIKE 'initiative:%') AND m.id NOT IN (SELECT message FROM superseded)";

fn message(r: &Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        role: r.get(1)?,
        content: r.get(2)?,
        created: r.get(3)?,
        status: r.get(4)?,
        score: None,
        elapsed_ms: None,
        origin: r.get(5)?,
        attachments: vec![],
        superseded_by: r.get(6)?,
        superseded_kind: r.get(7)?,
        chat: r.get(8)?,
    })
}

impl Store {
    /// Sets aside every message of the conversation from `from` on, as one group keyed by
    /// `by`: the edit that replaced them, or the reply a branch carries on from.
    pub fn supersede_from(&self, from: i64, by: i64, kind: &str) -> Result<usize> {
        Ok(self.db.execute(
            "INSERT OR IGNORE INTO superseded(message,replaced_by,kind) SELECT id,?,? FROM messages WHERE id>=? AND id<>? AND COALESCE(origin,'') NOT LIKE 'automation%' AND chat=(SELECT chat FROM messages WHERE id=?)",
            params![by, kind, from, by, by],
        )?)
    }
    /// Brings back the group keyed by `by`, and sets aside the line that took its place, so
    /// the conversation reads as it did before. Restoring the fold that appears swaps back.
    pub fn restore_superseded(&self, by: i64) -> Result<usize> {
        self.transaction(|| {
            let (first, kind): (Option<i64>, Option<String>) = self.db.query_row(
                "SELECT MIN(message), MIN(kind) FROM superseded WHERE replaced_by=?",
                [by],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let (Some(first), Some(kind)) = (first, kind) else {
                return Ok(0);
            };
            // The line now in the conversation where the group was: from the edited message
            // on, or everything after the reply a branch carried on from.
            let from = if kind == "branch" { by + 1 } else { first.min(by) };
            let current: Vec<i64> = self.ids(
                "SELECT id FROM messages WHERE id>=? AND COALESCE(origin,'') NOT LIKE 'automation%' AND id NOT IN (SELECT message FROM superseded) AND chat=(SELECT chat FROM messages WHERE id=?) ORDER BY id",
                [from, by],
            )?;
            let restored = self
                .db
                .execute("DELETE FROM superseded WHERE replaced_by=?", [by])?;
            // An edit's fold is keyed by the first message of the line that replaced it; a
            // branch's by its reply.
            let key = if kind == "branch" { by } else { first };
            for id in current {
                self.db.execute(
                    "INSERT OR IGNORE INTO superseded(message,replaced_by,kind) VALUES(?,?,?)",
                    params![id, key, kind],
                )?;
            }
            Ok(restored)
        })
    }
    fn ids(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<i64>> {
        let mut q = self.db.prepare(sql)?;
        let rows = q.query_map(args, |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    /// The conversation as the window shows it (from Clear view on, nothing set aside), as
    /// Markdown. Asides and OSCAR's own posts are marked.
    pub fn export_markdown(&self) -> Result<String> {
        let start: i64 = self.value(&self.chat_key("display_start"), 0);
        let rows = self.messages_where(
            "WHERE m.id>=? AND m.chat=? AND m.status='complete' AND m.content!='' AND m.id NOT IN (SELECT message FROM superseded) ORDER BY m.id",
            [start, self.chat()],
        )?;
        let mut out = String::from(
            "# OSCAR conversation
",
        );
        for m in rows {
            let who = match (&m.role, m.origin.as_deref()) {
                (Role::User, Some(o)) if o.starts_with("aside") => "You (aside)",
                (Role::User, _) => "You",
                (_, Some(o)) if o.starts_with("aside") => "OSCAR (aside)",
                (_, Some(_)) => "OSCAR (on its own)",
                _ => "OSCAR",
            };
            out.push_str(&format!(
                "
## {who} · {}

{}
",
                m.created,
                // What the owner asked OSCAR to forget stays out of the file too.
                self.recallable(&m, false)?.trim()
            ));
        }
        Ok(out)
    }
    pub fn add_with_origin(
        &self,
        role: Role,
        content: &str,
        status: MessageStatus,
        origin: Option<&str>,
    ) -> Result<i64> {
        // OSCAR's own posts (automation runs) land at home; the rest in the open chat.
        let chat = if origin.is_some_and(|o| (o.starts_with("automation") && !o.ends_with(":reply")) || o.starts_with("initiative")) { 0 } else { self.chat() };
        self.db.execute(
            "INSERT INTO messages(role,content,status,origin,chat) VALUES(?,?,?,?,?)",
            params![role, content, status, origin, chat],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn add(&self, role: Role, content: &str, status: MessageStatus) -> Result<i64> {
        self.db.execute(
            "INSERT INTO messages(role,content,status,chat) VALUES(?,?,?,?)",
            params![role, content, status, self.chat()],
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
    /// Messages whose origin starts with `prefix` (an automation's runs and replies), oldest first.
    pub fn messages_with_origin(&self, prefix: &str, limit: i64) -> Result<Vec<Message>> {
        let like = format!("{}%", prefix.replace('%', "").replace('_', "\\_"));
        let mut list = self.rows(
            &format!("SELECT {COLUMNS} FROM messages m WHERE m.origin LIKE ?1 ESCAPE '\\' ORDER BY m.id DESC LIMIT ?2"),
            params![like, limit],
            message,
        )?;
        list.reverse();
        Ok(list)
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
    /// The neighbours of a recalled message that chat context may read: no asides, no
    /// OSCAR's own posts, nothing set aside.
    pub fn around_in_context(&self, id: i64, limit: i64) -> Result<Vec<Message>> {
        let mut rows = self.messages_where(
            &format!("WHERE m.id<=? AND {IN_CONTEXT} AND m.chat=(SELECT chat FROM messages WHERE id=?) ORDER BY m.id DESC LIMIT ?"),
            [id, id, limit],
        )?;
        rows.reverse();
        rows.extend(self.messages_where(
            &format!("WHERE m.id>? AND {IN_CONTEXT} AND m.chat=(SELECT chat FROM messages WHERE id=?) ORDER BY m.id LIMIT ?"),
            [id, id, limit],
        )?);
        Ok(rows)
    }
    /// Completed messages matching the words, best first.
    pub fn matching(&self, query: &str, limit: i64) -> Result<Vec<Message>> {
        if query.is_empty() {
            return Ok(vec![]);
        }
        self.rows(
            &format!("SELECT {COLUMNS} FROM history_fts f JOIN messages m ON m.id=f.rowid WHERE history_fts MATCH ? AND {IN_CONTEXT} ORDER BY rank LIMIT ?"),
            params![query, limit],
            message,
        )
    }
    /// Chat context. Items OSCAR posted on its own (automation reports) are left out: they
    /// may restate untrusted page or tool text, and chat must not take it as its own words.
    pub fn recent(&self, limit: i64) -> Result<Vec<Message>> {
        let start: i64 = self.value(&self.chat_key("context_start"), 0);
        self.messages_where(
            &format!("WHERE m.id>=? AND m.chat=? AND {IN_CONTEXT} ORDER BY m.id DESC LIMIT ?"),
            [start, self.chat(), limit],
        )
    }
    pub fn history(&self, query: &HistoryQuery) -> Result<Vec<Message>> {
        let words = fts(&query.search);
        if !query.search.is_empty() && words.is_empty() {
            return Ok(vec![]);
        }
        let before = query.before.unwrap_or(i64::MAX);
        let mut after = query.after.unwrap_or(0);
        // The conversation view reads one chat; History searches them all.
        let chat = if query.visible { Some(query.chat.unwrap_or_else(|| self.chat())) } else { query.chat };
        if let Some(c) = chat {
            after = after.max(self.value(&chat_key("display_start", c), 0) - 1);
        }
        let chat = chat.unwrap_or(-1);
        let from = day(&query.from, false)?.unwrap_or_else(|| "0000".into());
        let to = day(&query.to, true)?.unwrap_or_else(|| "9999".into());
        let ranked = query.sort == "relevance" && !words.is_empty();
        let filters = "m.id<? AND m.id>? AND m.created>=? AND m.created<=? AND (m.role!='assistant' OR m.content!='') AND (?<0 OR m.chat=?)";
        let mut args: Vec<&dyn ToSql> = vec![&before, &after, &from, &to, &chat, &chat];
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
                |r| Ok(Message { score: r.get(9)?, ..message(r)? }),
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
    pub fn save_details(&self, message: i64, details: &impl Serialize) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO response_details VALUES(?,?)",
            params![message, serde_json::to_string(details)?],
        )?;
        Ok(())
    }
    /// Keeps one turn's trace; drops traces older than 30 days, of deleted messages, and the
    /// oldest beyond 20 MB.
    pub fn save_trace(&self, user: i64, reply: Option<i64>, trace: &crate::trace::Trace) -> Result<()> {
        let now = chrono::Utc::now().timestamp();
        self.db.execute(
            "INSERT INTO turn_traces(user,reply,at,data) VALUES(?,?,?,?)",
            params![user, reply, now, serde_json::to_string(trace)?],
        )?;
        self.db.execute(
            "DELETE FROM turn_traces WHERE at<?1 OR user NOT IN (SELECT id FROM messages)",
            [now - TRACE_DAYS * 86_400],
        )?;
        self.db.execute(
            "DELETE FROM turn_traces WHERE id IN (SELECT id FROM (SELECT id, sum(length(data)) OVER (ORDER BY id DESC) AS kept FROM turn_traces) WHERE kept>?1)",
            [TRACE_BYTES],
        )?;
        Ok(())
    }
    /// The latest trace of the turn a message belongs to: a reply, or the owner's message.
    pub fn trace(&self, message: i64) -> Result<Option<serde_json::Value>> {
        let text: Option<String> = self.row(
            "SELECT data FROM turn_traces WHERE reply=?1 OR user=?1 ORDER BY (reply=?1) DESC, id DESC LIMIT 1",
            [message],
            |r| r.get(0),
        )?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
    }
    pub fn details(&self, message: i64) -> Result<Option<serde_json::Value>> {
        let text: Option<String> = self.row(
            "SELECT metadata FROM response_details WHERE message=?",
            [message],
            |r| r.get(0),
        )?;
        let Some(mut details) =
            text.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        else {
            return Ok(None);
        };
        // What the reply drew on, read now rather than stored with it, so anything
        // forgotten since is gone from here too.
        let used = self.rows(
            "SELECT m.source,m.text,m.state='superseded' FROM reply_memories r JOIN memories m ON m.id=r.memory WHERE r.message=? AND m.state!='forgotten' ORDER BY m.id",
            [message],
            |r| Ok(serde_json::json!({"source": r.get::<_, i64>(0)?, "text": r.get::<_, String>(1)?, "replaced": r.get::<_, bool>(2)?})),
        )?;
        details["memories"] = serde_json::Value::Array(used);
        Ok(Some(details))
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
