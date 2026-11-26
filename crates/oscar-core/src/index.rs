//! Keeps the semantic index current and embeds questions. Embedding never holds the
//! database lock, and a missing or failing embedder only means recall by words.
use crate::{embed::Shared, runtime::Runtime};
use anyhow::Result;
use std::time::Duration;

/// Longest a question waits for its vector before recall goes ahead with words alone.
const QUERY_WAIT: Duration = Duration::from_millis(1500);
/// Texts embedded per batch.
const BATCH: i64 = 64;

impl Runtime {
    /// Chooses the embedder. A different model rebuilds the index; None removes it.
    pub async fn set_embedder(&self, embedder: Option<Shared>) -> Result<()> {
        match &embedder {
            Some(e) => {
                let (id, dims) = (e.id(), e.dims());
                self.db(move |s| s.use_vectors(&id, dims)).await?
            }
            None => self.db(|s| s.drop_vectors()).await?,
        }
        *self.embedder.lock().unwrap() = embedder;
        Ok(())
    }
    fn embedder(&self) -> Option<Shared> {
        self.embedder.lock().unwrap().clone()
    }
    /// The text's meaning as a vector, or None if no embedder answers in time.
    pub async fn meaning(&self, text: &str) -> Option<Vec<f32>> {
        let embedder = self.embedder()?;
        let text = vec![text.to_owned()];
        let job = tokio::task::spawn_blocking(move || embedder.embed(&text));
        match tokio::time::timeout(QUERY_WAIT, job).await {
            Ok(Ok(Ok(mut v))) => v.pop(),
            _ => None,
        }
    }
    /// Embeds whatever has no vector yet. Returns how many vectors were stored.
    pub async fn index_now(&self) -> Result<usize> {
        let Some(embedder) = self.embedder() else {
            return Ok(0);
        };
        let mut stored = 0;
        loop {
            let pending = self.read(|s| s.unembedded(BATCH)).await?;
            if pending.is_empty() {
                return Ok(stored);
            }
            let e = embedder.clone();
            let (memories, points) = tokio::task::spawn_blocking(move || -> Result<_> {
                let embed = |items: Vec<(i64, String)>| -> Result<Vec<(i64, String, Vec<f32>)>> {
                    if items.is_empty() {
                        return Ok(vec![]);
                    }
                    let texts: Vec<String> = items.iter().map(|i| i.1.clone()).collect();
                    let vectors = e.embed(&texts)?;
                    Ok(items
                        .into_iter()
                        .zip(vectors)
                        .map(|((id, t), v)| (id, t, v))
                        .collect())
                };
                Ok((embed(pending.memories)?, embed(pending.points)?))
            })
            .await??;
            let model = embedder.id();
            let wanted = memories.len() + points.len();
            let n = self
                .db(move |s| s.put_vectors(&model, &memories, &points))
                .await?;
            stored += n;
            if n < wanted {
                // Something changed underneath; the next pass picks up what is still current.
                return Ok(stored);
            }
        }
    }
}
