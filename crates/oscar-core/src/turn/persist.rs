//! Grounds citations, then stores the finished turn in one transaction.
use super::{Draft, Gathered, Intake, Plan, Prompt, Reply};
use crate::{
    documents::ground_references,
    domain::*,
    providers::research::ground_links,
    runtime::Runtime,
    store::Store,
    text::{count, re},
};
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde_json::json;
use std::collections::HashSet;

/// Replaces citations to messages that were never supplied.
fn ground_messages(answer: &str, citable: &HashSet<i64>) -> String {
    let normalized = re(r"【#?(\d+)】").replace_all(answer, "[#$1]");
    let normalized = crate::text::tidy_markers(&normalized);
    re(r"\[#(\d+)\]")
        .replace_all(&normalized, |c: &regex::Captures| {
            if c[1].parse().is_ok_and(|id| citable.contains(&id)) {
                c[0].to_owned()
            } else {
                "[source unavailable]".into()
            }
        })
        .into_owned()
}

impl Runtime {
    pub(super) async fn persist(
        &self,
        intake: Intake,
        plan: Plan,
        gathered: Gathered,
        prompt: Prompt,
        draft: Draft,
        requests: i64,
    ) -> Result<Reply> {
        crate::trace::memories(&prompt.context.memory.iter().map(|m| m.id).collect::<Vec<_>>());
        crate::trace::memories(&gathered.recalled_memories);
        let mut citable = prompt.context.citable();
        citable.insert(intake.id);
        citable.extend(&gathered.recalled_messages);
        let mut answer = ground_messages(&draft.text, &citable);
        if plan.decision.search || !gathered.research.sources.is_empty() {
            answer = ground_links(&answer, &gathered.research.sources);
        }
        answer = ground_references(&answer, &gathered.documents);
        let total_ms = intake.started.elapsed().as_secs_f64() * 1000.;
        let settings = self.settings().await?;
        let style = crate::personal::layers(&settings.personalization, &intake.text);
        let visuals = if settings.rich_ui {
            settings.personalization.visuals.clone()
        } else {
            "off".into()
        };
        let details = json!({
            "elapsed_ms": total_ms,
            "foreground_requests": requests,
            "vision_helper": gathered.visual.as_ref().map(|v| &v.activity),
            "decision": plan.decision,
            "sources": gathered.research.sources,
            "warnings": gathered.research.warnings,
            "document_sources": gathered.documents,
            "attachments": intake.attachments,
            "usage": draft.usage,
            "activity": gathered.activity,
            "apps": gathered.apps,
            "route": plan.targets.iter().map(|t| &t.spec.id).collect::<Vec<_>>(),
            "style": style,
            "visuals": visuals,
            "model_override": intake.model,
            "aside": intake.origin,
        });
        self.db(move |s| {
            let context = &prompt.context;
            if s.revision() != context.revision {
                return Err(anyhow!("Memory changed. Retry this message."));
            }
            let usage = &draft.usage;
            let prompt_tokens = usage["prompt_tokens"].as_i64();
            let retrieved = json!({
                "history": context.history.iter().map(|h| h.id).collect::<Vec<_>>(),
                "memory": context.memory.iter().map(|m| m.id).collect::<Vec<_>>(),
            });
            s.transaction(|| {
                s.write_reply(draft.id, &answer, MessageStatus::Complete)?;
                s.set_status(intake.id, MessageStatus::Complete)?;
                let mut seen = context.memory_ids(s)?;
                seen.extend(&gathered.recalled_memories);
                s.note_memories(draft.id, &seen)?;
                // An aside is kept apart from the conversation: no episode, no learning.
                if intake.origin.is_none() {
                    s.grow_episode(count(&intake.text) + count(&answer))?;
                }
                if let Some(ms) = draft.first_token_ms {
                    note_latency(s, usage, ms)?;
                }
                s.save_details(draft.id, &details)?;
                s.db.execute(
                    "INSERT INTO turns(user,assistant,input_bytes,prompt_tokens,model,retrieved) VALUES(?,?,?,?,?,?)",
                    params![
                        intake.id,
                        draft.id,
                        prompt.messages.to_string().len() as i64,
                        prompt_tokens,
                        usage["model"].as_str(),
                        retrieved.to_string()
                    ],
                )?;
                s.db.execute(
                    "INSERT INTO metrics(user,retrieval_ms,packing_ms,estimated_tokens,prompt_tokens,first_token_ms,total_ms,foreground_requests,revision) VALUES(?,?,?,?,?,?,?,?,?)",
                    params![
                        intake.id,
                        context.retrieval_ms,
                        context.packing_ms,
                        prompt.estimate as i64,
                        prompt_tokens,
                        draft.first_token_ms,
                        total_ms,
                        requests,
                        context.revision
                    ],
                )?;
                if intake.origin.is_none() {
                    s.enqueue(intake.id)?;
                }
                s.set("last_active", chrono::Utc::now().timestamp_millis())?;
                Ok(())
            })?;
            let mut reply = Reply {
                user: s.message(intake.id)?,
                assistant: s.message(draft.id)?,
            };
            s.decorate(&mut reply.user)?;
            s.decorate(&mut reply.assistant)?;
            Ok(reply)
        })
        .await
    }
    /// Keeps whatever was said so the owner can read it and retry.
    pub(super) async fn abandon(
        &self,
        user: i64,
        reply: Option<(i64, String)>,
        stopped: bool,
    ) -> Result<()> {
        let status = if stopped {
            MessageStatus::Interrupted
        } else {
            MessageStatus::Failed
        };
        self.db(move |s| {
            s.set_status(user, status)?;
            if let Some((id, partial)) = reply {
                s.write_reply(id, &partial, status)?;
            }
            Ok(())
        })
        .await
    }
}

fn note_latency(s: &Store, usage: &serde_json::Value, ms: f64) -> Result<()> {
    if let (Some(provider), Some(model)) = (usage["provider"].as_str(), usage["model"].as_str()) {
        s.db.execute(
            "UPDATE cloud_models SET definition=json_set(definition,'$.latency_ms',?) WHERE id=?",
            params![ms, format!("{provider}::{model}")],
        )?;
    }
    Ok(())
}
