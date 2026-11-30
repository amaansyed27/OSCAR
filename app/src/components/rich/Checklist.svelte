<script lang="ts">
  import type { ViewSpec } from "../../lib/markdown";
  let { spec, saved, save }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();

  type Item = string | { text?: string; checked?: boolean };
  const items = $derived((spec.items as Item[] | undefined) ?? []);
  $effect(() => {
    if (!Array.isArray(items) || items.length > 100) throw new Error("Invalid items");
  });
  let ticks = $state<boolean[]>([]);
  $effect.pre(() => {
    ticks = items.map((it, i) => (typeof saved[i] === "boolean" ? (saved[i] as boolean) : typeof it === "object" && !!it.checked));
  });
  const done = $derived(ticks.filter(Boolean).length);
  function toggle(i: number) {
    ticks[i] = !ticks[i];
    save(Object.fromEntries(ticks.map((t, j) => [j, t])));
  }
</script>

<p class="progress"><span class="bar"><i style:width="{items.length ? (done / items.length) * 100 : 0}%"></i></span>{done} of {items.length} done</p>
<ul>
  {#each items as item, i}
    <li class:done={ticks[i]}>
      <button role="checkbox" aria-checked={ticks[i]} onclick={() => toggle(i)}>
        <span class="box"><svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6.5 5 9l4.5-6" /></svg></span>
        <span class="text">{typeof item === "string" ? item : (item.text ?? "")}</span>
      </button>
    </li>
  {/each}
</ul>

<style>
  .progress { display: flex; align-items: center; gap: 10px; margin: -4px 0 8px; font-size: 12.5px; color: var(--ink-3); }
  .bar { width: 72px; height: 4px; border-radius: 2px; background: var(--rule); overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--sage); transition: width var(--mid) var(--ease); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { border-top: 1px solid var(--rule); }
  button { display: flex; gap: 12px; align-items: flex-start; width: 100%; padding: 9px 0; text-align: left; }
  .box { width: 16px; height: 16px; border: 1.5px solid var(--ink-4); border-radius: 5px; flex: none; margin-top: calc((1lh - 16px) / 2); display: grid; place-items: center; transition: background var(--fast) var(--ease), border-color var(--fast) var(--ease); }
  svg { width: 11px; height: 11px; fill: none; stroke: var(--paper); stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; stroke-dasharray: 12; stroke-dashoffset: 12; transition: stroke-dashoffset var(--mid) var(--ease); }
  button:hover .box { border-color: var(--sage); }
  .done .box { background: var(--sage); border-color: var(--sage); }
  .done svg { stroke-dashoffset: 0; }
  .done .text { color: var(--ink-3); text-decoration: line-through; text-decoration-color: var(--ink-4); }
</style>
