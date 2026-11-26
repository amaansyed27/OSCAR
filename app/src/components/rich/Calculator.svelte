<script lang="ts">
  import type { ViewSpec } from "../../lib/markdown";
  let { spec, saved, save }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();
  type Input = { label?: string; value?: number; unit?: string };
  const operation = $derived(spec.operation as string);
  const inputs = $derived((spec.inputs as Input[] | undefined) ?? []);
  $effect(() => {
    if (!["sum", "product", "compound", "loan"].includes(operation) || !Array.isArray(inputs) || inputs.length > 8) throw new Error("Unsupported calculator");
  });
  let values = $state<string[]>([]);
  $effect.pre(() => {
    const kept = Array.isArray(saved.values) ? (saved.values as string[]) : [];
    values = inputs.map((it, i) => kept[i] ?? String(it.value ?? 0));
  });
  const result = $derived.by(() => {
    const n = values.map(Number);
    if (!n.every(Number.isFinite)) return NaN;
    if (operation === "sum") return n.reduce((a, b) => a + b, 0);
    if (operation === "product") return n.reduce((a, b) => a * b, 1);
    const [a = 0, b = 0, c = 0] = n;
    if (operation === "compound" && n.length >= 3) return a * Math.pow(1 + b / 100, c);
    if (operation === "loan" && n.length >= 3) {
      const r = b / 1200;
      return r === 0 ? a / c : (a * r) / (1 - Math.pow(1 + r, -c));
    }
    return NaN;
  });
  const label = $derived((spec.result as string | undefined) ?? { sum: "Total", product: "Product", compound: "Final amount", loan: "Monthly payment" }[operation] ?? "Result");
</script>

<div class="calc">
  <div class="inputs">
    {#each inputs as input, i}
      <label>
        <span>{input.label ?? `Value ${i + 1}`}</span>
        <input type="number" step="any" bind:value={values[i]} oninput={() => save({ values })} />
      </label>
    {/each}
  </div>
  <output>
    <span>{label}</span>
    <strong>{Number.isFinite(result) ? new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 }).format(result) : "—"}</strong>
    {#if !Number.isFinite(result)}<small>Enter numbers in every field.</small>{/if}
  </output>
</div>

<style>
  .calc { display: grid; grid-template-columns: 1fr minmax(160px, 38%); gap: 18px; align-items: end; }
  .inputs { display: grid; gap: 10px; }
  label { display: grid; gap: 3px; font-size: 12.5px; color: var(--ink-3); }
  input { padding: 7px 10px; border: 1px solid var(--rule-2); border-radius: 8px; background: var(--paper); font-family: "DM Mono", monospace; font-size: 14px; }
  output { display: grid; gap: 2px; padding: 12px 14px; border-radius: 10px; background: var(--accent-soft); }
  output span { font-size: 12.5px; color: var(--ink-2); }
  strong { font-weight: 300; font-size: 28px; line-height: 1.15; color: var(--ink); font-variant-numeric: tabular-nums; }
  small { color: var(--ink-3); }
  @media (max-width: 560px) { .calc { grid-template-columns: 1fr; } }
</style>
