<!--
  One connector, the same in every Orbit layout: its mark and state, its one action, and what it
  may do. Google shows its five apps (with their real tools) and its accounts.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import Switch from "../Switch.svelte";
  import Icon from "../Icon.svelte";
  import Mark from "./Mark.svelte";
  import { orbit, reading, tone, type Item } from "./data.svelte";

  let { item, compact = false }: { item: Item; compact?: boolean } = $props();
  let folder = $state("");
  let confirming = $state<string | null>(null);
  let app_ = $state<string | null>(null);

  const c = $derived(item.connection);
  const s = $derived(item.shelf);
  const isGoogle = $derived(item.id === "google");
  const waiting = $derived(app.signIn?.state === "waiting" && (app.signIn.id === item.id || (isGoogle && app.signIn.id.startsWith("google"))));
  const busy = $derived(orbit.busy === item.id || waiting);
  $effect(() => {
    if (isGoogle && !orbit.google) void orbit.loadGoogle();
  });
  const statusOf = (name: string) => orbit.overview?.status.find((x) => x.name === name);
  const serverOf = (name: string) => orbit.overview?.servers.find((x) => x.name === name);
  const ruleOf = (scope: string) => orbit.overview?.rules.find((r) => r.scope === scope)?.rule ?? null;
  const writes = (r: string) => r !== "read";
  const connector = $derived(item.connector ?? orbit.connectors.find((k) => k.id === s?.connector) ?? null);
  const runs = $derived(!connector || (orbit.runtimes[connector.runtime] ?? false));

  // Whose each account is (OSCAR's own, the owner's main one, another of theirs) and its label.
  const WHOSE = [["oscar", "OSCAR"], ["personal", "Mine"], ["other", "Other"]] as const;
  function identity(id: string, arg: { role?: "oscar" | "personal" | "other"; label?: string }) {
    void orbit.act(id, () => app.call("setAccount", { id, ...arg })).then(() => orbit.loadGoogle());
  }

  function connect() {
    if (s) return void orbit.connect(s, { folder }).then(() => (folder = ""));
    if (connector) return void orbit.act(item.id, () => app.call("addConnector", { id: connector.id, name: connector.id, folder: folder.trim() || null }));
  }
</script>

