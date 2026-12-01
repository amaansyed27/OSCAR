// Orbit's data, shared by every layout: the shelf, what is connected, Google's apps and
// accounts, the owner's skills, and the two searches (MCP Registry, skills.sh).
import { app } from "../../lib/state.svelte";
import type { Connection, Connector, GoogleApps, McpOverview, RegistryHit, Shelf, Skill, SkillListing } from "../../lib/types";

export type Place = "connected" | "shelf" | "library";
/** One row of Reach: a shelf entry, a connected thing, or a built-in. */
export interface Item {
  id: string;
  name: string;
  about: string;
  mark: string;
  place: Place;
  shelf: Shelf | null;
  connector: Connector | null;
  connection: Connection | null;
}

class OrbitData {
  shelf = $state<Shelf[]>([]);
  connectors = $state<Connector[]>([]);
  runtimes = $state<Record<string, boolean>>({});
  /** The owner's GitHub OAuth app is in the loader. */
  githubReady = $state(false);
  connections = $state<Connection[]>([]);
  google = $state<GoogleApps | null>(null);
  overview = $state<McpOverview | null>(null);
  skills = $state<Skill[]>([]);
  problem = $state<string | null>(null);
  busy = $state<string | null>(null);
  loaded = $state(false);
  view = $state<"map" | "list">(localStorage.getItem("orbit.view") === "list" ? "list" : "map");

  /** Reach (connectors) or Tricks (skills): one switch, the same in both views. */
  half = $state<"reach" | "tricks">("reach");
  /** The skill a dot on the map opened, shown picked in Tricks. */
  trick = $state<string | null>(null);
  openTrick(name: string | null = null) {
    this.half = "tricks";
    this.trick = name;
  }

  setView(v: "map" | "list") {
    this.view = v;
    localStorage.setItem("orbit.view", v);
  }

  async load() {
    const [c, conn, ov, sk] = await Promise.all([
      app.call("connectors", null),
      app.call("connections", null),
      app.call("mcpServers", null),
      app.call("skills", null).catch(() => [] as Skill[]),
    ]);
    this.shelf = c.shelf;
    this.connectors = c.connectors;
    this.runtimes = c.runtimes;
    this.githubReady = c.githubReady;
    this.connections = conn.connections;
    this.overview = ov;
    this.skills = sk;
    this.loaded = true;
    app.tools.ready = ov.status.filter((s) => s.state === "ready" || s.state === "stopped").length;
  }
  async loadGoogle() {
    this.google = await app.call("googleApps", null).catch(() => null);
  }

  /** Google's accounts are one row; every other connection is its own. */
  get items(): Item[] {
    const conns = this.connections;
    const google = conns.filter((c) => c.kind === "google");
    const out: Item[] = [];
    for (const s of this.shelf) {
      const connection = s.how === "google" ? (google[0] ?? null) : (conns.find((c) => c.id === s.id) ?? null);
      out.push({ id: s.id, name: s.name, about: s.about, mark: s.mark, place: connection ? "connected" : "shelf", shelf: s, connector: null, connection });
    }
    const known = new Set([...this.shelf.map((s) => s.id), ...google.map((g) => g.id), ...["gmail", "drive", "calendar", "tasks", "contacts"]]);
    for (const c of conns) {
      if (known.has(c.id)) continue;
      const k = this.connectors.find((x) => x.id === c.id);
      out.push({ id: c.id, name: k?.name ?? c.label, about: k?.summary ?? (c.tools.length ? `${c.tools.length} tools` : ""), mark: "", place: "connected", shelf: null, connector: k ?? null, connection: c });
    }
    // Built-ins (Files, Fetch) not yet added. A shelf entry that runs a package (arXiv) is not
    // listed twice; Obsidian runs Files on a vault, and Files stays a built-in of its own.
    for (const k of this.connectors) {
      if (this.shelf.some((s) => s.id === k.id) || conns.some((c) => c.id === k.id)) continue;
      out.push({ id: k.id, name: k.name, about: k.summary, mark: "", place: "library", shelf: null, connector: k, connection: null });
    }
    return out;
  }
  googleAccounts() {
    return this.connections.filter((c) => c.kind === "google");
  }

  async act<T>(key: string, run: () => Promise<T>): Promise<T | undefined> {
    this.problem = null;
    this.busy = key;
    try {
      const out = await run();
      await this.load();
      void app.loadTools();
      return out;
    } catch (e) {
      this.problem = (e as Error).message;
    } finally {
      this.busy = null;
    }
  }

