<!-- Map or list: Orbit's two views of the same things; the choice is remembered. -->
<script lang="ts">
  import Icon from "../Icon.svelte";
  import { orbit } from "./data.svelte";
</script>

<div class="views" role="radiogroup" aria-label="Orbit view">
  <button role="radio" aria-checked={orbit.view === "map"} title="Map" aria-label="Map" onclick={() => orbit.setView("map")}><Icon name="orbit" size={15} /></button>
  <button role="radio" aria-checked={orbit.view === "list"} title="List" aria-label="List" onclick={() => orbit.setView("list")}><Icon name="library" size={15} /></button>
</div>

<style>
  .views { display: inline-flex; padding: 2px; gap: 2px; border-radius: 9px; background: var(--sunk); flex: none; }
  button { display: grid; place-items: center; width: 28px; height: 24px; border-radius: 7px; color: var(--ink-3); }
  button:hover { color: var(--ink); }
  [aria-checked="true"] { background: var(--raised); color: var(--ink); box-shadow: 0 1px 2px rgb(0 0 0 / .12); }
</style>
