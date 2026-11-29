<!--
  Search: when OSCAR looks things up, which engine it asks, and what's left this month.
  The credits bar is a row of notches; when a search spends one, the last lit notch drops out.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { colorOf } from "../../lib/colors";
  import type { Provider, SearchKey, SearchMode } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";
  import OscarSearch from "./OscarSearch.svelte";

  const ENGINES = ["tavily", "brave", "exa"];
  const ABOUT: Record<string, string> = {
    tavily: "1,000 free searches a month. Tavily reports what's used.",
    brave: "$5 of credit a month, about 1,000 searches. OSCAR counts them.",
    exa: "$10 of credit a month, about 800 searches. OSCAR counts them.",
  };
  const s = $derived(app.settings!);
  const engines = $derived(ENGINES.map((id) => app.providers.find((p) => p.id === id)).filter((p): p is Provider => !!p));
  const keyed = $derived(engines.filter((p) => p.credentials.length));
  const credits = $derived(app.searchCredits);
  const ours = $derived(app.search?.engine === "oscar");
  const oscarOn = $derived(!!app.search?.oscar?.available);
  const engineName = $derived(ours ? "OSCAR Search" : engines.find((p) => p.id === app.search?.engine)?.name ?? "");
  const modes: { id: SearchMode; label: string; say: string }[] = [
    { id: "off", label: "Never", say: "OSCAR answers from what it knows." },
    { id: "auto", label: "When it helps", say: "OSCAR searches when a question needs fresh facts." },
    { id: "on", label: "Every answer", say: "Every answer starts with a search. Credits go faster." },
  ];
  const paid = ["0", "1", "2", "3"];

  // Notches: 40 of them, lit for what's left. A drop animates the notch that just went out.
  const NOTCH = 40;
  const lit = $derived(credits ? Math.ceil((credits.left / (credits.of || 1)) * NOTCH) : 0);
  let dropping = $state<number | null>(null);
  let before: number | null = null;
  $effect(() => {
    const l = lit;
    if (before !== null && l < before) {
      dropping = l;
      setTimeout(() => (dropping = null), 700);
    }
    before = l;
  });
  $effect(() => {
    void app.loadSearch();
    const t = setInterval(() => void app.loadSearch(), 60_000);
    return () => clearInterval(t);
  });

  const keysOf = (id: string): SearchKey[] => app.search?.keys.filter((k) => k.provider === id) ?? [];
  let adding = $state<string | null>(null);
  let secret = $state("");
  let saving = $state(false);
  let message = $state<{ provider: string; text: string; ok: boolean } | null>(null);
  async function save(p: Provider) {
    saving = true;
    try {
      await app.call("saveCredential", { provider: p.id, secret: secret.trim() });
      secret = "";
      adding = null;
      message = { provider: p.id, ok: true, text: "Saved. OSCAR can search with it now." };
      await app.refresh();
      await app.loadSearch();
    } catch (e) {
      message = { provider: p.id, ok: false, text: (e as Error).message };
    } finally {
      saving = false;
    }
  }
  async function act(change: { id: string; enabled?: boolean; remove?: boolean }) {
    await app.call("credentialAction", change).catch(() => null);
    await app.refresh();
    await app.loadSearch();
  }
  const keyLabel = (k: SearchKey, i: number) => (k.nickname && !/^[A-Z_]+\d*$/.test(k.nickname) ? k.nickname : `Key ${i + 1}`);
</script>

<h2>Search</h2>
<p class="lede">How OSCAR looks things up on the web.</p>

