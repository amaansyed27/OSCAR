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
        /// The chat it streams into, so a surface showing another chat can leave it be.
        chat: i64,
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
    /// Projects or the open chat changed; the sidebar reads them again.
    Projects,
    /// A chat's work folder changed or a command ran there; the side canvas reads it again.
    Work {
        chat: i64,
    },
    /// OSCAR opened a page in the side panel's Browser tab for this chat.
    OpenPage {
        chat: i64,
        url: String,
    },
    /// An artifact was made or got a new version.
    Artifact {
        id: i64,
    },
    /// A move of the box or the OSCAR folder, in bytes.
    Moving {
        what: String,
        done: u64,
        total: u64,
    },
    /// Progress of a model check run. A step of one provider's models names it, with how many
    /// of its models are done out of how many this run checks.
    Checking {
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        provider: Option<String>,
        done: usize,
        total: usize,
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
        /// The automation whose unattended run is waiting, if it is one.
        #[serde(skip_serializing_if = "Option::is_none")]
        automation: Option<String>,
        /// Only "Allow once" or "Deny": a secret, or a mode that asks every time.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        once_only: bool,
        /// A read outside the chat's folder: the owner may allow this folder for the chat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folder: Option<String>,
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
    /// An automation run started, changed state or finished.
    AutomationRun {
        automation: i64,
        run: i64,
        status: String,
    },
    /// Something the owner should hear about even if OSCAR is in the background.
    Notify {
        title: String,
        body: String,
        automation: i64,
        run: i64,
    },
    /// How signing in to a connection is going: "waiting" (with the page to open),
    /// "connected" or "failed" (with the reason).
    SignIn {
        id: String,
        state: String,
        url: Option<String>,
        problem: String,
    },
    /// The model asked to connect an account mid-turn: the owner sees one Connect card,
    /// ready when the account can be signed in to now. Sent again with ready false and an
    /// empty reason when the turn stops waiting, so the card can settle.
    ConnectOffer {
        turn: i64,
        account: String,
        label: String,
        /// A sign-in connector's address; empty for Google.
        url: String,
        reason: String,
        ready: bool,
    },
    /// A conversation item OSCAR posted on its own.
    Initiated {
        message: Message,
    },
}

pub type Emitter = std::sync::Arc<dyn Fn(Event) + Send + Sync>;
