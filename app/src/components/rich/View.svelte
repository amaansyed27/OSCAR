<!--
  One interactive view from a reply's oscar-ui block. Its state (sort, ticks, inputs) is saved
  per message, so it is the same after a restart. A view that fails validation falls back to
  its source, with a plain note.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { ViewSpec } from "../../lib/markdown";
  import Table from "./Table.svelte";
  import Chart from "./Chart.svelte";
  import Checklist from "./Checklist.svelte";
  import Timeline from "./Timeline.svelte";
  import Calculator from "./Calculator.svelte";
  import Slider from "./Slider.svelte";
  import Form from "./Form.svelte";
  import Choices from "./Choices.svelte";
  import Explainer from "./Explainer.svelte";

  let { spec, message, index, source }: { spec: ViewSpec; message: number; index: number; source: string } = $props();
  let saved = $state<Record<string, unknown> | null>(null);
  let failed = $state(false);
  let timer: ReturnType<typeof setTimeout>;

  const component = $derived(`component-${index}`);
  $effect(() => {
    app.call("componentState", { message, component })
      .then((s) => (saved = (s as Record<string, unknown>) ?? {}))
      .catch(() => (saved = {}));
  });
  function save(state: Record<string, unknown>) {
    clearTimeout(timer);
    timer = setTimeout(() => app.call("saveComponentState", { message, component, state }).catch(() => {}), 250);
  }
  const views = { table: Table, comparison: Table, chart: Chart, checklist: Checklist, timeline: Timeline, calculator: Calculator, slider: Slider, form: Form, choices: Choices, explainer: Explainer };
  const View = $derived(views[spec.type]);
</script>

{#if failed}
  <p class="quiet-note">This view couldn't be shown, so its data is below.</p>
  <pre><code>{source}</code></pre>
{:else if saved}
  <section class="view {spec.type}" aria-label={spec.title ?? spec.type}>
    {#if spec.title}<p class="title">{spec.title}</p>{/if}
    <svelte:boundary onerror={() => (failed = true)}>
      <View {spec} {saved} {save} />
    </svelte:boundary>
  </section>
{/if}

<style>
  .view { margin: 18px 0 20px; padding: 16px 18px 18px; border: 1px solid var(--rule); border-radius: 12px; background: var(--raised); box-shadow: var(--shadow); animation: rise var(--mid) var(--ease); }
  .title { margin: 0 0 12px; line-height: 1.4; font-weight: 400; font-size: 13px; letter-spacing: .02em; color: var(--ink-2); }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
</style>
