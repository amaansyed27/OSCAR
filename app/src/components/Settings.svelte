<!--
  Settings: a section list flush to the left (each with a live reading), the section beside it.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import Providers from "./settings/Providers.svelte";
  import Models from "./settings/Models.svelte";
  import Privacy from "./settings/Privacy.svelte";
  import You from "./settings/You.svelte";
  import Appearance from "./settings/Appearance.svelte";

  type Section = "providers" | "models" | "privacy" | "you" | "appearance";
  const keys = $derived(app.providers.reduce((n, p) => n + p.credentials.filter((c) => c.enabled).length, 0));
  const checked = $derived(app.models.filter((m) => m.verified && m.enabled).length);
  const sections: { id: Section; label: string; reading: () => string }[] = [
    { id: "providers", label: "Providers and keys", reading: () => (keys ? `${keys} ${keys === 1 ? "key" : "keys"}` : "none yet") },
    { id: "models", label: "Models", reading: () => `${checked} checked` },
    { id: "privacy", label: "Memory and privacy", reading: () => (app.settings?.learn ? "learning" : "not learning") },
    { id: "you", label: "About you", reading: () => app.settings?.personalization.name || "" },
    { id: "appearance", label: "Appearance", reading: () => ({ system: "System", light: "Light", dark: "Dark" })[app.settings?.theme ?? "system"] },
  ];
  let section = $state<Section>(app.status?.configured === false ? "providers" : "providers");
</script>

<main class="settings">
  <nav class="sections" aria-label="Settings sections">
    <h1>Settings</h1>
    {#each sections as s (s.id)}
      <button aria-current={section === s.id ? "page" : undefined} onclick={() => (section = s.id)}>
        <span>{s.label}</span><small>{s.reading()}</small>
      </button>
    {/each}
  </nav>
  <div class="pane scroll">
    {#if app.settings}
      {#key section}
        <div class="inner">
          {#if section === "providers"}<Providers />
          {:else if section === "models"}<Models />
          {:else if section === "privacy"}<Privacy />
          {:else if section === "you"}<You />
          {:else}<Appearance />{/if}
        </div>
      {/key}
    {/if}
  </div>
</main>

<style>
  .settings { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-columns: 250px 1fr; }
  .sections { border-right: 1px solid var(--rule); padding: 14px 10px; display: flex; flex-direction: column; gap: 2px; }
  h1 { margin: 6px 10px 14px; font-weight: 400; font-size: 15px; height: 26px; display: flex; align-items: center; }
  .sections button { display: grid; gap: 0; padding: 8px 10px; border-radius: 9px; text-align: left; color: var(--ink-2); font-size: 14px; }
  .sections small { font-size: 12px; color: var(--ink-3); }
  .sections button:hover { background: var(--hover); color: var(--ink); }
  .sections [aria-current="page"] { background: var(--sunk); color: var(--ink); }
  .pane { min-width: 0; }
  .inner { padding: 36px 48px 64px; animation: rise var(--mid) var(--ease); }
  .inner :global(h2) { margin: 0 0 4px; font-weight: 300; font-size: 26px; }
  .inner :global(.lede) { margin: 0 0 28px; color: var(--ink-2); max-width: 620px; }
  .inner :global(.group) { max-width: 760px; margin: 0 0 34px; }
  .inner :global(.group > h3) { margin: 0 0 10px; font-weight: 400; font-size: 12px; letter-spacing: .03em; color: var(--ink-3); }
  .inner :global(.line) { display: flex; align-items: center; gap: 16px; padding: 14px 0; border-top: 1px solid var(--rule); }
  .inner :global(.line:last-child) { border-bottom: 1px solid var(--rule); }
  .inner :global(.line .what) { flex: 1; min-width: 0; }
  .inner :global(.line .what b) { display: block; font-weight: 400; }
  .inner :global(.line .what span) { display: block; font-size: 13px; color: var(--ink-3); }
  .inner :global(.btn) { display: inline-flex; align-items: center; gap: 6px; height: 34px; padding: 0 13px; border-radius: 9px; font-size: 13.5px; border: 1px solid var(--rule-2); color: var(--ink-2); white-space: nowrap; }
  .inner :global(.btn:hover) { background: var(--hover); color: var(--ink); }
  .inner :global(.btn.primary) { background: var(--ink); color: var(--paper); border-color: transparent; }
  .inner :global(.btn.danger) { background: var(--accent-fill); color: #fff; border-color: transparent; }
  .inner :global(.btn:disabled) { opacity: .5; cursor: default; }
  .inner :global(.field) { width: 100%; padding: 9px 12px; border: 1px solid var(--rule-2); border-radius: 10px; background: var(--raised); font-size: 14.5px; outline: none; }
  .inner :global(.field:focus) { border-color: var(--accent-fill); }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
  @media (max-width: 860px) {
    .settings { grid-template-columns: 1fr; grid-template-rows: auto 1fr; }
    .sections { flex-direction: row; overflow-x: auto; border-right: 0; border-bottom: 1px solid var(--rule); padding: 8px 10px; }
    h1 { display: none; }
    .sections button { white-space: nowrap; }
    .sections small { display: none; }
    .inner { padding: 24px 20px 48px; }
  }
  @media (max-width: 560px) { .sections { padding-left: 52px; } }
</style>
