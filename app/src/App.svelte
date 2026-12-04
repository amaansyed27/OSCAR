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
  import { options } from "./lib/options.svelte";
  import Picks from "./components/Picks.svelte";

  $effect(() => {
    document.documentElement.dataset.theme = app.theme;
  });
  // One face for every Orb in this window.
  $effect(() => {
    shared.set(app.face);
    kick();
  });
  // The floating Orb and the tray show the same state, and ask this window to change it.
  $effect(() => {
    const look = app.look(options.orb);
    void bridge.then((b) => b.sendLook(look));
  });
  void bridge.then((b) => b.onQuick((a) => void app.quick(a).catch((e) => (app.notice = { kind: "error", text: (e as Error).message }))));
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
