//! Everything a surface can ask of OSCAR. Unknown actions and malformed arguments
//! are rejected while decoding, before any of them reach storage.
use crate::domain::*;
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Deserialize)]
// Decoded once per request, so size does not matter here.
#[allow(clippy::large_enum_variant)]
#[serde(tag = "action", content = "arg", rename_all = "camelCase")]
pub enum Action {
    // Conversation
    Status,
    Send(SendMessage),
    Cancel,
    ClearChat,
    /// Continue from this reply: what came after it is set aside, recoverably.
    Branch(i64),
    /// Brings back what a message set aside.
    RestoreSuperseded(i64),
    /// The conversation in the window as Markdown.
    ExportMarkdown,
    /// Opens a piece of a reply in the canvas (made with its first version if new).
    CanvasOpen(CanvasOpen),
    /// Saves a canvas version; restoring is saving an old version's text again.
    CanvasSave(CanvasSave),
    /// The HTML of an MCP App page a tool named.
    AppPage(AppPage),
    /// A saved version of an HTML canvas, for its sandboxed preview.
    CanvasPage(CanvasPage),
    /// A tool call an MCP App page asked for; it goes through the permission check.
    AppCall(AppCall),
    #[serde(deserialize_with = "or_default")]
    History(HistoryQuery),
    Around(i64),
    Source(i64),
    ResponseDetails(i64),
    /// The latest trace of the turn a reply or owner's message belongs to.
    TurnTrace(i64),
    /// A free model to answer one message when this one is at its limit; null if none.
    Alternative(String),
    Draft,
    SaveDraft(String),
    DraftAttachments,
    SaveDraftAttachments(Vec<String>),
    ComponentState(ComponentKey),
    SaveComponentState(ComponentSave),

    // Memory
    #[serde(deserialize_with = "or_default")]
    Memories(MemoryQuery),
    Edit(EditMemory),
    Forget(i64),
    /// Reset Working Context. History and personal memory stay.
    Clear,
    Maintenance,
    /// Unfinished work, newest first.
    Tasks,
    /// Each key's use and what is left, with where every figure came from.
    Usage,
    /// Asks a provider with a usage endpoint for its own figures.
    RefreshUsage(String),
    /// Each search key's credits this month, and which provider web search uses.
    SearchUsage,
    /// One OSCAR Search from the Search page, to see the sources merge. No model is asked.
    TryOscarSearch(String),
    /// Docker and OSCAR's SearXNG container: whether each is there and running.
    SearxngStatus,
    /// Sets up or restarts OSCAR's SearXNG in Docker and turns it on in OSCAR Search.
    SearxngSetup,
    /// Removes OSCAR's SearXNG container and turns the source off.
    SearxngRemove,
    Diagnostics,

    // Storage and the OSCAR Box
    /// The insides, the box and the OSCAR folder, measured now.
    Storage,
    /// Imports the OSCAR Box from its image (slow).
    SetUpBox,
    /// Throws the box away and imports its clean snapshot again.
    ResetBox,
    MoveBox(String),
    MoveOscarFolder(String),
    /// Free and total bytes on the drive a folder is on, before a move.
    DriveSpace(String),

    // Artifacts
    Artifact(i64),
    /// The artifacts a reply made.
    ArtifactsOf(i64),
    /// One file of one version, as base64, for the panel.
    ArtifactFile(ArtifactFile),
    /// Every made thing, newest first, for the Made page.
    Made,
    /// A made thing's new name: its files and its folder in Creations follow.
    RenameArtifact(RenameArtifact),

    // Projects and chats (Slice 08). Chat 0 is home.
    /// Projects, the open chat, and the open chat's project's chats.
    Projects,
    #[serde(deserialize_with = "or_default")]
    ArchivedProjects(Option<bool>),
    CreateProject(String),
    RenameProject(Named),
    ArchiveProject(Archive),
    /// A project's chats (None: the loose ones).
    Chats(Option<i64>),
    OpenChat(i64),
    NewChat(Option<i64>),
    RenameChat(Named),
    ArchiveChat(Archive),
    MoveChat(MoveChat),
    /// Home talk from a message on becomes a new chat in a project.
    MoveHomeTail(MoveHomeTail),

