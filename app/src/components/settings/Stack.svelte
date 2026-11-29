<!--
  One usage bar made of provider parts, side by side in their colours. Click it and the bar
  unstacks: each part drops into its own row and stretches from where it sat to its own scale,
  so a sliver of the whole becomes a full reading of that provider alone.
-->
<script lang="ts">
  import type { Part } from "../../lib/usage";

  let {
    title, sub = "", value, valueSub = "", parts, total, open = $bindable(false), low = false, compact = false, empty = "",
  }: { title: string; sub?: string; value: string; valueSub?: string; parts: Part[]; total: number; open?: boolean; low?: boolean; compact?: boolean; empty?: string } = $props();

  // Where each part sits in the stacked bar, as percentages of the whole.
  const segs = $derived.by(() => {
    let at = 0;
    return parts.map((p) => {
      const w = total > 0 ? Math.min(100 - at, (p.used / total) * 100) : 0;
      const seg = { ...p, left: at, w };
      at += w;
      return seg;
    });
  });
  const opens = $derived(parts.length > 0);
</script>

<div class="stack" class:open class:compact class:low>
  <button class="meter" aria-expanded={opens ? open : undefined} disabled={!opens} onclick={() => (open = !open)}>
    <span class="t"><b>{title}{#if opens}<i class="chev" aria-hidden="true">›</i>{/if}</b>{#if sub}<small>{sub}</small>{/if}</span>
    <span class="bar" role="img" aria-label="{title}: {value} {valueSub}">
      {#each segs as p (p.id)}<i style:left="{p.left}%" style:width="{p.w}%" style:background={p.color}></i>{/each}
    </span>
    <span class="v"><b>{value}</b>{#if valueSub}<small>{valueSub}</small>{/if}</span>
  </button>
  <div class="kids" class:open aria-hidden={!open}>
    <div>
      {#each segs as p, i (p.id)}
        {@const to = p.of ? Math.min(100, (p.used / p.of) * 100) : 0}
        <div class="kid" style:transition-delay="{open ? 40 + i * 55 : 0}ms">
          <span class="name"><i class="dot" style:background={p.color}></i>{p.label}</span>
          <span class="bar" class:nolimit={!p.of}>
            <i style:left="{open ? 0 : p.left}%" style:width="{open ? to : p.w}%" style:background={p.color} style:transition-delay="{open ? 90 + i * 55 : 0}ms"></i>
          </span>
          <span class="pct">{p.note}</span>
        </div>
      {/each}
      {#if !parts.length && empty}<p class="empty">{empty}</p>{/if}
    </div>
  </div>
</div>

<style>
  .stack { border-top: 1px solid var(--rule); }
  .meter { display: grid; grid-template-columns: 210px 1fr 150px; align-items: center; gap: 22px; width: 100%; padding: 15px 0; text-align: left; }
  .meter:disabled { cursor: default; }
  .t b { display: flex; align-items: center; font-weight: 400; font-size: 15px; }
  .t small, .v small { display: block; font-size: 12.5px; color: var(--ink-3); }
  .chev { font-style: normal; font-size: 13px; color: var(--ink-4); margin-left: 7px; transition: transform var(--mid) var(--spring); }
  .open .chev { transform: rotate(90deg); color: var(--ink-2); }
  .meter:not(:disabled):hover .bar { box-shadow: 0 0 0 3px var(--hover); }
  .v { text-align: right; }
  .v b { font-weight: 300; font-size: 22px; font-variant-numeric: tabular-nums; line-height: 1.2; }
  .low .v b { color: var(--accent); }
  .bar { position: relative; display: block; height: 9px; border-radius: 5px; background: var(--rule); overflow: hidden; transition: box-shadow var(--fast) var(--ease); }
  .bar i { position: absolute; top: 0; bottom: 0; display: block; }
  .meter .bar i { transition: left 420ms var(--spring), width 420ms var(--spring), opacity var(--mid) var(--ease); }
  .meter .bar i + i { box-shadow: -1.5px 0 0 var(--paper); }
  /* Unstacked, the whole bar fades back so the rows carry the reading. */
  .open .meter .bar i { opacity: .38; }

  .kids { display: grid; grid-template-rows: 0fr; transition: grid-template-rows 280ms var(--ease); }
  .kids.open { grid-template-rows: 1fr; }
  .kids > div { overflow: hidden; }
  .kids > div > :last-child { margin-bottom: 14px; }
  .kid { display: grid; grid-template-columns: 210px 1fr 150px; gap: 22px; align-items: center; padding: 5px 0; font-size: 13.5px; opacity: 0; transform: translateY(-16px) scale(.98); transition: opacity 200ms var(--ease), transform 360ms var(--spring); }
  .kids.open .kid { opacity: 1; transform: none; }
  .name { display: flex; align-items: center; gap: 9px; padding-left: 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--ink-2); }
  .dot { flex: none; width: 8px; height: 8px; border-radius: 50%; }
  .kid .bar { height: 6px; }
  .kid .bar i { border-radius: 3px; transition: left 520ms var(--spring), width 520ms var(--spring); }
  .kid .bar.nolimit { background: repeating-linear-gradient(90deg, var(--rule-2) 0 4px, transparent 4px 8px); }
  .pct { text-align: right; font-size: 12.5px; color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-variant-numeric: tabular-nums; }
  .empty { margin: 4px 0 0; font-size: 13px; color: var(--ink-3); }

  /* In the ring's popover: title and value over a full-width bar. */
  .compact { border-top: 0; }
  .compact .meter { grid-template-columns: 1fr auto; gap: 6px 12px; padding: 10px 0 8px; }
  .compact .meter .bar { grid-column: 1 / -1; grid-row: 2; height: 7px; }
  .compact .t b { font-size: 13.5px; }
  .compact .t small { display: none; }
  .compact .v b { font-size: 15px; font-weight: 400; }
  .compact .v small { display: inline; margin-left: 5px; }
  .compact .v { display: flex; align-items: baseline; }
  .compact .kid { grid-template-columns: 100px 1fr 128px; gap: 10px; font-size: 12.5px; padding: 3px 0; }
  .compact .pct { font-size: 11.5px; }

  @media (max-width: 860px) {
    .meter, .kid { grid-template-columns: 1fr auto; gap: 6px 14px; }
    .meter .bar { grid-column: 1 / -1; grid-row: 2; }
    .kid .bar { grid-column: 1 / -1; grid-row: 2; }
  }
  @media (prefers-reduced-motion: reduce) {
    .kid, .kid .bar i, .meter .bar i, .kids, .chev { transition: none !important; }
  }
</style>
