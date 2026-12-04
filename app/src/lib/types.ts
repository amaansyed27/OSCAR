// The contract with oscar-core. Names mirror the Rust types; see crates/oscar-core/src.

export type Role = "user" | "assistant";
export type MessageStatus = "pending" | "complete" | "failed" | "interrupted";

export interface AttachmentRef {
  id: string;
  name: string;
  mime: string;
  bytes: number;
}

export interface Message {
  id: number;
  role: Role;
  content: string;
  created: string;
  status: MessageStatus;
  score?: number;
  elapsed_ms?: number;
  /** Set on items OSCAR posted on its own, such as "automation:3:17". */
  origin?: string;
  attachments: AttachmentRef[];
  /** Set aside (by an edit, a regeneration or a branch): kept, out of context, restorable. */
  superseded_by?: number;
  superseded_kind?: "edit" | "branch";
  /** The chat it belongs to: 0 is home. */
  chat?: number;
}

/** A focused group of chats. Memory and identity stay one. */
export interface Project {
  id: number;
  name: string;
  /** 1–6: the palette slot, --p1 … --p6. */
  color: number;
  folder: string;
  archived: boolean;
  chats: number;
  last: string | null;
  unread: boolean;
}
export interface Chat {
  id: number;
  project: number | null;
  title: string;
  folder: string;
  archived: boolean;
  last: string | null;
  count: number;
  first: string | null;
}
export interface ProjectsView {
  projects: Project[];
  archived: number;
  chat: number;
  project: number | null;
  chats: Chat[];
}

/** One entry of a work folder. */
export interface WorkEntry {
  name: string;
  path: string;
  dir: boolean;
  size: number;
}
/** One file change in a work folder, as a unified diff. */
export interface WorkChange {
  id: number;
  path: string;
  by: string;
  created: string;
  created_file: boolean;
  removed: boolean;
  diff: string;
}
/** One command run in a work folder: "box" on a copy, "here" under Full access. */
export interface WorkRun {
  id: number;
  command: string;
  by: string;
  place: "box" | "here";
  exit: number | null;
  output: string;
  created: string;
}

export interface Activity {
  tool: string;
  label: string;
  ok: boolean;
}

export interface ReplyDetails {
  /** OSCAR spoke first: why, and what it came from. */
  initiative?: { kind: InitiativeKind; reason: string; source?: number; memory?: number };
  elapsed_ms?: number;
  foreground_requests?: number;
  activity?: Activity[];
  memories?: { source: number; text: string; replaced: boolean }[];
  sources?: { ref: string; title: string; url: string }[];
  usage?: {
    provider?: string;
    model?: string;
    prompt_tokens?: number;
    completion_tokens?: number;
    estimated_cost?: number | null;
    answer_requests?: number;
    /** What the model thought before answering, when its provider streams it. */
    thought?: string;
    thought_ms?: number;
  };
  vision_helper?: { provider: string; model: string; views: number } | null;
  decision?: { task: string; search: boolean; complex: boolean; reasoning: string; explanation: string };
  /** The models planned, in order; the first is the one chosen. */
  route?: string[];
  document_sources?: unknown[];
  /** Style layers that applied, highest priority first. */
  style?: string[];
  visuals?: string;
  model_override?: string | null;
  /** MCP App pages tools showed with their results. */
  apps?: AppView[];
}

/** An MCP App page and the tool call it belongs to. */
export interface AppView {
  server: string;
  tool: string;
  uri: string;
  input?: Record<string, unknown>;
  result?: unknown;
}

