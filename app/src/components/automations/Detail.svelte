<!--
  One automation: what it does, when, what it may change without asking, its limits, and
  every run with what it said. Run now, pause, edit and delete sit with its state.
-->
<script lang="ts">
  import { app, utc } from "../../lib/state.svelte";
  import { causeWords, nextLabel, seconds, statusWords, toolWords, when } from "../../lib/automations";
  import type { Automation, Run } from "../../lib/types";
  import Approval from "../Approval.svelte";

  let { automation: a, edit, open = null }: { automation: Automation; edit: () => void; open?: number | null } = $props();
  let runs = $state<Run[] | null>(null);
  let failed = $state("");
  let expanded = $state<number | null>(null);
  let confirmDelete = $state(false);
  let problem = $state("");
  const running = $derived(app.running[a.id]);

  async function load() {
    try {
      runs = await app.call("automationRuns", { automation: a.id, limit: 60 });
      failed = "";
    } catch (e) {
      failed = (e as Error).message;
    }
  }
  // Reload when a run starts or ends (the list's lastRun and running change with it).
  $effect(() => {
    void a.lastRun?.id;
    void a.lastRun?.status;
    void running;
    void load();
  });
  $effect(() => {
    if (open) expanded = open;
  });
  async function act(f: () => Promise<unknown>) {
    problem = "";
    try {
      await f();
      await app.loadAutomations();
    } catch (e) {
      problem = (e as Error).message;
    }
  }
  const runNow = () => act(() => app.call("runAutomation", a.id));
  const stop = () => act(() => app.call("stopAutomationRun", a.id));
  const pause = (paused: boolean) => act(() => app.call("setAutomationPaused", { id: a.id, paused }));
  const remove = () => act(() => app.call("deleteAutomation", a.id));
  const stamp = (s: string) => {
    const d = utc(s);
    return d.toDateString() === new Date().toDateString()
      ? d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })
      : d.toLocaleDateString(undefined, { day: "numeric", month: "short" }) + " " + d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  };
  const tone = (r: Run) => (r.status === "done" ? "ok" : ["failed", "limit"].includes(r.status) ? "bad" : ["skipped", "missed", "stopped"].includes(r.status) ? "quiet" : "live");
  const waiting = $derived(app.approvals.filter((x) => x.automation === a.name));
</script>

<h2>{a.name}</h2>
<p class="lede">{a.instructions}</p>

