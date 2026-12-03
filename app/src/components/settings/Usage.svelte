<!--
  Usage and limits, kept simple. Today: one sentence, then at most three bars (free pool, spent
  today, this month) made of provider colours; click a bar and it unstacks into its providers.
  Then the three limits that matter for this owner, with the rest folded. History: the last 7
  or 30 days as stacked columns, the models that answered most, and where it went.
  Limits: pick providers, and each shows its enabled models against requests and tokens per
  minute and per day (Cloudflare: neurons). A limit is the provider's own header, or its docs
  with the date they were read, or "not published". Nothing is guessed.
  Every figure says where it came from: measured (the provider said) or counted (OSCAR's ledger).
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Limits, ModelUsage, ProviderUsage } from "../../lib/types";
  import { colorOf, nameOf } from "../../lib/colors";
  import { poolParts, spendParts, usd } from "../../lib/usage";
  import Icon from "../Icon.svelte";
  import Stack from "./Stack.svelte";

  const endpoints = new Set(["openrouter", "ollama"]);
  let tab = $state<"today" | "limits" | "history">("today");
  let chosen = $state<string[] | null>(null);
  let allRows = $state<Record<string, boolean>>({});
  let span = $state<7 | 30>(7);
  let now = $state(Date.now());
  let loadedAt = $state(Date.now());
  let refreshing = $state<string | null>(null);
  let problem = $state<Record<string, string>>({});
  let showModels = $state(false);
  let moreLimits = $state(false);
  let openBar = $state({ pool: false, today: false, month: false });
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
  const keep = $derived(lim.keep_for_chat / 100);
  const pool = $derived(poolParts());
  const today = $derived(spendParts("today", lim.day_dollars));
  const month = $derived(spendParts("month", lim.month_dollars));
  const requests = $derived(spend?.requestsToday ?? 0);

  // One sentence: the state of today, in words.
  const status = $derived.by(() => {
    if (!app.pool) return "Reading today's usage…";
    if (paid && lim.day_dollars !== null && (spend?.today ?? 0) >= lim.day_dollars)
      return lim.at_limit === "stop" ? "You've reached today's spending limit, so OSCAR has stopped." : "Today's spending limit is reached. OSCAR is answering with free models.";
    if (lim.day_requests !== null && requests >= lim.day_requests) return `All ${lim.day_requests} requests for today are used.`;
    if (share !== null && share < keep) return `Running low: ${Math.round(share * 100)}% of today's free pool is left, so automations wait and conversation goes first.`;
    if (paid && spend) return `${usd(spend.today)} spent today${lim.day_dollars !== null ? `, ${usd(Math.max(0, lim.day_dollars - spend.today))} under your limit` : ""}, and ${share !== null ? `${Math.round(share * 100)}% of the free pool left` : `${requests} requests`}.`;
    if (share !== null) return `Plenty left: ${Math.round(share * 100)}% of today's free pool, after ${requests} ${requests === 1 ? "request" : "requests"}.`;
    return requests ? `${requests} requests today. No provider in the pool reports what's left.` : "Nothing used yet today.";
  });

  // History: the last `span` days, oldest first, with gaps for quiet days.
  const days = $derived.by(() => {
    const byDay = new Map((app.pool?.history ?? []).map((d) => [d.day, d]));
    return Array.from({ length: span }, (_, i) => {
      const date = new Date(Date.now() - (span - 1 - i) * 864e5);
      const key = date.toISOString().slice(0, 10);
      return { key, date, row: byDay.get(key) };
    });
  });
  const peak = $derived(Math.max(1, ...days.map((d) => d.row?.requests ?? 0)));
  const sum = $derived(days.reduce((a, d) => a + (d.row?.requests ?? 0), 0));
  const auto = $derived(days.reduce((a, d) => a + (d.row?.automationRequests ?? 0), 0));
  const busiest = $derived(days.reduce((a, d) => ((d.row?.requests ?? 0) > (a?.row?.requests ?? 0) ? d : a), days[0]));
  const legend = $derived([...new Set(days.flatMap((d) => Object.keys(d.row?.providers ?? {})))]);
  const top = $derived(app.pool?.breakdown?.topModels ?? []);
  const topPeak = $derived(Math.max(1, ...top.map((m) => m.requests)));
  const modelName = (id: string) => app.models.find((m) => m.id === id)?.name ?? id.replace(/^[^:]+::/, "");
  const dayLabel = (d: Date) => d.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" });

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

  // Each provider and model, folded at the bottom: the provider's own figures where it has them.
  const shown = $derived(app.usage.filter((p) => !["tavily", "brave", "exa"].includes(p.provider) && (p.keys.some((k) => k.models.length || k.cooldownSeconds) || p.report)));
  const left = (seconds: number | null) => (seconds ? Math.max(0, seconds - Math.floor((now - loadedAt) / 1000)) : 0);
  const clock = (n: number) => (n >= 3600 ? `${Math.floor(n / 3600)} h ${Math.floor((n % 3600) / 60)} m` : n >= 60 ? `${Math.floor(n / 60)} m ${n % 60} s` : `${n} s`);
  const keyName = (p: ProviderUsage, nickname: string, i: number) =>
    /^[A-Z0-9_]+$/.test(nickname) ? `${p.name.replace(/\s*Cloud$/, "")} key ${nickname.match(/_(\d+)$/)?.[1] ?? i + 1}` : nickname;
  const short = (n: number) => (n >= 1000 ? `${Number((n / 1000).toFixed(n >= 100000 ? 0 : 1))}k` : `${n}`);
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

  // Limits: providers with models switched on; the ones in use today are chosen first.
  const limited = $derived(app.usage.filter((p) => p.limits?.models.length));
  const picked = $derived(chosen ?? limited.filter((p) => p.limits.models.some((m) => m.active)).map((p) => p.provider).slice(0, 2));
  const pick = (id: string) => (chosen = picked.includes(id) ? picked.filter((x) => x !== id) : [...picked, id]);
  const windows = [["rpm", "Requests / min"], ["rpd", "Requests / day"], ["tpm", "Tokens / min"], ["tpd", "Tokens / day"]] as const;
  const read = (date: string) => new Date(`${date}T00:00:00`).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
