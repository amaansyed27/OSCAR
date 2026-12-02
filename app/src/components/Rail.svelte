<!--
  The sidebar, "Shelves". At the top the Orb and OSCAR: home, the main chat. Then Talk: home,
  and each project with its chats listed under it (newest first, five, then "more"), the open
  chat marked. A project's row offers a new chat on hover; right-click a chat or a project for
  rename, move and archive. Then Things, Help and Reach, each with its live reading.
  Folded (unpinned, or a narrow window) it keeps the Orb, the project dots and the icons; the
  names come back on hover or when pinned. Ctrl+K goes anywhere by typing.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import type { Chat, Project } from "../lib/types";
  import Icon from "./Icon.svelte";
  import Orb from "./Orb.svelte";
  import Meter from "./rail/Meter.svelte";
  import QuickSwitch from "./rail/QuickSwitch.svelte";
  import RowMenu, { type MenuRow } from "./rail/RowMenu.svelte";
  import { groups, goHome, atHome, inProject, homeReading, projectReading, lively, tint, talkWhen, chatTitle, chatMenu, projectMenu } from "./rail/readings";

  const SHOWN = 5;
  let hovered = $state(false);
  let width = $state(innerWidth);
  const narrow = $derived(width < 560);
  const wide = $derived((app.railPinned && !narrow) || hovered);
  /** Projects whose every chat is showing ("more" was clicked). */
  let all = $state<Record<number, boolean>>({});
  const chatsOf = (id: number) => app.chatsOf[id] ?? [];
  const hereChat = (c: Chat) => app.page === "conversation" && app.chat === c.id;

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
  // Arrow keys walk the rows under Talk; Enter opens one (a button does that itself).
  function walk(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const rows = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("[data-walk]")];
    const at = rows.indexOf(document.activeElement as HTMLElement);
    rows[(at + (e.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length]?.focus();
    e.preventDefault();
  }
  function place(page: (typeof groups)[number]["places"][number]["page"]) {
    if (page) app.page = page;
    hovered = false;
  }
  function open(f: () => void) {
    f();
    if (!app.railPinned) hovered = false;
  }
</script>

{#snippet chatRow(c: Chat)}
  {#if renaming?.kind === "chat" && renaming.id === c.id}
    <input class="rename sub" use:focus bind:value placeholder="Name this chat" aria-label="Chat name" onkeydown={(e) => (e.key === "Enter" ? renamed() : e.key === "Escape" && (renaming = null))} onblur={renamed} />
  {:else}
    <button class="item chat" data-walk data-chat={c.id} aria-current={hereChat(c) ? "page" : undefined} onclick={() => open(() => app.openChat(c.id))} oncontextmenu={(e) => chatMenuAt(e, c)}>
      <span class="label">{chatTitle(c)}</span>
      <span class="reading">{c.last ? talkWhen(c.last) : "new"}</span>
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
      <button class="brand" data-place="Home" class:here={atHome()} onclick={() => open(goHome)} title="Home: the main chat" aria-label="OSCAR, home">
        <Orb state={app.orb} size={30} />
        <span class="wordmark">OSCAR</span>
      </button>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div class="talk" role="group" aria-label="Talk" onkeydown={walk}>
        <h6>Talk <button class="find" onclick={() => (switching = true)} title="Find a chat, project or place (Ctrl K)"><Icon name="search" size={13} /><kbd>Ctrl K</kbd></button></h6>
        <button class="item home" data-walk aria-current={atHome() ? "page" : undefined} onclick={() => open(goHome)}>
          <Icon name="chat" />
          <span class="label">OSCAR</span>
          <span class="reading">{homeReading()}</span>
        </button>
        {@render chatList(0)}
        {#each app.projects as p (p.id)}
          <div class="project" class:open={inProject(p.id)}>
            {#if renaming?.kind === "project" && renaming.id === p.id}
              <input class="rename" use:focus bind:value placeholder="Name the project" aria-label="Project name" onkeydown={(e) => (e.key === "Enter" ? renamed() : e.key === "Escape" && (renaming = null))} onblur={renamed} />
            {:else}
              <button class="item proj" data-walk data-project={p.id} aria-current={inProject(p.id) && !chatsOf(p.id).some(hereChat) ? "page" : undefined} onclick={() => open(() => app.openProject(p.id))} oncontextmenu={(e) => projectMenuAt(e, p)}>
                <i class="dot" class:lively={lively(p)} style:--c={tint(p)}></i>
                <span class="label">{p.name}</span>
                <span class="reading" class:live={lively(p)}>{projectReading(p)}</span>
              </button>
              <button class="newchat" onclick={() => open(() => app.projectsDo("newChat", p.id))} title="New chat in {p.name}" aria-label="New chat in {p.name}"><Icon name="plus" size={14} /></button>
            {/if}
            {@render chatList(p.id)}
          </div>
        {/each}
        {#if naming}
          <input class="rename" use:focus bind:value={name} placeholder="Name the project" aria-label="New project name" onkeydown={(e) => (e.key === "Enter" ? create() : e.key === "Escape" && (naming = false))} onblur={() => (naming = false)} />
        {:else}
          <button class="item new" data-walk onclick={() => ((name = ""), (naming = true))}><Icon name="plus" size={16} /><span class="label">New project</span></button>
        {/if}
      </div>
      <div class="places">
        {#each groups as g (g.name)}
          <h6>{g.name}</h6>
          {#each g.places as p (p.label)}
            {#if p.page}
              {@const page = p.page}
              <button class="item" data-place={p.label} aria-current={app.page === page ? "page" : undefined} onclick={() => place(page)}>
                <Icon name={p.icon} />
                <span class="label">{p.label}</span>
                <span class="reading">{p.reading()}</span>
              </button>
            {:else}
              <span class="item later" title={p.later}><Icon name={p.icon} /><span class="label">{p.label}</span><span class="reading">{p.reading()}</span></span>
            {/if}
          {/each}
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
      {#each groups as g (g.name)}
        {#each g.places as p (p.label)}
          {#if p.page}
            {@const page = p.page}
            <button class="item icon" data-place={p.label} aria-current={app.page === page ? "page" : undefined} onclick={() => place(page)} title="{p.label} · {p.reading()}" aria-label={p.label}><Icon name={p.icon} /></button>
          {/if}
        {/each}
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
  .rail.wide { width: 256px; align-items: stretch; padding: 10px 0 12px; }
  .rail.floating { box-shadow: var(--shadow-pop); }

  .brand { display: flex; align-items: center; gap: 12px; height: 44px; margin: 0 10px 4px; padding: 0 8px; border-radius: 12px; flex: none; }
  .brand:hover { background: var(--hover); }
  .brand:focus-visible, .mini-home:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 2px; }
  .wordmark { font-family: "Azonix"; letter-spacing: .18em; font-size: 13px; }

  h6 { display: flex; align-items: center; margin: 10px 10px 3px; height: 18px; font: 400 11px/14px "Neuhade"; letter-spacing: .06em; color: var(--ink-4); white-space: nowrap; }
  .find { margin-left: auto; display: inline-flex; align-items: center; gap: 5px; height: 20px; padding: 0 6px; border-radius: 6px; color: var(--ink-4); }
  .find:hover, .find:focus-visible { background: var(--hover); color: var(--ink-2); outline: none; }
  kbd { font: 10.5px "DM Mono", monospace; letter-spacing: 0; }

  /* Talk scrolls on its own; the places below stay put. */
  .talk { flex: 1 1 auto; min-height: 120px; display: flex; flex-direction: column; gap: 1px; padding: 0 10px 8px; overflow-y: auto; scrollbar-width: thin; }
  .rail.wide :global(.item) { height: 32px; }
  .project { position: relative; display: flex; flex-direction: column; gap: 1px; margin-top: 4px; }
  .proj { grid-template-columns: 20px minmax(0, 1fr) auto; }
  .proj .label { overflow: hidden; text-overflow: ellipsis; }
  .proj .reading.live { color: var(--accent); }
  /* A project's own "new chat" shows on hover, where its reading was. */
  .newchat { position: absolute; top: 4px; right: 4px; width: 24px; height: 24px; display: grid; place-items: center; border-radius: 7px; color: var(--ink-3); background: var(--hover); opacity: 0; transition: opacity var(--fast) var(--ease); }
  .project:hover .newchat, .newchat:focus-visible { opacity: 1; }
  .project:hover .proj .reading { opacity: 0; }
  .newchat:hover { color: var(--ink); background: var(--sunk); }
  /* Chats sit under their project, indented to its name. */
  .chat { grid-template-columns: minmax(0, 1fr) auto; padding-left: 40px; font-size: 13.5px; color: var(--ink-2); }
  .rail.wide .chat { height: 30px; }
  .chat .label { overflow: hidden; text-overflow: ellipsis; }
  .chat[aria-current="page"] { color: var(--ink); }
  .chat[aria-current="page"]::before { content: ""; position: absolute; left: 30px; top: 9px; bottom: 9px; width: 2px; border-radius: 2px; background: var(--accent-fill); }
  .chat { position: relative; }
  .more .label { color: var(--ink-3); font-size: 12.5px; }
  .new { color: var(--ink-3); margin-top: 4px; }
  .new :global(.icon) { justify-self: center; }
  .rename { height: 32px; margin: 0 4px; padding: 0 6px 0 36px; font: 400 14px "Neuhade"; color: var(--ink); background: none; border: 0; border-bottom: 1px solid var(--accent-fill); outline: none; }
  .rename.sub { padding-left: 36px; font-size: 13.5px; }
  .rename::placeholder { color: var(--ink-4); }
  .dot { position: relative; justify-self: center; display: block; width: 10px; height: 10px; border-radius: 50%; background: var(--c); }

  .places { flex: none; display: flex; flex-direction: column; gap: 1px; padding: 0 10px 6px; border-top: 1px solid var(--rule); }
  .places h6 { margin-top: 8px; }
  .spacer { flex: 1 0 8px; }
  .foot { flex: none; display: grid; grid-template-columns: 1fr auto auto; gap: 2px; padding: 0 10px; }
  .rail :global(.item):focus-visible { outline: 2px solid var(--accent-fill); outline-offset: -2px; }

  /* Something is happening there: a soft ring breathes out of the dot. */
  .lively::after { content: ""; position: absolute; inset: -1px; border-radius: 50%; box-shadow: 0 0 0 0 var(--c); animation: breathe 2.4s var(--ease) infinite; }
  @keyframes breathe { 0% { box-shadow: 0 0 0 0 color-mix(in srgb, var(--c) 55%, transparent); } 70%, 100% { box-shadow: 0 0 0 7px transparent; } }

  /* Folded. */
  .mini-home { width: 40px; height: 40px; display: grid; place-items: center; border-radius: 50%; margin-bottom: 8px; position: relative; }
  .mini-home.here::after { content: ""; position: absolute; inset: -2px; border-radius: 50%; border: 1.5px solid var(--accent-fill); opacity: .55; }
  .dots { display: flex; flex-direction: column; align-items: center; gap: 2px; padding-bottom: 8px; margin-bottom: 8px; border-bottom: 1px solid var(--rule); width: 36px; }
  .dots:empty { display: none; }
  .dotbtn { width: 32px; height: 26px; display: grid; place-items: center; border-radius: 8px; color: var(--ink-3); }
  .dotbtn:hover, .dotbtn:focus-visible { background: var(--hover); color: var(--ink); outline: none; }
  .dotbtn[aria-current="page"] { background: var(--sunk); }
  .dotbtn[aria-current="page"] .dot { box-shadow: 0 0 0 2px var(--paper), 0 0 0 3.5px var(--c); }
  .icon { grid-template-columns: 20px; width: 40px; padding: 0 10px; }
  .rail:not(.wide) :global(.meter) { width: 44px; border-radius: 10px; }

  @media (max-width: 560px) {
    .slot, .slot.pinned { width: 52px; }
    .rail:not(.wide) { width: 52px; }
  }
  @media (prefers-reduced-motion: reduce) {
    .slot, .rail, .newchat { transition: none; }
    .lively::after { animation: none; box-shadow: 0 0 0 2px color-mix(in srgb, var(--c) 45%, transparent); }
  }
</style>
