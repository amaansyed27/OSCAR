<!--
  Every automation at a glance: the next 24 hours as a strip with each run on it, then one
  compact row per automation. Says plainly that nothing runs while OSCAR is closed.
-->
<script lang="ts">
  import { app, utc } from "../../lib/state.svelte";
  import { kindLabel, nextLabel, statusWords, when } from "../../lib/automations";
  import Approval from "../Approval.svelte";
  import Switch from "../Switch.svelte";

  let { pick }: { pick: (section: string) => void } = $props();
  let login = $state<boolean | null>(null);
  let problem = $state("");
  $effect(() => {
    app.autostart().then((v) => (login = v)).catch(() => (login = null));
  });
  async function setLogin(on: boolean) {
    problem = "";
    try {
      login = await app.autostart(on);
    } catch (e) {
      problem = (e as Error).message;
    }
  }
  const waiting = $derived(app.approvals.filter((a) => a.automation));
  const now = Date.now();
  /** Runs due in the next 24 hours, placed along the strip. */
  const ahead = $derived(
    app.automations
      .filter((a) => a.state === "active" && a.nextRun)
      .map((a) => ({ a, at: utc(a.nextRun!).getTime() }))
      .filter((x) => x.at - now < 864e5)
      .sort((x, y) => x.at - y.at),
  );
  const hours = Array.from({ length: 4 }, (_, i) => new Date(now + i * 6 * 3600e3));
</script>

<h2>Automations</h2>
<p class="lede">Things OSCAR does on its own. They run only while OSCAR is running on this PC; when the window closes with one switched on, OSCAR stays in the tray.</p>

{#each waiting as request (request.id)}
  <div class="ask"><b>{request.automation}</b> is waiting for you<Approval {request} /></div>
{/each}

{#if app.automations.length}
  <section class="group">
    <h3>The next 24 hours</h3>
    <div class="strip" role="img" aria-label={ahead.length ? `${ahead.length} runs in the next 24 hours` : "Nothing due in the next 24 hours"}>
      <span class="now"></span>
      {#each ahead as x (x.a.id)}
        <button class="mark" style:left="{((x.at - now) / 864e5) * 100}%" onclick={() => pick(`a${x.a.id}`)} title="{x.a.name}, {nextLabel(x.a)}">
          <i></i><span>{x.a.name}</span>
        </button>
      {/each}
      {#if !ahead.length}<span class="quiet">Nothing scheduled in the next 24 hours.</span>{/if}
    </div>
    <div class="hours mono">{#each hours as h, i}<span style:left="{i * 25}%">{i ? h.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }) : "now"}</span>{/each}<span class="end">+24 h</span></div>
  </section>

  <section class="group">
    <h3>{app.automations.length} {app.automations.length === 1 ? "automation" : "automations"}</h3>
    {#each app.automations as a (a.id)}
      <button class="row" class:paused={a.state === "paused"} onclick={() => pick(`a${a.id}`)}>
        <span class="kind">{kindLabel[a.trigger.kind]}</span>
        <span class="what"><b>{a.name}</b><span>{a.state === "paused" ? a.reason : when(a.trigger)}</span></span>
        <span class="last">{a.lastRun ? statusWords[a.lastRun.status] : "no runs yet"}</span>
        <span class="next mono">{nextLabel(a, app.running[a.id])}</span>
      </button>
    {/each}
  </section>
{:else}
  <section class="group empty">
    <p>Nothing automated yet. Ask in the conversation, for example “every weekday at 8, tell me what's due this week”, and OSCAR shows you a card to confirm. Or make one here.</p>
    <button class="btn primary" onclick={() => pick("new")}>New automation</button>
  </section>
{/if}

<section class="group">
  <h3>On this PC</h3>
  <div class="line">
    <div class="what"><b>Start OSCAR when I sign in</b><span>It starts in the tray, so automations keep their times. Off unless you switch it on.</span></div>
    {#if login === null}<span class="quiet">Only in the desktop app</span>{:else}<Switch on={login} label="Start OSCAR when I sign in" change={setLogin} />{/if}
  </div>
  {#if problem}<p class="problem">{problem}</p>{/if}
</section>

<style>
  .ask { max-width: 760px; margin-bottom: 18px; font-size: 13.5px; color: var(--ink-2); }
  .ask b { font-weight: 400; color: var(--ink); }
  .strip { position: relative; height: 56px; border-top: 1px solid var(--rule); border-bottom: 1px solid var(--rule); background: repeating-linear-gradient(90deg, transparent 0 calc(25% - 1px), var(--rule) calc(25% - 1px) 25%); }
  .now { position: absolute; left: 0; top: 0; bottom: 0; width: 2px; background: var(--accent-fill); }
  .mark { position: absolute; top: 8px; display: flex; flex-direction: column; align-items: flex-start; gap: 4px; transform: translateX(-4px); max-width: 160px; }
  .mark i { width: 9px; height: 9px; border-radius: 50%; background: var(--sage); box-shadow: 0 0 0 3px var(--paper); }
  .mark span { font-size: 12px; color: var(--ink-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 150px; }
  .mark:hover span { color: var(--ink); }
  .strip .quiet { position: absolute; left: 14px; top: 18px; }
  .hours { position: relative; height: 18px; margin-top: 4px; }
  .hours span { position: absolute; font-size: 11.5px; color: var(--ink-3); white-space: nowrap; }
  .hours .end { right: 0; }
  .quiet { font-size: 13px; color: var(--ink-3); }
  .row { display: grid; grid-template-columns: 96px minmax(0, 1fr) 110px 88px; gap: 16px; align-items: center; width: 100%; padding: 12px 0; border-top: 1px solid var(--rule); text-align: left; }
  .row:last-of-type { border-bottom: 1px solid var(--rule); }
  .row:hover { background: linear-gradient(90deg, transparent, var(--hover) 8%, var(--hover) 92%, transparent); }
  .kind { font-size: 12px; color: var(--ink-3); }
  .what { min-width: 0; }
  .what b { display: block; font-weight: 400; }
  .what span { display: block; font-size: 13px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .paused .what span { color: var(--accent); }
  .last { font-size: 12.5px; color: var(--ink-2); }
  .next { font-size: 12.5px; text-align: right; color: var(--ink-2); }
  .paused .next { color: var(--accent); }
  .empty p { max-width: 560px; color: var(--ink-2); margin: 0 0 16px; }
  .problem { color: var(--accent); font-size: 13px; }
  @media (max-width: 860px) {
    .row { grid-template-columns: minmax(0, 1fr) auto; }
    .next { white-space: nowrap; }
    .kind, .last { display: none; }
  }
</style>
