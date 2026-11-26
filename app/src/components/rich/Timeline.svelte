<script lang="ts">
  import type { ViewSpec } from "../../lib/markdown";
  let { spec }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();
  type Item = string | { date?: string; text?: string; label?: string };
  const items = $derived((spec.items as Item[] | undefined) ?? []);
  $effect(() => {
    if (!Array.isArray(items) || items.length > 100) throw new Error("Invalid items");
  });
</script>

<ol>
  {#each items as item, i}
    <li style:--d="{i * 50}ms">
      <span class="dot"></span>
      {#if typeof item === "string"}
        <p>{item}</p>
      {:else}
        {#if item.date}<span class="date mono">{item.date}</span>{/if}
        <p>{item.text ?? item.label ?? ""}</p>
      {/if}
    </li>
  {/each}
</ol>

<style>
  ol { list-style: none; margin: 0; padding: 0 0 0 4px; position: relative; }
  li { position: relative; padding: 0 0 16px 22px; animation: in var(--mid) var(--ease) both; animation-delay: var(--d); }
  li:last-child { padding-bottom: 0; }
  li::before { content: ""; position: absolute; left: 3.5px; top: 14px; bottom: -6px; width: 1px; background: var(--rule-2); }
  li:last-child::before { display: none; }
  .dot { position: absolute; left: 0; top: 7px; width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid var(--accent-fill); background: var(--raised); }
  li:last-child .dot { background: var(--accent-fill); }
  .date { display: block; color: var(--ink-3); font-size: 12px; margin-bottom: 1px; }
  p { margin: 0; }
  @keyframes in { from { opacity: 0; transform: translateX(-4px); } }
  @media (prefers-reduced-motion: reduce) { li { animation: none; } }
</style>
