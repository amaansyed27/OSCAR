<!--
  What the model thought before it answered, folded into one quiet line. Only models whose
  provider streams their thinking have one.
-->
<script lang="ts">
  import type { ReplyDetails } from "../lib/types";
  import Icon from "./Icon.svelte";
  let { details }: { details?: ReplyDetails } = $props();
  const thought = $derived(details?.usage?.thought?.trim() ?? "");
  const ms = $derived(details?.usage?.thought_ms ?? 0);
  const took = $derived(ms < 1000 ? "a moment" : ms < 60_000 ? `${Math.round(ms / 1000)}s` : `${Math.floor(ms / 60_000)}m ${Math.round((ms % 60_000) / 1000)}s`);
  let open = $state(false);
</script>

{#if thought}
  <div class="thought">
    <button class="line" onclick={() => (open = !open)} aria-expanded={open}>
      <span>Thought for {took}</span>
      <span class="chev" class:open><Icon name="chevron" size={13} /></span>
    </button>
    {#if open}<div class="text">{thought}</div>{/if}
  </div>
{/if}

<style>
  .thought { margin: -4px 0 10px; font-size: 13px; color: var(--ink-3); }
  .line { display: inline-flex; align-items: center; gap: 7px; min-height: 24px; }
  .line:hover { color: var(--ink); }
  .chev { display: inline-grid; transition: transform var(--fast) var(--ease); }
  .chev.open { transform: rotate(90deg); }
  .text { margin: 6px 0 4px 5px; padding: 2px 0 2px 14px; border-left: 1px solid var(--rule-2); max-height: 320px; overflow-y: auto; white-space: pre-wrap; line-height: 1.6; color: var(--ink-2); max-width: 68ch; animation: fade var(--mid) var(--ease); }
  @keyframes fade { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .text, .chev { animation: none; transition: none; } }
</style>