    // Work mode (Slice 08): the open chat's folder.
    /// Works in a folder: the open project's (or loose chat's) folder; at home, a new project
    /// named after it.
    UseFolder(String),
    /// One level of the work folder ("" is its top).
    #[serde(deserialize_with = "or_default")]
    WorkFiles(Option<String>),
    WorkRead(String),
    /// What changed in the work folder in this chat, newest first, as diffs.
    WorkChanges,
    /// Commands run in this chat's work folder, oldest first.
    WorkRuns,
    /// Files the open chat read or changed, newest first.
    WorkTouched,
    /// The owner's own command in the work folder (the box, or natively under Full access).
    WorkRun(String),

    // Attachments
    ImportAttachment(ImportAttachment),
    AttachmentInfo(String),
    AttachmentPreview(Preview),

    // Settings and providers
    Settings,
    SetSettings(SettingsPatch),
    CloudProviders,
    #[serde(deserialize_with = "or_default")]
    CloudModels(ModelQuery),
    /// What Auto Free would pick now, and why.
    AutoFree,
    DiscoverModels(Discover),
    SaveProvider(ProviderForm),
    SaveCredential(CredentialForm),
    CredentialAction(CredentialChange),
    RegisterModel(ModelForm),
    /// What one of the owner's own endpoints lists, without keeping it.
    ListModels(Discover),
    /// The models the owner picked or added by ID for their own endpoint.
    SetCustomModels(CustomModels),
    /// Deletes one of the owner's own endpoints, with its keys and models.
    RemoveProvider(String),
    /// One short reply from each model of the owner's own endpoint (free ones only).
    CheckEndpoint(String),
    ToggleModel(ToggleModel),
    /// Every model on or off, one provider's or all.
    ToggleModels(ToggleModels),
    /// The owner's answer: this provider never charges a free-account key.
    SetNeverBills(SetNeverBills),
    /// The owner's Thinking setting for one model.
    SetThinking(SetThinking),
    /// Lets an unofficial relay into Auto Free, Efficient and Super, or keeps it out.
    SetRelayWaterfalls(SetRelayWaterfalls),
    TestConnection(TestConnection),
    /// Live, free-only checks of keys and models. Slow; reports progress as events.
    #[serde(deserialize_with = "or_default")]
    CheckModels(CheckModels),

    // Companion (Slices 09 and 10)
    /// The owner as OSCAR knows them: people, rhythms, worries, follow-ups.
    You,
    /// The owner's words replace a learned pattern.
    CorrectPattern(CorrectPattern),
    /// Forgets a learned pattern for good.
    ForgetPattern(String),
    /// Hushes one kind of initiative for a day, a week or for good ("off" lifts it).
    Hush(Hush),
    /// What is hushed now.
    Hushes,
    /// Looks once for something worth saying now (OSCAR also looks every minute).
    LookAround,
    /// Reads a memory export or pasted answer for review; nothing is kept yet.
    ImportMemories(ImportMemories),
    /// Imports with facts still to review.
    Imports,
    /// Keeps or drops reviewed facts; kept ones become source-linked memories.
    ReviewImport(ReviewImport),
    /// The prompt to paste into another assistant.
    ImportPrompt,
    /// Whose an account is ("oscar", "personal", "other") and the owner's label for it.
    SetAccount(SetAccount),

    // Connections and tool permissions
    McpServers,
    /// The tested connectors and whether this computer can run them.
    Connectors,
    AddConnector(AddConnector),
    /// Servers in the MCP Registry matching words; none of them tested by OSCAR.
    SearchRegistry(String),
    /// Google's apps and each one's tools, as Google lists them (no sign-in needed).
    GoogleApps,
    SaveMcpServer(crate::store::ServerForm),
    RemoveMcpServer(String),
    TrustMcpServer(String),
    /// Accounts and servers as one list, with what each may do and its latest calls.
    Connections,
    /// Starts signing in; `sign-in` events follow.
    ConnectAccount(crate::accounts::actions::ConnectForm),
    CancelSignIn,
    /// "Not now" on a Connect card in chat (its turn): the turn answers without that account.
    DeclineConnect(i64),
    RevokeConnection(String),

