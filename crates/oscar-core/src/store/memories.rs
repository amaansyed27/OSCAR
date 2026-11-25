//! Personal memory: user-stated, source-linked, correctable and forgettable.
use super::Store;
use crate::{
    action::MemoryQuery,
    domain::*,
    text::{re, truncate},
};
use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension, Params, Row};
use std::collections::HashSet;

const COLUMNS: &str = "m.id,m.key,m.text,m.source,m.quote,coalesce(m.value,''),coalesce(m.aliases,''),m.state,m.replaces,m.created,m.updated";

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
    })
}

/// A statement the owner made, ready to become memory.
#[derive(Clone, Debug, Default)]
pub struct NewMemory {
    pub key: String,
    pub quote: String,
    pub source: i64,
    pub replaces: Option<i64>,
    pub value: Option<String>,
    pub aliases: Option<String>,
}

pub fn infer(s: &str) -> String {
    re(r"(?i)(?:prefer|like|drink|allergic to|live in|name is)\s+(.{3,80}?)(?:\s+(?:when|while|instead|for|at work)|[.!;,]|$)")
        .captures(s)
        .map(|c| c[1].trim().to_string())
        .unwrap_or(s.to_string())
}

impl Memory {
    /// The part of the statement that carries the fact.
    pub fn fact(&self) -> String {
        if self.value.is_empty() {
            infer(&self.quote)
        } else {
            self.value.clone()
        }
    }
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
    pub fn memories(&self, query: &MemoryQuery) -> Result<Vec<Memory>> {
        let state = query.state.unwrap_or(MemoryState::Active);
        let like = format!("%{}%", query.search);
        self.memories_where(
            "m.state=?1 AND m.id<?2 AND (m.text LIKE ?3 OR m.aliases LIKE ?3) ORDER BY m.id DESC LIMIT 60",
            params![state, query.before.unwrap_or(i64::MAX), like],
        )
    }
    pub fn recallable_memory(&self, id: i64) -> Result<Option<Memory>> {
        Ok(self
            .memories_where("m.id=? AND m.state!='forgotten'", [id])?
            .pop())
    }
    /// Memories matching the words. Superseded versions join only for questions about the past.
    pub fn matching_memories(
        &self,
        query: &str,
        historical: bool,
        limit: i64,
    ) -> Result<Vec<Memory>> {
        if query.is_empty() {
            return Ok(vec![]);
        }
        let states = if historical {
            "'active','superseded'"
        } else {
            "'active'"
        };
        self.rows(
            &format!("SELECT {COLUMNS} FROM memory_search f JOIN memories m ON m.id=f.rowid WHERE memory_search MATCH ? AND m.state IN ({states}) ORDER BY rank LIMIT ?"),
            params![query, limit],
            memory,
        )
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
            .unwrap_or_else(|| infer(&new.quote));
        if let Some(old) = &old {
            if old.text == new.quote || old.value == value {
                return Ok(old.id);
            }
            if old.source > new.source {
                return Err(anyhow!("A newer memory already exists."));
            }
        }
        self.transaction(|| {
            let key = old.as_ref().map_or(&new.key, |o| &o.key);
            if let Some(old) = &old {
                self.exclude(old, false)?;
                self.db.execute(
                    "UPDATE memories SET state=? WHERE id=?",
                    params![MemoryState::Superseded, old.id],
                )?;
            }
            let aliases = new
                .aliases
                .clone()
                .unwrap_or_else(|| key.replace(['_', '.'], " "));
            self.db.execute(
                "INSERT INTO memories(key,text,source,quote,replaces,value,aliases,updated) VALUES(?1,?2,?3,?2,?4,?5,?6,strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
                params![key, new.quote, new.source, old.as_ref().map(|o| o.id), value, aliases],
            )?;
            let id = self.db.last_insert_rowid();
            self.bump()?;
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
    pub fn forget(&self, id: i64) -> Result<()> {
        let target = self.active_memory(id)?;
        self.transaction(|| {
            for version in self.memories_where("m.key=?", [&target.key])? {
                self.exclude(&version, true)?;
                self.db.execute(
                    "UPDATE memories SET state=?,text='',quote='' WHERE id=?",
                    params![MemoryState::Forgotten, version.id],
                )?;
            }
            self.bump()
        })
    }
    pub(super) fn exclude(&self, m: &Memory, permanent: bool) -> Result<()> {
        let value = m.fact();
        let mut phrases = vec![value.clone()];
        if re(r"(?i)(tea|coffee)$").is_match(&value) {
            phrases.push(value.split_whitespace().next().unwrap_or("").to_owned());
        }
        let mut seen = HashSet::new();
        for p in phrases {
            if p.len() >= 3 && seen.insert(p.clone()) {
                self.db.execute(
                    "INSERT INTO exclusions(memory_key,phrase,source,permanent) VALUES(?,?,?,?)",
                    params![m.key, p, m.source, permanent],
                )?;
            }
        }
        Ok(())
    }
    pub fn excluded_source(&self, source: i64, permanent_only: bool) -> Result<bool> {
        self.exists(
            "SELECT 1 FROM exclusions WHERE source=? AND permanent>=?",
            params![source, permanent_only],
        )
    }
    pub fn safe(&self, text: &str, historical: bool, key: Option<&str>) -> Result<String> {
        let phrases: Vec<String> = self.rows(
            "SELECT phrase FROM exclusions WHERE (?1 IS NULL OR memory_key=?1) AND (permanent=1 OR ?2=0)",
            params![key, historical],
            |r| r.get(0),
        )?;
        let mut text = text.to_owned();
        for p in phrases {
            let escaped = regex::escape(&p);
            let pattern = if p.is_ascii() {
                format!(r"(?i)\b{escaped}\b")
            } else {
                format!("(?i){escaped}")
            };
            text = re(&pattern)
                .replace_all(&text, "[memory omitted]")
                .into_owned();
        }
        Ok(text)
    }
    pub fn safe_message(&self, m: &Message, historical: bool) -> Result<String> {
        let mut text = m.content.clone();
        let spans: Vec<(i64, i64)> = self.rows(
            "SELECT d.first_offset,d.last_offset FROM derived_claims d JOIN memories m ON m.id=d.memory WHERE d.message=? AND (m.state='forgotten' OR (?=0 AND m.state='superseded')) ORDER BY d.first_offset DESC",
            params![m.id, historical],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let mut previous = usize::MAX;
        for (first, last) in spans {
            let (first, last) = (first as usize, last as usize);
            let units: Vec<u16> = text.encode_utf16().collect();
            if last <= previous && first <= last && last <= units.len() {
                let a = String::from_utf16_lossy(&units[..first]);
                let b = String::from_utf16_lossy(&units[last..]);
                text = format!("{a}[memory omitted]. {b}");
                previous = first;
            }
        }
        self.safe(&text, historical, None)
    }

    // ---- Background learning queue ----

    pub fn enqueue(&self, source: i64) -> Result<()> {
        if self.settings().learn {
            self.db.execute(
                "INSERT OR IGNORE INTO jobs(source,revision) VALUES(?,?)",
                params![source, self.revision()],
            )?;
        }
        Ok(())
    }
    /// Claims the next learning job, moving it to the current memory revision.
    pub fn claim_job(&self) -> Result<Option<Job>> {
        let job = self
            .db
            .query_row(
                "SELECT id,source,revision FROM jobs WHERE state='pending' AND attempts<3 ORDER BY id LIMIT 1",
                [],
                |r| Ok(Job { id: r.get(0)?, source: r.get(1)?, revision: r.get(2)? }),
            )
            .optional()?;
        let Some(mut job) = job else { return Ok(None) };
        let revision = self.revision();
        if job.revision != revision {
            let text = &self.message(job.source)?.content;
            if self.excluded_source(job.source, false)?
                || crate::text::clean(&self.safe(text, false, None)?).len() < 3
            {
                self.db
                    .execute("UPDATE jobs SET state='stale' WHERE id=?", [job.id])?;
                return Ok(None);
            }
            job.revision = revision;
        }
        self.db.execute(
            "UPDATE jobs SET state='running',revision=? WHERE id=?",
            [revision, job.id],
        )?;
        Ok(Some(job))
    }
    pub fn finish_job(&self, job: &Job, applied: bool) -> Result<()> {
        self.db.execute(
            "UPDATE jobs SET state=? WHERE id=? AND state!='disabled'",
            params![if applied { "complete" } else { "stale" }, job.id],
        )?;
        if applied {
            self.db.execute(
                "UPDATE jobs SET revision=? WHERE state='pending' AND revision=?",
                [self.revision(), job.revision],
            )?;
        }
        Ok(())
    }
    /// Being interrupted costs nothing; failing uses one of three attempts.
    pub fn release_job(&self, job: &Job, failed: bool) -> Result<()> {
        self.db.execute(
            "UPDATE jobs SET state='pending',attempts=attempts+?,error=? WHERE id=? AND state!='disabled'",
            params![failed, failed.then_some("Provider memory update failed"), job.id],
        )?;
        Ok(())
    }
    pub fn pending_jobs(&self) -> Result<i64> {
        self.number(
            "SELECT count(*) FROM jobs WHERE state IN ('pending','running')",
            [],
        )
    }
    pub fn learning_delayed(&self) -> Result<bool> {
        self.exists(
            "SELECT 1 FROM jobs WHERE state='pending' AND attempts>0",
            [],
        )
    }
}
