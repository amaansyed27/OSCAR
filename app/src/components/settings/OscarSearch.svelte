<!--
  OSCAR Search: OSCAR's own search engine, no key. Each source is a thread; the threads braid
  into the Orb, where pages several sources agree on rise to the top. Searching sends light
  down the threads that are on. Try it searches for real, with no model involved.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { OpenSource } from "../../lib/types";
  import Switch from "../Switch.svelte";

  const NAMES: Record<string, string> = { duckduckgo: "DuckDuckGo", wikipedia: "Wikipedia", marginalia: "Marginalia", searxng: "Your SearXNG", hn: "Hacker News", arxiv: "arXiv" };
  const WHEN: Record<string, string> = { hn: "joins for tech questions", arxiv: "joins for research questions", searxng: "your own, on this PC" };
  const DEFAULT = "duckduckgo,wikipedia,marginalia,hn,arxiv";
  const ROW = 40;

  const s = $derived(app.settings!);
  const o = $derived(app.search?.oscar);
  const sources = $derived(o?.sources ?? []);
  const on = $derived(!!s.oscar_sources);
  const using = $derived(app.search?.engine === "oscar");
  const H = $derived(Math.max(1, sources.length) * ROW);
  const live = $derived(sources.filter((x) => x.on).length);

  const list = () => s.oscar_sources.split(",").map((x) => x.trim()).filter(Boolean);
  async function set(patch: { oscar_sources?: string; searxng_url?: string }) {
    await app.choose(patch);
    await app.loadSearch();
  }
  function toggle(x: OpenSource) {
    if (x.id === "searxng" && !s.searxng_url) return void (editing = true);
    const l = list();
    void set({ oscar_sources: (l.includes(x.id) ? l.filter((i) => i !== x.id) : [...l, x.id]).join(",") });
  }
  const look = (x: OpenSource) => (!x.on ? "off" : x.resting || (x.at && !x.ok) ? "bad" : x.ok ? "ok" : "ready");
  const reading = (x: OpenSource) => {
    if (x.id === "searxng" && !s.searxng_url) return "Add its address";
    if (!x.on) return "Off";
    if (x.resting) return "Busy, resting a while";
    if (x.at && !x.ok) return x.note || "Didn't answer";
    if (x.ok) return `${x.count} found · ${(x.ms / 1000).toFixed(1)} s`;
    return WHEN[x.id] ?? "Ready";
  };

  // SearXNG address.
  let editing = $state(false);
  let address = $state("");
  let problem = $state("");
  async function saveAddress() {
    problem = "";
    try {
      const l = list().filter((i) => i !== "searxng");
      await set({ searxng_url: address.trim(), oscar_sources: [...l, ...(address.trim() ? ["searxng"] : [])].join(",") });
      editing = false;
    } catch (e) {
      problem = (e as Error).message;
    }
  }

  // Try it: a real search, merged, with the sources each page came from.
  let query = $state("");
  let trying = $state(false);
  let found = $state<{ results: { url: string; title: string; content: string; score: number; via: string[] }[]; skipped: { source: string; why: string }[] } | null>(null);
  let failed = $state("");
  async function tryIt() {
    trying = true;
    failed = "";
    try {
      found = await app.call("tryOscarSearch", query);
    } catch (e) {
      failed = (e as Error).message;
      found = null;
    } finally {
      trying = false;
      await app.loadSearch();
    }
  }
  const host = (u: string) => { try { return new URL(u).host.replace(/^www\./, ""); } catch { return u; } };
</script>