<article class="detail" class:compact>
  <header>
    <span class="big"><Mark name={item.mark || item.id} label={item.name} size={compact ? 22 : 30} tint /></span>
    <span class="who">
      <b>{item.name}</b>
      <span class="r"><i class="dot {waiting ? 'wait' : tone(item)}"></i>{reading(item)}</span>
    </span>
    {#if waiting}
      <span class="row">
        {#if app.signIn?.url}<button class="link" onclick={() => app.openLink(app.signIn?.url ?? "")}>Open it again</button>{/if}
        <button class="btn" onclick={() => orbit.act("cancel", () => app.call("cancelSignIn", null))}>Cancel</button>
      </span>
    {:else if !c || c.state === "expired" || c.state === "failed"}
      {#if (isGoogle && orbit.google && !orbit.google.ready) || (item.id === "github" && !orbit.githubReady)}
        <span class="quiet">Not set up on this machine</span>
      {:else if !runs}
        <span class="quiet">Needs {connector?.runtime === "node" ? "Node.js" : "uv"}</span>
      {:else}
        <button class="btn primary" disabled={busy || (!!connector?.needs_folder && !folder)} onclick={connect}>{c ? "Connect again" : "Connect"}</button>
      {/if}
    {/if}
  </header>
  {#if app.signIn?.state === "failed" && app.signIn.id === item.id}<p class="bad">{app.signIn.problem}</p>{/if}
  {#if orbit.problem && orbit.busy === null}<p class="bad">{orbit.problem}</p>{/if}

  {#if !c && connector?.needs_folder}
    <div class="folder">
      <button class="btn" onclick={async () => (folder = (await app.pickFolder()) ?? folder)}><Icon name="folder" size={15} />{folder ? "Change folder" : item.id === "obsidian" ? "Choose your vault" : "Choose a folder"}</button>
      {#if folder}<span class="mono path" title={folder}>{folder}</span>{/if}
    </div>
  {/if}

  {#if isGoogle}
    {@const g = orbit.google}
    <h3>Apps</h3>
    <ul class="apps">
      {#each g?.apps ?? [] as a (a.id)}
        {@const asks = a.tools.filter((t) => writes(t.risk)).length}
        <li>
          <button class="app" aria-expanded={app_ === a.id} onclick={() => (app_ = app_ === a.id ? null : a.id)}>
            <Mark name={a.id} size={16} tint={!!c} />
            <span>{a.name}</span>
            <small>{asks ? `${asks} ask first` : "reads only"}</small>
          </button>
          {#if app_ === a.id}
            <div class="tools">
              {#each a.tools as t (t.name)}
                <div class="tool"><span class="mono">{t.name}{#if writes(t.risk)}<i class="w" title="Asks first"></i>{/if}</span>{@render rule(`mcp__${a.id}__${t.name}`)}</div>
              {/each}
            </div>
          {/if}
        </li>
      {:else}
        <li class="quiet">{g ? "No apps answered." : "Reading Google's apps…"}</li>
      {/each}
    </ul>
    {#if g?.accounts.length}
      <h3>Accounts</h3>
      {#each g.accounts as a (a.id)}
        <div class="acct">
          <span class="id">
            <b>{a.who || a.label}</b>
            <input class="lbl" value={a.label === a.who ? "" : a.label} maxlength="40" placeholder="Name it" aria-label="Label for {a.who}" onchange={(e) => identity(a.id, { label: (e.target as HTMLInputElement).value })} />
          </span>
          <span class="whose" role="group" aria-label="Whose is {a.who}">
            {#each WHOSE as [role, name] (role)}<button aria-pressed={(a.role || "") === role} onclick={() => identity(a.id, { role })}>{name}</button>{/each}
          </span>
          {#if confirming === a.id}
            <button class="btn" onclick={() => (confirming = null)}>Keep</button>
            <button class="btn danger" onclick={() => orbit.act(a.id, () => app.call("revokeConnection", a.id)).then(() => ((confirming = null), orbit.loadGoogle()))}>Disconnect</button>
          {:else}
            <button class="link" onclick={() => (confirming = a.id)}>Disconnect</button>
          {/if}
        </div>
      {/each}
      <button class="btn add" disabled={busy || !g.ready} onclick={() => orbit.act("google", () => app.call("connectAccount", { kind: "google" }))}>Add another account</button>
    {/if}
  {:else if c}
    {#each c.servers.length ? c.servers : [c.id] as name (name)}
      {@const st = statusOf(name)}
      {@const sv = serverOf(name)}
      {#if st?.problem}<p class="bad">{st.problem}</p>{/if}
      {#if st?.state === "changed"}
        {#each st.changed ?? [] as tool, i}<p class="changed"><span class="mono">{tool}</span> now says <q>{st.nowSays?.[i]}</q></p>{/each}
        <button class="btn primary" onclick={() => orbit.act(name, () => app.call("trustMcpServer", name))}>Trust the new descriptions</button>
      {/if}
      <h3>Tools <span class="mono">{st?.tools.length ?? c.tools.length}</span></h3>
      <div class="tool all">
        <span>Every tool</span>
        {#if sv && c.kind === "server"}<Switch on={sv.enabled} label="Use {name}" change={(v) => orbit.act(name, () => app.call("saveMcpServer", { server: { ...sv, enabled: v }, secrets: null, previous: name }))} />{/if}
        {@render rule(`server:${name}`)}
      </div>
      <div class="tools">
        {#each st?.tools ?? c.tools as t, i (t)}
          <div class="tool"><span class="mono">{t}</span>{@render rule(st?.scopes[i] ?? `mcp__${name}__${t}`)}</div>
        {/each}
      </div>
    {/each}
    <div class="row end">
      {#if confirming === c.id}
        <button class="btn" onclick={() => (confirming = null)}>Keep</button>
        <button class="btn danger" onclick={() => orbit.disconnect(c).then(() => (confirming = null))}>{c.kind === "server" ? "Remove" : "Disconnect"} {item.name}</button>
      {:else}
        <button class="link" onclick={() => (confirming = c.id)}>{c.kind === "server" ? "Remove" : "Disconnect"}</button>
      {/if}
    </div>
  {:else if !compact}
    <p class="about">{item.about}</p>
    {#if connector}<p class="quiet mono">{connector.command} {connector.args.join(" ")} · {connector.license}</p>
    {:else if s?.url}<p class="quiet mono">{s.url}</p>{/if}
  {/if}
</article>

{#snippet rule(scope: string)}
  {@const current = ruleOf(scope)}
  <span class="rule" role="radiogroup" aria-label="Rule for {scope}">
    {#each [[null, "Mode"], ["allow", "Allow"], ["ask", "Ask"], ["block", "Block"]] as const as [value, label]}
      <button role="radio" aria-checked={current === value} onclick={() => orbit.act(scope, () => app.call("setToolRule", { scope, rule: value }))}>{label}</button>
    {/each}
  </span>
{/snippet}

<style>
  .detail { display: grid; gap: 10px; align-content: start; min-width: 0; }
  header { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 14px; }
  .big { display: grid; place-items: center; width: 52px; height: 52px; border-radius: 14px; background: var(--sunk); }
  .compact .big { width: 38px; height: 38px; border-radius: 11px; }
  .who b { display: block; font-weight: 300; font-size: 24px; line-height: 1.2; }
  .compact .who b { font-size: 17px; font-weight: 400; }
  .r { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; font-size: 13px; color: var(--ink-3); overflow: hidden; }
  .dot { display: inline-block; width: 7px; height: 7px; border-radius: 50%; margin-right: 7px; vertical-align: 1px; background: var(--ink-4); }
  .dot.on { background: var(--sage); }
  .dot.lapsed { background: var(--accent-fill); }
  .dot.wait { background: var(--warn); animation: pulse 1.2s ease-in-out infinite alternate; }
  @keyframes pulse { to { opacity: .35; } }
  h3 { margin: 14px 0 0; font-weight: 400; font-size: 12px; letter-spacing: .03em; color: var(--ink-3); }
  h3 .mono { margin-left: 6px; font-size: 11.5px; }
  .apps { list-style: none; margin: 0; padding: 0; display: grid; }
  .app { width: 100%; display: grid; grid-template-columns: 16px 1fr auto; gap: 12px; align-items: center; padding: 9px 4px; border-top: 1px solid var(--rule); text-align: left; font-size: 14px; color: var(--ink-2); }
  .app:hover { color: var(--ink); }
  .app small { font-size: 11.5px; color: var(--ink-3); }
  .tools { display: grid; padding: 2px 0 8px 28px; }
  .compact .tools { padding-left: 0; }
  .tool { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 4px 0; font-size: 12.5px; color: var(--ink-2); }
  .tool .mono { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tool.all { padding: 8px 0; border-bottom: 1px dashed var(--rule-2); }
  .tool.all > span:first-child { margin-right: auto; }
  .w { display: inline-block; width: 5px; height: 5px; margin-left: 7px; border-radius: 50%; background: var(--accent-fill); vertical-align: 2px; }
  .rule { display: inline-flex; flex: none; padding: 2px; border-radius: 8px; background: var(--sunk); }
  .rule button { height: 22px; padding: 0 8px; border-radius: 6px; font-size: 11.5px; color: var(--ink-3); }
  .rule [aria-checked="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  .acct { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 9px 4px; border-top: 1px solid var(--rule); font-size: 14px; }
  .acct b { font-weight: 400; }
  .acct .id { display: grid; min-width: 0; flex: 1; }
  .lbl { width: 100%; max-width: 220px; padding: 1px 5px; margin-left: -5px; border: 1px solid transparent; border-radius: 6px; background: none; font-size: 12px; color: var(--ink-3); outline: none; }
  .lbl:hover { border-color: var(--rule-2); }
  .lbl:focus { border-color: var(--accent-fill); background: var(--raised); color: var(--ink); }
  .whose { display: inline-flex; flex: none; padding: 2px; border-radius: 8px; background: var(--sunk); }
  .whose button { height: 22px; padding: 0 8px; border-radius: 6px; font-size: 11.5px; color: var(--ink-3); }
  .whose [aria-pressed="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  .add { justify-self: start; margin-top: 6px; }
  .folder { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .path { font-size: 12px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row { display: flex; gap: 10px; align-items: center; }
  .end { justify-content: flex-end; margin-top: 8px; }
  .link { color: var(--ink-3); font-size: 13px; text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .link:hover { color: var(--ink); }
  .bad { margin: 0; color: var(--accent); font-size: 13px; }
  .quiet { margin: 0; font-size: 12.5px; color: var(--ink-3); }
  .about { margin: 0; color: var(--ink-2); max-width: 62ch; }
  .changed { margin: 0; font-size: 13px; color: var(--ink-2); }
  @media (prefers-reduced-motion: reduce) { .dot.wait { animation: none; } }
</style>