</script>

{#snippet dollars(label: string, hint: string, key: "day_dollars" | "month_dollars")}
  <div class="line">
    <div class="what"><b>{label}</b>{#if hint}<span>{hint}</span>{/if}</div>
    <label class="unit">$ <input class="field mono" inputmode="decimal" placeholder="no limit" value={lim[key] ?? ""} onchange={(e) => onAmount(e, key)} aria-label="{label}, in dollars" /></label>
  </div>
{/snippet}
{#snippet atLimit()}
  <div class="line">
    <div class="what"><b>At a spending limit</b></div>
    <div class="seg" role="group" aria-label="At a spending limit">
      <button aria-pressed={lim.at_limit === "free"} onclick={() => setLimits({ at_limit: "free" })}>Use free models</button>
      <button aria-pressed={lim.at_limit === "stop"} onclick={() => setLimits({ at_limit: "stop" })}>Stop</button>
    </div>
  </div>
{/snippet}
{#snippet perAnswer()}
  <div class="line">
    <div class="what"><b>Most one answer may cost</b><span>Empty uses free models only</span></div>
    <label class="unit">$ <input class="field mono" inputmode="decimal" placeholder="free only" value={s.spending_ceiling} onchange={(e) => set({ spending_ceiling: (e.target as HTMLInputElement).value.trim().replace(/^\$/, "") })} aria-label="Most one answer may cost, in dollars" /></label>
  </div>
{/snippet}
{#snippet dayRequests()}
  <div class="line">
    <div class="what"><b>Requests a day</b><span>Free and paid, every model</span></div>
    <label class="unit"><input class="field mono" inputmode="numeric" placeholder="no limit" value={lim.day_requests ?? ""} onchange={(e) => onAmount(e, "day_requests")} aria-label="Requests a day" /></label>
  </div>
{/snippet}
{#snippet keepForChat()}
  <div class="line">
    <div class="what"><b>Keep for conversation</b><span>Automations wait below this much of the free pool</span></div>
    <div class="seg" role="group" aria-label="Free pool kept for conversation">
      {#each keeps as k}<button aria-pressed={lim.keep_for_chat === k} onclick={() => setLimits({ keep_for_chat: k })}>{k}%</button>{/each}
    </div>
  </div>
{/snippet}
{#snippet background()}
  <div class="line">
    <div class="what"><b>Background learning</b><span>Tokens a day for tidying memory</span></div>
    <label class="unit"><input class="field mono" inputmode="numeric" value={s.background_daily_tokens} onchange={(e) => { const v = amount((e.target as HTMLInputElement).value, true); if (v !== undefined && v !== null) void set({ background_daily_tokens: v }); else error = "Use a number of tokens."; }} aria-label="Background learning tokens a day" /> tokens</label>
  </div>
{/snippet}

<header class="top">
  <div>
    <h2>Usage and limits</h2>
    <p class="say" class:low={share !== null && share < keep}>{status}</p>
  </div>
  <div class="seg" role="group" aria-label="Usage view">
    <button aria-pressed={tab === "today"} onclick={() => (tab = "today")}>Today</button>
    <button aria-pressed={tab === "limits"} onclick={() => (tab = "limits")}>Limits</button>
    <button aria-pressed={tab === "history"} onclick={() => (tab = "history")}>History</button>
  </div>
</header>

{#if tab === "today"}
  <div class="group bars">
    <Stack
      title="Free pool" sub="what providers say is left today"
      value={share === null ? "—" : `${Math.round(share * 100)}%`} valueSub={share === null ? "not reported" : "left"}
      parts={pool.parts} total={pool.total} low={share !== null && share < keep} bind:open={openBar.pool}
    />
    {#if paid}
      <Stack
        title="Spent today" sub={lim.day_dollars !== null ? `of your ${usd(lim.day_dollars)} limit` : "no day limit"}
        value={usd(spend?.today ?? 0)} valueSub={spend?.unpriced ? "at least" : ""}
        parts={today.parts} total={today.total} low={lim.day_dollars !== null && today.used >= lim.day_dollars} bind:open={openBar.today} empty="Nothing spent yet today."
      />
      <Stack
        title="This month" sub={lim.month_dollars !== null ? `of your ${usd(lim.month_dollars)} limit` : "no month limit"}
        value={usd(spend?.month ?? 0)} valueSub={spend?.unpriced ? "at least" : ""}
        parts={month.parts} total={month.total} low={lim.month_dollars !== null && month.used >= lim.month_dollars} bind:open={openBar.month}
      />
    {:else}
      <div class="free">
        <b>$0</b><span>Every key is on a free account, so nothing can be spent.</span>
      </div>
    {/if}
  </div>

  <div class="group">
    <h3>Your limits</h3>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#if paid}
      {@render dollars("Spend a day", "", "day_dollars")}
      {@render dollars("Spend a month", "", "month_dollars")}
      {@render atLimit()}
    {:else}
      {@render dayRequests()}
      {@render keepForChat()}
      {@render background()}
    {/if}
    <button class="fold" aria-expanded={moreLimits} onclick={() => (moreLimits = !moreLimits)}>
      <Icon name={moreLimits ? "down" : "chevron"} size={15} />{moreLimits ? "Fewer limits" : paid ? "More limits" : "Spending limits, for when a key has credit"}
    </button>
    {#if moreLimits}
      <div class="more">
        {#if paid}
          {@render perAnswer()}
          {@render dayRequests()}
          {@render keepForChat()}
          {@render background()}
        {:else}
          {@render dollars("Spend a day", "Applies once a key has credit", "day_dollars")}
          {@render dollars("Spend a month", "", "month_dollars")}
          {@render perAnswer()}
          {@render atLimit()}
        {/if}
      </div>
    {/if}
  </div>

  {#if shown.length}
    <div class="group">
      <button class="fold" aria-expanded={showModels} onclick={() => (showModels = !showModels)}>
        <Icon name={showModels ? "down" : "chevron"} size={15} />Every key and model · {shown.length} {shown.length === 1 ? "provider" : "providers"}
      </button>
      {#if showModels}
        {#each shown as p (p.provider)}
          {@const day = daily(p.report)}
          <section class="shelf">
            <header>
              <h4><i class="dot" style:background={colorOf(p.provider)}></i>{p.name}</h4>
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
                  <i class="track"><i class="fill" class:full={day.used >= day.limit} style:background={colorOf(p.provider)} style="width: {Math.min(100, (day.used / day.limit) * 100)}%"></i></i>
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
                        <i class="track"><i class="fill" class:full={bar.used >= bar.limit} style:background={colorOf(p.provider)} style="width: {Math.min(100, (bar.used / bar.limit) * 100)}%"></i></i>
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
{:else if tab === "limits"}
  <div class="chips" role="group" aria-label="Providers shown">
    {#each limited as p (p.provider)}
      <button class="chip" aria-pressed={picked.includes(p.provider)} onclick={() => pick(p.provider)}><i class="dot" style:background={colorOf(p.provider)}></i>{p.name}</button>
    {:else}
      <p class="quiet">No provider has models switched on yet.</p>
    {/each}
  </div>
  {#each limited.filter((p) => picked.includes(p.provider)) as p (p.provider)}
    {@const L = p.limits}
    {@const cf = !!L.neurons}
    {@const docs = L.models.find((m) => m.docs)?.docs}
    {@const live = L.models.some((m) => Object.values(m.source).includes("headers"))}
    {@const rows = allRows[p.provider] ? L.models : L.models.slice(0, 8)}
    <section class="group lim">
      <header class="lh">
        <h3><i class="dot" style:background={colorOf(p.provider)}></i>{p.name}{#if L.key}<small>{keyName(p, L.key, 0)}</small>{/if}</h3>
        {#if L.neurons}
          {@const n = L.neurons}
          <div class="neur" title="Worked out from tokens and Cloudflare's published neuron rates">
            <i class="track"><i class="fill" class:full={n.used >= n.limit} style:background={colorOf(p.provider)} style="width: {Math.min(100, (n.used / n.limit) * 100)}%"></i></i>
            <small><span class="mono">{n.used.toLocaleString()} / {n.limit.toLocaleString()}</span> neurons today · estimated · resets {n.reset}</small>
          </div>
        {/if}
      </header>
      <div class="tbl" class:cf role="table" aria-label="{p.name} limits">
        <div class="tr th" role="row">
          <span role="columnheader">Model</span>
          {#if cf}<span role="columnheader">Neurons today</span><span role="columnheader">Per 1M in</span><span role="columnheader">Per 1M out</span>
          {:else}{#each windows as [, label]}<span role="columnheader">{label}</span>{/each}{/if}
        </div>
        {#each rows as m (m.id)}
          <div class="tr" class:idle={!m.active} role="row">
            <span class="name" title={m.note ?? m.id} role="cell">{m.name}</span>
            {#if cf}
              {#if m.neurons}
                <span class="mono" role="cell">{m.neurons.today.toLocaleString()}</span>
                <span class="mono" role="cell">{m.neurons.perMillionIn.toLocaleString()}</span>
                <span class="mono" role="cell">{m.neurons.perMillionOut.toLocaleString()}</span>
              {:else}
                <span role="cell" class="np">not published</span><span role="cell"></span><span role="cell"></span>
              {/if}
            {:else}
              {#each windows as [w] (w)}
                {@const lim = m.limit[w]}
                <span class="cell" role="cell">
                  <span class="mono">{short(m.used[w])}{#if lim !== null}<span class="of" class:hdr={m.source[w] === "headers"} title={m.source[w] === "headers" ? "From the provider's own headers" : "From the provider's docs"}> / {short(lim)}</span>{/if}</span>
                  {#if lim !== null}<i class="track"><i class="fill" class:full={m.used[w] >= lim} style:background={colorOf(p.provider)} style="width: {Math.min(100, (m.used[w] / lim) * 100)}%"></i></i>
                  {:else}<small class="np">not published</small>{/if}
                </span>
              {/each}
            {/if}
          </div>
        {/each}
      </div>
      {#if L.models.length > 8}
        <button class="fold" aria-expanded={!!allRows[p.provider]} onclick={() => (allRows[p.provider] = !allRows[p.provider])}>
          <Icon name={allRows[p.provider] ? "down" : "chevron"} size={15} />{allRows[p.provider] ? "Fewer models" : `${L.models.length - 8} more switched on`}
        </button>
      {/if}
      <p class="src">
        Use is {L.key ? "this key's" : "OSCAR's"} count today (UTC).
        {#if live}Limits in sage come from {p.name}'s own headers{docs ? "; the rest" : ""}{/if}{#if docs}{live ? "" : "Limits"} from <button class="link" onclick={() => app.openLink(docs.url)}>{p.name}'s docs</button>, read {read(docs.read)}{#if L.models.find((m) => m.docs)?.note}: {L.models.find((m) => m.docs)?.note}{/if}.{:else if !live}{p.name} publishes no limits for these models.{/if}
      </p>
    </section>
  {/each}
{:else}
  <div class="group hist">
    <div class="histhead">
      <div class="tot"><b>{sum.toLocaleString()}</b><span>requests in {span} days{#if busiest?.row}{` · busiest ${dayLabel(busiest.date)}`}{/if} · counted</span></div>
      <div class="seg" role="group" aria-label="Days shown">
        <button aria-pressed={span === 7} onclick={() => (span = 7)}>7 days</button>
        <button aria-pressed={span === 30} onclick={() => (span = 30)}>30 days</button>
      </div>
    </div>
    {#key span}
      <div class="cols" class:wide={span === 30} role="img" aria-label="Requests a day, by provider, over {span} days">
        {#each days as d, i (d.key)}
          {@const row = d.row}
          <div class="day" title="{dayLabel(d.date)}: {row?.requests ?? 0} requests{row?.automationRequests ? `, ${row.automationRequests} from automations` : ''}">
            <span class="col" style:height="{((row?.requests ?? 0) / peak) * 100}%" style:animation-delay="{i * (span === 7 ? 45 : 14)}ms">
              {#each Object.entries(row?.providers ?? {}) as [p, k] (p)}<i style:flex-grow={k} style:background={colorOf(p)}></i>{/each}
            </span>
            <small>{span === 7 ? d.date.toLocaleDateString(undefined, { weekday: "short" }) : i % 5 === 4 || i === span - 1 ? d.date.getDate() : ""}</small>
          </div>
        {/each}
      </div>
    {/key}
    <div class="legend">
      {#each legend as p (p)}<span><i class="dot" style:background={colorOf(p)}></i>{nameOf(p)}</span>{/each}
    </div>
  </div>

  <div class="split">
    <div class="group">
      <h3>Answered most · 30 days</h3>
      {#each top as m, i (m.model)}
        <div class="rank">
          <span class="nm"><i class="dot" style:background={colorOf(m.provider)}></i>{modelName(m.model)}</span>
          <span class="rb"><i style:width="{(m.requests / topPeak) * 100}%" style:background={colorOf(m.provider)} style:animation-delay="{120 + i * 60}ms"></i></span>
          <span class="mono n">{m.requests.toLocaleString()}</span>
        </div>
      {:else}
        <p class="quiet">Nothing answered yet.</p>
      {/each}
    </div>
    <div class="group">
      <h3>Where it went · {span} days</h3>
      {#if sum}
        {@const chat = Math.max(0, sum - auto)}
        <div class="where">
          <span class="wb"><i class="c" style:flex-grow={chat}></i><i class="a" style:flex-grow={auto}></i></span>
          <div class="wl">
            <span><i class="dot c"></i><b>{Math.round((chat / sum) * 100)}%</b> Conversation <small class="mono">{chat.toLocaleString()}</small></span>
            <span><i class="dot a"></i><b>{Math.round((auto / sum) * 100)}%</b> Automations <small class="mono">{auto.toLocaleString()}</small></span>
          </div>
          <p class="quiet">Memory tidying counts as conversation for now.</p>
        </div>
      {:else}
        <p class="quiet">Nothing used in these days.</p>
      {/if}
    </div>
  </div>
{/if}

<style>
  .top { max-width: 980px; display: flex; align-items: flex-start; justify-content: space-between; gap: 24px; margin-bottom: 18px; }
  .say { margin: 6px 0 0; font-size: 15.5px; color: var(--ink-2); max-width: 640px; }
  .say.low { color: var(--accent); }
  .bars { margin-bottom: 30px; }
  .bars > :global(.stack:last-child), .free { border-bottom: 1px solid var(--rule); }
  .free { display: flex; align-items: baseline; gap: 14px; padding: 15px 0; border-top: 1px solid var(--rule); }
  .free b { font-weight: 300; font-size: 22px; }
  .free span { color: var(--ink-3); font-size: 13.5px; }
  .more { animation: drop var(--mid) var(--ease); }
  @keyframes drop { from { opacity: 0; transform: translateY(-6px); } }
  .err { margin: 0 0 8px; color: var(--accent); font-size: 13px; }
  .link { font-size: 13px; color: var(--accent); }
  .dot { display: inline-block; flex: none; width: 8px; height: 8px; border-radius: 50%; }

  .hist { margin-bottom: 26px; }
  .histhead { display: flex; align-items: flex-end; justify-content: space-between; gap: 18px; margin-bottom: 16px; }
  .tot b { display: block; font-weight: 300; font-size: 34px; line-height: 1.1; font-variant-numeric: tabular-nums; }
  .tot span { font-size: 13px; color: var(--ink-3); }
  .cols { display: flex; align-items: stretch; gap: 10px; height: 190px; padding-bottom: 22px; border-bottom: 1px solid var(--rule); }
  .cols.wide { gap: 4px; }
  .day { position: relative; flex: 1; display: flex; flex-direction: column; justify-content: flex-end; min-width: 0; }
  .day:hover .col { filter: brightness(1.08); }
  .col { display: flex; flex-direction: column-reverse; gap: 2px; min-height: 0; transform-origin: bottom; animation: rise 520ms var(--spring) both; }
  .col i { display: block; min-height: 3px; border-radius: 3px; }
  @keyframes rise { from { transform: scaleY(0); } }
  .day small { position: absolute; bottom: -22px; left: 0; right: 0; text-align: center; font-size: 11.5px; color: var(--ink-3); }
  .legend { display: flex; flex-wrap: wrap; gap: 6px 18px; margin-top: 30px; font-size: 13px; color: var(--ink-2); }
  .legend span { display: inline-flex; align-items: center; gap: 7px; }
  .split { max-width: 980px; display: grid; grid-template-columns: 1.2fr 1fr; gap: 40px; }
  .split .group { margin: 0; }
  .rank { display: grid; grid-template-columns: minmax(0, 190px) 1fr 54px; align-items: center; gap: 14px; padding: 7px 0; border-top: 1px solid var(--rule); font-size: 13.5px; }
  .nm { display: flex; align-items: center; gap: 8px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .rb { height: 6px; border-radius: 3px; background: var(--rule); overflow: hidden; }
  .rb i { display: block; height: 100%; border-radius: 3px; transform-origin: left; animation: grow 560ms var(--spring) both; }
  @keyframes grow { from { transform: scaleX(0); } }
  .n { text-align: right; color: var(--ink-3); }
  .where { padding-top: 6px; }
  .wb { display: flex; gap: 3px; height: 26px; border-radius: 8px; overflow: hidden; }
  .wb i { display: block; min-width: 4px; transform-origin: left; animation: grow 600ms var(--spring) both; }
  .c { background: var(--ink-2); }
  .a { background: var(--accent-fill); }
  .wb .a { animation-delay: 120ms; }
  .wl { display: grid; gap: 6px; margin-top: 12px; font-size: 14px; }
  .wl span { display: flex; align-items: center; gap: 9px; color: var(--ink-2); }
  .wl b { font-weight: 400; color: var(--ink); min-width: 38px; }
  .wl small { margin-left: auto; color: var(--ink-3); }
  .quiet { color: var(--ink-3); font-size: 13px; margin: 10px 0 0; }

  .chips { display: flex; flex-wrap: wrap; gap: 8px; margin: 0 0 22px; }
  .chip { display: inline-flex; align-items: center; gap: 8px; height: 32px; padding: 0 13px; border-radius: 16px; border: 1px solid var(--rule); font-size: 13.5px; color: var(--ink-3); transition: background var(--fast) var(--ease), color var(--fast) var(--ease); }
  .chip[aria-pressed="true"] { background: var(--raised); color: var(--ink); border-color: var(--rule-2); }
  .chip:not([aria-pressed="true"]) .dot { opacity: .4; }
  .lim { max-width: 980px; margin-bottom: 30px; }
  .lh { display: flex; align-items: flex-end; justify-content: space-between; gap: 20px; margin-bottom: 8px; }
  .lh h3 { display: flex; align-items: baseline; gap: 9px; margin: 0; }
  .lh h3 .dot { align-self: center; }
  .lh h3 small { font-size: 12.5px; color: var(--ink-3); font-weight: 400; }
  .neur { display: grid; gap: 5px; width: max-content; min-width: 320px; }
  .neur small { white-space: nowrap; }
  .tbl { display: grid; }
  .tr { display: grid; grid-template-columns: minmax(150px, 1.3fr) repeat(4, minmax(100px, 1fr)); align-items: center; gap: 18px; min-height: 44px; padding: 6px 0; border-top: 1px solid var(--rule); font-size: 13px; }
  .tbl.cf .tr { grid-template-columns: minmax(150px, 1.3fr) repeat(3, minmax(100px, 1fr)); }
  .tr.th { min-height: 30px; font-size: 12px; color: var(--ink-3); border-top: 0; }
  .tr.idle .name { color: var(--ink-2); }
  .cell { display: grid; gap: 5px; }
  .of { color: var(--ink-3); }
  .of.hdr { color: var(--sage); }
  .np { color: var(--ink-3); font-size: 12px; }
  .src { margin: 10px 0 0; font-size: 12.5px; color: var(--ink-3); max-width: 720px; }
  .shelf { margin-top: 14px; }
  .shelf header { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; }
  h4 { display: flex; align-items: center; gap: 8px; margin: 0; font-weight: 400; font-size: 14.5px; }
  .how { margin: 2px 0 8px; font-size: 12.5px; color: var(--ink-3); max-width: 620px; }
  .key { display: flex; gap: 12px; align-items: baseline; padding: 10px 0 2px; font-size: 13px; color: var(--ink-2); }
  .model { display: grid; grid-template-columns: minmax(140px, 1.1fr) minmax(160px, 1.4fr) 150px 120px; align-items: center; gap: 18px; padding: 10px 0; border-top: 1px solid var(--rule); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; }
  .gauge { display: grid; gap: 5px; }
  .track { display: block; height: 6px; border-radius: 3px; background: var(--rule); overflow: hidden; }
  .fill { display: block; height: 100%; border-radius: 3px; }
  .fill.full { background: var(--accent-fill) !important; }
  small { font-size: 12px; color: var(--ink-3); }
  .tokens { display: grid; font-size: 12.5px; }
  .state { justify-self: end; font-size: 12px; color: var(--ink-3); }
  .rest { color: var(--warn); font-size: 12px; }
  @media (max-width: 860px) {
    .top { flex-direction: column; }
    .tr, .tbl.cf .tr { grid-template-columns: 1fr 1fr; }
    .tr .name { grid-column: 1 / -1; }
    .tr.th { display: none; }
    .split { grid-template-columns: 1fr; gap: 24px; }
    .model { grid-template-columns: 1fr auto; gap: 8px 18px; }
    .name, .gauge { grid-column: 1 / -1; }
  }
  @media (prefers-reduced-motion: reduce) { .col, .rb i, .wb i, .more { animation: none; } }
</style>
