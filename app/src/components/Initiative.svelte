<!--
  OSCAR spoke first. A normal message at home, with why it spoke and one tap to hush that
  kind for a day, a week or for good. The Orb wants to talk until the owner has seen it.
  Three looks are open for the owner to pick (options.initiative): a line above, a note
  below, or a card.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { app, utc } from "../lib/state.svelte";
  import type { InitiativeKind, Message } from "../lib/types";
  import { options } from "../lib/options.svelte";
  import { pop } from "../lib/motion";
  import Reply from "./Reply.svelte";
  import Orb from "./Orb.svelte";

  let { item }: { item: Message } = $props();
  const why = $derived(app.details[item.id]?.initiative);
  const kind = $derived<InitiativeKind>(why?.kind ?? ((item.origin?.split(":")[1] ?? "follow-up") as InitiativeKind));
  const time = $derived(utc(item.created).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }));
  const KINDS: Record<InitiativeKind, string> = { "follow-up": "follow-ups", rhythm: "check-ins about your rhythm", done: "updates about my work" };
  const SPANS = [
    { id: "day", label: "For today" },
    { id: "week", label: "For a week" },
    { id: "forever", label: "For good" },
  ] as const;
  let menu = $state(false);
  let hushed = $state<string | null>(null);
  async function hush(span: "day" | "week" | "forever" | "off") {
    menu = false;
    await app.call("hush", { kind, span });
    hushed = span === "off" ? null : SPANS.find((s) => s.id === span)!.label.toLowerCase();
  }
  function openSource() {
    if (why?.memory) app.openMemory(why.memory);
  }
  // Seen once it has been on screen for a moment with the window in front.
  let el: HTMLElement;
  onMount(() => {
    if (!app.details[item.id]) void app.loadDetails(item.id);
    let timer: ReturnType<typeof setTimeout> | undefined;
    const io = new IntersectionObserver(([e]) => {
      clearTimeout(timer);
      if (e?.isIntersecting) timer = setTimeout(() => document.hasFocus() && app.seeInitiative(item.id), 1500);
    });
    io.observe(el);
    return () => (io.disconnect(), clearTimeout(timer));
  });
</script>

{#snippet hushes()}
  {#if hushed}
    <span class="done" role="status">Hushed {KINDS[kind]} {hushed}. <button class="link" onclick={() => hush("off")}>Undo</button></span>
  {:else}
    <span class="hush">
      <button class="link" aria-expanded={menu} onclick={() => (menu = !menu)}>Hush {KINDS[kind]}</button>
      {#if menu}
        <span class="menu" role="menu" transition:pop>
          {#each SPANS as s (s.id)}<button role="menuitem" onclick={() => hush(s.id)}>{s.label}</button>{/each}
        </span>
      {/if}
    </span>
  {/if}
{/snippet}

{#snippet reason()}
  {#if why}
    <span class="why">{why.reason}{#if why.memory}{" "}<button class="link" onclick={openSource}>Open the memory</button>{/if}</span>
  {/if}
{/snippet}

<section bind:this={el} class="initiative {options.initiative}" data-origin={item.origin} data-kind={kind}>
  {#if options.initiative === "line"}
    <p class="from"><Orb face="nudge" size={18} follow={false} /><span>Spoke first · {time}</span>{@render reason()}</p>
    <Reply id={item.id} text={item.content} />
    <p class="foot">{@render hushes()}</p>
  {:else if options.initiative === "note"}
    <Reply id={item.id} text={item.content} />
    <p class="note"><span class="mark">Why I said this</span>{@render reason()}<span class="sep">·</span>{@render hushes()}</p>
  {:else}
    <div class="card">
      <div class="head"><Orb face="nudge" size={30} follow={false} /><span>OSCAR, unprompted · {time}</span></div>
      <Reply id={item.id} text={item.content} />
      <div class="foot">{@render reason()}<span class="grow"></span>{@render hushes()}</div>
    </div>
  {/if}
</section>

<style>
  .initiative { max-width: var(--measure); padding: 0 0 30px; }
  .from { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin: 0 0 8px; font-size: 12.5px; color: var(--ink-3); }
  .from .why::before { content: "·"; margin-right: 8px; }
  .why { color: var(--ink-3); }
  .foot { display: flex; align-items: center; flex-wrap: wrap; gap: 10px; margin: 6px 0 0; font-size: 12.5px; color: var(--ink-3); }
  .note { display: flex; flex-wrap: wrap; align-items: baseline; gap: 8px; margin: 8px 0 0; padding-left: 12px; border-left: 2px solid var(--accent-soft); font-size: 12.5px; color: var(--ink-3); }
  .note .mark { color: var(--ink-2); }
  .sep { color: var(--ink-4); }
  .card { padding: 14px 18px 12px; border-radius: 16px; background: var(--accent-soft); }
  .card .head { display: flex; align-items: center; gap: 10px; margin-bottom: 6px; font-size: 12.5px; color: var(--ink-3); }
  .card .foot { margin-top: 10px; padding-top: 10px; border-top: 1px solid var(--rule); }
  .grow { flex: 1; }
  .link { color: var(--ink-2); text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .link:hover { color: var(--ink); }
  .hush { position: relative; }
  .menu { position: absolute; left: 0; top: calc(100% + 6px); z-index: 4; display: grid; min-width: 140px; padding: 4px; border-radius: 10px; background: var(--raised); box-shadow: var(--shadow-pop); transform-origin: top left; }
  .menu button { padding: 6px 10px; border-radius: 7px; text-align: left; font-size: 13px; color: var(--ink-2); }
  .menu button:hover { background: var(--hover); color: var(--ink); }
  .done { color: var(--ink-2); }
</style>
