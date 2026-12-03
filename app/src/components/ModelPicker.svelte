<!--
  Choosing what answers. First the waterfalls (built in and the owner's own) and how hard
  they think; below them, a model chosen by hand: provider first, then the model, with that
  model's own thinking levels.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { AUTO, checkedOn, compact, count, price, privacy, quota, shortName } from "../lib/models";
  import type { CatalogModel } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { close }: { close: () => void } = $props();
  /** "" is the first screen; "providers" lists them; anything else is a provider's id. */
  let view = $state("");
  let query = $state("");
  let freeOnly = $state(true);
  let search = $state<HTMLInputElement>();
  $effect(() => {
    if (view) search?.focus();
  });

  /** Opens up from the composer when it fits, else toward the side with more room, never taller
   * than the space there, so the top bar (Back, search) always shows and the list scrolls. */
  let box = $state<HTMLDivElement>();
  let up = $state(true);
  let room = $state(520);
  function fit() {
    const anchor = box?.parentElement;
    if (!anchor) return;
    const at = anchor.getBoundingClientRect();
    let top = 0;
    let bottom = window.innerHeight;
    for (let el = anchor.parentElement; el; el = el.parentElement) {
      if (getComputedStyle(el).overflowY === "visible") continue;
      const r = el.getBoundingClientRect();
      top = Math.max(top, r.top);
      bottom = Math.min(bottom, r.bottom);
    }
    const above = at.top - top - 20;
    const below = bottom - at.bottom - 20;
    up = above >= 360 || above >= below;
    room = Math.max(160, Math.min(520, up ? above : below));
  }
  $effect(() => {
    fit();
    window.addEventListener("resize", fit);
    return () => window.removeEventListener("resize", fit);
  });

  const selected = $derived(app.settings?.model ?? "");
  const profiles = $derived(app.settings?.waterfall_profiles ?? []);
  const usable = $derived(app.models.filter((m) => m.enabled));
  const chosenModel = $derived(usable.find((m) => m.id === selected));
  /** Off, Auto and Deep are a waterfall's own (built in or the owner's). */
  const waterfall = $derived(selected.startsWith("auto:") || selected.startsWith("waterfall:"));
  const providers = $derived.by(() => {
    const ids = [...new Set(usable.map((m) => m.provider))];
    return ids.map((id) => ({ id, provider: app.providers.find((p) => p.id === id), count: usable.filter((m) => m.provider === id).length }));
  });
  const shelf = $derived(view && view !== "providers" ? providers.find((p) => p.id === view) : undefined);
  const listed = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const pool = q ? usable.filter((m) => `${m.name} ${m.model} ${m.provider}`.toLowerCase().includes(q)) : shelf ? usable.filter((m) => m.provider === shelf.id) : [];
    return pool.filter((m) => !freeOnly || price(m).free).sort((a, b) => Number(b.verified) - Number(a.verified) || a.name.localeCompare(b.name));
  });
  const paidHidden = $derived(freeOnly && shelf && !query ? usable.filter((m) => m.provider === shelf.id && !price(m).free).length : 0);

  const thinking = [
    { id: "off", label: "Off" },
    { id: "auto", label: "Auto" },
    { id: "deep", label: "Deep" },
  ] as const;

  /** A level the model offers: the current one if it fits, else a middle one. */
  function levelFor(m: CatalogModel) {
    const now = app.settings?.reasoning ?? "auto";
    if (!m.reasoning.length || m.reasoning.includes(now)) return now;
    return ["medium", "default", "low"].find((l) => m.reasoning.includes(l)) ?? m.reasoning[0];
  }
  async function choose(id: string) {
    const m = usable.find((x) => x.id === id);
    await app.choose(m ? { model: id, reasoning: levelFor(m) } : { model: id });
    close();
  }
  /** Waterfalls are made and edited on their own Settings page. */
  function editWaterfall(id: string) {
    app.waterfallFocus = id;
    app.settingsSection = "waterfalls";
    app.page = "settings";
    close();
  }
  function back() {
    query = "";
    view = view === "providers" ? "" : view ? "providers" : "";
  }
  function keys(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      if (view) back();
      else close();
    }
    if (e.key === "Enter" && query && listed[0]) void choose(listed[0].id);
  }
</script>

