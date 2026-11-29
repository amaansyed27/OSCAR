<!--
  About you: what OSCAR should know from the start. How it answers is on the Style page.
  Saved on leaving each field.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Personalization } from "../../lib/types";

  let p = $state<Personalization>({ areas: [], ...app.settings!.personalization });
  let saved = $state(false);
  async function save() {
    await app.choose({ personalization: $state.snapshot(p) });
    saved = true;
    setTimeout(() => (saved = false), 1400);
  }
</script>

<h2>About you</h2>
<p class="lede">A head start, for what you'd rather say once. OSCAR learns the rest as you talk.{#if saved}<span class="saved" role="status"> Saved.</span>{/if}</p>

<div class="group form">
  <label><span>What should OSCAR call you?</span><input class="field name" bind:value={p.name} onchange={save} /></label>
  <label><span>About you</span><textarea class="field" rows="4" bind:value={p.background} onchange={save} placeholder="Studies, work, where you live, what matters to you"></textarea></label>
  <label><span>What you're working on</span><textarea class="field" rows="4" bind:value={p.projects} onchange={save} placeholder="Projects, deadlines, goals"></textarea></label>
</div>

<style>
  .group.form { display: grid; gap: 20px; max-width: 720px; }
  label { display: grid; gap: 6px; }
  label span { font-size: 13px; color: var(--ink-2); }
  .name { max-width: 320px; }
  textarea { resize: vertical; line-height: 1.5; }
  .saved { color: var(--sage); }
</style>
