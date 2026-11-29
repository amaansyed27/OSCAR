<!--
  Connections: the permission mode, the MCP servers OSCAR talks to, and the catalog to add more.
  Each mode shows what it does to the four kinds of call, so the choice reads as its effect.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Connector, McpOverview, McpServer, PermissionMode } from "../../lib/types";
  import Switch from "../Switch.svelte";

  let overview = $state<McpOverview | null>(null);
  let catalog = $state<{ connectors: Connector[]; runtimes: Record<string, boolean> } | null>(null);
  let open = $state<string | null>(null);
  let problem = $state<string | null>(null);
  let folder = $state<Record<string, string>>({});
  // One form adds a server (editing === "") or edits a saved one (editing === its name).
  type Secret = { name: string; value: string; saved: boolean };
  const blank = () => ({ name: "", kind: "stdio" as "stdio" | "http", command: "", args: "", env: "", url: "", secrets: [{ name: "", value: "", saved: false }] as Secret[] });
  let editing = $state<string | null>(null);
  let form = $state(blank());

  async function load() {
    [overview, catalog] = await Promise.all([app.call("mcpServers", null), app.call("connectors", null)]);
    void app.loadTools();
  }
  $effect(() => {
    void load();
    const t = setInterval(() => app.call("mcpServers", null).then((o) => { overview = o; app.tools.ready = o.status.filter((s) => s.state === "ready" || s.state === "stopped").length; }).catch(() => {}), 3000);
    return () => clearInterval(t);
  });
  async function act(run: () => Promise<McpOverview>) {
    problem = null;
    try {
      overview = await run();
      void app.loadTools();
    } catch (e) {
      problem = (e as Error).message;
    }
  }

  type Effect = "runs" | "asks" | "once";
  const modes: { id: PermissionMode; name: string; effects: Effect[] }[] = [
    { id: "ask", name: "Ask", effects: ["runs", "runs", "asks", "asks"] },
    { id: "secure", name: "Secure", effects: ["runs", "runs", "once", "asks"] },
    { id: "full", name: "Full access", effects: ["runs", "runs", "runs", "runs"] },
  ];
  const kinds = ["Reads", "Looks up", "Changes", "Deletes or runs"];
  const words: Record<Effect, string> = { runs: "runs", asks: "asks", once: "asks once" };
  const mode = $derived(app.settings?.permission_mode ?? "secure");

  const statusOf = (name: string) => overview?.status.find((s) => s.name === name);
  const ruleOf = (scope: string) => overview?.rules.find((r) => r.scope === scope)?.rule ?? null;
  const where = (s: McpServer) => (s.transport.kind === "stdio" ? [s.transport.command, ...s.transport.args].join(" ") : s.transport.url);
  const added = (c: Connector) => overview?.servers.some((s) => s.name === c.name || s.name === c.id);

  function edit(s: McpServer | null) {
    problem = null;
    if (!s) return ((form = blank()), (editing = ""));
    const t = s.transport;
    form = {
      name: s.name,
      kind: t.kind,
      command: t.kind === "stdio" ? t.command : "",
      args: t.kind === "stdio" ? t.args.join(NL) : "",
      env: t.kind === "stdio" ? Object.entries(t.env).map(([k, v]) => `${k}=${v}`).join(NL) : "",
      url: t.kind === "http" ? t.url : "",
      secrets: [...s.secrets.map((name) => ({ name, value: "", saved: true })), { name: "", value: "", saved: false }],
    };
    editing = s.name;
  }
  const NL = "\n";
  const lines = (text: string) => text.split(NL).map((l) => l.trim()).filter(Boolean);
  function save() {
    const env = Object.fromEntries(lines(form.env).map((l) => { const [k, ...v] = l.split("="); return [(k ?? "").trim(), v.join("=").trim()]; }));
    const transport = form.kind === "stdio" ? { kind: "stdio" as const, command: form.command.trim(), args: lines(form.args), env } : { kind: "http" as const, url: form.url.trim() };
    // A saved secret left blank keeps its sealed value; its value never comes back to this page.
    const secrets: [string, string | null][] = form.secrets.filter((x) => x.name.trim()).map((x) => [x.name.trim(), x.value || null]);
    const was = overview?.servers.find((x) => x.name === editing);
    const server = { name: form.name.trim(), transport, enabled: was?.enabled ?? true, secrets: secrets.map(([n]) => n), timeoutSeconds: was?.timeoutSeconds };
    void act(() => app.call("saveMcpServer", { server, secrets, previous: editing || null })).then(() => {
      if (problem) return;
      if (editing) open = server.name;
      editing = null;
      form = blank();
    });
  }
</script>