export type OscarEvent =
  | { type: "submitted"; user: Message }
  | { type: "stream-start"; id: number; user: number; chat: number }
  | { type: "projects" }
  | { type: "work"; chat: number }
  | { type: "open-page"; chat: number; url: string }
  | { type: "delta"; id: number; chunk: string }
  | { type: "revise"; id: number }
  | { type: "activity"; id: number; tool: string; label: string | null; ok: boolean | null }
  | { type: "complete"; user: Message; assistant: Message }
  | { type: "memory" }
  | { type: "maintenance-error"; message: string }
  | { type: "checking"; message: string; provider?: string; done: number; total: number }
  | { type: "moving"; what: "box" | "folder"; done: number; total: number }
  | { type: "artifact"; id: number }
  | { type: "approval"; id: string; turn: number; tool: string; server: string; arguments: string; risk: Risk; reason: string; seconds: number; automation?: string; once_only?: boolean; folder?: string }
  | { type: "approval-end"; id: string; answer: string }
  | { type: "waiting"; id: number; provider: string; seconds: number }
  | { type: "automation-run"; automation: number; run: number; status: string }
  | { type: "notify"; title: string; body: string; automation: number; run: number }
  | { type: "initiated"; message: Message }
  | { type: "sign-in"; id: string; state: "waiting" | "connected" | "failed"; url: string | null; problem: string }
  | { type: "connect-offer"; turn: number; account: string; label: string; url?: string; reason: string; ready: boolean }
  /** From the desktop shell: a toast or the tray asked to show a run (0, 0 = the list). */
  | { type: "open-run"; automation: number; run: number };

export type Risk = "read" | "write" | "destructive" | "egress";
export type PermissionMode = "ask" | "secure" | "full";
export type MicMode = "wake" | "listen" | "push" | "off";
export type Transport = { kind: "stdio"; command: string; args: string[]; env: Record<string, string> } | { kind: "http"; url: string };
export interface McpServer {
  name: string;
  transport: Transport;
  enabled: boolean;
  secrets: string[];
  timeoutSeconds?: number;
}
export interface ServerStatus {
  name: string;
  state: "ready" | "connecting" | "failed" | "stopped" | "off" | "changed";
  tools: string[];
  changed?: string[];
  nowSays?: string[];
  scopes: string[];
  reports: string;
  problem: string;
}
export interface McpOverview {
  servers: McpServer[];
  status: ServerStatus[];
  rules: { scope: string; rule: "allow" | "ask" | "block" }[];
  mode: PermissionMode;
}
export interface Connector {
  id: string;
  name: string;
  summary: string;
  runtime: string;
  command: string;
  args: string[];
  needs_folder: boolean;
  license: string;
}
export interface ToolCall {
  id: number;
  created: string;
  origin: string;
  turn: number | null;
  server: string;
  tool: string;
  arguments: string;
  result: string;
  ok: boolean;
  ms: number;
  risk: Risk;
  decision: string;
}
export interface Skill {
  name: string;
  description: string;
  source: string;
  enabled: boolean;
  scripts: string[];
  license: string | null;
  problem: string | null;
}
export interface PluginRecord {
  name: string;
  version: string;
  description: string;
  servers: string[];
  enabled: boolean;
}
export interface PluginSummary {
  name: string;
  version: string;
  description: string;
  skills: { name: string; description: string; scripts: string[]; problem: string | null }[];
  servers: { name: string; runs: string; needs: string[] }[];
  ignored: string[];
  refused: string | null;
  digest: string;
}
export interface ModelUsage {
  model: string;
  minute: number;
  minute_limit: number | null;
  day: number;
  limited_today: number;
  tokens_in_today: number;
  tokens_out_today: number;
  tokens_measured: boolean;
  reported: { requests_left: number | null; requests_limit: number | null; tokens_left: number | null; tokens_limit: number | null; resets: string | null; updated: number } | null;
  cooldown_seconds: number | null;
}
export interface ProviderUsage {
  provider: string;
  name: string;
  mechanism: string;
  keys: { id: string; nickname: string; enabled: boolean; freeAccount?: boolean; rejected?: boolean; cooldownSeconds: number | null; models: ModelUsage[] }[];
  report: Record<string, any> | null;
  limits: ProviderLimits;
}
type PerWindow<T> = { rpm: T; rpd: T; tpm: T; tpd: T };
/** Key 1's use of each enabled model against its limits. A null limit is not published. */
export interface ProviderLimits {
  key: string | null;
  models: {
    id: string;
    name: string;
    used: PerWindow<number>;
    limit: PerWindow<number | null>;
    source: Partial<PerWindow<"headers" | "docs">>;
    neurons: { today: number; perMillionIn: number; perMillionOut: number } | null;
    note: string | null;
    docs: { url: string; read: string } | null;
    active: boolean;
  }[];
  neurons: { used: number; limit: number; reset: string; source: string; read: string } | null;
}

