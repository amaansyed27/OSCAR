<!--
  One waterfall, edited in place inside the model picker: its name, then the models in the
  order they're tried. Each step can pin its own thinking level; unpinned steps follow the
  waterfall's Off/Auto/Deep.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { price } from "../lib/models";
  import type { Fallback, Waterfall } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { id, done }: { id: string | null; done: (selection?: string) => void } = $props();

  const MAX = 8;
  const existing = app.settings?.waterfall_profiles.find((p) => p.id === id);
  let name = $state(existing?.name ?? "");
  let steps = $state<Fallback[]>(existing ? existing.models.map((m) => ({ ...m })) : []);
  let adding = $state(!existing);
  let query = $state("");
  let error = $state("");
  let confirmDelete = $state(false);

  const usable = $derived(app.models.filter((m) => m.enabled && (m.kind ?? "chat") === "chat"));
  const byId = (mid: string) => app.models.find((m) => m.id === mid);
  const candidates = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const taken = new Set(steps.map((s) => s.model));
    return usable
      .filter((m) => !taken.has(m.id) && (!q || `${m.name} ${m.model} ${m.provider}`.toLowerCase().includes(q)))
      .sort((a, b) => Number(b.verified) - Number(a.verified) || Number(price(b).free) - Number(price(a).free) || a.name.localeCompare(b.name))
      .slice(0, 30);
  });

  function add(mid: string) {
    if (steps.length >= MAX) return;
    steps = [...steps, { model: mid, enabled: true }];
    query = "";
    if (steps.length >= MAX) adding = false;
  }
  function move(i: number, by: number) {
    const j = i + by;
    if (j < 0 || j >= steps.length) return;
    const next = [...steps];
    const [a, b] = [next[i]!, next[j]!];
    next[i] = b;
    next[j] = a;
    steps = next;
  }
  /** Cycles a step through "follow the waterfall" and the model's own levels. */
  function cycleLevel(i: number) {
    const step = steps[i];
    const levels = step ? (byId(step.model)?.reasoning ?? []) : [];
    if (!step || !levels.length) return;
    const order = [undefined, ...levels];
    const now = order.indexOf(step.reasoning);
    steps[i] = { ...step, reasoning: order[(now + 1) % order.length] };
  }
  function slug(text: string) {
    const base = text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40) || "waterfall";
    const taken = new Set(app.settings?.waterfall_profiles.map((p) => p.id));
    let out = base;
    for (let n = 2; taken.has(out); n++) out = `${base}-${n}`;
    return out;
  }
  async function save() {
    error = "";
    if (!name.trim()) return void (error = "Give it a name.");
    if (!steps.length) return void (error = "Add at least one model.");
    const all = app.settings?.waterfall_profiles ?? [];
    const own: Waterfall = { id: id ?? slug(name), name: name.trim(), models: steps };
    if (!id && all.length >= 12) return void (error = "You can keep twelve waterfalls.");
    try {
      await app.choose({ waterfall_profiles: id ? all.map((p) => (p.id === id ? own : p)) : [...all, own] });
      done(`waterfall:${own.id}`);
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function remove() {
    if (!id) return done();
    if (!confirmDelete) return void (confirmDelete = true);
    const patch: Record<string, unknown> = { waterfall_profiles: (app.settings?.waterfall_profiles ?? []).filter((p) => p.id !== id) };
    if (app.settings?.model === `waterfall:${id}`) patch.model = "auto:free";
    await app.choose(patch);
    done();
  }
</script>

<div class="top">
  <button class="back" aria-label="Back" onclick={() => done()}><Icon name="left" size={16} /></button>
  <!-- svelte-ignore a11y_autofocus -->
  <input class="title" bind:value={name} placeholder="Name this waterfall" aria-label="Waterfall name" maxlength="40" autofocus={!existing} />
</div>
<div class="list scroll">
  <h5>Tried in this order <span class="note">{steps.length} of {MAX}</span></h5>
  {#each steps as s, i (s.model)}
    {@const m = byId(s.model)}
    <div class="step" class:gone={!m || !m.enabled}>
      <span class="n mono">{i + 1}</span>
      <span class="name">{m?.name ?? s.model}{#if !m || !m.enabled}<em> unavailable</em>{/if}</span>
      {#if m?.reasoning.length}
        <button class="lvl" class:own={!!s.reasoning} title="Thinking for this step. “waterfall” follows Off/Auto/Deep." onclick={() => cycleLevel(i)}>{s.reasoning ?? "waterfall"}</button>
      {/if}
      <span class="acts">
        <button aria-label="Move up" disabled={i === 0} onclick={() => move(i, -1)}><Icon name="up" size={14} /></button>
        <button aria-label="Move down" disabled={i === steps.length - 1} onclick={() => move(i, 1)}><Icon name="down" size={14} /></button>
        <button aria-label="Remove {m?.name ?? s.model}" onclick={() => (steps = steps.filter((x) => x.model !== s.model))}><Icon name="x" size={14} /></button>
      </span>
    </div>
  {/each}
  {#if !steps.length}<p class="none">Add the models to try, best first. If one fails or runs out, the next answers.</p>{/if}

  {#if adding}
    <!-- svelte-ignore a11y_autofocus -->
    <input class="find" bind:value={query} placeholder="Find a model to add" aria-label="Find a model to add" autofocus={!!existing} />
    {#each candidates as m (m.id)}
      {@const cost = price(m)}
      <button class="row" onclick={() => add(m.id)}>
        <span class="name">{m.name}</span>
        <span class="aside"><span class:free={cost.free} class:paid={!cost.free && cost.known}>{cost.text}</span><Icon name="plus" size={14} /></span>
      </button>
    {/each}
  {:else if steps.length < MAX}
    <button class="more" onclick={() => (adding = true)}><Icon name="plus" size={14} />Add a model</button>
  {/if}
</div>
<div class="foot">
  {#if error}<span class="err">{error}</span>{/if}
  {#if id}<button class="del" class:arm={confirmDelete} onclick={remove}>{confirmDelete ? "Delete it?" : "Delete"}</button>{/if}
  <span class="push"></span>
  <button class="btn" onclick={() => done()}>Cancel</button>
  <button class="btn primary" onclick={save}>{id ? "Save" : "Create"}</button>
</div>

<style>
  .top { display: flex; align-items: center; gap: 6px; padding: 8px 12px 8px 6px; border-bottom: 1px solid var(--rule); }
  .back { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 7px; color: var(--ink-2); }
  .back:hover { background: var(--hover); color: var(--ink); }
  .title { flex: 1; min-width: 0; border: 0; outline: none; background: none; font-size: 15px; color: var(--ink); }
  .list { padding: 4px 6px 8px; overflow-y: auto; min-height: 0; flex: 1; }
  h5 { display: flex; justify-content: space-between; margin: 10px 10px 4px; font-weight: 400; font-size: 12px; color: var(--ink-3); }
  .note { font-size: 11.5px; }
  .step { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 4px 0 10px; border-radius: 9px; }
  .step:hover { background: var(--hover); }
  .n { width: 14px; font-size: 11.5px; color: var(--ink-3); }
  .step .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; }
  .gone .name { color: var(--ink-3); }
  em { font-style: normal; font-size: 12px; color: var(--warn); }
  .lvl { height: 22px; padding: 0 7px; border-radius: 6px; font-size: 11.5px; color: var(--ink-3); background: var(--sunk); }
  .lvl.own { color: var(--accent); }
  .acts { display: inline-flex; opacity: .35; transition: opacity var(--fast) var(--ease); }
  .step:hover .acts, .acts:focus-within { opacity: 1; }
  .acts button { display: grid; place-items: center; width: 24px; height: 24px; border-radius: 6px; color: var(--ink-2); }
  .acts button:hover:not(:disabled) { background: var(--sunk); color: var(--ink); }
  .acts button:disabled { opacity: .3; }
  .find { display: block; width: calc(100% - 12px); height: 32px; margin: 10px 6px 4px; padding: 0 10px; border: 0; border-radius: 8px; outline: none; background: var(--sunk); color: var(--ink); font-size: 13.5px; }
  .row { position: relative; display: block; width: 100%; padding: 7px 10px; border-radius: 9px; text-align: left; }
  .row:hover { background: var(--hover); }
  .row .name { font-size: 14px; }
  .aside { position: absolute; right: 10px; top: 50%; transform: translateY(-50%); display: inline-flex; gap: 8px; align-items: center; font-size: 12px; color: var(--ink-3); }
  .free { color: var(--sage); }
  .paid { color: var(--warn); }
  .more { display: inline-flex; gap: 6px; align-items: center; margin: 8px 10px 2px; font-size: 13px; color: var(--accent); }
  .none { margin: 6px 10px; color: var(--ink-3); font-size: 13px; }
  .foot { display: flex; align-items: center; gap: 6px; padding: 8px 10px; border-top: 1px solid var(--rule); }
  .push { flex: 1; }
  .err { font-size: 12px; color: var(--accent); }
  .del { font-size: 13px; color: var(--ink-3); padding: 0 6px; height: 30px; border-radius: 7px; }
  .del:hover, .del.arm { color: var(--accent); }
  .btn { height: 30px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--rule-2); font-size: 13px; color: var(--ink-2); }
  .btn:hover { background: var(--hover); color: var(--ink); }
  .btn.primary { background: var(--ink); color: var(--paper); border-color: transparent; }
</style>
