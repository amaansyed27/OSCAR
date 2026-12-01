<!--
  "Tell OSCAR": the owner says what to do in their words, OSCAR reads it back as one sentence
  with parts to tap, asks at most one question, and nothing exists until Save it.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { nextNotify, sentence } from "../../lib/automations";
  import type { Automation, Described, Draft } from "../../lib/types";

  let { advanced, saved, google }: {
    advanced: (d: Draft | null) => void;
    saved: (a: Automation) => void;
    /** Whether Google is connected, for "works best with". */
    google: boolean;
  } = $props();
  let text = $state("");
  let described = $state<Described | null>(null);
  let draft = $state<Draft | null>(null);
  let busy = $state(false);
  let problem = $state("");
  let input = $state<HTMLInputElement>();

  export function focus() {
    input?.focus();
  }
  /** Drafts from the given words (a suggestion uses this too). */
  export async function run(words?: string, answer?: { question: string; answer: string }) {
    if (words !== undefined) text = words;
    if (!text.trim() || busy) return;
    busy = true;
    problem = "";
    try {
      described = await app.call("describeAutomation", { text: text.trim(), question: answer?.question ?? null, answer: answer?.answer ?? null });
      draft = described.draft ? $state.snapshot(described.draft) as Draft : null;
      if (!draft) problem = described.problem ?? "OSCAR couldn't make that into an automation. Try saying when, and what to do.";
    } catch (e) {
      problem = (e as Error).message;
    }
    busy = false;
  }
  async function save() {
    if (!draft) return;
    busy = true;
    problem = "";
    try {
      const a = await app.call("saveAutomation", { draft });
      await app.loadAutomations();
      text = "";
      described = null;
      draft = null;
      saved(a);
    } catch (e) {
      problem = (e as Error).message;
    }
    busy = false;
  }
  const s = $derived(draft ? sentence(draft) : null);
  const next = $derived(described?.nextRuns[0] ? new Date(described.nextRuns[0]).toLocaleString(undefined, { weekday: "short", hour: "2-digit", minute: "2-digit" }) : "");
  const goAccounts = () => ((app.settingsSection = "accounts"), (app.page = "settings"));
</script>

<form class="tell" onsubmit={(e) => (e.preventDefault(), run())}>
  <input bind:this={input} bind:value={text} placeholder="Every weekday at 8, sum up what's new in my inbox" aria-label="Tell OSCAR what to do on its own" maxlength="600" />
  <button class="btn primary" disabled={!text.trim() || busy}>{busy && !draft ? "Drafting…" : "Draft"}</button>
</form>

{#if problem}<p class="bad">{problem}</p>{/if}

{#if draft && s}
  <div class="back" aria-live="polite">
    <p class="play">
      <button class="part" onclick={() => draft && advanced(draft)} title="Change when it runs">{s.when.charAt(0).toUpperCase() + s.when.slice(1)}</button>:
      <button class="part" onclick={() => draft && advanced(draft)} title="Change what it does">{s.what}</button>.
      OSCAR <button class="part" onclick={() => draft && (draft.notify = nextNotify[draft.notify])} title="Tap to change">{s.tell}</button>.
      {#if described?.worksBestWith === "google" && !google}<span class="quiet">Works best with Gmail · <button class="link" onclick={goAccounts}>Connect</button></span>{/if}
    </p>
    {#if described?.question}
      {@const q = described.question}
      <div class="q"><span>{q.text}</span>
        {#each q.options as o}<button class="btn" disabled={busy} onclick={() => run(undefined, { question: q.text, answer: o })}>{o}</button>{/each}
      </div>
    {/if}
    <p class="go">
      <button class="btn primary" disabled={busy} onclick={save}>Save it</button>
      {#if next}<span class="quiet mono">first run {next}</span>{/if}
      <button class="link" onclick={() => draft && advanced(draft)}>Advanced</button>
      <button class="link" onclick={() => ((described = null), (draft = null), input?.focus())}>Start over</button>
    </p>
  </div>
{:else}
  <p class="hand"><button class="link" onclick={() => advanced(null)}>Make one by hand</button></p>
{/if}

<style>
  .tell { display: flex; align-items: center; gap: 10px; padding: 8px 8px 8px 16px; border-radius: 14px; background: var(--raised); box-shadow: var(--shadow), 0 0 0 1px var(--rule); max-width: 640px; }
  .tell:focus-within { box-shadow: var(--shadow), 0 0 0 1px var(--rule-2); }
  .tell input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; font-size: 15px; padding: 4px 0; }
  .tell input::placeholder { color: var(--ink-3); }
  .back { max-width: 640px; animation: rise var(--fast) var(--ease); }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
  @media (prefers-reduced-motion: reduce) { .back { animation: none; } }
  .play { margin: 14px 0 0; font-size: 17px; line-height: 1.75; color: var(--ink-2); }
  .part { font: inherit; color: var(--ink); border-bottom: 1.5px dotted var(--accent-fill); padding: 0; transition: border-color var(--fast) var(--ease); }
  .part:hover { border-bottom-style: solid; }
  .quiet { color: var(--ink-3); font-size: 13px; margin-left: 4px; }
  .q { margin-top: 10px; display: flex; flex-wrap: wrap; gap: 6px; align-items: center; font-size: 13.5px; color: var(--ink-2); }
  .q span { margin-right: 4px; }
  .q .btn { height: 26px; font-size: 12.5px; }
  .go { margin: 14px 0 0; display: flex; flex-wrap: wrap; align-items: center; gap: 14px; }
  .hand { margin: 10px 0 0 16px; }
  .link { color: var(--ink-3); font-size: 13px; text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .link:hover { color: var(--ink); }
  .bad { margin: 10px 0 0; color: var(--accent); font-size: 13px; max-width: 640px; }
</style>
