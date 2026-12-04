// What the window knows, kept in one place. The Orb's state is derived from real events.
import { bridge, type Bridge, type PanelBrowser } from "./bridge";
import type { Face } from "./orb";
import { quietFrom, quietKinds, type Act, type Look } from "./quick.svelte";
import type { InitiativeKind, Actions, Chat, Project, ProjectsView, Artifact, Storage, Canvas, Activity, AttachmentRef, Automation, PoolUsage, SearchUsage, ProviderUsage, Risk, CatalogModel, Message, OscarEvent, Provider, ReplyDetails, Settings, Status, Task } from "./types";

export type Page = "conversation" | "made" | "memories" | "automations" | "orbit" | "settings";
export type OrbState = "idle" | "listening" | "thinking" | "tool" | "writing" | "waiting" | "error";

export interface LiveStep {
  tool: string;
  label: string | null;
  ok: boolean | null;
}
export interface Approval {
  id: string;
  turn: number;
  tool: string;
  server: string;
  arguments: string;
  risk: Risk;
  reason: string;
  /** The automation whose unattended run is asking, if it is one. */
  automation?: string;
  /** Only "Allow once" fits: a secret, a write outside the folder, or ask-every-time. */
  once_only?: boolean;
  /** The folder a read outside the chat's folder would open for this chat. */
  folder?: string;
  /** When the request lapses, in ms since the epoch. */
  until: number;
}
export interface Notice {
  kind: "error" | "limit" | "info";
  text: string;
  retry?: number;
  seconds?: number;
}