export type SearchMode = "auto" | "on" | "off";
export type Theme = "system" | "light" | "dark";

export interface Fallback {
  model: string;
  enabled: boolean;
  credential?: string;
  reasoning?: string;
}
export interface Waterfall {
  id: string;
  name: string;
  models: Fallback[];
}
export type InitiativeKind = "done" | "follow-up" | "rhythm";
/** One item of the "You" view: a memory, a task or a learned pattern, always with its source. */
export interface YouItem {
  kind: "memory" | "task" | "pattern";
  id: string;
  text: string;
  source?: number;
  when?: string;
  who?: string;
  count?: number;
  corrected?: boolean;
}
export interface YouView {
  people: YouItem[];
  rhythms: YouItem[];
  worries: YouItem[];
  followups: YouItem[];
}
export interface ImportItem {
  id: number;
  path: string;
  category: string;
  title: string;
  text: string;
  state: "pending" | "kept" | "dropped";
  memory?: number;
}
export interface MemoryImport {
  id: number;
  source: string;
  name: string;
  created: string;
  items: ImportItem[];
}
export interface Personalization {
  name: string;
  background: string;
  projects: string;
  profile: string;
  instructions: string;
  style?: string;
  length?: string;
  warmth?: string;
  enthusiasm?: string;
  headers?: string;
  emoji?: string;
  reading_level?: string;
  language?: string;
  /** "more" | "default" | "less" | "off": how readily OSCAR answers with views. */
  visuals?: string;
  /** OSCAR's character dials, "0".."4"; empty is the default (dry, "2"). */
  humor?: string;
  bluntness?: string;
  /** Instructions that apply only when a message is about this area. */
  areas?: { name: string; instructions: string }[];
}

export interface Limits {
  day_dollars: number | null;
  month_dollars: number | null;
  day_requests: number | null;
  /** Percent of the measured free pool automations leave for conversation. */
  keep_for_chat: number;
  at_limit: "free" | "stop";
}
export interface Spending {
  today: number;
  month: number;
  /** Some use was on a model with no listed price, so the dollars are a floor. */
  unpriced: boolean;
  requestsToday: number;
  paidKeys: number;
  limits: Limits;
  byProvider?: { today: Record<string, number>; month: Record<string, number> };
}

export interface Settings {
  model: string;
  reasoning: string;
  /** How hard waterfalls think. A chosen model uses its own levels in `reasoning`. */
  waterfall_thinking: "off" | "auto" | "deep";
  waterfall: Fallback[];
  waterfall_profiles: Waterfall[];
  spending_ceiling: string;
  /** What OSCAR may spend and send in a day or month; null is no limit. */
  limits: Limits;
  /** Most tokens background learning may use in a day. */
  background_daily_tokens: number;
  search_mode: SearchMode;
  search_paid_credits: string;
  search_provider: string;
  oscar_sources: string;
  searxng_url: string;
  personalization: Personalization;
  rich_ui: boolean;
  theme: Theme;
  learn: boolean;
  background_models: boolean;
  background_providers: string[];
  rotate_keys: boolean;
  permission_mode: PermissionMode;
  /** How OSCAR listens. Stored now; voice arrives with Slice 13 and opens no microphone before then. */
  mic_mode: MicMode;
  inputTokens: number;
  /** The local model recall uses to match meaning; empty model = word search only. */
  recall: { model: string; folder: string; megabytes: number; problem: string; memories_indexed: number };
}

export interface Status {
  configured: boolean;
  model: string;
  busy: boolean;
  learningDelayed: boolean;
  backgroundReady: boolean;
  memories: number;
}

