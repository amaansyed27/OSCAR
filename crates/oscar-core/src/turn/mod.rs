//! One exchange with the owner, as explicit stages:
//! intake → decide → evidence → context → generate → ground → persist → learn.
mod evidence;
mod generate;
pub(crate) mod harness;
mod intake;
mod making;
mod persist;
mod prompt;
pub(crate) mod unattended;

use crate::{
    action::SendMessage,
    context::Context,
    domain::*,
    event::Event,
    providers::{routing::Decision, Target},
    runtime::Runtime,
};
use anyhow::{anyhow, Result};
use serde::Serialize;
use serde_json::Value;
use std::time::Instant;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Serialize)]
pub struct Reply {
    pub user: Message,
    pub assistant: Message,
}

/// The owner's message, safely stored before anything else happens.
pub(crate) struct Intake {
    pub id: i64,
    pub text: String,
    pub attachments: Vec<String>,
    pub started: Instant,
    /// "aside:<reply>" for a select-to-explain question; its reply carries the same.
    pub origin: Option<String>,
    /// A model chosen for this message only (regenerate with another model).
    pub model: Option<String>,
    /// The made thing open in the panel when it was sent.
    pub open_artifact: Option<i64>,
    /// The chat it was sent in (0 is home).
    pub chat: i64,
    /// The chat's work folder, when it has one: the work tools are offered.
    pub work: Option<std::path::PathBuf>,
    /// The owner is here: the file tools (reach any file, gated by the mode) are offered.
    pub reach: bool,
}

/// What kind of work this is and which models may do it.
pub(crate) struct Plan {
    pub targets: Vec<Target>,
    pub decision: Decision,
    pub budget: usize,
    /// The owner picked this one model: only a short limit on it is waited out (FIXED_WAIT).
    pub fixed: bool,
}

/// What was gathered for this turn beyond the conversation itself.
pub(crate) struct Gathered {
    pub documents: Vec<crate::documents::Passage>,
    pub images: Vec<crate::documents::Image>,
    pub visual: Option<evidence::Visual>,
    pub research: crate::providers::research::Research,
    /// Steps the model took with tools.
    pub activity: Vec<harness::Activity>,
    pub recalled_messages: Vec<i64>,
    pub recalled_memories: Vec<i64>,
    /// MCP App pages tools showed with their results, for the reply to display.
    pub apps: Vec<serde_json::Value>,
}

/// A prompt that fits its budget, and what it was built from.
pub(crate) struct Prompt {
    pub messages: Value,
    pub context: Context,
    pub estimate: usize,
}

/// The finished reply text and how it was produced.
pub(crate) struct Draft {
    pub id: i64,
    pub text: String,
    pub usage: Value,
    pub first_token_ms: Option<f64>,
}

impl Runtime {
    pub async fn send(&self, request: SendMessage) -> Result<Reply> {
        let turn = self.begin_turn()?;
        let cancel = turn.cancel.clone();
        self.take_turn(request, &cancel).await
    }
    async fn take_turn(&self, request: SendMessage, cancel: &CancellationToken) -> Result<Reply> {
        let intake = self.intake(request).await?;
        let user = intake.id;
        let mut requests = 0;
        let mut reply = None;
        let (result, mut trace) =
            crate::trace::record(self.answer(intake, cancel, &mut requests, &mut reply)).await;
        trace.outcome = match &result {
            Ok(_) => "answered".into(),
            Err(_) if cancel.is_cancelled() => "stopped".into(),
            Err(e) => {
                trace.errors.push(crate::trace::redact(&e.to_string()));
                if crate::providers::adapters::rate_limited(e).is_some() { "rate-limited".into() } else { "failed".into() }
            }
        };
        let answered = result.as_ref().ok().map(|r| r.assistant.id);
        let _ = self.db(move |s| s.save_trace(user, answered, &trace)).await;
        let error = match result {
            Ok(done) => {
                self.emit(Event::Complete {
                    user: done.user.clone(),
                    assistant: done.assistant.clone(),
                });
                return Ok(done);
            }
            Err(e) => e,
        };
        let stopped = cancel.is_cancelled();
        self.abandon(user, reply, stopped).await?;
        Err(if stopped {
            anyhow!("Response stopped. You can retry this message.")
        } else {
            error
        })
    }
    async fn answer(
        &self,
        intake: Intake,
        cancel: &CancellationToken,
        requests: &mut i64,
        reply: &mut Option<(i64, String)>,
    ) -> Result<Reply> {
        let mut plan = self.decide(&intake, cancel, requests).await?;
        let mut gathered = self.gather(&intake, &mut plan, cancel, requests).await?;
        let mut prompt = self.assemble(&intake, &plan, &gathered).await?;
        let draft = self
            .generate(
                &intake,
                &mut plan,
                &mut prompt,
                &mut gathered,
                cancel,
                requests,
                reply,
            )
            .await?;
        self.persist(intake, plan, gathered, prompt, draft, *requests)
            .await
    }
}

pub(crate) fn stopped(cancel: &CancellationToken) -> Result<()> {
    if cancel.is_cancelled() {
        return Err(anyhow!("Stopped"));
    }
    Ok(())
}
