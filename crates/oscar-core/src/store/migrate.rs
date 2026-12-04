//! Schema upgrades. An existing database is copied aside before it changes.
use super::Store;
use anyhow::Result;
use std::path::Path;

const VERSION: i64 = 6;

impl Store {
    pub(super) fn migrate(&self, file: &Path) -> Result<()> {
        let version = self.number("PRAGMA user_version", [])?;
        if version < VERSION && self.has_table("messages")? {
            let backup = file.with_extension(format!("before-v{VERSION}.sqlite"));
            if !backup.exists() {
                self.db
                    .backup("main", backup, None::<fn(rusqlite::backup::Progress)>)?;
            }
        }
        self.db.execute_batch(include_str!("../schema.sql"))?;
        self.db
            .execute_batch(include_str!("../providers/providers.sql"))?;
        for column in ["value", "aliases", "updated", "statement", "occurred"] {
            self.add_column("memories", column, "TEXT")?;
        }
        self.add_column("cloud_credentials", "last_used", "TEXT")?;
        self.add_column("cloud_credentials", "last_check", "INTEGER")?;
        self.add_column("cloud_credentials", "last_check_status", "TEXT")?;
        self.add_column(
            "cloud_credentials",
            "free_account",
            "INTEGER NOT NULL DEFAULT 0",
        )?;
        self.add_column("spans", "part", "TEXT NOT NULL DEFAULT 'quote'")?;
        // v6: an item OSCAR posted on its own (an automation run) says so.
        self.add_column("messages", "origin", "TEXT")?;
        self.add_column("superseded", "kind", "TEXT NOT NULL DEFAULT 'edit'")?;
        // Slice 07: a made thing's own name (empty until it is filed) and its project (Slice 08).
        self.add_column("artifacts", "name", "TEXT")?;
        self.add_column("artifacts", "project", "TEXT")?;
        // Slice 08: every message belongs to a chat (0 is home); automations to a project.
        self.add_column("messages", "chat", "INTEGER NOT NULL DEFAULT 0")?;
        self.db.execute_batch("CREATE INDEX IF NOT EXISTS message_chat ON messages(chat,id)")?;
        self.add_column("automations", "project", "INTEGER")?;
        // Slice 09: whose an account is, and the owner's own label for it.
        self.add_column("accounts", "role", "TEXT NOT NULL DEFAULT ''")?;
        self.add_column("accounts", "own_label", "TEXT NOT NULL DEFAULT ''")?;
        self.fold_fallbacks()?;
        if version < VERSION {
            self.transaction(|| {
                if version < 4 {
                    self.db.execute_batch(include_str!("search.sql"))?;
                    self.carry_forward()?;
                }
                // v5: measured without benefit, so no longer kept.
                self.db.execute_batch(
                    "DROP TABLE IF EXISTS brief; DROP TRIGGER IF EXISTS round_search_insert; DROP TRIGGER IF EXISTS round_search_delete; DROP TABLE IF EXISTS round_search; DROP TABLE IF EXISTS round_terms;",
                )?;
                // v5: corrections hide only the value they replace.
                for m in
                    self.memories_where("m.quote!='' AND m.value!='' AND m.value!=m.quote", [])?
                {
                    for message in self.messages_stating(m.id)? {
                        self.mark_statement(message, &m.quote, &m.value, m.id)?;
                    }
                }
                self.db
                    .execute_batch(&format!("PRAGMA user_version={VERSION}"))?;
                Ok(())
            })?;
        }
        Ok(())
    }
    /// Brings memory, work and summaries from v0.3 into exact records.
    fn carry_forward(&self) -> Result<()> {
        for m in self.memories_where("m.quote!=''", [])? {
            self.mark_text(m.source, &m.quote, m.id)?;
        }
        if self.has_table("exclusions")? {
            // Forgotten text was blanked; its phrase says which sentence stated it.
            let phrases: Vec<(i64, i64, String)> = self.rows(
                "SELECT m.id,m.source,e.phrase FROM memories m JOIN exclusions e ON e.memory_key=m.key AND e.source=m.source AND e.permanent=1 WHERE m.state='forgotten'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            for (memory, source, phrase) in phrases {
                let content = self.message(source)?.content;
                for (first, last) in crate::text::sentences(&content) {
                    if content[first..last].contains(&phrase) {
                        self.mark_span(source, first, last, memory)?;
                    }
                }
            }
        }
        if self.has_table("derived_claims")? {
            let claims: Vec<(i64, i64, i64, i64)> = self.rows(
                "SELECT message,first_offset,last_offset,memory FROM derived_claims",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
            for (message, first, last, memory) in claims {
                let content = self.message(message)?.content;
                if let (Some(a), Some(b)) = (utf16(&content, first), utf16(&content, last)) {
                    self.mark_span(message, a, b, memory)?;
                }
            }
        }
        self.db.execute(
            "UPDATE memories SET text='',quote='',value='',aliases='' WHERE state='forgotten'",
            [],
        )?;
        if self.has_table("working")? {
            self.add_column("working", "resolved_source", "INTEGER")?;
            self.db.execute(
                "INSERT INTO tasks(text,source,state,resolved_source) SELECT quote,source,state,resolved_source FROM working",
                [],
            )?;
        }
        if self.has_table("summaries")? {
            let covered: Vec<(i64, i64)> = self.rows(
                "SELECT first_source,last_source FROM summaries ORDER BY id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            for (first, last) in covered {
                self.add_episode(first, last)?;
            }
        }
        // Their contents now live in exact records. Keeping them would keep forgotten words.
        for old in [
            "exclusions",
            "derived_claims",
            "working",
            "summaries",
            "summary_fts",
            "suppressed",
            "history_links",
            "recall_links",
        ] {
            self.db
                .execute_batch(&format!("DROP TABLE IF EXISTS {old}"))?;
        }
        Ok(())
    }
    fn has_table(&self, name: &str) -> Result<bool> {
        self.exists("SELECT 1 FROM sqlite_master WHERE name=?", [name])
    }
    fn add_column(&self, table: &str, column: &str, kind: &str) -> Result<()> {
        let present = self.exists(
            &format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name=?"),
            [column],
        )?;
        if !present {
            self.db
                .execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"))?;
        }
        Ok(())
    }
}

/// The byte offset of a UTF-16 offset, as v0.3 stored them.
fn utf16(text: &str, offset: i64) -> Option<usize> {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units == offset {
            return Some(at);
        }
        units += c.len_utf16() as i64;
    }
    (units == offset).then_some(text.len())
}
