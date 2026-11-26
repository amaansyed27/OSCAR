<script lang="ts">
  import { untrack } from "svelte";
  import type { ViewSpec } from "../../lib/markdown";
  let { spec, saved, save }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();

  const columns = $derived((spec.columns as string[] | undefined) ?? []);
  const rows = $derived(((spec.rows ?? spec.data) as unknown[][] | undefined) ?? []);
  $effect(() => {
    if (!Array.isArray(columns) || columns.length > 15 || !Array.isArray(rows) || rows.length > 300 || rows.some((r) => !Array.isArray(r) || r.length > 15))
      throw new Error("Invalid table");
  });
  // Saved state seeds the view once; after that the owner's clicks own it.
  const start = untrack(() => saved);
  let sort = $state<number | null>(typeof start.sort === "number" ? start.sort : null);
  let direction = $state<number>(typeof start.direction === "number" ? start.direction : 1);
  let filter = $state(typeof start.filter === "string" ? start.filter : "");
  const numeric = $derived(columns.map((_, i) => rows.length > 0 && rows.every((r) => typeof r[i] === "number" || /^[-−]?[\d,.]+%?$/.test(String(r[i] ?? "")))));
  const shown = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    let out = q ? rows.filter((r) => r.join(" ").toLowerCase().includes(q)) : rows;
    if (sort !== null) {
      const i = sort;
      out = [...out].sort((a, b) => String(a[i]).localeCompare(String(b[i]), undefined, { numeric: true }) * direction);
    }
    return out;
  });
  function by(i: number) {
    direction = sort === i ? -direction : 1;
    sort = i;
    save({ sort, direction, filter });
  }
  const format = (v: unknown) => (typeof v === "number" ? new Intl.NumberFormat().format(v) : String(v ?? "").slice(0, 1200));
</script>

{#if rows.length > 6}
  <input class="filter" type="search" placeholder="Filter {rows.length} rows" aria-label="Filter rows" bind:value={filter} oninput={() => save({ sort, direction, filter })} />
{/if}
<div class="wrap scroll">
  <table>
    <thead>
      <tr>
        {#each columns as name, i}
          <th class:num={numeric[i]} aria-sort={sort === i ? (direction > 0 ? "ascending" : "descending") : "none"}>
            <button onclick={() => by(i)}>{name}<span class="arrow" class:on={sort === i}>{sort === i && direction < 0 ? "↓" : "↑"}</span></button>
          </th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each shown as row}
        <tr>{#each row as cell, i}<td class:num={numeric[i]} class:first={i === 0}>{format(cell)}</td>{/each}</tr>
      {/each}
    </tbody>
  </table>
  {#if !shown.length}<p class="none">No rows match “{filter}”.</p>{/if}
</div>

<style>
  .filter { width: 100%; max-width: 260px; margin: 0 0 10px; padding: 6px 10px; border: 1px solid var(--rule-2); border-radius: 8px; background: var(--paper); font-size: 13.5px; }
  .wrap { margin: 0 -18px -18px; padding: 0 18px 10px; }
  table { width: 100%; border-collapse: collapse; font-size: 14.5px; }
  th { text-align: left; font-weight: 400; font-size: 12.5px; color: var(--ink-3); border-bottom: 1px solid var(--rule-2); padding: 0; }
  th button { display: inline-flex; gap: 4px; padding: 4px 10px 8px 0; color: inherit; }
  th button:hover { color: var(--ink); }
  .arrow { opacity: 0; font-size: 11px; }
  th button:hover .arrow, .arrow.on { opacity: 1; color: var(--accent); }
  td { padding: 9px 12px 9px 0; border-bottom: 1px solid var(--rule); vertical-align: top; }
  tr:last-child td { border-bottom: 0; }
  tbody tr:hover td { background: var(--hover); }
  .first { color: var(--ink); }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  th.num button { flex-direction: row-reverse; padding-right: 0; padding-left: 10px; }
  td.num { padding-right: 0; padding-left: 12px; }
  .none { color: var(--ink-3); font-size: 13.5px; margin: 10px 0 0; }
</style>
