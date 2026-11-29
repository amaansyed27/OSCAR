<!--
  The navigation rail, flush to the window edge. It widens to show labels while hovered,
  and stays wide when pinned. Each item shows a live reading, not just a name.
-->
<script lang="ts">
  import { app, type Page } from "../lib/state.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import Orb from "./Orb.svelte";

  const items: { page: Page; icon: IconName; label: string; reading: () => string }[] = [
    { page: "conversation", icon: "chat", label: "Conversation", reading: () => (app.busy ? app.narration : "") },
    { page: "memories", icon: "memory", label: "Memories", reading: () => (app.status?.memories ? `${app.status.memories}` : "") },
    { page: "automations", icon: "clock", label: "Automations", reading: () => app.automationsReading },
    { page: "tools", icon: "tools", label: "Tools", reading: () => (app.approvals.length ? "needs you" : app.tools.ready ? `${app.tools.ready} on` : "") },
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
  function openUsage() {
    app.settingsSection = "usage";
    app.page = "settings";
    open = hovered = false;
  }
</script>

<button class="fold" class:open aria-label="Open navigation" onclick={() => (open = true)}><Orb state={app.orb} size={26} /></button>
<div class="slot" class:pinned={app.railPinned}>
<nav class="rail" class:wide class:open class:pinned={app.railPinned} aria-label="Main" onmouseenter={() => (hovered = true)} onmouseleave={() => ((hovered = false), (open = false))}>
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
  <button class="item meter" class:low onclick={openUsage} title={wide ? undefined : `Usage: ${app.usageReading || "nothing measured yet"}`}>
    <svg class="ring" viewBox="0 0 18 18" aria-hidden="true">
      <circle cx="9" cy="9" r="7" class="track" />
      {#if left !== null}<circle cx="9" cy="9" r="7" class="fill" style:stroke-dasharray="{left * RING} {RING}" />{/if}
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
  .low .ring .fill { stroke: var(--accent-fill); }
  @media (prefers-reduced-motion: reduce) { .ring .fill { transition: none; } }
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
