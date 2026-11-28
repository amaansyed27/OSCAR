<!--
  The free pool as one bar: each model Auto can use is a segment as wide as its reported
  allowance, filled by what is left. Models whose provider reports nothing are named below
  it with OSCAR's own count, never a guessed allowance. Then OSCAR's own windows and days.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";

  $effect(() => void app.loadPool());
  const p = $derived(app.pool);
  const measured = $derived(p?.pool.members.filter((m) => m.limit) ?? []);
  // The shared OpenRouter allowance is one segment however many :free models draw on it.
  const segments = $derived.by(() => {
    const seen = new Set<string>();
    return measured.filter((m) => {
      if (m.source !== "measured, shared") return true;
      if (seen.has(m.provider)) return false;
      seen.add(m.provider);
      return true;
    });
  });
  const unreported = $derived(p?.pool.members.filter((m) => !m.limit) ?? []);
  const share = $derived(p?.pool.fraction ?? null);
  const short = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e4 ? `${Math.round(n / 1e3)}k` : n.toLocaleString());
  const peak = $derived(Math.max(1, ...(p?.history.map((d) => d.requests) ?? [1])));
  const days = $derived([...(p?.history ?? [])].reverse());
  const label = (m: { name: string; source: string; provider: string }) => (m.source === "measured, shared" ? `${app.providers.find((x) => x.id === m.provider)?.name ?? m.provider} free models` : m.name);
</script>

{#if p}
  <section class="group pool">
    <h3>Free pool</h3>
    {#if share === null}
      <p class="big">Not reported</p>
      <p class="how">No model in the Auto pool reports what is left, so OSCAR shows only what it counted itself. Automations keep to their own limits.</p>
    {:else}
      <p class="big" class:low={share < 0.15}><span class="mono">{Math.round(share * 100)}%</span> left today <small>{p.pool.left.toLocaleString()} of {p.pool.limit.toLocaleString()} requests · measured</small></p>
      <div class="bar" class:low={share < 0.15} role="img" aria-label="{Math.round(share * 100)} percent of the measured free pool left">
        {#each segments as m (m.model)}
          <span class="seg" style:flex-grow={m.limit} title="{label(m)}: {m.left} of {m.limit} left · {m.source}">
            <i style:width="{((m.left ?? 0) / (m.limit || 1)) * 100}%"></i>
          </span>
        {/each}
      </div>
      <div class="keys">
        {#each segments as m (m.model)}<span><b>{label(m)}</b> <span class="mono">{m.left}/{m.limit}</span>{m.resets ? ` · resets ${m.resets}` : ""}</span>{/each}
      </div>
      {#if share < 0.15}<p class="warn">Automations wait while the pool is below 15% and pause at 5%, so chat keeps what is left.</p>{/if}
    {/if}
    {#if unreported.length}
      <p class="how">Not reported by their provider: {#each unreported as m, i}{i ? ", " : ""}<span>{m.name}</span> <span class="mono">{m.countedToday}</span> counted today{/each}.</p>
    {/if}
  </section>

  <section class="group">
    <h3>{p.windowsLabel}</h3>
    <div class="windows">
      {#each p.windows as w (w.window)}
        <div class="win">
          <span class="wl">{w.label}</span>
          <span class="n mono">{w.requests.toLocaleString()}</span>
          <small>requests{w.rateLimited ? ` · ${w.rateLimited} limited` : ""}</small>
          <small><span class="mono">{short(w.tokens)}</span> tokens · {w.tokensSource}</small>
          <small>automations <span class="mono">{w.automationRequests}</span></small>
        </div>
      {/each}
    </div>
  </section>

  {#if days.length}
    <section class="group">
      <h3>Last {days.length} days · requests, automations darker</h3>
      <div class="days">
        {#each days as d (d.day)}
          <div class="day" title="{d.day}: {d.requests} requests, {d.automationRequests} by automations, {short(d.tokens)} tokens ({d.tokensSource})">
            <span class="col" style:height="{(d.requests / peak) * 100}%"><i style:height="{d.requests ? (d.automationRequests / d.requests) * 100 : 0}%"></i></span>
            <small class="mono">{d.day.slice(8)}</small>
          </div>
        {/each}
      </div>
    </section>
  {/if}
{/if}

<style>
  .big { margin: 0 0 10px; font-size: 22px; font-weight: 300; }
  .big .mono { font-size: 22px; }
  .big small { display: block; font-size: 12.5px; color: var(--ink-3); font-weight: 400; }
  .big.low { color: var(--accent); }
  .how { margin: 8px 0 0; font-size: 12.5px; color: var(--ink-3); max-width: 620px; }
  .warn { margin: 8px 0 0; font-size: 13px; color: var(--warn); }
  .bar { display: flex; gap: 3px; height: 10px; }
  .seg { position: relative; flex-basis: 0; min-width: 6px; border-radius: 3px; background: var(--rule); overflow: hidden; }
  .seg i { position: absolute; inset: 0 auto 0 0; background: var(--sage); }
  .bar.low .seg i { background: var(--accent-fill); }
  .keys { display: flex; flex-wrap: wrap; gap: 4px 18px; margin-top: 8px; font-size: 12.5px; color: var(--ink-3); }
  .keys b { font-weight: 400; color: var(--ink-2); }
  .windows { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); border-top: 1px solid var(--rule); border-bottom: 1px solid var(--rule); }
  .win { display: grid; gap: 1px; padding: 12px 14px 12px 0; }
  .win + .win { padding-left: 14px; border-left: 1px solid var(--rule); }
  .wl { font-size: 12.5px; color: var(--ink-2); }
  .n { font-size: 20px; }
  small { font-size: 12px; color: var(--ink-3); }
  .days { display: flex; align-items: flex-end; gap: 6px; height: 96px; }
  .day { flex: 1; display: grid; grid-template-rows: 1fr auto; height: 100%; gap: 4px; justify-items: center; }
  .col { align-self: end; position: relative; width: 100%; max-width: 28px; min-height: 2px; border-radius: 3px 3px 0 0; background: var(--sage-soft); overflow: hidden; }
  .col i { position: absolute; left: 0; right: 0; bottom: 0; background: var(--sage); }
  @media (max-width: 860px) {
    .windows { grid-template-columns: 1fr 1fr; }
    .win:nth-child(3) { padding-left: 0; border-left: 0; }
    .win:nth-child(n + 3) { border-top: 1px solid var(--rule); }
  }
</style>
