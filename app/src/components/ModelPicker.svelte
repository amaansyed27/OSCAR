<!--
  Choosing a model. Every row says what it costs here, whether it answered a live check,
  and what the provider does with prompts. Rows are grouped in shelves by provider.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { AUTO, checkedOn, compact, price, privacy, quota } from "../lib/models";
  import Icon from "./Icon.svelte";

  let { close }: { close: () => void } = $props();
  let query = $state("");
  let freeOnly = $state(true);
  let search: HTMLInputElement;
  $effect(() => search?.focus());

  const shelves = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const shown = app.models.filter((m) => m.enabled && (!freeOnly || price(m).free) && (!q || `${m.name} ${m.model} ${m.provider}`.toLowerCase().includes(q)));
    const byProvider = new Map<string, typeof shown>();
    for (const m of shown) byProvider.set(m.provider, [...(byProvider.get(m.provider) ?? []), m]);
    return [...byProvider].map(([id, models]) => ({
      id,
      provider: app.providers.find((p) => p.id === id),
      models: models.sort((a, b) => Number(b.verified) - Number(a.verified) || a.name.localeCompare(b.name)),
    }));
  });
  const hidden = $derived(app.models.filter((m) => m.enabled && !price(m).free).length);
  async function choose(id: string) {
    const m = app.models.find((x) => x.id === id);
    const reasoning = m?.reasoning.length ? (m.reasoning.includes(app.settings!.reasoning) ? app.settings!.reasoning : m.reasoning[0]) : app.settings!.reasoning;
    await app.choose({ model: id, reasoning });
    close();
  }
  function keys(e: KeyboardEvent) {
    if (e.key === "Escape") close();
    if (e.key === "Enter" && query) {
      const first = shelves[0]?.models[0];
      if (first) void choose(first.id);
    }
  }
</script>

<button class="scrim" aria-label="Close model list" onclick={close}></button>
<div class="picker" role="dialog" aria-label="Choose a model" tabindex="-1" onkeydown={keys}>
  <div class="top">
    <Icon name="search" size={16} />
    <input bind:this={search} bind:value={query} placeholder="Find a model" aria-label="Find a model" />
    <label class="switch" title="Show only models that cost nothing on your keys">
      <input type="checkbox" bind:checked={freeOnly} /><span>Free only</span>
    </label>
  </div>
  <div class="list scroll">
    {#if !query}
      <div class="shelf">
        <h5>Automatic</h5>
        {#each AUTO as a}
          <button class="row" class:on={app.settings?.model === a.id} onclick={() => choose(a.id)}>
            <span class="name">{a.name}</span>
            <span class="sub">{a.hint}</span>
            {#if app.settings?.model === a.id}<span class="tick"><Icon name="check" size={16} /></span>{/if}
          </button>
        {/each}
      </div>
    {/if}
    {#each shelves as shelf (shelf.id)}
      {@const p = privacy(shelf.provider)}
      <div class="shelf">
        <h5>
          {shelf.provider?.name ?? shelf.id}
          <span class="policy" class:trains={p.trains} title={p.text}>{p.trains ? "May train on prompts" : "Doesn't train on prompts"}</span>
        </h5>
        {#each shelf.models as m (m.id)}
          {@const cost = price(m)}
          {@const left = quota(m)}
          {@const checked = checkedOn(m)}
          <button class="row" class:on={app.settings?.model === m.id} onclick={() => choose(m.id)}>
            <span class="name">{m.name}</span>
            <span class="sub">
              <span class:free={cost.free} class:paid={!cost.free && cost.known}>{cost.text}</span>
              {#if m.verified}<span class="ok" title={checked ? `Answered a live check on ${checked}` : "Answered a live check"}><Icon name="check" size={12} />Checked</span>
              {:else}<span class="exp" title="Not yet confirmed by a live check. It may fail.">Experimental</span>{/if}
              {#if m.context}<span>{compact(m.context)} context</span>{/if}
              {#if m.vision}<span>sees images</span>{/if}
            </span>
            {#if left}
              <span class="quota" title={left.text}><span class="meter"><i style:width="{left.share * 100}%" class:low={left.share < 0.15}></i></span>{left.text}</span>
            {/if}
            {#if app.settings?.model === m.id}<span class="tick"><Icon name="check" size={16} /></span>{/if}
          </button>
        {/each}
      </div>
    {/each}
    {#if !shelves.length}
      <p class="none">{query ? `No model matches “${query}”.` : "No models yet. Add a provider key in Settings."}</p>
    {/if}
    {#if freeOnly && hidden}
      <button class="more" onclick={() => (freeOnly = false)}>Show {hidden} paid {hidden === 1 ? "model" : "models"}</button>
    {/if}
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 30; cursor: default; }
  .picker { position: absolute; z-index: 31; bottom: calc(100% + 8px); right: 0; width: min(440px, calc(100vw - 32px)); max-height: min(560px, 70vh); display: flex; flex-direction: column; border-radius: 14px; background: var(--raised); box-shadow: var(--shadow-pop); animation: pop var(--fast) var(--ease); }
  .top { display: flex; align-items: center; gap: 8px; padding: 10px 12px; border-bottom: 1px solid var(--rule); color: var(--ink-3); }
  .top input:not([type]) { flex: 1; border: 0; background: none; outline: none; color: var(--ink); font-size: 14.5px; min-width: 0; }
  .switch { display: inline-flex; gap: 6px; align-items: center; font-size: 12.5px; color: var(--ink-2); cursor: pointer; white-space: nowrap; }
  .switch input { accent-color: var(--sage); margin: 0; }
  .list { padding: 4px 6px 8px; }
  .shelf { padding-top: 6px; }
  h5 { display: flex; justify-content: space-between; gap: 12px; margin: 6px 10px 4px; font-weight: 400; font-size: 12px; color: var(--ink-3); letter-spacing: .02em; }
  .policy { font-size: 11.5px; color: var(--sage); }
  .policy.trains { color: var(--warn); }
  .row { position: relative; display: grid; gap: 1px; width: 100%; padding: 8px 34px 8px 10px; border-radius: 9px; text-align: left; }
  .row:hover { background: var(--hover); }
  .row.on { background: var(--sunk); }
  .name { font-size: 14.5px; color: var(--ink); }
  .sub { display: flex; flex-wrap: wrap; gap: 2px 10px; font-size: 12px; color: var(--ink-3); }
  .free { color: var(--sage); }
  .paid { color: var(--warn); }
  .ok { display: inline-flex; align-items: center; gap: 3px; color: var(--sage); }
  .exp { color: var(--ink-3); border: 1px dashed var(--rule-2); border-radius: 4px; padding: 0 5px; line-height: 1.5; }
  .quota { display: flex; align-items: center; gap: 8px; margin-top: 3px; font-size: 11.5px; color: var(--ink-3); }
  .meter { width: 48px; height: 3px; border-radius: 2px; background: var(--rule); overflow: hidden; }
  .meter i { display: block; height: 100%; background: var(--sage); }
  .meter i.low { background: var(--accent-fill); }
  .tick { position: absolute; right: 10px; top: 10px; color: var(--accent); }
  .none { margin: 18px 12px; color: var(--ink-3); font-size: 13.5px; }
  .more { margin: 8px 10px 4px; font-size: 13px; color: var(--accent); }
  @keyframes pop { from { opacity: 0; transform: translateY(4px); } }
</style>
