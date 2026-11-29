<!--
  Settings: the owner's providers, models, privacy and look.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import Sectioned from "./Sectioned.svelte";
  import Providers from "./settings/Providers.svelte";
  import Models from "./settings/Models.svelte";
  import Usage from "./settings/Usage.svelte";
  import Privacy from "./settings/Privacy.svelte";
  import You from "./settings/You.svelte";
  import Appearance from "./settings/Appearance.svelte";

  type Section = "providers" | "models" | "usage" | "privacy" | "you" | "appearance";
  const keys = $derived(app.providers.reduce((n, p) => n + p.credentials.filter((c) => c.enabled).length, 0));
  const checked = $derived(app.models.filter((m) => m.verified && m.enabled).length);
  const sections: { id: Section; label: string; reading: () => string }[] = [
    { id: "providers", label: "Providers and keys", reading: () => (keys ? `${keys} ${keys === 1 ? "key" : "keys"}` : "none yet") },
    { id: "models", label: "Models", reading: () => `${checked} checked` },
    { id: "usage", label: "Usage", reading: () => app.usageReading },
    { id: "privacy", label: "Memory and privacy", reading: () => (app.settings?.learn ? "learning" : "not learning") },
    { id: "you", label: "About you", reading: () => app.settings?.personalization.name || "" },
    { id: "appearance", label: "Appearance", reading: () => ({ system: "System", light: "Light", dark: "Dark" })[app.settings?.theme ?? "system"] },
  ];
  let section = $state<Section>((app.settingsSection as Section) ?? "providers");
  $effect(() => {
    if (app.settingsSection) (section = app.settingsSection as Section), (app.settingsSection = null);
  });
</script>

<Sectioned title="Settings" {sections} bind:current={section}>
  {#if app.settings}
    {#if section === "providers"}<Providers />
    {:else if section === "models"}<Models />
    {:else if section === "usage"}<Usage />
    {:else if section === "privacy"}<Privacy />
    {:else if section === "you"}<You />
    {:else}<Appearance />{/if}
  {/if}
</Sectioned>
