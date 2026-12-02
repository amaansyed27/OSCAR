<!--
  The navigation rail, flush to the window edge. It widens to show labels while hovered,
  and stays wide when pinned. Each item shows a live reading, not just a name.
-->
<script lang="ts">
  import { app, type Page } from "../lib/state.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import Orb from "./Orb.svelte";
  import Stack from "./settings/Stack.svelte";
  import { poolParts, spendParts, usd } from "../lib/usage";

  const items: { page: Page; icon: IconName; label: string; reading: () => string }[] = [
    { page: "conversation", icon: "chat", label: "Conversation", reading: () => (app.busy ? app.narration : "") },
    { page: "made", icon: "made", label: "Made", reading: () => app.madeReading },
    { page: "memories", icon: "memory", label: "Memories", reading: () => (app.status?.memories ? `${app.status.memories}` : "") },
    { page: "automations", icon: "clock", label: "Automations", reading: () => app.automationsReading },
    { page: "orbit", icon: "orbit", label: "Orbit", reading: () => (app.tools.ready ? `${app.tools.ready} in reach` : "") },
  ];
  let hovered = $state(false);
  let open = $state(false);
  const wide = $derived(app.railPinned || hovered);
  // Usage as a ring that empties: what's left of the tightest spending limit once a key can
  // spend, else of the measured free pool. Nothing measured leaves the ring open, not full.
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
  // The ring's arcs: what each provider used of the free pool, in its colour, so the ring
  // reads like the Usage bars. Spending owners see the tightest limit as one arc instead.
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
  function togglePop() {
    pop = !pop;
    clearTimeout(popTimer);
    popPool = false;
    // Once the popover has grown, the pool bar unstacks by itself.
    if (pop) {
      void app.loadPool();
      void app.loadSearch();
      popTimer = setTimeout(() => (popPool = true), 260);
    }
  }
  function openUsage() {
    app.settingsSection = "usage";
    app.page = "settings";
    open = hovered = pop = false;
  }
  function away(e: MouseEvent) {
    if (pop && !(e.target as HTMLElement).closest(".usagepop, .meter")) pop = false;
  }
</script>

