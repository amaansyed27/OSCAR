<!--
  What OSCAR did for one reply, folded into one quiet line above it. While it works, the line
  says what it is doing now; this is the only place that waiting shows. Open, it lists the
  steps, the memories it drew on and the pages it read.
-->
<script lang="ts">
  import { app, stepLabel, type LiveStep } from "../lib/state.svelte";
  import type { ReplyDetails } from "../lib/types";
  import Icon from "./Icon.svelte";
  import Musing from "./Musing.svelte";
  let { details, steps, live = false, narration = "" }: { details?: ReplyDetails; steps?: LiveStep[]; live?: boolean; narration?: string } = $props();
  const activity = $derived(steps ?? details?.activity ?? []);
  const memories = $derived(details?.memories ?? []);
  const sources = $derived(details?.sources ?? []);
  const failed = $derived(activity.filter((s) => s.ok === false).length);
  const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
  const summary = $derived.by(() => {
    const parts: string[] = [];
    if (memories.length) parts.push(`Recalled ${plural(memories.length, "memory", "memories")}`);
    const searches = activity.filter((s) => s.tool === "search_web").length;
    const others = activity.filter((s) => s.tool !== "search_web" && s.tool !== "recall").length;
    if (searches) parts.push(searches === 1 ? "searched the web" : `searched the web ${searches} times`);
    if (others) parts.push(`used ${plural(others, "tool")}`);
    if (sources.length) parts.push(plural(sources.length, "source"));
    const text = parts.join(" · ");
    return text ? text[0]!.toUpperCase() + text.slice(1) : "";
  });
  const any = $derived(!!(activity.length || memories.length || sources.length));
  let open = $state(false);
</script>

{#if live || any}
  <div class="trail" class:live>
    {#if live && app.orb === "thinking"}
      <Musing />
      {#if summary}<button class="line more" onclick={() => (open = !open)} aria-expanded={open}><span>{summary}</span><span class="chev" class:open><Icon name="chevron" size={13} /></span></button>{/if}
    {:else if any}
      <button class="line" onclick={() => (open = !open)} aria-expanded={open}>
        {#if live}<span class="spin" aria-hidden="true"></span>{/if}
        <span>{live ? narration : summary}</span>
        {#if failed && !live}<span class="bad">· {plural(failed, "step")} failed</span>{/if}
        <span class="chev" class:open><Icon name="chevron" size={13} /></span>
      </button>
    {:else}
      <p class="line now" role="status"><span class="spin" aria-hidden="true"></span>{narration}</p>
    {/if}
    {#if open && any}
      <div class="detail">
        {#each activity as step}
          <div class="row" class:failed={step.ok === false}>
            <span class="mark" class:running={step.ok === null} aria-hidden="true"></span>
            <span>{stepLabel(step)}</span>
          </div>
        {/each}
        {#each memories as m}
          <div class="row" class:replaced={m.replaced}>
            <span class="mark mem" aria-hidden="true"></span>
            <span>{m.text} <cite>#{m.source}</cite>{#if m.replaced}<em> · since corrected</em>{/if}</span>
          </div>
        {/each}
        {#each sources as s}
          <button class="row source" onclick={() => app.openLink(s.url)} title={s.url}>
            <cite>{s.ref}</cite><span>{s.title}</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .trail { margin: 0 0 10px; font-size: 13px; color: var(--ink-3); }
  .line { display: inline-flex; align-items: center; gap: 7px; min-height: 24px; margin: 0; text-align: left; }
  button.line:hover { color: var(--ink); }
  .more { display: flex; color: var(--ink-3); }
  .now, .live .line { color: var(--ink-2); }
  .chev { display: inline-grid; transition: transform var(--fast) var(--ease); }
  .chev.open { transform: rotate(90deg); }
  .bad { color: var(--accent); }
  .spin { width: 10px; height: 10px; flex: none; border-radius: 50%; border: 1.5px solid var(--accent-fill); border-right-color: transparent; animation: spin .8s linear infinite; }
  .detail { margin: 6px 0 4px 5px; padding: 2px 0 2px 14px; border-left: 1px solid var(--rule-2); display: grid; gap: 3px; line-height: 1.5; animation: fade var(--mid) var(--ease); }
  .row { display: flex; gap: 8px; align-items: baseline; text-align: left; color: var(--ink-2); }
  .mark { width: 5px; height: 5px; flex: none; border-radius: 50%; background: var(--sage); transform: translateY(-2px); }
  .mark.mem { background: var(--blue); }
  .mark.running { background: none; border: 1.5px solid var(--accent-fill); border-right-color: transparent; width: 8px; height: 8px; animation: spin .8s linear infinite; }
  .failed { color: var(--ink-3); }
  .failed .mark { background: var(--accent-fill); }
  .replaced { color: var(--ink-3); }
  em { font-style: normal; color: var(--ink-3); }
  cite { font-style: normal; font-family: "DM Mono", monospace; font-size: 11px; color: var(--accent); background: var(--accent-soft); border-radius: 4px; padding: 0 4px; white-space: nowrap; }
  .source:hover span { color: var(--ink); text-decoration: underline; text-underline-offset: 2px; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @keyframes fade { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .spin, .mark.running { animation: none; } }
</style>
