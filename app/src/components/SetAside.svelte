<!-- Turns an edit, a regeneration or a branch set aside: folded, never deleted, restorable. -->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import type { Message } from "../lib/types";
  import Icon from "./Icon.svelte";
  import Reply from "./Reply.svelte";
  let { rows, by }: { rows: Message[]; by: number } = $props();
  let open = $state(false);
  let busy = $state(false);
  const owner = $derived(rows.filter((r) => r.role === "user").length);
  // Set aside by a later message (an edit or a regeneration), or by a branch from an earlier reply.
  const label = $derived(rows[0]?.superseded_kind !== "branch" ? (owner === 1 ? "Earlier version" : `Earlier version · ${owner} messages`) : `Set aside by a branch · ${owner} ${owner === 1 ? "message" : "messages"}`);
  async function restore() {
    busy = true;
    try {
      await app.restore(by);
    } finally {
      busy = false;
    }
  }
</script>

<div class="aside" class:open>
  <div class="bar">
    <button class="fold" aria-expanded={open} onclick={() => (open = !open)}><Icon name="chevron" size={13} />{label}</button>
    {#if open}<button class="restore" disabled={busy || app.busy} title={app.busy ? "Wait for the reply to finish" : undefined} onclick={restore}><Icon name="retry" size={13} />Restore this version</button>{/if}
  </div>
  {#if open}
    <div class="rows">
      {#each rows as r (r.id)}
        {#if r.role === "user"}<p class="owner">{r.content}</p>{:else}<Reply id={r.id} text={r.content} details={app.details[r.id]} />{/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .aside { max-width: var(--measure); margin: -14px 0 26px; }
  .bar { display: flex; gap: 6px; align-items: center; }
  .fold, .restore { display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 8px; margin-left: -8px; border-radius: 7px; font-size: 12px; color: var(--ink-3); }
  .fold :global(svg) { transform: rotate(-90deg); transition: transform var(--fast) var(--ease); }
  .open .fold :global(svg) { transform: none; }
  .fold:hover, .restore:hover { background: var(--hover); color: var(--ink); }
  .restore { margin-left: auto; color: var(--accent); }
  .rows { margin-top: 8px; padding-left: 14px; border-left: 2px solid var(--rule-2); opacity: .72; }
  .owner { margin: 0 0 10px; white-space: pre-wrap; color: var(--ink-2); }
  @media (prefers-reduced-motion: reduce) { .fold :global(svg) { transition: none; } }
</style>
