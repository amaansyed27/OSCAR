<!--
  The usage meter: a ring that empties as the day's free pool (or spending limit) is used.
  A click grows the Today popover out of it. Shared by every sidebar direction.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import Stack from "../settings/Stack.svelte";
  import { poolParts, spendParts, usd } from "../../lib/usage";

  let { left: popLeft = 68, label = true, compact = false }: { left?: number; label?: boolean; compact?: boolean } = $props();

  const spend = $derived(app.pool?.spending);
  const paid = $derived(!!spend && (spend.paidKeys > 0 || spend.month > 0));
  const left = $derived.by((): number | null => {
    const lim = app.settings?.limits;
    if (paid && spend && lim) {
      const caps = [lim.day_dollars !== null ? 1 - spend.today / (lim.day_dollars || 1e-9) : null, lim.month_dollars !== null ? 1 - spend.month / (lim.month_dollars || 1e-9) : null].filter((x) => x !== null);
      if (caps.length) return Math.max(0, Math.min(...caps));
    }
    return app.pool?.pool.fraction ?? null;
  });
  const low = $derived(left !== null && left < (app.settings?.limits.keep_for_chat ?? 15) / 100);
  const RING = 2 * Math.PI * 7;
  const pool = $derived(poolParts());
  const arcs = $derived.by(() => {
    if (paid || left === null || !pool.total) return [];
    let at = 0;
    return pool.parts.filter((p) => p.of && p.of > p.used).map((p) => {
      const len = (((p.of ?? 0) - p.used) / pool.total) * RING;
      const arc = { id: p.id, color: p.color, len, at };
      at += len;
      return arc;
    });
  });
  let pop = $state(false);
  let popPool = $state(false);
  let popTimer: ReturnType<typeof setTimeout> | undefined;
  const today = $derived(spendParts("today", app.settings?.limits.day_dollars ?? null));
  const search = $derived(app.searchCredits);
  function toggle() {
    pop = !pop;
    clearTimeout(popTimer);
    popPool = false;
    if (pop) {
      void app.loadPool();
      void app.loadSearch();
      popTimer = setTimeout(() => (popPool = true), 260);
    }
  }
  function openUsage() {
    app.settingsSection = "usage";
    app.page = "settings";
    pop = false;
  }
  function away(e: MouseEvent) {
    if (pop && !(e.target as HTMLElement).closest(".usagepop, .meter")) pop = false;
  }
</script>

<svelte:window onclick={away} onkeydown={(e) => e.key === "Escape" && (pop = false)} />
<button class="item meter" class:low class:on={pop} class:compact aria-expanded={pop} onclick={toggle} title={label ? undefined : `Usage: ${app.usageReading || "nothing measured yet"}`}>
  <svg class="ring" viewBox="0 0 18 18" aria-hidden="true">
    <circle cx="9" cy="9" r="7" class="track" />
    {#if arcs.length}
      {#each arcs as a (a.id)}<circle cx="9" cy="9" r="7" class="arc" style:stroke={a.color} style:stroke-dasharray="{Math.max(0.01, a.len - 0.6)} {RING}" style:stroke-dashoffset={-a.at} />{/each}
    {:else if left !== null}<circle cx="9" cy="9" r="7" class="fill" style:stroke-dasharray="{left * RING} {RING}" />{/if}
  </svg>
  {#if label}<span class="label">Usage</span>{/if}
  <span class="reading">{app.usageReading}</span>
</button>
{#if pop}
  <div class="usagepop" role="dialog" aria-label="Usage today" style:left="{popLeft}px">
    <h5><span>Today</span><span>{app.usageReading}</span></h5>
    <Stack compact title="Free pool" value={left === null || paid ? (app.pool?.pool.fraction != null ? `${Math.round(app.pool.pool.fraction * 100)}%` : "—") : `${Math.round(left * 100)}%`} valueSub="left" parts={pool.parts} total={pool.total} low={low && !paid} bind:open={popPool} />
    {#if paid}
      <Stack compact title="Spent today" value={usd(app.pool?.spending.today ?? 0)} valueSub={app.settings?.limits.day_dollars != null ? `of ${usd(app.settings.limits.day_dollars)}` : ""} parts={today.parts} total={today.total} />
    {/if}
    {#if !search && app.search?.engine === "oscar"}
      <div class="credits"><span>Search</span><span class="cb"><i style:width="100%"></i></span><span class="mono">OSCAR Search</span></div>
    {:else if search}
      <div class="credits">
        <span>Search credits</span>
        <span class="cb"><i style:width="{Math.min(100, (search.left / (search.of || 1)) * 100)}%"></i></span>
        <span class="mono">{search.left.toLocaleString()} left</span>
      </div>
    {/if}
    <button class="go" onclick={openUsage}>Open Usage and limits →</button>
  </div>
{/if}

<style>
  .ring { justify-self: center; width: 18px; height: 18px; transform: rotate(-90deg); transition: transform 560ms var(--spring); }
  .ring circle { fill: none; stroke-width: 2.25; }
  .ring .track { stroke: var(--rule-2); }
  .ring .fill { stroke: var(--sage); stroke-linecap: round; transition: stroke-dasharray var(--mid) var(--ease); }
  .ring .arc { transition: stroke-dasharray var(--mid) var(--ease), stroke-dashoffset var(--mid) var(--ease); }
  .low .ring .fill { stroke: var(--accent-fill); }
  .meter.on .ring { transform: rotate(270deg); }
  .meter.on { background: var(--hover); color: var(--ink); }
  .low .reading { color: var(--accent); }
  .meter:not(.compact) .reading { padding-left: 8px; }
  /* In a strip, the reading sits under the ring. */
  .compact { display: flex; flex-direction: column; gap: 3px; height: auto; padding: 8px 0; }
  .compact .reading { font-family: "DM Mono", monospace; font-size: 10px; max-width: none; }
  .usagepop {
    position: fixed; bottom: 62px; z-index: 30; width: 380px; padding: 14px 18px 12px; border-radius: 16px;
    background: var(--raised); box-shadow: var(--shadow-pop); transform-origin: 0 100%;
    animation: grow-pop 320ms var(--spring) both;
  }
  @keyframes grow-pop { from { opacity: 0; transform: scale(.2); } }
  .usagepop h5 { display: flex; justify-content: space-between; margin: 0 0 2px; font-weight: 400; font-size: 12px; color: var(--ink-3); }
  .credits { display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: 10px; padding: 10px 0; border-top: 1px solid var(--rule); font-size: 13px; }
  .cb { height: 6px; border-radius: 3px; background: var(--rule); overflow: hidden; }
  .cb i { display: block; height: 100%; border-radius: 3px; background: var(--blue); }
  .credits .mono { color: var(--ink-3); font-size: 11.5px; }
  .go { display: block; width: 100%; text-align: left; padding: 8px 0 2px; border-top: 1px solid var(--rule); font-size: 13px; color: var(--accent); }
  .go:hover { color: var(--ink); }
  @media (prefers-reduced-motion: reduce) { .ring .fill, .ring .arc, .ring { transition: none; } .usagepop { animation: none; } }
</style>
