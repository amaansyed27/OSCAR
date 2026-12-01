//! Connecting from inside a conversation: when an ask needs Google and Google isn't connected,
//! the model may call `connect_account` once. The owner sees one Connect card; the turn waits,
//! then carries on with Google's tools loaded, or answers without them.
use super::google;
use crate::{event::Event, providers::tools::ToolSpec, runtime::Runtime, turn::harness::Activity};
use serde_json::json;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub const CONNECT: &str = "connect_account";

/// Words that mean the ask is about the owner's Google mail, calendar or files.
const GOOGLE_WORDS: &[&str] = &[
    "gmail", "email", "e-mail", "inbox", "mail", "mails", "emails", "calendar", "meeting", "meetings",
    "schedule", "drive", "google", "@google", "task", "tasks", "todo", "contact", "contacts", "event", "events",
];

pub fn wants_google(ask: &str) -> bool {
    let lower = ask.to_lowercase();
    lower
        .split(|c: char| !(c.is_alphanumeric() || c == '@' || c == '-'))
        .any(|w| GOOGLE_WORDS.contains(&w))
}

/// Which of Google's servers an ask is about; Gmail when it doesn't say.
pub fn products(ask: &str) -> Vec<&'static str> {
    let lower = ask.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    let mut out = vec![];
    if has(&["mail", "inbox", "draft", "thread"]) { out.push("gmail"); }
    if has(&["calendar", "meeting", "event", "schedule"]) { out.push("calendar"); }
    if has(&["drive", "file", "doc"]) { out.push("drive"); }
    if has(&["task", "todo", "to-do"]) { out.push("tasks"); }
    if has(&["contact", "phone number", "people"]) { out.push("contacts"); }
    if out.is_empty() { out.push("gmail"); }
    out
}

pub fn spec() -> ToolSpec {
    ToolSpec {
        name: CONNECT.into(),
        description: "Google (Gmail and Calendar, read only; Drive files OSCAR saves) is not connected. \
            If answering needs the owner's mail, calendar or Drive, call this once: the owner sees a Connect \
            button, and when they connect, Google's tools load for your next step. Don't call it for general questions."
            .into(),
        parameters: json!({"type": "object", "properties": {
            "reason": {"type": "string", "description": "A few words on what connecting lets you do for this ask."}}}),
    }
}

impl Runtime {
    /// Whether to offer `connect_account` this turn.
    pub(crate) fn should_offer_connect(&self, ask: &str) -> bool {
        if !wants_google(ask) {
            return false;
        }
        let connected = google::accounts(&self.store.lock().unwrap()).iter().any(|a| a.state == "connected");
        let up = self.mcp.tools().iter().any(|t| google::is_product(&t.server));
        !(connected && up)
    }

    /// Shows the Connect card and waits for the owner. Returns what to tell the model, the
    /// margin row, and Google's tools when it connected.
    pub(crate) async fn connect_in_chat(
        &self,
        turn: i64,
        args: &str,
        cancel: &CancellationToken,
    ) -> (String, Activity, Vec<ToolSpec>) {
        let reason = serde_json::from_str::<serde_json::Value>(args)
            .ok()
            .and_then(|v| v["reason"].as_str().map(|s| crate::text::truncate(s, 120)))
            .unwrap_or_default();
        let reason_text = reason.clone();
        let ready = self.google().is_ok();
        let outcome = self.wait_for_connect(turn, google::ID, "Google", "", reason, ready, cancel).await;
        match outcome {
            Some((true, _)) => {
                let specs: Vec<ToolSpec> = self
                    .mcp_offer(&format!("@{} {reason_text}", products(&reason_text).join(" @")), false)
                    .await
                    .specs
                    .into_iter()
                    .filter(|s| google::PRODUCTS.iter().any(|p| s.name.starts_with(&format!("mcp__{}__", p.0))))
                    .collect();
                let names: Vec<&str> = specs.iter().map(|s| s.name.as_str()).collect();
                let said = format!("Google is connected. Loaded its tools: {}. Use them now.", names.join(", "));
                (said, Activity { tool: CONNECT.into(), label: "Connected Google".into(), ok: true }, specs)
            }
            other => {
                let why = match other {
                    Some((_, p)) if !p.is_empty() => p,
                    _ => "The owner didn't connect it.".into(),
                };
                let said = format!(
                    "Google was not connected ({why}). Answer without it, and say in one line what connecting would add."
                );
                (said, Activity { tool: CONNECT.into(), label: "Google not connected".into(), ok: false }, vec![])
            }
        }
    }

