<!--
  Models. The live check says which models really answer on the owner's keys; Auto modes use
  only those. Below: what to try when the chosen model fails, the spending ceiling, and every
  model with its price, check result and quota.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { checkedOn, price, privacy, quota, shortName } from "../../lib/models";
  import type { CatalogModel, Fallback } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";

  let running = $state(false);
  let result = $state<string | null>(null);
  let query = $state("");
  let freeOnly = $state(true);
  let checkedOnly = $state(false);
  let ceiling = $state(app.settings?.spending_ceiling ?? "");

  const usable = $derived(app.models.filter((m) => m.enabled && (m.kind ?? "chat") === "chat"));
  const verified = $derived(usable.filter((m) => m.verified));
  const candidates = $derived(usable.filter((m) => price(m).free));
  const shelves = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const shown = app.models.filter(
      (m) => (!freeOnly || price(m).free) && (!checkedOnly || m.verified) && (!q || `${m.name} ${m.model}`.toLowerCase().includes(q)),
    );
    const map = new Map<string, CatalogModel[]>();
    for (const m of shown) map.set(m.provider, [...(map.get(m.provider) ?? []), m]);
    return [...map].map(([id, ms]) => ({ id, provider: app.providers.find((p) => p.id === id), models: ms.sort((a, b) => Number(b.verified) - Number(a.verified) || a.name.localeCompare(b.name)) }));
  });

  async function check() {
    running = true;
    result = null;
    try {
      await app.call("checkModels", null);
      await app.refresh();
      result = `${app.models.filter((m) => m.verified).length} models answered the check.`;
    } catch (e) {
      result = (e as Error).message;
    } finally {
      running = false;
      app.checking = null;
    }
  }
  function status(m: CatalogModel): { tone: "ok" | "bad" | "none"; text: string } {
    if (m.verified) return { tone: "ok", text: `Checked ${checkedOn(m) ?? ""}`.trim() };
    const chat = m.checks.find((c) => c.probe === "chat");
    if (!chat) return { tone: "none", text: "Not checked" };
    const reason: Record<string, string> = { "rate-limited": "Busy at check time", "auth-failed": "Key refused", unsupported: "Not available on this key", billing: "Needs a paid plan", failed: "Didn't answer" };
    return { tone: "bad", text: reason[chat.status] ?? chat.detail };
  }

  const fallbacks = $derived(app.settings?.waterfall ?? []);
  let adding = $state("");
  const setFallbacks = (waterfall: Fallback[]) => app.choose({ waterfall });
  function move(i: number, by: number) {
    const list = [...fallbacks];
    const [item] = list.splice(i, 1);
    if (item) list.splice(i + by, 0, item);
    void setFallbacks(list);
  }
</script>

<h2>Models</h2>
<p class="lede">Only models that answered a live check on your keys are used by Auto modes. Checking uses free calls only.</p>

<div class="check">
  <div class="gauge" aria-hidden="true">
    <svg viewBox="0 0 36 36"><circle cx="18" cy="18" r="15.5" class="track" /><circle cx="18" cy="18" r="15.5" class="fill" style:stroke-dasharray="{candidates.length ? (verified.length / candidates.length) * 97.4 : 0} 97.4" /></svg>
    <strong>{verified.length}</strong>
  </div>
  <div class="what">
    <b>{verified.length} of {candidates.length} free models answered</b>
    <span>{running ? (app.checking || "Starting the check…") : (result ?? "Run the check after adding a key, or when models stop answering. It takes a few minutes and pauses between calls.")}</span>
  </div>
  <button class="btn primary" disabled={running} onclick={check}>{running ? "Checking…" : "Check models"}</button>
</div>

