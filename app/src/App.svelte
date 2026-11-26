<script lang="ts">
  import { app } from "./lib/state.svelte";
  import Rail from "./components/Rail.svelte";
  import Conversation from "./components/Conversation.svelte";

  $effect(() => {
    document.documentElement.dataset.theme = app.theme;
  });
</script>

<div class="shell">
  <Rail />
  {#if app.page === "conversation"}
    <Conversation />
  {:else}
    <main class="later">
      <h1>{app.page === "memories" ? "Memories" : "Settings"}</h1>
      <p>This page is built after the Conversation checkpoint.</p>
    </main>
  {/if}
</div>

<style>
  .shell { display: flex; height: 100vh; }
  .later { flex: 1; padding: 40px; }
  h1 { font-weight: 300; }
</style>
