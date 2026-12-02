<!--
  The sidebar. Slice 08 options stop: three directions on the same live readings, picked with
  `?rail=a|b|c` or localStorage `oscar.railDirection`. Only the chosen one stays after the pick.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import RailShelves from "./rail/RailShelves.svelte";
  import RailOrb from "./rail/RailOrb.svelte";
  import RailDoors from "./rail/RailDoors.svelte";
</script>

{#if app.railDirection === "b"}<RailOrb />{:else if app.railDirection === "c"}<RailDoors />{:else}<RailShelves />{/if}
