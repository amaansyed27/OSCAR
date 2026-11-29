<!--
  Activity: every tool call OSCAR made or was refused, newest first. Arguments are stored
  redacted, so nothing here can show a secret.
-->
<script lang="ts">
  import { app, utc } from "../../lib/state.svelte";
  import type { ToolCall } from "../../lib/types";

  let calls = $state<ToolCall[]>([]);
  let search = $state("");
  let open = $state<number | null>(null);
  let more = $state(true);
  async function load(reset = true) {
    const page = await app.call("toolCalls", { search: search.trim(), before: reset ? undefined : calls.at(-1)?.id });
    calls = reset ? page : [...calls, ...page];
    more = page.length >= 60; // the core returns pages of 60 (runtime.rs, toolCalls)
  }
  $effect(() => {
    void search;
    const t = setTimeout(() => void load(), 200);
    return () => clearTimeout(t);
  });
  const when = (c: ToolCall) => {
    const d = utc(c.created);
    return d.toDateString() === new Date().toDateString() ? d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }) : d.toLocaleDateString(undefined, { day: "numeric", month: "short" });
  };
  const source = (c: ToolCall) => (c.server.startsWith("skill:") ? `${c.server.slice(6)} skill` : c.server);
  const pretty = (s: string) => {
    try {
      return JSON.stringify(JSON.parse(s), null, 2);
    } catch {
      return s;
    }
  };
  const tone = (c: ToolCall) => (/denied|blocked|expired|stopped/.test(c.decision) ? "refused" : c.ok ? "ok" : "failed");
</script>

<h2>Activity</h2>
<p class="lede">Every tool call, who allowed it and what came back.</p>
<input class="field search" type="search" placeholder="Search tools, servers, arguments or results" bind:value={search} />

<section class="group log">
  {#if !calls.length}<p class="empty">{search ? "Nothing matches." : "No tool calls yet."}</p>{/if}
  {#each calls as c (c.id)}
    <div class="call {tone(c)}">
      <button class="head" onclick={() => (open = open === c.id ? null : c.id)} aria-expanded={open === c.id}>
        <span class="time mono">{when(c)}</span>
        <span class="name"><b class="mono">{c.tool}</b> <span>{source(c)}</span></span>
        <span class="decision">{c.decision || "ran"}</span>
        <span class="ms mono">{c.ms < 1000 ? `${c.ms} ms` : `${(c.ms / 1000).toFixed(1)} s`}</span>
      </button>
      {#if open === c.id}
        <div class="detail">
          <dl>
            <div><dt>Risk</dt><dd>{c.risk}</dd></div>
            <div><dt>From</dt><dd>{c.origin}{c.turn ? ` · reply ${c.turn}` : ""}</dd></div>
            <div><dt>Result</dt><dd>{tone(c) === "refused" ? "not run" : c.ok ? "ok" : "failed"}</dd></div>
          </dl>
          {#if c.arguments && c.arguments !== "{}"}<pre class="mono">{pretty(c.arguments)}</pre>{/if}
          {#if c.result}<p class="result">{c.result}</p>{/if}
        </div>
      {/if}
    </div>
  {/each}
  {#if more && calls.length}<button class="btn more" onclick={() => load(false)}>Older</button>{/if}
</section>

<style>
  .search { max-width: 520px; margin-bottom: 18px; }
  .empty { color: var(--ink-3); }
  .call { border-top: 1px solid var(--rule); }
  .call:last-of-type { border-bottom: 1px solid var(--rule); }
  .head { display: grid; grid-template-columns: 64px minmax(0, 1fr) auto 64px; gap: 16px; align-items: baseline; width: 100%; padding: 11px 0; text-align: left; }
  .head:hover { background: linear-gradient(90deg, transparent, var(--hover) 10%, var(--hover) 90%, transparent); }
  .time, .ms { font-size: 12px; color: var(--ink-3); }
  .ms { text-align: right; }
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name b { font-weight: 400; font-size: 13px; }
  .name span { font-size: 12.5px; color: var(--ink-3); }
  .decision { font-size: 12.5px; color: var(--ink-2); }
  .refused .decision { color: var(--accent); }
  .failed .decision { color: var(--warn); }
  .detail { padding: 0 0 14px 80px; }
  dl { display: flex; gap: 24px; margin: 0 0 8px; }
  dt { font-size: 11.5px; color: var(--ink-3); }
  dd { margin: 0; font-size: 13px; }
  pre { margin: 0 0 8px; padding: 9px 11px; max-height: 200px; overflow: auto; border-radius: 8px; background: var(--sunk); font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .result { margin: 0; font-size: 13px; color: var(--ink-2); white-space: pre-wrap; overflow-wrap: anywhere; }
  .more { margin-top: 14px; }
  @media (max-width: 860px) { .head { grid-template-columns: 52px minmax(0, 1fr) 56px; } .decision { display: none; } .detail { padding-left: 0; } }
</style>