<h2>Connections</h2>
<p class="lede">Servers OSCAR can use while it answers you. What a call may do on its own depends on the mode.</p>

<section class="group">
  <h3>Mode</h3>
  <div class="modes" role="radiogroup" aria-label="Permission mode">
    {#each modes as m (m.id)}
      <button class="mode" role="radio" aria-checked={mode === m.id} onclick={() => app.choose({ permission_mode: m.id })}>
        <b>{m.name}</b>
        {#each m.effects as e, i}
          <span class="effect"><i class="dot {e}" aria-hidden="true"></i>{kinds[i]} <em>{words[e]}</em></span>
        {/each}
      </button>
    {/each}
  </div>
  {#if mode === "full"}
    <p class="warn">Full access runs every call without asking, even after OSCAR has read a web page or a tool result that could be steering it. Everything is still logged in Activity.</p>
  {:else}
    <p class="note">After OSCAR reads a web page or a tool result, anything that sends or changes asks first.</p>
  {/if}
</section>

<section class="group">
  <h3>Servers</h3>
  {#if problem}<p class="bad">{problem}</p>{/if}
  {#if overview && !overview.servers.length}<p class="empty">None yet. Add one from the list below.</p>{/if}
  {#each overview?.servers ?? [] as s (s.name)}
    {@const st = statusOf(s.name)}
    <div class="server" class:open={open === s.name}>
      <button class="head" onclick={() => (open = open === s.name ? null : s.name)} aria-expanded={open === s.name}>
        <i class="lamp {st?.state ?? 'off'}" aria-hidden="true"></i>
        <span class="what"><b>{s.name}</b><span class="mono">{where(s)}</span></span>
        <span class="reading">{st?.state === "ready" ? `${st.tools.length} ${st.tools.length === 1 ? "tool" : "tools"}` : st?.state === "failed" ? "failed" : st?.state === "connecting" ? "connecting…" : st?.state === "stopped" ? "stopped · restarts when used" : st?.state === "changed" ? "changed · needs your OK" : "off"}</span>
      </button>
      <Switch on={s.enabled} label="Use {s.name}" change={(v) => act(() => app.call("saveMcpServer", { server: { ...s, enabled: v }, secrets: null, previous: s.name }))} />
      {#if open === s.name}
        <div class="detail">
          {#if st?.problem}<p class="bad">{st.problem}</p>{/if}
          {#if st?.state === "changed"}
            {#each st.changed ?? [] as tool, i}
              <p class="changed"><span class="mono">{tool}</span> now says <q>{st.nowSays?.[i]}</q></p>
            {/each}
            <button class="btn primary trust" onclick={() => act(() => app.call("trustMcpServer", s.name))}>Trust the new descriptions</button>
          {/if}
          {#if st?.reports}<p class="note mono">{st.reports}</p>{/if}
          <div class="tool all">
            <span>Every tool on {s.name}</span>
            {@render rule(`server:${s.name}`)}
          </div>
          {#each st?.tools ?? [] as t, i}
            <!-- The rule lives under the name the gate checks, which differs for dotted or long names. -->
            <div class="tool"><span class="mono">{t}</span>{@render rule(st?.scopes[i] ?? `mcp__${s.name}__${t}`)}</div>
          {/each}
          {#if editing === s.name}
            {@render editor()}
          {:else}
            <div class="row actions">
              <button class="btn" onclick={() => edit(s)}>Edit</button>
              <button class="btn" onclick={() => act(() => app.call("removeMcpServer", s.name))}>Remove</button>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {/each}
</section>

{#snippet rule(scope: string)}
  {@const current = ruleOf(scope)}
  <span class="rule" role="radiogroup" aria-label="Rule for {scope}">
    {#each [[null, "Mode"], ["allow", "Allow"], ["ask", "Ask"], ["block", "Block"]] as const as [value, label]}
      <button role="radio" aria-checked={current === value} onclick={() => act(() => app.call("setToolRule", { scope, rule: value }))}>{label}</button>
    {/each}
  </span>
{/snippet}

<section class="group">
  <h3>Add a connection</h3>
  {#each catalog?.connectors ?? [] as c (c.id)}
    {@const runs = catalog?.runtimes[c.runtime] ?? false}
    <div class="line">
      <span class="what"><b>{c.name}</b><span>{c.summary}</span></span>
      {#if added(c)}<span class="reading">added</span>
      {:else if !runs}<span class="reading" title="Install {c.runtime === 'node' ? 'Node.js' : 'uv'} to add this">needs {c.runtime === "node" ? "Node.js" : "uv"}</span>
      {:else}
        {#if c.needs_folder}<input class="field folder mono" placeholder="Folder path" bind:value={folder[c.id]} />{/if}
        <button class="btn" disabled={c.needs_folder && !folder[c.id]?.trim()} onclick={() => act(() => app.call("addConnector", { id: c.id, name: c.id, folder: folder[c.id]?.trim() || null }))}>Add</button>
      {/if}
    </div>
  {/each}
  {#if editing === ""}
    {@render editor()}
  {:else}
    <button class="btn more" onclick={() => edit(null)}>Add your own server</button>
  {/if}
</section>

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
  .modes { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
  .mode { display: grid; gap: 6px; align-content: start; padding: 14px; border-radius: 12px; border: 1px solid var(--rule-2); text-align: left; transition: border-color var(--fast) var(--ease), background var(--fast) var(--ease); }
  .mode:hover { background: var(--hover); }
  .mode[aria-checked="true"] { border-color: var(--ink); background: var(--raised); box-shadow: var(--shadow); }
  .mode b { font-weight: 400; font-size: 15px; margin-bottom: 2px; }
  .effect { display: flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--ink-2); }
  .effect em { margin-left: auto; font-style: normal; color: var(--ink-3); }
  .dot { width: 8px; height: 8px; border-radius: 50%; flex: none; }
  .dot.runs { background: var(--sage); }
  .dot.asks { border: 1.5px solid var(--accent-fill); }
  .dot.once { background: linear-gradient(90deg, var(--accent-fill) 50%, transparent 50%); border: 1.5px solid var(--accent-fill); }
  .warn { margin: 12px 0 0; padding: 10px 12px; border-radius: 10px; background: var(--accent-soft); color: var(--ink); font-size: 13px; }
  .note { margin: 10px 0 0; font-size: 12.5px; color: var(--ink-3); }
  .bad { color: var(--accent); font-size: 13px; margin: 0 0 8px; }
  .empty { color: var(--ink-3); margin: 0; }
  .server { display: grid; grid-template-columns: 1fr auto; align-items: center; gap: 0 14px; border-top: 1px solid var(--rule); }
  .server:last-of-type { border-bottom: 1px solid var(--rule); }
  .head { display: grid; grid-template-columns: 10px 1fr auto; align-items: center; gap: 14px; padding: 13px 0; text-align: left; min-width: 0; }
  .head .what { min-width: 0; }
  .head .what b { display: block; font-weight: 400; }
  .head .what span { display: block; font-size: 12px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .reading { font-size: 12.5px; color: var(--ink-3); white-space: nowrap; }
  .lamp { width: 8px; height: 8px; border-radius: 50%; background: var(--ink-4); }
  .lamp.ready { background: var(--sage); }
  .lamp.connecting, .lamp.stopped, .lamp.changed { background: var(--warn); }
  .lamp.failed { background: var(--accent-fill); }
  .detail { grid-column: 1 / -1; padding: 0 0 14px 24px; display: grid; gap: 2px; }
  .tool { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 5px 0; font-size: 13px; }
  .tool.all { color: var(--ink-2); padding-bottom: 8px; margin-bottom: 4px; border-bottom: 1px dashed var(--rule-2); }
  .detail .btn { justify-self: start; margin-top: 10px; }
  .rule, .kind { display: inline-flex; padding: 2px; border-radius: 8px; background: var(--sunk); }
  .rule button, .kind button { height: 24px; padding: 0 9px; border-radius: 6px; font-size: 12px; color: var(--ink-3); }
  .rule [aria-checked="true"], .kind [aria-checked="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  .line .folder { flex: none; width: 220px; padding: 6px 10px; font-size: 12.5px; }
  .custom { display: grid; gap: 8px; max-width: 640px; padding-top: 14px; }
  .kind { justify-self: start; }
  .f .kind { margin-top: 2px; }
  .kind button { height: 28px; font-size: 13px; }
  .f { display: grid; grid-template-columns: 92px 1fr; gap: 12px; align-items: start; }
  .f > span { padding-top: 9px; font-size: 13px; color: var(--ink-3); }
  .pair { display: grid; grid-template-columns: 1fr 1fr 76px; gap: 8px; }
  .custom textarea { resize: vertical; font-size: 12.5px; line-height: 1.5; }
  .changed { margin: 0 0 8px; font-size: 13px; color: var(--ink-2); }
  .changed q { color: var(--ink); }
  .detail .trust { margin: 0 0 10px; }
  .actions { margin-top: 10px; }
  .detail .actions .btn { margin-top: 0; }
  .row { display: flex; gap: 8px; }
  .more { margin-top: 14px; }
  @media (max-width: 860px) { .mode { padding: 12px 10px; } .effect { gap: 6px; font-size: 11.5px; } .line .folder { width: 140px; } }
  @media (max-width: 600px) { .modes { grid-template-columns: 1fr; } }
</style>
