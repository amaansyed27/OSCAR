//! Keeps the semantic index current and embeds questions. Embedding never holds the
//! database lock, and a missing or failing embedder only means recall by words.
use crate::{embed::Shared, runtime::Runtime};
use anyhow::Result;
use std::time::Duration;

/// Longest a question waits for its vector before recall goes ahead with words alone.
const QUERY_WAIT: Duration = Duration::from_millis(1500);
/// Texts embedded per batch.
const BATCH: i64 = 64;
/// Longest one batch may take before indexing gives up until the next pass.
const BATCH_WAIT: Duration = Duration::from_secs(20);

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
    /// Loads the local model from `dir` if it is there. Without it, recall uses words
    /// alone and Settings says why; a model that fails to load never stops OSCAR opening.
    pub async fn load_local_model(&self, dir: std::path::PathBuf) {
        let folder = dir.display().to_string();
        let megabytes = std::fs::read_dir(&dir)
            .map(|d| {
                d.flatten()
                    .filter_map(|f| f.metadata().ok())
                    .map(|m| m.len())
                    .sum::<u64>()
            })
            .unwrap_or(0) as f64
            / 1_000_000.;
        let problem = if !dir.join("model.safetensors").exists() {
            "Not downloaded.".to_owned()
        } else {
            match tokio::task::spawn_blocking(move || crate::embed::Model2Vec::load(&dir)).await {
                Ok(Ok(model)) => match self.set_embedder(Some(std::sync::Arc::new(model))).await {
                    Ok(()) => String::new(),
                    Err(e) => e.to_string(),
                },
                Ok(Err(e)) => format!("Could not load: {e}"),
                Err(e) => format!("Could not load: {e}"),
            }
        };
        *self.model_source.lock().unwrap() = (folder, megabytes, problem);
        let _ = self.index_now().await;
        // The window read Settings before the model was ready; let it read again.
        self.emit(crate::event::Event::Memory);
    }
    pub(crate) async fn recall_status(&self) -> crate::store::Recall {
        let (folder, megabytes, problem) = self.model_source.lock().unwrap().clone();
        let model = self.embedder().map(|e| e.id()).unwrap_or_default();
        let memories_indexed = self.read(|s| Ok(s.vector_counts()?.0)).await.unwrap_or(0);
        crate::store::Recall {
            model,
            folder,
            megabytes: (megabytes * 10.).round() / 10.,
            problem,
            memories_indexed,
        }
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
            let job = tokio::task::spawn_blocking(move || -> Result<_> {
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
            });
            // A hung model must not hold up learning and compaction, which run after this.
            let (memories, points) = tokio::time::timeout(BATCH_WAIT, job)
                .await
                .map_err(|_| anyhow::anyhow!("The embedding model stopped answering."))???;
            let model = embedder.id();
            let wanted = memories.len() + points.len();
            let n = self
                .db(move |s| s.put_vectors(&model, &memories, &points))
                .await?;
            stored += n;
            if n > 0 {
                // Settings shows how many memories are indexed.
                self.emit(crate::event::Event::Memory);
            }
            if n < wanted {
                // Something changed underneath; the next pass picks up what is still current.
                return Ok(stored);
            }
        }
    }
}
