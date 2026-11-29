<!--
  Usage: what OSCAR has spent of each free allowance, in the units the provider limits.
  Every figure says where it came from: measured (the provider said), counted (OSCAR's own
  ledger) or estimated (characters ÷ 4). A bar appears only where a real limit is known.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { ModelUsage, ProviderUsage } from "../../lib/types";
  import Pool from "./Pool.svelte";

  const endpoints = new Set(["openrouter", "ollama", "tavily"]);
  let now = $state(Date.now());
  let loadedAt = $state(Date.now());
  let refreshing = $state<string | null>(null);
  let problem = $state<Record<string, string>>({});
  $effect(() => {
    void app.loadUsage().then(() => (loadedAt = Date.now()));
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
  const shown = $derived(app.usage.filter((p) => p.keys.some((k) => k.models.length || k.cooldownSeconds) || p.report));
  const left = (seconds: number | null) => (seconds ? Math.max(0, seconds - Math.floor((now - loadedAt) / 1000)) : 0);
  const clock = (s: number) => (s >= 3600 ? `${Math.floor(s / 3600)} h ${Math.floor((s % 3600) / 60)} m` : s >= 60 ? `${Math.floor(s / 60)} m ${s % 60} s` : `${s} s`);
  /** A key loaded from the environment shows as "Groq key 1", never its variable name. */
  const keyName = (p: ProviderUsage, nickname: string, i: number) =>
    /^[A-Z0-9_]+$/.test(nickname) ? `${p.name.replace(/\s*Cloud$/, "")} key ${nickname.match(/_(\d+)$/)?.[1] ?? i + 1}` : nickname;
  const short = (n: number) => (n >= 10000 ? `${(n / 1000).toFixed(n >= 100000 ? 0 : 1)}k` : `${n}`);

  /** The one bar a model gets: the provider's own figure first, then a documented limit. */
  function meter(m: ModelUsage): { used: number; limit: number; unit: string; source: string } | null {
    const r = m.reported;
    if (r?.requests_limit && r.requests_left !== null) return { used: r.requests_limit - r.requests_left, limit: r.requests_limit, unit: "requests", source: "measured" };
    if (r?.tokens_limit && r.tokens_left !== null) return { used: r.tokens_limit - r.tokens_left, limit: r.tokens_limit, unit: "tokens", source: "measured" };
    if (m.minute_limit) return { used: m.minute, limit: m.minute_limit, unit: "requests this minute", source: "counted" };
    return null;
  }
  /** A provider-wide daily allowance the provider reports itself (OpenRouter's free-model requests). */
  function daily(report: Record<string, any> | null): { used: number; limit: number } | null {
    const d = report?.key?.data?.free_model_daily_requests;
    return d && typeof d.limit === "number" && typeof d.remaining === "number" ? { used: d.used ?? d.limit - d.remaining, limit: d.limit } : null;
  }
  function figures(report: Record<string, any> | null): [string, string][] {
    if (!report || daily(report)) return [];
    const out: [string, string][] = [];
    const walk = (prefix: string, v: any) => {
      if (out.length >= 6 || v === null) return;
      if (typeof v === "object" && !Array.isArray(v)) for (const [k, x] of Object.entries(v)) walk(prefix ? `${prefix} ${k}` : k, x);
      else if (typeof v === "number" || typeof v === "boolean") out.push([prefix.replace(/_/g, " "), String(v)]);
    };
    const { fetched: _, measured: __, ...rest } = report;
    walk("", rest);
    return out;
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
</script>

<h2>Usage</h2>
<p class="lede">What OSCAR has used of each free allowance today. A key that runs out rests until its limit resets, and the next model in line answers.</p>

<Pool />

{#if !shown.length}
  <p class="empty">Nothing used yet. Each request you send appears here.</p>
{/if}

{#each shown as p (p.provider)}
  {@const day = daily(p.report)}
  <section class="group shelf">
    <header>
      <h3>{p.name}</h3>
      {#if endpoints.has(p.provider)}
        <button class="btn" onclick={() => refresh(p)} disabled={refreshing === p.provider}>{refreshing === p.provider ? "Asking…" : "Ask provider"}</button>
      {/if}
    </header>
    <p class="how">{p.mechanism}</p>
    {#if problem[p.provider]}<p class="bad">{problem[p.provider]}</p>{/if}
    {#if day}
      <div class="model allowance">
        <span class="name">Free requests today</span>
        <div class="gauge">
          <i class="track" title="{day.used} of {day.limit} requests"><i class="fill" class:full={day.used >= day.limit} style="width: {Math.min(100, (day.used / day.limit) * 100)}%"></i></i>
          <small><span class="mono">{day.used} / {day.limit}</span> requests · measured, {new Date((p.report?.fetched ?? 0) * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })}</small>
        </div>
        <span class="tokens"><small>shared by every :free model</small></span>
        <span class="state"></span>
      </div>
    {:else if figures(p.report).length}
      <dl class="report">
        {#each figures(p.report) as [k, v]}<div><dt>{k}</dt><dd class="mono">{v}</dd></div>{/each}
        <div><dt>source</dt><dd>measured, {new Date((p.report?.fetched ?? 0) * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })}</dd></div>
      </dl>
    {/if}
    {#each p.keys as k, i (k.id)}
      {#if k.models.length || k.cooldownSeconds}
        {#if p.keys.length > 1 || k.cooldownSeconds}
          <div class="key">
            <span>{keyName(p, k.nickname, i)}</span>
            {#if k.rejected}<span class="bad">key refused</span>
            {:else if left(k.cooldownSeconds)}<span class="rest mono">resting {clock(left(k.cooldownSeconds))}</span>{/if}
          </div>
        {/if}
        {#each k.models as m (m.model)}
          {@const bar = meter(m)}
          <div class="model">
            <span class="name mono" title={m.model}>{m.model.replace(/^[^:]+::/, "")}</span>
            <div class="gauge">
              {#if bar}
                <i class="track" title="{bar.used} of {bar.limit} {bar.unit}"><i class="fill" class:full={bar.used >= bar.limit} style="width: {Math.min(100, (bar.used / bar.limit) * 100)}%"></i></i>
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

<style>
  .empty { color: var(--ink-3); }
  .shelf header { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .shelf h3 { margin: 0; font-weight: 400; font-size: 15px; }
  .how { margin: 2px 0 10px; font-size: 12.5px; color: var(--ink-3); max-width: 620px; }
  .bad { color: var(--accent); font-size: 13px; }
  .report { display: flex; flex-wrap: wrap; gap: 6px 22px; margin: 0 0 10px; padding: 10px 12px; border-radius: 10px; background: var(--sunk); }
  .report div { display: grid; }
  .report dt { font-size: 11.5px; color: var(--ink-3); }
  .report dd { margin: 0; font-size: 13px; }
  .key { display: flex; gap: 12px; align-items: baseline; padding: 10px 0 2px; font-size: 13px; color: var(--ink-2); }
  .model { display: grid; grid-template-columns: minmax(140px, 1.1fr) minmax(160px, 1.4fr) 150px 120px; align-items: center; gap: 18px; padding: 11px 0; border-top: 1px solid var(--rule); }
  .model:last-child { border-bottom: 1px solid var(--rule); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .allowance .name { font-size: 13px; color: var(--ink-2); }
  .gauge { display: grid; gap: 5px; }
  .track { display: block; height: 6px; border-radius: 3px; background: var(--rule); overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 3px; background: var(--sage); transition: width var(--mid) var(--ease); }
  .fill.full { background: var(--accent-fill); }
  small { font-size: 12px; color: var(--ink-3); }
  .tokens { display: grid; font-size: 12.5px; }
  .state { justify-self: end; font-size: 12px; color: var(--ink-3); }
  .rest { color: var(--warn); font-size: 12px; }
  @media (max-width: 860px) {
    .model { grid-template-columns: 1fr auto; gap: 8px 18px; }
    .name { grid-column: 1 / -1; }
    .gauge { grid-column: 1 / -1; }
    .state { justify-self: end; }
  }
  @media (prefers-reduced-motion: reduce) { .fill { transition: none; } }
</style>
