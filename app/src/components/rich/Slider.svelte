<script lang="ts">
  import type { ViewSpec } from "../../lib/markdown";
  let { spec, saved, save }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();
  const min = $derived(spec.min as number);
  const max = $derived(spec.max as number);
  const step = $derived(Number.isFinite(spec.step) && (spec.step as number) > 0 ? (spec.step as number) : 1);
  $effect(() => {
    if (!Number.isFinite(min) || !Number.isFinite(max) || max <= min) throw new Error("Invalid slider");
  });
  let value = $state(0);
  $effect.pre(() => {
    value = typeof saved.value === "number" ? saved.value : ((spec.value as number | undefined) ?? min);
  });
</script>

<label class="slider">
  <span class="name">{(spec.label as string | undefined) ?? "Value"}</span>
  <output class="mono">{new Intl.NumberFormat().format(value)}{(spec.unit as string | undefined) ?? ""}</output>
  <input type="range" {min} {max} {step} bind:value oninput={() => save({ value })} style:--p="{((value - min) / (max - min)) * 100}%" />
  <span class="ends mono"><span>{min}</span><span>{max}</span></span>
</label>

<style>
  .slider { display: grid; grid-template-columns: 1fr auto; gap: 6px 12px; }
  .name { color: var(--ink-2); font-size: 14px; }
  output { font-size: 18px; color: var(--ink); }
  input { grid-column: 1 / -1; width: 100%; appearance: none; height: 4px; border-radius: 2px; background: linear-gradient(to right, var(--accent-fill) var(--p), var(--rule-2) var(--p)); }
  input::-webkit-slider-thumb { appearance: none; width: 18px; height: 18px; border-radius: 50%; background: var(--raised); border: 1.5px solid var(--accent-fill); box-shadow: var(--shadow); cursor: grab; }
  .ends { grid-column: 1 / -1; display: flex; justify-content: space-between; color: var(--ink-3); font-size: 11.5px; }
</style>
