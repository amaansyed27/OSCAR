<!--
  The margin beside a reply: what OSCAR did and what it drew on. It is the transparency,
  written like notes in a book's margin. Nothing is shown when there is nothing to say.
-->
<script lang="ts">
  import { stepLabel, type LiveStep } from "../lib/state.svelte";
  import type { ReplyDetails } from "../lib/types";
  import { app } from "../lib/state.svelte";

  let { details, steps, live = false, narration = "" }: { details?: ReplyDetails; steps?: LiveStep[]; live?: boolean; narration?: string } = $props();
  const activity = $derived(steps ?? details?.activity ?? []);
  const memories = $derived(details?.memories ?? []);
  const sources = $derived(details?.sources ?? []);
  const empty = $derived(!live && !activity.length && !memories.length && !sources.length);
</script>

{#if !empty}
  <aside class="margin" aria-label={live ? "What OSCAR is doing" : "How this reply was made"}>
    {#if activity.length}
      <div class="note">
        <b>Did</b>
        {#each activity as step}
          <div class="line" class:failed={step.ok === false} class:running={step.ok === null}>
            <span class="mark" aria-hidden="true">{step.ok === null ? "" : step.ok ? "●" : "✕"}</span>
            <span>{stepLabel(step)}</span>
          </div>
        {/each}
      </div>
    {/if}
    {#if memories.length}
      <div class="note">
        <b>Remembered</b>
        {#each memories as m}
          <div class="line" class:replaced={m.replaced}>
            <span class="mark" aria-hidden="true">●</span>
            <span>{m.text} <cite>#{m.source}</cite>{#if m.replaced}<em> · since corrected</em>{/if}</span>
          </div>
        {/each}
      </div>
    {/if}
    {#if sources.length}
      <div class="note">
        <b>Sources</b>
        {#each sources as s}
          <button class="line source" onclick={() => app.openLink(s.url)} title={s.url}>
            <cite>{s.ref}</cite><span>{s.title}</span>
          </button>
        {/each}
      </div>
    {/if}
    {#if live}
      <div class="note now"><b>Now</b><div class="line live">{narration}…</div></div>
    {/if}
  </aside>
{/if}

<style>
  .margin { font-size: 13px; line-height: 1.5; color: var(--ink-2); max-width: 340px; animation: fade var(--mid) var(--ease); }
  .note { padding: 10px 0; border-top: 1px solid var(--rule); }
  .note:first-child { border-top: 0; padding-top: 2px; }
  b { display: block; font-weight: 400; font-size: 12px; letter-spacing: .03em; color: var(--ink-3); margin-bottom: 4px; }
  .line { display: flex; gap: 8px; align-items: baseline; padding: 1px 0; text-align: left; }
  .mark { color: var(--sage); font-size: 8px; transform: translateY(-2px); width: 8px; flex: none; }
  .failed .mark { color: var(--accent); font-size: 10px; }
  .failed { color: var(--ink-3); }
  .running .mark { width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid var(--accent-fill); border-right-color: transparent; transform: translateY(1px); animation: spin .8s linear infinite; }
  .replaced { color: var(--ink-3); }
  .replaced .mark { color: var(--ink-4); }
  em { font-style: normal; color: var(--ink-3); }
  cite { font-style: normal; font-family: "DM Mono", monospace; font-size: 11px; color: var(--accent); background: var(--accent-soft); border-radius: 4px; padding: 0 4px; white-space: nowrap; }
  .source:hover span { color: var(--ink); text-decoration: underline; text-underline-offset: 2px; }
  .live { color: var(--accent); }
  @keyframes spin { to { transform: translateY(1px) rotate(360deg); } }
  @keyframes fade { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .running .mark { animation: none; } }
</style>
