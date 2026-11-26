<!-- Horizontal bars: labels left, values right, bars grow in once. Negative values extend left of a zero line. -->
<script lang="ts">
  import type { ViewSpec } from "../../lib/markdown";
  let { spec }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();

  const data = $derived((spec.data as { label: string; value: number }[] | undefined) ?? []);
  $effect(() => {
    if (!Array.isArray(data) || !data.length || data.length > 100 || data.some((d) => typeof d.label !== "string" || !Number.isFinite(d.value))) throw new Error("Invalid chart");
  });
  const max = $derived(Math.max(...data.map((d) => Math.abs(d.value)), 1));
  const signed = $derived(data.some((d) => d.value < 0));
  const top = $derived(Math.max(...data.map((d) => d.value)));
  let hover = $state<number | null>(null);
  const fmt = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });
</script>

<div class="chart" class:signed role="img" aria-label="{spec.title ?? 'Chart'}: {data.map((d) => `${d.label} ${fmt.format(d.value)}`).join(', ')}">
  {#each data as d, i}
    <div class="row" class:dim={hover !== null && hover !== i} onmouseenter={() => (hover = i)} onmouseleave={() => (hover = null)} role="presentation">
      <span class="label" title={d.label}>{d.label}</span>
      <span class="track">
        <i class:top={d.value === top} class:neg={d.value < 0} style:--w="{(Math.abs(d.value) / max) * (signed ? 50 : 100)}%" style:--d="{i * 40}ms"></i>
      </span>
      <span class="value">{fmt.format(d.value)}</span>
    </div>
  {/each}
</div>

<style>
  .chart { display: grid; gap: 6px; }
  .row { display: grid; grid-template-columns: minmax(90px, 32%) 1fr 64px; align-items: center; gap: 12px; font-size: 14px; transition: opacity var(--fast) var(--ease); }
  .row.dim { opacity: .45; }
  .label { color: var(--ink-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .track { position: relative; height: 22px; }
  .signed .track::before { content: ""; position: absolute; left: 50%; top: -3px; bottom: -3px; width: 1px; background: var(--rule-2); }
  i { position: absolute; left: 0; top: 3px; bottom: 3px; width: var(--w); border-radius: 4px; background: color-mix(in srgb, var(--accent-fill) 55%, var(--paper)); transform-origin: left; animation: grow 520ms var(--ease) both; animation-delay: var(--d); }
  i.top { background: var(--accent-fill); }
  .signed i { left: 50%; }
  .signed i.neg { left: auto; right: 50%; transform-origin: right; background: color-mix(in srgb, var(--ink) 30%, var(--paper)); }
  .value { text-align: right; font-family: "DM Mono", monospace; font-size: 12.5px; color: var(--ink); font-variant-numeric: tabular-nums; }
  @keyframes grow { from { transform: scaleX(0); } }
  @media (prefers-reduced-motion: reduce) { i { animation: none; } }
</style>
