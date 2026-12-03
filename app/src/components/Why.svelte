<!--
  Why did you say that: what shaped this reply, from what OSCAR recorded when it wrote it —
  the model and why, what it read, and the style layers that applied.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { shortName } from "../lib/models";
  import type { ReplyDetails } from "../lib/types";
  import TraceView from "./TraceView.svelte";
  let { details, message }: { details: ReplyDetails; message: number } = $props();
  const used = $derived(details.usage?.model ? `${details.usage.provider}::${details.usage.model}` : "");
  const planned = $derived(details.route?.[0] ?? "");
  const model = $derived.by(() => {
    if (!used) return "No model answered.";
    const name = shortName(used, app.models);
    if (details.model_override) return `${name}, picked for this message.`;
    if (planned && planned !== used) return `${name}, because ${shortName(planned, app.models)} was unavailable.`;
    return `${name}, your chosen model.`;
  });
  const memories = $derived(details.memories?.filter((m) => !m.replaced) ?? []);
  const read = $derived(
    [
      memories.length && `${memories.length} ${memories.length === 1 ? "memory" : "memories"}`,
      details.sources?.length && `${details.sources.length} web ${details.sources.length === 1 ? "source" : "sources"}`,
      details.document_sources?.length && `${details.document_sources.length} from your files`,
      details.activity?.length && `${details.activity.length} ${details.activity.length === 1 ? "tool step" : "tool steps"}`,
    ].filter(Boolean) as string[],
  );
  const visuals = $derived({ off: "off", less: "rarely", more: "often" }[details.visuals ?? ""] ?? "when they help");
</script>

<div class="why">
  <dl>
    <dt>Model</dt>
    <dd>{model}</dd>
    {#if details.decision?.explanation}<dt>Plan</dt><dd>{details.decision.explanation}</dd>{/if}
    <dt>Read</dt>
    <dd>{read.length ? read.join(" · ") : "Only this conversation."}</dd>
    <dt>Style</dt>
    <dd>
      {#if details.style?.length}
        <ol>{#each details.style as s}<li>{s}</li>{/each}</ol>
      {:else}
        Defaults. Set yours in Settings → About you.
      {/if}
      <span class="small">Visuals {visuals}. Style never changes what OSCAR may do.</span>
    </dd>
    <dt>Trace</dt>
    <dd><TraceView {message} /></dd>
  </dl>
</div>

<style>
  .why { margin-top: 10px; padding: 12px 14px; border-radius: 10px; background: var(--sunk); font-size: 13px; }
  dl { display: grid; grid-template-columns: 56px 1fr; gap: 8px 14px; margin: 0; }
  dt { color: var(--ink-3); }
  dd { margin: 0; color: var(--ink-2); }
  ol { margin: 0; padding-left: 18px; }
  li + li { margin-top: 2px; }
  .small { display: block; margin-top: 4px; color: var(--ink-3); font-size: 12px; }
</style>
