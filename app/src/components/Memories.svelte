<!--
  What OSCAR knows about the owner. Shelves by topic on the left; the chosen memory on the
  right with the owner's own words, when it applies, what it replaced, and two actions:
  correct it, or forget it everywhere.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import type { Memory, Message } from "../lib/types";
  import Icon from "./Icon.svelte";
  import Orb from "./Orb.svelte";
  import You from "./memories/You.svelte";
  import Bring from "./memories/Bring.svelte";

  let query = $state("");
  let view = $state<"you" | "active" | "superseded">("active");
  let bringing = $state(false);
  // "Open the memory" from elsewhere (an initiative's reason).
  $effect(() => {
    const id = app.memoryFocus;
    if (id === null) return;
    app.memoryFocus = null;
    bringing = false;
    view = "active";
    query = "";
    void load().then(() => (chosen = id));
  });
  let list = $state<Memory[]>([]);
  let history = $state<Memory[]>([]);
  let chosen = $state<number | null>(null);
  let source = $state<Message | null>(null);
  let editing = $state(false);
  let draft = $state("");
  let confirmForget = $state(false);
  let busy = $state(false);
  let loaded = $state(false);
  let error = $state<string | null>(null);

  async function load() {
    try {
      const [l, h] = await Promise.all([
        app.call("memories", { search: query.trim(), state: view === "superseded" ? "superseded" : "active" }),
        app.call("memories", { state: "superseded" }),
      ]);
      list = l;
      history = h;
      error = null;
      if (!list.some((m) => m.id === chosen)) chosen = list[0]?.id ?? null;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      loaded = true;
    }
  }
  $effect(() => {
    void view;
    void app.status?.memories;
    void load();
  });
  let searchTimer: ReturnType<typeof setTimeout>;
  function search() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(load, 200);
  }

  const current = $derived(list.find((m) => m.id === chosen) ?? null);
  $effect(() => {
    const m = current;
    editing = false;
    confirmForget = false;
    source = null;
    if (m) void app.call("source", m.source).then((s) => (source = s)).catch(() => {});
  });
  /** The chain of earlier versions this memory replaced, newest first. */
  const earlier = $derived.by(() => {
    const out: Memory[] = [];
    let next = current?.replaces ?? null;
    while (next !== null && out.length < 8) {
      const m = history.find((x) => x.id === next);
      if (!m) break;
      out.push(m);
      next = m.replaces;
    }
    return out;
  });
  const shelves = $derived.by(() => {
    const groups = new Map<string, Memory[]>();
    for (const m of list) {
      const topic = m.key.split(/[.:]/)[0] || "other";
      groups.set(topic, [...(groups.get(topic) ?? []), m]);
    }
    return [...groups].sort((a, b) => b[1].length - a[1].length);
  });
  const open = $derived(app.tasks.filter((t) => t.state === "open"));

  async function correct() {
    if (!current || !draft.trim() || draft.trim() === current.text) return (editing = false);
    busy = true;
    try {
      await app.call("edit", { id: current.id, text: draft.trim() });
      await load();
      chosen = list[0]?.id ?? null;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
      editing = false;
    }
  }
  async function forget() {
    if (!current) return;
    busy = true;
    try {
      await app.call("forget", current.id);
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
      confirmForget = false;
    }
  }
  const date = (iso: string | null) => (iso ? new Date(iso).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" }) : "");
  const title = (topic: string) => topic.charAt(0).toUpperCase() + topic.slice(1).replace(/_/g, " ");
  function keys(e: KeyboardEvent) {
    if (!["ArrowDown", "ArrowUp"].includes(e.key) || !list.length) return;
    e.preventDefault();
    const flat = shelves.flatMap(([, ms]) => ms);
    const i = flat.findIndex((m) => m.id === chosen);
    const next = flat[Math.max(0, Math.min(flat.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))];
    if (next) chosen = next.id;
  }
</script>

<svelte:window onkeydown={(e) => !(e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) && keys(e)} />

<main class="memories">
  <header>
    <h1>Memories</h1>
    <span class="count">{app.status?.memories ?? 0} known</span>
    {#if app.settings && !app.settings.learn}<span class="off">Learning is off · <button onclick={() => (app.page = "settings")}>turn on</button></span>{/if}
    <button class="bring-btn" aria-pressed={bringing} onclick={() => (bringing = !bringing)}>Bring memories</button>
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={view === "you"} onclick={() => ((view = "you"), (bringing = false))}>You</button>
      <button role="tab" aria-selected={view === "active"} onclick={() => ((view = "active"), (bringing = false))}>Known</button>
      <button role="tab" aria-selected={view === "superseded"} onclick={() => ((view = "superseded"), (bringing = false))}>Replaced</button>
    </div>
  </header>

  {#if bringing}
    <div class="scroll"><Bring close={() => ((bringing = false), void load())} /></div>
  {:else if view === "you"}
    <You />
  {:else}
  <div class="body">
    <nav class="index scroll" aria-label="Memories">
      <label class="find">
        <Icon name="search" size={16} />
        <input bind:value={query} oninput={search} placeholder="Find a memory" aria-label="Find a memory" />
      </label>
      {#if view === "active" && open.length && !query}
        <section>
          <h2>Open work <span>{open.length}</span></h2>
          {#each open as t (t.id)}
            <div class="task"><span class="ring"></span>{t.text}</div>
          {/each}
        </section>
      {/if}
      {#each shelves as [topic, ms] (topic)}
        <section>
          <h2>{title(topic)} <span>{ms.length}</span></h2>
          {#each ms as m (m.id)}
            <button class="row" aria-current={m.id === chosen} onclick={() => (chosen = m.id)}>
              <span class="text">{m.text}</span>
              {#if m.occurred}<span class="when mono">{m.occurred.slice(5)}</span>{/if}
            </button>
          {/each}
        </section>
      {/each}
      {#if loaded && !list.length}
        <p class="none">{query ? `Nothing matches “${query}”.` : view === "active" ? "Nothing yet." : "Nothing has been replaced yet."}</p>
      {/if}
    </nav>

    <article class="detail scroll">
      {#if error}
        <p class="error">{error} <button onclick={load}>Try again</button></p>
      {/if}
      {#if current}
        {#key current.id}
          <div class="card">
            <p class="topic">{title(current.key.split(/[.:]/)[0] ?? "")} · <span class="mono">{current.key}</span></p>
            {#if editing}
              <textarea bind:value={draft} rows="3" aria-label="Corrected memory"></textarea>
              <p class="hint">OSCAR will use the corrected version from now on. The old one stays under Replaced, so you can see what changed.</p>
              <div class="actions">
                <button class="primary" disabled={busy} onclick={correct}>Save correction</button>
                <button class="ghost" onclick={() => (editing = false)}>Cancel</button>
              </div>
            {:else}
              <h2 class="fact">{current.text}</h2>
              <dl>
                {#if current.occurred}<dt>Happens</dt><dd>{date(current.occurred)}</dd>{/if}
                <dt>Learned</dt><dd>{date(current.created)} from message <span class="mono">#{current.source}</span></dd>
                {#if current.state === "superseded"}<dt>Status</dt><dd>Replaced by a later correction</dd>{/if}
              </dl>
              {#if view === "active"}
                <div class="actions">
                  <button class="ghost" onclick={() => ((draft = current!.text), (editing = true))}><Icon name="retry" size={15} />Correct</button>
                  {#if confirmForget}
                    <span class="warn">OSCAR will stop using this, including where old replies repeated it. Your own messages stay readable. This can't be undone.</span>
                    <button class="danger" disabled={busy} onclick={forget}>Forget</button>
                    <button class="ghost" onclick={() => (confirmForget = false)}>Keep</button>
                  {:else}
                    <button class="ghost" onclick={() => (confirmForget = true)}><Icon name="clear" size={15} />Forget</button>
                  {/if}
                </div>
              {/if}
            {/if}
          </div>

          <section class="said">
            <h3>In your words</h3>
            {#if source}
              <blockquote>{source.content}</blockquote>
              <p class="meta">{new Date(source.created).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}</p>
            {:else}
              <blockquote class="quote">{current.quote}</blockquote>
            {/if}
          </section>

          {#if earlier.length}
            <section class="said">
              <h3>Before the correction</h3>
              <ol class="chain">
                {#each earlier as m (m.id)}<li><s>{m.text}</s><span class="meta">{date(m.created)}</span></li>{/each}
              </ol>
            </section>
          {/if}
        {/key}
      {:else if loaded && !error}
        <div class="empty">
          <Orb size={56} />
          <h2>{view === "active" ? "Nothing remembered yet" : "No corrections yet"}</h2>
          <p>{view === "active" ? "Tell OSCAR about your plans, people and preferences in the conversation. What it learns shows up here, with your own words beside it." : "When you correct something, the earlier version is kept here so you can see what changed."}</p>
        </div>
      {/if}
    </article>
  </div>
  {/if}
</main>

<style>
  .memories { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-rows: auto 1fr; }
  header { display: flex; align-items: center; gap: 14px; height: 52px; padding: 0 32px; border-bottom: 1px solid var(--rule); }
  h1 { margin: 0; font-weight: 400; font-size: 15px; }
  .count { font-size: 13px; color: var(--ink-3); }
  .off { font-size: 13px; color: var(--warn); }
  .off button { color: var(--accent); text-decoration: underline; text-underline-offset: 2px; }
  .bring-btn { margin-left: auto; height: 30px; padding: 0 12px; border-radius: 9px; border: 1px solid var(--rule-2); font-size: 13px; color: var(--ink-2); }
  .bring-btn:hover, .bring-btn[aria-pressed="true"] { background: var(--hover); color: var(--ink); }
  .tabs { display: flex; gap: 2px; padding: 3px; border-radius: 10px; background: var(--sunk); }
  .tabs button { height: 28px; padding: 0 12px; border-radius: 8px; font-size: 13px; color: var(--ink-2); }
  .tabs [aria-selected="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  .body { display: grid; grid-template-columns: minmax(300px, 400px) 1fr; min-height: 0; }
  .index { border-right: 1px solid var(--rule); padding: 14px 14px 24px; outline: none; }
  .find { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 10px; margin-bottom: 8px; border-radius: 9px; background: var(--sunk); color: var(--ink-3); }
  .find input { flex: 1; min-width: 0; border: 0; outline: none; background: none; font-size: 14px; }
  section { padding-top: 10px; }
  .index h2 { display: flex; justify-content: space-between; margin: 6px 8px 4px; font-weight: 400; font-size: 12px; color: var(--ink-3); letter-spacing: .02em; }
  .row { display: flex; align-items: baseline; gap: 10px; width: 100%; padding: 7px 8px; border-radius: 8px; text-align: left; font-size: 14px; color: var(--ink-2); }
  .row .text { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row:hover { background: var(--hover); color: var(--ink); }
  .row[aria-current="true"] { background: var(--sunk); color: var(--ink); }
  .when { font-size: 11px; color: var(--ink-3); }
  .task { display: flex; align-items: flex-start; gap: 10px; padding: 6px 8px; font-size: 14px; color: var(--ink-2); }
  .ring { width: 9px; height: 9px; border: 1.5px solid var(--accent-fill); border-radius: 50%; flex: none; margin-top: calc((1lh - 9px) / 2); }
  .none { margin: 18px 8px; color: var(--ink-3); font-size: 14px; }

  .detail { padding: 40px 48px; }
  .card, .said { max-width: var(--measure); animation: rise var(--mid) var(--ease); }
  .topic { margin: 0 0 10px; font-size: 12.5px; color: var(--ink-3); }
  .topic .mono { font-size: 11.5px; }
  .fact { margin: 0 0 18px; font-weight: 300; font-size: 28px; line-height: 1.3; }
  dl { display: grid; grid-template-columns: 90px 1fr; gap: 6px 12px; margin: 0 0 22px; font-size: 14px; }
  dt { color: var(--ink-3); }
  dd { margin: 0; }
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .ghost, .primary, .danger { display: inline-flex; align-items: center; gap: 6px; height: 34px; padding: 0 12px; border-radius: 9px; font-size: 13.5px; }
  .ghost { border: 1px solid var(--rule-2); color: var(--ink-2); }
  .ghost:hover { color: var(--ink); background: var(--hover); }
  .primary { background: var(--ink); color: var(--paper); }
  .danger { background: var(--accent-fill); color: #fff; }
  .warn { font-size: 13.5px; color: var(--ink-2); margin: 0 6px; }
  textarea { width: 100%; padding: 12px 14px; border: 1px solid var(--rule-2); border-radius: 12px; background: var(--raised); font-size: 20px; font-weight: 300; line-height: 1.4; resize: vertical; outline: none; }
  textarea:focus { border-color: var(--accent-fill); }
  .hint { margin: 8px 0 14px; font-size: 13px; color: var(--ink-3); }
  .said { margin-top: 36px; padding-top: 18px; border-top: 1px solid var(--rule); }
  h3 { margin: 0 0 10px; font-weight: 400; font-size: 12px; letter-spacing: .03em; color: var(--ink-3); }
  blockquote { margin: 0; padding-left: 14px; border-left: 2px solid var(--accent-fill); white-space: pre-wrap; color: var(--ink); }
  .meta { display: block; margin: 6px 0 0; font-size: 12px; color: var(--ink-3); }
  .chain { margin: 0; padding: 0; list-style: none; display: grid; gap: 10px; }
  .chain s { color: var(--ink-2); text-decoration-color: var(--ink-4); }
  .empty { max-width: 420px; padding-top: 10vh; color: var(--ink-2); }
  .empty h2 { margin: 18px 0 6px; font-weight: 300; font-size: 24px; color: var(--ink); }
  .empty p { margin: 0; }
  .error { color: var(--accent); font-size: 14px; }
  .error button { text-decoration: underline; color: inherit; }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
  @media (max-width: 860px) {
    .body { grid-template-columns: 1fr; grid-template-rows: minmax(0, 45%) 1fr; }
    .index { border-right: 0; border-bottom: 1px solid var(--rule); }
    .detail { padding: 24px; }
  }
  @media (max-width: 560px) { header { padding-left: 56px; padding-right: 16px; } .count, .off { display: none; } }
</style>
