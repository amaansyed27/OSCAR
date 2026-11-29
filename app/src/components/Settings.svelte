<!--
  Settings: each section shows its live state in the list, so the list itself is a summary.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { shortName } from "../lib/models";
  import Sectioned from "./Sectioned.svelte";
  import Providers from "./settings/Providers.svelte";
  import Models from "./settings/Models.svelte";
  import Waterfalls from "./settings/Waterfalls.svelte";
  import Usage from "./settings/Usage.svelte";
  import Privacy from "./settings/Privacy.svelte";
  import You from "./settings/You.svelte";
  import Style from "./settings/Style.svelte";
  import Appearance from "./settings/Appearance.svelte";

  type Section = "providers" | "models" | "waterfalls" | "usage" | "privacy" | "you" | "style" | "appearance";
  const keys = $derived(app.providers.reduce((n, p) => n + p.credentials.filter((c) => c.enabled).length, 0));
  const checked = $derived(app.models.filter((m) => m.verified && m.enabled).length);
  const STYLES: Record<string, string> = { "": "Natural", friendly: "Friendly", professional: "Professional", candid: "Candid", efficient: "Efficient", quirky: "Quirky", cynical: "Cynical" };
  const sections: { id: Section; label: string; reading: () => string }[] = [
    { id: "providers", label: "Providers and keys", reading: () => (keys ? `${keys} ${keys === 1 ? "key" : "keys"}` : "none yet") },
    { id: "models", label: "Models", reading: () => `${checked} checked` },
    { id: "waterfalls", label: "Waterfalls", reading: () => shortName(app.settings?.model ?? "", app.models, app.settings?.waterfall_profiles) },
    { id: "usage", label: "Usage and limits", reading: () => app.usageReading },
    { id: "privacy", label: "Memory and privacy", reading: () => (app.settings?.learn ? `learning · ${app.status?.memories ?? 0}` : "not learning") },
    { id: "you", label: "About you", reading: () => app.settings?.personalization.name || "" },
    { id: "style", label: "Style", reading: () => STYLES[app.settings?.personalization.style ?? ""] ?? "Natural" },
    { id: "appearance", label: "Appearance", reading: () => ({ system: "System", light: "Light", dark: "Dark" })[app.settings?.theme ?? "system"] },
  ];
  let section = $state<Section>((app.settingsSection as Section) ?? "providers");
  $effect(() => {
    if (app.settingsSection) (section = app.settingsSection as Section), (app.settingsSection = null);
  });
  $effect(() => void app.loadPool());
</script>

<Sectioned title="Settings" {sections} bind:current={section}>
  {#if app.settings}
    {#if section === "providers"}<Providers />
    {:else if section === "models"}<Models />
    {:else if section === "waterfalls"}<Waterfalls />
    {:else if section === "usage"}<Usage />
    {:else if section === "privacy"}<Privacy />
    {:else if section === "you"}<You />
    {:else if section === "style"}<Style />
    {:else}<Appearance />{/if}
  {/if}
</Sectioned>
