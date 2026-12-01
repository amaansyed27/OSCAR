<!--
  Automations: what OSCAR does on its own, when it does it next, and what each run did.
  The list sits flush left with each automation's next run as its reading.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { nextLabel, shelf } from "../lib/automations";
  import type { Automation, Draft } from "../lib/types";
  import Sectioned from "./Sectioned.svelte";
  import Overview from "./automations/Overview.svelte";
  import Detail from "./automations/Detail.svelte";
  import Editor from "./automations/Editor.svelte";

  let section = $state<string>("all");
  let editing = $state<Automation | null>(null);
  /** A draft from "Tell OSCAR", opened in the full form. */
  let initial = $state<Draft | undefined>(undefined);
  /** Bumped by the + to focus the Tell box on the overview. */
  let focus = $state(0);
  let loaded = $state(false);
  const sections = $derived([
    ...app.automations.map((a) => ({ group: shelf(a.trigger), id: `a${a.id}`, label: a.name, reading: () => (app.approvals.some((x) => x.automation === a.name) ? "needs you" : nextLabel(a, app.running[a.id])) })),
  ].sort((x, y) => ("group" in x ? x.group : "").localeCompare("group" in y ? y.group : "")));
  const current = $derived(app.automations.find((a) => `a${a.id}` === section));
  $effect(() => void Promise.resolve(app.loadAutomations()).finally(() => (loaded = true)));
  // With none yet, no list column: the overview has the whole page.
  const bare = $derived(loaded && !app.automations.length);
  function add() {
    section = "all";
    focus++;
  }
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
  $effect(() => {
    if (section !== "new") initial = undefined;
  });
  function saved(a: Automation) {
    editing = null;
    section = `a${a.id}`;
  }
</script>

<Sectioned title="Automations" {sections} home="all" {add} {bare} bind:current={section}>
  {#if section === "new"}
    <Editor {initial} done={saved} cancel={() => (section = "all")} />
  {:else if current && editing}
    <Editor automation={editing} done={saved} cancel={() => (editing = null)} />
  {:else if current}
    <Detail automation={current} edit={() => (editing = current)} open={app.openRun?.automation === current.id ? app.openRun.run : null} />
  {:else}
    <Overview {focus} pick={(id) => (section = id)} advanced={(d) => ((section = "new"), (initial = d ?? undefined))} />
  {/if}
</Sectioned>
