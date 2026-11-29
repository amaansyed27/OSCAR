//! The canvas: a piece of a reply (code, a draft) opened beside the conversation to edit.
//! Every save is a new version; restoring copies an old one forward, so nothing is lost.
use super::Store;
use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

/// Large enough for a long document, small enough to keep the database lean.
const MAX_BYTES: usize = 400_000;

#[derive(Debug, Serialize)]
pub struct Canvas {
    pub id: i64,
    pub reply: i64,
    pub title: String,
    pub lang: String,
    /// Newest first.
    pub versions: Vec<Version>,
}

#[derive(Debug, Serialize)]
pub struct Version {
    pub id: i64,
    pub content: String,
    pub note: String,
    pub at: String,
}

impl Store {
    /// The canvas for this piece of a reply, made with its first version if it is new.
    pub fn canvas_open(
        &self,
        reply: i64,
        title: &str,
        lang: &str,
        content: &str,
    ) -> Result<Canvas> {
        if content.len() > MAX_BYTES {
            return Err(anyhow!("That is too long to open in the canvas."));
        }
        let title = title.trim().chars().take(120).collect::<String>();
        let found: Option<i64> = self
            .db
            .query_row(
                "SELECT id FROM canvases WHERE reply=? AND title=?",
                params![reply, title],
                |r| r.get(0),
            )
            .optional()?;
        let id = match found {
            Some(id) => id,
            None => self.transaction(|| {
                self.db.execute(
                    "INSERT INTO canvases(reply,title,lang) VALUES(?,?,?)",
                    params![reply, title, lang],
                )?;
                let id = self.db.last_insert_rowid();
                self.canvas_save(id, content, "From the reply")?;
                Ok(id)
            })?,
        };
        self.canvas(id)
    }
    pub fn canvas(&self, id: i64) -> Result<Canvas> {
        let (reply, title, lang) = self.db.query_row(
            "SELECT reply,title,lang FROM canvases WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let mut q = self.db.prepare(
            "SELECT id,content,note,at FROM canvas_versions WHERE canvas=? ORDER BY id DESC",
        )?;
        let versions = q
            .query_map([id], |r| {
                Ok(Version {
                    id: r.get(0)?,
                    content: r.get(1)?,
                    note: r.get(2)?,
                    at: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Canvas {
            id,
            reply,
            title,
            lang,
            versions,
        })
    }
    /// A new version, unless it is the same as the newest.
    pub fn canvas_save(&self, canvas: i64, content: &str, note: &str) -> Result<i64> {
        if content.len() > MAX_BYTES {
            return Err(anyhow!("That is too long to keep in the canvas."));
        }
        let newest: Option<(i64, String)> = self
            .db
            .query_row(
                "SELECT id,content FROM canvas_versions WHERE canvas=? ORDER BY id DESC LIMIT 1",
                [canvas],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((id, same)) = newest {
            if same == content {
                return Ok(id);
            }
        }
        let note = note.trim().chars().take(120).collect::<String>();
        self.db.execute(
            "INSERT INTO canvas_versions(canvas,content,note) VALUES(?,?,?)",
            params![canvas, content, note],
        )?;
        Ok(self.db.last_insert_rowid())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_kept_and_a_repeat_save_is_not_a_new_version() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(&dir.path().join("oscar.db")).unwrap();
        let c = s.canvas_open(1, "main.py", "python", "print(1)").unwrap();
        assert_eq!(c.versions.len(), 1);
        s.canvas_save(c.id, "print(2)", "Edited").unwrap();
        s.canvas_save(c.id, "print(2)", "Edited").unwrap();
        // Restore copies the first version forward.
        s.canvas_save(c.id, "print(1)", "Restored version 1")
            .unwrap();
        let again = s.canvas_open(1, "main.py", "python", "ignored").unwrap();
        let texts: Vec<_> = again.versions.iter().map(|v| v.content.as_str()).collect();
        assert_eq!(texts, ["print(1)", "print(2)", "print(1)"]);
        assert_eq!(again.versions[0].note, "Restored version 1");
    }
}