<button class="scrim" aria-label="Close model list" onclick={close}></button>
<div class="picker" class:down={!up} style:max-height="{room}px" bind:this={box} role="dialog" aria-label="Choose what answers" tabindex="-1" onkeydown={keys}>
  {#if !view}
    <div class="list">
      <h5>Waterfalls</h5>
      {#each AUTO as a}
        <button class="row" class:on={selected === a.id} title={a.hint} onclick={() => choose(a.id)}>
          <span class="name">{a.name}</span>
          {#if selected === a.id}<span class="tick"><Icon name="check" size={16} /></span>{/if}
        </button>
      {/each}
      {#each profiles as p (p.id)}
        {@const on = selected === `waterfall:${p.id}`}
        <div class="own">
          <button class="row" class:on onclick={() => choose(`waterfall:${p.id}`)}>
            <span class="name">{p.name}</span>
            <span class="aside">{count(p.models.filter((m) => m.enabled).length, "model")}</span>
            {#if on}<span class="tick"><Icon name="check" size={16} /></span>{/if}
          </button>
          <button class="edit" aria-label="Edit {p.name}" title="Edit" onclick={() => editWaterfall(p.id)}><Icon name="edit" size={14} /></button>
        </div>
      {/each}
      {#if profiles.length < 12}
        <button class="more" onclick={() => editWaterfall("")}><Icon name="plus" size={14} />New waterfall</button>
      {/if}
      {#if waterfall}
        <h5>Thinking</h5>
        <div class="seg" role="radiogroup" aria-label="How hard waterfalls think">
          {#each thinking as t}
            <button role="radio" aria-checked={app.settings?.waterfall_thinking === t.id} class:on={app.settings?.waterfall_thinking === t.id} onclick={() => app.choose({ waterfall_thinking: t.id })}>{t.label}</button>
          {/each}
        </div>
      {/if}
      <hr />
      <button class="row next" class:on={!!chosenModel} onclick={() => (view = chosenModel ? chosenModel.provider : "providers")}>
        <span class="name">{chosenModel ? shortName(chosenModel.id, app.models) : "Choose a model"}</span>
        <span class="aside">{chosenModel ? (app.providers.find((p) => p.id === chosenModel.provider)?.name ?? chosenModel.provider) : count(providers.length, "provider")}<Icon name="right" size={14} /></span>
      </button>
      {#if chosenModel}
        {#if chosenModel.reasoning.length}
          <div class="seg" role="radiogroup" aria-label="How hard {chosenModel.name} thinks">
            {#each chosenModel.reasoning as level}
              <button role="radio" aria-checked={app.settings?.reasoning === level} class:on={app.settings?.reasoning === level} onclick={() => app.choose({ reasoning: level })}>{level === "xhigh" ? "X-high" : level}</button>
            {/each}
          </div>
        {:else}
          <p class="flat">No thinking levels</p>
        {/if}
      {/if}
    </div>
  {:else}
    <div class="top">
      <button class="back" aria-label="Back" onclick={back}><Icon name="left" size={16} /></button>
      <input bind:this={search} bind:value={query} placeholder={shelf ? `Find in ${shelf.provider?.name ?? shelf.id}` : "Find a model"} aria-label="Find a model" />
      <label class="switch" title="Show only models that cost nothing on your keys">
        <input type="checkbox" bind:checked={freeOnly} /><span>Free only</span>
      </label>
    </div>
    <div class="list scroll">
      {#if view === "providers" && !query}
        {#each providers as p (p.id)}
          {@const policy = privacy(p.provider)}
          <button class="row next" onclick={() => (view = p.id)}>
            <span class="name">{p.provider?.name ?? p.id}</span>
            <span class="sub"><span class="policy" class:trains={policy.trains} title={policy.text}>{policy.trains ? "May train on prompts" : "Doesn't train on prompts"}</span></span>
            <span class="aside">{p.count}<Icon name="right" size={14} /></span>
          </button>
        {/each}
      {:else}
        {#if shelf && !query}
          {@const policy = privacy(shelf.provider)}
          <h5>{shelf.provider?.name ?? shelf.id} <span class="policy" class:trains={policy.trains} title={policy.text}>{policy.trains ? "May train on prompts" : "Doesn't train on prompts"}</span></h5>
        {/if}
        {#each listed as m (m.id)}
          {@const cost = price(m)}
          {@const left = quota(m)}
          {@const checked = checkedOn(m)}
          <button class="row" class:on={selected === m.id} onclick={() => choose(m.id)}>
            <span class="name">{m.name}</span>
            <span class="sub">
              <span class:free={cost.free} class:paid={!cost.free && cost.known}>{cost.text}</span>
              {#if m.verified}<span class="ok" title={checked ? `Answered a live check on ${checked}` : "Answered a live check"}><Icon name="check" size={12} />Checked</span>
              {:else}<span class="exp" title="Not yet confirmed by a live check. It may fail.">Experimental</span>{/if}
              {#if m.context}<span>{compact(m.context)}</span>{/if}
              {#if m.vision}<span>sees images</span>{/if}
              {#if m.reasoning.length}<span>thinks</span>{/if}
            </span>
            {#if left}
              <span class="quota" title={left.text}><span class="meter"><i style:width="{left.share * 100}%" class:low={left.share < 0.15}></i></span>{left.text}</span>
            {/if}
            {#if selected === m.id}<span class="tick"><Icon name="check" size={16} /></span>{/if}
          </button>
        {/each}
        {#if !listed.length}
          <p class="none">{query ? `No model matches “${query}”.` : "No free models here."}</p>
        {/if}
        {#if paidHidden}
          <button class="more" onclick={() => (freeOnly = false)}>Show {paidHidden} paid {paidHidden === 1 ? "model" : "models"}</button>
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 30; cursor: default; }
  .picker { position: absolute; z-index: 31; bottom: calc(100% + 8px); right: 0; width: min(380px, calc(100vw - 32px)); max-height: min(520px, 70vh); display: flex; flex-direction: column; border-radius: 14px; background: var(--raised); box-shadow: var(--shadow-pop); animation: pop var(--fast) var(--ease); }
  .picker.down { bottom: auto; top: calc(100% + 8px); animation-name: drop; }
  .top { flex-shrink: 0; }
  .list { min-height: 0; }
  .top { display: flex; align-items: center; gap: 6px; padding: 8px 12px 8px 6px; border-bottom: 1px solid var(--rule); color: var(--ink-3); }
  .back { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 7px; color: var(--ink-2); }
  .back:hover { background: var(--hover); color: var(--ink); }
  .top input:not([type]) { flex: 1; border: 0; background: none; outline: none; color: var(--ink); font-size: 14px; min-width: 0; }
  .switch { display: inline-flex; gap: 6px; align-items: center; font-size: 12.5px; color: var(--ink-2); cursor: pointer; white-space: nowrap; }
  .switch input { accent-color: var(--sage); margin: 0; }
  .list { padding: 4px 6px 8px; overflow-y: auto; }
  h5 { display: flex; justify-content: space-between; align-items: baseline; gap: 12px; margin: 10px 10px 4px; font-weight: 400; font-size: 12px; color: var(--ink-3); letter-spacing: .02em; }
  .policy { font-size: 11.5px; color: var(--sage); }
  .policy.trains { color: var(--warn); }
  .row { position: relative; display: grid; gap: 1px; width: 100%; padding: 7px 34px 7px 10px; border-radius: 9px; text-align: left; }
  .row:hover { background: var(--hover); }
  .row.on { background: var(--sunk); }
  .row.next { padding-right: 10px; }
  .name { font-size: 14px; line-height: 20px; color: var(--ink); }
  .aside { position: absolute; right: 10px; top: 50%; transform: translateY(-50%); display: inline-flex; align-items: center; gap: 4px; font-size: 12px; color: var(--ink-3); }
  .row:not(.next) .aside { right: 34px; }
  .sub { display: flex; flex-wrap: wrap; gap: 2px 10px; font-size: 12px; color: var(--ink-3); }
  .free { color: var(--sage); }
  .paid { color: var(--warn); }
  .ok { display: inline-flex; align-items: center; gap: 3px; color: var(--sage); }
  .exp { color: var(--ink-3); border: 1px dashed var(--rule-2); border-radius: 4px; padding: 0 5px; line-height: 1.5; }
  .quota { display: flex; align-items: center; gap: 8px; margin-top: 3px; font-size: 11.5px; color: var(--ink-3); }
  .meter { width: 48px; height: 3px; border-radius: 2px; background: var(--rule); overflow: hidden; }
  .meter i { display: block; height: 100%; background: var(--sage); }
  .meter i.low { background: var(--accent-fill); }
  /* On the name's line, so it lines up on two- and three-line model rows too. */
  .tick { position: absolute; right: 10px; top: 7px; height: 20px; display: grid; place-items: center; color: var(--accent); }
  .seg { display: flex; gap: 2px; margin: 2px 6px 4px; padding: 2px; border-radius: 9px; background: var(--sunk); }
  .seg button { flex: 1; height: 28px; border-radius: 7px; font-size: 13px; color: var(--ink-2); text-transform: capitalize; }
  .seg button:hover { color: var(--ink); }
  .seg button.on { background: var(--raised); color: var(--ink); box-shadow: 0 1px 2px rgb(0 0 0 / .12); }
  hr { border: 0; border-top: 1px solid var(--rule); margin: 8px 4px 4px; }
  .flat { margin: 2px 10px 4px; font-size: 12.5px; color: var(--ink-3); }
  .none { margin: 18px 12px; color: var(--ink-3); font-size: 13.5px; }
  .more { display: inline-flex; align-items: center; gap: 6px; margin: 6px 10px 4px; font-size: 13px; color: var(--accent); }
  .own { position: relative; }
  .own .row:not(.on) .aside, .own .row.on .aside { right: 64px; }
  .edit { position: absolute; right: 34px; top: 50%; transform: translateY(-50%); display: grid; place-items: center; width: 24px; height: 24px; border-radius: 6px; color: var(--ink-3); opacity: 0; transition: opacity var(--fast) var(--ease); }
  .own:hover .edit, .edit:focus-visible { opacity: 1; }
  .edit:hover { background: var(--sunk); color: var(--ink); }
  @keyframes pop { from { opacity: 0; transform: translateY(4px); } }
  @keyframes drop { from { opacity: 0; transform: translateY(-4px); } }
  @media (prefers-reduced-motion: reduce) { .picker { animation: none; } }
</style>
