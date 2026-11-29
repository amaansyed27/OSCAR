<!--
  Usage and limits. The hero is today at a glance: what's left of the free pool, what paid keys
  have spent against the owner's limits, and requests sent. Then the limits themselves, which
  hold for free and paid alike. Then where it went: the pool by model, each provider's own
  figures (folded), and the last days.
  Every figure says where it came from: measured (the provider said), counted (OSCAR's own
  ledger) or estimated (characters ÷ 4).
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Limits, ModelUsage, ProviderUsage } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import Pool from "./Pool.svelte";

  const endpoints = new Set(["openrouter", "ollama", "tavily"]);
  let now = $state(Date.now());
  let loadedAt = $state(Date.now());
  let refreshing = $state<string | null>(null);
  let problem = $state<Record<string, string>>({});
  let showModels = $state(false);
  let error = $state("");
  $effect(() => {
    void app.loadUsage().then(() => (loadedAt = Date.now()));
    void app.loadPool();
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  const s = $derived(app.settings!);
  const lim = $derived<Limits>(s.limits);
  const spend = $derived(app.pool?.spending);
  const share = $derived(app.pool?.pool.fraction ?? null);
  const paid = $derived((spend?.paidKeys ?? 0) > 0 || (spend?.month ?? 0) > 0);
  const tightest = $derived.by(() => {
    if (!spend) return null;
    const opts = [
      lim.day_dollars !== null ? { used: spend.today, cap: lim.day_dollars, when: "today" } : null,
      lim.month_dollars !== null ? { used: spend.month, cap: lim.month_dollars, when: "this month" } : null,
    ].filter((x) => x !== null);
    return opts.sort((a, b) => b.used / (b.cap || 1e-9) - a.used / (a.cap || 1e-9))[0] ?? null;
  });

  const usd = (n: number) => `$${n < 10 ? n.toFixed(2) : n.toFixed(0)}`;
  const shown = $derived(app.usage.filter((p) => p.keys.some((k) => k.models.length || k.cooldownSeconds) || p.report));
  const left = (seconds: number | null) => (seconds ? Math.max(0, seconds - Math.floor((now - loadedAt) / 1000)) : 0);
  const clock = (n: number) => (n >= 3600 ? `${Math.floor(n / 3600)} h ${Math.floor((n % 3600) / 60)} m` : n >= 60 ? `${Math.floor(n / 60)} m ${n % 60} s` : `${n} s`);
  const keyName = (p: ProviderUsage, nickname: string, i: number) =>
    /^[A-Z0-9_]+$/.test(nickname) ? `${p.name.replace(/\s*Cloud$/, "")} key ${nickname.match(/_(\d+)$/)?.[1] ?? i + 1}` : nickname;
  const short = (n: number) => (n >= 10000 ? `${(n / 1000).toFixed(n >= 100000 ? 0 : 1)}k` : `${n}`);

  async function setLimits(patch: Partial<Limits>) {
    error = "";
    try {
      await app.choose({ limits: { ...lim, ...patch } });
      await app.loadPool();
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function set(patch: Parameters<typeof app.choose>[0]) {
    error = "";
    await app.choose(patch).catch((e) => (error = (e as Error).message));
  }
  /** An empty box is no limit; anything else must be a number. */
  function amount(text: string, whole = false): number | null | undefined {
    const t = text.trim().replace(/^\$/, "").replace(/,/g, "");
    if (!t) return null;
    const n = Number(t);
    if (!Number.isFinite(n) || n < 0) return undefined;
    return whole ? Math.round(n) : n;
  }
  function onAmount(e: Event, key: "day_dollars" | "month_dollars" | "day_requests") {
    const v = amount((e.target as HTMLInputElement).value, key === "day_requests");
    if (v === undefined) return void (error = "Use a number, or leave it empty for no limit.");
    void setLimits({ [key]: v });
  }

  function meter(m: ModelUsage): { used: number; limit: number; unit: string; source: string } | null {
    const r = m.reported;
    if (r?.requests_limit && r.requests_left !== null) return { used: r.requests_limit - r.requests_left, limit: r.requests_limit, unit: "requests", source: "measured" };
    if (r?.tokens_limit && r.tokens_left !== null) return { used: r.tokens_limit - r.tokens_left, limit: r.tokens_limit, unit: "tokens", source: "measured" };
    if (m.minute_limit) return { used: m.minute, limit: m.minute_limit, unit: "requests this minute", source: "counted" };
    return null;
  }
  function daily(report: Record<string, any> | null): { used: number; limit: number } | null {
    const d = report?.key?.data?.free_model_daily_requests;
    return d && typeof d.limit === "number" && typeof d.remaining === "number" ? { used: d.used ?? d.limit - d.remaining, limit: d.limit } : null;
  }
  async function refresh(p: ProviderUsage) {
    refreshing = p.provider;
    delete problem[p.provider];
    try {
      await app.call("refreshUsage", p.provider);
      await app.loadUsage();
      loadedAt = Date.now();
    } catch (e) {
      problem[p.provider] = (e as Error).message;
    } finally {
      refreshing = null;
    }
  }
  const keeps = [0, 15, 30, 50];
  const credits = ["0", "1", "2", "3"];
</script>

<h2>Usage and limits</h2>
<p class="lede">What OSCAR has used today, and how far you let it go.</p>

<div class="hero today">
  <div class="cell">
    <small>Free pool</small>
    {#if share === null}
      <span class="big">—</span><span class="sub">No provider reports what's left</span>
    {:else}
      <span class="big" class:low={share < lim.keep_for_chat / 100}>{Math.round(share * 100)}%<em> left</em></span>
      <span class="bar"><i class:low={share < lim.keep_for_chat / 100} style:width="{share * 100}%"></i></span>
      <span class="sub">{app.pool!.pool.left.toLocaleString()} of {app.pool!.pool.limit.toLocaleString()} free requests</span>
    {/if}
  </div>
  <div class="cell">
    <small>Spent</small>
    {#if !paid}
      <span class="big">$0</span><span class="sub">Every key is on a free account</span>
    {:else if spend}
      <span class="big" class:low={tightest !== null && spend.today >= (tightest?.cap ?? Infinity)}>{usd(spend.today)}<em> today</em></span>
      {#if tightest}
        <span class="bar"><i class:low={tightest.used >= tightest.cap} style:width="{Math.min(100, (tightest.used / (tightest.cap || 1e-9)) * 100)}%"></i></span>
        <span class="sub">{usd(tightest.used)} of {usd(tightest.cap)} {tightest.when}{spend.unpriced ? " · at least" : ""}</span>
      {:else}
        <span class="sub">{usd(spend.month)} this month · no limit set</span>
      {/if}
    {/if}
  </div>
  <div class="cell">
    <small>Requests today</small>
    <span class="big">{spend?.requestsToday ?? 0}{#if lim.day_requests !== null}<em> of {lim.day_requests}</em>{/if}</span>
    {#if lim.day_requests}
      <span class="bar"><i class:low={(spend?.requestsToday ?? 0) >= lim.day_requests} style:width="{Math.min(100, ((spend?.requestsToday ?? 0) / lim.day_requests) * 100)}%"></i></span>
    {/if}
    <span class="sub">counted</span>
  </div>
</div>

<div class="group">
  <h3>Your limits</h3>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
  <div class="line">
    <div class="what"><b>Spend a day</b>{#if !paid}<span>Applies once a key has credit</span>{/if}</div>
    <label class="unit">$ <input class="field mono" inputmode="decimal" placeholder="no limit" value={lim.day_dollars ?? ""} onchange={(e) => onAmount(e, "day_dollars")} aria-label="Spending limit a day, in dollars" /></label>
  </div>
  <div class="line">
    <div class="what"><b>Spend a month</b></div>
    <label class="unit">$ <input class="field mono" inputmode="decimal" placeholder="no limit" value={lim.month_dollars ?? ""} onchange={(e) => onAmount(e, "month_dollars")} aria-label="Spending limit a month, in dollars" /></label>
  </div>
  <div class="line">
    <div class="what"><b>Most one answer may cost</b><span>Empty uses free models only</span></div>
    <label class="unit">$ <input class="field mono" inputmode="decimal" placeholder="free only" value={s.spending_ceiling} onchange={(e) => set({ spending_ceiling: (e.target as HTMLInputElement).value.trim().replace(/^\$/, "") })} aria-label="Most one answer may cost, in dollars" /></label>
  </div>
  <div class="line">
    <div class="what"><b>At a spending limit</b></div>
    <div class="seg" role="group" aria-label="At a spending limit">
      <button aria-pressed={lim.at_limit === "free"} onclick={() => setLimits({ at_limit: "free" })}>Use free models</button>
      <button aria-pressed={lim.at_limit === "stop"} onclick={() => setLimits({ at_limit: "stop" })}>Stop</button>
    </div>
  </div>
  <div class="line">
    <div class="what"><b>Requests a day</b><span>Free and paid, every model</span></div>
    <label class="unit"><input class="field mono" inputmode="numeric" placeholder="no limit" value={lim.day_requests ?? ""} onchange={(e) => onAmount(e, "day_requests")} aria-label="Requests a day" /></label>
  </div>
  <div class="line">
    <div class="what"><b>Keep for conversation</b><span>Automations wait below this much of the free pool</span></div>
    <div class="seg" role="group" aria-label="Free pool kept for conversation">
      {#each keeps as k}<button aria-pressed={lim.keep_for_chat === k} onclick={() => setLimits({ keep_for_chat: k })}>{k}%</button>{/each}
    </div>
  </div>
  <div class="line">
    <div class="what"><b>Background learning</b><span>Tokens a day for tidying memory</span></div>
    <label class="unit"><input class="field mono" inputmode="numeric" value={s.background_daily_tokens} onchange={(e) => { const v = amount((e.target as HTMLInputElement).value, true); if (v !== undefined && v !== null) void set({ background_daily_tokens: v }); else error = "Use a number of tokens."; }} aria-label="Background learning tokens a day" /> tokens</label>
  </div>
  <div class="line">
    <div class="what"><b>Paid search credits an answer</b><span>0 keeps search on the free allowance</span></div>
    <div class="seg" role="group" aria-label="Paid search credits an answer">
      {#each credits as c}<button aria-pressed={(s.search_paid_credits || "0") === c} onclick={() => set({ search_paid_credits: c })}>{c}</button>{/each}
    </div>
  </div>
</div>

<Pool />

{#if shown.length}
  <div class="group">
    <button class="fold" aria-expanded={showModels} onclick={() => (showModels = !showModels)}>
      <Icon name={showModels ? "down" : "chevron"} size={15} />Each provider and model · {shown.length} {shown.length === 1 ? "provider" : "providers"}
    </button>
    {#if showModels}
      {#each shown as p (p.provider)}
        {@const day = daily(p.report)}
        <section class="shelf">
          <header>
            <h4>{p.name}</h4>
            {#if endpoints.has(p.provider)}
              <button class="link" onclick={() => refresh(p)} disabled={refreshing === p.provider}>{refreshing === p.provider ? "Asking…" : "Ask provider"}</button>
            {/if}
          </header>
          <p class="how">{p.mechanism}</p>
          {#if problem[p.provider]}<p class="err">{problem[p.provider]}</p>{/if}
          {#if day}
            <div class="model">
              <span class="name">Free requests today</span>
              <div class="gauge">
                <i class="track"><i class="fill" class:full={day.used >= day.limit} style="width: {Math.min(100, (day.used / day.limit) * 100)}%"></i></i>
                <small><span class="mono">{day.used} / {day.limit}</span> · measured</small>
              </div>
              <span class="tokens"><small>shared by every :free model</small></span>
              <span class="state"></span>
            </div>
          {/if}
          {#each p.keys as k, i (k.id)}
            {#if k.models.length || k.cooldownSeconds}
              {#if p.keys.length > 1 || k.cooldownSeconds}
                <div class="key">
                  <span>{keyName(p, k.nickname, i)}</span>
                  {#if k.rejected}<span class="err">key refused</span>
                  {:else if left(k.cooldownSeconds)}<span class="rest mono">resting {clock(left(k.cooldownSeconds))}</span>{/if}
                </div>
              {/if}
              {#each k.models as m (m.model)}
                {@const bar = meter(m)}
                <div class="model">
                  <span class="name mono" title={m.model}>{m.model.replace(/^[^:]+::/, "")}</span>
                  <div class="gauge">
                    {#if bar}
                      <i class="track"><i class="fill" class:full={bar.used >= bar.limit} style="width: {Math.min(100, (bar.used / bar.limit) * 100)}%"></i></i>
                      <small><span class="mono">{short(bar.used)} / {short(bar.limit)}</span> {bar.unit} · {bar.source}</small>
                    {:else}
                      <small><span class="mono">{m.day}</span> {m.day === 1 ? "request" : "requests"} today · counted</small>
                    {/if}
                  </div>
                  <span class="tokens">
                    <span class="mono">{short(m.tokens_in_today)} in · {short(m.tokens_out_today)} out</span>
                    <small>{m.tokens_measured ? "measured" : "estimated"}</small>
                  </span>
                  <span class="state">
                    {#if left(m.cooldown_seconds)}<span class="rest mono">resting {clock(left(m.cooldown_seconds))}</span>
                    {:else if m.limited_today}<span class="mono">{m.limited_today}× limited</span>{/if}
                  </span>
                </div>
              {/each}
            {/if}
          {/each}
        </section>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .hero.today { display: grid; align-items: start; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0; padding: 20px 0; }
  .cell { display: grid; align-content: start; gap: 6px; padding: 0 24px; min-width: 0; }
  .cell + .cell { border-left: 1px solid var(--rule-2); }
  .cell small { font-size: 12px; color: var(--ink-3); }
  .cell .big { font-size: 32px; }
  .big.low { color: var(--accent); }
  .sub { font-size: 12.5px; color: var(--ink-3); }
  .bar { display: block; height: 6px; border-radius: 3px; background: var(--rule-2); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: 3px; background: var(--sage); transition: width var(--mid) var(--ease); }
  .bar i.low { background: var(--accent-fill); }
  .err { margin: 0 0 8px; color: var(--accent); font-size: 13px; }
  .link { font-size: 13px; color: var(--accent); }
  .shelf { margin-top: 14px; }
  .shelf header { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
  h4 { margin: 0; font-weight: 400; font-size: 14.5px; }
  .how { margin: 2px 0 8px; font-size: 12.5px; color: var(--ink-3); max-width: 620px; }
  .key { display: flex; gap: 12px; align-items: baseline; padding: 10px 0 2px; font-size: 13px; color: var(--ink-2); }
  .model { display: grid; grid-template-columns: minmax(140px, 1.1fr) minmax(160px, 1.4fr) 150px 120px; align-items: center; gap: 18px; padding: 10px 0; border-top: 1px solid var(--rule); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .gauge { display: grid; gap: 5px; }
  .track { display: block; height: 6px; border-radius: 3px; background: var(--rule); overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 3px; background: var(--sage); }
  .fill.full { background: var(--accent-fill); }
  small { font-size: 12px; color: var(--ink-3); }
  .tokens { display: grid; font-size: 12.5px; }
  .state { justify-self: end; font-size: 12px; color: var(--ink-3); }
  .rest { color: var(--warn); font-size: 12px; }
  @media (max-width: 860px) {
    .hero.today { grid-template-columns: 1fr; gap: 18px; }
    .cell + .cell { border-left: 0; }
    .model { grid-template-columns: 1fr auto; gap: 8px 18px; }
    .name, .gauge { grid-column: 1 / -1; }
  }
  @media (prefers-reduced-motion: reduce) { .bar i { transition: none; } }
</style>