    // Automations
    Automations,
    /// "Tell OSCAR": a draft from the owner's words, with at most one question.
    DescribeAutomation(crate::automations::describe::Describe),
    /// One automation's page: its runs and replies as a conversation.
    AutomationThread(i64),
    /// Today's runs and times still due, for the day ring.
    AutomationDay,
    /// First-automation ideas from what OSCAR remembers.
    AutomationSuggestions,
    UsagePool,
    SaveAutomation(crate::automations::Save),
    SetAutomationPaused(AutomationPause),
    /// Starts a run now; its progress arrives as events.
    RunAutomation(i64),
    /// Stops the automation's current run.
    StopAutomationRun(i64),
    DeleteAutomation(i64),
    AutomationRuns(RunsQuery),
    /// The confirmation cards a reply carries.
    AutomationProposals(i64),
    ConfirmProposal(ConfirmProposal),
    DismissProposal(i64),
    /// Debug builds only: moves the automation clock forward, as if the PC had slept.
    JumpClock(i64),
    /// What a message would carry in MCP tool schemas: estimated tokens as given and as sent.
    ToolBudget(String),
    SetToolRule(ToolRule),
    #[serde(deserialize_with = "or_default")]
    ToolCalls(ToolCallQuery),
    AnswerApproval(crate::connections::ApprovalAnswer),

    // Skills and plugins
    Skills,
    SetSkillEnabled(Toggle),
    /// A draft from the recent conversation; saved only through SaveSkill.
    DraftSkill,
    SaveSkill(crate::skills::SkillForm),
    /// Skills on skills.sh matching the words.
    SearchSkills(String),
    /// Installs one skills.sh skill from its GitHub repository.
    InstallSkill(crate::market::InstallForm),
    /// Copies a skill folder (one holding SKILL.md) from this computer into OSCAR's skills.
    ImportSkill(String),
    Plugins,
    /// What a plugin folder would bring, before installing it.
    InspectPlugin(String),
    /// Installs what was reviewed: the digest is the one the review showed.
    InstallPlugin(crate::plugins::InstallForm),
    SetPluginEnabled(Toggle),
    RemovePlugin(String),
}

