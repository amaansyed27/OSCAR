<!--
  The sidebar. Slice 08 options stop: three directions on the same live readings, picked with
  `?rail=a|b|c`, localStorage `oscar.railDirection`, or Ctrl+Alt+1/2/3 in the app. Only the
  chosen one stays after the pick.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import RailShelves from "./rail/RailShelves.svelte";
  import RailOrb from "./rail/RailOrb.svelte";
  import RailDoors from "./rail/RailDoors.svelte";

  function pick(e: KeyboardEvent) {
    const dir = ({ Digit1: "a", Digit2: "b", Digit3: "c" } as const)[e.code as "Digit1"];
    if (!e.ctrlKey || !e.altKey || !dir) return;
    app.railDirection = dir;
    try { localStorage.setItem("oscar.railDirection", dir); } catch {}
  }
</script>

<svelte:window onkeydown={pick} />
{#if app.railDirection === "b"}<RailOrb />{:else if app.railDirection === "c"}<RailDoors />{:else}<RailShelves />{/if}
