//! Everything a surface can hear from OSCAR.
use crate::domain::Message;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Submitted { user: Message },
    StreamStart { id: i64, user: i64 },
    Delta { id: i64, chunk: String },
    Complete { user: Message, assistant: Message },
    Memory,
    MaintenanceError { message: String },
}

pub type Emitter = std::sync::Arc<dyn Fn(Event) + Send + Sync>;
