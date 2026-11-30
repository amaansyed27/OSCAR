<!--
  Accounts: everything OSCAR can reach, as one quiet list. Each row says its state and has
  one action. Manage opens what it may do; "Add your own" folds away servers by hand.
  The permission mode is the composer chip, not a setting here.
-->
<script lang="ts">
  import { app, utc } from "../../lib/state.svelte";
  import type { Connection, Connector, McpOverview, McpServer } from "../../lib/types";
  import Switch from "../Switch.svelte";
  import GoogleClient from "./GoogleClient.svelte";

  let { activity }: { activity: () => void } = $props();

  let list = $state<Connection[]>([]);
  // Unknown until the first load, so an early click neither skips nor wrongly shows the client form.
  let googleClient = $state<boolean | null>(null);
  let busy = $state(false);
  let confirming = $state<string | null>(null);
  let overview = $state<McpOverview | null>(null);
  let catalog = $state<{ connectors: Connector[]; runtimes: Record<string, boolean> } | null>(null);
  let open = $state<string | null>(null);
  let adding = $state(false);
  let problem = $state<string | null>(null);
  let client = $state(false);
  let address = $state({ url: "", name: "" });
  let folder = $state<Record<string, string>>({});

  async function load() {
    const c = await app.call("connections", null);
    list = c.connections;
    googleClient = c.googleClient;
    overview = await app.call("mcpServers", null);
    // Keeps the sidebar's "N on" current while a slow server starts.
    app.tools.ready = overview.status.filter((s) => s.state === "ready" || s.state === "stopped").length;
  }
  $effect(() => {
    void load().catch((e) => (problem = (e as Error).message));
    const t = setInterval(() => void load().catch(() => {}), 3000);
    return () => clearInterval(t);
  });
  // A finished sign-in shows at once, not on the next poll.
  $effect(() => {
    if (app.signedIn) void load().catch(() => {});
  });
  async function act<T>(run: () => Promise<T>): Promise<T | undefined> {
    problem = null;
    busy = true;
    try {
      const out = await run();
      await load();
      void app.loadTools();
      return out;
    } catch (e) {
      problem = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  const signingIn = $derived(busy || app.signIn?.state === "waiting");

  // Google is always on the list: until it is connected it is a row with Connect.
  const rows = $derived<Connection[]>(
    list.some((c) => c.kind === "google")
      ? list
      : [{ id: "google", kind: "google", label: "Google", who: "", state: "off", reaches: ["Gmail, read", "Calendar, read", "Drive files OSCAR makes"], trust: [], servers: [], tools: [], expires: null, problem: "", activity: [] }, ...list],
  );
  const waiting = (c: Connection) => app.signIn?.state === "waiting" && app.signIn.id === c.id;
  const live = (c: Connection) => c.state === "connected" || c.state === "stopped";
  const reading = (c: Connection) => {
    if (waiting(c)) return "Waiting for you in the browser…";
    if (c.kind === "google" && c.state === "off") return `Not connected · ${c.reaches.join(", ")}`;
    if (c.state === "expired") return "Sign-in lapsed · connect again to keep using it";
    if (c.state === "failed") return c.problem || "Couldn't reach it";
    if (c.state === "changed") return "Its tools changed · needs your OK";
    if (c.state === "off") return "Off";
    if (c.state === "connecting") return "Connecting…";
    const n = c.tools.length;
    return [c.who, n ? `${n} ${n === 1 ? "tool" : "tools"}` : "", c.kind === "server" ? "" : "signed in"].filter(Boolean).join(" · ");
  };
  const tone = (c: Connection) => (waiting(c) || c.state === "connecting" ? "wait" : live(c) ? "on" : c.state === "expired" || c.state === "failed" || c.state === "changed" ? "lapsed" : "off");
  const mark = (c: Connection) => (c.label.trim()[0] ?? "?").toUpperCase();
  const ago = (iso: string) => {
    const m = Math.round((Date.now() - utc(iso).getTime()) / 60000);
    return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : utc(iso).toLocaleDateString(undefined, { day: "numeric", month: "short" });
  };
  const serverOf = (name: string) => overview?.servers.find((s) => s.name === name);
  const urlOf = (c: Connection) => {
    const t = serverOf(c.servers[0] ?? c.id)?.transport;
    return t?.kind === "http" ? t.url : "";
  };

  function connect(c: Connection) {
    if (signingIn) return;
    if (c.kind === "google") {
      if (googleClient === null) return;
      if (!googleClient) return void (client = true);
      return void act(() => app.call("connectAccount", { kind: "google" }));
    }
    if (c.kind === "mcp") return void act(() => app.call("connectAccount", { kind: "mcp", url: urlOf(c), name: c.id }));
    open = open === c.id ? null : c.id;
  }
  function signInAt() {
    const a = address;
    void act(() => app.call("connectAccount", { kind: "mcp", url: a.url.trim(), name: a.name.trim() || undefined })).then((ok) => ok && (address = { url: "", name: "" }));
  }

  // The tool rules and the server editor, as they were on the old Tools page.
  const statusOf = (name: string) => overview?.status.find((s) => s.name === name);
  const ruleOf = (scope: string) => overview?.rules.find((r) => r.scope === scope)?.rule ?? null;
  const added = (c: Connector) => overview?.servers.some((s) => s.name === c.name || s.name === c.id);
  type Secret = { name: string; value: string; saved: boolean };
  const blank = () => ({ name: "", kind: "stdio" as "stdio" | "http", command: "", args: "", env: "", url: "", secrets: [{ name: "", value: "", saved: false }] as Secret[] });
  let editing = $state<string | null>(null);
  let form = $state(blank());
  const NL = "\n";
  const lines = (text: string) => text.split(NL).map((l) => l.trim()).filter(Boolean);
  $effect(() => {
    if (adding && !catalog) app.call("connectors", null).then((c) => (catalog = c)).catch(() => {});
  });
  function edit(s: McpServer | null) {
    problem = null;
    if (!s) return ((form = blank()), (editing = ""));
    const t = s.transport;
    form = {
      name: s.name,
      kind: t.kind === "http" ? "http" : "stdio",
      command: t.kind === "stdio" ? t.command : "",
      args: t.kind === "stdio" ? t.args.join(NL) : "",
      env: t.kind === "stdio" ? Object.entries(t.env).map(([k, v]) => `${k}=${v}`).join(NL) : "",
      url: t.kind === "http" ? t.url : "",
      secrets: [...s.secrets.map((name) => ({ name, value: "", saved: true })), { name: "", value: "", saved: false }],
    };
    editing = s.name;
  }
  function save() {
    const env = Object.fromEntries(lines(form.env).map((l) => { const [k, ...v] = l.split("="); return [(k ?? "").trim(), v.join("=").trim()]; }));
    const transport = form.kind === "stdio" ? { kind: "stdio" as const, command: form.command.trim(), args: lines(form.args), env } : { kind: "http" as const, url: form.url.trim() };
    // A saved secret left blank keeps its sealed value; its value never comes back to this page.
    const secrets: [string, string | null][] = form.secrets.filter((x) => x.name.trim()).map((x) => [x.name.trim(), x.value || null]);
    const was = overview?.servers.find((x) => x.name === editing);
    const server = { name: form.name.trim(), transport, enabled: was?.enabled ?? true, secrets: secrets.map(([n]) => n), timeoutSeconds: was?.timeoutSeconds };
    void act(() => app.call("saveMcpServer", { server, secrets, previous: editing || null })).then((ok) => {
      if (!ok) return;
      if (editing) open = server.name;
      editing = null;
      form = blank();
    });
  }
</script>

<h2>Accounts</h2>
<p class="lede">What OSCAR can reach for you. Each one asks before it changes anything.</p>
{#if problem}<p class="bad">{problem}</p>{/if}

{#each rows as c (c.id)}
  <div class="acc" class:open={open === c.id}>
    <span class="mark" aria-hidden="true">{mark(c)}</span>
    <span class="who">
      <b>{c.label}</b>
      <span class="r"><i class="dot {tone(c)}" aria-hidden="true"></i>{reading(c)}</span>
    </span>
    {#if waiting(c)}
      <span class="row">
        {#if app.signIn?.url}<button class="link" onclick={() => app.openLink(app.signIn?.url ?? "")}>Open it again</button>{/if}
        <button class="btn" onclick={() => act(() => app.call("cancelSignIn", null))}>Cancel</button>
      </span>
    {:else if c.kind === "google" && c.state === "off"}
      <button class="btn primary" disabled={signingIn} onclick={() => connect(c)}>Connect</button>
    {:else if c.state === "expired" || (c.kind === "mcp" && c.state === "failed")}
      <button class="btn" disabled={signingIn} onclick={() => connect(c)}>Connect again</button>
    {:else}
      <button class="btn" aria-expanded={open === c.id} onclick={() => (open = open === c.id ? null : c.id)}>{open === c.id ? "Done" : "Manage"}</button>
    {/if}
    {#if c.activity[0] && open !== c.id}
      {@const last = c.activity[0]}
      <span class="act">Last: <em>{last.tool}</em> · {ago(last.created)} · <button class="link" onclick={activity}>Activity</button></span>
    {/if}
    {#if app.signIn?.state === "failed" && app.signIn.id === c.id}<span class="act bad">{app.signIn.problem}</span>{/if}
    {#if client && c.kind === "google"}
      <div class="wide"><GoogleClient done={() => ((client = false), (googleClient = true), void act(() => app.call("connectAccount", { kind: "google" })))} cancel={() => (client = false)} /></div>
    {/if}
    {#if open === c.id}
      <div class="detail">
        {#if c.reaches.length}<p class="note">Reaches {c.reaches.join(", ")}.</p>{/if}
        {#if c.trust.length}<p class="note">{c.trust.join(" · ")}</p>{/if}
        {#each c.servers as name (name)}
          {@const st = statusOf(name)}
          {@const s = serverOf(name)}
          {#if st?.problem}<p class="bad">{st.problem}</p>{/if}
          {#if st?.state === "changed"}
            {#each st.changed ?? [] as tool, i}
              <p class="changed"><span class="mono">{tool}</span> now says <q>{st.nowSays?.[i]}</q></p>
            {/each}
            <button class="btn primary trust" onclick={() => act(() => app.call("trustMcpServer", name))}>Trust the new descriptions</button>
          {/if}
          {#if st?.reports}<p class="note mono">{st.reports}</p>{/if}
          <div class="tool all">
            <span>Every tool on {name}</span>
            {#if s && c.kind === "server"}<Switch on={s.enabled} label="Use {name}" change={(v) => act(() => app.call("saveMcpServer", { server: { ...s, enabled: v }, secrets: null, previous: name }))} />{/if}
            {@render rule(`server:${name}`)}
          </div>
          {#each st?.tools ?? [] as t, i}
            <!-- The rule lives under the name the gate checks, which differs for dotted or long names. -->
            <div class="tool"><span class="mono">{t}</span>{@render rule(st?.scopes[i] ?? `mcp__${name}__${t}`)}</div>
          {/each}
          {#if editing === name}{@render editor()}{/if}
        {/each}
        <div class="row actions">
          {#if c.kind === "server" && serverOf(c.id) && editing !== c.id}<button class="btn" onclick={() => edit(serverOf(c.id) ?? null)}>Edit</button>{/if}
          {#if c.activity.length}<button class="btn" onclick={activity}>Activity</button>{/if}
          {#if confirming === c.id}
            <button class="btn" onclick={() => (confirming = null)}>Keep</button>
            <button class="btn danger" onclick={() => act(() => (c.kind === "server" ? app.call("removeMcpServer", c.id) : app.call("revokeConnection", c.id))).then(() => ((open = null), (confirming = null)))}>{c.kind === "server" ? `Remove ${c.label}` : `Disconnect ${c.label}`}</button>
          {:else}
            <button class="btn" onclick={() => (confirming = c.id)}>{c.kind === "server" ? "Remove" : "Disconnect"}</button>
          {/if}
        </div>
      </div>
    {/if}
  </div>
{/each}

<details class="add" bind:open={adding}>
  <summary>Add your own</summary>
  <section class="group">
    <h3>A server that signs in</h3>
    <form class="address" onsubmit={(e) => (e.preventDefault(), signInAt())}>
      <input class="field mono" placeholder="https://mcp.example.com/mcp" aria-label="Server address" bind:value={address.url} required />
      <input class="field" placeholder="Name (optional)" aria-label="Name for it" bind:value={address.name} />
      <button class="btn" disabled={!address.url.trim() || signingIn}>Connect</button>
    </form>
  </section>
  <section class="group">
    <h3>Ready to add</h3>
    {#each catalog?.connectors ?? [] as k (k.id)}
      {@const runs = catalog?.runtimes[k.runtime] ?? false}
      <div class="line">
        <span class="what"><b>{k.name}</b><span>{k.summary}</span></span>
        {#if added(k)}<span class="reading">added</span>
        {:else if !runs}<span class="reading" title="Install {k.runtime === 'node' ? 'Node.js' : 'uv'} to add this">needs {k.runtime === "node" ? "Node.js" : "uv"}</span>
        {:else}
          {#if k.needs_folder}<input class="field folder mono" placeholder="Folder path" bind:value={folder[k.id]} />{/if}
          <button class="btn" disabled={k.needs_folder && !folder[k.id]?.trim()} onclick={() => act(() => app.call("addConnector", { id: k.id, name: k.id, folder: folder[k.id]?.trim() || null }))}>Add</button>
        {/if}
      </div>
    {/each}
    {#if editing === ""}{@render editor()}{:else}<button class="btn more" onclick={() => edit(null)}>Add a server by hand</button>{/if}
  </section>
  <p class="note">Skills and plugin folders are in <button class="link" onclick={() => (app.settingsSection = "skills")}>Skills and plugins</button>.</p>
</details>
<p class="all-act"><button class="link" onclick={activity}>All activity</button></p>

{#snippet rule(scope: string)}
  {@const current = ruleOf(scope)}
  <span class="rule" role="radiogroup" aria-label="Rule for {scope}">
    {#each [[null, "Mode"], ["allow", "Allow"], ["ask", "Ask"], ["block", "Block"]] as const as [value, label]}
      <button role="radio" aria-checked={current === value} onclick={() => act(() => app.call("setToolRule", { scope, rule: value }))}>{label}</button>
    {/each}
  </span>
{/snippet}

{#snippet editor()}
  <form class="custom" onsubmit={(e) => (e.preventDefault(), save())}>
    <div class="f"><span>Runs as</span><div class="kind" role="radiogroup" aria-label="How it runs">
      <button type="button" role="radio" aria-checked={form.kind === "stdio"} onclick={() => (form.kind = "stdio")}>A program</button>
      <button type="button" role="radio" aria-checked={form.kind === "http"} onclick={() => (form.kind = "http")}>A web address</button>
    </div></div>
    <label class="f"><span>Name</span><input class="field" placeholder="e.g. notes" bind:value={form.name} required /></label>
    {#if form.kind === "stdio"}
      <label class="f"><span>Command</span><input class="field mono" placeholder="e.g. npx" bind:value={form.command} required /></label>
      <label class="f"><span>Arguments</span><textarea class="field mono" rows="3" placeholder="One per line" bind:value={form.args}></textarea></label>
      <label class="f"><span>Settings</span><textarea class="field mono" rows="3" placeholder="NAME=value, one per line. Not for secrets." bind:value={form.env}></textarea></label>
    {:else}
      <label class="f"><span>Address</span><input class="field mono" placeholder="https://…" bind:value={form.url} required /></label>
    {/if}
    {#each form.secrets as x, i (i)}
      <div class="f">
        <span>{i === 0 ? "Secrets" : ""}</span>
        <div class="pair">
          <input class="field mono" placeholder="Name (optional)" aria-label="Secret name" bind:value={x.name} readonly={x.saved} />
          <input class="field" type="password" placeholder={x.saved ? "Kept · type to replace" : "Value, kept here"} aria-label="Secret value" bind:value={x.value} disabled={!x.name.trim()} autocomplete="off" />
          {#if x.saved}<button type="button" class="btn" aria-label="Forget {x.name}" onclick={() => form.secrets.splice(i, 1)}>Forget</button>{:else}<span></span>{/if}
        </div>
      </div>
    {/each}
    <div class="f"><span></span><span class="row"><button class="btn primary">Save</button><button type="button" class="btn" onclick={() => (editing = null)}>Cancel</button></span></div>
  </form>
{/snippet}

<style>
  .acc { display: grid; grid-template-columns: 28px minmax(0, 1fr) auto; gap: 4px 14px; align-items: center; padding: 14px 0; border-top: 1px solid var(--rule); max-width: 820px; }
  .acc:last-of-type { border-bottom: 1px solid var(--rule); }
  .mark { width: 26px; height: 26px; border-radius: 8px; display: grid; place-items: center; font-size: 13px; background: var(--sunk); color: var(--ink-2); }
  .who { min-width: 0; }
  .who b { font-weight: 400; display: block; }
  .r { display: block; font-size: 13px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .act { grid-column: 2 / 4; font-size: 12.5px; color: var(--ink-3); }
  .act em { font-style: normal; color: var(--ink-2); }
  .dot { display: inline-block; width: 7px; height: 7px; border-radius: 50%; margin-right: 7px; vertical-align: 1px; background: var(--ink-4); }
  .dot.on { background: var(--sage); }
  .dot.lapsed { background: var(--accent-fill); }
  .dot.wait { background: var(--warn); animation: pulse 1.2s ease-in-out infinite alternate; }
  @keyframes pulse { to { opacity: 0.35; } }
  @media (prefers-reduced-motion: reduce) { .dot.wait { animation: none; } }
  .link { color: var(--ink-3); font-size: 13px; text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .link:hover { color: var(--ink); }
  .row { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .bad { color: var(--accent); font-size: 13px; margin: 0 0 8px; }
  .note { margin: 0; font-size: 12.5px; color: var(--ink-3); }
  .wide { grid-column: 2 / 4; }
  .detail { grid-column: 2 / 4; display: grid; gap: 2px; padding-top: 8px; }
  .tool { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 5px 0; font-size: 13px; }
  .tool.all { color: var(--ink-2); padding: 8px 0; margin-bottom: 4px; border-bottom: 1px dashed var(--rule-2); }
  .tool.all > span:first-child { margin-right: auto; }
  .rule, .kind { display: inline-flex; padding: 2px; border-radius: 8px; background: var(--sunk); }
  .rule button, .kind button { height: 24px; padding: 0 9px; border-radius: 6px; font-size: 12px; color: var(--ink-3); }
  .rule [aria-checked="true"], .kind [aria-checked="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  .changed { margin: 0 0 8px; font-size: 13px; color: var(--ink-2); }
  .changed q { color: var(--ink); }
  .trust { justify-self: start; margin: 0 0 10px; }
  .actions { margin-top: 10px; }
  .add { margin-top: 22px; max-width: 820px; }
  .add summary { cursor: pointer; color: var(--ink-2); font-size: 14px; list-style: none; }
  .add summary::-webkit-details-marker { display: none; }
  .add summary::before { content: "›"; display: inline-block; width: 16px; color: var(--ink-3); transition: transform var(--fast) var(--ease); }
  .add[open] summary::before { transform: rotate(90deg); }
  .add .group { margin-top: 18px; }
  .address { display: grid; grid-template-columns: minmax(0, 1fr) 180px auto; gap: 8px; }
  .line .folder { flex: none; width: 220px; padding: 6px 10px; font-size: 12.5px; }
  .reading { font-size: 12.5px; color: var(--ink-3); white-space: nowrap; }
  .more { margin-top: 14px; }
  .custom { display: grid; gap: 8px; max-width: 640px; padding-top: 14px; }
  .kind { justify-self: start; }
  .kind button { height: 28px; font-size: 13px; }
  .f { display: grid; grid-template-columns: 92px 1fr; gap: 12px; align-items: start; }
  .f > span { padding-top: 9px; font-size: 13px; color: var(--ink-3); }
  .pair { display: grid; grid-template-columns: 1fr 1fr 76px; gap: 8px; }
  .custom textarea { resize: vertical; font-size: 12.5px; line-height: 1.5; }
  .all-act { margin-top: 22px; }
  @media (max-width: 760px) { .address { grid-template-columns: 1fr; } .line .folder { width: 140px; } }
</style>