#[derive(Debug, Deserialize)]
pub struct Toggle {
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct AddConnector {
    pub id: String,
    /// The server name to save it under.
    pub name: String,
    #[serde(default)]
    pub folder: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AutomationPause {
    pub id: i64,
    pub paused: bool,
}
#[derive(Debug, Deserialize)]
pub struct ConfirmProposal {
    pub id: i64,
    /// The tools the owner ticked, from those the proposal asked for.
    #[serde(default)]
    pub grants: Vec<String>,
    /// The draft as the owner edited it, if they did.
    #[serde(default)]
    pub draft: Option<crate::automations::Draft>,
}
/// automation 0 means every automation.
#[derive(Debug, Deserialize)]
pub struct RunsQuery {
    #[serde(default)]
    pub automation: i64,
    #[serde(default = "forty")]
    pub limit: i64,
}
fn forty() -> i64 {
    40
}

/// `scope` is a full tool name or `server:<name>`; no rule clears it.
#[derive(Debug, Deserialize)]
pub struct ToolRule {
    pub scope: String,
    #[serde(default)]
    pub rule: Option<String>,
}
#[derive(Debug, Default, Deserialize)]
pub struct ToolCallQuery {
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub before: Option<i64>,
}

impl Action {
    pub fn decode(name: &str, arg: Value) -> anyhow::Result<Self> {
        serde_json::from_value(json!({"action": name, "arg": arg})).map_err(|e| {
            // Serde quotes rejected values, and an argument may hold a secret.
            let reason = e.to_string();
            if reason.starts_with("unknown variant") {
                anyhow::anyhow!("Unknown action.")
            } else {
                anyhow::anyhow!("OSCAR could not read that request.")
            }
        })
    }
}

/// Surfaces send `null` when they have no filter.
fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Debug, Deserialize)]
pub struct CanvasOpen {
    pub reply: i64,
    pub title: String,
    #[serde(default)]
    pub lang: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct CanvasPage {
    pub canvas: i64,
    /// A version id; unset means the newest.
    #[serde(default)]
    pub version: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AppPage {
    pub server: String,
    pub uri: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppCall {
    pub reply: i64,
    pub server: String,
    pub tool: String,
    #[serde(default)]
    pub arguments: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasSave {
    pub canvas: i64,
    pub content: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SendMessage {
    pub text: String,
    pub retry_id: Option<i64>,
    pub attachments: Vec<String>,
    /// Edit and resend: the owner message this one replaces. It and everything after it are
    /// set aside (kept, recoverable), not deleted.
    #[serde(default)]
    pub edits: Option<i64>,
    /// A model for this message only.
    #[serde(default)]
    pub model: Option<String>,
    /// Select-to-explain: the reply the question is about. Asides stay out of chat context.
    #[serde(default)]
    pub aside: Option<i64>,
    /// A reply on an automation's page: a turn about that automation, out of chat context.
    #[serde(default)]
    pub automation: Option<i64>,
    /// The chat it is sent in (0 is home). None keeps the open one.
    #[serde(default)]
    pub chat: Option<i64>,
    /// The made thing open in the panel, so "make slide 3 a quote" knows which.
    #[serde(default)]
    pub open_artifact: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct HistoryQuery {
    pub visible: bool,
    /// One chat only (the conversation view); none searches every chat.
    pub chat: Option<i64>,
    pub search: String,
    pub before: Option<i64>,
    pub after: Option<i64>,
    pub from: String,
    pub to: String,
    pub sort: String,
    pub cursor: Option<HistoryCursor>,
}

#[derive(Debug, Deserialize)]
pub struct HistoryCursor {
    pub id: i64,
    #[serde(default)]
    pub score: f64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct MemoryQuery {
    pub state: Option<MemoryState>,
    pub search: String,
    pub before: Option<i64>,
}

/// Correct an existing memory (`id`) or keep a statement from history (`source`).
#[derive(Debug, Deserialize)]
pub struct CorrectPattern {
    pub key: String,
    pub text: String,
}
#[derive(Debug, Deserialize)]
pub struct Hush {
    pub kind: String,
    /// "day", "week", "forever" or "off".
    pub span: String,
}
#[derive(Debug, Deserialize)]
pub struct ImportMemories {
    /// "claude", "chatgpt", "gemini" or another assistant's name.
    pub source: String,
    pub name: String,
    /// A file, base64; or pasted text.
    #[serde(default)]
    pub data: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}
#[derive(Debug, Deserialize)]
pub struct ReviewImport {
    pub id: i64,
    pub decisions: Vec<crate::companion::import::Decision>,
}
#[derive(Debug, Deserialize)]
pub struct SetAccount {
    pub id: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct EditMemory {
    pub id: Option<i64>,
    pub source: Option<i64>,
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct ComponentKey {
    pub message: i64,
    pub component: String,
}

#[derive(Debug, Deserialize)]
pub struct ComponentSave {
    pub message: i64,
    pub component: String,
    pub state: Value,
}

#[derive(Deserialize)]
pub struct ImportAttachment {
    pub name: String,
    /// Base64 file contents.
    pub data: String,
}
impl std::fmt::Debug for ImportAttachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImportAttachment({})", self.name)
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Preview {
    Id(String),
    Chunk {
        id: String,
        #[serde(default)]
        chunk: i64,
    },
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SettingsPatch {
    pub search_mode: Option<SearchMode>,
    pub search_paid_credits: Option<String>,
    pub search_provider: Option<String>,
    pub oscar_sources: Option<String>,
    pub searxng_url: Option<String>,
    pub reasoning: Option<String>,
    /// How hard waterfalls think: off, auto or deep.
    pub waterfall_thinking: Option<String>,
    pub waterfall: Option<Vec<Fallback>>,
    pub waterfall_profiles: Option<Vec<Waterfall>>,
    pub spending_ceiling: Option<String>,
    pub personalization: Option<Personalization>,
    pub rich_ui: Option<bool>,
    pub permission_mode: Option<crate::permission::Mode>,
    pub mic_mode: Option<String>,
    pub theme: Option<Theme>,
    pub model: Option<String>,
    pub learn: Option<bool>,
    pub background_models: Option<bool>,
    pub background_providers: Option<Vec<String>>,
    pub rotate_keys: Option<bool>,
    pub limits: Option<crate::providers::limits::Limits>,
    pub background_daily_tokens: Option<usize>,
    #[serde(rename = "inputTokens")]
    pub input_tokens: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ModelQuery {
    pub provider: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Discover {
    pub provider: String,
    #[serde(default)]
    pub credential: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProviderForm {
    pub id: String,
    pub name: String,
    pub base: String,
    pub protocol: String,
    pub auth: Option<String>,
    pub headers: Option<BTreeMap<String, String>>,
    pub account: Option<String>,
    pub region: Option<String>,
    pub project: Option<String>,
    pub location: Option<String>,
    pub discovery: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct CredentialForm {
    pub id: Option<String>,
    pub provider: String,
    pub nickname: String,
    pub secret: String,
}
/// A credential must never reach a log through `{:?}`.
impl std::fmt::Debug for CredentialForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CredentialForm({})", self.provider)
    }
}

#[derive(Debug, Deserialize)]
pub struct CredentialChange {
    /// A credential, or `environment` for every key from the environment.
    pub id: String,
    #[serde(default)]
    pub remove: bool,
    #[serde(default)]
    pub enabled: Option<bool>,
    /// The owner says this key's account cannot be charged.
    #[serde(default)]
    pub free_account: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ModelForm {
    pub provider: String,
    pub model: String,
    pub context: Option<u64>,
    pub output: Option<u64>,
    pub vision: Option<bool>,
    pub streaming: Option<bool>,
    pub structured: Option<bool>,
    pub tools: Option<bool>,
    pub quality: Option<f64>,
    pub task_quality: Option<HashMap<String, f64>>,
    pub evaluation_evidence: String,
    pub input_price: Option<f64>,
    pub output_price: Option<f64>,
    pub reasoning: Option<Vec<String>>,
    pub reasoning_parameter: String,
    /// The owner's Thinking setting; None leaves it as it was.
    pub thinking: Option<crate::providers::Thinking>,
}

#[derive(Debug, Default, Deserialize)]
pub struct CustomModels {
    pub provider: String,
    pub models: Vec<CustomModel>,
}
#[derive(Debug, Default, Deserialize)]
pub struct CustomModel {
    pub model: String,
    #[serde(default)]
    pub context: Option<u64>,
    /// None is Automatic.
    #[serde(default)]
    pub thinking: Option<crate::providers::Thinking>,
}

#[derive(Debug, Deserialize)]
pub struct SetRelayWaterfalls {
    pub provider: String,
    pub on: bool,
}

#[derive(Debug, Deserialize)]
pub struct SetThinking {
    pub id: String,
    pub thinking: crate::providers::Thinking,
}

#[derive(Debug, Deserialize)]
pub struct ToggleModels {
    #[serde(default)]
    pub provider: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct SetNeverBills {
    pub provider: String,
    pub on: bool,
}

#[derive(Debug, Deserialize)]
pub struct ToggleModel {
    pub id: String,
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestConnection {
    pub model: String,
    #[serde(default)]
    pub credential: Option<String>,
    #[serde(default)]
    pub allow_billable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn surfaces_may_omit_filters() {
        for name in ["status", "history", "memories", "cloudModels", "settings"] {
            assert!(Action::decode(name, Value::Null).is_ok(), "{name}");
        }
    }
    #[test]
    fn unknown_or_malformed_actions_are_rejected() {
        for (name, arg) in [
            ("deleteEverything", Value::Null),
            ("forget", json!("not-an-id")),
            ("setSettings", json!({"search_mode":"sometimes"})),
            ("setSettings", json!({"theme":"neon"})),
        ] {
            assert!(Action::decode(name, arg).is_err(), "{name}");
        }
    }
    #[test]
    fn credentials_do_not_print() {
        let arg = json!({"provider":"groq","secret":"never-print-me"});
        let action = Action::decode("saveCredential", arg).unwrap();
        assert!(!format!("{action:?}").contains("never-print-me"));
        let error = Action::decode("saveCredential", json!("never-print-me")).unwrap_err();
        assert!(!error.to_string().contains("never-print-me"));
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct CheckModels {
    pub provider: Option<String>,
    /// One model only (its full id); checked even when its last check is fresh.
    pub model: Option<String>,
    pub force: bool,
}

#[derive(Debug, Deserialize)]
pub struct RenameArtifact {
    pub artifact: i64,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ArtifactFile {
    pub artifact: i64,
    pub version: i64,
    pub file: String,
}

#[derive(Debug, Deserialize)]
pub struct Named {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct Archive {
    pub id: i64,
    #[serde(default = "yes")]
    pub archived: bool,
}
fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
pub struct MoveChat {
    pub chat: i64,
    pub project: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct MoveHomeTail {
    pub from: i64,
    pub project: i64,
}
