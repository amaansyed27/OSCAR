//! Evidence: documents, pictures and the web.
use super::{Gathered, Intake, Plan};
use crate::{
    documents,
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

impl Runtime {
    pub(super) async fn gather(
        &self,
        intake: &Intake,
        plan: &mut Plan,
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
        let first = plan.targets.first();
        let sees = first.is_some_and(|t| t.spec.vision == Some(true));
        // A model that can call tools looks, reads and searches when it decides to.
        let tooled = first.is_some_and(|t| {
            t.spec.tools == Some(true)
                && crate::providers::tools::supports_tools(t.provider.protocol)
        });
        let mut visual = None;
        if !tooled && !images.is_empty() && (has_previews || !sees) {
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
        if tooled && !sees {
            images.clear();
        }
        if !images.is_empty() {
            plan.targets.retain(|t| t.spec.vision == Some(true));
        }
        let forced = self.settings().await?.search_mode == crate::domain::SearchMode::On;
        let research = if tooled && !forced {
            research::Research::default()
        } else {
            research::research(&self.platform, &intake.text, &plan.decision, cancel).await?
        };
        Ok(Gathered {
            documents: found.passages,
            images,
            visual,
            research,
            activity: vec![],
            recalled_messages: vec![],
            recalled_memories: vec![],
        })
    }
}
