<!--
  OSCAR asks structured questions; the answers go back as the owner's next message. Once sent,
  the form shows what was answered and stays read-only.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { app } from "../../lib/state.svelte";
  import type { ViewSpec } from "../../lib/markdown";
  let { spec, saved, save }: { spec: ViewSpec; saved: Record<string, unknown>; save: (s: Record<string, unknown>) => void } = $props();
  type Field = { id: string; label: string; kind?: "text" | "number" | "choice"; options?: string[] };
  const fields = $derived((spec.fields as Field[] | undefined) ?? []);
  $effect(() => {
    const ok =
      Array.isArray(fields) && fields.length > 0 && fields.length <= 12 &&
      fields.every((f) => typeof f.id === "string" && typeof f.label === "string" && (f.kind !== "choice" || (Array.isArray(f.options) && f.options.length > 0 && f.options.length <= 12)));
    if (!ok) throw new Error("Invalid form");
  });
  const start = untrack(() => saved);
  let values = $state<Record<string, string>>({ ...((start.values as Record<string, string>) ?? {}) });
  let sent = $state(start.sent === true);
  const ready = $derived(fields.some((f) => String(values[f.id] ?? "").trim()));
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!ready || sent || app.busy) return;
    const lines = fields.filter((f) => String(values[f.id] ?? "").trim()).map((f) => `- ${f.label}: ${String(values[f.id]).trim()}`);
    sent = true;
    save({ values: { ...values }, sent });
    await app.send(`${spec.title ? `${spec.title}\n` : ""}${lines.join("\n")}`);
  }
</script>

<form onsubmit={submit} class:sent>
  {#each fields as f (f.id)}
    {#if f.kind === "choice"}
      <fieldset>
        <legend>{f.label}</legend>
        <div class="chips">
          {#each f.options ?? [] as o}
            <button type="button" aria-pressed={values[f.id] === o} disabled={sent} onclick={() => ((values[f.id] = o), save({ values: { ...values } }))}>{o}</button>
          {/each}
        </div>
      </fieldset>
    {:else}
      <label>
        <span>{f.label}</span>
        <input class="field" type={f.kind === "number" ? "number" : "text"} bind:value={values[f.id]} disabled={sent} oninput={() => save({ values: { ...values } })} />
      </label>
    {/if}
  {/each}
  <div class="foot">
    {#if sent}<span class="done">Sent</span>{:else}<button class="btn primary" type="submit" disabled={!ready || app.busy}>{(spec.submit as string | undefined) ?? "Send answers"}</button>{/if}
  </div>
</form>

<style>
  form { display: grid; gap: 14px; }
  label, fieldset { display: grid; gap: 6px; margin: 0; padding: 0; border: 0; min-width: 0; }
  label span, legend { font-size: 13px; color: var(--ink-2); padding: 0; margin-bottom: 6px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chips button { height: 30px; padding: 0 12px; border-radius: 15px; border: 1px solid var(--rule-2); font-size: 13.5px; color: var(--ink-2); }
  .chips [aria-pressed="true"] { border-color: var(--accent-fill); background: var(--accent-soft); color: var(--ink); }
  .foot { display: flex; justify-content: flex-end; }
  .done { font-size: 13px; color: var(--sage); }
  .sent input { color: var(--ink-2); }
</style>
