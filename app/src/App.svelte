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

  $effect(() => {
    document.documentElement.dataset.theme = app.theme;
  });
</script>

<div class="shell">
  <Rail />
  {#if app.page === "conversation"}
    <Conversation />
    {#if app.canvas}<Canvas />{:else if app.sheet}<Sheet />{:else if app.workOpen && app.workFolder}<Work />{/if}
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

<style>
  .shell { display: flex; height: 100vh; }
</style>