export interface Task {
  id: number;
  text: string;
  source: number;
  state: "open" | "closed" | "cleared";
  resolved_source: number | null;
}

/** What a check run did; `stopped` says why a provider or model was not asked. */
export interface CheckReport {
  keys: unknown[];
  models: { model: string; chat?: string }[];
  skipped_fresh: number;
  stopped: string[];
}

export interface Check {
  probe: "chat" | "tools" | "vision" | "thinking";
  status: "works" | "rate-limited" | "auth-failed" | "unsupported" | "billing" | "failed" | "policy-blocked" | "gone" | "provider-down" | "tool-only" | "quota-used";
  detail: string;
  checked: number;
}

export interface Thinking {
  mode: "none" | "offon" | "lmh" | "custom" | string;
  levels: string[];
  field: string;
}

export interface CatalogModel {
  id: string;
  provider: string;
  model: string;
  name: string;
  context: number | null;
  output: number | null;
  vision: boolean | null;
  tools: boolean | null;
  reasoning: string[];
  reasoning_parameter: string | null;
  /** How OSCAR worked out its levels: guess, listed, confirmed, unconfirmed, refused or hand. */
  levels_source: string | null;
  /** The owner's own Thinking setting; null is Automatic. */
  thinking: Thinking | null;
  input_price: number | null;
  output_price: number | null;
  kind: string | null;
  latency_ms: number | null;
  enabled: boolean;
  free_here: boolean;
  verified: boolean;
  checks: Check[];
  quota: { requests_left: number | null; requests_limit: number | null; tokens_left: number | null; tokens_limit: number | null; updated: number } | null;
}

export interface CredentialSummary {
  id: string;
  nickname: string;
  source: string;
  enabled: number;
  cooldown_until: number;
  last_success: string | null;
  last_error: string | null;
  duplicate: number;
  free_account: boolean;
  last_check: number | null;
  last_check_status: string | null;
}

export interface Provider {
  id: string;
  name: string;
  base: string;
  protocol: string;
  auth: string;
  kind: "inference" | "search";
  enabled: boolean;
  docs?: string;
  credentials: CredentialSummary[];
  model_count: number;
  data_policy: string;
  bills_free_accounts: boolean;
  /** Cloudflare's account ID comes from CLOUDFLARE_ACCOUNT_ID through the loader; the value isn't sent. */
  account_from_environment?: boolean;
  /** Dev builds only: the key slot this run uses here; `using` 1 when there's no key `wanted`. */
  key_slot?: { wanted: number; using: number };
  /** An unofficial relay reselling other providers' models. */
  relay?: boolean;
  /** Whether Auto Free, Efficient and Super may use it (relays are off until switched on). */
  in_waterfalls: boolean;
}

export interface Memory {
  id: number;
  key: string;
  text: string;
  source: number;
  quote: string;
  value: string;
  aliases: string;
  state: "active" | "superseded" | "forgotten";
  replaces: number | null;
  created: string;
  updated: string | null;
  statement: string;
  occurred: string | null;
}

/** One of OSCAR's places, measured: its size and the drive it is on. */
export interface StoragePlace {
  path: string;
  bytes: number;
  drive: string;
  free: number;
  total: number;
}
export interface Storage {
  insides: StoragePlace;
  box: StoragePlace & { status?: { registered: boolean; location: string; disk_bytes: number; snapshot_bytes: number; version: string; image: string | null } };
  folder: StoragePlace & { creations?: number; received?: number };
}

/** Something OSCAR made (a deck, a document, a run's files), with every kept version. */
export interface Artifact {
  id: number;
  kind: "deck" | "doc" | "run";
  /** The title its content gave it. */
  title: string;
  /** Its own name: its files and its folder in Creations carry it. */
  name: string;
  /** The project it is filed under (Slice 08); none yet. */
  project: string | null;
  turn: number | null;
  created: string;
  /** Oldest first. */
  versions: { n: number; note: string; folder: string; files: string[]; problems: string[]; pages: number; preview: string[]; at: string }[];
}

