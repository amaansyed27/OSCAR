<!--
  One turn's trace, for triage: each model call (key slot label, status, time, tokens), waits,
  tools, and what the prompt was made of. Read from this PC only; Copy and Export share it.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { shortName } from "../lib/models";
  import type { TurnTrace } from "../lib/types";
  let { message }: { message: number } = $props();
  let trace = $state<TurnTrace | null>(null);
  let note = $state("");
  $effect(() => {
    void app.call("turnTrace", message).then((t) => (trace = t), () => (trace = null));
  });
  const num = (n: unknown) => (typeof n === "number" ? n.toLocaleString() : "");
  const secs = (ms: number) => (ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`);
  const tokens = (u: Record<string, any>) => {
    const cached = u?.prompt_tokens_details?.cached_tokens ?? u?.cached_tokens ?? u?.cache_read_input_tokens;
    const input = u?.prompt_tokens ?? u?.input_tokens;
    const output = u?.completion_tokens ?? u?.output_tokens;
    return [input != null && `${num(input)} in`, output != null && `${num(output)} out`, cached && `${num(cached)} cached`].filter(Boolean).join(" · ");
  };
  const PARTS = ["system", "tools", "memories", "history", "other_evidence", "input"] as const;
  const parts = $derived(PARTS.map((p) => ({ p, n: Number(trace?.parts?.[p] ?? 0) })).filter((x) => x.n > 0));
  const whole = $derived(parts.reduce((a, b) => a + b.n, 0) || 1);
  const json = () => JSON.stringify(trace, null, 2);
  async function copy() {
    await navigator.clipboard.writeText(json());
    note = "Copied";
  }
  async function save() {
    note = `Saved to ${await app.download(`OSCAR trace ${message}.json`, json())}`;
  }
</script>

{#if trace}
  <div class="trace">
    <div class="head">
      <span>{trace.calls.length} model {trace.calls.length === 1 ? "call" : "calls"} · {secs(trace.ms)} · {trace.outcome}</span>
      <span class="acts">
        {#if note}<span class="note">{note}</span>{/if}
        <button onclick={copy}>Copy trace</button>
        <button onclick={save}>Export</button>
      </span>
    </div>
    {#each trace.calls as c}
      <div class="row">
        <i class="dot" class:ok={c.status < 300} class:limit={c.status === 429}></i>
        <span class="mono">{shortName(c.model, app.models)}</span>
        <span class="mono dim">{c.key}</span>
        <span class="mono">{c.status}</span>
        <span class="dim">{c.end_ms != null ? secs(c.end_ms - c.start_ms) : "unfinished"}</span>
        <span class="dim">{tokens(c.usage)}</span>
        {#if c.error}<span class="err">{c.error}</span>{/if}
      </div>
    {/each}
    {#each trace.waits as w}
      <div class="row"><i class="dot limit"></i><span>Waited {w.seconds} s for {w.provider}</span></div>
    {/each}
    {#each trace.tools as t}
      <div class="row"><i class="dot" class:ok={t.ok}></i><span class="mono">{t.tool}</span><span class="dim">{secs(t.ms)}</span></div>
    {/each}
    {#if parts.length}
      <div class="bar" aria-hidden="true">{#each parts as x}<span class={x.p} style:flex-grow={x.n}></span>{/each}</div>
      <div class="legend">
        {#each parts as x}<span><i class={x.p}></i>{x.p.replace("_", " ")} {num(x.n)}</span>{/each}
        <span class="dim">estimated tokens</span>
      </div>
    {/if}
    {#if trace.memories.length}<div class="dim small">Recalled memories {trace.memories.map((m) => `#${m}`).join(" ")}</div>{/if}
    {#each trace.errors as e}<div class="err">{e}</div>{/each}
  </div>
{:else}
  <span class="dim">No trace for this reply (traces start with this version and keep 30 days).</span>
{/if}

<style>
  .trace { display: grid; gap: 5px; }
  .head { display: flex; justify-content: space-between; align-items: center; gap: 10px; color: var(--ink-2); }
  .acts { display: flex; align-items: center; gap: 2px; }
  .acts button { padding: 2px 8px; border-radius: 6px; font-size: 12px; color: var(--ink-2); }
  .acts button:hover { background: var(--hover); color: var(--ink); }
  .note { font-size: 12px; color: var(--ink-3); margin-right: 4px; max-width: 260px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px; }
  .mono { font-family: "DM Mono", monospace; font-size: 11.5px; color: var(--ink-2); }
  .dim { color: var(--ink-3); }
  .small { font-size: 12px; }
  .err { flex-basis: 100%; font-family: "DM Mono", monospace; font-size: 11px; color: var(--ink-3); overflow-wrap: anywhere; }
  .dot { flex: none; width: 6px; height: 6px; border-radius: 50%; background: var(--accent-fill); align-self: center; }
  .dot.ok { background: var(--sage); }
  .dot.limit { background: var(--warn); }
  .bar { display: flex; height: 6px; margin-top: 4px; border-radius: 3px; overflow: hidden; gap: 1px; }
  .bar span { min-width: 2px; }
  .legend { display: flex; flex-wrap: wrap; gap: 2px 12px; font-size: 12px; color: var(--ink-2); }
  .legend i { display: inline-block; width: 7px; height: 7px; border-radius: 2px; margin-right: 5px; }
  .system { background: var(--ink-3); }
  .tools { background: var(--blue); }
  .memories { background: var(--accent-fill); }
  .history { background: var(--sage); }
  .other_evidence { background: var(--rule-2); }
  .input { background: var(--warn); }
</style>
