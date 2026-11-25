//! Working continuity: unfinished work and summaries of older conversation.
use super::Store;
use crate::{
    domain::*,
    text::{re, truncate},
};
use anyhow::Result;
use rusqlite::{params, Row};
use serde::{Deserialize, Serialize};

/// One retained statement and the message it came from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Extract {
    pub source: i64,
    pub quote: String,
}

#[derive(Clone, Debug)]
pub struct Episode {
    pub id: i64,
    pub first: i64,
    pub last: i64,
    pub extracts: Vec<Extract>,
    body: String,
}

fn episode(r: &Row<'_>) -> rusqlite::Result<Episode> {
    let body: String = r.get(3)?;
    Ok(Episode {
        id: r.get(0)?,
        first: r.get(1)?,
        last: r.get(2)?,
        extracts: serde_json::from_str(&body).unwrap_or_default(),
        body,
    })
}

impl Store {
    pub fn work(&self, limit: i64) -> Result<Vec<WorkItem>> {
        self.work_where(
            "state IN ('open','closed') ORDER BY source DESC LIMIT ?",
            [limit],
        )
    }
    fn work_where(&self, clause: &str, params: impl rusqlite::Params) -> Result<Vec<WorkItem>> {
        self.rows(
            &format!("SELECT source,quote,state,resolved_source FROM working WHERE {clause}"),
            params,
            |r| {
                Ok(WorkItem {
                    source: r.get(0)?,
                    quote: r.get(1)?,
                    state: r.get(2)?,
                    resolved_source: r.get(3)?,
                })
            },
        )
    }
    pub fn track_work(&self, source: i64) -> Result<()> {
        let m = self.message(source)?;
        if m.role != Role::User {
            return Ok(());
        }
        let quote = self.safe(&m.content, false, None)?;
        if re(r#"(?i)(\?\s*$|^\s*(?:if\b|suppose\b|imagine\b|>|["“]))"#).is_match(&quote) {
            return Ok(());
        }
        let completed =
            re(r"(?i)^(?:I|We)\s+(?:have\s+)?(?:completed|finished|resolved)\s+([^.!?]+)");
        let task =
            re(r"(?i)(?:need to|must|plan to)\s+(?:finish |complete |implement |build )?([^.!?]+)");
        if let Some(done) = completed.captures(&quote) {
            for item in self.work_where("state='open' ORDER BY source DESC LIMIT 100", [])? {
                let matches = task
                    .captures(&item.quote)
                    .is_some_and(|t| t[1].trim().eq_ignore_ascii_case(done[1].trim()));
                if matches {
                    self.db.execute(
                        "UPDATE working SET state=?,resolved_source=? WHERE source=?",
                        params![WorkState::Closed, source, item.source],
                    )?;
                }
            }
        } else if re(r"(?i)\b(need to|must|unfinished|working on|goal|decision|decided|deadline|plan to|finish|unresolved|constraint)\b").is_match(&quote) {
            self.db.execute(
                "INSERT OR IGNORE INTO working(source,quote) VALUES(?,?)",
                params![source, truncate(&quote, 1200)],
            )?;
        }
        Ok(())
    }
    pub fn open_work(&self) -> Result<Vec<WorkItem>> {
        self.work_where("state='open' ORDER BY source", [])
    }
    pub fn episodes(&self) -> Result<Vec<Episode>> {
        self.rows(
            "SELECT id,first_source,last_source,body FROM summaries ORDER BY id",
            [],
            episode,
        )
    }
    pub fn matching_episodes(&self, query: &str, limit: i64) -> Result<Vec<Episode>> {
        if query.is_empty() {
            return Ok(vec![]);
        }
        self.rows(
            "SELECT e.id,e.first_source,e.last_source,e.body FROM summary_fts f JOIN summaries e ON e.id=f.rowid WHERE summary_fts MATCH ? AND e.valid=1 ORDER BY rank LIMIT ?",
            params![query, limit],
            episode,
        )
    }
    /// Compacts when the conversation went quiet or grew past what a model can hold.
    pub fn compact_if_due(&self, now: i64) -> Result<()> {
        let last: i64 = self.value("last_active", 0);
        if (last > 0 && now - last > 120 * 60000) || self.episode_full() {
            self.compact(true)?;
            self.set("episode_tokens", 0)?;
        }
        self.set("last_active", now)
    }
    fn episode_full(&self) -> bool {
        self.value("episode_tokens", 0usize) >= self.value("episode_threshold", 100_000)
    }
    /// Counts conversation toward the next compaction, sized to the answering model.
    pub fn grow_episode(&self, tokens: usize, window: Option<usize>) -> Result<()> {
        self.set("episode_tokens", self.value("episode_tokens", 0) + tokens)?;
        let room = window.unwrap_or(131_072).saturating_sub(5024) * 4 / 5;
        self.set("episode_threshold", room.clamp(2048, 250_000))
    }
    /// Recent turn timings, newest first.
    pub fn diagnostics(&self) -> Result<Vec<serde_json::Value>> {
        self.rows(
            "SELECT json_object('id',id,'user',user,'retrieval_ms',retrieval_ms,'packing_ms',packing_ms,'estimated_tokens',estimated_tokens,'prompt_tokens',prompt_tokens,'first_token_ms',first_token_ms,'total_ms',total_ms,'foreground_requests',foreground_requests,'revision',revision) FROM metrics ORDER BY id DESC LIMIT 50",
            [],
            |r| r.get::<_, String>(0),
        )?
        .iter()
        .map(|t| Ok(serde_json::from_str(t)?))
        .collect()
    }
    pub fn compact(&self, force: bool) -> Result<()> {
        let force = force || self.episode_full();
        let stale = self.rows(
            "SELECT id,first_source,last_source,body FROM summaries WHERE valid=0 ORDER BY id LIMIT 8",
            [],
            episode,
        )?;
        for mut e in stale {
            for item in &mut e.extracts {
                item.quote = self.safe(&self.message(item.source)?.content, false, None)?;
            }
            let body = serde_json::to_string(&e.extracts)?;
            self.transaction(|| {
                self.db.execute(
                    "INSERT INTO summary_fts(summary_fts,rowid,body) VALUES('delete',?,?)",
                    params![e.id, e.body],
                )?;
                self.db.execute(
                    "UPDATE summaries SET body=?,revision=?,valid=1 WHERE id=?",
                    params![body, self.revision(), e.id],
                )?;
                self.db.execute(
                    "INSERT INTO summary_fts(rowid,body) VALUES(?,?)",
                    params![e.id, body],
                )?;
                Ok(())
            })?;
        }
        let start: i64 = self.value("compacted_through", 0);
        let latest = self.number(
            "SELECT coalesce(max(id),0) FROM messages WHERE status='complete'",
            [],
        )?;
        if !force && latest - start < 30 {
            return Ok(());
        }
        let rows = self.messages_where(
            "WHERE m.id>? AND m.id<=? AND m.status='complete' ORDER BY m.id LIMIT 200",
            [start, (latest - 8).max(start)],
        )?;
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            return Ok(());
        };
        let cue = re(
            r"(?i)\b(need to|must|unfinished|working on|project|goal|decision|deadline|plan to|finish|remember)\b",
        );
        let mut extracts = vec![];
        for m in &rows {
            let quote = self.safe(&m.content, false, None)?;
            if m.role == Role::User && cue.is_match(&quote) {
                extracts.push(Extract {
                    source: m.id,
                    quote: truncate(&quote, 1200),
                });
                self.track_work(m.id)?;
            }
        }
        if !extracts.is_empty() {
            let skip = extracts.len().saturating_sub(12);
            self.db.execute(
                "INSERT INTO summaries(first_source,last_source,body,revision) VALUES(?,?,?,?)",
                params![
                    first.id,
                    last.id,
                    serde_json::to_string(&extracts[skip..])?,
                    self.revision()
                ],
            )?;
        }
        self.set("compacted_through", last.id)
    }
}