<div class="group">
  <h3>When the chosen model fails</h3>
  {#if fallbacks.length}
    <ol class="chain">
      {#each fallbacks as f, i (f.model)}
        <li>
          <span class="n mono">{i + 1}</span>
          <span class="name">{shortName(f.model, app.models)}</span>
          <button class="mini" aria-label="Move up" disabled={i === 0} onclick={() => move(i, -1)}>↑</button>
          <button class="mini" aria-label="Move down" disabled={i === fallbacks.length - 1} onclick={() => move(i, 1)}>↓</button>
          <Switch on={f.enabled} label="Use {f.model} as a fallback" change={(v) => setFallbacks(fallbacks.map((x, j) => (j === i ? { ...x, enabled: v } : x)))} />
          <button class="mini" aria-label="Remove" onclick={() => setFallbacks(fallbacks.filter((_, j) => j !== i))}><Icon name="x" size={14} /></button>
        </li>
      {/each}
    </ol>
  {:else}
    <p class="quiet">Nothing set: if the chosen model fails, OSCAR says so and keeps your message.</p>
  {/if}
  <div class="addrow">
    <select class="field" bind:value={adding} aria-label="Add a fallback model">
      <option value="">Add a checked model…</option>
      {#each verified.filter((m) => !fallbacks.some((f) => f.model === m.id)) as m (m.id)}<option value={m.id}>{m.name} · {app.providers.find((p) => p.id === m.provider)?.name ?? m.provider}</option>{/each}
    </select>
    <button class="btn" disabled={!adding} onclick={() => (setFallbacks([...fallbacks, { model: adding, enabled: true }]), (adding = ""))}>Add</button>
  </div>
</div>

<div class="group">
  <h3>Spending</h3>
  <div class="line">
    <div class="what">
      <b>Most one answer may cost</b>
      <span>In US dollars. Leave empty to use free models only. A model with an unknown price is never used under a ceiling.</span>
    </div>
    <input class="field money mono" style="width:130px" inputmode="decimal" placeholder="free only" bind:value={ceiling} onchange={() => app.choose({ spending_ceiling: ceiling.trim() })} aria-label="Spending ceiling per answer" />
  </div>
</div>

<div class="group">
  <h3>All models</h3>
  <div class="filters">
    <label class="find"><Icon name="search" size={15} /><input bind:value={query} placeholder="Find a model" aria-label="Find a model" /></label>
    <label class="chk"><input type="checkbox" bind:checked={freeOnly} />Free only</label>
    <label class="chk"><input type="checkbox" bind:checked={checkedOnly} />Checked only</label>
  </div>
  {#each shelves as shelf (shelf.id)}
    {@const pol = privacy(shelf.provider)}
    <section class="shelf">
      <h4>{shelf.provider?.name ?? shelf.id}<span class:trains={pol.trains}>{pol.trains ? "May train on prompts" : "Doesn't train on prompts"}</span></h4>
      {#each shelf.models as m (m.id)}
        {@const s = status(m)}
        {@const cost = price(m)}
        {@const left = quota(m)}
        <div class="model" class:disabled={!m.enabled}>
          <div class="what">
            <b>{m.name}</b>
            <span>
              <i class:free={cost.free} class:paid={!cost.free && cost.known}>{cost.text}</i>
              <i class="st {s.tone}">{s.text}</i>
              {#if left}<i>{left.text}</i>{/if}
              {#if m.kind && m.kind !== "chat"}<i>{m.kind}</i>{/if}
            </span>
          </div>
          <Switch on={m.enabled} label="Offer {m.name}" change={async (v) => (await app.call("toggleModel", { id: m.id, enabled: v }), await app.refresh())} />
        </div>
      {/each}
    </section>
  {/each}
  {#if !shelves.length}<p class="quiet">{app.models.length ? "No model matches these filters." : "No models yet. Add a provider key first."}</p>{/if}
</div>

<style>
  .check { display: flex; align-items: center; gap: 18px; max-width: 760px; margin: 0 0 34px; padding: 18px; border-radius: 14px; border: 1px solid var(--rule); background: var(--raised); }
  .gauge { position: relative; width: 64px; height: 64px; flex: none; }
  .gauge svg { width: 100%; height: 100%; transform: rotate(-90deg); }
  .gauge circle { fill: none; stroke-width: 3; }
  .track { stroke: var(--rule); }
  .fill { stroke: var(--sage); stroke-linecap: round; transition: stroke-dasharray 500ms var(--ease); }
  .gauge strong { position: absolute; inset: 0; display: grid; place-items: center; font-weight: 300; font-size: 20px; }
  .check .what { flex: 1; }
  .check .what b { display: block; font-weight: 400; }
  .check .what span { font-size: 13px; color: var(--ink-3); }
  .chain { list-style: none; margin: 0 0 10px; padding: 0; }
  .chain li { display: flex; align-items: center; gap: 10px; padding: 8px 0; border-top: 1px solid var(--rule); }
  .n { width: 18px; color: var(--ink-3); }
  .chain .name { flex: 1; }
  .mini { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 7px; color: var(--ink-3); }
  .mini:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .mini:disabled { opacity: .3; }
  .addrow { display: flex; gap: 8px; }
  .addrow select { max-width: 420px; }
  .quiet { color: var(--ink-3); font-size: 14px; margin: 0 0 10px; }
  .group .money { width: 130px; flex: none; text-align: right; }
  .filters { display: flex; flex-wrap: wrap; align-items: center; gap: 14px; margin-bottom: 8px; }
  .find { display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 10px; border-radius: 9px; background: var(--sunk); color: var(--ink-3); flex: 1; max-width: 300px; }
  .find input { flex: 1; min-width: 0; border: 0; outline: none; background: none; font-size: 14px; }
  .chk { display: inline-flex; gap: 6px; align-items: center; font-size: 13.5px; color: var(--ink-2); cursor: pointer; }
  .chk input { accent-color: var(--sage); }
  .shelf { margin-top: 14px; }
  h4 { display: flex; justify-content: space-between; margin: 0 0 4px; font-weight: 400; font-size: 13px; color: var(--ink-2); }
  h4 span { font-size: 12px; color: var(--sage); }
  h4 span.trains { color: var(--warn); }
  .model { display: flex; align-items: center; gap: 14px; padding: 9px 0; border-top: 1px solid var(--rule); }
  .model.disabled b { color: var(--ink-3); }
  .model .what { flex: 1; min-width: 0; }
  .model b { font-weight: 400; font-size: 14.5px; }
  .model span { display: flex; flex-wrap: wrap; gap: 2px 12px; font-size: 12px; color: var(--ink-3); }
  i { font-style: normal; }
  .free { color: var(--sage); }
  .paid { color: var(--warn); }
  .st.ok { color: var(--sage); }
  .st.bad { color: var(--accent); }
  @media (max-width: 640px) { .check { flex-wrap: wrap; } }
</style>
