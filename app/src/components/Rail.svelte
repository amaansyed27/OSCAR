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
  // The free pool: only what providers reported counts, so with nothing reported it says so.
  const pool = $derived(app.pool?.pool);
  const share = $derived(pool?.fraction ?? null);
  const poolWords = $derived(share === null ? "not reported" : `${Math.round(share * 100)}% left`);
  const low = $derived(share !== null && share < 0.15);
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
  {#if pool}
    <button class="item meter" class:low onclick={openUsage} title="Free pool: {share === null ? "no provider in the pool reports what is left" : `${pool.left} of ${pool.limit} requests left today, measured`}">
      <span class="gauge" aria-hidden="true"><i style:height="{(share ?? 0) * 100}%"></i></span>
      <span class="label">Free pool</span>
      <span class="reading">{poolWords}</span>
    </button>
  {/if}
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
  /* The pool gauge: a short upright bar that drains; a full-width row reading once wide. */
  .gauge { justify-self: center; position: relative; width: 6px; height: 18px; border-radius: 3px; background: var(--rule-2); overflow: hidden; }
  .gauge i { position: absolute; left: 0; right: 0; bottom: 0; background: var(--sage); transition: height var(--mid) var(--ease); }
  .low .gauge i { background: var(--accent-fill); }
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
