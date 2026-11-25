//! Streams the reply, checkpointing as it goes.
use super::{stopped, Draft, Intake, Plan, Prompt};
use crate::{domain::*, event::Event, providers::adapters, runtime::Runtime};
use anyhow::Result;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

const CHECKPOINT: Duration = Duration::from_millis(500);

impl Runtime {
    pub(super) async fn generate(
        &self,
        intake: &Intake,
        plan: &Plan,
        prompt: &Prompt,
        cancel: &CancellationToken,
        requests: &mut i64,
        reply: &mut Option<(i64, String)>,
    ) -> Result<Draft> {
        let id = self
            .db(|s| s.add(Role::Assistant, "", MessageStatus::Pending))
            .await?;
        *reply = Some((id, String::new()));
        self.emit(Event::StreamStart {
            id,
            user: intake.id,
        });
        let revision = prompt.context.revision;
        let mut first_token_ms = None;
        let mut saved: Option<Instant> = None;
        *requests += 1;
        let (text, usage) = adapters::stream(
            &self.platform,
            &plan.targets,
            prompt.messages.clone(),
            cancel,
            |chunk, content| {
                *reply = Some((id, content.into()));
                first_token_ms
                    .get_or_insert_with(|| intake.started.elapsed().as_secs_f64() * 1000.);
                if saved.is_none_or(|at| at.elapsed() > CHECKPOINT) {
                    self.checkpoint(id, content.into(), revision, cancel.clone());
                    saved = Some(Instant::now());
                }
                self.emit(Event::Delta {
                    id,
                    chunk: chunk.into(),
                });
                Ok(())
            },
        )
        .await?;
        *requests += usage["answer_requests"]
            .as_i64()
            .unwrap_or(1)
            .saturating_sub(1);
        stopped(cancel)?;
        Ok(Draft {
            id,
            text,
            usage,
            first_token_ms,
        })
    }
    /// Saves partial text without holding up the stream. Memory changing underneath
    /// a reply makes its evidence stale, so the reply stops.
    fn checkpoint(&self, id: i64, text: String, revision: i64, cancel: CancellationToken) {
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let Ok(s) = store.lock() else { return };
            let saved = s.revision() == revision
                && s.write_reply(id, &text, MessageStatus::Pending).is_ok();
            if !saved {
                cancel.cancel();
            }
        });
    }
}
