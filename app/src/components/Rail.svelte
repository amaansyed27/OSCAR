<!--
  The sidebar, "Quiet". At the top the Orb and OSCAR, with search and a new chat. Then home,
  and Projects: each folds open and shut (OSCAR remembers which), its moon in its own colour
  fills as it opens, and its chats hang one after another on a thread in that colour. Projects
  as a whole folds too. The open row is marked by its text alone. Made, Memories, Automations
  and Orbit sit in a dock on a gentle arc: the one under the pointer (or focus) grows and names
  itself, its neighbours grow a little, the rest blur back. Usage and settings at the foot.
  Folded (unpinned, or a narrow window) it keeps the Orb, the project moons and the icons.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import type { Chat, Project } from "../lib/types";
  import Icon from "./Icon.svelte";
  import Orb from "./Orb.svelte";
  import Meter from "./rail/Meter.svelte";
  import QuickSwitch from "./rail/QuickSwitch.svelte";
  import RowMenu, { type MenuRow } from "./rail/RowMenu.svelte";
  import { places, goHome, atHome, inProject, homeReading, projectReading, lively, tint, chatTitle, chatMenu, projectMenu, type Place } from "./rail/readings";

  const SHOWN = 5;
  let hovered = $state(false);
  let width = $state(innerWidth);
  const narrow = $derived(width < 560);
  const wide = $derived((app.railPinned && !narrow) || hovered);
  /** Projects whose every chat is showing ("more" was clicked). */
  let all = $state<Record<number, boolean>>({});
  const chatsOf = (id: number) => app.chatsOf[id] ?? [];
  const hereChat = (c: Chat) => app.page === "conversation" && app.chat === c.id;

  // Which projects are open. The owner's choice is remembered; one never touched is open
  // while it holds the open chat.
  const FOLD = "oscar.fold";
  let fold = $state<Record<number, boolean>>(read());
  function read(): Record<number, boolean> {
    try {
      return JSON.parse(localStorage.getItem(FOLD) ?? "{}");
    } catch {
      return {};
    }
  }
  const isOpen = (p: Project) => fold[p.id] ?? inProject(p.id);
  function toggle(p: Project) {
    fold[p.id] = !isOpen(p);
    try {
      localStorage.setItem(FOLD, JSON.stringify(fold));
    } catch {
      /* the choice just won't be remembered */
    }
  }
  // Going into a project (a new chat, Ctrl+K) opens it, even if it was folded.
  $effect(() => {
    const id = app.project;
    if (id != null && app.page === "conversation" && fold[id] === false) toggle(app.projects.find((p) => p.id === id)!);
  });

  // A new project is named where its row will be.
  let naming = $state(false);
  let name = $state("");
  async function create() {
    const n = name.trim();
    naming = false;
    if (n) await app.projectsDo("createProject", n);
  }
  // Renaming happens in the row itself.
  let renaming = $state<{ kind: "chat" | "project"; id: number } | null>(null);
  let value = $state("");
  function rename(kind: "chat" | "project", id: number, now: string) {
    hovered = true;
    renaming = { kind, id };
    value = now;
  }
  async function renamed() {
    const r = renaming;
    const v = value.trim();
    renaming = null;
    if (!r) return;
    if (r.kind === "project" && v) await app.projectsDo("renameProject", { id: r.id, name: v });
    if (r.kind === "chat") await app.projectsDo("renameChat", { id: r.id, name: v });
  }
  const focus = (node: HTMLInputElement) => {
    node.focus();
    node.select();
  };

  let menu = $state<{ x: number; y: number; rows: MenuRow[] } | null>(null);
  function chatMenuAt(e: MouseEvent, c: Chat) {
    e.preventDefault();
    menu = { x: e.clientX, y: e.clientY, rows: chatMenu(c, () => rename("chat", c.id, c.title)) };
  }
  function projectMenuAt(e: MouseEvent, p: Project) {
    e.preventDefault();
    menu = { x: e.clientX, y: e.clientY, rows: projectMenu(p, () => rename("project", p.id, p.name)) };
  }

  let switching = $state(false);
  function keys(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      switching = !switching;
    }
    // Ctrl+\ shows or hides the side panel beside any chat.
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key === "\\" && app.page === "conversation") {
      e.preventDefault();
      app.showWork(!app.workOpen);
    }
  }
  // Arrow keys walk the rows; Enter opens one (a button does that itself).
  function walk(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const rows = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("[data-walk]")].filter((r) => r.offsetHeight > 4 && getComputedStyle(r).visibility !== "hidden");
    const at = rows.indexOf(document.activeElement as HTMLElement);
    rows[(at + (e.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length]?.focus();
    e.preventDefault();
  }
  function place(page: Place["page"] | "settings") {
    app.page = page;
    hovered = false;
  }
  function open(f: () => void) {
    f();
    if (!app.railPinned) hovered = false;
  }
  const newChat = () => open(() => app.projectsDo("newChat", app.page === "conversation" ? app.project : null));

  // The Projects section folds as a whole too; remembered across restarts.
  const SHELF = "oscar.projects";
  let shelf = $state(readShelf());
  function readShelf(): boolean {
    try {
      return localStorage.getItem(SHELF) !== "folded";
    } catch {
      return true;
    }
  }
  function toggleShelf(to = !shelf) {
    shelf = to;
    try {
      localStorage.setItem(SHELF, shelf ? "open" : "folded");
    } catch {
      /* the choice just won't be remembered */
    }
  }

  // The dock: four places on an arc. `near` is the one under the pointer or focus.
  let near = $state<number | null>(null);
  const ARC = [9, 1, 1, 9];
  const grow = (i: number) => (near === null ? 1 : [1.5, 1.16][Math.abs(i - near)] ?? 0.9);
  const back = (i: number) => near !== null && Math.abs(i - near) > 1;
  function dockKeys(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    const b = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("button")];
    b[((near ?? 0) + (e.key === "ArrowRight" ? 1 : -1) + b.length) % b.length]?.focus();
    e.preventDefault();
  }
  const shown = $derived(near === null ? null : (places[near] ?? null));
