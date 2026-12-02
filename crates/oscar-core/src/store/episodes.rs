//! Working continuity: unfinished work, and older conversation in smaller form.
//!
//! An episode begins as plain extracts of what the owner said, so nothing depends on a
//! model being available. A model may later replace the extracts with a tighter summary.
use super::Store;
use crate::{
    domain::*,
    text::{count, truncate},
};
use anyhow::Result;
use rusqlite::{params, Row};
use serde::Serialize;

/// Messages kept out of compaction because they are still the live conversation.
const LIVE: i64 = 8;
/// Most conversation one episode covers, small enough for a free model to read.
const EPISODE_TOKENS: usize = 2500;
const IDLE_MS: i64 = 120 * 60_000;

/// One retained point and the messages it came from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Extract {
    pub kind: String,
    pub text: String,
    pub sources: Vec<i64>,
}

#[derive(Clone, Debug)]
pub struct Episode {
    pub id: i64,
    pub first: i64,
    pub last: i64,
    pub summarised: bool,
    pub items: Vec<Extract>,
}

pub(super) fn extract(r: &Row<'_>) -> rusqlite::Result<Extract> {
    let sources: String = r.get(2)?;
    Ok(Extract {
        kind: r.get(0)?,
        text: r.get(1)?,
        sources: serde_json::from_str(&sources).unwrap_or_default(),
    })
}

impl Store {
    // ---- Unfinished work ----

    pub fn tasks(&self, open_only: bool, limit: i64) -> Result<Vec<Task>> {
        self.rows(
            "SELECT id,text,source,state,resolved_source FROM tasks WHERE state='open' OR (?=0 AND state='closed') ORDER BY state DESC,id DESC LIMIT ?",
            params![open_only, limit],
            |r| {
                Ok(Task {
                    id: r.get(0)?,
                    text: r.get(1)?,
                    source: r.get(2)?,
                    state: r.get(3)?,
                    resolved_source: r.get(4)?,
                })
            },
        )
    }
    pub fn open_task(&self, text: &str, source: i64) -> Result<()> {
        let known = self.exists(
            "SELECT 1 FROM tasks WHERE state='open' AND lower(text)=lower(?)",
            [text],
        )?;
        if !known && !text.is_empty() {
            self.db.execute(
                "INSERT INTO tasks(text,source) VALUES(?,?)",
                params![truncate(text, 300), source],
            )?;
        }
        Ok(())
    }
    /// Closing needs a message at least as recent as the task.
    pub fn close_task(&self, id: i64, source: i64) -> Result<()> {
        self.db.execute(
            "UPDATE tasks SET state=?1,resolved_source=?2 WHERE id=?3 AND state='open' AND source<=?2",
            params![WorkState::Closed, source, id],
        )?;
        Ok(())
    }

    // ---- Episodes ----

