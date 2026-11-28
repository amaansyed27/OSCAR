<!--
  About you: what OSCAR should know from the start and how it should answer. Layers, highest
  first: an area's instructions, your standing instructions, characteristics, the base style.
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

<h2>About you</h2>
<p class="lede">A head start for OSCAR. It also learns as you talk; this is for what you'd rather say once.{#if saved}<span class="saved" role="status"> Saved.</span>{/if}</p>

<div class="group form">
  <label><span>What should OSCAR call you?</span><input class="field" bind:value={p.name} onchange={save} /></label>
  <label><span>About you</span><textarea class="field" rows="3" bind:value={p.background} onchange={save} placeholder="Studies, work, where you live, what matters to you"></textarea></label>
  <label><span>What you're working on</span><textarea class="field" rows="3" bind:value={p.projects} onchange={save} placeholder="Projects, deadlines, goals"></textarea></label>
</div>

<h3>How OSCAR answers</h3>
<div class="group form">
  <div class="pick">
    <span>Base style</span>
    <div class="chips">{#each styles as s (s.id)}<button aria-pressed={(p.style ?? "") === s.id} onclick={() => ((p.style = s.id), save())}>{s.label}</button>{/each}</div>
    <blockquote aria-live="polite"><span class="q">Will it rain today?</span>{style.sample}</blockquote>
  </div>
  <div class="dials">
    {#each dials as d (d.key)}
      <div class="dial" role="radiogroup" aria-label={d.label}>
        <span>{d.label}</span>
        <div class="seg">
          {#each [["less", "Less"], ["", "Default"], ["more", "More"]] as [id, label] (id)}
            <button role="radio" aria-checked={(p[d.key] ?? "") === id} onclick={() => ((p[d.key] = id), save())}>{label}</button>
          {/each}
        </div>
      </div>
    {/each}
  </div>
  <div class="pair">
    <div class="pick"><span>Length</span><div class="chips">{#each lengths as l (l.id)}<button aria-pressed={(p.length ?? "") === l.id} onclick={() => ((p.length = l.id), save())}>{l.label}</button>{/each}</div></div>
    <div class="pick"><span>Reading level</span><div class="chips">{#each levels as l (l.id)}<button aria-pressed={(p.reading_level ?? "") === l.id} onclick={() => ((p.reading_level = l.id), save())}>{l.label}</button>{/each}</div></div>
  </div>
  <div class="pair">
    <div class="pick"><span>Tables, charts and forms in replies</span><div class="chips">{#each visuals as v (v.id)}<button aria-pressed={(p.visuals ?? "") === v.id} onclick={() => ((p.visuals = v.id), save())}>{v.label}</button>{/each}</div></div>
    <label><span>Reply language</span><input class="field" bind:value={p.language} onchange={save} placeholder="The language you write in" /></label>
  </div>
  <label><span>Always</span><textarea class="field" rows="3" bind:value={p.instructions} onchange={save} placeholder="For example: use metric units; show a table when comparing"></textarea></label>
</div>

<h3>For one area</h3>
<p class="lede">Instructions that apply only when a message names the area. They come first.</p>
<div class="group areas">
  {#each p.areas ?? [] as a, i (i)}
    <div class="area">
      <input class="field name" bind:value={a.name} onchange={save} placeholder="Area, e.g. Thesis" aria-label="Area name" />
      <input class="field" bind:value={a.instructions} onchange={save} placeholder="e.g. Cite papers by author and year" aria-label="Instructions for this area" />
      <button class="remove" onclick={() => removeArea(i)} aria-label="Remove {a.name || 'this area'}">Remove</button>
    </div>
  {/each}
  <button class="add" onclick={addArea}>Add an area</button>
</div>
<p class="note">Style changes how OSCAR talks, never what it may do; permissions stay in Privacy.</p>

<style>
  .form { display: grid; gap: 18px; max-width: 720px; }
  h3 { margin: 30px 0 10px; font-size: 15px; font-weight: 500; }
  label, .pick { display: grid; gap: 6px; align-content: start; }
  label span, .pick > span, .dial > span { font-size: 13px; color: var(--ink-2); }
  textarea { resize: vertical; line-height: 1.5; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chips button { height: 32px; padding: 0 14px; border-radius: 16px; border: 1px solid var(--rule-2); font-size: 13.5px; color: var(--ink-2); }
  .chips [aria-pressed="true"] { border-color: var(--accent-fill); background: var(--accent-soft); color: var(--ink); }
  blockquote { margin: 6px 0 0; padding: 10px 14px; border-left: 2px solid var(--accent-fill); background: var(--sunk); border-radius: 0 10px 10px 0; color: var(--ink); }
  blockquote .q { display: block; margin-bottom: 4px; font-size: 12px; color: var(--ink-3); }
  .dials { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 14px 24px; }
  .dial { display: grid; gap: 6px; }
  .seg { display: inline-grid; grid-template-columns: repeat(3, 1fr); padding: 2px; border-radius: 9px; background: var(--sunk); }
  .seg button { height: 28px; border-radius: 7px; font-size: 13px; color: var(--ink-2); }
  .seg [aria-checked="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  .pair { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 18px 24px; }
  .areas { display: grid; gap: 8px; max-width: 720px; }
  .area { display: grid; grid-template-columns: 180px 1fr auto; gap: 8px; align-items: center; }
  .remove, .add { height: 32px; padding: 0 10px; border-radius: 8px; font-size: 13px; color: var(--ink-3); }
  .remove:hover, .add:hover { background: var(--hover); color: var(--ink); }
  .add { justify-self: start; color: var(--accent); }
  .note { margin-top: 26px; font-size: 12.5px; color: var(--ink-3); }
  .saved { color: var(--sage); }
  button:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 2px; }
  @media (max-width: 560px) { .area { grid-template-columns: 1fr auto; } .area .name { grid-column: 1 / -1; } }
</style>