</script>

{#snippet chatRow(c: Chat)}
  {#if renaming?.kind === "chat" && renaming.id === c.id}
    <input class="rename sub" use:focus bind:value placeholder="Name this chat" aria-label="Chat name" onkeydown={(e) => (e.key === "Enter" ? renamed() : e.key === "Escape" && (renaming = null))} onblur={renamed} />
  {:else}
    <button class="item chat" data-walk data-chat={c.id} aria-current={hereChat(c) ? "page" : undefined} onclick={() => open(() => app.openChat(c.id))} oncontextmenu={(e) => chatMenuAt(e, c)}>
      <span class="label">{chatTitle(c)}</span>
    </button>
  {/if}
{/snippet}

{#snippet chatList(id: number)}
  {@const list = chatsOf(id)}
  {#each all[id] ? list : list.slice(0, SHOWN) as c (c.id)}{@render chatRow(c)}{/each}
  {#if list.length > SHOWN}
    <button class="item chat more" data-walk onclick={() => (all[id] = !all[id])}><span class="label">{all[id] ? "Fewer" : `${list.length - SHOWN} more`}</span></button>
  {/if}
{/snippet}

<svelte:window onkeydown={keys} bind:innerWidth={width} />
<div class="slot" class:pinned={app.railPinned && !narrow}>
  <nav class="rail" class:wide class:floating={wide && !(app.railPinned && !narrow)} aria-label="Main" onmouseenter={() => (hovered = true)} onmouseleave={() => !naming && !renaming && !menu && (hovered = false)}>
    {#if wide}
      <div class="top">
        <button class="brand" data-place="Home" class:here={atHome()} onclick={() => open(goHome)} title="Home: the main chat" aria-label="OSCAR, home">
          <Orb state={app.orb} size={28} />
          <span class="wordmark">OSCAR</span>
        </button>
        <button class="tool find" onclick={() => (switching = true)} title="Find a chat, project or place (Ctrl K)" aria-label="Find (Ctrl K)"><Icon name="search" size={16} /></button>
        <button class="tool compose" onclick={newChat} title="New chat" aria-label="New chat"><Icon name="compose" size={16} /></button>
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div class="talk" role="group" aria-label="Talk" onkeydown={walk}>
        <div class="home-group">
          <button class="item home" data-walk aria-current={atHome() ? "page" : undefined} aria-label={`Home, ${app.projects.length} ${app.projects.length === 1 ? "project" : "projects"}${homeReading() ? `, ${homeReading()}` : ""}`} onclick={() => open(goHome)}>
            <!-- The main chat is the sun the projects orbit: one moon per project, in its colour. -->
            <svg class="mark orbit" viewBox="0 0 20 20" aria-hidden="true">
              <circle class="ring" cx="10" cy="10" r="7" />
              <circle class="sun" cx="10" cy="10" r="2.6" />
              <g class="moons">
                {#each app.projects.slice(0, 8) as p, i (p.id)}
                  {@const a = ((-90 + (i * 360) / Math.min(app.projects.length, 8)) * Math.PI) / 180}
                  {#if p.unread}<circle class="fresh" cx={10 + 7 * Math.cos(a)} cy={10 + 7 * Math.sin(a)} r="2.7" style:--c={tint(p)} />{/if}
                  <circle cx={10 + 7 * Math.cos(a)} cy={10 + 7 * Math.sin(a)} r="1.55" style:fill={tint(p)} />
                {/each}
              </g>
            </svg>
            <span class="label">Home</span>
            {#if homeReading()}<span class="reading">{homeReading()}</span>{/if}
          </button>
          {#if chatsOf(0).length}<div class="thread" style:--c="var(--ink-4)">{@render chatList(0)}</div>{/if}
        </div>
        <div class="section">
          <button class="shelf-head" data-walk aria-expanded={shelf} onclick={() => toggleShelf()}><span>Projects</span><Icon name="chevron" size={12} /></button>
          <button class="item new" onclick={() => ((name = ""), (naming = true), toggleShelf(true))} title="New project" aria-label="New project"><Icon name="plus" size={14} /></button>
        </div>
        <div class="shelf" class:open={shelf}><div class="shelf-in">
        {#if naming}
          <input class="rename" use:focus bind:value={name} placeholder="Name the project" aria-label="New project name" onkeydown={(e) => (e.key === "Enter" ? create() : e.key === "Escape" && (naming = false))} onblur={() => (naming = false)} />
        {/if}
        {#each app.projects as p (p.id)}
          <div class="project" class:open={isOpen(p)} style:--c={tint(p)}>
            {#if renaming?.kind === "project" && renaming.id === p.id}
              <input class="rename" use:focus bind:value placeholder="Name the project" aria-label="Project name" onkeydown={(e) => (e.key === "Enter" ? renamed() : e.key === "Escape" && (renaming = null))} onblur={renamed} />
            {:else}
              <button class="item proj" data-walk data-project={p.id} aria-expanded={isOpen(p)} aria-current={inProject(p.id) && !isOpen(p) ? "page" : undefined} onclick={() => toggle(p)} oncontextmenu={(e) => projectMenuAt(e, p)}>
                <i class="dot moon" class:lively={lively(p)}></i>
                <span class="label">{p.name}</span>
                {#if projectReading(p)}<span class="reading" class:live={lively(p)}>{projectReading(p)}</span>{/if}
              </button>
              <button class="newchat" onclick={() => open(() => app.projectsDo("newChat", p.id))} title="New chat in {p.name}" aria-label="New chat in {p.name}"><Icon name="plus" size={14} /></button>
            {/if}
            <div class="kids"><div class="thread">{@render chatList(p.id)}</div></div>
          </div>
        {/each}
        </div></div>
      </div>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="dock" role="toolbar" aria-label="Places" tabindex="-1" onkeydown={dockKeys} onmouseleave={() => (near = null)}>
        <span class="name" aria-live="polite">{#if shown}{shown.label}{#if shown.reading()}<span class="r">{shown.reading()}</span>{/if}{/if}</span>
        <svg class="arc" viewBox="0 0 236 30" preserveAspectRatio="none" aria-hidden="true">
          <path d="M 14 28.4 Q 118 3.6 222 28.4" />
          {#each places as p, i (p.label)}{#if p.fresh()}<circle cx={29.5 + i * 59} cy={16 + (ARC[i] ?? 0)} r="2.6" />{/if}{/each}
        </svg>
        {#each places as p, i (p.label)}
          <button class="spot" class:back={back(i)} data-place={p.label} aria-current={app.page === p.page ? "page" : undefined} aria-label={p.reading() ? `${p.label}, ${p.reading()}` : p.label} style:--y="{ARC[i] ?? 0}px" style:--s={grow(i)} onmouseenter={() => (near = i)} onfocus={() => (near = i)} onblur={() => (near = null)} onclick={() => place(p.page)}>
            <Icon name={p.icon} size={19} />
          </button>
        {/each}
      </div>
      <div class="foot">
        <Meter left={268} />
        <button class="item icon" data-place="Settings" aria-current={app.page === "settings" ? "page" : undefined} onclick={() => place("settings")} title="Settings" aria-label="Settings"><Icon name="settings" /></button>
        {#if !narrow}<button class="item icon" onclick={() => app.togglePin()} aria-pressed={app.railPinned} title={app.railPinned ? "Let the sidebar fold" : "Keep the sidebar open"} aria-label={app.railPinned ? "Let the sidebar fold" : "Keep the sidebar open"}><Icon name="pin" size={16} /></button>{/if}
      </div>
    {:else}
      <!-- Folded: the Orb, the project dots, the places as icons. -->
      <button class="mini-home" data-place="Home" class:here={atHome()} onclick={goHome} aria-label="OSCAR, the main chat" title="Home"><Orb state={app.orb} size={30} /></button>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div class="dots" role="group" aria-label="Projects" onkeydown={walk}>
        {#each app.projects.slice(0, 8) as p (p.id)}
          <button class="dotbtn" data-walk aria-current={inProject(p.id) ? "page" : undefined} onclick={() => app.openProject(p.id)} title={p.name} aria-label={p.name}>
            <i class="dot" class:lively={lively(p)} style:--c={tint(p)}></i>
          </button>
        {/each}
      </div>
      {#each places as p (p.label)}
        <button class="item icon" data-place={p.label} aria-current={app.page === p.page ? "page" : undefined} onclick={() => place(p.page)} title={p.reading() ? `${p.label} · ${p.reading()}` : p.label} aria-label={p.reading() ? `${p.label}, ${p.reading()}` : p.label}><Icon name={p.icon} /></button>
      {/each}
      <span class="spacer"></span>
      <Meter left={76} label={false} compact />
      <button class="item icon" data-place="Settings" aria-current={app.page === "settings" ? "page" : undefined} onclick={() => place("settings")} title="Settings" aria-label="Settings"><Icon name="settings" /></button>
      {#if !narrow}<button class="item icon" onclick={() => app.togglePin()} aria-pressed={app.railPinned} title="Keep the sidebar open" aria-label="Keep the sidebar open"><Icon name="pin" size={16} /></button>{/if}
    {/if}
  </nav>
</div>
{#if switching}<QuickSwitch close={() => (switching = false)} />{/if}
{#if menu}<RowMenu x={menu.x} y={menu.y} rows={menu.rows} close={() => (menu = null)} />{/if}

<style>
  .slot { position: relative; z-index: 20; width: 60px; flex: none; height: 100vh; transition: width var(--mid) var(--ease); }
  .slot.pinned { width: 256px; }
  .rail {
    position: absolute; top: 0; left: 0; height: 100vh; width: 60px; display: flex; flex-direction: column; align-items: center; gap: 2px;
    padding: 12px 0; border-right: 1px solid var(--rule); background: var(--paper); overflow: hidden;
    transition: width var(--mid) var(--ease), box-shadow var(--mid) var(--ease);
  }
  .rail.wide { width: 256px; align-items: stretch; padding: 10px 0 10px; letter-spacing: .01em; }
  .rail.floating { box-shadow: var(--shadow-pop); }

  /* The top: the Orb and OSCAR (home), then find and a new chat. */
  .top { display: flex; align-items: center; gap: 2px; margin: 0 10px 8px; flex: none; }
  .brand { display: flex; align-items: center; gap: 11px; height: 42px; padding: 0 8px; border-radius: 12px; flex: 1; min-width: 0; }
  .brand:hover { background: var(--hover); }
  .brand:focus-visible, .mini-home:focus-visible, .tool:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 2px; }
  .spot:focus-visible { outline: 1px solid color-mix(in srgb, var(--accent-fill) 70%, transparent); outline-offset: 1px; }
  .wordmark { font-family: "Azonix"; letter-spacing: .18em; font-size: 13px; }
  .tool { width: 32px; height: 32px; display: grid; place-items: center; border-radius: 50%; color: var(--ink-3); transition: background var(--fast) var(--ease), color var(--fast) var(--ease), transform var(--mid) var(--spring); }
  .tool:hover { background: var(--hover); color: var(--ink); transform: rotate(-8deg); }

  /* The list scrolls on its own; the dock and foot stay put. */
  .talk { position: relative; flex: 1 1 auto; min-height: 120px; display: flex; flex-direction: column; gap: 1px; padding: 0 10px 8px; overflow-y: auto; scrollbar-width: thin; }
  .rail.wide :global(.item) { height: 34px; }
  .talk :global(.item), .talk :global(.item:hover), .talk :global(.item[aria-current="page"]) { background: none; }
  .talk .item:hover .label { transform: translateX(3px); color: var(--ink); }
  .talk .label { transition: transform var(--mid) var(--spring), color var(--fast) var(--ease); }
  /* The open row is marked by its text alone: full ink, normal weight. Others stay ink-2. */
  .talk :global(.item[aria-current="page"]) { color: var(--ink); font-weight: 400; }

  .home-group { display: flex; flex-direction: column; gap: 1px; }
  .home { grid-template-columns: 20px minmax(0, 1fr) auto; }
  .mark { display: grid; place-items: center; }
  .orbit { width: 18px; height: 18px; justify-self: center; overflow: visible; }
  .orbit .ring { fill: none; stroke: var(--ink-4); stroke-width: .8; }
  .orbit .sun { fill: var(--accent-fill); }
  .orbit .fresh { fill: none; stroke: var(--c); stroke-width: .9; opacity: .7; }
  .orbit .moons { transform-origin: 10px 10px; transition: transform 220ms var(--ease); }
  .home:hover .orbit .moons, .home:focus-visible .orbit .moons { transform: rotate(14deg); }
  .section { display: flex; align-items: center; height: 30px; margin-top: 12px; padding: 0 4px 0 10px; font-size: 12px; color: var(--ink-3); letter-spacing: .04em; }
  .section .new { margin-left: auto; width: 26px; height: 26px; padding: 0; display: grid; place-items: center; border-radius: 50%; color: var(--ink-3); transition: transform var(--mid) var(--spring), color var(--fast) var(--ease); }
  .section .new:hover { color: var(--ink); transform: rotate(90deg); }
  .talk .section :global(.item.new) { height: 26px; }
  /* The Projects header folds the whole section. */
  .shelf-head { display: flex; align-items: center; gap: 6px; height: 26px; margin-left: -6px; padding: 0 6px; border-radius: 7px; color: inherit; letter-spacing: inherit; }
  .shelf-head:hover { color: var(--ink); }
  .shelf-head:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: -2px; }
  .shelf-head :global(svg) { opacity: .7; transform: rotate(0deg); transition: transform var(--mid) var(--spring); }
  .shelf-head[aria-expanded="true"] :global(svg) { transform: rotate(90deg); }
  .shelf { display: grid; grid-template-rows: 0fr; transition: grid-template-rows var(--mid) var(--ease), visibility 0s linear var(--mid); visibility: hidden; }
  .shelf.open { grid-template-rows: 1fr; visibility: visible; transition: grid-template-rows var(--mid) var(--ease); }
  .shelf-in { min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: 1px; }
  /* Folded chats can't be reached by Tab or the arrows. */
  .kids { visibility: hidden; transition: grid-template-rows var(--mid) var(--ease), visibility 0s linear var(--mid); }
  .project.open > .kids { visibility: visible; transition: grid-template-rows var(--mid) var(--ease); }

  /* A project: its moon fills as it opens; its chats hang on a thread in its colour. */
  .project { position: relative; display: flex; flex-direction: column; margin-top: 2px; }
  .proj { grid-template-columns: 20px minmax(0, 1fr) auto; }
  .proj .label { overflow: hidden; text-overflow: ellipsis; }
  .proj .reading.live { color: var(--accent); }
  .moon { position: relative; justify-self: center; display: block; width: 11px; height: 11px; border-radius: 50%; border: 1.5px solid var(--c); transition: transform var(--mid) var(--spring); }
  .moon::before { content: ""; position: absolute; inset: 1.5px; border-radius: 50%; background: var(--c); transform: scale(0); transition: transform var(--mid) var(--spring); }
  .project.open .moon::before { transform: scale(1); }
  .proj:hover .moon { transform: scale(1.15); }
  .kids { display: grid; grid-template-rows: 0fr; transition: grid-template-rows var(--mid) var(--ease); }
  .project.open > .kids { grid-template-rows: 1fr; }
  .kids > .thread { overflow: hidden; min-height: 0; }
  .thread { position: relative; display: flex; flex-direction: column; gap: 1px; }
  .thread::before { content: ""; position: absolute; left: 19.5px; top: 2px; bottom: 10px; width: 1px; background: linear-gradient(var(--c), transparent); opacity: .55; }
  .chat { grid-template-columns: minmax(0, 1fr) auto; padding-left: 34px; font-size: 14px; color: var(--ink-2); opacity: 0; transform: translateY(-4px); transition: opacity var(--mid) var(--ease), transform var(--mid) var(--spring); }
  .home-group .chat, .project.open .chat { opacity: 1; transform: none; }
  .rail.wide .chat { height: 32px; }
  .chat .label { overflow: hidden; text-overflow: ellipsis; }
  .more .label { color: var(--ink-3); font-size: 12.5px; }
  /* A project's own "new chat" shows on hover, where its reading was. */
  .newchat { position: absolute; z-index: 2; top: 5px; right: 4px; width: 24px; height: 24px; display: grid; place-items: center; border-radius: 7px; color: var(--ink-3); background: var(--hover); opacity: 0; transition: opacity var(--fast) var(--ease); }
  .project:has(> .proj:hover) .newchat, .newchat:hover, .newchat:focus-visible { opacity: 1; }
  .project:has(> .proj:hover) .proj .reading, .project:has(> .newchat:hover) .proj .reading { opacity: 0; }
  .newchat:hover { color: var(--ink); background: var(--sunk); }
  .rename { height: 34px; margin: 0 4px; padding: 0 6px 0 34px; font: 400 14.5px "Neuhade"; letter-spacing: .01em; color: var(--ink); background: none; border: 0; border-bottom: 1px solid var(--accent-fill); outline: none; }
  .rename.sub { font-size: 14px; }
  .rename::placeholder { color: var(--ink-4); }
  .dot { position: relative; justify-self: center; display: block; width: 10px; height: 10px; border-radius: 50%; background: var(--c); }
  .dot.moon { background: none; }

  /* The dock: a gentle arc of places, like a watch's crown menu. */
  .dock { position: relative; flex: none; display: grid; grid-template-columns: repeat(4, 1fr); align-items: end; height: 96px; margin: 4px 10px 0; padding-bottom: 18px; outline: none; }
  .name { position: absolute; left: 0; right: 0; top: 0; height: 18px; display: flex; justify-content: center; gap: 8px; font-size: 13px; color: var(--ink); white-space: nowrap; pointer-events: none; }
  .name .r { font: 11px/18px "DM Mono", monospace; letter-spacing: 0; color: var(--ink-3); }
  .arc { position: absolute; left: 0; right: 0; bottom: 0; width: 100%; height: 30px; overflow: visible; pointer-events: none; }
  .arc path { fill: none; stroke: var(--rule-2); stroke-width: 1; vector-effect: non-scaling-stroke; }
  .arc circle { fill: var(--accent-fill); }
  .spot { justify-self: center; width: 40px; height: 40px; display: grid; place-items: center; border-radius: 50%; color: var(--ink-3); transform-origin: 50% 100%;
    transform: translateY(var(--y)) scale(var(--s, 1)); filter: blur(0); opacity: 1;
    transition: transform var(--mid) var(--spring), filter var(--mid) var(--ease), opacity var(--mid) var(--ease), color var(--fast) var(--ease); }
  .spot:hover, .spot:focus-visible { color: var(--ink); }
  .spot.back { filter: blur(1px); opacity: .5; }
  .spot[aria-current="page"] { color: var(--accent); background: radial-gradient(circle, var(--accent-soft), transparent 70%); }

  .spacer { flex: 1 0 8px; }
  .foot { flex: none; display: grid; grid-template-columns: 1fr auto auto; gap: 2px; padding: 6px 10px 0; position: relative; }
  .foot::before { content: ""; position: absolute; left: 10px; right: 10px; top: 0; height: 1px; background: linear-gradient(90deg, transparent, var(--rule-2), transparent); }
  .foot :global(.meter) { gap: 8px; padding: 0 6px; min-width: 0; }
  .foot > .icon { width: 34px; padding: 0; place-items: center; grid-template-columns: 1fr; }
  .foot :global(.meter .reading) { font: 11px "DM Mono", monospace; letter-spacing: 0; }
  .rail :global(.item):focus-visible { outline: 2px solid var(--accent-fill); outline-offset: -2px; }

  /* Something is happening there: a soft ring breathes out of the moon. */
  .lively::after { content: ""; position: absolute; inset: -2px; border-radius: 50%; box-shadow: 0 0 0 0 var(--c); animation: breathe 2.4s var(--ease) infinite; }
  @keyframes breathe { 0% { box-shadow: 0 0 0 0 color-mix(in srgb, var(--c) 55%, transparent); } 70%, 100% { box-shadow: 0 0 0 7px transparent; } }

  /* Folded. */
  .mini-home { width: 40px; height: 40px; display: grid; place-items: center; border-radius: 50%; margin-bottom: 8px; position: relative; }
  .mini-home.here::after { content: ""; position: absolute; inset: -2px; border-radius: 50%; border: 1.5px solid var(--accent-fill); opacity: .55; }
  .dots { display: flex; flex-direction: column; align-items: center; gap: 2px; padding-bottom: 8px; margin-bottom: 8px; border-bottom: 1px solid var(--rule); width: 36px; }
  .dots:empty { display: none; }
  .dotbtn { width: 32px; height: 26px; display: grid; place-items: center; border-radius: 8px; color: var(--ink-3); }
  .dotbtn:hover, .dotbtn:focus-visible { background: var(--hover); color: var(--ink); outline: none; }
  .dotbtn[aria-current="page"] { background: var(--accent-soft); }
  .dotbtn[aria-current="page"] .dot { box-shadow: 0 0 0 2px var(--paper), 0 0 0 3.5px var(--c); }
  .icon { grid-template-columns: 20px; width: 40px; padding: 0 10px; }
  .rail:not(.wide) :global(.meter) { width: 44px; border-radius: 10px; }

  @media (max-width: 560px) {
    .slot, .slot.pinned { width: 52px; }
    .rail:not(.wide) { width: 52px; }
  }
  @media (prefers-reduced-motion: reduce) {
    .slot, .rail, .newchat, .kids, .project.open > .kids, .shelf, .shelf.open, .shelf-head :global(svg), .chat, .moon, .moon::before, .label, .tool, .spot, .section .new { transition: none; }
    .lively::after { animation: none; box-shadow: 0 0 0 2px color-mix(in srgb, var(--c) 45%, transparent); }
    .spot { transform: translateY(var(--y)); }
    .spot.back { filter: none; opacity: 1; }
    .tool:hover, .section .new:hover, .proj:hover .moon, .home:hover .orbit .moons, .home:focus-visible .orbit .moons { transform: none; }
    .orbit .moons { transition: none; }
    .talk .item:hover .label { transform: none; }
  }
</style>