export interface Canvas {
  id: number;
  reply: number;
  title: string;
  lang: string;
  /** Newest first. */
  versions: { id: number; content: string; note: string; at: string }[];
}

/** Every action the core accepts, with its argument and result. */
export interface Actions {
  status: [null, Status];
  send: [{ text: string; retryId?: number; attachments?: string[]; edits?: number; model?: string; aside?: number; automation?: number; chat?: number; openArtifact?: number }, { user: Message; assistant: Message }];
  projects: [null, ProjectsView];
  archivedProjects: [null, Project[]];
  createProject: [string, ProjectsView];
  renameProject: [{ id: number; name: string }, ProjectsView];
  archiveProject: [{ id: number; archived?: boolean }, ProjectsView];
  chats: [number | null, Chat[]];
  openChat: [number, ProjectsView];
  newChat: [number | null, ProjectsView];
  renameChat: [{ id: number; name: string }, ProjectsView];
  archiveChat: [{ id: number; archived?: boolean }, ProjectsView];
  moveChat: [{ chat: number; project: number | null }, ProjectsView];
  moveHomeTail: [{ from: number; project: number }, ProjectsView];
  useFolder: [string, ProjectsView];
  workFiles: [string | null, WorkEntry[]];
  workRead: [string, string];
  workChanges: [null, WorkChange[]];
  workTouched: [null, { path: string; how: string; created: string }[]];
  workRuns: [null, WorkRun[]];
  workRun: [string, { exit: number | null; output: string; place: string; changed: string[]; timed_out: boolean }];
  branch: [number, { setAside: number }];
  restoreSuperseded: [number, { restored: number }];
  exportMarkdown: [null, string];
  storage: [null, Storage];
  setUpBox: [null, Storage];
  resetBox: [null, Storage];
  moveBox: [string, Storage];
  moveOscarFolder: [string, Storage];
  driveSpace: [string, { path: string; free: number; total: number }];
  artifact: [number, Artifact];
  artifactsOf: [number, Artifact[]];
  made: [null, Artifact[]];
  renameArtifact: [{ artifact: number; name: string }, Artifact];
  artifactFile: [{ artifact: number; version: number; file: string }, { name: string; bytes: number; base64: string }];
  canvasOpen: [{ reply: number; title: string; lang: string; content: string }, Canvas];
  canvasSave: [{ canvas: number; content: string; note: string }, Canvas];
  appPage: [{ server: string; uri: string }, string];
  canvasPage: [{ canvas: number; version?: number | null }, string];
  appCall: [{ reply: number; server: string; tool: string; arguments: Record<string, unknown> }, unknown];
  cancel: [null, null];
  clearChat: [null, { boundary: number }];
  history: [{ visible?: boolean; chat?: number; before?: number; after?: number; search?: string; sort?: string; from?: string; to?: string } | null, Message[]];
  around: [number, Message[]];
  source: [number, Message | null];
  responseDetails: [number, ReplyDetails | null];
  turnTrace: [number, TurnTrace | null];
  alternative: [string, { model: string; name: string } | null];
  draft: [null, string];
  saveDraft: [string, null];
  draftAttachments: [null, string[]];
  saveDraftAttachments: [string[], null];
  componentState: [{ message: number; component: string }, unknown];
  saveComponentState: [{ message: number; component: string; state: unknown }, null];
  memories: [{ search?: string; state?: Memory["state"]; before?: number } | null, Memory[]];
  edit: [{ id?: number; source?: number; text?: string }, null];
  forget: [number, null];
  clear: [null, null];
  tasks: [null, Task[]];
  importAttachment: [{ name: string; data: string }, AttachmentRef & { chunks: number }];
  attachmentInfo: [string, AttachmentRef | null];
  attachmentPreview: [{ id: string; chunk?: number }, { name: string; image?: string; text?: string }];
  settings: [null, Settings];
  setSettings: [Partial<Settings>, Settings];
  cloudProviders: [null, Provider[]];
  cloudModels: [{ provider?: string } | null, CatalogModel[]];
  autoFree: [null, AutoFree];
  discoverModels: [{ provider: string }, { models: number }];
  /** The owner's own endpoints: save, list without keeping, keep the picked, delete, check. */
  saveProvider: [{ id?: string; name: string; base: string; protocol: string; auth?: string }, Provider];
  listModels: [{ provider: string }, { model: string; name: string; context: number | null; reasoning: string[]; levels_source: string | null; added: boolean }[]];
  setCustomModels: [{ provider: string; models: { model: string; context?: number; thinking?: Thinking | null }[] }, unknown];
  setThinking: [{ id: string; thinking: Thinking }, CatalogModel];
  setRelayWaterfalls: [{ provider: string; on: boolean }, null];
  removeProvider: [string, null];
  checkEndpoint: [string, { checked: number; works: number }];
  saveCredential: [{ provider: string; nickname?: string; secret: string; id?: string }, { id: string }];
  credentialAction: [{ id: string; enabled?: boolean; remove?: boolean; free_account?: boolean }, null];
  toggleModel: [{ id: string; enabled: boolean }, null];
  toggleModels: [{ provider?: string; enabled: boolean }, number];
  setNeverBills: [{ provider: string; on: boolean }, null];
  checkModels: [{ provider?: string; model?: string; force?: boolean } | null, CheckReport];
  mcpServers: [null, McpOverview];
  connectors: [null, { connectors: Connector[]; shelf: Shelf[]; runtimes: Record<string, boolean>; githubReady: boolean }];
  searchRegistry: [string, { results: RegistryHit[]; hidden: number }];
  googleApps: [null, GoogleApps];
  addConnector: [{ id: string; name: string; folder?: string | null }, McpOverview];
  saveMcpServer: [{ server: McpServer; secrets?: [string, string | null][] | null; previous?: string | null }, McpOverview];
  removeMcpServer: [string, McpOverview];
  trustMcpServer: [string, McpOverview];
  setToolRule: [{ scope: string; rule: string | null }, McpOverview];
  toolCalls: [{ search?: string; before?: number } | null, ToolCall[]];
  answerApproval: [{ id: string; answer: "once" | "session" | "always" | "deny" }, null];
  skills: [null, Skill[]];
  setSkillEnabled: [{ name: string; enabled: boolean }, Skill[]];
  draftSkill: [null, { name: string; description: string; body: string }];
  saveSkill: [{ name: string; description: string; body: string; replace?: boolean }, Skill[]];
  plugins: [null, PluginRecord[]];
  inspectPlugin: [string, PluginSummary];
  installPlugin: [{ folder: string; digest: string }, PluginSummary];
  setPluginEnabled: [{ name: string; enabled: boolean }, PluginRecord[]];
  removePlugin: [string, PluginRecord[]];
  usage: [null, ProviderUsage[]];
  refreshUsage: [string, Record<string, any>];
  connections: [null, { connections: Connection[]; googleClient: boolean; signingIn: string | null }];
  you: [null, YouView];
  correctPattern: [{ key: string; text: string }, null];
  forgetPattern: [string, null];
  hush: [{ kind: InitiativeKind; span: "hour" | "tomorrow" | "day" | "week" | "forever" | "off" }, [InitiativeKind, string | null][]];
  hushes: [null, [InitiativeKind, string | null][]];
  lookAround: [null, Message | null];
  importMemories: [{ source: string; name: string; data?: string; text?: string }, MemoryImport];
  imports: [null, MemoryImport[]];
  reviewImport: [{ id: number; decisions: { id: number; keep: boolean; text?: string }[] }, MemoryImport];
  importPrompt: [null, string];
  setAccount: [{ id: string; role?: "oscar" | "personal" | "other" | ""; label?: string }, { connections: Connection[]; googleClient: boolean; signingIn: string | null }];
  connectAccount: [{ kind: "google" | "mcp"; url?: string; name?: string }, null];
  cancelSignIn: [null, null];
  declineConnect: [number, null];
  revokeConnection: [string, null];
  searchSkills: [string, SkillListing[]];
  installSkill: [{ source: string; skillId: string }, { name: string; description: string; license: string | null; scripts: string[]; from: string }];
  importSkill: [string, { name: string; description: string; license: string | null; scripts: string[]; from: string }];
  automations: [null, { automations: Automation[]; running: Record<string, number> }];
  describeAutomation: [{ text: string; question?: string | null; answer?: string | null }, Described];
  automationThread: [number, { automation: Automation; runs: Run[]; items: Message[] }];
  automationDay: [null, { start: string; now: string; zone: string; marks: DayMark[] }];
  automationSuggestions: [null, Suggestion[]];
  saveAutomation: [{ id?: number; draft: Draft }, Automation];
  setAutomationPaused: [{ id: number; paused: boolean }, Automation];
  runAutomation: [number, null];
  stopAutomationRun: [number, { stopped: boolean }];
  deleteAutomation: [number, { deleted: number }];
  automationRuns: [{ automation?: number; limit?: number }, Run[]];
  automationProposals: [number, Proposal[]];
  confirmProposal: [{ id: number; grants: string[]; draft?: Draft }, Automation];
  dismissProposal: [number, null];
  usagePool: [null, PoolUsage];
  searchUsage: [null, SearchUsage];
  searxngStatus: [null, { docker: "missing" | "stopped" | "ready"; container: string; url: string | null }];
  searxngSetup: [null, { docker: "missing" | "stopped" | "ready"; container: string; url: string | null }];
  searxngRemove: [null, { docker: "missing" | "stopped" | "ready"; container: string; url: string | null }];
  tryOscarSearch: [string, { results: { url: string; title: string; content: string; score: number; via: string[] }[]; skipped: { source: string; why: string }[] }];
}

