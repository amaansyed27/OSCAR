<!--
  The empty conversation: a greeting and the composer in the middle of the window, open work
  to pick up below it, and how much free quota the chosen model has left. Without a key it
  becomes the first-run step instead.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { app } from "../lib/state.svelte";
  import { quota, shortName } from "../lib/models";
  import Orb from "./Orb.svelte";
  import Icon from "./Icon.svelte";
  let { pick, children }: { pick: (text: string) => void; children?: Snippet } = $props();
  const hour = new Date().getHours();
  const greeting = hour < 5 ? "Still up" : hour < 12 ? "Good morning" : hour < 17 ? "Good afternoon" : "Good evening";
  const name = $derived(app.settings?.personalization.name?.split(" ")[0]);
  const open = $derived(app.tasks.filter((t) => t.state === "open").slice(0, 4));
  const left = $derived(app.currentModel ? quota(app.currentModel) : null);
</script>

<div class="empty">
  {#if app.status && !app.status.configured}
    <div class="greet"><Orb state={app.orb} size={44} /><h1>Hello{name ? `, ${name}` : ""}. I'm OSCAR.</h1></div>
    <p class="lede">I need one AI provider key to talk. Groq, Google AI Studio, NVIDIA and OpenRouter all give free keys in a minute.</p>
    <button class="primary" onclick={() => (app.page = "settings")}>Add a free key <Icon name="chevron" size={16} /></button>
    <p class="small">Keys stay on this computer, encrypted by Windows. Your memory never leaves it unless you send a message.</p>
  {:else}
    <div class="greet"><Orb state={app.orb} size={44} /><h1>{greeting}{name ? `, ${name}` : ""}{hour < 5 ? "?" : "."}</h1></div>
    <div class="compose">{@render children?.()}</div>
    {#if app.settings && left}
      <p class="model">
        <span class="mono">{shortName(app.settings.model, app.models)}</span>
        <span class="meter" title={left.text}><i style:width="{left.share * 100}%" class:low={left.share < 0.15}></i></span>
        <span>{left.text}</span>
      </p>
    {/if}
    {#if open.length}
      <div class="resume" role="group" aria-label="Open work">
        <h2>Pick up where you left off</h2>
        {#each open as task (task.id)}
          <button onclick={() => pick(`Let's pick up: ${task.text.replace(/\.$/, "")}.`)}>
            <span>{task.text}</span><small>from <span class="mono">#{task.source}</span></small>
          </button>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .empty { width: min(100%, var(--measure)); display: grid; justify-items: center; animation: rise var(--mid) var(--ease); }
  .greet { display: flex; align-items: center; gap: 16px; margin-bottom: 26px; }
  h1 { font-weight: 300; font-size: 34px; line-height: 1.2; margin: 0; letter-spacing: -.005em; }
  .compose { width: 100%; }
  .lede { color: var(--ink-2); margin: 0 0 24px; max-width: 540px; text-align: center; }
  .model { display: flex; align-items: center; gap: 10px; margin: 12px 0 0; font-size: 12.5px; color: var(--ink-3); }
  .meter { width: 64px; height: 4px; border-radius: 2px; background: var(--rule); overflow: hidden; }
  .meter i { display: block; height: 100%; background: var(--sage); }
  .meter i.low { background: var(--accent-fill); }
  .resume { width: 100%; margin-top: 36px; display: grid; }
  h2 { margin: 0 0 6px; font-size: 12px; font-weight: 400; color: var(--ink-3); letter-spacing: .02em; }
  .resume button { display: flex; justify-content: space-between; align-items: baseline; gap: 16px; text-align: left; padding: 11px 2px; border-top: 1px solid var(--rule); transition: color var(--fast) var(--ease), padding var(--fast) var(--ease); }
  .resume button:hover { color: var(--accent); padding-left: 6px; }
  small { color: var(--ink-3); font-size: 12px; white-space: nowrap; }
  .primary { display: inline-flex; align-items: center; gap: 6px; height: 40px; padding: 0 16px 0 18px; border-radius: 10px; background: var(--ink); color: var(--paper); }
  .primary:hover { background: color-mix(in srgb, var(--ink) 86%, var(--accent-fill)); }
  .small { margin: 14px 0 0; font-size: 13px; color: var(--ink-3); max-width: 460px; text-align: center; }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } }
</style>
