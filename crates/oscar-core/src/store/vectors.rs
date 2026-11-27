//! Semantic vectors for memories and compacted points, in sqlite-vec tables.
//! Only active memories have vectors: a corrected or forgotten fact loses its vector in
//! the same write that retires it, and every lookup re-checks that the memory is active.
use super::Store;
use crate::embed::blob;
use anyhow::{anyhow, Result};
use rusqlite::params;
use std::sync::Once;

/// Loads sqlite-vec into every SQLite connection this process opens.
/// Without it the vector triggers would fail every memory write, so opening fails instead.
pub(super) fn register() -> Result<()> {
    static ONCE: Once = Once::new();
    static CODE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    ONCE.call_once(|| unsafe {
        // sqlite-vec's documented way to load itself into rusqlite connections.
        #[allow(clippy::missing_transmute_annotations)]
        let code = rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
            sqlite_vec::sqlite3_vec_init as *const (),
        )));
        CODE.store(code, std::sync::atomic::Ordering::SeqCst);
    });
    match CODE.load(std::sync::atomic::Ordering::SeqCst) {
        rusqlite::ffi::SQLITE_OK => Ok(()),
        code => Err(anyhow!(
            "SQLite could not load vector search (code {code})."
        )),
    }
}

/// What to embed next: (memory or point id, text).
pub struct Unembedded {
    pub memories: Vec<(i64, String)>,
    pub points: Vec<(i64, String)>,
}

impl Unembedded {
    pub fn is_empty(&self) -> bool {
        self.memories.is_empty() && self.points.is_empty()
    }
}

/// Text a memory is found by: its self-contained statement, else its quote, with aliases.
const MEMORY_TEXT: &str =
    "trim(coalesce(nullif(m.statement,''),m.text) || ' ' || coalesce(m.aliases,''))";