export type PollSource = { kind: "url"; url: string } | { kind: "search"; query: string } | { kind: "tool"; tool: string; arguments: unknown };
export type Trigger =
  | { kind: "reminder"; at: string }
  | { kind: "schedule"; cron: string }
  | { kind: "files"; folder: string }
  | { kind: "poll"; source: PollSource; everyMinutes: number };
export interface Budget {
  steps: number;
  seconds: number;
  tokens: number;
  cost: number;
  runsPerDay: number;
}
export interface Draft {
  name: string;
  instructions: string;
  trigger: Trigger;
  zone: string;
  grants: string[];
  budget: Budget;
  notify: "always" | "problems" | "never";
  missed: "once" | "skip";
  /** A model for this automation; absent uses the chat's choice. */
  model?: string;
}
export interface Run {
  id: number;
  automation: number;
  started: string;
  finished: string | null;
  status: "running" | "waiting" | "done" | "failed" | "stopped" | "limit" | "skipped" | "missed";
  cause: string;
  output: string;
  error: string;
  ms: number;
  tokens: number;
  requests: number;
  cost: number;
  model: string;
  message: number | null;
}
export interface Automation extends Draft {
  id: number;
  state: "active" | "paused";
  reason: string;
  failures: number;
  nextRun: string | null;
  lastRun: Run | null;
  created: string;
}
export interface Proposal {
  id: number;
  draft: Draft;
  asked: string[];
  tainted: boolean;
  state: "open" | "creating" | "created" | "dismissed";
  automation: number | null;
  nextRuns: string[];
}
export interface PoolMember {
  model: string;
  name: string;
  provider: string;
  left: number | null;
  limit: number | null;
  source: "measured" | "measured, shared" | "not reported";
  resets: string | null;
  countedToday: number;
}
export interface UsageWindow {
  window: "session" | "five_hours" | "day" | "week";
  label: string;
  since: number;
  requests: number;
  rateLimited: number;
  tokens: number;
  tokensSource: "measured" | "estimated";
  automationRequests: number;
  automationTokens: number;
}
export interface PoolUsage {
  pool: { members: PoolMember[]; left: number; limit: number; fraction: number | null; label: string };
  spending: Spending;
  windows: UsageWindow[];
  windowsLabel: string;
  history: { day: string; requests: number; rateLimited: number; tokens: number; tokensSource: string; automationRuns: number; automationRequests: number; providers?: Record<string, number> }[];
  breakdown?: { order: string[]; topModels: { provider: string; model: string; requests: number }[]; days: number };
}
export interface SearchKey {
  provider: string;
  id: string;
  nickname: string;
  enabled: boolean;
  used?: number | null;
  limit?: number | null;
  planUsed?: number | null;
  planLimit?: number | null;
  counted?: string;
  problem?: string;
}
export interface OpenSource {
  id: string;
  on: boolean;
  ok: boolean;
  count: number;
  ms: number;
  at: number | null;
  note: string;
  resting: boolean;
}
export interface SearchUsage {
  engine: string | null;
  keys: SearchKey[];
  /** OSCAR Search, OSCAR's own keyless engine: its sources and how each answered last. */
  oscar?: { available: boolean; sources: OpenSource[]; searxng_url: string; searched: number };
}
export type ActionName = keyof Actions;