<div class="group">
  <div class="head">
    <h3>OSCAR Search</h3>
    {#if using}<span class="tag">In use</span>{/if}
    <span class="push"></span>
    <Switch on={on} label="Use OSCAR Search" change={(v) => set({ oscar_sources: v ? DEFAULT : "" })} />
  </div>
  <p class="about">OSCAR's own engine. No key: it asks open sources at once and ranks the pages they agree on.</p>

  <div class="braid" class:dim={!on} style:--h="{H}px">
    <div class="srcs">
      {#each sources as x (x.id)}
        <button class="src {look(x)}" aria-pressed={x.on} onclick={() => toggle(x)} disabled={!on}>
          <i class="dot"></i>
          <b>{NAMES[x.id] ?? x.id}</b>
          <small>{reading(x)}</small>
        </button>
      {/each}
    </div>
    <svg class="threads" class:flowing={trying} viewBox="0 0 100 {H}" preserveAspectRatio="none" aria-hidden="true">
      {#each sources as x, i (x.id)}
        {@const y = i * ROW + ROW / 2}
        {@const d = `M0 ${y} C 55 ${y}, 45 ${H / 2}, 100 ${H / 2}`}
        <path class="t {look(x)}" {d} />
        {#if x.on && !x.resting}<path class="spark" {d} pathLength="100" style:--i={i} />{/if}
      {/each}
    </svg>
    <div class="merge">
      <span class="orb" class:busy={trying}></span>
      <span class="mt"><b>{live ? "One answer" : "Nothing on"}</b><small>{live ? `${live} sources · ${(o?.searched ?? 0).toLocaleString()} searches this month` : "Turn a source on"}</small></span>
    </div>
  </div>

  {#if editing || s.searxng_url}
    <div class="addr">
      {#if editing}
        <form onsubmit={(e) => (e.preventDefault(), saveAddress())}>
          <input class="field" placeholder="http://localhost:8888" bind:value={address} aria-label="SearXNG address" />
          <button class="btn primary">Save</button>
          <button type="button" class="btn" onclick={() => ((editing = false), (problem = ""))}>Cancel</button>
        </form>
        <small>SearXNG needs <code>json</code> in <code>search.formats</code> in its settings.yml.</small>
        {#if problem}<p class="bad">{problem}</p>{/if}
      {:else}
        <small>SearXNG at <code>{s.searxng_url}</code></small>
        <button class="link" onclick={() => ((address = s.searxng_url), (editing = true))}>Change</button>
      {/if}
    </div>
  {/if}

  <form class="try" onsubmit={(e) => (e.preventDefault(), tryIt())}>
    <input class="field" placeholder="Try OSCAR Search" bind:value={query} aria-label="Try OSCAR Search" disabled={!on} />
    <button class="btn" disabled={!on || trying || !query.trim()}>{trying ? "Searching…" : "Search"}</button>
  </form>
  {#if failed}<p class="bad">{failed}</p>{/if}
  {#if found}
    <ol class="results">
      {#each found.results as r, i (r.url)}
        <li style:--d="{i * 50}ms">
          <button class="rt" onclick={() => app.openLink(r.url)}>{r.title || host(r.url)}</button>
          <span class="rh">{host(r.url)}</span>
          <span class="via">{#each r.via as v}<i>{NAMES[v] ?? v}</i>{/each}</span>
        </li>
      {/each}
    </ol>
    {#if found.skipped.length}<p class="skip">Skipped {found.skipped.map((k) => `${NAMES[k.source] ?? k.source} (${k.why})`).join(", ")}.</p>{/if}
  {/if}
</div>

<style>
  .head { display: flex; align-items: center; gap: 10px; max-width: 900px; }
  .head h3 { margin: 0; }
  .push { flex: 1; }
  .tag { font-size: 11.5px; padding: 2px 8px; border-radius: 999px; background: var(--accent-soft); color: var(--accent); }
  .about { margin: 4px 0 12px; max-width: 640px; font-size: 13px; color: var(--ink-3); }

  .braid { display: grid; grid-template-columns: 190px minmax(120px, 1fr) 230px; align-items: center; max-width: 900px; transition: opacity var(--mid) var(--ease); }
  .braid.dim { opacity: .45; }
  .srcs { display: grid; grid-auto-rows: 40px; }
  .src { display: grid; grid-template-columns: 10px 1fr; column-gap: 10px; align-content: center; text-align: left; padding: 0 10px; border-radius: 9px; transition: background var(--fast) var(--ease); }
  .src:hover:not(:disabled) { background: var(--hover); }
  .src b { font-weight: 400; font-size: 14px; line-height: 1.2; }
  .src small { grid-column: 2; font-size: 11.5px; color: var(--ink-3); line-height: 1.2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .dot { grid-row: span 2; align-self: center; width: 8px; height: 8px; border-radius: 50%; background: var(--rule-2); transition: background var(--mid) var(--ease), transform 300ms var(--spring); }
  .src.ok .dot { background: var(--sage); }
  .src.ready .dot { background: var(--sage); opacity: .55; }
  .src.bad .dot { background: var(--accent); }
  .src.off b { color: var(--ink-3); }
  .src[aria-pressed="true"]:active .dot { transform: scale(1.5); }

  .threads { width: 100%; height: var(--h); overflow: visible; }
  .t { fill: none; stroke-width: 1.5; vector-effect: non-scaling-stroke; transition: stroke var(--mid) var(--ease), opacity var(--mid); }
  .t.ok, .t.ready { stroke: var(--sage); opacity: .7; }
  .t.bad { stroke: var(--accent); opacity: .5; stroke-dasharray: 2 3; }
  .t.off { stroke: var(--rule-2); stroke-dasharray: 2 4; }
  /* While searching, light runs down every live thread toward the Orb. */
  .spark { fill: none; stroke: #fee144; stroke-width: 2.5; stroke-linecap: round; vector-effect: non-scaling-stroke; stroke-dasharray: 10 90; stroke-dashoffset: 100; opacity: 0; }
  .flowing .spark { opacity: 1; animation: flow 900ms linear infinite; animation-delay: calc(var(--i) * -140ms); }
  :global([data-theme="light"]) .spark { stroke: #c47855; }
  @keyframes flow { from { stroke-dashoffset: 100; } to { stroke-dashoffset: 0; } }

  .merge { display: flex; align-items: center; gap: 12px; margin-left: -6px; }
  .orb { flex: none; width: 30px; height: 30px; border-radius: 50%; background: radial-gradient(circle at 35% 32%, #fee144, #ffd12b 30%, #c47855 78%); box-shadow: 0 0 0 4px var(--accent-soft); transition: transform 300ms var(--spring); }
  .orb.busy { animation: gather 900ms var(--ease) infinite; }
  @keyframes gather { 50% { transform: scale(1.14); box-shadow: 0 0 0 8px var(--accent-soft), 0 0 18px #fee14466; } }
  .mt b { display: block; font-weight: 400; font-size: 15px; }
  .mt small { font-size: 12px; color: var(--ink-3); }

  .addr { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 12px; max-width: 900px; margin: 8px 0 0 10px; font-size: 12.5px; color: var(--ink-3); }
  .addr form { display: flex; gap: 8px; flex: 1 1 100%; }
  .addr .field { flex: 1; width: auto; }
  .link { font-size: 12.5px; color: var(--accent); }
  code { font-family: "DM Mono", monospace; font-size: 11.5px; }

  .try { display: flex; gap: 8px; max-width: 900px; margin-top: 14px; }
  .try .field { flex: 1; width: auto; }
  .results { list-style: none; margin: 10px 0 0; padding: 0; max-width: 900px; }
  .results li { display: grid; grid-template-columns: minmax(0, 1fr) 180px auto; gap: 12px; align-items: baseline; padding: 7px 0; border-top: 1px solid var(--rule); animation: land 320ms var(--spring) both; animation-delay: var(--d); }
  @keyframes land { from { opacity: 0; transform: translateX(-12px); } }
  .rt { text-align: left; font-size: 14px; color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .rt:hover { color: var(--accent); }
  .rh { font-family: "DM Mono", monospace; font-size: 11.5px; color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .via { display: flex; gap: 4px; }
  .via i { font-style: normal; font-size: 11px; padding: 1px 7px; border-radius: 999px; background: var(--sunk); color: var(--ink-2); white-space: nowrap; }
  .skip, .bad { margin: 6px 0 0; font-size: 12.5px; color: var(--ink-3); }
  .bad { color: var(--accent); }
  @media (max-width: 900px) { .braid { grid-template-columns: 1fr; } .threads, .merge { display: none; } .results li { grid-template-columns: 1fr auto; } .rh { display: none; } }
  @media (prefers-reduced-motion: reduce) { .flowing .spark, .orb.busy, .results li { animation: none !important; } }
</style>