    pub fn episodes(&self) -> Result<Vec<Episode>> {
        let heads: Vec<(i64, i64, i64, bool)> = self.rows(
            "SELECT id,first,last,summarised FROM episodes ORDER BY id",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        heads
            .into_iter()
            .map(|(id, first, last, summarised)| {
                Ok(Episode {
                    id,
                    first,
                    last,
                    summarised,
                    items: self.rows(
                        "SELECT kind,text,sources FROM episode_items WHERE episode=? ORDER BY id",
                        [id],
                        extract,
                    )?,
                })
            })
            .collect()
    }
    /// Points from older conversation that match the words, best first.
    pub fn matching_extracts(&self, query: &str, limit: i64) -> Result<Vec<Extract>> {
        self.matching_extracts_with(query, None, limit)
    }
    /// As `matching_extracts`, fusing word matches with points near in meaning.
    pub fn matching_extracts_with(
        &self,
        query: &str,
        vector: Option<&[f32]>,
        limit: i64,
    ) -> Result<Vec<Extract>> {
        let words: Vec<i64> = if query.is_empty() {
            vec![]
        } else {
            self.rows(
                "SELECT f.rowid FROM episode_search f WHERE episode_search MATCH ? ORDER BY rank LIMIT ?",
                params![query, limit],
                |r| r.get(0),
            )?
        };
        let ids = match vector {
            Some(v) => crate::embed::fuse(&[&words, &self.similar_points(v, limit as usize)?], 60.),
            None => words,
        };
        let mut out = vec![];
        for id in ids.into_iter().take(limit as usize) {
            out.extend(self.rows(
                "SELECT kind,text,sources FROM episode_items WHERE id=?",
                [id],
                extract,
            )?);
        }
        Ok(out)
    }
    /// The newest compacted points, so the conversation continues across the boundary.
    pub fn latest_extracts(&self, limit: i64) -> Result<Vec<Extract>> {
        let start: i64 = self.value(&self.chat_key("context_start"), 0);
        // Episodes are cut by id across chats (one memory); continuity reads the ones that
        // hold this chat's talk.
        self.rows(
            "SELECT i.kind,i.text,i.sources FROM episode_items i JOIN episodes e ON e.id=i.episode WHERE e.last>=? AND EXISTS(SELECT 1 FROM messages x WHERE x.id BETWEEN e.first AND e.last AND x.chat=?) ORDER BY e.id DESC, i.id DESC LIMIT ?",
            [start, self.chat(), limit],
            extract,
        )
    }
    /// Counts conversation toward the next compaction. The limit follows the owner's
    /// context size, not the model's window: short contexts cost less and work as well.
    pub fn grow_episode(&self, tokens: usize) -> Result<()> {
        self.set("episode_tokens", self.value("episode_tokens", 0) + tokens)
    }
    /// Compacts after inactivity, under token pressure, or once enough has accumulated.
    pub fn compact_if_due(&self, now: i64) -> Result<bool> {
        let last: i64 = self.value("last_active", now);
        let waiting = self.newest_complete()? - self.compacted_through();
        let full = self.value("episode_tokens", 0usize) >= self.settings().input_tokens * 3 / 4;
        if waiting <= LIVE || !(full || now - last > IDLE_MS || waiting >= 30 + LIVE) {
            return Ok(false);
        }
        self.compact()
    }
    /// Moves older conversation into an episode. Returns whether anything moved.
    pub fn compact(&self) -> Result<bool> {
        let end = self.newest_complete()? - LIVE;
        let rows = self.messages_where(
            "WHERE m.id>? AND m.id<=? AND m.status='complete' ORDER BY m.id LIMIT 200",
            [self.compacted_through(), end],
        )?;
        let mut used = 0;
        let taken = rows
            .iter()
            .take_while(|m| {
                used += count(&m.content);
                used <= EPISODE_TOKENS
            })
            .count()
            .max(1)
            .min(rows.len());
        let (Some(first), Some(last)) = (rows.first(), rows[..taken].last()) else {
            return Ok(false);
        };
        self.atomic(|| {
            self.add_episode(first.id, last.id)?;
            self.set("compacted_through", last.id)?;
            if taken == rows.len() {
                self.set("episode_tokens", 0)?;
            }
            Ok(true)
        })
    }
    pub(super) fn add_episode(&self, first: i64, last: i64) -> Result<()> {
        self.db.execute(
            "INSERT INTO episodes(first,last) VALUES(?,?)",
            [first, last],
        )?;
        let id = self.db.last_insert_rowid();
        self.write_items(id, &self.extracts(first, last)?)
    }
    /// What the owner said, in their words.
    fn extracts(&self, first: i64, last: i64) -> Result<Vec<Extract>> {
        let mut items = vec![];
        for m in self.episode_messages(first, last)? {
            let text = self.recallable(&m, false)?;
            if m.role == Role::User && !text.is_empty() {
                items.push(Extract {
                    kind: "said".into(),
                    text: truncate(&text, 600),
                    sources: vec![m.id],
                });
            }
        }
        Ok(items)
    }
    pub fn episode_messages(&self, first: i64, last: i64) -> Result<Vec<Message>> {
        self.messages_where(
            &format!(
                "WHERE m.id>=? AND m.id<=? AND {} ORDER BY m.id",
                super::messages::IN_CONTEXT
            ),
            [first, last],
        )
    }
    fn write_items(&self, episode: i64, items: &[Extract]) -> Result<()> {
        self.db
            .execute("DELETE FROM episode_items WHERE episode=?", [episode])?;
        for item in items {
            self.db.execute(
                "INSERT INTO episode_items(episode,kind,text,sources) VALUES(?,?,?,?)",
                params![
                    episode,
                    item.kind,
                    item.text,
                    serde_json::to_string(&item.sources)?
                ],
            )?;
        }
        Ok(())
    }
    /// Returns an episode to extracts, which honour what is hidden now.
    pub(super) fn rebuild_episodes(&self, message: i64) -> Result<()> {
        let affected: Vec<(i64, i64, i64)> = self.rows(
            "SELECT id,first,last FROM episodes WHERE first<=?1 AND last>=?1",
            [message],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        for (id, first, last) in affected {
            self.write_items(id, &self.extracts(first, last)?)?;
            self.db.execute(
                "UPDATE episodes SET summarised=0,attempts=0 WHERE id=?",
                [id],
            )?;
        }
        Ok(())
    }
    /// The oldest episode still waiting for a summary.
    pub fn unsummarised(&self) -> Result<Option<Episode>> {
        let next: Option<i64> = self.row(
            "SELECT id FROM episodes e WHERE summarised=0 AND attempts<3 AND EXISTS(SELECT 1 FROM episode_items i WHERE i.episode=e.id) ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )?;
        Ok(self.episodes()?.into_iter().find(|e| Some(e.id) == next))
    }
    pub fn summarise(&self, episode: i64, items: &[Extract]) -> Result<()> {
        self.atomic(|| {
            self.write_items(episode, items)?;
            self.db
                .execute("UPDATE episodes SET summarised=1 WHERE id=?", [episode])?;
            Ok(())
        })
    }
    pub fn summary_failed(&self, episode: i64) -> Result<()> {
        self.db.execute(
            "UPDATE episodes SET attempts=attempts+1 WHERE id=?",
            [episode],
        )?;
        Ok(())
    }
    fn compacted_through(&self) -> i64 {
        self.value("compacted_through", 0)
    }
    fn newest_complete(&self) -> Result<i64> {
        self.number(
            "SELECT coalesce(max(id),0) FROM messages WHERE status='complete'",
            [],
        )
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
}
