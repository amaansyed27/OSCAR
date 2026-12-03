<!--
  A model's Thinking setting: Automatic (what the provider lists or documents, else the
  protocol's usual field, confirmed by the next check), None, Off·On, Low·Medium·High, or
  Custom level names with the request field or JSON path that carries them. Anything but
  Automatic is the owner's own and wins over every other source.
-->
<script lang="ts">
  import type { Thinking } from "../../lib/types";

  let { value = null, label, change }: { value?: Thinking | null; label: string; change: (t: Thinking | null) => void } = $props();

  const MODES = [
    { id: "auto", label: "Automatic" },
    { id: "none", label: "None" },
    { id: "offon", label: "Off · On" },
    { id: "lmh", label: "Low · Medium · High" },
    { id: "custom", label: "Custom…" },
  ];
  // svelte-ignore state_referenced_locally
  let mode = $state(value?.mode ?? "auto");
  // svelte-ignore state_referenced_locally
  let levels = $state(value?.levels?.join(", ") ?? "");
  // svelte-ignore state_referenced_locally
  let field = $state(value?.field ?? "reasoning_effort");

  function emit() {
    if (mode === "auto") return change(null);
    if (mode !== "custom") return change({ mode, levels: [], field: "" });
    const names = levels.split(",").map((l) => l.trim()).filter(Boolean);
    if (names.length && field.trim()) change({ mode, levels: names, field: field.trim() });
  }
</script>

<span class="thinking">
  <select class="field" bind:value={mode} onchange={emit} aria-label="Thinking for {label}">
    {#each MODES as m (m.id)}<option value={m.id}>{m.label}</option>{/each}
  </select>
  {#if mode === "custom"}
    <span class="custom">
      <input class="field mono" bind:value={levels} onchange={emit} placeholder="fast, deep" aria-label="Level names for {label}" spellcheck="false" />
      <input class="field mono" bind:value={field} onchange={emit} placeholder="reasoning_effort" aria-label="Request field for {label}" spellcheck="false" />
    </span>
  {/if}
</span>

<style>
  .thinking { display: contents; }
  /* Beats Settings' own .field padding, which clipped the text at this height. */
  .thinking select.field { height: 30px; padding: 0 6px 0 9px; font-size: 12.5px; line-height: normal; }
  .custom { grid-column: 1 / -1; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 8px; padding: 2px 0 6px 26px; }
  .custom input.field { height: 30px; padding: 0 10px; }
  .mono { font-family: "DM Mono", monospace; font-size: 12.5px; }
</style>
