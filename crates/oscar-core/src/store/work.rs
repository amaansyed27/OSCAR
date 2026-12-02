//! Work mode's records: a chat's work folder, what changed in it and the commands run there.
use super::Store;
use anyhow::Result;
use rusqlite::params;
use serde::Serialize;

/// One file change in a work folder. `before` is None for a new file, `after` None for a
/// removed one; text only (a binary change keeps both None and says so in `path`).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkChange {
    pub id: i64,
    pub path: String,
    pub before: Option<String>,
    pub after: Option<String>,
    pub by: String,
    pub created: String,
}

/// One command run in a work folder, by OSCAR or the owner.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRun {
    pub id: i64,
    pub command: String,
    pub by: String,
    /// "box" (the OSCAR Box, on a copy) or "here" (natively, under Full access).
    pub place: String,
    pub exit: Option<i64>,
    pub output: String,
    pub created: String,
}

impl Store {
    /// The folder a chat works in: its own, else its project's. Home has none.
    pub fn work_folder(&self, chat: i64) -> Result<Option<String>> {
        if chat == 0 {
            return Ok(None);
        }
        let folder: Option<String> = self.row(
            "SELECT CASE WHEN c.folder!='' THEN c.folder ELSE COALESCE(p.folder,'') END FROM chats c LEFT JOIN projects p ON p.id=c.project WHERE c.id=?",
            [chat],
            |r| r.get(0),
        )?;
        Ok(folder.filter(|f| !f.is_empty()))
    }
    pub fn record_change(&self, chat: i64, path: &str, before: Option<&str>, after: Option<&str>, by: &str, turn: Option<i64>) -> Result<i64> {
        self.db.execute(
            "INSERT INTO work_changes(chat,path,before,after,by,turn) VALUES(?,?,?,?,?,?)",
            params![chat, path, before, after, by, turn],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn work_changes(&self, chat: i64, limit: i64) -> Result<Vec<WorkChange>> {
        self.rows(
            "SELECT id,path,before,after,by,created FROM work_changes WHERE chat=? ORDER BY id DESC LIMIT ?",
            params![chat, limit],
            |r| Ok(WorkChange { id: r.get(0)?, path: r.get(1)?, before: r.get(2)?, after: r.get(3)?, by: r.get(4)?, created: r.get(5)? }),
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn record_run(&self, chat: i64, command: &str, by: &str, place: &str, exit: Option<i32>, output: &str, turn: Option<i64>) -> Result<i64> {
        self.db.execute(
            "INSERT INTO work_runs(chat,command,by,place,exit,output,turn) VALUES(?,?,?,?,?,?,?)",
            params![chat, command, by, place, exit, output, turn],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn work_runs(&self, chat: i64, limit: i64) -> Result<Vec<WorkRun>> {
        let mut runs = self.rows(
            "SELECT id,command,by,place,exit,output,created FROM work_runs WHERE chat=? ORDER BY id DESC LIMIT ?",
            params![chat, limit],
            |r| Ok(WorkRun { id: r.get(0)?, command: r.get(1)?, by: r.get(2)?, place: r.get(3)?, exit: r.get(4)?, output: r.get(5)?, created: r.get(6)? }),
        )?;
        runs.reverse();
        Ok(runs)
    }
    /// Notes a file the chat read, for the side panel.
    pub fn touch(&self, chat: i64, path: &str, how: &str) -> Result<()> {
        self.db.execute("INSERT INTO work_touched(chat,path,how) VALUES(?,?,?)", params![chat, path, how])?;
        Ok(())
    }
    /// Every file the chat read or changed, newest first, each once: (path, how, when).
    pub fn touched(&self, chat: i64, limit: i64) -> Result<Vec<(String, String, String)>> {
        self.rows(
            "SELECT path, how, MAX(created) AS at FROM (SELECT path, how, created FROM work_touched WHERE chat=?1 UNION ALL SELECT path, 'changed', created FROM work_changes WHERE chat=?1) GROUP BY path ORDER BY at DESC LIMIT ?2",
            params![chat, limit],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
    }
}
