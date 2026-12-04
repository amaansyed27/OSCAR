<!--
  The one conversation. Replies take a reading column centred in the window. What the
  conversation drew on sits in a lane to its right, only when there is something; on a
  narrow window it folds into a header button. A new conversation starts in the middle.
-->
<script lang="ts">
  import Initiative from "./Initiative.svelte";
  import { rise } from "../lib/motion";
  import { tick } from "svelte";
  import { app } from "../lib/state.svelte";
  import type { Message } from "../lib/types";
  import Composer from "./Composer.svelte";
  import Empty from "./Empty.svelte";
  import Icon from "./Icon.svelte";
  import Notice from "./Notice.svelte";
  import Panel, { drawn } from "./Panel.svelte";
  import Turn from "./Turn.svelte";
  import Initiated from "./Initiated.svelte";
  import SetAside from "./SetAside.svelte";
  import ConnectCard from "./ConnectCard.svelte";
  import ChatBar from "./ChatBar.svelte";

  let text = $state("");
  let picking = $state(false);
  let scroller = $state<HTMLDivElement>();
  let pinned = $state(true);
  let confirmClear = $state(false);
  let width = $state(1280);
  /** null follows the window: shown when the column and the lane both fit. */
  let panelChoice = $state<boolean | null>(null);
  const items = $derived(drawn());
  const hasItems = $derived(items.sources.length + items.memories.length > 0);
  const roomy = $derived(width >= 1108);
  const panel = $derived(hasItems && (panelChoice ?? roomy));

  /** Owner messages paired with the reply that followed, grouped by day. */
  const days = $derived.by(() => {
    const rows = [...app.rows].sort((a, b) => a.id - b.id);
    // Items OSCAR posted on its own (an automation's result) stand alone, never as a reply.
    type T = { user?: Message; reply?: Message; initiated?: Message; aside?: { rows: Message[]; by: number } };
    const turns: T[] = [];
    for (const r of rows) {
      // Questions about a reply sit under it (asidesFor), not in the stream.
      if (r.origin?.startsWith("aside:")) continue;
      // Replies on an automation's page live on that page.
      if (r.origin?.endsWith(":reply")) continue;
      // Turns set aside by an edit or a branch fold together.
      if (r.superseded_by) {
        const last = turns.at(-1);
        if (last?.aside && last.aside.by === r.superseded_by) last.aside.rows.push(r);
        else turns.push({ aside: { rows: [r], by: r.superseded_by } });
        continue;
      }
      if (r.origin) turns.push({ initiated: r });
      else if (r.role === "user") turns.push({ user: r });
      else {
        // A reply belongs to the last owner message, even if an automation posted in between.
        const open = turns.findLast((t) => t.user);
        if (open && !open.reply) open.reply = r;
      }
    }
    const out: { label: string; turns: typeof turns }[] = [];
    for (const t of turns) {
      const label = dayLabel((t.user ?? t.initiated ?? t.aside!.rows[0]!).created);
      if (out.at(-1)?.label !== label) out.push({ label, turns: [] });
      out.at(-1)!.turns.push(t);
    }
    return out;
  });
  const asidesFor = $derived.by(() => {
    const by: Record<number, Message[]> = {};
    for (const r of [...app.rows].sort((a, b) => a.id - b.id)) {
      const about = r.origin?.startsWith("aside:") ? Number(r.origin.slice(6)) : 0;
      if (about) (by[about] ??= []).push(r);
    }
    return by;
  });
  const liveUser = $derived(app.streaming ? app.rows.find((r) => r.id === app.streaming!.user) : undefined);
  const empty = $derived(!days.length && !liveUser);
  /** A select-to-explain question being answered streams under its reply. */
  const liveAbout = $derived(liveUser?.origin?.startsWith("aside:") ? Number(liveUser.origin.slice(6)) : 0);
  let exported = $state("");
  async function exportChat() {
    try {
      exported = `Saved to ${await app.exportChat()}`;
    } catch (e) {
      exported = (e as Error).message;
    }
    setTimeout(() => (exported = ""), 4000);
  }

  function dayLabel(iso: string) {
    const d = new Date(iso);
    const today = new Date();
    const diff = Math.round((new Date(today.toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 864e5);
    if (diff === 0) return "Today";
    if (diff === 1) return "Yesterday";
    return d.toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });
  }
  function onScroll() {
    if (scroller) pinned = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 80;
  }
  async function toBottom(smooth = false) {
    await tick();
    scroller?.scrollTo({ top: scroller.scrollHeight, behavior: smooth && !matchMedia("(prefers-reduced-motion: reduce)").matches ? "smooth" : "auto" });
  }
  // Follow the newest words while they arrive (text, views loading, images), unless the
  // owner has scrolled up to read.
  let content = $state<HTMLDivElement>();
  // The stream's scrollbar gutter, so the composer lines up without clipping its menus.
  let gutter = $state(0);
  $effect(() => {
    if (!content) return;
    const watch = new ResizeObserver(() => {
      if (scroller) gutter = scroller.offsetWidth - scroller.clientWidth;
      if (pinned) scroller?.scrollTo({ top: scroller.scrollHeight });
    });
    watch.observe(content);
    return () => watch.disconnect();
  });
  $effect(() => {
    void app.rows.length;
    pinned = true;
    void toBottom();
  });
  async function clear() {
    confirmClear = false;
    await app.clearView();
  }