    /// Shows one Connect card and waits for the owner: Some((connected, problem)), or None
    /// when the wait ends (Stop, or long enough). The card settles either way.
    #[allow(clippy::too_many_arguments)]
    async fn wait_for_connect(
        &self,
        turn: i64,
        account: &str,
        label: &str,
        url: &str,
        reason: String,
        ready: bool,
        cancel: &CancellationToken,
    ) -> Option<(bool, String)> {
        let mut signed = self.signed.subscribe();
        self.emit(Event::ConnectOffer {
            turn,
            account: account.into(),
            label: label.into(),
            url: url.into(),
            reason,
            ready,
        });
        // Long enough to add the client and sign in; Stop ends it sooner.
        let wait = *self.sign_in_wait.lock().unwrap() * 2 + Duration::from_secs(60);
        let declined = format!("decline:{turn}");
        let outcome = tokio::select! {
            got = async {
                loop {
                    match signed.recv().await {
                        Ok((id, true, problem)) if id == account => return Some((true, problem)),
                        Ok((id, _, problem)) if id == declined => return Some((false, problem)),
                        Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => return None,
                    }
                }
            } => got,
            _ = tokio::time::sleep(wait) => None,
            _ = cancel.cancelled() => None,
        };
        self.emit(Event::ConnectOffer {
            turn,
            account: account.into(),
            label: label.into(),
            url: url.into(),
            reason: String::new(),
            ready: false,
        });
        outcome
    }

    /// The model picked a sign-in connector from the shelf that isn't connected: one Connect
    /// card; when the owner connects it, its tools load for the next step.
    pub(crate) async fn connect_in_chat_to(
        &self,
        turn: i64,
        id: &str,
        label: &str,
        url: &str,
        args: &str,
        cancel: &CancellationToken,
    ) -> (String, Activity, Vec<ToolSpec>) {
        let reason = serde_json::from_str::<serde_json::Value>(args)
            .ok()
            .and_then(|v| v["reason"].as_str().map(|s| crate::text::truncate(s, 120)))
            .unwrap_or_default();
        let ready = self.mcp.preset(url).is_ok();
        let tool = crate::offer::MORE_TOOLS.to_string();
        match self.wait_for_connect(turn, id, label, url, reason, ready, cancel).await {
            Some((true, _)) => {
                let prefix = format!("mcp__{id}__");
                let specs: Vec<ToolSpec> = self
                    .mcp_offer(&format!("@{id}"), false)
                    .await
                    .specs
                    .into_iter()
                    .filter(|s| s.name.starts_with(&prefix))
                    .collect();
                let names: Vec<&str> = specs.iter().map(|s| s.name.as_str()).collect();
                let said = format!("{label} is connected. Loaded its tools: {}. Use them now.", names.join(", "));
                (said, Activity { tool, label: format!("Connected {label}"), ok: true }, specs)
            }
            other => {
                let why = match other {
                    Some((_, p)) if !p.is_empty() => p,
                    _ => "The owner didn't connect it.".into(),
                };
                let said = format!("{label} was not connected ({why}). Answer without it, and say in one line what connecting would add.");
                (said, Activity { tool, label: format!("{label} not connected"), ok: false }, vec![])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn mail_calendar_and_drive_asks_want_google() {
        assert!(super::wants_google("What's in my inbox today?"));
        assert!(super::wants_google("any meetings tomorrow"));
        assert!(super::wants_google("@google summarise"));
        assert!(!super::wants_google("what is a mailbox in rust"));
    }
}