/** An account or server OSCAR can reach, as one row. */
export interface Connection {
  id: string;
  kind: "google" | "mcp" | "server";
  label: string;
  who: string;
  /** Whose it is: OSCAR's own, the owner's personal one, or another of theirs; empty until set. */
  role?: "oscar" | "personal" | "other" | "";
  state: "connected" | "connecting" | "expired" | "failed" | "off" | "held" | "stopped" | "changed" | "idle";
  reaches: string[];
  trust: string[];
  servers: string[];
  tools: string[];
  expires: string | null;
  problem: string;
  activity: ToolCall[];
}
/** One place on Orbit's shelf: a connector tested with OSCAR. */
export interface Shelf {
  id: string;
  name: string;
  about: string;
  /** Its Simple Icons mark, or "" for none. */
  mark: string;
  how: "google" | "oauth" | "open" | "local";
  url: string;
  connector: string;
  header: string;
}
/** A server in the MCP Registry; never tested by OSCAR unless `tested`. */
export interface RegistryHit {
  name: string;
  title: string;
  description: string;
  version: string;
  url: string | null;
  needs: number;
  package: { kind: string; id: string; version: string } | null;
  tested: boolean;
}
export interface GoogleAccount { id: string; label: string; who: string; /** Whose it is; empty until the owner says. */ role?: "oscar" | "personal" | "other" | ""; scopes: string[]; servers: string[]; connected: string; expires: string | null; state: string }
export interface GoogleApps {
  /** OSCAR's OAuth client is on this machine. */
  ready: boolean;
  apps: { id: string; name: string; tools: { name: string; risk: Risk }[] }[];
  accounts: GoogleAccount[];
}
export interface SkillListing { source: string; skillId: string; name: string; installs: number; installed: boolean }
export interface Described {
  draft: Draft | null;
  question: { text: string; options: string[] } | null;
  nextRuns: string[];
  worksBestWith: "google" | null;
  problem: string | null;
}
/** A run today, or a time still due today, for the day ring. */
export interface DayMark { automation: number; at: string; kind: string; run?: number }
export interface Suggestion { text: string; memory: number; quote: string; worksBestWith: "google" | null }

/** What Auto Free would pick now, and why, in a few words. */
export interface AutoFree {
  pick: { id: string; name: string; provider: string } | null;
  reason: string;
  next: { id: string; name: string; provider: string }[];
  resting: string[];
}

/** One turn's trace (crate::trace, version 1): no message text, no keys. */
export interface TurnTrace {
  version: number;
  started: string;
  ms: number;
  outcome: string;
  calls: { provider: string; model: string; key: string; start_ms: number; end_ms?: number | null; status: number; limits: Record<string, string>; usage: Record<string, any>; error?: string }[];
  waits: { provider: string; seconds: number; at_ms: number }[];
  tools: { tool: string; ms: number; ok: boolean; end_ms: number }[];
  memories: number[];
  parts: Record<string, number | string>;
  errors: string[];
}
