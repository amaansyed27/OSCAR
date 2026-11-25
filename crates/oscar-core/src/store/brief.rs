//! The current state of the owner's work: a short brief for continuing, not a story of
//! what happened. Replaced as conversation moves on; every line keeps its sources.
use super::{Extract, Store};
use anyhow::Result;
use rusqlite::params;

impl Store {
    pub fn brief(&self) -> Result<Vec<Extract>> {
        self.rows(
            "SELECT kind,text,sources FROM brief ORDER BY id",
            [],
            super::episodes::extract,
        )
    }
    pub fn set_brief(&self, items: &[Extract]) -> Result<()> {
        self.atomic(|| {
            self.db.execute("DELETE FROM brief", [])?;
            for item in items {
                self.db.execute(
                    "INSERT INTO brief(kind,text,sources) VALUES(?,?,?)",
                    params![item.kind, item.text, serde_json::to_string(&item.sources)?],
                )?;
            }
            Ok(())
        })
    }
    /// Words a finished turn can be found by, beyond the words in it.
    pub fn set_terms(&self, message: i64, terms: &str) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO round_terms(message,terms) VALUES(?,?)",
            params![message, terms],
        )?;
        Ok(())
    }
    /// Removes what was derived from a message whose words are now hidden.
    pub(super) fn drop_derived(&self, message: i64) -> Result<()> {
        self.db
            .execute("DELETE FROM round_terms WHERE message=?", [message])?;
        // A brief line may rest on several messages; any hidden one removes it.
        self.db.execute(
            "DELETE FROM brief WHERE EXISTS(SELECT 1 FROM json_each(brief.sources) WHERE value=?)",
            [message],
        )?;
        self.rebuild_episodes(message)
    }
}
