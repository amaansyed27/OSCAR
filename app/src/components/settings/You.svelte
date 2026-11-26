<!-- About you: what OSCAR should know from the start and how it should answer. Saved on leaving each field. -->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Personalization } from "../../lib/types";

  let p = $state<Personalization>({ ...app.settings!.personalization });
  let saved = $state(false);
  async function save() {
    await app.choose({ personalization: { ...p } });
    saved = true;
    setTimeout(() => (saved = false), 1400);
  }
  const styles = [
    { id: "", label: "Natural" },
    { id: "warm", label: "Warm" },
    { id: "direct", label: "Direct" },
    { id: "formal", label: "Formal" },
  ];
  const lengths = [
    { id: "", label: "As needed" },
    { id: "short", label: "Short" },
    { id: "detailed", label: "Detailed" },
  ];
</script>

<h2>About you</h2>
<p class="lede">A head start for OSCAR. It also learns as you talk; this is for what you'd rather say once.{#if saved}<span class="saved"> Saved.</span>{/if}</p>

<div class="group form">
  <label><span>What should OSCAR call you?</span><input class="field" bind:value={p.name} onchange={save} /></label>
  <label><span>About you</span><textarea class="field" rows="3" bind:value={p.background} onchange={save} placeholder="Studies, work, where you live, what matters to you"></textarea></label>
  <label><span>What you're working on</span><textarea class="field" rows="3" bind:value={p.projects} onchange={save} placeholder="Projects, deadlines, goals"></textarea></label>
  <label><span>How OSCAR should answer</span><textarea class="field" rows="3" bind:value={p.instructions} onchange={save} placeholder="For example: use metric units; show a table when comparing"></textarea></label>
  <div class="pick">
    <span>Tone</span>
    <div class="chips">{#each styles as s (s.id)}<button aria-pressed={(p.style ?? "") === s.id} onclick={() => ((p.style = s.id), save())}>{s.label}</button>{/each}</div>
  </div>
  <div class="pick">
    <span>Length</span>
    <div class="chips">{#each lengths as l (l.id)}<button aria-pressed={(p.length ?? "") === l.id} onclick={() => ((p.length = l.id), save())}>{l.label}</button>{/each}</div>
  </div>
</div>

<style>
  .form { display: grid; gap: 18px; max-width: 620px; }
  label, .pick { display: grid; gap: 6px; }
  label span, .pick > span { font-size: 13px; color: var(--ink-2); }
  textarea { resize: vertical; line-height: 1.5; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chips button { height: 32px; padding: 0 14px; border-radius: 16px; border: 1px solid var(--rule-2); font-size: 13.5px; color: var(--ink-2); }
  .chips [aria-pressed="true"] { border-color: var(--accent-fill); background: var(--accent-soft); color: var(--ink); }
  .saved { color: var(--sage); }
</style>
