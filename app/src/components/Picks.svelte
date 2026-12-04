<!--
  The owner's live picks: a small bar to switch between the options still open (initiative
  messages, the You view, the Growth page, the motion feel). Removed once the owner has picked.
-->
<script lang="ts">
  import { options, pick } from "../lib/options.svelte";
  import { FEELS, feel, setFeel, type Feel } from "../lib/motion";
  import { app } from "../lib/state.svelte";

  let open = $state(true);
  let f = $state<Feel>(feel());
  const ROWS = [
    { key: "initiative", label: "Spoke first", values: ["line", "note", "card"], go: () => (app.page = "conversation") },
    { key: "you", label: "You view", values: ["shelves", "portrait"], go: () => (app.page = "memories") },
    { key: "growth", label: "Growth", values: ["stage", "panel"], go: () => (app.page = "orbit") },
  ] as const;
</script>

<aside class="picks" class:open aria-label="Options to pick">
  <button class="tab" onclick={() => (open = !open)}>{open ? "Hide picks" : "Picks"}</button>
  {#if open}
    {#each ROWS as r (r.key)}
      <div class="row">
        <button class="go" onclick={r.go}>{r.label}</button>
        {#each r.values as v (v)}<button aria-pressed={options[r.key] === v} onclick={() => (pick(r.key, v as never), r.go())}>{v}</button>{/each}
      </div>
    {/each}
    <div class="row">
      <span class="go">Motion</span>
      {#each Object.keys(FEELS) as v (v)}<button aria-pressed={f === v} onclick={() => ((f = v as Feel), setFeel(v as Feel))}>{v}</button>{/each}
    </div>
  {/if}
</aside>

<style>
  .picks { position: fixed; right: 14px; bottom: 14px; z-index: 50; display: grid; gap: 4px; padding: 8px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); font-size: 12px; }
  .picks:not(.open) { padding: 0; background: none; box-shadow: none; }
  .tab { justify-self: end; padding: 3px 9px; border-radius: 7px; background: var(--ink); color: var(--paper); font-size: 11.5px; }
  .row { display: flex; align-items: center; gap: 3px; }
  .go { width: 82px; text-align: left; color: var(--ink-3); }
  button.go:hover { color: var(--ink); }
  .row button:not(.go) { height: 24px; padding: 0 9px; border-radius: 7px; color: var(--ink-2); }
  .row button:not(.go):hover { background: var(--hover); }
  .row [aria-pressed="true"] { background: var(--accent-soft); color: var(--ink); }
</style>
