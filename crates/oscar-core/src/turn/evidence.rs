//! Evidence: documents, pictures, the web and explicit memory changes.
use super::{stopped, Gathered, Intake, Plan};
use crate::{
    documents,
    event::Event,
    providers::{adapters, research},
    runtime::Runtime,
    text::re,
};
use anyhow::{anyhow, Result};
use serde::Serialize;
use tokio_util::sync::CancellationToken;

/// What the vision helper reported seeing.
#[derive(Clone, Serialize)]
pub struct Visual {
    pub observations: String,
    pub files: Vec<String>,
    #[serde(skip)]
    pub activity: VisionActivity,
}

#[derive(Clone, Serialize)]
pub struct VisionActivity {
    pub provider: String,
    pub model: String,
    pub views: usize,
}

#[derive(Clone, Serialize)]
pub struct MemoryUpdate {
    pub changed: bool,
}

impl Runtime {
    /// Corrections and forgetting apply before the answer, so the answer reflects them.
    pub(super) async fn explicit_change(
        &self,
        intake: &Intake,
        cancel: &CancellationToken,
        requests: &mut i64,
    ) -> Result<Option<MemoryUpdate>> {
        let asked = re(
            r"(?i)(^\s*(?:correction|forget|please forget)\b|\b(?:instead of|no longer|stop remembering|now prefer)\b)",
        );
        if !asked.is_match(&intake.text) {
            return Ok(None);
        }
        let revision = self.db(|s| Ok(s.revision())).await?;
        *requests += 1;
        let (changes, existing) = self.extract(&intake.text, cancel).await?;
        stopped(cancel)?;
        self.apply(changes, existing, intake.text.clone(), intake.id, revision)
            .await?;
        let changed = self.db(move |s| Ok(s.revision() != revision)).await?;
        self.emit(Event::Memory);
        Ok(Some(MemoryUpdate { changed }))
    }
    pub(super) async fn gather(
        &self,
        intake: &Intake,
        plan: &mut Plan,
        memory_update: Option<MemoryUpdate>,
        cancel: &CancellationToken,
        requests: &mut i64,
    ) -> Result<Gathered> {
        let (ids, query) = (intake.attachments.clone(), intake.text.clone());
        let found = self
            .db(move |s| documents::evidence(s, &ids, &query, 5000))
            .await?;
        let mut images = found.images;
        let has_previews = !found.visual.is_empty();
        if has_previews {
            let page = re(r"(?i)\bpage\s+(\d{1,5})\b")
                .captures(&intake.text)
                .and_then(|m| m[1].parse().ok())
                .filter(|page| *page > 0);
            let render =
                tokio::task::spawn_blocking(move || documents::render_visuals(&found.visual, page));
            images.extend(tokio::select! {
                _ = cancel.cancelled() => return Err(anyhow!("Stopped")),
                pages = render => pages??,
            });
        }
        let sees = plan
            .targets
            .first()
            .is_some_and(|t| t.spec.vision == Some(true));
        let mut visual = None;
        if !images.is_empty() && (has_previews || !sees) {
            let (observations, usage) =
                adapters::inspect_visuals(&self.platform, &intake.text, &images, cancel).await?;
            *requests += usage["answer_requests"].as_i64().unwrap_or(1);
            let named = |k: &str| usage[k].as_str().unwrap_or_default().to_owned();
            visual = Some(Visual {
                observations,
                files: images.iter().map(|i| i.name.clone()).collect(),
                activity: VisionActivity {
                    provider: named("provider"),
                    model: named("model"),
                    views: images.len(),
                },
            });
            images.clear();
        }
        if !images.is_empty() {
            plan.targets.retain(|t| t.spec.vision == Some(true));
        }
        let research =
            research::research(&self.platform, &intake.text, &plan.decision, cancel).await?;
        Ok(Gathered {
            documents: found.passages,
            images,
            visual,
            research,
            memory_update,
        })
    }
}
