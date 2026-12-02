<!--
  Direction A, "Shelves": today's rail, grouped. Talk (OSCAR, the home chat, then its
  projects), Things, Help and Reach, each place with its live reading. It folds to icons and
  widens on hover, or stays open when pinned, like before.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import Icon from "../Icon.svelte";
  import Orb from "../Orb.svelte";
  import Meter from "./Meter.svelte";
  import { groups, go, here, homeReading } from "./readings";

  let hovered = $state(false);
  const wide = $derived(app.railPinned || hovered);
</script>

<div class="slot" class:pinned={app.railPinned}>
  <nav class="rail a" class:wide class:pinned={app.railPinned} aria-label="Main" onmouseenter={() => (hovered = true)} onmouseleave={() => (hovered = false)}>
    <div class="brand">
      <Orb state={app.orb} size={30} label="OSCAR, {app.narration}" />
      <span class="wordmark">OSCAR</span>
    </div>
    <h6>Talk</h6>
    <button class="item home" aria-current={here("conversation", null) ? "page" : undefined} onclick={() => go("conversation")} title={wide ? undefined : "OSCAR"}>
      <Icon name="chat" />
      <span class="label">OSCAR</span>
      <span class="reading">{homeReading()}</span>
    </button>
    {#each app.projects as p (p.id)}
      <button class="item project" aria-current={here("conversation", p.id) ? "page" : undefined} onclick={() => go("conversation", p.id)} title={wide ? undefined : p.name}>
        <i class="dot" style:background={p.color}></i>
        <span class="label">{p.name}</span>
        <span class="reading">{p.chats} chats</span>
      </button>
    {/each}
    <button class="item new" title={wide ? undefined : "New project"}>
      <Icon name="plus" size={16} />
      <span class="label">New project</span>
    </button>
    {#each groups as g (g.name)}
      <h6>{g.name}</h6>
      {#each g.places as p (p.label)}
        {#if p.page}
          {@const page = p.page}
          <button class="item" aria-current={here(page) ? "page" : undefined} onclick={() => go(page)} title={wide ? undefined : p.label}>
            <Icon name={p.icon} />
            <span class="label">{p.label}</span>
            <span class="reading">{p.reading()}</span>
          </button>
        {:else}
          <span class="item later" title={p.later}>
            <Icon name={p.icon} />
            <span class="label">{p.label}</span>
            <span class="reading">{p.reading()}</span>
          </span>
        {/if}
      {/each}
    {/each}
    <span class="spacer"></span>
    <Meter left={wide ? 240 : 68} />
    <button class="item" aria-current={app.page === "settings" ? "page" : undefined} onclick={() => (app.page = "settings")} title={wide ? undefined : "Settings"}>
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
  .slot { position: relative; z-index: 20; width: 60px; flex: none; height: 100vh; transition: width var(--mid) var(--ease); }
  .slot.pinned { width: 232px; }
  .rail {
    position: absolute; top: 0; left: 0; height: 100vh; width: 60px; display: flex; flex-direction: column; gap: 1px;
    padding: 14px 10px; border-right: 1px solid var(--rule); background: var(--paper); overflow: hidden;
    transition: width var(--mid) var(--ease), box-shadow var(--mid) var(--ease);
  }
  .rail.wide { width: 232px; }
  .rail.wide:not(.pinned) { box-shadow: var(--shadow-pop); }
  .brand { display: flex; align-items: center; gap: 12px; height: 40px; padding-left: 5px; margin-bottom: 6px; }
  .wordmark { font-family: "Azonix"; letter-spacing: .16em; font-size: 13px; white-space: nowrap; }
  /* Group names: quiet words when open, a hairline when folded. */
  h6 { margin: 12px 10px 3px; height: 14px; font: 400 11px/14px "Neuhade"; letter-spacing: .06em; color: var(--ink-4); white-space: nowrap; }
  .wordmark, .label, .reading, h6 { opacity: 0; transition: opacity var(--fast) var(--ease); }
  .wide .wordmark, .wide .label, .wide .reading, .wide h6 { opacity: 1; }
  .rail:not(.wide) h6 { background: linear-gradient(var(--rule), var(--rule)) center / 100% 1px no-repeat; }
  .dot { justify-self: center; width: 9px; height: 9px; border-radius: 50%; }
  .project .label { font-size: 15px; }
  .new { color: var(--ink-3); }
  .new :global(.icon) { justify-self: center; }
  .spacer { flex: 1; }
  .pin { color: var(--ink-3); }
</style>
