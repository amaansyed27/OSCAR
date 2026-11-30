<!--
  Start at sign-in: OSCAR waits in the tray so automations keep their times. Off by default;
  OSCAR also asks once, when the first timed automation is saved.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import Switch from "../Switch.svelte";

  let problem = $state("");
  async function set(on: boolean) {
    problem = "";
    try {
      await app.setLogin(on);
    } catch (e) {
      problem = (e as Error).message;
    }
  }
</script>

<h2>Start at sign-in</h2>
<p class="lede">Automations only run while OSCAR is open. Starting with Windows keeps their times.</p>
<div class="line">
  <div class="what"><b>Start OSCAR when I sign in</b></div>
  {#if app.login === null}<span class="quiet">Only in the desktop app</span>{:else}<Switch on={app.login} label="Start OSCAR when I sign in" change={set} />{/if}
</div>
{#if problem}<p class="bad">{problem}</p>{/if}

<style>
  .quiet { font-size: 13px; color: var(--ink-3); }
  .bad { color: var(--accent); font-size: 13px; }
</style>