<svelte:window onclick={away} onkeydown={(e) => e.key === "Escape" && (pop = false)} />
<button class="fold" class:open aria-label="Open navigation" onclick={() => (open = true)}><Orb state={app.orb} size={26} /></button>
<div class="slot" class:pinned={app.railPinned}>
<nav class="rail" class:wide class:open class:pinned={app.railPinned} aria-label="Main" onmouseenter={() => (hovered = true)} onmouseleave={() => ((hovered = pop), (open = false))}>
  <div class="brand">
    <Orb state={app.orb} size={30} label="OSCAR, {app.narration}" />
    <span class="wordmark" aria-hidden={!wide}>OSCAR</span>
  </div>
  {#each items as item (item.page)}
    <button class="item" aria-current={app.page === item.page ? "page" : undefined} onclick={() => ((app.page = item.page), (open = false), (hovered = false))} title={wide ? undefined : item.label}>
      <Icon name={item.icon} />
      <span class="label">{item.label}</span>
      <span class="reading">{item.reading()}</span>
    </button>
  {/each}
  <span class="spacer"></span>
  <button class="item meter" class:low class:on={pop} aria-expanded={pop} onclick={togglePop} title={wide ? undefined : `Usage: ${app.usageReading || "nothing measured yet"}`}>
    <svg class="ring" viewBox="0 0 18 18" aria-hidden="true">
      <circle cx="9" cy="9" r="7" class="track" />
      {#if arcs.length}
        {#each arcs as a (a.id)}<circle cx="9" cy="9" r="7" class="arc" style:stroke={a.color} style:stroke-dasharray="{Math.max(0.01, a.len - 0.6)} {RING}" style:stroke-dashoffset={-a.at} />{/each}
      {:else if left !== null}<circle cx="9" cy="9" r="7" class="fill" style:stroke-dasharray="{left * RING} {RING}" />{/if}
    </svg>
    <span class="label">Usage</span>
    <span class="reading">{app.usageReading}</span>
  </button>
  <button class="item" aria-current={app.page === "settings" ? "page" : undefined} onclick={() => ((app.page = "settings"), (open = false), (hovered = false))} title={wide ? undefined : "Settings"}>
    <Icon name="settings" />
    <span class="label">Settings</span>
  </button>
  <button class="item pin" onclick={() => app.togglePin()} aria-pressed={app.railPinned} title={app.railPinned ? "Let the sidebar fold" : "Keep the sidebar open"}>
    <Icon name="pin" size={16} />
    <span class="label">{app.railPinned ? "Unpin" : "Keep open"}</span>
  </button>
</nav>
{#if pop}
  <div class="usagepop" role="dialog" aria-label="Usage today" style:left="{wide ? 228 : 68}px">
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
</div>

<style>
  /* The slot holds the layout; the rail floats over the content while it is only hovered. */
  .slot { position: relative; z-index: 20; width: 60px; flex: none; height: 100vh; transition: width var(--mid) var(--ease); }
  .slot.pinned { width: 220px; }
  .rail {
    position: absolute; top: 0; left: 0; height: 100vh; width: 60px; display: flex; flex-direction: column; gap: 2px;
    padding: 14px 10px; border-right: 1px solid var(--rule); background: var(--paper); overflow: hidden;
    transition: width var(--mid) var(--ease), box-shadow var(--mid) var(--ease);
  }
  .rail.wide { width: 220px; }
  .rail.wide:not(.pinned) { box-shadow: var(--shadow-pop); }
  .brand { display: flex; align-items: center; gap: 12px; height: 40px; padding-left: 5px; margin-bottom: 14px; }
  .wordmark { font-family: "Azonix"; letter-spacing: .16em; font-size: 13px; opacity: 0; transition: opacity var(--fast) var(--ease); white-space: nowrap; }
  .wide .wordmark { opacity: 1; }
  .item { display: grid; grid-template-columns: 20px auto 1fr; align-items: center; gap: 14px; height: 40px; padding: 0 10px; border-radius: 10px; color: var(--ink-2); text-align: left; white-space: nowrap; }
  .item:hover { background: var(--hover); color: var(--ink); }
  .item[aria-current="page"] { background: var(--sunk); color: var(--ink); }
  .label, .reading { opacity: 0; transition: opacity var(--fast) var(--ease); }
  .wide .label, .wide .reading { opacity: 1; }
  .reading { justify-self: end; font-size: 12px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; max-width: 90px; }
  .spacer { flex: 1; }
  /* The usage ring: empties clockwise from the top as the day is used. */
  .ring { justify-self: center; width: 18px; height: 18px; transform: rotate(-90deg); }
  .ring circle { fill: none; stroke-width: 2.25; }
  .ring .track { stroke: var(--rule-2); }
  .ring .fill { stroke: var(--sage); stroke-linecap: round; transition: stroke-dasharray var(--mid) var(--ease); }
  .ring .arc { transition: stroke-dasharray var(--mid) var(--ease), stroke-dashoffset var(--mid) var(--ease); }
  .low .ring .fill { stroke: var(--accent-fill); }
  /* Clicked, the ring spins a full turn as the popover grows out of it. */
  .ring { transition: transform 560ms var(--spring); }
  .meter.on .ring { transform: rotate(270deg); }
  .meter.on { background: var(--hover); color: var(--ink); }
  .usagepop {
    position: absolute; bottom: 62px; z-index: 30; width: 380px; padding: 14px 18px 12px; border-radius: 16px;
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
  .low .reading { color: var(--accent); }
  .pin { color: var(--ink-3); }
  /* Narrow windows: the rail folds into a small Orb button that opens the same list. */
  .fold { display: none; }
  @media (max-width: 560px) {
    .slot { width: 0; }
    .rail { position: fixed; top: 0; left: 0; width: 220px; transform: translateX(-100%); transition: transform var(--mid) var(--ease); box-shadow: var(--shadow-pop); }
    .rail.open { transform: none; }
    .rail .label, .rail .reading, .rail .wordmark { opacity: 1; }
    .rail .pin { display: none; }
    .fold { display: grid; place-items: center; position: fixed; z-index: 21; top: 10px; left: 12px; width: 32px; height: 32px; border-radius: 9px; }
    .fold.open { display: none; }
  }
</style>