class App {
  page = $state<Page>("conversation");
  settings = $state<Settings | null>(null);
  status = $state<Status | null>(null);
  models = $state<CatalogModel[]>([]);
  providers = $state<Provider[]>([]);
  tasks = $state<Task[]>([]);
  rows = $state<Message[]>([]);
  details = $state<Record<number, ReplyDetails>>({});
  streaming = $state<{ id: number; user: number; text: string; steps: LiveStep[]; wait?: { provider: string; until: number } } | null>(null);
  /** Ticks once a second while a reply waits out a provider's limit, so the countdown moves. */
  clock = $state(Date.now());
  #ticker: ReturnType<typeof setInterval> | null = null;
  typing = $state(false);
  notice = $state<Notice | null>(null);
  systemDark = $state(matchMedia("(prefers-color-scheme: dark)").matches);
  railPinned = $state(localRead("oscar.rail") === "pinned");
  /** Live projects, most recently used first. */
  projects = $state<Project[]>([]);
  archivedProjects = $state(0);
  /** The open chat: 0 is home (the main chat). */
  chat = $state(0);
  /** The open chat's project; null is home. */
  project = $state<number | null>(null);
  /** The open project's chats, newest talk first. */
  chats = $state<Chat[]>([]);
  /** Every project's chats for the sidebar, newest talk first; key 0 holds loose chats. */
  chatsOf = $state<Record<number, Chat[]>>({});
  /** The chat a reply is streaming into, which may not be the open one. */
  streamChat = $state<number | null>(null);
  /** The project that reply belongs to (its moon pulses), if any. */
  streamProject = $state<number | null>(null);
  /** The side canvas for the open chat's work folder, and which of its views is up. */
  workOpen = $state(localRead("oscar.work") === "open");
  workTab = $state<"files" | "changes" | "terminal" | "browser">("changes");
  /** Bumps when the work folder changed or a command ran: the side canvas reads again. */
  workTick = $state(0);
  /** A page OSCAR opened in the Browser tab ("open X in your browser"). */
  workUrl = $state("");
  /** The open chat's work folder: its own, else its project's. */
  get workFolder() {
    const chat = this.chats.find((c) => c.id === this.chat);
    return chat?.folder || this.projects.find((p) => p.id === this.project)?.folder || "";
  }
  showWork(open: boolean) {
    this.workOpen = open;
    try { localStorage.setItem("oscar.work", open ? "open" : "closed"); } catch {}
    if (open) (this.canvas = null), (this.sheet = null);
  }
  /** Picks a folder to work in: the open project's, or at home a new project named after it. */
  async addFolder() {
    const folder = await this.pickFolder();
    if (!folder) return;
    try {
      const v = await this.#api.call("useFolder", folder);
      if (this.#view(v)) await this.reloadRows();
      this.page = "conversation";
      this.showWork(true);
    } catch (e) {
      this.notice = { kind: "info", text: (e as Error).message };
    }
  }
  ready = $state(false);
  /** The model check's latest progress line, while it runs. */
  checking = $state<string | null>(null);
  /** Providers whose models are being checked now: how many are done out of how many. */
  checks = $state<Record<string, { done: number; total: number }>>({});
  /** Tool calls waiting for the owner, keyed by request id. */
  approvals = $state<Approval[]>([]);
  usage = $state<ProviderUsage[]>([]);
  /** Live readings for the Tools rail item and its sections. */
  tools = $state({ ready: 0, skills: 0, calls: 0 });
  automations = $state<Automation[]>([]);
  /** Automation id → the run going now. */
  running = $state<Record<string, number>>({});
  /** A run a toast or the tray asked to show; the Automations page opens it. */
  openRun = $state<{ automation: number; run: number } | null>(null);
  /** Signing in to an account: the page to open while waiting, or why it failed. */
  signIn = $state<{ id: string; state: "waiting" | "connected" | "failed"; url: string | null; problem: string } | null>(null);
  /** Counts finished sign-ins, so a page can reload the moment one ends. */
  signedIn = $state(0);
  /** The Connect card a turn is waiting on, if any. */
  connectOffer = $state<{ turn: number; account: string; label: string; url?: string; reason: string; ready: boolean } | null>(null);
  pool = $state<PoolUsage | null>(null);
  /** Each search key's credits this month; read when Search or the usage popover opens. */
  search = $state<SearchUsage | null>(null);
  /** Which Settings section to open next (the rail's usage meter opens Usage). */
  settingsSection = $state<string | null>(null);
  /** The waterfall the Waterfalls page opens on: an id, "" for a new one, null for none. */
  waterfallFocus = $state<string | null>(null);
  #api!: Bridge;

  get theme(): "light" | "dark" {
    const chosen = this.settings?.theme ?? "system";
    return chosen === "system" ? (this.systemDark ? "dark" : "light") : chosen;
  }
  get busy() {
    return this.streaming !== null;
  }
  /** Rows up to this id were there when the chat opened; only newer ones arrive with motion. */
  arrivedAfter = $state(Number.MAX_SAFE_INTEGER);
  /** A memory to open on the Memories page (from "Open the memory" elsewhere). */
  memoryFocus = $state<number | null>(null);
  openMemory(id: number) {
    this.memoryFocus = id;
    this.page = "memories";
  }
  /** The floating Orb is on (Settings → Companion); remembered on this PC. */
  floating = $state(localRead("oscar.floatOrb") === "on");
  async setFloating(on: boolean) {
    this.floating = (await (await bridge).floatOrb(on)) && on;
    localWrite("oscar.floatOrb", this.floating ? "on" : "");
    return this.floating;
  }
  /** What speaking first is hushed for: kind → until (null for good). */
  hushes = $state<[InitiativeKind, string | null][]>([]);
  async loadHushes() {
    this.hushes = await this.#api.call("hushes", null).catch(() => this.hushes);
  }
  /** The newest row when the owner last asked from the Orb; its reply is shown there. */
  askedAfter = $state<number | null>(null);
  /** OSCAR's quick controls as they are now, for the floating Orb, the tray and Settings. */
  look(shape: string): Look {
    const s = this.settings;
    let reply = "";
    if (this.askedAfter !== null) {
      const after = this.askedAfter;
      reply = this.streaming?.text || (this.rows.findLast((r) => r.role === "assistant" && r.id > after)?.content ?? "");
      // The Orb shows words only: views, code and Markdown marks stay in OSCAR's window.
      reply = reply
        .replace(/```[\s\S]*?(```|$)/g, " ")
        .replace(/[*_`#>]+/g, "")
        .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
        .replace(/\s+/g, " ")
        .trim();
    }
    return {
      face: this.face,
      theme: this.theme,
      mic: s?.mic_mode ?? "off",
      access: s?.permission_mode ?? "secure",
      quiet: quietFrom(this.hushes),
      model: s?.model ?? "",
      busy: this.busy,
      reply: reply.length > 320 ? reply.slice(0, 320).trimEnd() + "…" : reply,
      asking: this.askedAfter !== null && this.busy,
      shape,
    };
  }
  /** One way to change a quick control, whoever asked: the Orb, the tray or Settings. */
  async quick(a: Act) {
    switch (a.do) {
      case "mic":
        return this.choose({ mic_mode: a.value });
      case "access":
        return this.choose({ permission_mode: a.value });
      case "model":
        return this.choose({ model: a.value });
      case "quiet":
        for (const kind of quietKinds) this.hushes = await this.#api.call("hush", { kind, span: a.value });
        return;
      case "ask":
        if (!a.value.trim() || this.busy) return;
        this.askedAfter = Math.max(0, ...this.rows.map((r) => r.id));
        return this.send(a.value.trim());
      case "open":
        return (await bridge).showWindow();
      case "prefs":
        this.settingsSection = "companion";
        this.page = "settings";
        return (await bridge).showWindow();
      case "hide":
        return void (await this.setFloating(false));
      case "show":
        return void (await this.setFloating(true));
      case "quit":
        return (await bridge).quit();
    }
  }
  /** A reply just landed: the Orb is pleased for a moment. */
  pleased = $state(false);
  #pleasedTimer: ReturnType<typeof setTimeout> | undefined;
  /** When the owner last touched the window; read once a minute for "asleep". */
  touched = $state(Date.now());
  minute = $state(Date.now());
  online = $state(typeof navigator === "undefined" ? true : navigator.onLine);
  /** The newest initiative message the owner has seen. */
  seenInitiative = $state(Number(localRead("oscar.seenInitiative") ?? 0));
  /** OSCAR spoke first and the owner hasn't looked yet. */
  get nudging(): boolean {
    return this.rows.some((r) => r.origin?.startsWith("initiative:") && r.id > this.seenInitiative);
  }
  seeInitiative(id: number) {
    if (id <= this.seenInitiative) return;
    this.seenInitiative = id;
    localWrite("oscar.seenInitiative", String(id));
  }
  /**
   * The Orb's face, from real state only. The order is what matters most to the owner:
   * can't reach a model, then something waiting on them, then what OSCAR is doing now,
   * then how things went, then the quiet states.
   */
  get face(): Face {
    const s = this.streaming;
    const n = this.notice;
    if (!this.online || (n?.kind === "error" && /reach|network|offline|connect|unavailable|timed out|\b50[23]\b/i.test(n.text))) return "offline";
    if (this.approvals.length) return "curious";
    if (this.limitLeft || n?.kind === "limit") return "limit";
    if (n?.kind === "error") return "error";
    if (s) {
      if (s.steps.some((step) => step.ok === null)) return "working";
      if (!s.text && s.steps.at(-1)?.ok === false) return "unsure";
      return s.text ? "writing" : "thinking";
    }
    if (this.pleased) return "pleased";
    if (this.nudging) return "nudge";
    if (this.automations.some((a) => a.state === "paused" && a.reason && !/^Paused by you/.test(a.reason))) return "concerned";
    if (this.typing) return "listening";
    const hour = new Date(this.minute).getHours();
    if (this.minute - this.touched > 15 * 60_000 && (hour >= 23 || hour < 6)) return "asleep";
    return "idle";
  }
  get orb(): OrbState {
    if (this.approvals.length) return "waiting";
    if (this.limitLeft) return "waiting";
    if (this.notice?.kind === "limit") return "waiting";
    if (this.notice?.kind === "error") return "error";
    const s = this.streaming;
    if (s) {
      if (s.steps.some((step) => step.ok === null)) return "tool";
      return s.text ? "writing" : "thinking";
    }
    return this.typing ? "listening" : "idle";
  }
  /** Seconds left in a provider's rate-limit pause, while the live reply waits it out. */
  get limitLeft(): number {
    const w = this.streaming?.wait;
    return w ? Math.max(0, Math.ceil((w.until - this.clock) / 1000)) : 0;
  }
  /** What the Orb would say about itself. */
  get narration(): string {
    const s = this.streaming;
    switch (this.orb) {
      case "tool":
        return toolPhrase(s?.steps.findLast((x) => x.ok === null)?.tool ?? "");
      case "thinking":
        return "Thinking";
      case "writing": {
        const used = s ? (this.details[s.id]?.memories?.length ?? 0) : 0;
        return used ? `Writing from ${used} memories` : "Writing";
      }
      case "waiting":
        if (this.approvals.length) return "Waiting for your answer";
        if (this.limitLeft) return `Waiting for ${this.streaming!.wait!.provider.replace(/\s*Cloud$/, "")}'s limit, ~${this.limitLeft} s`;
        return "Waiting for the free limit";
      case "error":
        return "Something went wrong";
      case "listening":
        return "Listening";
      default:
        if (this.status && !this.status.configured) return "Needs a provider key to talk";
        return this.status?.memories ? `Ready · knows ${this.status.memories} ${this.status.memories === 1 ? "thing" : "things"} about you` : "Ready";
    }
  }
  get currentModel(): CatalogModel | undefined {
    return this.models.find((m) => m.id === this.settings?.model);
  }

  async start() {
    this.#api = await bridge;
    addEventListener("online", () => (this.online = true));
    addEventListener("offline", () => (this.online = false));
    const touch = () => (this.touched = Date.now());
    addEventListener("pointerdown", touch, { passive: true });
    addEventListener("keydown", touch, { passive: true });
    setInterval(() => (this.minute = Date.now()), 30_000);
    this.panelBrowser = this.#api.browser;
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", (e) => (this.systemDark = e.matches));
    this.#api.listen((e) => this.#on(e));
    const [settings, status, rows, tasks, models, providers] = await Promise.all([
      this.#api.call("settings", null),
      this.#api.call("status", null),
      this.#api.call("history", { visible: true }),
      this.#api.call("tasks", null).catch(() => []),
      this.#api.call("cloudModels", null).catch(() => []),
      this.#api.call("cloudProviders", null).catch(() => []),
    ]);
    Object.assign(this, { settings, status, rows, tasks, models, providers });
    void this.loadHushes();
    this.arrivedAfter = Math.max(0, ...rows.map((r) => r.id));
    await Promise.all(rows.filter((r) => r.role === "assistant").map((r) => this.loadDetails(r.id)));
    const failed = rows.findLast((r) => r.role === "user" && r.status !== "complete");
    if (failed && new URLSearchParams(location.search).get("scene") === "limited")
      this.notice = { kind: "limit", text: "GroqCloud's free limit is used up for a moment.", retry: failed.id, seconds: 42 };
    else if (failed) this.notice = { kind: "error", text: "That reply didn't finish.", retry: failed.id };
    this.ready = true;
    void this.loadUsage();
    void this.loadTools();
    void this.loadAutomations();
    void this.loadPool();
    void this.loadMade();
    void this.loadProjects();
  }
  #view(v: ProjectsView) {
    const moved = v.chat !== this.chat;
    Object.assign(this, { projects: v.projects, archivedProjects: v.archived, chat: v.chat, project: v.project, chats: v.chats });
    return moved;
  }
  async loadProjects() {
    this.#view(await this.#api.call("projects", null));
    await this.loadChats();
  }
  /** The sidebar's chats under each project (and loose ones under home). */
  async loadChats() {
    const ids = [0, ...this.projects.map((p) => p.id)];
    const lists = await Promise.all(ids.map((id) => this.#api.call("chats", id || null).catch(() => [] as Chat[])));
    this.chatsOf = Object.fromEntries(ids.map((id, i) => [id, lists[i]!]));
  }
  /** Changes projects or chats; a change of chat brings its conversation. */
  async projectsDo<A extends "createProject" | "renameProject" | "archiveProject" | "openChat" | "newChat" | "renameChat" | "archiveChat" | "moveChat" | "moveHomeTail">(action: A, arg: Actions[A][0]) {
    const v = (await this.#api.call(action, arg as never)) as ProjectsView;
    if (this.#view(v) || action === "moveHomeTail") await this.reloadRows();
    void this.loadChats();
    if (this.page !== "conversation" && action !== "renameProject" && action !== "renameChat") this.page = "conversation";
    return v;
  }
  openChat(id: number) {
    if (id === this.chat) return void (this.page = "conversation");
    void this.projectsDo("openChat", id);
  }
  /** A project's most recent chat, else a new one. */
  openProject(id: number) {
    if (this.project === id && this.page === "conversation") return;
    void this.#api.call("chats", id).then((list) => (list[0] ? this.openChat(list[0].id) : this.projectsDo("newChat", id)));
  }
  /** Everything OSCAR made, newest first (the Made page). */
  made = $state<Artifact[]>([]);
  /** The newest made thing the owner has seen on the Made page. */
  madeSeen = $state(Number(localStorage.getItem("oscar.madeSeen") ?? 0));
  async loadMade() {
    this.made = await this.call("made", null).catch(() => this.made);
  }
  seeMade() {
    this.madeSeen = Math.max(0, ...this.made.map((a) => a.id));
    localStorage.setItem("oscar.madeSeen", String(this.madeSeen));
  }
  /** What the Made rail item says: how many are new since the owner last looked, else how many. */
  get madeReading(): string {
    const fresh = this.made.filter((a) => a.id > this.madeSeen).length;
    if (fresh && this.madeSeen) return `${fresh} new`;
    return this.made.length ? `${this.made.length}` : "";
  }
  async renameMade(id: number, name: string) {
    const a = await this.call("renameArtifact", { artifact: id, name });
    if (this.sheet?.id === id) this.sheet = a;
    await this.loadMade();
    return a;
  }
  async loadAutomations() {
    const a = await this.call("automations", null).catch(() => null);
    if (a) Object.assign(this, { automations: a.automations, running: a.running });
  }
  async loadSearch() {
    this.search = await this.call("searchUsage", null).catch(() => this.search);
  }
  /** Search credits left this month on the provider web search uses, summed over its keys. */
  get searchCredits(): { left: number; of: number; provider: string } | null {
    const engine = this.search?.engine;
    const keys = this.search?.keys.filter((k) => k.provider === engine && k.enabled && typeof k.limit === "number") ?? [];
    if (!engine || !keys.length) return null;
    const of = keys.reduce((a, k) => a + (k.limit ?? 0), 0);
    return { left: Math.max(0, of - keys.reduce((a, k) => a + (k.used ?? 0), 0)), of, provider: engine };
  }
  /** The free pool and OSCAR's own windows. */
  async loadPool() {
    this.pool = await this.call("usagePool", null).catch(() => this.pool);
  }
  /** What the Automations rail item says: who needs the owner, else when the next run is. */
  get automationsReading(): string {
    if (this.approvals.some((a) => a.automation)) return "needs you";
    const running = Object.keys(this.running).length;
    if (running) return `${running} running`;
    const next = this.automations.filter((a) => a.state === "active" && a.nextRun).map((a) => utc(a.nextRun!)).sort((a, b) => +a - +b)[0];
    if (next) return next.toDateString() === new Date().toDateString() ? next.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }) : next.toLocaleDateString(undefined, { weekday: "short" });
    return this.automations.length ? `${this.automations.length}` : "";
  }
  async loadDetails(id: number) {
    const d = await this.#api.call("responseDetails", id).catch(() => null);
    if (d) this.details[id] = d;
  }
  async send(text: string, attachments: string[] = [], retryId?: number, more: { edits?: number; model?: string; aside?: number } = {}) {
    this.notice = null;
    try {
      await this.#api.call("send", { text, attachments, retryId, chat: this.chat, openArtifact: this.sheet?.id, ...more });
      // An edit or a regeneration set earlier turns aside: show them folded.
      if (more.edits) await this.reloadRows();
    } catch (e) {
      const message = (e as Error).message;
      const seconds = Number(message.match(/(\d+) seconds?/)?.[1]);
      const user = this.rows.findLast((r) => r.role === "user");
      this.notice = /stopped/i.test(message)
        ? null
        : /rate limit/i.test(message)
          ? { kind: "limit", text: message, retry: user?.id, seconds: seconds || 30 }
          : { kind: "error", text: message, retry: user?.id };
      this.streaming = null;
    }
  }
  /** A piece of a reply open beside the conversation, with its versions (newest first). */
  canvas = $state<Canvas | null>(null);
  /** Set by the open canvas: saves its unsaved text, false if that failed. */
  canvasFlush: (() => Promise<boolean>) | null = null;
  async openCanvas(reply: number, title: string, lang: string, content: string) {
    if (this.canvasFlush && !(await this.canvasFlush())) return;
    this.canvas = await this.#api.call("canvasOpen", { reply, title, lang, content });
    this.sheet = null;
  }
  /** OSCAR's three places, measured; null until Storage is first opened. */
  storage = $state<Storage | null>(null);
  /** A move under way, from the core's progress events. */
  moving = $state<{ what: "box" | "folder"; done: number; total: number } | null>(null);
  async loadStorage() {
    this.storage = await this.#api.call("storage", null).catch(() => this.storage);
  }
  async storageAction(action: "setUpBox" | "resetBox" | "moveBox" | "moveOscarFolder", arg: string | null) {
    this.moving = null;
    try {
      this.storage = await this.#api.call(action, arg as never);
    } finally {
      this.moving = null;
    }
  }
  async openPlace(which: "folder" | "box" | "insides") {
    return (await bridge).openPlace(which);
  }
  /** Something OSCAR made, open in the sheet beside the conversation. */
  sheet = $state<Artifact | null>(null);
  async openSheet(id: number) {
    if (this.canvasFlush && !(await this.canvasFlush())) return;
    this.canvas = null;
    this.sheet = await this.#api.call("artifact", id);
  }
  #pages = new Map<string, Promise<string>>();
  /** A kept page image as a data URL, read once. */
  pageImage(artifact: number, version: number, file: string): Promise<string> {
    const key = `${artifact}/${version}/${file}`;
    let p = this.#pages.get(key);
    if (!p) {
      p = this.#api.call("artifactFile", { artifact, version, file }).then((f) => `data:image/png;base64,${f.base64}`);
      p.catch(() => this.#pages.delete(key));
      this.#pages.set(key, p);
    }
    return p;
  }
  async artifactFile(artifact: number, version: number, file: string, how: "open" | "reveal" | "save") {
    return (await bridge).artifactFile(artifact, version, file, how);
  }
  /** Text a page or tool offered for the composer; the composer takes it and clears it. */
  prefill = $state("");
  /** A file the composer should take: the open page, read because the owner asked. */
  attachThis = $state<(AttachmentRef & { page?: string }) | null>(null);
  /** The side panel's browser; null outside the desktop app (and until the bridge is up). */
  panelBrowser = $state.raw<PanelBrowser | null>(null);
  /** Reads the panel's open page now and attaches it to the next message as a text file. */
  async askAboutPage() {
    const b = this.panelBrowser;
    if (!b) return;
    const p = await b.read();
    const host = new URL(p.url).hostname;
    const body = `# ${p.title || host}

Source: ${p.url}
Read from the page open in OSCAR's browser on ${new Date().toLocaleString()}.${p.cut ? " The page is longer; this is its start." : ""}

${p.text}
`;
    const name = `${(p.title || host).replace(/[\/:*?"<>|\x00-\x1f]+/g, " ").replace(/\s+/g, " ").trim().slice(0, 80) || "Page"}.md`;
    const bytes = new TextEncoder().encode(body);
    let binary = "";
    for (let i = 0; i < bytes.length; i += 32768) binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
    const ref = await this.#api.call("importAttachment", { name, data: btoa(binary) });
    this.attachThis = { ...ref, page: p.title || host };
  }
  async saveCanvas(content: string, note: string) {
    if (this.canvas) this.canvas = await this.#api.call("canvasSave", { canvas: this.canvas.id, content, note });
  }
  /** Asks about a reply as an aside (kept, out of chat context) and returns the answer. */
  async ask(text: string, about: number): Promise<string> {
    const r = await this.#api.call("send", { text, attachments: [], aside: about });
    void this.loadDetails(r.assistant.id);
    return r.assistant.content;
  }
  /** Re-reads the window's messages (after turns were set aside or restored). */
  async reloadRows() {
    this.rows = await this.#api.call("history", { visible: true });
    this.arrivedAfter = Math.max(0, ...this.rows.map((r) => r.id));
  }
  /** Sets aside everything after this reply, to carry on from it. */
  async branch(reply: number) {
    await this.#api.call("branch", reply);
    await this.reloadRows();
  }
  async restore(by: number) {
    await this.#api.call("restoreSuperseded", by);
    await this.reloadRows();
  }
  async exportChat(): Promise<string> {
    const md = await this.#api.call("exportMarkdown", null);
    return (await bridge).download(`OSCAR conversation ${new Date().toISOString().slice(0, 10)}.md`, md);
  }
  stop() {
    void this.#api.call("cancel", null);
  }
  async clearView() {
    await this.#api.call("clearChat", null);
    this.rows = [];
  }
  async choose(patch: Partial<Settings>) {
    this.settings = await this.#api.call("setSettings", patch);
  }
  /** Safe to use before start() has finished: it waits for the bridge. */
  call: Bridge["call"] = async (action, arg) => (await bridge).call(action, arg);
  openLink(url: string) {
    this.#api.openLink(url);
  }
  /** Saves a file into Downloads and shows it in Explorer. */
  async download(name: string, content: string) {
    return (await bridge).download(name, content);
  }
  async pickFolder() {
    return (await bridge).pickFolder();
  }
  async autostart(enabled?: boolean) {
    return (await bridge).autostart(enabled);
  }
  /** Whether OSCAR starts at sign-in; null where the platform can't (the browser build). */
  login = $state<boolean | null>(null);
  async loadLogin() {
    this.login = await this.autostart().catch(() => null);
  }
  async setLogin(on: boolean) {
    this.login = await this.autostart(on);
  }
  async refresh() {
    const [models, providers, status, settings] = await Promise.all([
      this.call("cloudModels", null),
      this.call("cloudProviders", null),
      this.call("status", null),
      this.call("settings", null),
    ]);
    Object.assign(this, { models, providers, status, settings });
  }
  /** Usage in a few characters, for the rail and Settings: dollars once a key can spend, else the free pool. */
  get usageReading(): string {
    const spend = this.pool?.spending;
    if (spend && (spend.paidKeys > 0 || spend.month > 0)) return `$${spend.today.toFixed(2)} today`;
    const share = this.pool?.pool.fraction;
    if (share !== null && share !== undefined) return `${Math.round(share * 100)}% left`;
    return spend?.requestsToday ? `${spend.requestsToday} today` : "";
  }
  async loadTools() {
    const [mcp, skills, calls] = await Promise.all([
      this.call("mcpServers", null).catch(() => null),
      this.call("skills", null).catch(() => []),
      this.call("toolCalls", {}).catch(() => []),
    ]);
    const today = new Date().toDateString();
    this.tools = {
      ready: mcp?.status.filter((s) => s.state === "ready" || s.state === "stopped").length ?? 0,
      skills: skills.filter((s) => s.enabled && !s.problem).length,
      calls: calls.filter((c) => utc(c.created).toDateString() === today).length,
    };
  }
  async loadUsage() {
    this.usage = await this.call("usage", null).catch(() => this.usage);
  }
  async answer(id: string, answer: "once" | "session" | "always" | "deny") {
    this.approvals = this.approvals.filter((a) => a.id !== id);
    await this.#api.call("answerApproval", { id, answer }).catch(() => {});
  }
  togglePin() {
    this.railPinned = !this.railPinned;
    localWrite("oscar.rail", this.railPinned ? "pinned" : "");
  }

  #endWait() {
    if (this.streaming) this.streaming.wait = undefined;
    if (this.#ticker) clearInterval(this.#ticker);
    this.#ticker = null;
  }

  #on(e: OscarEvent) {
    switch (e.type) {
      case "submitted":
        if ((e.user.chat ?? 0) === this.chat) this.rows = [...this.rows.filter((r) => r.id !== e.user.id), e.user];
        break;
      case "stream-start":
        this.streaming = { id: e.id, user: e.user, text: "", steps: [] };
        this.streamChat = e.chat;
        // Replies start in the open chat, so its project is the one working.
        this.streamProject = e.chat === this.chat ? this.project : null;
        break;
      case "projects":
        void this.loadProjects();
        break;
      case "work":
        if (e.chat !== this.chat) break;
        this.workTick++;
        // The first time the panel has something new, it opens once on its own; after that
        // it stays where the owner put it.
        if (!this.workOpen && localRead("oscar.workNudged") !== "yes") {
          localWrite("oscar.workNudged", "yes");
          this.showWork(true);
        }
        break;
      case "open-page":
        if (e.chat !== this.chat) break;
        this.workUrl = e.url;
        this.workTab = "browser";
        this.showWork(true);
        break;
      case "delta":
        if (this.streaming?.id === e.id) {
          this.streaming.text += e.chunk;
          this.#endWait();
        }
        break;
      case "waiting":
        if (this.streaming?.id !== e.id) break;
        this.streaming.wait = { provider: e.provider, until: Date.now() + e.seconds * 1000 };
        this.clock = Date.now();
        this.#ticker ??= setInterval(() => {
          this.clock = Date.now();
          if (!this.limitLeft) this.#endWait();
        }, 1000);
        break;
      case "revise":
        if (this.streaming?.id === e.id) this.streaming.text = "";
        break;
      case "activity": {
        const s = this.streaming;
        if (!s || s.id !== e.id) break;
        const open = s.steps.findLastIndex((x) => x.tool === e.tool && x.ok === null);
        if (e.ok === null) s.steps.push({ tool: e.tool, label: null, ok: null });
        else if (open >= 0) s.steps[open] = { tool: e.tool, label: e.label, ok: e.ok };
        else s.steps.push({ tool: e.tool, label: e.label, ok: e.ok });
        break;
      }
      case "complete":
        this.#endWait();
        // A reply that finished in another chat waits there; its moon says so.
        if ((e.assistant.chat ?? 0) === this.chat) this.rows = [...this.rows.filter((r) => r.id !== e.user.id && r.id !== e.assistant.id), e.user, e.assistant];
        // Projects carry their last talk and unread; loading them loads the chats too.
        void this.loadProjects();
        this.streaming = null;
        this.streamChat = this.streamProject = null;
        if (e.assistant.status === "complete" && e.assistant.content) {
          this.pleased = true;
          clearTimeout(this.#pleasedTimer);
          this.#pleasedTimer = setTimeout(() => (this.pleased = false), 1600);
        }
        void this.loadDetails(e.assistant.id);
        void this.#api.call("tasks", null).then((t) => (this.tasks = t)).catch(() => {});
        void this.loadUsage();
        void this.loadTools();
        void this.loadPool();
        void this.loadAutomations();
        break;
      case "memory":
        void this.#api.call("status", null).then((s) => (this.status = s)).catch(() => {});
        // Only the recall reading changes underneath; a late reply must not undo a choice.
        void this.#api
          .call("settings", null)
          .then((s) => {
            if (this.settings) this.settings = { ...this.settings, recall: s.recall };
          })
          .catch(() => {});
        break;
      case "maintenance-error":
        break;
      case "checking":
        this.checking = e.message;
        if (e.provider) this.checks = { ...this.checks, [e.provider]: { done: e.done, total: e.total } };
        break;
      case "approval": {
        const { type: _, seconds, ...rest } = e;
        this.approvals = [...this.approvals, { ...rest, until: Date.now() + seconds * 1000 }];
        break;
      }
      case "automation-run":
        void this.loadAutomations();
        if (!["running", "waiting"].includes(e.status)) void this.loadPool();
        break;
      case "initiated":
        // OSCAR's own words land at home; another chat's window leaves them for later.
        if ((e.message.chat ?? 0) === this.chat) this.rows = [...this.rows.filter((r) => r.id !== e.message.id), e.message];
        if (e.message.origin?.startsWith("initiative:")) void this.loadDetails(e.message.id);
        break;
      case "sign-in":
        // The sign-in page opens once, in the owner's browser; the row keeps a link to it.
        if (e.state === "waiting" && e.url && this.signIn?.url !== e.url) this.openLink(e.url);
        // A connected account needs no line; a failure stays until the next try.
        this.signIn = e.state === "connected" ? null : e;
        if (e.state !== "waiting") (this.signedIn++, void this.loadTools());
        break;
      case "connect-offer":
        // The core shows the card, then sends the same turn with no reason to take it down.
        // A first offer may come without a reason, so only a repeat for the shown turn clears.
        this.connectOffer = !e.reason && this.connectOffer?.turn === e.turn ? null : e;
        // A new card starts clean, not with an earlier sign-in's failure.
        if (this.connectOffer && this.signIn?.state !== "waiting") this.signIn = null;
        break;
      case "open-run":
        this.page = "automations";
        this.openRun = e.automation ? { automation: e.automation, run: e.run } : null;
        break;
      case "notify":
        break;
      case "artifact":
        void this.loadMade();
        break;
      case "moving":
        this.moving = { what: e.what, done: e.done, total: e.total };
        break;
      case "approval-end":
        this.approvals = this.approvals.filter((a) => a.id !== e.id);
        break;
    }
  }
}

function toolPhrase(tool: string): string {
  const external = tool.match(/^mcp__.+?__(.+)$/);
  if (external) return `Using ${external[1]}`;
  return (
    { recall: "Searching memory", change_memory: "Updating memory", search_web: "Searching the web", read_document: "Reading the file", look_at: "Looking at the image", use_skill: "Reading a skill", read_skill_file: "Reading a skill file", run_skill_script: "Running a skill script" } as Record<string, string>
  )[tool] ?? "Working";
}
export function stepLabel(step: LiveStep | Activity): string {
  return step.label ?? `${toolPhrase(step.tool)}…`;
}
function localRead(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function localWrite(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* Remembering is a convenience only. */
  }
}

export const app = new App();
/** SQLite writes times in UTC without saying so. */
export function utc(stamp: string): Date {
  return new Date(/[zZ+]/.test(stamp.slice(10)) ? stamp : `${stamp.replace(" ", "T")}Z`);
}
/** When something was made, as a person says it: "Today 04:50", "Yesterday 21:10", "2 Dec". */
export function madeWhen(stamp: string, now = new Date()): string {
  const d = utc(stamp);
  const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
  const days = Math.round((new Date(now.toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 864e5);
  if (days === 0) return `Today ${time}`;
  if (days === 1) return `Yesterday ${time}`;
  return d.toLocaleDateString(undefined, { day: "numeric", month: "short", year: d.getFullYear() === now.getFullYear() ? undefined : "numeric" });
}
