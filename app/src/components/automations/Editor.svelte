<!--
  Making or changing an automation. The core checks everything on save and says what is
  wrong in plain words; this form only shapes the draft. Nothing is granted unless ticked.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { blank, cronWords, toolWords } from "../../lib/automations";
  import { price } from "../../lib/models";
  import type { Automation, Draft, Trigger } from "../../lib/types";

  let { automation, done, cancel, initial, offer, submit }: {
    automation?: Automation; done: (a: Automation) => void; cancel: () => void;
    /** From a chat proposal: its draft, the only tools it may be allowed, and how to confirm it. */
    initial?: Draft; offer?: string[]; submit?: (d: Draft) => Promise<Automation>;
  } = $props();
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
  const start = (): Draft => {
    if (automation) {
      const { id: _, state: __, reason: ___, failures: ____, nextRun: _____, lastRun: ______, created: _______, ...d } = automation;
      return $state.snapshot(d) as Draft;
    }
    return initial ? ($state.snapshot(initial) as Draft) : blank(zone);
  };
  let d = $state<Draft>(start());
  let kind = $state<"reminder" | "schedule" | "files" | "url" | "search">(d.trigger.kind === "poll" ? (d.trigger.source.kind === "search" ? "search" : "url") : d.trigger.kind);
  // One field per kind, kept while the owner flips between kinds.
  let at = $state(d.trigger.kind === "reminder" ? d.trigger.at : "");
  let cron = $state(d.trigger.kind === "schedule" ? d.trigger.cron : "0 8 * * *");
  let folder = $state(d.trigger.kind === "files" ? d.trigger.folder : "");
  let url = $state(d.trigger.kind === "poll" && d.trigger.source.kind === "url" ? d.trigger.source.url : "");
  let query = $state(d.trigger.kind === "poll" && d.trigger.source.kind === "search" ? d.trigger.source.query : "");
  let every = $state(d.trigger.kind === "poll" ? d.trigger.everyMinutes : 60);
  let scopes = $state<string[]>([]);
  /** Checked free models that call tools: the ones a run can rely on. */
  const runnable = $derived(app.models.filter((m) => m.enabled && m.verified && m.tools !== false && price(m).free));
  let problem = $state("");
  let saving = $state(false);
  $effect(() => {
    if (offer) return void (scopes = offer);
    app.call("mcpServers", null).then((m) => (scopes = m.status.flatMap((s) => s.scopes))).catch(() => {});
  });
  const trigger = (): Trigger =>
    kind === "reminder" ? { kind, at }
    : kind === "schedule" ? { kind, cron }
    : kind === "files" ? { kind, folder }
    : { kind: "poll", source: kind === "url" ? { kind: "url", url } : { kind: "search", query }, everyMinutes: Number(every) };
  const kinds = [["reminder", "Once"], ["schedule", "Repeats"], ["files", "Folder changes"], ["url", "Page changes"], ["search", "Search changes"]] as const;
  function toggle(scope: string, on: boolean) {
    d.grants = on ? [...d.grants, scope] : d.grants.filter((g) => g !== scope);
  }
  const offered = $derived([...new Set([...d.grants, ...scopes])]);
  async function save() {
    problem = "";
    saving = true;
    try {
      const draft = { ...$state.snapshot(d), trigger: trigger() } as Draft;
      const a = submit ? await submit(draft) : await app.call("saveAutomation", { id: automation?.id, draft });
      await app.loadAutomations();
      done(a);
    } catch (e) {
      problem = (e as Error).message;
    } finally {
      saving = false;
    }
  }
</script>

