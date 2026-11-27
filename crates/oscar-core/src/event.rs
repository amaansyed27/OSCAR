//! Everything a surface can hear from OSCAR.
use crate::domain::Message;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Submitted {
        user: Message,
    },
    StreamStart {
        id: i64,
        user: i64,
    },
    Delta {
        id: i64,
        chunk: String,
    },
    /// Text streamed so far was not the answer; the reply starts over.
    Revise {
        id: i64,
    },
    /// A tool started (no label yet) or finished.
    Activity {
        id: i64,
        tool: String,
        label: Option<String>,
        ok: Option<bool>,
    },
    Complete {
        user: Message,
        assistant: Message,
    },
    Memory,
    /// Progress of a model check run.
    Checking {
        message: String,
    },
    MaintenanceError {
        message: String,
    },
    /// A tool call waits for the owner. Silence until `seconds` pass means no.
    Approval {
        id: String,
        turn: i64,
        tool: String,
        server: String,
        /// Redacted.
        arguments: String,
        risk: String,
        reason: String,
        seconds: u64,
    },
    /// Every route is briefly rate limited; the reply resumes after `seconds`.
    Waiting {
        id: i64,
        provider: String,
        seconds: u64,
    },
    /// The request ended: approved, denied, expired or stopped.
    ApprovalEnd {
        id: String,
        answer: String,
    },
}

pub type Emitter = std::sync::Arc<dyn Fn(Event) + Send + Sync>;