<div class="hero">
  {#if ours}
    <div class="big"><span>No key</span><small> needed</small></div>
    <div class="say"><b>OSCAR Search · {modes.find((m) => m.id === s.search_mode)?.label}</b>{(app.search?.oscar?.searched ?? 0).toLocaleString()} searches this month, no limit. Add a key below for a paid engine.</div>
  {:else if credits}
    <div class="big"><span>{credits.left.toLocaleString()}</span><small> searches left this month</small></div>
    <div class="say">
      <b>{engineName} · {modes.find((m) => m.id === s.search_mode)?.label}</b>
      <span class="notches" role="img" aria-label="{credits.left} of {credits.of} searches left">
        {#each { length: NOTCH } as _, i}<i class:on={i < lit} class:drop={i === dropping} style:--c={colorOf(credits.provider)}></i>{/each}
      </span>
    </div>
  {:else if keyed.length}
    <div class="big"><span>—</span><small> credits not read yet</small></div>
    <div class="say"><b>{keyed.length} search {keyed.length === 1 ? "engine" : "engines"} ready</b>Credits show once a search has run.</div>
  {:else}
    <div class="say"><b>Search is off.</b>Turn on OSCAR Search below, or add a key for Tavily, Brave or Exa.</div>
  {/if}
</div>

<div class="group">
  <h3>When to search</h3>
  <div class="modes" role="group" aria-label="When to search the web">
    {#each modes as m (m.id)}
      <button class="mode" aria-pressed={s.search_mode === m.id} onclick={() => app.choose({ search_mode: m.id })}>
        <span class="ic {m.id}"><Icon name={m.id === "off" ? "clear" : m.id === "auto" ? "radar" : "globe"} size={18} /></span>
        <b>{m.label}</b>
        <small>{m.say}</small>
      </button>
    {/each}
  </div>
</div>

<OscarSearch />

<div class="group">
  <h3>Engines with a key</h3>
  {#if keyed.length + (oscarOn ? 1 : 0) > 1}
    <div class="line">
      <div class="what"><b>Search with</b></div>
      <div class="seg" role="group" aria-label="Search engine">
        <button aria-pressed={!s.search_provider} onclick={() => app.choose({ search_provider: "" })}>First with a key</button>
        {#each keyed as p (p.id)}<button aria-pressed={s.search_provider === p.id} onclick={() => app.choose({ search_provider: p.id })}>{p.name.replace(/ Search$/, "")}</button>{/each}
        {#if oscarOn}<button aria-pressed={s.search_provider === "oscar"} onclick={() => app.choose({ search_provider: "oscar" })}>OSCAR Search</button>{/if}
      </div>
    </div>
  {/if}
  {#each engines as p (p.id)}
    {@const keys = keysOf(p.id)}
    {@const using = app.search?.engine === p.id}
    <div class="engine" class:using>
      <div class="eh">
        <i class="swatch" style:background={colorOf(p.id)}></i>
        <span class="en"><b>{p.name}</b><small>{ABOUT[p.id]}</small></span>
        {#if using}<span class="tag">In use</span>{/if}
        <span class="push"></span>
        {#if p.docs}<button class="link" onclick={() => app.openLink(p.docs!)}>{p.credentials.length ? "Docs" : "Get a key"}</button>{/if}
        {#if adding !== p.id}<button class="btn" onclick={() => ((adding = p.id), (secret = ""))}>Add key</button>{/if}
      </div>
      {#each keys as k, i (k.id)}
        {@const of = k.limit ?? 0}
        {@const used = k.used ?? 0}
        <div class="key">
          <span class="kn">{keyLabel(k, i)}</span>
          {#if k.problem}
            <span class="prob">{k.problem}</span>
          {:else}
            <span class="kb"><i style:width="{of ? Math.max(0, 100 - (used / of) * 100) : 0}%" style:background={colorOf(p.id)}></i></span>
            <span class="mono">{of ? `${(of - used).toLocaleString()} of ${of.toLocaleString()} left` : `${used} used`}</span>
          {/if}
          <Switch on={k.enabled} label="Use {keyLabel(k, i)}" change={(v) => act({ id: k.id, enabled: v })} />
        </div>
      {/each}
      {#if adding === p.id}
        <form class="add" onsubmit={(e) => (e.preventDefault(), save(p))}>
          <input class="field" type="password" autocomplete="off" placeholder="Paste the {p.name} key" bind:value={secret} aria-label="{p.name} key" />
          <button class="btn primary" disabled={saving || secret.trim().length < 8}>{saving ? "Saving…" : "Save"}</button>
          <button type="button" class="btn" onclick={() => (adding = null)}>Cancel</button>
        </form>
      {/if}
      {#if message?.provider === p.id}<p class="msg" class:bad={!message.ok}>{message.text}</p>{/if}
    </div>
  {/each}
</div>

<div class="group">
  <h3>When the free searches run out</h3>
  <div class="line">
    <div class="what"><b>Paid search credits an answer</b><span>0 keeps search on the free allowance</span></div>
    <div class="seg" role="group" aria-label="Paid search credits an answer">
      {#each paid as c}<button aria-pressed={(s.search_paid_credits || "0") === c} onclick={() => app.choose({ search_paid_credits: c })}>{c}</button>{/each}
    </div>
  </div>
</div>

<style>
  .notches { display: flex; gap: 3px; margin-top: 10px; }
  .notches i { flex: 1; max-width: 9px; height: 16px; border-radius: 2px; background: var(--rule); transition: background var(--mid) var(--ease); }
  .notches i.on { background: var(--c); }
  /* The notch that just went: it pops up, then falls away. */
  .notches i.drop { animation: drop 680ms var(--spring); }
  @keyframes drop {
    0% { background: var(--c); transform: none; }
    30% { background: var(--c); transform: translateY(-6px) scale(1.15); }
    100% { background: var(--rule); transform: none; }
  }

  .modes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px; max-width: 900px; }
  .mode { display: grid; grid-template-columns: auto 1fr; gap: 2px 12px; align-items: center; padding: 14px 16px; border-radius: 14px; text-align: left; border: 1px solid var(--rule); transition: border-color var(--fast) var(--ease), background var(--fast) var(--ease); }
  .mode:hover { background: var(--hover); }
  .mode[aria-pressed="true"] { border-color: var(--accent); background: var(--accent-soft); }
  .mode b { font-weight: 400; font-size: 15px; }
  .mode small { grid-column: 2; font-size: 12.5px; color: var(--ink-3); }
  .ic { grid-row: span 2; display: grid; place-items: center; width: 34px; height: 34px; border-radius: 10px; background: var(--sunk); color: var(--ink-3); transition: transform 360ms var(--spring), color var(--fast); }
  .mode[aria-pressed="true"] .ic { color: var(--accent); background: var(--raised); }
  .mode[aria-pressed="true"] .ic.auto { animation: sweep 1.4s var(--ease) 1; }
  .mode[aria-pressed="true"] .ic.on { transform: rotate(-20deg) scale(1.08); }
  @keyframes sweep { 50% { transform: rotate(180deg); } 100% { transform: rotate(360deg); } }

  .engine { max-width: 900px; padding: 12px 0; border-top: 1px solid var(--rule); }
  .eh { display: flex; align-items: center; gap: 12px; }
  .swatch { width: 10px; height: 10px; border-radius: 3px; flex: none; }
  .en b { display: block; font-weight: 400; font-size: 15px; }
  .en small { font-size: 12.5px; color: var(--ink-3); }
  .tag { font-size: 11.5px; padding: 2px 8px; border-radius: 999px; background: var(--accent-soft); color: var(--accent); }
  .push { flex: 1; }
  .link { font-size: 13px; color: var(--accent); }
  .key { display: grid; grid-template-columns: 150px 1fr 170px auto; align-items: center; gap: 16px; padding: 8px 0 2px 22px; font-size: 13.5px; }
  .kn { color: var(--ink-2); }
  .kb { height: 6px; border-radius: 3px; background: var(--rule); overflow: hidden; }
  .kb i { display: block; height: 100%; border-radius: 3px; transition: width 520ms var(--spring); }
  .mono { font-size: 12px; color: var(--ink-3); text-align: right; }
  .prob { grid-column: span 2; color: var(--accent); font-size: 12.5px; }
  .add { display: flex; gap: 8px; padding: 10px 0 0 22px; }
  .add .field { flex: 1; width: auto; }
  .msg { margin: 6px 0 0 22px; font-size: 13px; color: var(--sage); }
  .msg.bad { color: var(--accent); }
  @media (max-width: 900px) { .modes { grid-template-columns: 1fr; } .key { grid-template-columns: 1fr auto auto; } .kb { display: none; } }
  @media (prefers-reduced-motion: reduce) { .notches i.drop, .mode .ic { animation: none !important; transition: none; } }
</style>