  /** Connects a shelf entry the way it connects: Google, a sign-in, an address or a package. */
  connect(s: Shelf, extra: { folder?: string } = {}) {
    switch (s.how) {
      case "google":
        return this.act(s.id, () => app.call("connectAccount", { kind: "google" }));
      case "oauth":
        return this.act(s.id, () => app.call("connectAccount", { kind: "mcp", url: s.url, name: s.id }));
      case "open": {
        const server = { name: s.id, transport: { kind: "http" as const, url: s.url }, enabled: true, secrets: [] };
        return this.act(s.id, () => app.call("saveMcpServer", { server, secrets: [], previous: null }));
      }
      case "local":
        return this.act(s.id, () => app.call("addConnector", { id: s.connector, name: s.id, folder: extra.folder?.trim() || null }));
    }
  }
  disconnect(c: Connection) {
    return this.act(c.id, () => (c.kind === "server" ? app.call("removeMcpServer", c.id) : app.call("revokeConnection", c.id)));
  }
  addAddress(url: string, name: string) {
    return this.act("address", () => app.call("connectAccount", { kind: "mcp", url: url.trim(), name: name.trim() || undefined }));
  }
  addCommand(name: string, command: string, args: string[]) {
    const server = { name: name.trim(), transport: { kind: "stdio" as const, command: command.trim(), args, env: {} }, enabled: true, secrets: [] };
    return this.act("command", () => app.call("saveMcpServer", { server, secrets: [], previous: null }));
  }
  async searchRegistry(q: string): Promise<{ results: RegistryHit[]; hidden: number }> {
    this.problem = null;
    try {
      return await app.call("searchRegistry", q);
    } catch (e) {
      this.problem = (e as Error).message;
      return { results: [], hidden: 0 };
    }
  }
  async searchSkills(q: string): Promise<SkillListing[]> {
    this.problem = null;
    try {
      return await app.call("searchSkills", q);
    } catch (e) {
      this.problem = (e as Error).message;
      return [];
    }
  }
  installSkill(l: SkillListing) {
    return this.act(`${l.source}/${l.skillId}`, () => app.call("installSkill", { source: l.source, skillId: l.skillId }));
  }
  /** A skill folder from this computer, picked in the system's folder dialog. */
  async importSkill() {
    const folder = await app.pickFolder();
    if (!folder) return;
    const out = await this.act("import", () => app.call("importSkill", folder));
    if (out) this.openTrick(out.name);
    return out;
  }
  draftSkill() {
    return this.act("draft", () => app.call("draftSkill", null));
  }
  async saveSkill(form: { name: string; description: string; body: string }, replace = false) {
    const out = await this.act("save", () => app.call("saveSkill", { ...form, replace }));
    if (out) this.openTrick(form.name);
    return out;
  }
  setSkill(name: string, enabled: boolean) {
    return this.act(name, () => app.call("setSkillEnabled", { name, enabled }));
  }
}

export const orbit = new OrbitData();

/** A connection's state in a few words. */
export function reading(i: Item): string {
  const c = i.connection;
  if (app.signIn?.state === "waiting" && (app.signIn.id === i.id || (i.id === "google" && app.signIn.id.startsWith("google")))) return "Waiting for you in the browser…";
  if (!c) return i.about;
  if (c.state === "expired") return "Sign-in lapsed";
  if (c.state === "failed") return c.problem || "Couldn't reach it";
  if (c.state === "changed") return "Its tools changed · needs your OK";
  if (c.state === "connecting") return "Connecting…";
  if (c.state === "idle") return "Starts when needed";
  if (c.state === "off") return "Off";
  if (i.id === "google") {
    const n = orbit.googleAccounts().length;
    return n > 1 ? `${n} accounts` : c.who;
  }
  return c.who || (c.tools.length ? `${c.tools.length} ${c.tools.length === 1 ? "tool" : "tools"}` : "Connected");
}
export function tone(i: Item): "on" | "wait" | "lapsed" | "off" {
  const c = i.connection;
  if (!c) return "off";
  if (c.state === "connecting") return "wait";
  if (c.state === "connected" || c.state === "stopped" || c.state === "idle") return "on";
  return c.state === "off" ? "off" : "lapsed";
}
