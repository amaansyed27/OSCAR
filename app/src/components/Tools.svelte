<!--
  Tools: what OSCAR can reach beyond memory, what it may do without asking, and what it did.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import Sectioned from "./Sectioned.svelte";
  import Connections from "./tools/Connections.svelte";
  import Skills from "./tools/Skills.svelte";
  import Activity from "./tools/Activity.svelte";

  type Section = "connections" | "skills" | "activity";
  const mode = $derived(({ ask: "Ask", secure: "Secure", full: "Full access" } as const)[app.settings?.permission_mode ?? "secure"]);
  const sections: { id: Section; label: string; reading: () => string }[] = [
    { id: "connections", label: "Connections", reading: () => (app.tools.ready ? `${app.tools.ready} on · ${mode}` : mode) },
    { id: "skills", label: "Skills and plugins", reading: () => (app.tools.skills ? `${app.tools.skills} on` : "") },
    { id: "activity", label: "Activity", reading: () => (app.tools.calls ? `${app.tools.calls} today` : "") },
  ];
  let section = $state<Section>("connections");
</script>

<Sectioned title="Tools" {sections} bind:current={section}>
  {#if section === "connections"}<Connections />
  {:else if section === "skills"}<Skills />
  {:else}<Activity />{/if}
</Sectioned>
