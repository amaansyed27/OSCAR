// What the window knows, kept in one place. The Orb's state is derived from real events.
import { bridge, type Bridge } from "./bridge";
import type { Activity, CatalogModel, Message, OscarEvent, Provider, ReplyDetails, Settings, Status, Task } from "./types";

export type Page = "conversation" | "memories" | "settings";
export type OrbState = "idle" | "listening" | "thinking" | "tool" | "writing" | "waiting" | "error";

export interface LiveStep {
  tool: string;
  label: string | null;
  ok: boolean | null;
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
  streaming = $state<{ id: number; user: number; text: string; steps: LiveStep[] } | null>(null);
  typing = $state(false);
  notice = $state<Notice | null>(null);
  systemDark = $state(matchMedia("(prefers-color-scheme: dark)").matches);
  railPinned = $state(localRead("oscar.rail") === "pinned");
  ready = $state(false);
  /** The model check's latest progress line, while it runs. */
  checking = $state<string | null>(null);
  #api!: Bridge;

  get theme(): "light" | "dark" {
    const chosen = this.settings?.theme ?? "system";
    return chosen === "system" ? (this.systemDark ? "dark" : "light") : chosen;
  }
  get busy() {
    return this.streaming !== null;
  }
  get orb(): OrbState {
    if (this.notice?.kind === "limit") return "waiting";
    if (this.notice?.kind === "error") return "error";
    const s = this.streaming;
    if (s) {
      if (s.steps.some((step) => step.ok === null)) return "tool";
      return s.text ? "writing" : "thinking";
    }
    return this.typing ? "listening" : "idle";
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
    await Promise.all(rows.filter((r) => r.role === "assistant").map((r) => this.loadDetails(r.id)));
    const failed = rows.findLast((r) => r.role === "user" && r.status !== "complete");
    if (failed && new URLSearchParams(location.search).get("scene") === "limited")
      this.notice = { kind: "limit", text: "GroqCloud's free limit is used up for a moment.", retry: failed.id, seconds: 42 };
    else if (failed) this.notice = { kind: "error", text: "That reply didn't finish.", retry: failed.id };
    this.ready = true;
  }
  async loadDetails(id: number) {
    const d = await this.#api.call("responseDetails", id).catch(() => null);
    if (d) this.details[id] = d;
  }
  async send(text: string, attachments: string[] = [], retryId?: number) {
    this.notice = null;
    try {
      await this.#api.call("send", { text, attachments, retryId });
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
  async refresh() {
    const [models, providers, status, settings] = await Promise.all([
      this.call("cloudModels", null),
      this.call("cloudProviders", null),
      this.call("status", null),
      this.call("settings", null),
    ]);
    Object.assign(this, { models, providers, status, settings });
  }
  togglePin() {
    this.railPinned = !this.railPinned;
    localWrite("oscar.rail", this.railPinned ? "pinned" : "");
  }

  #on(e: OscarEvent) {
    switch (e.type) {
      case "submitted":
        this.rows = [...this.rows.filter((r) => r.id !== e.user.id), e.user];
        break;
      case "stream-start":
        this.streaming = { id: e.id, user: e.user, text: "", steps: [] };
        break;
      case "delta":
        if (this.streaming?.id === e.id) this.streaming.text += e.chunk;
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
        this.rows = [...this.rows.filter((r) => r.id !== e.user.id && r.id !== e.assistant.id), e.user, e.assistant];
        this.streaming = null;
        void this.loadDetails(e.assistant.id);
        void this.#api.call("tasks", null).then((t) => (this.tasks = t)).catch(() => {});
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
        break;
    }
  }
}

function toolPhrase(tool: string): string {
  return (
    { recall: "Searching memory", change_memory: "Updating memory", search_web: "Searching the web", read_document: "Reading the file", look_at: "Looking at the image" } as Record<string, string>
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
