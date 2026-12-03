<!--
  Find at the top searches every provider; the open provider has its own Find.
  Models, as a split: providers on the left, each saying how many of its checked models answer;
  the chosen provider's models on the right as one-line rows. Switched-off models and ones
  that didn't answer fold away. Typing in Find searches every provider at once.
  "Check again" sweeps a light down the rows while the live check runs.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { checkedOn, count, levelsText, price, privacy, quota } from "../../lib/models";
  import { colorOf } from "../../lib/colors";
  import type { AutoFree, CatalogModel } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";
  import ThinkingSetting from "./ThinkingSetting.svelte";

  let running = $state(false);
  let result = $state<string | null>(null);
  let query = $state("");
  // Narrows the open provider's own models; Find at the top searches every provider.
  let within = $state("");
  let show = $state<"answering" | "free" | "all">("answering");
  let picked = $state<string | null>(null);
  let folded = $state(false);

  const chat = $derived(app.models.filter((m) => (m.kind ?? "chat") === "chat"));
  const usable = $derived(chat.filter((m) => m.enabled));
  const verified = $derived(usable.filter((m) => m.verified));
  const candidates = $derived(usable.filter((m) => price(m).free));
  const checked = (m: CatalogModel) => m.checks.some((c) => c.probe === "chat");
  const tried = $derived(candidates.filter(checked));
  let auto = $state<AutoFree | null>(null);
  const loadAuto = async () => (auto = await app.call("autoFree", null).catch(() => null));
  $effect(() => void loadAuto());
  // Sorted once, as the page opens: switching models on or off must not move the providers
  // (or swap the open one). New providers join at the end.
  let order: string[] = [];
  const providers = $derived.by(() => {
    const ids = [...new Set(app.models.map((m) => m.provider))];
    const list = ids
      .map((id) => {
        const ms = app.models.filter((m) => m.provider === id);
        return { id, name: app.providers.find((p) => p.id === id)?.name ?? id, checked: ms.filter(checked).length, ok: ms.filter((m) => m.verified && m.enabled).length };
      })
      .sort((a, b) => b.ok - a.ok || a.name.localeCompare(b.name));
    order = [...order.filter((id) => ids.includes(id)), ...list.map((p) => p.id).filter((id) => !order.includes(id))];
    return order.map((id) => list.find((p) => p.id === id)!);
  });
  const current = $derived(picked ?? providers[0]?.id ?? null);
  const q = $derived(query.trim().toLowerCase());
  const pool = $derived(q ? app.models.filter((m) => `${m.name} ${m.model}`.toLowerCase().includes(q)) : app.models.filter((m) => m.provider === current && `${m.name} ${m.model}`.toLowerCase().includes(within.trim().toLowerCase())));
  const quiet = (m: CatalogModel) => !m.enabled || (!m.verified && status(m).tone === "bad");
  const passes = (m: CatalogModel) => (show === "all" ? true : show === "free" ? price(m).free : m.verified);
  const rows = $derived(pool.filter((m) => !quiet(m) && passes(m)).sort((a, b) => Number(b.verified) - Number(a.verified) || a.name.localeCompare(b.name)));
  const rest = $derived(pool.filter((m) => quiet(m) && (show !== "free" || price(m).free)));
  const hidden = $derived(pool.length - rows.length - rest.length);
  const here = $derived(app.providers.find((p) => p.id === current));

  async function check() {
    running = true;
    result = null;
    try {
      const report = await app.call("checkModels", null);
      await app.refresh();
      // Never a silent nothing: what was asked, or why nothing was.
      const reasons = report.stopped.slice(0, 2).join(" · ") + (report.stopped.length > 2 ? ` · ${report.stopped.length - 2} more` : "");
      result = report.models.length
        ? `${count(report.models.length, "model")} checked, ${report.models.filter((m) => m.chat === "works").length} answered.${reasons ? ` ${reasons}` : ""}`
        : report.skipped_fresh
          ? `Nothing new to check: ${count(report.skipped_fresh, "model")} checked this week. Check a provider to ask again.${reasons ? ` ${reasons}` : ""}`
          : `Nothing checked. ${reasons || "No switched-on free models."}`;
      await loadAuto();
    } catch (e) {
      result = (e as Error).message;
    } finally {
      running = false;
      app.checking = null;
      app.checks = {};
    }
  }
  /** Providers and models checked on their own, each with what the check said when it didn't ask. */
  let busy = $state<Record<string, boolean>>({});
  let said = $state<Record<string, string>>({});
  const why = (r: { stopped: string[] }) => r.stopped[0]?.replace(/^[^:]*:\s*/, "") ?? "";
  async function checkOne(key: string, arg: { provider?: string; model?: string }) {
    busy = { ...busy, [key]: true };
    const { [key]: _, ...rest } = said;
    said = rest;
    try {
      const report = await app.call("checkModels", { ...arg, force: true });
      const note = why(report);
      await app.refresh();
      await loadAuto();
      if (note) said = { ...said, [key]: note.charAt(0).toUpperCase() + note.slice(1) };
    } catch (e) {
      said = { ...said, [key]: (e as Error).message };
    } finally {
      const { [key]: _b, ...left } = busy;
      busy = left;
      if (arg.provider) {
        const { [arg.provider]: _c, ...others } = app.checks;
        app.checks = others;
      }
    }
  }
  const progress = (id: string) => app.checks[id];
  const PRIVACY = "https://openrouter.ai/settings/privacy";
  // Z.ai gives its reset in China time (UTC+8); shown in the owner's own.
  function resets(detail: string) {
    const at = detail.match(/(\d{4}-\d{2}-\d{2}) (\d{2}:\d{2})/);
    if (!at) return "";
    const d = new Date(`${at[1]}T${at[2]}:00+08:00`);
    return isNaN(+d) ? "" : `, back ${d.toLocaleString([], { weekday: "short", hour: "2-digit", minute: "2-digit" })}`;
  }
  function status(m: CatalogModel): { tone: "ok" | "bad" | "none"; text: string; href?: string } {
    if (m.verified) return { tone: "ok", text: `Answered ${checkedOn(m) ?? ""}`.trim() };
    const c = m.checks.find((x) => x.probe === "chat");
    if (!c) return { tone: "none", text: "Not checked" };
    if (c.status === "policy-blocked") return { tone: "bad", text: "Blocked by OpenRouter privacy setting", href: PRIVACY };
    const reason: Record<string, string> = {
      "rate-limited": "Busy at check time", "auth-failed": "Key refused", unsupported: "Refused the check", billing: "Needs a paid plan",
      gone: "Gone from provider", "provider-down": "Provider down, try later", "tool-only": "Tool-only model", "quota-used": `Quota used up${resets(c.detail)}`, failed: "Didn't answer",
    };
    return { tone: "bad", text: reason[c.status] ?? c.detail };
  }
  // The model whose details are open under its row.
  let opened = $state<string | null>(null);
  const think = async (m: CatalogModel, t: CatalogModel["thinking"]) => (await app.call("setThinking", { id: m.id, thinking: t ?? { mode: "auto", levels: [], field: "" } }), await app.refresh());
  // Switching many models at once asks first, inline: "*" is every provider, else a provider id.
  // Only chat models count; embeddings and the like are left alone.
  let asking = $state<{ key: string; enabled: boolean; n: number } | null>(null);
  function ask(key: string, ms: CatalogModel[], enabled: boolean) {
    const n = ms.filter((m) => m.enabled !== enabled).length;
    asking = n ? { key, enabled, n } : null;
  }
  async function switchAll() {
    if (!asking) return;
    const { key, enabled } = asking;
    asking = null;
    await app.call("toggleModels", key === "*" ? { enabled } : { provider: key, enabled });
    await app.refresh();
  }
  const toggle = async (m: CatalogModel, v: boolean) => (await app.call("toggleModel", { id: m.id, enabled: v }), await app.refresh());
