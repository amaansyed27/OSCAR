<script lang="ts">
  import { app } from "./lib/state.svelte";
  import Rail from "./components/Rail.svelte";
  import Conversation from "./components/Conversation.svelte";
  import Memories from "./components/Memories.svelte";
  import Settings from "./components/Settings.svelte";
  import Automations from "./components/Automations.svelte";
  import Canvas from "./components/Canvas.svelte";
  import Sheet from "./components/Sheet.svelte";
  import Orbit from "./components/orbit/Orbit.svelte";
  import Library from "./components/Library.svelte";
  import Work from "./components/Work.svelte";
  import { kick, shared } from "./lib/orb";
  import { rise } from "./lib/motion";
  import { bridge } from "./lib/bridge";
  import Picks from "./components/Picks.svelte";

  $effect(() => {
    document.documentElement.dataset.theme = app.theme;
  });
  // One face for every Orb: this window's, and the floating Orb's window.
  $effect(() => {
    const face = app.face;
    shared.set(face);
    kick();
    void bridge.then((b) => b.sendFace(face));
  });
  // The floating Orb comes back as the owner left it.
  $effect(() => {
    if (app.floating) void bridge.then((b) => b.floatOrb(true));
  });
</script>

<div class="shell">
  <Rail />
  {#key app.page}
  <div class="page" in:rise>
  {#if app.page === "conversation"}
    <Conversation />
    {#if app.canvas}<Canvas />{:else if app.sheet}<Sheet />{:else if app.workOpen}<Work />{/if}
  {:else if app.page === "made"}
    <Library />
    {#if app.sheet}<Sheet />{/if}
  {:else if app.page === "memories"}
    <Memories />
  {:else if app.page === "automations"}
    <Automations />
  {:else if app.page === "orbit"}
    <Orbit />
  {:else}
    <Settings />
  {/if}
  </div>
  {/key}
</div>
<Picks />

<style>
  .shell { display: flex; height: 100vh; }
  .page { flex: 1; min-width: 0; display: flex; }
</style>
