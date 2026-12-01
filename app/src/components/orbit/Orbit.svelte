<!--
  Orbit: what OSCAR can reach (connectors) and the tricks it knows (skills).
  Three layouts for the owner to pick from; Alt+1/2/3 switches while choosing (temporary).
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import Shelves from "./Shelves.svelte";
  import Map from "./Map.svelte";
  import Ledger from "./Ledger.svelte";
  import { orbit } from "./data.svelte";

  let look = $state(localStorage.getItem("orbit.look") ?? "a");
  $effect(() => {
    void orbit.load().catch((e) => (orbit.problem = (e as Error).message));
    void orbit.loadGoogle();
    const t = setInterval(() => void orbit.load().catch(() => {}), 3000);
    return () => clearInterval(t);
  });
  // A finished sign-in shows at once, not on the next poll.
  $effect(() => {
    if (app.signedIn) void orbit.load().then(() => orbit.loadGoogle()).catch(() => {});
  });
  function key(e: KeyboardEvent) {
    if (!e.altKey || !["1", "2", "3"].includes(e.key)) return;
    look = "abc".charAt(+e.key - 1);
    localStorage.setItem("orbit.look", look);
  }
</script>

<svelte:window onkeydown={key} />

<div class="orbit">
  {#if look === "b"}<Map />{:else if look === "c"}<Ledger />{:else}<Shelves />{/if}
</div>

<style>
  .orbit { flex: 1; min-width: 0; display: flex; }
  .orbit :global(.btn) { display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 12px; border-radius: 9px; font-size: 13px; border: 1px solid var(--rule-2); color: var(--ink-2); white-space: nowrap; transition: background var(--fast) var(--ease); }
  .orbit :global(.btn:hover) { background: var(--hover); color: var(--ink); }
  .orbit :global(.btn.primary) { background: var(--ink); color: var(--paper); border-color: transparent; }
  .orbit :global(.btn.danger) { background: var(--accent-fill); color: #fff; border-color: transparent; }
  .orbit :global(.btn:disabled) { opacity: .5; cursor: default; }
  .orbit :global(.field) { width: 100%; padding: 8px 12px; border: 1px solid var(--rule-2); border-radius: 10px; background: var(--raised); font-size: 14px; outline: none; }
  .orbit :global(.field:focus) { border-color: var(--accent-fill); }
  .orbit :global(.seg) { display: inline-flex; padding: 3px; gap: 2px; border-radius: 10px; background: var(--sunk); flex-shrink: 0; }
  .orbit :global(.seg button) { height: 26px; padding: 0 11px; border-radius: 8px; font-size: 13px; color: var(--ink-2); white-space: nowrap; }
  .orbit :global(.seg button[aria-pressed="true"]) { background: var(--raised); color: var(--ink); box-shadow: 0 1px 2px rgb(0 0 0 / .12); }
</style>