impl Store {
    /// The model the vectors were made with, if any.
    pub fn vector_model(&self) -> Option<(String, usize)> {
        let id = self.get("vector_model", "");
        let dims = self.value("vector_dims", 0usize);
        (!id.is_empty() && dims > 0 && self.vectors_ready()).then_some((id, dims))
    }
    fn vectors_ready(&self) -> bool {
        self.exists(
            "SELECT 1 FROM sqlite_master WHERE name='memory_vectors'",
            [],
        )
        .unwrap_or(false)
    }
    /// Prepares tables for one model. A different model starts the index again.
    pub fn use_vectors(&self, model: &str, dims: usize) -> Result<()> {
        if self
            .vector_model()
            .is_some_and(|(m, d)| m == model && d == dims)
        {
            return Ok(());
        }
        if dims == 0 || dims > 4096 {
            return Err(anyhow!("Unsupported vector size {dims}."));
        }
        self.transaction(|| {
            self.drop_vector_tables()?;
            self.db.execute_batch(&format!(
                "CREATE VIRTUAL TABLE memory_vectors USING vec0(embedding float[{dims}] distance_metric=cosine);
                 CREATE VIRTUAL TABLE point_vectors USING vec0(embedding float[{dims}] distance_metric=cosine);
                 CREATE TRIGGER memory_vector_retire AFTER UPDATE OF state ON memories WHEN new.state!='active' BEGIN
                   DELETE FROM memory_vectors WHERE rowid=old.id; END;
                 CREATE TRIGGER memory_vector_reword AFTER UPDATE OF text,statement,aliases ON memories BEGIN
                   DELETE FROM memory_vectors WHERE rowid=old.id; END;
                 CREATE TRIGGER point_vector_delete AFTER DELETE ON episode_items BEGIN
                   DELETE FROM point_vectors WHERE rowid=old.id; END;"
            ))?;
            self.set("vector_model", model)?;
            self.set("vector_dims", dims)
        })
    }
    /// Removes the semantic index entirely; recall goes back to words alone.
    pub fn drop_vectors(&self) -> Result<()> {
        self.transaction(|| {
            self.drop_vector_tables()?;
            self.set("vector_model", "")
        })
    }
    fn drop_vector_tables(&self) -> Result<()> {
        Ok(self.db.execute_batch(
            "DROP TRIGGER IF EXISTS memory_vector_retire;
             DROP TRIGGER IF EXISTS memory_vector_reword;
             DROP TRIGGER IF EXISTS point_vector_delete;
             DROP TABLE IF EXISTS memory_vectors;
             DROP TABLE IF EXISTS point_vectors;",
        )?)
    }
    /// Active memories and compacted points that have no vector yet.
    pub fn unembedded(&self, limit: i64) -> Result<Unembedded> {
        if self.vector_model().is_none() {
            return Ok(Unembedded {
                memories: vec![],
                points: vec![],
            });
        }
        let memories = self.rows(
            &format!("SELECT m.id,{MEMORY_TEXT} FROM memories m WHERE m.state='active' AND m.id NOT IN (SELECT rowid FROM memory_vectors) ORDER BY m.id LIMIT ?"),
            [limit],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let points = self.rows(
            "SELECT i.id,i.text FROM episode_items i WHERE i.text!='' AND i.id NOT IN (SELECT rowid FROM point_vectors) ORDER BY i.id LIMIT ?",
            [limit],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(Unembedded { memories, points })
    }
    /// Stores vectors made outside the lock, but only for text that is still current:
    /// a memory forgotten or reworded while it was being embedded gets no vector.
    pub fn put_vectors(
        &self,
        model: &str,
        memories: &[(i64, String, Vec<f32>)],
        points: &[(i64, String, Vec<f32>)],
    ) -> Result<usize> {
        self.transaction(|| {
            if self.vector_model().is_none_or(|(m, _)| m != model) {
                return Ok(0);
            }
            let mut stored = 0;
            for (id, text, v) in memories {
                let current: Option<String> = self.row(
                    &format!(
                        "SELECT {MEMORY_TEXT} FROM memories m WHERE m.id=? AND m.state='active'"
                    ),
                    [id],
                    |r| r.get(0),
                )?;
                if current.as_deref() == Some(text.as_str()) {
                    self.db
                        .execute("DELETE FROM memory_vectors WHERE rowid=?", [id])?;
                    self.db.execute(
                        "INSERT INTO memory_vectors(rowid,embedding) VALUES(?,?)",
                        params![id, blob(v)],
                    )?;
                    stored += 1;
                }
            }
            for (id, text, v) in points {
                let current: Option<String> =
                    self.row("SELECT text FROM episode_items WHERE id=?", [id], |r| {
                        r.get(0)
                    })?;
                if current.as_deref() == Some(text.as_str()) {
                    self.db
                        .execute("DELETE FROM point_vectors WHERE rowid=?", [id])?;
                    self.db.execute(
                        "INSERT INTO point_vectors(rowid,embedding) VALUES(?,?)",
                        params![id, blob(v)],
                    )?;
                    stored += 1;
                }
            }
            Ok(stored)
        })
    }
    /// Active memories nearest in meaning, best first.
    pub fn similar_memories(&self, query: &[f32], k: usize) -> Result<Vec<i64>> {
        if !self.vectors_match(query) {
            return Ok(vec![]);
        }
        self.rows(
            "SELECT v.rowid FROM memory_vectors v JOIN memories m ON m.id=v.rowid
             WHERE v.embedding MATCH ?1 AND k=?2 AND m.state='active' ORDER BY v.distance",
            params![blob(query), k as i64],
            |r| r.get(0),
        )
    }
    /// Compacted points nearest in meaning, best first.
    pub fn similar_points(&self, query: &[f32], k: usize) -> Result<Vec<i64>> {
        if !self.vectors_match(query) {
            return Ok(vec![]);
        }
        self.rows(
            "SELECT rowid FROM point_vectors WHERE embedding MATCH ?1 AND k=?2 ORDER BY distance",
            params![blob(query), k as i64],
            |r| r.get(0),
        )
    }
    fn vectors_match(&self, query: &[f32]) -> bool {
        self.vector_model().is_some_and(|(_, d)| d == query.len())
    }
    /// Count of stored vectors, for diagnostics and the benchmark's index size.
    pub fn vector_counts(&self) -> Result<(i64, i64)> {
        if !self.vectors_ready() {
            return Ok((0, 0));
        }
        Ok((
            self.number("SELECT count(*) FROM memory_vectors", [])?,
            self.number("SELECT count(*) FROM point_vectors", [])?,
        ))
    }
}
