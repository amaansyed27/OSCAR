<!-- Adjustable variables and a result that follows them: "what if" for a formula. -->
<script lang="ts">
  import { untrack } from "svelte";
  import type { ViewSpec } from "../../lib/markdown";
  import { evaluate } from "../../lib/formula";
  let { spec, saved, save }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();
  type Variable = { id: string; label?: string; min: number; max: number; step?: number; value?: number; unit?: string };
  const variables = $derived((spec.variables as Variable[] | undefined) ?? []);
  const formula = $derived(String(spec.formula ?? ""));
  $effect(() => {
    const ok =
      Array.isArray(variables) && variables.length > 0 && variables.length <= 6 &&
      variables.every((v) => /^[A-Za-z_]\w*$/.test(v.id) && Number.isFinite(v.min) && Number.isFinite(v.max) && v.max > v.min);
    if (!ok) throw new Error("Invalid explainer");
    evaluate(formula, Object.fromEntries(variables.map((v) => [v.id, v.value ?? v.min])));
  });
  const start = untrack(() => saved);
  let values = $state<Record<string, number>>({});
  $effect.pre(() => {
    const kept = (start.values as Record<string, number>) ?? {};
    values = Object.fromEntries(variables.map((v) => [v.id, typeof kept[v.id] === "number" ? kept[v.id] : (v.value ?? v.min)] as [string, number]));
  });
  const result = $derived.by(() => {
    try {
      return evaluate(formula, values);
    } catch {
      return NaN;
    }
  });
  const fmt = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });
</script>

<div class="explainer">
  {#each variables as v (v.id)}
    <label>
      <span class="name">{v.label ?? v.id}</span>
      <output class="mono">{fmt.format(values[v.id] ?? 0)}{v.unit ?? ""}</output>
      <input type="range" min={v.min} max={v.max} step={v.step ?? (v.max - v.min) / 100} bind:value={values[v.id]} oninput={() => save({ values: { ...values } })} style:--p="{(((values[v.id] ?? v.min) - v.min) / (v.max - v.min)) * 100}%" />
    </label>
  {/each}
  <p class="result" aria-live="polite"><span>{(spec.result as string | undefined) ?? "Result"}</span><strong class="mono">{Number.isFinite(result) ? fmt.format(result) : "—"}</strong></p>
</div>

<style>
  .explainer { display: grid; gap: 14px; }
  label { display: grid; grid-template-columns: 1fr auto; gap: 6px 12px; }
  .name { color: var(--ink-2); font-size: 14px; }
  output { font-size: 14px; color: var(--ink); }
  input { grid-column: 1 / -1; width: 100%; appearance: none; height: 4px; border-radius: 2px; background: linear-gradient(to right, var(--accent-fill) var(--p), var(--rule-2) var(--p)); }
  input::-webkit-slider-thumb { appearance: none; width: 18px; height: 18px; border-radius: 50%; background: var(--raised); border: 1.5px solid var(--accent-fill); box-shadow: var(--shadow); cursor: grab; }
  input:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 4px; }
  .result { display: flex; justify-content: space-between; align-items: baseline; margin: 4px 0 0; padding-top: 12px; border-top: 1px solid var(--rule); }
  .result span { color: var(--ink-2); font-size: 14px; }
  .result strong { font-size: 22px; font-weight: 400; color: var(--ink); }
</style>
