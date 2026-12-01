<!--
  One automation, read like a conversation: its sentence at the top, then every run and every
  exchange with the owner in order, and a reply box at the end. A reply is a turn scoped to
  this automation; a change it suggests arrives as a card to confirm. Limits, permissions and
  the full form sit under Advanced.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { app, utc } from "../../lib/state.svelte";
  import { causeWords, nextLabel, seconds, sentence, statusWords, toolWords, when } from "../../lib/automations";
  import type { Automation, Message, Proposal, Run } from "../../lib/types";
  import Approval from "../Approval.svelte";
  import ProposalCard from "../Proposal.svelte";
  import ConnectCard from "../ConnectCard.svelte";
  import Reply from "../Reply.svelte";

  let { automation: a, edit, open = null }: { automation: Automation; edit: () => void; open?: number | null } = $props();
  let runs = $state<Run[] | null>(null);
  let said = $state<Message[]>([]);
  let cards = $state<Record<number, Proposal[]>>({});
  let failed = $state("");
  let expanded = $state<number | null>(null);
  let advanced = $state(false);
  let confirmDelete = $state(false);
  let problem = $state("");
  let reply = $state("");
  let sending = $state(false);
  let end = $state<HTMLDivElement>();
  const running = $derived(app.running[a.id]);
  const origin = $derived(`automation:${a.id}:reply`);

  // Several things reload the thread; only the newest answer is kept.
  let asked = 0;
  async function load() {
    const mine = ++asked;
    try {
      const t = await app.call("automationThread", a.id);
      if (mine !== asked) return;
      runs = t.runs;
      said = t.items.filter((m) => m.origin === origin);
      failed = "";
      for (const m of said.filter((m) => m.role === "assistant")) void loadCards(m.id);
    } catch (e) {
      if (mine === asked) failed = (e as Error).message;
    }
  }
  const loadCards = (id: number) => app.call("automationProposals", id).then((c) => (cards[id] = c)).catch(() => {});
  // Reload when a run starts or ends, and when a reply here finishes.
  $effect(() => {
    void a.id;
    void a.lastRun?.id;
    void a.lastRun?.status;
    void running;
    void load();
  });
  const live = $derived(app.streaming && app.rows.find((r) => r.id === app.streaming?.user)?.origin === origin ? app.streaming : null);
  const liveUser = $derived(live ? app.rows.find((r) => r.id === live.user) : null);
  let was = false;
  $effect(() => {
    if (was && !live) void load();
    was = !!live;
  });
  $effect(() => {
    if (open) expanded = open;
  });

  type Item = { at: number; run?: Run; message?: Message };
  const thread = $derived<Item[]>(
    [...(runs ?? []).map((r) => ({ at: +utc(r.started), run: r })), ...said.map((m) => ({ at: +utc(m.created), message: m }))].sort((x, y) => x.at - y.at),
  );
  // The newest sits at the bottom, by the reply box.
  $effect(() => {
    void thread.length;
    void live?.text.length;
    void tick().then(() => end?.scrollIntoView({ block: "nearest" }));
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
  async function send() {
    const text = reply.trim();
    if (!text || sending || app.streaming) return;
    sending = true;
    problem = "";
    reply = "";
    try {
      await app.call("send", { text, attachments: [], automation: a.id });
    } catch (e) {
      problem = (e as Error).message;
      reply = text;
      // No "complete" follows a failed turn, so the app must not stay busy.
      app.streaming = null;
    }
    sending = false;
    void load();
  }
  const stamp = (s: string) => {
    const d = utc(s);
    const time = d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
    return d.toDateString() === new Date().toDateString() ? time : `${d.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" })} ${time}`;
  };
  const tone = (r: Run) => (r.status === "done" ? "ok" : ["failed", "limit"].includes(r.status) ? "bad" : ["skipped", "missed", "stopped"].includes(r.status) ? "quiet" : "live");
  const meta = (r: Run) => [stamp(r.started), r.finished && r.ms && !["missed", "skipped"].includes(r.status) ? seconds(r.ms) : "", r.status === "done" ? (r.cost ? `$${r.cost.toFixed(4)}` : "free") : "", causeWords[r.cause] && r.cause !== "schedule" ? causeWords[r.cause] : ""].filter(Boolean).join(" · ");
  const body = (r: Run) => (r.status === "missed" ? `Missed, OSCAR was off. ${a.missed === "once" ? "It runs once when OSCAR is back." : "Skipped, as set."}` : r.output || r.error || statusWords[r.status]);
  // A run's approvals name the automation; a reply's belong to its live turn here.
  const waiting = $derived(app.approvals.filter((x) => x.automation === a.name || (live && x.turn === live.id)));
  const offer = $derived(live && app.connectOffer?.turn === live.id ? app.connectOffer : null);
  const s = $derived(sentence(a));
</script>

<h2>{a.name}</h2>
<p class="play">
  {s.when.charAt(0).toUpperCase() + s.when.slice(1)}: {s.what}. OSCAR {s.tell}.
  <span class="quiet">
    {#if running && waiting.length}Waiting for your OK
    {:else if running}Running now
    {:else if a.state === "paused"}<span class="paused">{a.reason || "Paused"}</span>
    {:else if a.nextRun}Next: {nextLabel(a, undefined, true)}{/if}
    ·
    {#if running}<button class="link" onclick={stop}>Stop</button>{:else}<button class="link" onclick={runNow}>Run now</button>{/if}
    · {#if a.state === "paused"}<button class="link" onclick={() => pause(false)}>Resume</button>{:else}<button class="link" onclick={() => pause(true)}>Pause</button>{/if}
    · <button class="link" aria-expanded={advanced} onclick={() => (advanced = !advanced)}>Advanced</button>
  </span>
</p>
{#if problem}<p class="problem">{problem}</p>{/if}
{#each waiting as request (request.id)}<div class="ask"><Approval {request} /></div>{/each}
{#if offer}<ConnectCard {offer} />{/if}

{#if advanced}
  <section class="facts">
    <div><dt>When</dt><dd>{when(a.trigger)}<small>{a.zone} · a time missed while OSCAR was closed is {a.missed === "once" ? "run once on return" : "skipped"}</small></dd></div>
    <div>
      <dt>May change without asking</dt>
      <dd>
        {#if a.grants.length}{#each a.grants as g}<span class="grant mono">{toolWords(g)}</span>{/each}
        {:else}Nothing. It reads and looks things up; anything else waits for your OK.{/if}
      </dd>
    </div>
    <div><dt>Limits per run</dt><dd class="mono">{a.budget.steps} steps · {a.budget.seconds} s · {a.budget.tokens.toLocaleString()} tokens · {a.budget.cost ? `$${a.budget.cost}` : "free models only"} · {a.budget.runsPerDay} runs a day</dd></div>
    <p class="row">
      <button class="btn" onclick={edit}>Edit everything</button>
      {#if confirmDelete}
        <button class="btn" onclick={() => (confirmDelete = false)}>Keep</button>
        <button class="btn danger" onclick={remove}>Delete it and its runs</button>
      {:else}
        <button class="btn" onclick={() => (confirmDelete = true)}>Delete</button>
      {/if}
    </p>
  </section>
{/if}

<div class="thread" aria-live="polite">
  {#if failed}
    <p class="problem">This couldn't be loaded: {failed} <button class="btn" onclick={load}>Try again</button></p>
  {:else if runs === null}
    <div class="loading" aria-busy="true"><span></span><span></span></div>
  {:else if !thread.length && !live}
    <p class="quiet none">No runs yet. <button class="link" onclick={runNow}>Run it now</button> to see what it does.</p>
  {/if}
  {#each thread as item (item.run ? `r${item.run.id}` : `m${item.message?.id}`)}
    {#if item.run}
      {@const r = item.run}
      <div class="msg run {tone(r)}">
        <button class="meta mono" onclick={() => (expanded = expanded === r.id ? null : r.id)} aria-expanded={expanded === r.id}>{meta(r)}</button>
        {#if r.output && r.status !== "missed"}<div class="text"><Reply id={-r.id} text={r.output} /></div>{:else}<p>{body(r)}</p>{/if}
        {#if expanded === r.id && !["skipped", "missed"].includes(r.status)}
          <dl>
            <div><dt>Took</dt><dd class="mono">{seconds(r.ms)}</dd></div>
            <div><dt>Requests</dt><dd class="mono">{r.requests}</dd></div>
            <div><dt title="From the provider's reply where it gives one, otherwise estimated">Tokens, est.</dt><dd class="mono">{r.tokens.toLocaleString()}</dd></div>
            <div><dt title="Estimated from list prices">Cost, est.</dt><dd class="mono">{r.cost ? `$${r.cost.toFixed(4)}` : "free"}</dd></div>
            {#if r.model}<div><dt>Model</dt><dd class="mono">{r.model.replace(/^.*::/, "")}</dd></div>{/if}
          </dl>
        {/if}
      </div>
    {:else if item.message?.role === "user"}
      <div class="msg me"><p>{item.message.content}</p></div>
    {:else if item.message}
      {@const m = item.message}
      <div class="msg oscar">
        {#if cards[m.id]?.length}<span class="meta">Suggested a change</span>{/if}
        <div class="text"><Reply id={m.id} text={m.content} /></div>
        {#each cards[m.id] ?? [] as card (card.id)}<ProposalCard {card} reload={() => loadCards(m.id)} />{/each}
      </div>
    {/if}
  {/each}
  {#if live}
    {#if liveUser && !said.some((m) => m.id === liveUser.id)}<div class="msg me"><p>{liveUser.content}</p></div>{/if}
    <div class="msg oscar live"><p>{live.text || app.narration || "Thinking…"}</p></div>
  {/if}
  <div bind:this={end}></div>
</div>

<form class="reply" onsubmit={(e) => (e.preventDefault(), send())}>
  <textarea rows="1" bind:value={reply} placeholder="Reply to change it, or ask about a run…" aria-label="Reply about {a.name}"
    onkeydown={(e) => e.key === "Enter" && !e.shiftKey && (e.preventDefault(), send())}></textarea>
  <button class="btn primary" disabled={!reply.trim() || sending || !!app.streaming}>Send</button>
</form>

<style>
  .play { margin: 0 0 22px; max-width: 760px; font-size: 15.5px; line-height: 1.7; color: var(--ink-2); }
  .quiet { color: var(--ink-3); font-size: 13px; }
  .paused { color: var(--accent); }
  .link { color: var(--ink-3); font-size: 13px; text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .link:hover { color: var(--ink); }
  .problem { color: var(--accent); font-size: 13px; }
  .ask { max-width: 760px; margin-bottom: 20px; }
  .facts { display: grid; gap: 14px; max-width: 760px; margin: 0 0 26px; padding: 16px 0; border-top: 1px solid var(--rule); border-bottom: 1px solid var(--rule); }
  .facts dt { font-size: 12px; color: var(--ink-3); margin-bottom: 2px; }
  .facts dd { margin: 0; }
  .facts small { display: block; font-size: 12.5px; color: var(--ink-3); }
  .facts dd.mono { font-size: 12.5px; }
  .facts .row { display: flex; gap: 8px; margin: 0; }
  .grant { display: inline-block; margin: 0 6px 4px 0; padding: 2px 8px; border-radius: 6px; background: var(--sunk); font-size: 12px; }
  .thread { max-width: 760px; }
  .none { margin: 0; padding: 14px 0; border-top: 1px solid var(--rule); }
  .msg { padding: 12px 0; border-top: 1px solid var(--rule); }
  .msg p { margin: 3px 0 0; font-size: 15px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .meta { font-size: 12px; color: var(--ink-3); text-align: left; }
  button.meta:hover { color: var(--ink); }
  .run.quiet p { color: var(--ink-3); font-size: 13.5px; }
  .run.bad p { color: var(--accent); }
  .run.live .meta::after { content: " · running"; color: var(--blue); }
  .msg .text { margin-top: 3px; font-size: 15px; overflow-wrap: anywhere; }
  .msg.me { border: 0; text-align: right; padding: 8px 0; }
  .msg.me p { display: inline-block; text-align: left; max-width: 80%; background: var(--bubble); padding: 8px 14px; border-radius: 16px; }
  .msg.me + .msg.oscar { border-top: 0; padding-top: 4px; }
  .msg.oscar.live p { color: var(--ink-2); }
  dl { display: flex; flex-wrap: wrap; gap: 8px 24px; margin: 10px 0 0; }
  dl dt { font-size: 11.5px; color: var(--ink-3); }
  dl dd { margin: 0; font-size: 12.5px; }
  .reply { position: sticky; bottom: 0; display: flex; gap: 10px; align-items: flex-end; max-width: 760px; margin-top: 16px; padding: 8px 8px 8px 14px; border-radius: 14px; background: var(--raised); box-shadow: var(--shadow), 0 0 0 1px var(--rule); }
  .reply textarea { flex: 1; min-height: 24px; max-height: 160px; resize: none; border: 0; outline: 0; background: none; font-size: 14.5px; line-height: 1.5; padding: 4px 0; field-sizing: content; }
  .reply textarea::placeholder { color: var(--ink-3); }
  .loading { display: grid; gap: 10px; }
  .loading span { height: 14px; border-radius: 7px; background: var(--sunk); animation: pulse 1.4s var(--ease) infinite; }
  .loading span:nth-child(2) { width: 70%; }
  @keyframes pulse { 50% { opacity: .5; } }
  @media (prefers-reduced-motion: reduce) { .loading span { animation: none; } }
</style>
