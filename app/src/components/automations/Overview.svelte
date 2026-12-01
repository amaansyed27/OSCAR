<!--
  Automations at a glance: today as a ring, a box to tell OSCAR a new one, and every
  automation in two shelves. With none yet, ideas drawn from what OSCAR remembers.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { lastWords, nextLabel, shelf, timed, when } from "../../lib/automations";
  import type { Automation, DayMark, Draft, Suggestion } from "../../lib/types";
  import Approval from "../Approval.svelte";
  import DayRing from "./DayRing.svelte";
  import Tell from "./Tell.svelte";
  import EmptyDay from "./EmptyDay.svelte";

  let { pick, advanced, focus = 0 }: { pick: (section: string) => void; advanced: (d: Draft | null) => void; focus?: number } = $props();
  let day = $state<{ start: string; now: string; zone: string; marks: DayMark[] } | null>(null);
  let ideas = $state<Suggestion[] | null>(null);
  let google = $state(true);
  let tell = $state<ReturnType<typeof Tell>>();
  let askLogin = $state(false);
  let problem = $state("");

  async function loadDay() {
    day = await app.call("automationDay", null).catch(() => day);
  }
  // The ring follows runs as they start and end, and the hand moves with the minute.
  $effect(() => {
    void app.automations.map((a) => `${a.lastRun?.id}:${a.lastRun?.status}:${a.nextRun}`).join();
    void Object.keys(app.running).length;
    void loadDay();
  });
  $effect(() => {
    const t = setInterval(() => void loadDay(), 60_000);
    return () => clearInterval(t);
  });
  $effect(() => {
    app.call("connections", null).then((c) => (google = c.connections.some((x) => x.kind === "google" && x.state === "connected"))).catch(() => {});
    void app.loadLogin();
  });
  $effect(() => {
    if (!app.automations.length && ideas === null) app.call("automationSuggestions", null).then((s) => (ideas = s)).catch(() => (ideas = []));
  });

  $effect(() => {
    if (focus) tell?.focus();
  });
  const empty = $derived(!app.automations.length);
  const asked = () => {
    try {
      return localStorage.getItem("oscar.askedLogin") === "1";
    } catch {
      return true;
    }
  };
  function saved(a: Automation) {
    // The first automation that keeps times asks once whether OSCAR should start with Windows.
    if (timed(a.trigger) && app.login === false && !asked()) askLogin = true;
  }
  async function answerLogin(on: boolean) {
    askLogin = false;
    try {
      localStorage.setItem("oscar.askedLogin", "1");
    } catch {}
    if (!on) return;
    try {
      await app.setLogin(true);
    } catch (e) {
      problem = (e as Error).message;
    }
  }

  const waiting = $derived(app.approvals.filter((a) => a.automation));
  const shelves = $derived.by(() => {
    const out: [string, Automation[]][] = [["On a schedule", []], ["When something changes", []]];
    for (const a of app.automations) out.find(([n]) => n === shelf(a.trigger))![1].push(a);
    return out.filter(([, list]) => list.length);
  });
  const tone = (a: Automation) => (a.state === "paused" || a.lastRun?.status === "failed" || a.lastRun?.status === "limit" ? "bad" : !a.lastRun || ["missed", "skipped", "stopped"].includes(a.lastRun.status) ? "quiet" : "ok");
</script>

