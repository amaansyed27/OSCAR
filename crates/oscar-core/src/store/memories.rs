//! Personal memory: user-stated, source-linked, correctable and forgettable.
use super::Store;
use crate::{
    action::MemoryQuery,
    domain::*,
    text::{re, truncate},
};
use anyhow::{anyhow, Result};
use rusqlite::{params, Params, Row};

const COLUMNS: &str = "m.id,m.key,m.text,m.source,m.quote,coalesce(m.value,''),coalesce(m.aliases,''),m.state,m.replaces,m.created,m.updated,coalesce(m.statement,''),m.occurred";

fn memory(r: &Row<'_>) -> rusqlite::Result<Memory> {
    Ok(Memory {
        id: r.get(0)?,
        key: r.get(1)?,
        text: r.get(2)?,
        source: r.get(3)?,
        quote: r.get(4)?,
        value: r.get(5)?,
        aliases: r.get(6)?,
        state: r.get(7)?,
        replaces: r.get(8)?,
        created: r.get(9)?,
        updated: r.get(10)?,
        statement: r.get(11)?,
        occurred: r.get(12)?,
    })
}

/// A statement the owner made, ready to become memory.
#[derive(Clone, Debug, Default)]
pub struct NewMemory {
    pub key: String,
    pub quote: String,
    pub source: i64,
    pub replaces: Option<i64>,
    /// The part of the quote that carries the fact.
    pub value: Option<String>,
    pub aliases: Option<String>,
    /// The fact as one self-contained sentence. The quote remains its evidence.
    pub statement: Option<String>,
    /// When it happens or happened, as opposed to when it was said.
    pub occurred: Option<String>,
}