</script>

<main class="conversation" class:lane={panel} bind:clientWidth={width}>
  <header>
    <ChatBar day={days.at(-1)?.label ?? "Conversation"} />
    {#if app.workFolder}
      <button class="tool folder" aria-label="Work folder {app.workFolder.split(/[\\/]/).filter(Boolean).pop()}" title={app.workFolder} onclick={() => ((app.workTab = "files"), app.showWork(true))}><Icon name="folder" size={14} /><span class="mono">{app.workFolder.split(/[\\/]/).filter(Boolean).pop()}</span></button>
    {/if}
    <div class="right">
      {#if !empty}
        {#if confirmClear}
          <span class="ask">Hide these messages from view? OSCAR still remembers everything.</span>
          <button class="tool" onclick={() => (confirmClear = false)}>Keep</button>
          <button class="tool strong" onclick={clear}>Clear view</button>
        {:else}
          {#if exported}<span class="ask" role="status">{exported}</span>{/if}
          <button class="tool" onclick={exportChat} title="Save this conversation as Markdown in Downloads"><Icon name="download" size={14} /><span class="word">Export</span></button>
          <button class="tool" onclick={() => (confirmClear = true)} title="Hides messages from this window only. Nothing is forgotten.">Clear view</button>
          {#if hasItems}<button class="tool icon-only" class:on={panel} aria-pressed={panel} onclick={() => (panelChoice = !panel)} title={panel ? "Hide sources" : "Show sources"}><Icon name="panel" size={16} /><span class="sr">Sources</span></button>{/if}
        {/if}
      {/if}
      <button class="tool icon-only side" class:on={app.workOpen} aria-pressed={app.workOpen} aria-label="Side panel" aria-keyshortcuts="Control+\" title={app.workOpen ? "Hide the side panel (Ctrl+\\)" : "Show the side panel: files, changes, terminal, browser (Ctrl+\\)"} onclick={() => app.showWork(!app.workOpen)}><Icon name={app.workOpen ? "side-close" : "side"} size={17} /></button>
    </div>
  </header>

  {#if empty && app.ready}
    <div class="hello">
      <Empty pick={(t) => (text = t)}>
        {#if app.notice}<Notice pickModel={() => (picking = true)} />{/if}
        <Composer bind:text bind:picking />
      </Empty>
    </div>
  {:else}
    <div class="scroll stream" bind:this={scroller} onscroll={onScroll}>
      <div class="grid" bind:this={content}>
        <div class="col">
        {#if !app.ready}
          <div class="loading" aria-busy="true"><span></span><span></span><span></span></div>
        {:else}
          {#each days as day, d (day.label)}
            <div class="daybreak"><span>{day.label}</span></div>
            {#each day.turns as t, i ((t.user ?? t.initiated ?? t.aside!.rows[0]!).id)}
              {#if t.aside}
                <SetAside rows={t.aside.rows} by={t.aside.by} />
              {:else if t.initiated?.origin?.startsWith("initiative:")}
                <div in:rise={{ skip: t.initiated.id <= app.arrivedAfter }}><Initiative item={t.initiated} /></div>
              {:else if t.initiated}
                <Initiated item={t.initiated} />
              {:else if t.user && !(app.streaming && t.user.id === app.streaming.user)}
                <div in:rise={{ skip: t.user.id <= app.arrivedAfter }}><Turn user={t.user} reply={t.reply} last={!app.streaming && d === days.length - 1 && i === day.turns.length - 1} asides={t.reply ? asidesFor[t.reply.id] : []} liveAside={app.streaming && liveUser && t.reply && liveAbout === t.reply.id ? { ...app.streaming, question: liveUser.content } : undefined} /></div>
              {/if}
            {/each}
          {/each}
          {#if app.streaming && liveUser && !liveAbout && !liveUser.origin?.endsWith(":reply")}
            <div in:rise><Turn user={liveUser} live={app.streaming} last /></div>
          {/if}
          {#if app.connectOffer && !liveUser?.origin?.endsWith(":reply")}<ConnectCard offer={app.connectOffer} />{/if}
        {/if}
        </div>
        {#if panel}<div class="side"><Panel {items} close={() => (panelChoice = false)} /></div>{/if}
      </div>
    </div>

    <footer style:--gutter="{gutter}px">
      <div class="col write">
        {#if !pinned}
          <button class="latest" onclick={() => toBottom(true)}><Icon name="down" size={15} />Latest</button>
        {/if}
        {#if app.notice}<Notice pickModel={() => (picking = true)} />{/if}
        <Composer bind:text bind:picking />
      </div>
    </footer>
  {/if}
</main>

<style>
  .conversation { container-type: inline-size; position: relative; flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-rows: auto 1fr auto; grid-template-columns: minmax(0, 1fr); }
  header { display: flex; align-items: center; gap: 12px; height: 52px; padding: 0 20px 0 28px; }
  .right { margin-left: auto; display: flex; gap: 2px; align-items: center; }
  .ask { font-size: 13px; color: var(--ink-2); margin-right: 6px; }
  .tool { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border-radius: 8px; font-size: 13px; color: var(--ink-3); white-space: nowrap; }
  .tool:hover { background: var(--hover); color: var(--ink); }
  .tool.strong { background: var(--ink); color: var(--paper); }
  .icon-only { width: 32px; padding: 0; justify-content: center; }
  .icon-only.on { color: var(--ink); }
  .folder { margin-left: auto; }
  .folder + .right { margin-left: 0; }
  .side { margin-left: 4px; }
  .side.on { background: var(--hover); }
  .side:focus-visible { outline: 2px solid var(--accent-fill); }
  /* Narrow (the work panel open, or a small window): the header keeps its icons, drops its words. */
  @container (max-width: 620px) {
    header { gap: 4px; padding-right: 12px; }
    .folder .mono, .tool .word { display: none; }
    .folder { width: 32px; padding: 0; justify-content: center; }
  }
  /* One grid for the stream and the composer so they line up: gutter, column, lane. */
  .grid, footer { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, var(--measure)) minmax(0, 1fr); column-gap: 32px; }
  .lane .grid, .lane footer { grid-template-columns: minmax(0, 1fr) minmax(0, var(--measure)) minmax(var(--lane), 1fr); }
  .stream, footer { padding-left: 32px; padding-right: 32px; }
  .stream { scrollbar-gutter: stable; }
  footer { padding-right: calc(32px + var(--gutter, 0px)); }
  .stream { padding-top: 12px; padding-bottom: 12px; }
  footer { padding-bottom: 18px; }
  .col { grid-column: 2; min-width: 0; }
  .side { grid-column: 3; position: sticky; top: 0; align-self: start; max-width: 320px; }
  .write { position: relative; }
  .daybreak { display: flex; align-items: center; gap: 12px; margin: 6px 0 22px; font-size: 12px; color: var(--ink-3); letter-spacing: .03em; }
  .daybreak::before, .daybreak::after { content: ""; flex: 1; height: 1px; background: var(--rule); }
  .latest { position: absolute; left: 50%; transform: translateX(-50%); top: -44px; z-index: 5; display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border-radius: 15px; background: var(--raised); box-shadow: var(--shadow-pop); font-size: 13px; color: var(--ink-2); }
  .hello { display: grid; place-items: center; padding: 0 32px 12vh; overflow: auto; }
  .loading { display: grid; gap: 12px; padding-top: 8vh; }
  .loading span { height: 14px; border-radius: 7px; background: var(--sunk); animation: pulse 1.4s var(--ease) infinite; }
  .loading span:nth-child(2) { width: 82%; }
  .loading span:nth-child(3) { width: 64%; }
  @keyframes pulse { 50% { opacity: .5; } }
  @media (max-width: 560px) {
    .stream, footer, .hello { padding-left: 16px; padding-right: 16px; }
    footer { padding-right: calc(16px + var(--gutter, 0px)); }
    .grid, footer { column-gap: 0; }
    header { padding-left: 56px; }
    footer { padding-bottom: 12px; }
    .ask { display: none; }
  }
</style>