{#each waiting as request (request.id)}
  <div class="ask"><b>{request.automation}</b> is waiting for you<Approval {request} /></div>
{/each}

<div class="top" class:empty>
  {#if !empty}<DayRing {day} {pick} />{/if}
  <div class="say">
    {#if empty}<h2>Automations</h2>{/if}
    <p class="lede">Tell OSCAR what to do on its own, in your words. They run while OSCAR is open on this PC.</p>
    <Tell bind:this={tell} {advanced} {saved} {google} />
    {#if askLogin}
      <p class="login">This one keeps times. Start OSCAR when you sign in, so it doesn't miss them?
        <button class="btn primary" onclick={() => answerLogin(true)}>Start with Windows</button>
        <button class="btn" onclick={() => answerLogin(false)}>Not now</button></p>
    {/if}
    {#if problem}<p class="bad">{problem}</p>{/if}
  </div>
</div>
{#if empty}<EmptyDay draft={(text) => tell?.run(text)} />{/if}

{#each shelves as [name, list] (name)}
  <section class="group shelf">
    <h3>{name}</h3>
    {#each list as a (a.id)}
      <button class="row" onclick={() => pick(`a${a.id}`)}>
        <span class="what"><b>{a.name}</b><span>{when(a.trigger)}</span></span>
        <span class="last {tone(a)}" title={lastWords(a)}>{app.running[a.id] ? "Running now" : lastWords(a)}</span>
        <span class="next mono">{nextLabel(a, app.running[a.id])}</span>
      </button>
    {/each}
  </section>
{:else}
  {#if ideas?.length}
    <section class="group shelf">
      <h3>From what OSCAR knows about you</h3>
      {#each ideas as idea (idea.text)}
        <div class="idea">
          <span class="what"><b>{idea.text}</b><span>Because you said “{idea.quote}”{#if idea.worksBestWith === "google" && !google} · Works best with Gmail · <button class="link" onclick={() => ((app.settingsSection = "accounts"), (app.page = "settings"))}>Connect</button>{/if}</span></span>
          <button class="btn" onclick={() => tell?.run(idea.text)}>Draft it</button>
        </div>
      {/each}
    </section>
  {/if}
{/each}

{#if app.automations.some((a) => a.lastRun?.status === "missed")}
  <p class="quiet foot">Missed times happen while OSCAR is closed. <button class="link" onclick={() => ((app.settingsSection = "login"), (app.page = "settings"))}>Start at sign-in</button> keeps them.</p>
{/if}

<style>
  .ask { max-width: 760px; margin-bottom: 18px; font-size: 13.5px; color: var(--ink-2); }
  .ask b { font-weight: 400; color: var(--ink); }
  .top { display: grid; grid-template-columns: 230px minmax(0, 1fr); gap: 40px; align-items: start; margin-bottom: 30px; }
  .top.empty { grid-template-columns: minmax(0, 1fr); margin-bottom: 10px; }
  .top.empty .say { max-width: 760px; }
  .say { padding-top: 6px; min-width: 0; }
  .say .lede { margin-bottom: 16px; }
  .login { margin: 16px 0 0; max-width: 640px; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 10px; font-size: 14px; color: var(--ink-2); }
  .bad { color: var(--accent); font-size: 13px; }
  .shelf { max-width: 900px; }
  .row, .idea { display: grid; grid-template-columns: minmax(0, 1fr) 170px 110px; gap: 16px; align-items: center; width: 100%; padding: 11px 0; border-top: 1px solid var(--rule); text-align: left; }
  .idea { grid-template-columns: minmax(0, 1fr) auto; }
  .row:last-of-type, .idea:last-of-type { border-bottom: 1px solid var(--rule); }
  .row:hover { background: linear-gradient(90deg, transparent, var(--hover) 8%, var(--hover) 92%, transparent); }
  .what { min-width: 0; }
  .what b { display: block; font-weight: 400; }
  .what > span { display: block; font-size: 12.5px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .last { font-size: 12.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .last.ok { color: var(--sage); }
  .last.quiet { color: var(--ink-3); }
  .last.bad { color: var(--accent); }
  .next { font-size: 12px; text-align: right; color: var(--ink-2); }
  .quiet { font-size: 13px; color: var(--ink-3); }
  .none { margin: 0; }
  .foot { margin-top: 18px; }
  .link { color: var(--ink-3); font-size: inherit; text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .link:hover { color: var(--ink); }
  @media (max-width: 900px) {
    .top { grid-template-columns: 1fr; gap: 18px; }
    .row { grid-template-columns: minmax(0, 1fr) auto; }
    .last { display: none; }
  }
</style>
