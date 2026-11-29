<!--
  Style: how OSCAR answers. The hero is a sample reply in the chosen base style; then the
  dials, length, level, visuals and language, standing instructions, and per-area ones.
  Layers, highest first: an area's instructions, "Always", characteristics, the base style.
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
  // Each base style shows how it sounds, on the same question.
  const styles = [
    { id: "", label: "Natural", sample: "It'll likely rain after four, so take an umbrella if you're out late." },
    { id: "friendly", label: "Friendly", sample: "Looks like rain after four. Worth tucking an umbrella in your bag!" },
    { id: "professional", label: "Professional", sample: "Rain is expected from 16:00. An umbrella is advisable for evening plans." },
    { id: "candid", label: "Candid", sample: "Rain after four. Skip the long walk home or take an umbrella." },
    { id: "efficient", label: "Efficient", sample: "Rain from 16:00. Umbrella." },
    { id: "quirky", label: "Quirky", sample: "The clouds have an afternoon appointment around four. Bring an umbrella as your plus-one." },
    { id: "cynical", label: "Cynical", sample: "Rain after four, naturally. An umbrella, if you insist on going out." },
  ];
  const style = $derived(styles.find((s) => s.id === (p.style ?? "")) ?? styles[0]!);
  const dials: { key: "warmth" | "enthusiasm" | "headers" | "emoji"; label: string }[] = [
    { key: "warmth", label: "Warmth" },
    { key: "enthusiasm", label: "Enthusiasm" },
    { key: "headers", label: "Headers and lists" },
    { key: "emoji", label: "Emoji" },
  ];
  const lengths = [
    { id: "", label: "As needed" },
    { id: "short", label: "Short" },
    { id: "detailed", label: "Detailed" },
  ];
  const levels = [
    { id: "", label: "Everyday" },
    { id: "simple", label: "Simple" },
    { id: "expert", label: "Expert" },
  ];
  const visuals = [
    { id: "more", label: "More" },
    { id: "", label: "When they help" },
    { id: "less", label: "Less" },
    { id: "off", label: "Off" },
  ];
  function addArea() {
    p.areas = [...(p.areas ?? []), { name: "", instructions: "" }];
  }
  function removeArea(i: number) {
    p.areas = (p.areas ?? []).filter((_, j) => j !== i);
    void save();
  }
</script>

<h2>Style</h2>
<p class="lede">How OSCAR talks. Never what it may do.{#if saved}<span class="saved" role="status"> Saved.</span>{/if}</p>

<div class="hero sample">
  <div class="say">
    <small>Will it rain today?</small>
    <blockquote aria-live="polite">{style.sample}</blockquote>
  </div>
  <div class="styles" role="group" aria-label="Base style">
    {#each styles as s (s.id)}<button aria-pressed={(p.style ?? "") === s.id} onclick={() => ((p.style = s.id), save())}>{s.label}</button>{/each}
  </div>
</div>

<div class="group">
  <h3>Character</h3>
  {#each dials as d (d.key)}
    <div class="line">
      <div class="what"><b>{d.label}</b></div>
      <div class="seg" role="group" aria-label={d.label}>
        {#each [["less", "Less"], ["", "Default"], ["more", "More"]] as [id, label] (id)}
          <button aria-pressed={(p[d.key] ?? "") === id} onclick={() => ((p[d.key] = id), save())}>{label}</button>
        {/each}
      </div>
    </div>
  {/each}
</div>

<div class="group">
  <h3>Replies</h3>
  <div class="line">
    <div class="what"><b>Length</b></div>
    <div class="seg" role="group" aria-label="Length">{#each lengths as l (l.id)}<button aria-pressed={(p.length ?? "") === l.id} onclick={() => ((p.length = l.id), save())}>{l.label}</button>{/each}</div>
  </div>
  <div class="line">
    <div class="what"><b>Reading level</b></div>
    <div class="seg" role="group" aria-label="Reading level">{#each levels as l (l.id)}<button aria-pressed={(p.reading_level ?? "") === l.id} onclick={() => ((p.reading_level = l.id), save())}>{l.label}</button>{/each}</div>
  </div>
  <div class="line">
    <div class="what"><b>Tables, charts and forms</b></div>
    <div class="seg" role="group" aria-label="Tables, charts and forms in replies">{#each visuals as v (v.id)}<button aria-pressed={(p.visuals ?? "") === v.id} onclick={() => ((p.visuals = v.id), save())}>{v.label}</button>{/each}</div>
  </div>
  <div class="line">
    <div class="what"><b>Language</b></div>
    <input class="field lang" bind:value={p.language} onchange={save} placeholder="The one you write in" aria-label="Reply language" />
  </div>
</div>

<div class="group">
  <h3>Always</h3>
  <textarea class="field" rows="3" bind:value={p.instructions} onchange={save} placeholder="For example: use metric units; show a table when comparing" aria-label="Always"></textarea>
</div>

<div class="group">
  <h3>For one area <button class="act" onclick={addArea}>+ Add an area</button></h3>
  {#each p.areas ?? [] as a, i (i)}
    <div class="area">
      <input class="field" bind:value={a.name} onchange={save} placeholder="Area, e.g. Thesis" aria-label="Area name" />
      <input class="field" bind:value={a.instructions} onchange={save} placeholder="e.g. Cite papers by author and year" aria-label="Instructions for this area" />
      <button class="remove" onclick={() => removeArea(i)} aria-label="Remove {a.name || 'this area'}">Remove</button>
    </div>
  {/each}
  {#if !(p.areas ?? []).length}<p class="quiet">Instructions that apply only when a message names the area, and come first.</p>{/if}
</div>

<style>
  .hero.sample { flex-direction: column; align-items: stretch; gap: 16px; }
  .sample small { font-size: 12px; color: var(--ink-3); }
  blockquote { margin: 4px 0 0; font-size: 19px; font-weight: 300; line-height: 1.45; color: var(--ink); }
  .styles { display: flex; flex-wrap: wrap; gap: 6px; }
  .styles button { height: 32px; padding: 0 14px; border-radius: 16px; font-size: 13.5px; color: var(--ink-2); background: var(--paper); }
  .styles button:hover { color: var(--ink); }
  .styles [aria-pressed="true"] { background: var(--ink); color: var(--paper); }
  .field.lang { width: 240px; }
  textarea { resize: vertical; line-height: 1.5; }
  .area { display: grid; grid-template-columns: 200px 1fr auto; gap: 8px; align-items: center; padding: 6px 0; }
  .remove { height: 32px; padding: 0 10px; border-radius: 8px; font-size: 13px; color: var(--ink-3); }
  .remove:hover { background: var(--hover); color: var(--accent); }
  .quiet { margin: 0; color: var(--ink-3); font-size: 13.5px; }
  .saved { color: var(--sage); }
  @media (max-width: 560px) { .area { grid-template-columns: 1fr auto; } }
</style>
