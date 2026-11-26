<!--
  The empty conversation. It greets, offers to pick up open work, and shows how much free
  quota the chosen model has left. Without a key it becomes the first-run step instead.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { quota, shortName } from "../lib/models";
  import Orb from "./Orb.svelte";
  import Icon from "./Icon.svelte";

  let { pick }: { pick: (text: string) => void } = $props();
  const hour = new Date().getHours();
  const greeting = hour < 5 ? "Still up" : hour < 12 ? "Good morning" : hour < 17 ? "Good afternoon" : "Good evening";
  const name = $derived(app.settings?.personalization.name?.split(" ")[0]);
  const open = $derived(app.tasks.filter((t) => t.state === "open").slice(0, 4));
  const left = $derived(app.currentModel ? quota(app.currentModel) : null);
</script>

<div class="empty">
  <Orb state={app.orb} size={72} />
  {#if app.status && !app.status.configured}
    <h1>Hello{name ? `, ${name}` : ""}. I'm OSCAR.</h1>
    <p class="lede">I need one AI provider key to talk. Groq, Google AI Studio, NVIDIA and OpenRouter all give free keys in a minute.</p>
    <button class="primary" onclick={() => (app.page = "settings")}>Add a free key <Icon name="chevron" size={16} /></button>
    <p class="small">Keys stay on this computer, encrypted by Windows. Your memory never leaves it unless you send a message.</p>
  {:else}
    <h1>{greeting}{name ? `, ${name}` : ""}{hour < 5 ? "?" : "."}</h1>
    <p class="lede">{open.length ? "Pick up where you left off, or ask anything." : "Ask anything. I'll remember what matters."}</p>
    {#if open.length}
      <div class="resume" role="group" aria-label="Open work">
        {#each open as task (task.id)}
          <button onclick={() => pick(`Let's pick up: ${task.text.replace(/\.$/, "")}.`)}>
            <span>{task.text}</span><small>from <span class="mono">#{task.source}</span></small>
          </button>
        {/each}
      </div>
    {/if}
    {#if app.settings}
      <p class="model">
        <span class="mono">{shortName(app.settings.model, app.models)}</span>
        {#if left}
          <span class="meter" title={left.text}><i style:width="{left.share * 100}%" class:low={left.share < 0.15}></i></span>
          <span>{left.text}</span>
        {/if}
      </p>
    {/if}
  {/if}
</div>

<style>
  .empty { max-width: var(--measure); padding-top: 9vh; animation: rise var(--mid) var(--ease); }
  .empty :global(.orb) { margin-bottom: 24px; }
  h1 { font-weight: 300; font-size: 32px; line-height: 1.2; margin: 0 0 6px; letter-spacing: -.005em; }
  .lede { color: var(--ink-2); margin: 0 0 24px; max-width: 540px; }
  .resume { display: grid; max-width: 560px; border-top: 1px solid var(--rule); }
  .resume button { display: flex; justify-content: space-between; align-items: baseline; gap: 16px; text-align: left; padding: 12px 2px; border-bottom: 1px solid var(--rule); transition: color var(--fast) var(--ease), padding var(--fast) var(--ease); }
  .resume button:hover { color: var(--accent); padding-left: 6px; }
  small { color: var(--ink-3); font-size: 12px; white-space: nowrap; }
  .model { display: flex; align-items: center; gap: 10px; margin: 26px 0 0; font-size: 12.5px; color: var(--ink-3); }
  .meter { width: 64px; height: 4px; border-radius: 2px; background: var(--rule); overflow: hidden; }
  .meter i { display: block; height: 100%; background: var(--sage); }
  .meter i.low { background: var(--accent-fill); }
  .primary { display: inline-flex; align-items: center; gap: 6px; height: 40px; padding: 0 16px 0 18px; border-radius: 10px; background: var(--ink); color: var(--paper); }
  .primary:hover { background: color-mix(in srgb, var(--ink) 86%, var(--accent-fill)); }
  .small { margin: 14px 0 0; font-size: 13px; color: var(--ink-3); max-width: 460px; }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } }
</style>
