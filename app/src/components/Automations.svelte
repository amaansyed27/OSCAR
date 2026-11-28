<!--
  Automations: what OSCAR does on its own, when it does it next, and what each run did.
  The list sits flush left with each automation's next run as its reading.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { nextLabel } from "../lib/automations";
  import type { Automation } from "../lib/types";
  import Sectioned from "./Sectioned.svelte";
  import Overview from "./automations/Overview.svelte";
  import Detail from "./automations/Detail.svelte";
  import Editor from "./automations/Editor.svelte";

  let section = $state<string>("all");
  let editing = $state<Automation | null>(null);
  const sections = $derived([
    { id: "all", label: "All automations", reading: () => app.automationsReading },
    ...app.automations.map((a) => ({ id: `a${a.id}`, label: a.name, reading: () => (app.approvals.some((x) => x.automation === a.name) ? "needs you" : nextLabel(a, app.running[a.id])) })),
    { id: "new", label: "New automation", reading: () => "" },
  ]);
  const current = $derived(app.automations.find((a) => `a${a.id}` === section));
  $effect(() => void app.loadAutomations());
  // A toast or the tray asked for a run: open its automation.
  $effect(() => {
    if (app.openRun) section = `a${app.openRun.automation}`;
  });
  // A deleted automation leaves its section.
  $effect(() => {
    if (/^a\d+$/.test(section) && !current) section = "all";
  });
  $effect(() => {
    void section;
    editing = null;
  });
  function saved(a: Automation) {
    editing = null;
    section = `a${a.id}`;
  }
</script>

<Sectioned title="Automations" {sections} bind:current={section}>
  {#if section === "new"}
    <Editor done={saved} cancel={() => (section = "all")} />
  {:else if current && editing}
    <Editor automation={editing} done={saved} cancel={() => (editing = null)} />
  {:else if current}
    <Detail automation={current} edit={() => (editing = current)} open={app.openRun?.automation === current.id ? app.openRun.run : null} />
  {:else}
    <Overview pick={(id) => (section = id)} />
  {/if}
</Sectioned>
