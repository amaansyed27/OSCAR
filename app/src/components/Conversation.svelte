<!--
  The one conversation. Replies take the reading column; the margin beside each annotates it;
  the Orb sits beside the composer and says what it is doing.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { app } from "../lib/state.svelte";
  import type { Message } from "../lib/types";
  import Composer from "./Composer.svelte";
  import Empty from "./Empty.svelte";
  import Icon from "./Icon.svelte";
  import Notice from "./Notice.svelte";
  import Orb from "./Orb.svelte";
  import Turn from "./Turn.svelte";
  import Initiated from "./Initiated.svelte";
  import SetAside from "./SetAside.svelte";

  let text = $state("");
  let picking = $state(false);
  let scroller: HTMLDivElement;
  let pinned = $state(true);
  let confirmClear = $state(false);

  /** Owner messages paired with the reply that followed, grouped by day. */
  const days = $derived.by(() => {
    const rows = [...app.rows].sort((a, b) => a.id - b.id);
    // Items OSCAR posted on its own (an automation's result) stand alone, never as a reply.
    type T = { user?: Message; reply?: Message; initiated?: Message; aside?: { rows: Message[]; by: number } };
    const turns: T[] = [];
    for (const r of rows) {
      // Questions about a reply sit under it (asidesFor), not in the stream.
      if (r.origin?.startsWith("aside:")) continue;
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
  const empty = $derived(!days.length && !app.streaming);
  const liveUser = $derived(app.streaming ? app.rows.find((r) => r.id === app.streaming!.user) : undefined);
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
  $effect(() => {
    if (!content) return;
    const watch = new ResizeObserver(() => pinned && scroller?.scrollTo({ top: scroller.scrollHeight }));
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

<main class="conversation">
  <header>
    <span class="day">{days.at(-1)?.label ?? "Conversation"}</span>
    {#if !empty}
      <div class="right">
        {#if confirmClear}
          <span class="ask">Hide these messages from view? OSCAR still remembers everything.</span>
          <button class="tool" onclick={() => (confirmClear = false)}>Keep</button>
          <button class="tool strong" onclick={clear}>Clear view</button>
        {:else}
          {#if exported}<span class="ask" role="status">{exported}</span>{/if}
          <button class="tool" onclick={exportChat} title="Save this conversation as Markdown in Downloads"><Icon name="download" size={14} />Export</button>
          <button class="tool" onclick={() => (confirmClear = true)} title="Hides messages from this window only. Nothing is forgotten.">Clear view</button>
        {/if}
      </div>
    {/if}
  </header>

  <div class="scroll stream" bind:this={scroller} onscroll={onScroll}>
    <div bind:this={content}>
    {#if !app.ready}
      <div class="loading" aria-busy="true"><span></span><span></span><span></span></div>
    {:else if empty}
      <Empty pick={(t) => (text = t)} />
    {:else}
      {#each days as day (day.label)}
        <div class="daybreak"><span>{day.label}</span></div>
        {#each day.turns as t ((t.user ?? t.initiated ?? t.aside!.rows[0]!).id)}
          {#if t.aside}
            <SetAside rows={t.aside.rows} by={t.aside.by} />
          {:else if t.initiated}
            <Initiated item={t.initiated} />
          {:else if t.user && !(app.streaming && t.user.id === app.streaming.user)}
            <Turn user={t.user} reply={t.reply} asides={t.reply ? asidesFor[t.reply.id] : []} liveAside={app.streaming && liveUser && t.reply && liveAbout === t.reply.id ? { ...app.streaming, question: liveUser.content } : undefined} />
          {/if}
        {/each}
      {/each}
      {#if app.streaming && liveUser && !liveAbout}
        <Turn user={liveUser} live={app.streaming} />
      {/if}
    {/if}
    </div>
  </div>

  {#if !pinned && !empty}
    <button class="latest" onclick={() => toBottom(true)}><Icon name="down" size={15} />Latest</button>
  {/if}

  <footer>
    <div class="write">
      {#if app.notice}<Notice pickModel={() => (picking = true)} />{/if}
      <Composer bind:text bind:picking />
    </div>
    <div class="presence" aria-live="polite">
      <Orb state={app.orb} size={34} />
      <span>{app.narration}</span>
    </div>
  </footer>
</main>

<style>
  .conversation { position: relative; flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-rows: auto 1fr auto; }
  header { display: flex; align-items: center; gap: 12px; height: 52px; padding: 0 32px; border-bottom: 1px solid var(--rule); }
  .day { font-size: 13px; color: var(--ink-2); }
  .right { margin-left: auto; display: flex; gap: 4px; align-items: center; }
  .ask { font-size: 13px; color: var(--ink-2); margin-right: 6px; }
  .tool { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border-radius: 8px; font-size: 13px; color: var(--ink-2); }
  .tool:hover { background: var(--hover); color: var(--ink); }
  .tool.strong { background: var(--ink); color: var(--paper); }
  .stream { padding: 28px 32px 12px; }
  .daybreak { display: flex; align-items: center; gap: 12px; max-width: var(--measure); margin: 6px 0 22px; font-size: 12px; color: var(--ink-3); letter-spacing: .03em; }
  .daybreak::after { content: ""; flex: 1; height: 1px; background: var(--rule); }
  footer { display: grid; grid-template-columns: minmax(0, var(--measure)) minmax(220px, 1fr); column-gap: 48px; padding: 0 32px 20px; }
  .write { min-width: 0; }
  .presence { align-self: end; display: flex; gap: 12px; align-items: center; height: 52px; margin-bottom: 26px; font-size: 13px; color: var(--ink-2); }
  .latest { position: absolute; left: calc(32px + min(var(--measure), 100% - 64px) / 2); transform: translateX(-50%); bottom: 132px; z-index: 5; display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border-radius: 15px; background: var(--raised); box-shadow: var(--shadow-pop); font-size: 13px; color: var(--ink-2); }
  .loading { display: grid; gap: 12px; max-width: var(--measure); padding-top: 8vh; }
  .loading span { height: 14px; border-radius: 7px; background: var(--sunk); animation: pulse 1.4s var(--ease) infinite; }
  .loading span:nth-child(2) { width: 82%; }
  .loading span:nth-child(3) { width: 64%; }
  @keyframes pulse { 50% { opacity: .5; } }
  @media (max-width: 1040px) {
    footer { grid-template-columns: minmax(0, 1fr); }
    .presence { display: none; }
  }
  @media (max-width: 560px) {
    header, .stream, footer { padding-left: 16px; padding-right: 16px; }
    header { padding-left: 56px; }
    footer { padding-bottom: 12px; }
    .ask { display: none; }
  }
</style>
