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
}

pub type Emitter = std::sync::Arc<dyn Fn(Event) + Send + Sync>;