{#if !submit}<h2>{automation ? `Edit ${automation.name}` : "New automation"}</h2>{/if}
<p class="lede" class:small={submit}>It runs only while OSCAR is running on this PC. Unattended runs read and look things up; anything that changes something waits for your OK unless you allow it below.</p>

<form class="form" onsubmit={(e) => (e.preventDefault(), save())}>
  <label><span>Name</span><input class="field" bind:value={d.name} placeholder="Morning brief" required /></label>
  <label><span>What OSCAR does each time</span><textarea class="field" rows="3" bind:value={d.instructions} placeholder="Tell me what is due this week from my notes." required></textarea></label>

  <fieldset>
    <legend>When</legend>
    <div class="kinds" role="radiogroup" aria-label="When it runs">
      {#each kinds as [k, label]}
        <button type="button" role="radio" aria-checked={kind === k} class:on={kind === k} onclick={() => (kind = k)}>{label}</button>
      {/each}
    </div>
    {#if kind === "reminder"}
      <label><span>Date and time</span><input class="field" type="datetime-local" bind:value={at} required /></label>
    {:else if kind === "schedule"}
      <label><span>Pattern (minute hour day month weekday)</span><input class="field mono" bind:value={cron} required /></label>
      <p class="read">{cronWords(cron) ?? "A pattern OSCAR will check on save."} · {d.zone}</p>
    {:else if kind === "files"}
      <label><span>Folder</span><input class="field mono" bind:value={folder} placeholder="D:\notes" required /></label>
    {:else}
      {#if kind === "url"}<label><span>Page address</span><input class="field mono" type="url" bind:value={url} placeholder="https://" required /></label>
      {:else}<label><span>Search for</span><input class="field" bind:value={query} required /></label>{/if}
      <label class="short"><span>Check every (minutes, at least 5)</span><input class="field mono" type="number" min="5" bind:value={every} /></label>
    {/if}
  </fieldset>

  <fieldset>
    <legend>May change without asking</legend>
    {#if offered.length}
      {#each offered as s (s)}
        <label class="tick"><input type="checkbox" checked={d.grants.includes(s)} onchange={(e) => toggle(s, e.currentTarget.checked)} /><span class="mono">{toolWords(s)}</span></label>
      {/each}
    {:else}
      <p class="read">No connected tools. It will read and look things up only.</p>
    {/if}
  </fieldset>

  <fieldset class="limits">
    <legend>Limits per run</legend>
    <label><span>Steps</span><input class="field mono" type="number" min="1" max="12" bind:value={d.budget.steps} /></label>
    <label><span>Seconds</span><input class="field mono" type="number" min="10" max="900" bind:value={d.budget.seconds} /></label>
    <label><span>Tokens</span><input class="field mono" type="number" min="1000" step="1000" bind:value={d.budget.tokens} /></label>
    <label><span>Runs a day</span><input class="field mono" type="number" min="1" max="288" bind:value={d.budget.runsPerDay} /></label>
  </fieldset>

  <fieldset class="pair">
    <label><span>Tell me</span>
      <select class="field" bind:value={d.notify}><option value="always">After every run</option><option value="problems">Only when something goes wrong</option><option value="never">Never</option></select>
    </label>
    <label><span>Model</span>
      <select class="field" bind:value={d.model}>
        <option value={undefined}>Same as the conversation</option>
        {#each runnable as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
        {#if d.model && !runnable.some((m) => m.id === d.model)}<option value={d.model}>{d.model}</option>{/if}
      </select>
    </label>
    <label><span>If OSCAR was closed at run time</span>
      <select class="field" bind:value={d.missed}><option value="once">Run once when it's back</option><option value="skip">Skip it</option></select>
    </label>
  </fieldset>

  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <div class="buttons">
    <button class="btn primary" type="submit" disabled={saving}>{saving ? "Saving…" : automation ? "Save changes" : "Create"}</button>
    <button class="btn" type="button" onclick={cancel}>Cancel</button>
  </div>
</form>

<style>
  .small { font-size: 13.5px; }
  .form { display: grid; gap: 18px; max-width: 640px; }
  label { display: grid; gap: 6px; }
  label > span, legend { font-size: 12.5px; color: var(--ink-3); }
  fieldset { border: 0; padding: 0; margin: 0; display: grid; gap: 12px; }
  legend { padding: 0; margin-bottom: 8px; }
  textarea { resize: vertical; font: inherit; }
  .kinds { display: flex; flex-wrap: wrap; gap: 6px; }
  .kinds button { height: 32px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--rule-2); font-size: 13px; color: var(--ink-2); }
  .kinds button.on { background: var(--ink); color: var(--paper); border-color: transparent; }
  .read { margin: -4px 0 0; font-size: 13px; color: var(--ink-3); }
  .short { max-width: 240px; }
  .tick { display: flex; align-items: center; gap: 10px; font-size: 13px; }
  .tick input { accent-color: var(--accent-fill); }
  .limits { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .limits legend { grid-column: 1 / -1; }
  .pair { grid-template-columns: 1fr 1fr; }
  .problem { margin: 0; color: var(--accent); font-size: 13.5px; }
  .buttons { display: flex; gap: 8px; }
  @media (max-width: 860px) { .limits { grid-template-columns: 1fr 1fr; } .pair { grid-template-columns: 1fr; } }
</style>