impl Store {
    pub(crate) fn memories_where(&self, clause: &str, params: impl Params) -> Result<Vec<Memory>> {
        self.rows(
            &format!("SELECT {COLUMNS} FROM memories m WHERE {clause}"),
            params,
            memory,
        )
    }
    pub fn active_memory(&self, id: i64) -> Result<Memory> {
        self.memories_where("m.id=? AND m.state='active'", [id])?
            .pop()
            .ok_or_else(|| anyhow!("Memory is no longer active."))
    }
    pub fn has_active_key(&self, key: &str) -> Result<bool> {
        self.exists(
            "SELECT 1 FROM memories WHERE key=? AND state='active'",
            [key],
        )
    }
    pub fn memories(&self, query: &MemoryQuery) -> Result<Vec<Memory>> {
        let state = query.state.unwrap_or(MemoryState::Active);
        let like = format!("%{}%", query.search);
        self.memories_where(
            "m.state=?1 AND m.id<?2 AND (m.text LIKE ?3 OR m.aliases LIKE ?3) ORDER BY m.id DESC LIMIT 60",
            params![state, query.before.unwrap_or(i64::MAX), like],
        )
    }
    /// Memories for a question: matching ones first, then the most recent of the rest.
    /// Personal memory is small, so most questions see all of it whatever words they use.
    pub fn relevant_memories(
        &self,
        query: &str,
        historical: bool,
        limit: usize,
    ) -> Result<Vec<Memory>> {
        self.relevant_memories_with(query, None, historical, limit)
    }
    /// As `relevant_memories`, with the question's meaning as a vector: word matches and
    /// meaning matches are fused by rank. Replaced versions come only from word search.
    pub fn relevant_memories_with(
        &self,
        query: &str,
        vector: Option<&[f32]>,
        historical: bool,
        limit: usize,
    ) -> Result<Vec<Memory>> {
        let states = if historical {
            "'active','superseded'"
        } else {
            "'active'"
        };
        let words = if query.is_empty() {
            vec![]
        } else {
            self.rows(
                &format!("SELECT {COLUMNS} FROM memory_search f JOIN memories m ON m.id=f.rowid WHERE memory_search MATCH ? AND m.state IN ({states}) ORDER BY rank LIMIT ?"),
                params![query, limit as i64],
                memory,
            )?
        };
        let mut found = match vector {
            Some(v) => {
                let similar = self.similar_memories(v, limit.min(40))?;
                let ids: Vec<i64> = words.iter().map(|m| m.id).collect();
                let mut fused = vec![];
                for id in crate::embed::fuse(&[&ids, &similar], 60.) {
                    match words.iter().find(|m| m.id == id) {
                        Some(m) => fused.push(m.clone()),
                        None => {
                            fused.extend(self.memories_where("m.id=? AND m.state='active'", [id])?)
                        }
                    }
                }
                fused
            }
            None => words,
        };
        found.truncate(limit);
        let rest = self.memories_where(
            &format!("m.state IN ({states}) ORDER BY m.id DESC LIMIT ?"),
            [limit as i64],
        )?;
        for m in rest {
            if found.len() < limit && found.iter().all(|f| f.id != m.id) {
                found.push(m);
            }
        }
        Ok(found)
    }
    pub fn save_memory(&self, new: &NewMemory) -> Result<i64> {
        if !re(r"^[a-z0-9_.-]{2,80}$").is_match(&new.key)
            || new.quote.chars().count() > 600
            || new.quote.trim().len() < 3
        {
            return Err(anyhow!("Invalid memory."));
        }
        let source = self.message(new.source)?;
        if source.role != Role::User || !source.content.contains(&new.quote) {
            return Err(anyhow!("Memory needs an exact user source."));
        }
        let old = match new.replaces {
            Some(id) => self.memories_where("m.id=? AND m.state='active'", [id])?,
            None => self.memories_where("m.key=? AND m.state='active'", [&new.key])?,
        }
        .pop();
        let value = new
            .value
            .clone()
            .filter(|v| !v.is_empty() && new.quote.contains(v.as_str()))
            .unwrap_or_else(|| new.quote.clone());
        if let Some(old) = &old {
            if old.text == new.quote || old.value.eq_ignore_ascii_case(&value) {
                // The same fact again: one memory, stated in two places.
                self.mark_statement(new.source, &new.quote, &old.value, old.id)?;
                return Ok(old.id);
            }
            if old.source > new.source {
                return Err(anyhow!("A newer memory already exists."));
            }
        }
        // A correction of one attribute (a date, a number) retires only that attribute,
        // and the new memory states the whole updated fact, so unchanged details survive.
        let change = old
            .as_ref()
            .and_then(|o| crate::text::changed_value(&o.quote, &new.quote).map(|c| (o.clone(), c)))
            // Only when the old value holds more than the changed words; else it already is them.
            .filter(|(o, (was, _))| {
                o.value.is_empty() || (o.value != *was && o.value.contains(was.as_str()))
            });
        let mut old = old;
        let mut value = value;
        let mut statement = new.statement.clone();
        if let Some((o, (was, now))) = change {
            let base = if o.statement.contains(&was) {
                &o.statement
            } else {
                &o.quote
            };
            let carried = base.replacen(&was, &now, 1);
            let kept = crate::text::identifiers(&base.replacen(&was, " ", 1));
            let said = crate::text::identifiers(&format!(
                "{} {}",
                new.quote,
                statement.as_deref().unwrap_or_default()
            ));
            if kept.iter().any(|w| !said.contains(w)) && carried.chars().count() <= 300 {
                statement = Some(carried);
            }
            if value == new.quote {
                value = now;
            }
            let mut narrowed = o;
            narrowed.value = was;
            old = Some(narrowed);
        }
        self.atomic(|| {
            let key = old.as_ref().map_or(&new.key, |o| &o.key);
            if let Some(old) = &old {
                if old.value != old.quote {
                    self.db.execute(
                        "UPDATE memories SET value=? WHERE id=?",
                        params![old.value, old.id],
                    )?;
                    self.mark_statement(old.source, &old.quote, &old.value, old.id)?;
                }
                self.settle_spans(old)?;
                self.db.execute(
                    "UPDATE memories SET state=? WHERE id=?",
                    params![MemoryState::Superseded, old.id],
                )?;
            }
            let aliases = new
                .aliases
                .clone()
                .unwrap_or_else(|| key.replace(['_', '.', '-'], " "));
            self.db.execute(
                "INSERT INTO memories(key,text,source,quote,replaces,value,aliases,statement,occurred,updated) VALUES(?1,?2,?3,?2,?4,?5,?6,?7,?8,strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
                params![key, new.quote, new.source, old.as_ref().map(|o| o.id), value, aliases, statement, new.occurred],
            )?;
            let id = self.db.last_insert_rowid();
            self.mark_statement(new.source, &new.quote, &value, id)?;
            self.memory_changed(old.iter().map(|o| o.id))?;
            Ok(id)
        })
    }
    /// The owner's own words replacing a memory, kept in the archive as their source.
    pub fn correct_memory(&self, id: i64, text: &str) -> Result<i64> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 600 {
            return Err(anyhow!("Use 1–600 characters."));
        }
        let old = self.active_memory(id)?;
        self.atomic(|| {
            let source = self.add(
                Role::User,
                &format!("Memory correction: {text}"),
                MessageStatus::Complete,
            )?;
            self.save_memory(&NewMemory {
                key: old.key,
                quote: text.into(),
                source,
                replaces: Some(id),
                ..Default::default()
            })
        })
    }
    /// Keep a statement from history as memory.
    pub fn remember_message(&self, source: i64) -> Result<i64> {
        let quote = truncate(&self.message(source)?.content, 600);
        self.save_memory(&NewMemory {
            key: format!("manual.{source}"),
            quote,
            source,
            ..Default::default()
        })
    }
    /// Forgets every version of one fact, and only the words that stated it.
    pub fn forget(&self, id: i64) -> Result<()> {
        let target = self.active_memory(id)?;
        self.atomic(|| {
            let versions =
                self.memories_where("m.key=? AND m.state!='forgotten'", [&target.key])?;
            for version in &versions {
                self.settle_spans(version)?;
                self.drop_tasks_naming(version)?;
                self.db.execute(
                    "UPDATE memories SET state=?,text='',quote='',value='',aliases='',statement='',occurred=NULL WHERE id=?",
                    params![MemoryState::Forgotten, version.id],
                )?;
            }
            self.memory_changed(versions.iter().map(|v| v.id))
        })
    }
    /// Work built on the old memory notices, and affected summaries are rebuilt.
    fn memory_changed(&self, replaced: impl Iterator<Item = i64>) -> Result<()> {
        self.set("memory_revision", self.revision() + 1)?;
        for memory in replaced {
            for message in self.messages_stating(memory)? {
                self.rebuild_episodes(message)?;
            }
        }
        Ok(())
    }

    // ---- Turns waiting to be learned from ----

    pub fn enqueue(&self, source: i64) -> Result<()> {
        let settings = self.settings();
        if settings.learn && settings.background_models {
            self.db.execute(
                "INSERT OR IGNORE INTO jobs(source,revision) VALUES(?,?)",
                params![source, self.revision()],
            )?;
        }
        Ok(())
    }
    /// The oldest waiting turns, as (user message, reply).
    pub fn pending_turns(&self, limit: i64) -> Result<Vec<(i64, Option<i64>)>> {
        self.rows(
            "SELECT j.source,(SELECT max(t.assistant) FROM turns t WHERE t.user=j.source) FROM jobs j WHERE j.state='pending' ORDER BY j.id LIMIT ?",
            [limit],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    }
    pub fn finish_jobs(&self, sources: &[i64]) -> Result<()> {
        for source in sources {
            self.db.execute(
                "UPDATE jobs SET state='complete' WHERE source=? AND state='pending'",
                [source],
            )?;
        }
        Ok(())
    }
    pub fn fail_jobs(&self, sources: &[i64], reason: &str) -> Result<()> {
        for source in sources {
            self.db.execute(
                "UPDATE jobs SET attempts=attempts+1,error=?1,state=CASE WHEN attempts>=2 THEN 'failed' ELSE state END WHERE source=?2 AND state='pending'",
                params![reason, source],
            )?;
        }
        Ok(())
    }
    pub fn pending_jobs(&self) -> Result<i64> {
        self.number("SELECT count(*) FROM jobs WHERE state='pending'", [])
    }
    pub fn learning_delayed(&self) -> Result<bool> {
        self.exists(
            "SELECT 1 FROM jobs WHERE state='pending' AND attempts>0",
            [],
        )
    }
}
