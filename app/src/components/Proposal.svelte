<!--
  An automation the model proposed in a reply. It shows exactly what would run, when, with
  which permissions and limits; nothing exists until the owner presses Create. Anything the
  proposal wants to change with starts unticked.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { toolWords, when } from "../lib/automations";
  import type { Automation, Draft, Proposal } from "../lib/types";
  import Editor from "./automations/Editor.svelte";

  let { card, reload }: { card: Proposal; reload: () => void } = $props();
  let grants = $state<string[]>([]);
  let editing = $state(false);
  let problem = $state("");
  const d = $derived(card.draft);

  async function create(draft?: Draft): Promise<Automation> {
    const a = await app.call("confirmProposal", { id: card.id, grants: draft?.grants ?? grants, draft });
    await app.loadAutomations();
    reload();
    return a;
  }
  async function confirm() {
    problem = "";
    try {
      await create();
    } catch (e) {
      problem = (e as Error).message;
    }
  }
  async function dismiss() {
    await app.call("dismissProposal", card.id).catch(() => {});
    reload();
  }
  function open() {
    app.page = "automations";
    if (card.automation) app.openRun = { automation: card.automation, run: 0 };
  }
</script>

<section class="card" class:closed={card.state !== "open"} aria-label="Proposed automation: {d.name}">
  <header>
    <span class="tag">Proposed automation</span>
    {#if card.state === "created"}<span class="done">Created</span>{:else if card.state === "dismissed"}<span class="gone">Dismissed</span>{/if}
  </header>
  <h3>{d.name}</h3>
  {#if editing && card.state === "open"}
    <Editor initial={{ ...d, grants }} offer={card.asked} submit={create} done={() => (editing = false)} cancel={() => (editing = false)} />
  {:else}
    <dl>
      <div><dt>Does</dt><dd>{d.instructions}</dd></div>
      <div><dt>When</dt><dd>{when(d.trigger)}{#if card.nextRuns.length}<small class="mono">{card.nextRuns.join(" · ")}</small>{/if}</dd></div>
      <div>
        <dt>May change</dt>
        <dd>
          {#if card.asked.length && card.state === "open"}
            <span class="note">Nothing unless you tick it. Unticked, it asks you each time.</span>
            {#each card.asked as s (s)}
              <label class="tick"><input type="checkbox" checked={grants.includes(s)} onchange={(e) => (grants = e.currentTarget.checked ? [...grants, s] : grants.filter((g) => g !== s))} /><span class="mono">{toolWords(s)}</span></label>
            {/each}
          {:else}
            Nothing. It reads and looks things up.
          {/if}
        </dd>
      </div>
      <div><dt>If missed</dt><dd>{d.missed === "once" ? "Runs once when OSCAR is next open" : "Skipped"} · times in {d.zone} · {d.notify === "always" ? "tells you every run" : d.notify === "problems" ? "tells you only about problems" : "no notifications"}</dd></div>
      <div><dt>Limits</dt><dd class="mono">{d.budget.steps} steps · {d.budget.seconds} s · {d.budget.tokens.toLocaleString()} tokens · {d.budget.cost ? `$${d.budget.cost}` : "free models only"} · {d.budget.runsPerDay} a day</dd></div>
    </dl>
    {#if card.tainted && card.state === "open"}<p class="warn">This came from a reply that read outside content (a page, a file or a search). Check it is what you asked for.</p>{/if}
    <p class="where">Runs only while OSCAR is running on this PC.</p>
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    <div class="buttons">
      {#if card.state === "open"}
        <button class="btn primary" onclick={confirm}>Create</button>
        <button class="btn" onclick={() => (editing = true)}>Edit first</button>
        <button class="btn" onclick={dismiss}>Dismiss</button>
      {:else if card.state === "created"}
        <button class="btn" onclick={open}>Open in Automations</button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .card { margin: 16px 0 8px; padding: 14px 16px 16px; border: 1px solid var(--rule-2); border-radius: 12px; background: var(--raised); }
  .closed { background: transparent; }
  header { display: flex; justify-content: space-between; align-items: center; }
  .tag { font-size: 12px; color: var(--ink-3); letter-spacing: .03em; }
  .done { font-size: 12.5px; color: var(--sage); }
  .gone { font-size: 12.5px; color: var(--ink-3); }
  h3 { margin: 2px 0 12px; font-weight: 400; font-size: 18px; }
  dl { display: grid; gap: 10px; margin: 0 0 12px; }
  dl > div { display: grid; grid-template-columns: 92px minmax(0, 1fr); gap: 12px; }
  dt { font-size: 12.5px; color: var(--ink-3); padding-top: 1px; }
  dd { margin: 0; font-size: 14px; }
  dd small { display: block; margin-top: 2px; color: var(--ink-3); font-size: 12px; }
  dd.mono { font-size: 12.5px; }
  .note { display: block; font-size: 12.5px; color: var(--ink-3); margin-bottom: 4px; }
  .tick { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .tick input { accent-color: var(--accent-fill); }
  .warn { margin: 0 0 10px; font-size: 13px; color: var(--warn); }
  .where { margin: 0 0 12px; font-size: 12.5px; color: var(--ink-3); }
  .problem { margin: 0 0 10px; font-size: 13px; color: var(--accent); }
  .buttons { display: flex; flex-wrap: wrap; gap: 6px; }
  .card :global(.btn) { display: inline-flex; align-items: center; height: 32px; padding: 0 12px; border-radius: 8px; font-size: 13px; border: 1px solid var(--rule-2); color: var(--ink-2); white-space: nowrap; }
  .card :global(.btn:hover) { background: var(--hover); color: var(--ink); }
  .card :global(.btn.primary) { background: var(--ink); color: var(--paper); border-color: transparent; }
  .card :global(.btn:disabled) { opacity: .5; }
  .card :global(.field) { width: 100%; padding: 8px 11px; border: 1px solid var(--rule-2); border-radius: 9px; background: var(--paper); font-size: 14px; outline: none; }
  .card :global(.field:focus) { border-color: var(--accent-fill); }
  .card :global(.lede) { margin: 0 0 14px; color: var(--ink-2); }
  @media (max-width: 560px) { dl > div { grid-template-columns: 1fr; gap: 2px; } }
</style>
