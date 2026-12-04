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
  import Search from "./settings/Search.svelte";
  import Activity from "./settings/Activity.svelte";
  import StartAtLogin from "./settings/StartAtLogin.svelte";
  import Storage from "./settings/Storage.svelte";
  import Companion from "./settings/Companion.svelte";
  import Accounts from "./settings/Accounts.svelte";
  import { FEELS, feel } from "../lib/motion";
  import type { IconName } from "./Icon.svelte";

  type Section = "providers" | "models" | "waterfalls" | "search" | "usage" | "privacy" | "you" | "style" | "companion" | "accounts" | "appearance" | "activity" | "login" | "storage";
  const keys = $derived(app.providers.filter((p) => p.kind !== "search").reduce((n, p) => n + p.credentials.filter((c) => c.enabled).length, 0));
  const checked = $derived(app.models.filter((m) => m.verified && m.enabled).length);
  const STYLES: Record<string, string> = { "": "Natural", friendly: "Friendly", professional: "Professional", candid: "Candid", efficient: "Efficient", quirky: "Quirky", cynical: "Cynical" };
  const HUMOUR = ["Straight", "Light", "Dry", "Playful", "Cheeky"];
  function companionReading() {
    const h = Number.parseInt(app.settings?.personalization.humor ?? "", 10);
    return `${HUMOUR[Number.isFinite(h) ? Math.max(0, Math.min(4, h)) : 2]} · ${FEELS[feel()].name.toLowerCase()}`;
  }
  const SEARCH: Record<string, string> = { off: "Never", auto: "When it helps", on: "Every answer" };
  const sections: { id: Section; label: string; reading: () => string; group: string; icon: IconName; words: string }[] = [
    { group: "You", id: "you", icon: "user", label: "About you", reading: () => app.settings?.personalization.name || "", words: "name background projects profile instructions" },
    { group: "You", id: "style", icon: "wand", label: "Style", reading: () => STYLES[app.settings?.personalization.style ?? ""] ?? "Natural", words: "tone personality warmth emoji length" },
    { group: "You", id: "companion", icon: "spark", label: "Companion", reading: () => companionReading(), words: "humour humor bluntness character initiative speak first hush floating orb motion feel animation" },
    { group: "You", id: "accounts", icon: "people", label: "Accounts", reading: () => "", words: "google account oscar own personal label identity" },
    { group: "You", id: "privacy", icon: "brain", label: "Memory and privacy", reading: () => (app.settings?.learn ? `${app.status?.memories ?? 0} kept` : "not learning"), words: "learn forget clear fresh background recall" },
    { group: "You", id: "activity", icon: "tools", label: "Activity", reading: () => (app.tools.calls ? `${app.tools.calls} today` : ""), words: "tool calls log history connectors approvals" },
    { group: "Thinking", id: "providers", icon: "key", label: "Providers and keys", reading: () => (keys ? `${keys} ${keys === 1 ? "key" : "keys"}` : "none yet"), words: "api key add provider rotation local" },
    { group: "Thinking", id: "models", icon: "cpu", label: "Models", reading: () => `${checked} answering`, words: "check free model switch" },
    { group: "Thinking", id: "waterfalls", icon: "falls", label: "Waterfalls", reading: () => shortName(app.settings?.model ?? "", app.models, app.settings?.waterfall_profiles), words: "fallback auto order" },
    { group: "Thinking", id: "search", icon: "radar", label: "Search", reading: () => SEARCH[app.settings?.search_mode ?? "auto"] ?? "", words: "web tavily brave exa oscar search engine duckduckgo wikipedia searxng credits sources" },
    { group: "Spending", id: "usage", icon: "wallet", label: "Usage and limits", reading: () => app.usageReading, words: "limit spend dollars requests pool history" },
    { group: "App", id: "appearance", icon: "theme", label: "Appearance", reading: () => ({ system: "System", light: "Light", dark: "Dark" })[app.settings?.theme ?? "system"], words: "theme dark light" },
    { group: "App", id: "login", icon: "clock", label: "Start at sign-in", reading: () => (app.login === null ? "" : app.login ? "On" : "Off"), words: "autostart startup tray windows login boot" },
    { group: "App", id: "storage", icon: "folder", label: "Storage", reading: () => storageReading(), words: "disk drive space box move folder reset size wsl" },
  ];
  let section = $state<Section>((app.settingsSection as Section) ?? "you");
  $effect(() => {
    if (app.settingsSection) (section = app.settingsSection as Section), (app.settingsSection = null);
  });
  $effect(() => void app.loadPool());
  $effect(() => void (app.loadTools(), app.loadLogin(), app.loadStorage()));
  // The nav's live reading: what OSCAR uses on this PC.
  function storageReading() {
    const s = app.storage;
    if (!s) return "";
    const b = s.insides.bytes + s.box.bytes + s.folder.bytes;
    return b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.round(b / 1e6)} MB`;
  }
</script>

<Sectioned title="Settings" {sections} find bind:current={section}>
  {#if app.settings}
    {#if section === "providers"}<Providers />
    {:else if section === "models"}<Models />
    {:else if section === "waterfalls"}<Waterfalls />
    {:else if section === "search"}<Search />
    {:else if section === "usage"}<Usage />
    {:else if section === "privacy"}<Privacy />
    {:else if section === "you"}<You />
    {:else if section === "style"}<Style />
    {:else if section === "companion"}<Companion />
    {:else if section === "accounts"}<Accounts />
    {:else if section === "activity"}<Activity />
    {:else if section === "login"}<StartAtLogin />
    {:else if section === "storage"}<Storage />
    {:else}<Appearance />{/if}
  {/if}
</Sectioned>
