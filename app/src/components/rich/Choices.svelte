<!-- A quick pick: one click sends the choice as the owner's reply. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { app } from "../../lib/state.svelte";
  import type { ViewSpec } from "../../lib/markdown";
  let { spec, saved, save }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();
  const options = $derived((spec.options as string[] | undefined) ?? []);
  $effect(() => {
    if (!Array.isArray(options) || !options.length || options.length > 10 || options.some((o) => typeof o !== "string")) throw new Error("Invalid choices");
  });
  let picked = $state<string | null>((untrack(() => saved).picked as string) ?? null);
  async function pick(o: string) {
    if (picked || app.busy) return;
    picked = o;
    save({ picked });
    await app.send(o);
  }
</script>

{#if spec.question}<p class="q">{spec.question}</p>{/if}
<div class="chips" role="group" aria-label={(spec.question as string) ?? "Choices"}>
  {#each options as o}
    <button aria-pressed={picked === o} disabled={!!picked && picked !== o} onclick={() => pick(o)}>{o}</button>
  {/each}
</div>

<style>
  .q { margin: 0 0 10px; }
  .chips { display: flex; flex-wrap: wrap; gap: 8px; }
  button { min-height: 34px; padding: 4px 14px; border-radius: 17px; border: 1px solid var(--rule-2); font-size: 14px; color: var(--ink); background: var(--raised); transition: background var(--fast) var(--ease), border-color var(--fast) var(--ease); }
  button:hover:not(:disabled) { border-color: var(--accent-fill); }
  [aria-pressed="true"] { border-color: var(--accent-fill); background: var(--accent-soft); }
  button:disabled:not([aria-pressed="true"]) { opacity: 0.45; }
</style>