<div class="state" class:paused={a.state === "paused"} class:waiting={running && waiting.length}>
  <span class="dot"></span>
  <span class="now">
    {#if running && waiting.length}Waiting for your OK
    {:else if running}Running now
    {:else if a.state === "paused"}{a.reason || "Paused"}
    {:else if a.nextRun}Next run {nextLabel(a, undefined, true)}
    {:else}{a.trigger.kind === "reminder" ? "Done: the reminder has gone off" : "Waiting for a change"}{/if}
  </span>
  <span class="actions">
    {#if running}<button class="btn" onclick={stop}>Stop</button>
    {:else}<button class="btn primary" onclick={runNow}>Run now</button>{/if}
    {#if a.state === "paused"}<button class="btn" onclick={() => pause(false)}>Resume</button>
    {:else}<button class="btn" onclick={() => pause(true)}>Pause</button>{/if}
    <button class="btn" onclick={edit}>Edit</button>
    {#if confirmDelete}
      <button class="btn" onclick={() => (confirmDelete = false)}>Keep</button>
      <button class="btn danger" onclick={remove}>Delete it and its runs</button>
    {:else}
      <button class="btn" onclick={() => (confirmDelete = true)}>Delete</button>
    {/if}
  </span>
</div>
{#if problem}<p class="problem">{problem}</p>{/if}
{#each waiting as request (request.id)}<div class="ask"><Approval {request} /></div>{/each}

<section class="group facts">
  <div><dt>When</dt><dd>{when(a.trigger)}<small>{a.zone} · a time missed while OSCAR was closed is {a.missed === "once" ? "run once on return" : "skipped"}</small></dd></div>
  <div>
    <dt>May change without asking</dt>
    <dd>
      {#if a.grants.length}{#each a.grants as g}<span class="grant mono">{toolWords(g)}</span>{/each}
      {:else}Nothing. It reads and looks things up; anything else waits for your OK.{/if}
    </dd>
  </div>
  <div><dt>Limits per run</dt><dd class="mono">{a.budget.steps} steps · {a.budget.seconds} s · {a.budget.tokens.toLocaleString()} tokens · {a.budget.cost ? `$${a.budget.cost}` : "free models only"} · {a.budget.runsPerDay} runs a day</dd></div>
  <div><dt>Tells you</dt><dd>{({ always: "After every run", problems: "Only when something goes wrong", never: "Never; results stay here" })[a.notify]}</dd></div>
</section>

<section class="group">
  <h3>Runs</h3>
  {#if failed}
    <p class="problem">Runs couldn't be loaded: {failed} <button class="btn" onclick={load}>Try again</button></p>
  {:else if runs === null}
    <div class="loading" aria-busy="true"><span></span><span></span></div>
  {:else if !runs.length}
    <p class="quiet">No runs yet. Run now to try it.</p>
  {:else}
    {#each runs as r (r.id)}
      <div class="run {tone(r)}">
        <button class="head" onclick={() => (expanded = expanded === r.id ? null : r.id)} aria-expanded={expanded === r.id}>
          <span class="time mono">{stamp(r.started)}</span>
          <span class="status">{statusWords[r.status]}<small>{causeWords[r.cause] ?? r.cause}</small></span>
          <span class="said">{r.output || r.error}</span>
          <span class="ms mono">{r.finished && r.ms ? seconds(r.ms) : ""}</span>
        </button>
        {#if expanded === r.id}
          <div class="detail">
            {#if r.output}<p class="out">{r.output}</p>{/if}
            {#if r.error}<p class="err">{r.error}</p>{/if}
            {#if !["skipped", "missed"].includes(r.status)}<dl>
              <div><dt>Took</dt><dd class="mono">{seconds(r.ms)}</dd></div>
              <div><dt>Requests</dt><dd class="mono">{r.requests}</dd></div>
              <div><dt title="From the provider's reply where it gives one, otherwise estimated">Tokens, est.</dt><dd class="mono">{r.tokens.toLocaleString()}</dd></div>
              <div><dt title="Estimated from list prices">Cost, est.</dt><dd class="mono">{r.cost ? `$${r.cost.toFixed(4)}` : "free"}</dd></div>
              {#if r.model}<div><dt>Model</dt><dd class="mono">{r.model.replace(/^.*::/, "")}</dd></div>{/if}
            </dl>{/if}
            {#if r.message}<button class="btn" onclick={() => (app.page = "conversation")}>See it in the conversation</button>{/if}
          </div>
        {/if}
      </div>
    {/each}
  {/if}
</section>

<style>
  .state { display: flex; flex-wrap: wrap; align-items: center; gap: 10px 14px; max-width: 760px; padding: 12px 0; margin-bottom: 26px; border-top: 1px solid var(--rule); border-bottom: 1px solid var(--rule); }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--sage); }
  .paused .dot { background: var(--accent-fill); }
  .now { flex: 1; min-width: 200px; }
  .paused .now { color: var(--accent); }
  .actions { display: flex; flex-wrap: wrap; gap: 6px; }
  .problem { color: var(--accent); font-size: 13px; }
  .ask { max-width: 760px; margin-bottom: 26px; }
  .waiting .dot { background: var(--accent-fill); }
  .facts { display: grid; gap: 14px; }
  .facts dt { font-size: 12px; color: var(--ink-3); margin-bottom: 2px; }
  .facts dd { margin: 0; }
  .facts small { display: block; font-size: 12.5px; color: var(--ink-3); }
  .facts dd.mono { font-size: 12.5px; }
  .grant { display: inline-block; margin: 0 6px 4px 0; padding: 2px 8px; border-radius: 6px; background: var(--sunk); font-size: 12px; }
  .quiet { color: var(--ink-3); }
  .run { border-top: 1px solid var(--rule); }
  .run:last-of-type { border-bottom: 1px solid var(--rule); }
  .head { display: grid; grid-template-columns: 96px 130px minmax(0, 1fr) 60px; gap: 16px; align-items: baseline; width: 100%; padding: 11px 0; text-align: left; }
  .head:hover { background: linear-gradient(90deg, transparent, var(--hover) 10%, var(--hover) 90%, transparent); }
  .time, .ms { font-size: 12px; color: var(--ink-3); }
  .ms { text-align: right; }
  .status { font-size: 13px; }
  .status small { display: block; font-size: 11.5px; color: var(--ink-3); }
  .ok .status { color: var(--sage); }
  .bad .status { color: var(--accent); }
  .quiet .status { color: var(--ink-3); }
  .live .status { color: var(--blue); }
  .said { font-size: 13px; color: var(--ink-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .detail { padding: 0 0 14px 112px; }
  .out, .err { margin: 0 0 10px; font-size: 14px; white-space: pre-wrap; overflow-wrap: anywhere; max-width: var(--measure); }
  .err { color: var(--accent); }
  dl { display: flex; flex-wrap: wrap; gap: 8px 24px; margin: 0 0 10px; }
  dl dt { font-size: 11.5px; color: var(--ink-3); }
  dl dd { margin: 0; font-size: 12.5px; }
  .loading { display: grid; gap: 10px; }
  .loading span { height: 14px; border-radius: 7px; background: var(--sunk); animation: pulse 1.4s var(--ease) infinite; }
  .loading span:nth-child(2) { width: 70%; }
  @keyframes pulse { 50% { opacity: .5; } }
  @media (prefers-reduced-motion: reduce) { .loading span { animation: none; } }
  @media (max-width: 860px) {
    .head { grid-template-columns: 70px 1fr 50px; }
    .said { display: none; }
    .detail { padding-left: 0; }
  }
</style>
