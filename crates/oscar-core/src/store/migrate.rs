//! Schema upgrades. An existing database is copied aside before it changes.
use super::Store;
use crate::domain::MemoryState;
use anyhow::Result;
use std::path::Path;

impl Store {
    pub(super) fn migrate(&self, file: &Path) -> Result<()> {
        self.back_up(file, "messages", "before-tauri.sqlite")?;
        self.back_up(file, "cloud_providers", "before-slice02.sqlite")?;
        self.db.execute_batch(include_str!("../schema.sql"))?;
        for column in ["value", "aliases", "updated"] {
            self.add_column("memories", column, "TEXT")?;
        }
        self.add_column(
            "working",
            "resolved_source",
            "INTEGER REFERENCES messages(id)",
        )?;
        self.db.execute_batch(
            "CREATE VIRTUAL TABLE IF NOT EXISTS memory_search USING fts5(text,aliases,tokenize='porter unicode61');
             CREATE TRIGGER IF NOT EXISTS memory_search_insert AFTER INSERT ON memories BEGIN
               INSERT INTO memory_search(rowid,text,aliases) VALUES(new.id,new.text,new.aliases); END;
             CREATE TRIGGER IF NOT EXISTS memory_search_update AFTER UPDATE OF text,aliases ON memories BEGIN
               DELETE FROM memory_search WHERE rowid=old.id;
               INSERT INTO memory_search(rowid,text,aliases) VALUES(new.id,new.text,new.aliases); END;",
        )?;
        if !self.exists("SELECT 1 FROM memory_search LIMIT 1", [])? {
            self.db.execute_batch(
                "INSERT INTO memory_search(rowid,text,aliases) SELECT id,text,coalesce(aliases,key) FROM memories",
            )?;
        }
        if self.number("PRAGMA user_version", [])? < 2 {
            for memory in self.memories_where("state!='active'", [])? {
                self.exclude(&memory, memory.state == MemoryState::Forgotten)?;
            }
        }
        if self.number("PRAGMA user_version", [])? < 3 {
            self.db.execute_batch("PRAGMA user_version=3")?;
        }
        self.db
            .execute_batch(include_str!("../providers/providers.sql"))?;
        Ok(())
    }
    /// Copy the database once, before the first upgrade that needs it.
    fn back_up(&self, file: &Path, present: &str, name: &str) -> Result<()> {
        let table = "SELECT 1 FROM sqlite_master WHERE name=?";
        let existing = self.exists(table, ["messages"])?;
        // The first backup precedes any upgrade; later ones precede their own table.
        let due = existing && (present == "messages" || !self.exists(table, [present])?);
        let backup = file.with_extension(name);
        if due && !backup.exists() {
            self.db
                .backup("main", backup, None::<fn(rusqlite::backup::Progress)>)?;
        }
        Ok(())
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
