<!--
  Orbit's header controls, the same in both views and in the same place: map or list (icons,
  named on hover and focus), then Reach, Tricks or Growth.
-->
<script lang="ts">
  import Icon from "../Icon.svelte";
  import { orbit } from "./data.svelte";
</script>

<div class="views" role="radiogroup" aria-label="Orbit view">
  <button role="radio" aria-checked={orbit.view === "map"} aria-label="Map" data-tip="Map" onclick={() => orbit.setView("map")}><Icon name="orbit" size={15} /></button>
  <button role="radio" aria-checked={orbit.view === "list"} aria-label="List" data-tip="List" onclick={() => orbit.setView("list")}><Icon name="library" size={15} /></button>
</div>
<div class="seg" role="radiogroup" aria-label="Reach, Tricks or Growth">
  <button role="radio" aria-checked={orbit.half === "reach"} onclick={() => (orbit.half = "reach")}>Reach</button>
  <button role="radio" aria-checked={orbit.half === "tricks"} onclick={() => orbit.openTrick()}>Tricks</button>
  <button role="radio" aria-checked={orbit.half === "growth"} onclick={() => (orbit.half = "growth")}>Growth</button>
</div>

<style>
  .views, .seg { display: inline-flex; padding: 2px; gap: 2px; border-radius: 9px; background: var(--sunk); flex: none; }
  .seg { margin-left: auto; }
  button { position: relative; display: grid; place-items: center; height: 24px; border-radius: 7px; color: var(--ink-3); }
  .views button { width: 28px; }
  .seg button { padding: 0 11px; font-size: 13px; }
  button:hover { color: var(--ink); }
  [aria-checked="true"] { background: var(--raised); color: var(--ink); box-shadow: 0 1px 2px rgb(0 0 0 / .12); }
  /* A quick label under the icon: the native title waits too long. */
  [data-tip]::after { content: attr(data-tip); position: absolute; top: calc(100% + 6px); left: 50%; transform: translate(-50%, -2px); padding: 3px 7px; border-radius: 6px; background: var(--ink); color: var(--paper); font-size: 11.5px; white-space: nowrap; pointer-events: none; opacity: 0; transition: opacity var(--fast) var(--ease), transform var(--fast) var(--ease); z-index: 5; }
  [data-tip]:hover::after, [data-tip]:focus-visible::after { opacity: 1; transform: translate(-50%, 0); transition-delay: 250ms; }
  @media (prefers-reduced-motion: reduce) { [data-tip]::after { transition: none; transform: translate(-50%, 0); } }
</style>
