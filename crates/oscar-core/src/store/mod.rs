//! Local storage. One SQLite file holds the whole relationship.
mod automations;
mod canvas;
mod chats;
mod episodes;
mod memories;
mod messages;
mod migrate;
mod settings;
mod spans;
mod tools;
mod vectors;
mod work;

pub use automations::Finish;
pub use canvas::{Canvas, Version};
pub use chats::{Chat, Project};
pub use episodes::{Episode, Extract};
pub use memories::NewMemory;
pub use settings::{Recall, Settings};
pub use spans::REMOVED;
pub use tools::{ServerForm, ToolCallRecord};
pub use vectors::Unembedded;
pub use work::{WorkChange, WorkRun};

use crate::domain::*;
use anyhow::Result;
use rusqlite::{Connection, Params, Row};
use std::path::Path;

pub struct Store {
    pub db: Connection,
}

impl Store {
    /// The writing connection. Migrates and recovers unfinished work.
    pub fn open(file: &Path) -> Result<Self> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let store = Self::connect(file)?;
        store.migrate(file)?;
        store.recover()?;
        Ok(store)
    }
    /// A second connection so reading history never waits behind a turn.
    pub fn reader(file: &Path) -> Result<Self> {
        let store = Self::connect(file)?;
        store.db.pragma_update(None, "query_only", true)?;
        Ok(store)
    }
    fn connect(file: &Path) -> Result<Self> {
        vectors::register()?;
        let db = Connection::open(file)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        Ok(Self { db })
    }
    fn recover(&self) -> Result<()> {
        Ok(self.db.execute_batch(
            "UPDATE jobs SET state='pending' WHERE state='running';
             UPDATE messages SET status='interrupted' WHERE status='pending';",
        )?)
    }
    pub fn rows<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let mut statement = self.db.prepare_cached(sql)?;
        let rows = statement.query_map(params, read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn row<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Option<T>> {
        Ok(self.rows(sql, params, read)?.into_iter().next())
    }
    pub fn exists(&self, sql: &str, params: impl Params) -> Result<bool> {
        Ok(self.row(sql, params, |_| Ok(()))?.is_some())
    }
    pub fn number(&self, sql: &str, params: impl Params) -> Result<i64> {
        Ok(self.db.query_row(sql, params, |r| r.get(0))?)
    }
    pub fn transaction<T>(&self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        self.db.execute_batch("BEGIN IMMEDIATE")?;
        match f() {
            Ok(v) => {
                self.db.execute_batch("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                let _ = self.db.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }
    /// A transaction, or part of the one already open.
    pub fn atomic<T>(&self, f: impl FnOnce() -> Result<T>) -> Result<T> {
        if self.db.is_autocommit() {
            self.transaction(f)
        } else {
            f()
        }
    }
    /// Advances whenever memory changes, so stale work can notice.
    pub fn revision(&self) -> i64 {
        self.value("memory_revision", 0)
    }
    pub fn next_message_id(&self) -> Result<i64> {
        self.number("SELECT coalesce(max(id),0)+1 FROM messages", [])
    }
    /// Reset Working Context. Original history and personal memory stay.
    pub fn reset_context(&self) -> Result<()> {
        self.transaction(|| {
            self.set(&self.chat_key("context_start"), self.next_message_id()?)?;
            self.db
                .execute("UPDATE tasks SET state=?", [WorkState::Cleared])?;
            Ok(())
        })
    }
    /// Clear Chat. Visual only.
    pub fn clear_display(&self) -> Result<i64> {
        let boundary = self.next_message_id()?;
        self.set(&self.chat_key("display_start"), boundary)?;
        Ok(boundary)
    }
}