</script>

<div class="top">
  <div>
    <h2>Models</h2>
    <p class="lede">Auto uses only the models that answered a live check on your keys.</p>
  </div>
  {#if providers.length}
    <label class="find"><Icon name="search" size={15} /><input bind:value={query} placeholder="Find in every provider" aria-label="Find a model in every provider" onkeydown={(e) => e.key === "Escape" && (query = "")} /></label>
  {/if}
</div>

<div class="hero check">
  <div class="gauge" class:spin={running} aria-hidden="true">
    <svg viewBox="0 0 36 36"><circle cx="18" cy="18" r="15.5" class="track" /><circle cx="18" cy="18" r="15.5" class="fill" style:stroke-dasharray="{tried.length ? (verified.length / tried.length) * 97.4 : 0} 97.4" /></svg>
    <strong>{verified.length}</strong>
  </div>
  <div class="what">
    <b>{verified.length} of {tried.length} checked answer</b>
    <span>{running ? (app.checking || "Starting the check…") : (result ?? `${candidates.length - tried.length} free ${candidates.length - tried.length === 1 ? "model" : "models"} not checked yet. Free calls only.`)}</span>
    {#if auto?.pick && !running}
      <span class="auto" title={auto.next.length ? `Then ${auto.next.map((n) => n.name).join(", ")}` : undefined}>Auto Free picks <b>{auto.pick.name}</b> · {auto.reason}</span>
    {/if}
  </div>
  <button class="btn primary" disabled={running} onclick={check}><Icon name="retry" size={15} />{running ? "Checking…" : "Check again"}</button>
</div>

{#if providers.length}
  <div class="bar">
    <div class="filter" role="radiogroup" aria-label="Which models to show">
      <Icon name="filter" size={14} /><span class="k">Show</span>
      {#each [["answering", "Answering"], ["free", "Free"], ["all", "Every model"]] as [v, label] (v)}
        <button role="radio" aria-checked={show === v} onclick={() => (show = v as typeof show)}>{label}</button>
      {/each}
    </div>
    {@render every("*", chat, "Every provider")}
  </div>

  <div class="split" class:sweeping={running}>
    <nav class="list" aria-label="Providers" class:dim={!!q}>
      {#each providers as p (p.id)}
        {@const on = busy[`p:${p.id}`] ? (progress(p.id) ?? { done: 0, total: 0 }) : null}
        <button class="pick" aria-current={!q && current === p.id ? "true" : undefined} onclick={() => ((picked = p.id), (query = ""), (within = ""), (folded = false), (asking = null))}>
          {#if on}<i class="spinner" aria-hidden="true"></i>{:else}<i class="swatch" style:background={colorOf(p.id)}></i>{/if}
          <span class="pn">{p.name}<small>{on ? (on.total ? `Checking ${Math.min(on.done + 1, on.total)} of ${on.total}…` : "Checking…") : p.checked ? `${p.ok} of ${p.checked} checked` : "Not checked yet"}</small></span>
          <span class="mini" aria-hidden="true"><i style:width="{on ? (on.total ? (on.done / on.total) * 100 : 0) : p.checked ? (p.ok / p.checked) * 100 : 0}%" style:background={colorOf(p.id)}></i></span>
        </button>
      {/each}
    </nav>

    <section class="detail">
      {#key q ? "q" : current}
        <div class="in">
          <header class="dh">
            {#if q}
              <h3>“{query.trim()}”<small>{pool.length} {pool.length === 1 ? "model" : "models"} across every provider</small></h3>
            {:else if here}
              {@const pol = privacy(here)}
              {@const on = busy[`p:${here.id}`]}
              <h3>{here.name}<small><span class:trains={pol.trains} class="pol">{pol.label}</span> · {count(pool.length, "model")}</small></h3>
              <label class="find in-one"><Icon name="search" size={14} /><input bind:value={within} placeholder="Find in {here.name}" aria-label="Find a model in {here.name}" onkeydown={(e) => e.key === "Escape" && (within = "")} /></label>
              <button class="again" disabled={on || running} onclick={() => checkOne(`p:${here.id}`, { provider: here.id })}>
                {#if on}<i class="spinner" aria-hidden="true"></i>Checking…{:else}<Icon name="retry" size={14} />Check again{/if}
              </button>
            {/if}
          </header>
          {#if here && !q}
            <div class="allrow">{#if said[`p:${here.id}`]}<span class="bad said">{said[`p:${here.id}`]}</span>{/if}{@render every(here.id, chat.filter((m) => m.provider === here.id), `All ${here.name}`)}</div>
          {/if}
          <div class="rows">
            {#each rows as m, i (m.id)}
              {@render row(m, i)}
            {:else}
              <p class="quiet">{within.trim() ? `No model here matches “${within.trim()}”.` : pool.length && pool.every((m) => !m.enabled) ? "Every model here is switched off." : show === "answering" ? "Nothing here has answered yet. Try Free or Every model, or check again." : "No model matches."}</p>
            {/each}
          </div>
          {#if rest.length}
            <button class="fold" aria-expanded={folded} onclick={() => (folded = !folded)}>
              <Icon name={folded ? "down" : "chevron"} size={15} />{rest.length} switched off or didn't answer
            </button>
            {#if folded}<div class="rows faint">{#each rest as m, i (m.id)}{@render row(m, i)}{/each}</div>{/if}
          {/if}
          {#if hidden > 0 && show !== "all"}<p class="more">{hidden} more under <button class="link" onclick={() => (show = "all")}>Every model</button></p>{/if}
        </div>
      {/key}
    </section>
  </div>
{:else}
  <p class="quiet">No models yet. Add a provider key first.</p>
{/if}

{#snippet every(key: string, ms: CatalogModel[], text: string)}
  {@const on = ms.filter((m) => m.enabled).length}
  <div class="every">
    {#if asking?.key === key}
      <span class="ask">Switch {asking.enabled ? "on" : "off"} {count(asking.n, "model")}?{asking.enabled ? "" : " Your picks go too."}</span>
      <!-- "Keep as is" sits where the switch was, so a double click can't confirm. -->
      <button class="go" class:off={!asking.enabled} onclick={switchAll}>Switch {asking.enabled ? "on" : "off"}</button>
      <button class="keep" onclick={() => (asking = null)}>Keep as is</button>
    {:else}
      <span>{text} · {on} of {ms.length} on</span>
      <Switch on={ms.length > 0 && on === ms.length} label="{text}: switch every model on or off" change={(v) => ask(key, ms, v)} />
    {/if}
  </div>
{/snippet}

{#snippet row(m: CatalogModel, i: number)}
  {@const s = status(m)}
  {@const cost = price(m)}
  {@const left = quota(m)}
  <div class="model" class:off={!m.enabled} style:--i={i}>
    {#if q}<i class="swatch" style:background={colorOf(m.provider)} title={m.provider}></i>{:else}<span class="st-dot {s.tone}"></span>{/if}
    <button class="name" aria-expanded={opened === m.id} title={m.model} onclick={() => (opened = opened === m.id ? null : m.id)}>{m.name}</button>
    <span class:free={cost.free} class:paid={!cost.free && cost.known} title={cost.text}>{cost.free ? "Free" : cost.known ? cost.text.replace(" per 1M", "") : "Price unknown"}</span>
    {#if busy[m.id] || busy[`p:${m.provider}`] && app.checking === `Checking ${m.name}`}<span class="st checking"><i class="spinner" aria-hidden="true"></i>Checking…</span>
    {:else if said[m.id]}<span class="st bad" title={said[m.id]}>{said[m.id]}</span>
    {:else if s.href}<button class="st {s.tone} linked" title="Open your OpenRouter privacy settings" onclick={() => app.openLink(s.href!)}>{s.text}</button>{:else}<span class="st {s.tone}" title={m.checks.find((c) => c.probe === "chat")?.detail || s.text}>{s.text}</span>{/if}
    <span class="qt" title={left?.text}>{#if left}<i style:width="{left.share * 100}%"></i>{/if}</span>
    <button class="one" aria-label="Check {m.name}" title="Check {m.name}" disabled={busy[m.id] || busy[`p:${m.provider}`] || running} onclick={() => checkOne(m.id, { model: m.id })}><Icon name="retry" size={14} /></button>
    <Switch on={m.enabled} label="Offer {m.name}" change={(v) => toggle(m, v)} />
  </div>
  {#if opened === m.id}
    {@const lv = levelsText(m)}
    <div class="more-of">
      <span class="k">Thinking</span>
      <ThinkingSetting value={m.thinking} label={m.name} change={(t) => think(m, t)} />
      <span class="lv">{lv.levels}{#if lv.from}<small>{" · "}{lv.from}</small>{/if}</span>
    </div>
  {/if}
{/snippet}

<style>
  .check { gap: 22px; }
  .check .btn { display: inline-flex; align-items: center; gap: 7px; }
  .gauge { position: relative; width: 64px; height: 64px; flex: none; }
  .gauge svg { width: 100%; height: 100%; transform: rotate(-90deg); }
  .gauge.spin svg { animation: turn 1.2s linear infinite; }
  @keyframes turn { to { transform: rotate(270deg); } }
  .gauge circle { fill: none; stroke-width: 3; }
  .track { stroke: var(--rule); }
  .fill { stroke: var(--sage); stroke-linecap: round; transition: stroke-dasharray 500ms var(--ease); }
  .gauge strong { position: absolute; inset: 0; display: grid; place-items: center; font-weight: 300; font-size: 20px; }
  .check .what { flex: 1; }
  .check .what b { display: block; font-weight: 400; }
  .check .what span { font-size: 13px; color: var(--ink-3); }

  .top { display: flex; align-items: flex-end; justify-content: space-between; gap: 24px; max-width: 980px; }
  .top .find { width: 300px; margin-bottom: 28px; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 14px; max-width: 980px; margin: 0 0 12px; }
  /* A filter, not a switch: plain words, the chosen one underlined. */
  .filter { display: flex; align-items: center; gap: 4px; color: var(--ink-3); font-size: 13px; }
  .filter .k { margin: 0 6px 0 2px; }
  .filter button { height: 28px; padding: 0 8px; font-size: 13px; color: var(--ink-3); text-decoration: underline; text-decoration-color: transparent; text-decoration-thickness: 1.5px; text-underline-offset: 6px; transition: color var(--fast) var(--ease), text-decoration-color var(--fast) var(--ease); }
  .filter button:hover { color: var(--ink); }
  .filter button[aria-checked="true"] { color: var(--ink); text-decoration-color: var(--accent); }
  .allrow { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: 6px 16px; padding: 2px 0 8px; }
  .allrow .said { flex: 1 1 220px; font-size: 12.5px; color: var(--accent); }
  .every { display: inline-flex; align-items: center; gap: 8px; flex: none; min-height: 28px; font-size: 12.5px; color: var(--ink-3); }
  .every .ask { color: var(--ink); }
  .every button { height: 26px; padding: 0 10px; border-radius: 7px; font-size: 12.5px; }
  .every .keep { color: var(--ink-2); background: var(--sunk); }
  .every .go { color: #fff; background: var(--sage); }
  .every .go.off { background: var(--accent); }
  .dh h3 { flex: 1; min-width: 0; }
  .dh h3 { min-width: 150px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .dh h3 small { overflow: hidden; text-overflow: ellipsis; }
  .find.in-one { flex: 0 1 200px; min-width: 110px; height: 28px; max-width: none; border-radius: 8px; font-size: 13px; }
  .find.in-one input { font-size: 13px; }
  .find { display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 10px; border-radius: 9px; background: var(--sunk); color: var(--ink-3); flex: 1; max-width: 340px; }
  .find input { flex: 1; min-width: 0; border: 0; outline: none; background: none; font-size: 14px; color: var(--ink); }

  /* One scroll: the page. The provider list stays in view beside a long list of models. */
  .split { max-width: 980px; display: grid; grid-template-columns: 240px 1fr; min-height: 360px; margin-bottom: 30px; border: 1px solid var(--rule); border-radius: 16px; overflow: clip; position: relative; background: linear-gradient(90deg, var(--sunk) 240px, var(--rule) 240px 241px, var(--paper) 241px); }
  .list { display: flex; flex-direction: column; gap: 2px; padding: 8px; position: sticky; top: 0; align-self: start; max-height: 100vh; overflow-y: auto; scrollbar-width: thin; transition: opacity var(--fast); }
  .list.dim { opacity: .55; }
  .pick { display: grid; grid-template-columns: 10px 1fr; grid-template-rows: auto auto; align-items: center; column-gap: 11px; padding: 8px 10px; border-radius: 10px; text-align: left; color: var(--ink-2); transition: background var(--fast) var(--ease); }
  .pick:hover { background: var(--hover); color: var(--ink); }
  .pick[aria-current="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--lift, 0 1px 2px rgb(0 0 0 / .1)); }
  .pn { min-width: 0; font-size: 14px; line-height: 20px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pn small { display: block; font-size: 12px; line-height: 16px; color: var(--ink-3); }
  .mini { grid-column: 2; height: 3px; margin-top: 5px; border-radius: 2px; background: var(--rule); overflow: hidden; }
  .mini i { display: block; height: 100%; transition: width 500ms var(--spring); }
  .swatch { width: 10px; height: 10px; border-radius: 3px; flex: none; }
  .pick .swatch { align-self: start; margin-top: 5px; } /* on the name's 20px line */

  .detail { min-width: 0; }
  .in { padding: 16px 22px; animation: slide var(--mid) var(--ease); }
  @keyframes slide { from { opacity: 0; transform: translateX(10px); } }
  .dh h3 { margin: 0 0 8px; font-weight: 400; font-size: 19px; }
  .dh small { display: block; font-size: 12.5px; color: var(--ink-3); }
  .pol { color: var(--sage); }
  .pol.trains { color: var(--warn); }
  .dh { display: flex; align-items: flex-start; justify-content: space-between; gap: 14px; }
  .again { display: inline-flex; align-items: center; gap: 6px; flex: none; height: 28px; padding: 0 10px; border-radius: 8px; font-size: 12.5px; color: var(--ink-2); }
  .again:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .again:disabled { color: var(--ink-3); }
  .one { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 7px; color: var(--ink-3); opacity: 0; transition: opacity var(--fast) var(--ease); }
  .model:hover .one, .one:focus-visible { opacity: 1; }
  .one:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .one:disabled { opacity: 0; }
  .st.checking { display: inline-flex; align-items: center; gap: 7px; color: var(--ink-2); }
  /* A small turning ring while a check runs; still under reduced motion, where the words carry it. */
  .spinner { display: inline-block; width: 10px; height: 10px; flex: none; border-radius: 50%; border: 1.5px solid var(--rule-2); border-top-color: var(--sage); animation: spin 800ms linear infinite; }
  .pick .spinner { align-self: start; margin-top: 5px; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .model { display: grid; grid-template-columns: 10px minmax(0, 1fr) 84px 140px 48px 26px auto; align-items: center; gap: 12px; height: 42px; border-top: 1px solid var(--rule); font-size: 12.5px; color: var(--ink-3); position: relative; }
  .model .name { min-width: 0; text-align: left; font-size: 14px; color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .model .name:hover { text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .model.off .name { color: var(--ink-3); }
  /* A model's details, opened from its name: its thinking levels and the owner's own setting. */
  .more-of { display: grid; grid-template-columns: 70px 170px minmax(0, 1fr); align-items: center; gap: 4px 12px; padding: 4px 0 10px 24px; font-size: 12.5px; color: var(--ink-3); }
  .more-of .lv { grid-row: 1; grid-column: 3; color: var(--ink-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .more-of small { font-size: inherit; color: var(--ink-3); }
  .model > span, .model > .linked { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .st-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--rule-2); }
  .st-dot.ok { background: var(--sage); }
  .st-dot.bad { background: var(--accent-fill); }
  .free { color: var(--sage); }
  .paid { color: var(--warn); }
  .st.ok { color: var(--sage); }
  .st.bad { color: var(--accent); }
  .linked { text-align: left; font-size: inherit; text-decoration: underline; text-decoration-color: color-mix(in srgb, currentColor 35%, transparent); text-underline-offset: 3px; }
  .check .what .auto { display: block; margin-top: 4px; color: var(--ink-2); }
  .check .what .auto b { display: inline; color: var(--ink); }
  /* What's left of the provider's quota for this model, as a small gauge; the numbers are in its tooltip. */
  .qt { height: 4px; border-radius: 2px; background: var(--rule); }
  .qt:empty { background: none; }
  .qt i { display: block; height: 100%; border-radius: 2px; background: var(--sage); }
  .faint { opacity: .75; }
  .fold { display: inline-flex; align-items: center; gap: 6px; margin-top: 10px; }
  .more { font-size: 13px; color: var(--ink-3); margin: 10px 0 0; }
  .link { color: var(--accent); }
  .quiet { color: var(--ink-3); font-size: 14px; margin: 6px 0; }

  /* Check again: a band of light runs down the rows, one after another, while the check works. */
  .sweeping .model::after {
    content: ""; position: absolute; inset: 0 -22px; pointer-events: none;
    background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--sage) 30%, transparent), transparent);
    background-size: 40% 100%; background-repeat: no-repeat;
    animation: scan 1.6s var(--ease) infinite; animation-delay: calc(var(--i) * 70ms);
  }
  @keyframes scan { from { background-position: -60% 0; } to { background-position: 160% 0; } }
  .sweeping .pick .mini i { animation: pulse 1.2s var(--ease) infinite; }
  @keyframes pulse { 50% { opacity: .4; } }

  @media (max-width: 900px) {
    .split { grid-template-columns: 1fr; }
    .split { background: var(--paper); }
    .list { position: static; flex-direction: row; overflow-x: auto; max-height: none; background: var(--sunk); border-bottom: 1px solid var(--rule); }
    .pn small, .mini { display: none; }
    .model { grid-template-columns: 10px 1fr auto 26px auto; }
    .model .qt, .model .st { display: none; }
  }
  @media (prefers-reduced-motion: reduce) {
    .gauge.spin svg, .in, .sweeping .model::after, .sweeping .pick .mini i, .spinner { animation: none; }
  }
</style>
