<!--
  The owner's own Google OAuth client, asked for once, where Connect is pressed. It is sealed
  on this PC and never shown again.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";

  let { done, cancel }: { done: () => void; cancel: () => void } = $props();
  let id = $state("");
  let secret = $state("");
  let problem = $state("");
  async function save() {
    problem = "";
    try {
      await app.call("setGoogleClient", { id: id.trim(), secret: secret.trim() });
      done();
    } catch (e) {
      problem = (e as Error).message;
    }
  }
</script>

<form class="client" onsubmit={(e) => (e.preventDefault(), save())}>
  <p class="note">Google needs your own OAuth client, a Desktop app client from your Google Cloud console. It stays sealed on this PC.</p>
  <input class="field mono" placeholder="Client ID" aria-label="Client ID" bind:value={id} required autocomplete="off" />
  <input class="field" type="password" placeholder="Client secret" aria-label="Client secret" bind:value={secret} required autocomplete="off" />
  {#if problem}<p class="bad">{problem}</p>{/if}
  <span class="row"><button class="btn primary" disabled={!id.trim() || !secret.trim()}>Save and connect</button><button type="button" class="btn" onclick={cancel}>Cancel</button></span>
</form>

<style>
  .client { display: grid; gap: 8px; max-width: 520px; padding-top: 8px; }
  .note { margin: 0; font-size: 12.5px; color: var(--ink-3); }
  .bad { margin: 0; color: var(--accent); font-size: 13px; }
  .row { display: flex; gap: 8px; }
</style>
