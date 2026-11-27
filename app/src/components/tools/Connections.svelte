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
  let custom = $state(false);
  let form = $state({ name: "", kind: "stdio" as "stdio" | "http", command: "", args: "", url: "", secret: "", secretValue: "" });

  async function load() {
    [overview, catalog] = await Promise.all([app.call("mcpServers", null), app.call("connectors", null)]);
    void app.loadTools();
  }
  $effect(() => {
    void load();
    const t = setInterval(() => app.call("mcpServers", null).then((o) => (overview = o)).catch(() => {}), 3000);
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

  function saveCustom() {
    const transport = form.kind === "stdio" ? { kind: "stdio" as const, command: form.command.trim(), args: form.args.trim() ? form.args.trim().split(/\s+/) : [], env: {} } : { kind: "http" as const, url: form.url.trim() };
    const secrets: [string, string | null][] = form.secret.trim() ? [[form.secret.trim(), form.secretValue || null]] : [];
    void act(() => app.call("saveMcpServer", { server: { name: form.name.trim(), transport, enabled: true, secrets: secrets.map(([n]) => n) }, secrets })).then(() => {
      if (!problem) (custom = false), (form = { name: "", kind: "stdio", command: "", args: "", url: "", secret: "", secretValue: "" });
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
        <span class="reading">{st?.state === "ready" ? `${st.tools.length} ${st.tools.length === 1 ? "tool" : "tools"}` : st?.state === "failed" ? "failed" : st?.state === "connecting" ? "connecting…" : st?.state === "stopped" ? "stopped · restarts when used" : "off"}</span>
      </button>
      <Switch on={s.enabled} label="Use {s.name}" change={(v) => act(() => app.call("saveMcpServer", { server: { ...s, enabled: v }, secrets: null, previous: s.name }))} />
      {#if open === s.name}
        <div class="detail">
          {#if st?.problem}<p class="bad">{st.problem}</p>{/if}
          {#if st?.reports}<p class="note mono">{st.reports}</p>{/if}
          <div class="tool all">
            <span>Every tool on {s.name}</span>
            {@render rule(`server:${s.name}`)}
          </div>
          {#each st?.tools ?? [] as t, i}
            <!-- The rule lives under the name the gate checks, which differs for dotted or long names. -->
            <div class="tool"><span class="mono">{t}</span>{@render rule(st?.scopes[i] ?? `mcp__${s.name}__${t}`)}</div>
          {/each}
          <button class="btn" onclick={() => act(() => app.call("removeMcpServer", s.name))}>Remove</button>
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
  {#if custom}
    <form class="custom" onsubmit={(e) => (e.preventDefault(), saveCustom())}>
      <div class="kind" role="radiogroup" aria-label="How it runs">
        <button type="button" role="radio" aria-checked={form.kind === "stdio"} onclick={() => (form.kind = "stdio")}>A program</button>
        <button type="button" role="radio" aria-checked={form.kind === "http"} onclick={() => (form.kind = "http")}>A web address</button>
      </div>
      <input class="field" placeholder="Name" bind:value={form.name} required />
      {#if form.kind === "stdio"}
        <input class="field mono" placeholder="Command, e.g. npx" bind:value={form.command} required />
        <input class="field mono" placeholder="Arguments" bind:value={form.args} />
      {:else}
        <input class="field mono" placeholder="https://…" bind:value={form.url} required />
      {/if}
      <div class="pair">
        <input class="field mono" placeholder="Secret name (optional)" bind:value={form.secret} />
        <input class="field" type="password" placeholder="Value, kept on this computer" bind:value={form.secretValue} disabled={!form.secret.trim()} autocomplete="off" />
      </div>
      <div class="row"><button class="btn primary">Save</button><button type="button" class="btn" onclick={() => (custom = false)}>Cancel</button></div>
    </form>
  {:else}
    <button class="btn more" onclick={() => (custom = true)}>Add your own server</button>
  {/if}
</section>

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
  .lamp.connecting, .lamp.stopped { background: var(--warn); }
  .lamp.failed { background: var(--accent-fill); }
  .detail { grid-column: 1 / -1; padding: 0 0 14px 24px; display: grid; gap: 2px; }
  .tool { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 5px 0; font-size: 13px; }
  .tool.all { color: var(--ink-2); padding-bottom: 8px; margin-bottom: 4px; border-bottom: 1px dashed var(--rule-2); }
  .detail .btn { justify-self: start; margin-top: 10px; }
  .rule, .kind { display: inline-flex; padding: 2px; border-radius: 8px; background: var(--sunk); }
  .rule button, .kind button { height: 24px; padding: 0 9px; border-radius: 6px; font-size: 12px; color: var(--ink-3); }
  .rule [aria-checked="true"], .kind [aria-checked="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  .folder { width: 220px; padding: 6px 10px; font-size: 12.5px; }
  .custom { display: grid; gap: 8px; max-width: 520px; padding-top: 14px; }
  .kind { justify-self: start; }
  .kind button { height: 28px; font-size: 13px; }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .row { display: flex; gap: 8px; }
  .more { margin-top: 14px; }
  @media (max-width: 860px) { .mode { padding: 12px 10px; } .effect { gap: 6px; font-size: 11.5px; } .folder { width: 140px; } }
  @media (max-width: 600px) { .modes { grid-template-columns: 1fr; } }
</style>
