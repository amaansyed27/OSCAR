<!--
  One of the owner's waterfalls, on the Waterfalls page: its name, then the models in the order
  they're tried, drawn as ledges the answer falls down. Each step can pin its own thinking
  level; unpinned steps follow the waterfall's Off/Auto/Deep.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { price } from "../../lib/models";
  import type { Fallback, Waterfall } from "../../lib/types";
  import Icon from "../Icon.svelte";

  let { id, saved, removed }: { id: string | null; saved: (id: string) => void; removed: () => void } = $props();

  const MAX = 8;
  const existing = app.settings?.waterfall_profiles.find((p) => p.id === id);
  let name = $state(existing?.name ?? "");
  let steps = $state<Fallback[]>(existing ? existing.models.map((m) => ({ ...m })) : []);
  let adding = $state(!existing);
  let dirty = $state(false);
  const using = $derived(!!id && app.settings?.model === `waterfall:${id}`);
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
    dirty = true;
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
    dirty = true;
  }
  /** Cycles a step through "follow the waterfall" and the model's own levels. */
  function cycleLevel(i: number) {
    const step = steps[i];
    const levels = step ? (byId(step.model)?.reasoning ?? []) : [];
    if (!step || !levels.length) return;
    const order = [undefined, ...levels];
    const now = order.indexOf(step.reasoning);
    steps[i] = { ...step, reasoning: order[(now + 1) % order.length] };
    dirty = true;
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
      dirty = false;
      saved(own.id);
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function remove() {
    if (!id) return removed();
    if (!confirmDelete) return void (confirmDelete = true);
    const patch: Record<string, unknown> = { waterfall_profiles: (app.settings?.waterfall_profiles ?? []).filter((p) => p.id !== id) };
    if (app.settings?.model === `waterfall:${id}`) patch.model = "auto:free";
    await app.choose(patch);
    removed();
  }
</script>

<div class="ed">
  <div class="name-row">
    <!-- svelte-ignore a11y_autofocus -->
    <input class="title" bind:value={name} oninput={() => (dirty = true)} placeholder="Name this waterfall" aria-label="Waterfall name" maxlength="40" autofocus={!existing} />
    {#if id}
      {#if using}<span class="using">Answering now</span>
      {:else}<button class="btn" onclick={() => app.choose({ model: `waterfall:${id}` })}>Use this</button>{/if}
    {/if}
  </div>

  <ol class="falls" aria-label="Tried in this order">
    {#each steps as s, i (s.model)}
      {@const m = byId(s.model)}
      {@const cost = m ? price(m) : null}
      <li class="step" class:gone={!m || !m.enabled} style:--d={Math.min(i, 3)}>
        <span class="n mono">{i + 1}</span>
        <span class="name">{m?.name ?? s.model}{#if !m || !m.enabled}<em> unavailable</em>{/if}</span>
        {#if cost}<span class="cost" class:free={cost.free} class:paid={!cost.free && cost.known}>{cost.text}</span>{/if}
        {#if m?.reasoning.length}
          <button class="lvl" class:own={!!s.reasoning} title="Thinking for this step. “waterfall” follows Off/Auto/Deep." onclick={() => cycleLevel(i)}>{s.reasoning ?? "waterfall"}</button>
        {/if}
        <span class="acts">
          <button aria-label="Move up" disabled={i === 0} onclick={() => move(i, -1)}><Icon name="up" size={14} /></button>
          <button aria-label="Move down" disabled={i === steps.length - 1} onclick={() => move(i, 1)}><Icon name="down" size={14} /></button>
          <button aria-label="Remove {m?.name ?? s.model}" onclick={() => ((steps = steps.filter((x) => x.model !== s.model)), (dirty = true))}><Icon name="x" size={14} /></button>
        </span>
      </li>
    {/each}
  </ol>
  {#if !steps.length}<p class="none">Add the models to try, best first.</p>{/if}

  {#if adding}
    <div class="adder">
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field" bind:value={query} placeholder="Find a model to add · {steps.length} of {MAX}" aria-label="Find a model to add" autofocus={!!existing} />
      <div class="cands scroll">
        {#each candidates as m (m.id)}
          {@const cost = price(m)}
          <button class="cand" onclick={() => add(m.id)}>
            <span class="name">{m.name}</span>
            <span class="cost" class:free={cost.free} class:paid={!cost.free && cost.known}>{cost.text}</span>
            <Icon name="plus" size={14} />
          </button>
        {/each}
        {#if !candidates.length}<p class="none">No model matches.</p>{/if}
      </div>
      {#if steps.length}<button class="link" onclick={() => (adding = false)}>Done adding</button>{/if}
    </div>
  {:else if steps.length < MAX}
    <button class="link" onclick={() => (adding = true)}><Icon name="plus" size={14} />Add a model</button>
  {/if}

  <div class="foot">
    {#if error}<span class="err">{error}</span>{/if}
    {#if id}<button class="del" class:arm={confirmDelete} onclick={remove}>{confirmDelete ? "Delete it?" : "Delete"}</button>{/if}
    <span class="push"></span>
    {#if !id}<button class="btn" onclick={removed}>Cancel</button>{/if}
    <button class="btn primary" disabled={!!id && !dirty} onclick={save}>{id ? (dirty ? "Save" : "Saved") : "Create"}</button>
  </div>
</div>

<style>
  .ed { display: grid; gap: 14px; }
  .name-row { display: flex; align-items: center; gap: 12px; }
  .title { flex: 1; min-width: 0; border: 0; border-bottom: 1px solid var(--rule-2); outline: none; background: none; padding: 4px 0 8px; font-size: 20px; font-weight: 300; color: var(--ink); }
  .title:focus { border-color: var(--accent-fill); }
  .using { font-size: 12.5px; color: var(--sage); }
  .falls { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
  /* Each ledge sits a little further right, like water stepping down. */
  .step { position: relative; display: flex; align-items: center; gap: 10px; height: 42px; padding: 0 6px 0 12px; margin-left: calc(var(--d) * 22px); border-radius: 10px; background: var(--raised); border: 1px solid var(--rule); }
  .step + .step::before { content: ""; position: absolute; left: -12px; top: -8px; width: 12px; height: 28px; border-left: 1.5px solid var(--rule-2); border-bottom: 1.5px solid var(--rule-2); border-bottom-left-radius: 8px; }
  .n { width: 14px; font-size: 11.5px; color: var(--ink-3); }
  .step .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; }
  .gone .name { color: var(--ink-3); }
  em { font-style: normal; font-size: 12px; color: var(--warn); }
  .cost { font-size: 12px; color: var(--ink-3); white-space: nowrap; }
  .free { color: var(--sage); }
  .paid { color: var(--warn); }
  .lvl { height: 24px; padding: 0 8px; border-radius: 6px; font-size: 11.5px; color: var(--ink-3); background: var(--sunk); }
  .lvl.own { color: var(--accent); }
  .acts { display: inline-flex; opacity: .4; transition: opacity var(--fast) var(--ease); }
  .step:hover .acts, .acts:focus-within { opacity: 1; }
  .acts button { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 6px; color: var(--ink-2); }
  .acts button:hover:not(:disabled) { background: var(--sunk); color: var(--ink); }
  .acts button:disabled { opacity: .3; }
  .adder { display: grid; gap: 6px; }
  .cands { max-height: 220px; overflow-y: auto; border-top: 1px solid var(--rule); }
  .cand { display: flex; align-items: center; gap: 10px; width: 100%; height: 36px; padding: 0 8px; border-radius: 8px; text-align: left; color: var(--ink-3); }
  .cand:hover { background: var(--hover); color: var(--ink); }
  .cand .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; color: var(--ink); }
  .link { justify-self: start; display: inline-flex; gap: 6px; align-items: center; font-size: 13px; color: var(--accent); }
  .none { margin: 0; color: var(--ink-3); font-size: 13.5px; }
  .foot { display: flex; align-items: center; gap: 8px; padding-top: 12px; border-top: 1px solid var(--rule); }
  .push { flex: 1; }
  .err { font-size: 12.5px; color: var(--accent); }
  .del { font-size: 13px; color: var(--ink-3); padding: 0 8px; height: 32px; border-radius: 8px; }
  .del:hover, .del.arm { color: var(--accent); }
  @media (prefers-reduced-motion: reduce) { .acts { transition: none; } }
</style>
