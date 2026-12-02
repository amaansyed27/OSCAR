<!--
  The sidebar: Orb home. The Orb is the main chat; each project is a moon on a ring around
  it, in its own colour, pulsing gently while something happens there. Under the Orb, where
  you are, then the named projects (the current one, then the most recent), then the other
  places as quiet rows. Folded (unpinned, or a narrow window) it keeps the Orb, the project
  dots and the icons; names come back on hover or when pinned.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import Orb from "./Orb.svelte";
  import Meter from "./rail/Meter.svelte";
  import QuickSwitch from "./rail/QuickSwitch.svelte";
  import { groups, goHome, atHome, inProject, homeReading, projectReading, lively, tint } from "./rail/readings";

  const LIST = 5, RINGED = 8;
  const W = 256, CX = 128, CY = 92, R = 76;
  // Moons sit evenly over the top of the ring, most recent at the left, the + moon last;
  // the bottom stays clear for the words. Never closer than a moon and a gap.
  // The most recent eight; the open project always keeps its place.
  const ringed = $derived.by(() => {
    const top = app.projects.slice(0, RINGED);
    const cur = app.projects.find((p) => p.id === app.project);
    if (cur && !top.includes(cur)) top[top.length - 1] = cur;
    return top;
  });
  const moons = $derived(
    [...ringed.map((p) => ({ p, add: false })), { p: null, add: true }].map((m, i, all) => {
      const step = Math.min(44, 210 / Math.max(1, all.length - 1));
      const a = ((-90 + (i - (all.length - 1) / 2) * step) * Math.PI) / 180;
      return { ...m, x: CX + R * Math.cos(a), y: CY + R * Math.sin(a) };
    }),
  );
  // The named list: the current project first, then the most recent, at most five.
  const listed = $derived.by(() => {
    const cur = app.projects.find((p) => p.id === app.project);
    return (cur ? [cur, ...app.projects.filter((p) => p !== cur)] : app.projects).slice(0, LIST);
  });
  const more = $derived(app.projects.length > 0 || app.archivedProjects > 0);
  // Two letters, so "Thesis" and "Trip to Goa" never look alike.
  const initials = (n: string) => {
    const w = n.split(/\s+/).filter((x) => x && !/^(to|of|the|and|a)$/i.test(x));
    return w.length > 1 ? (w[0]![0]! + w[1]![0]!).toUpperCase() : n.slice(0, 1).toUpperCase() + n.slice(1, 2).toLowerCase();
  };

  let hovered = $state(false);
  let width = $state(innerWidth);
  const narrow = $derived(width < 560);
  const wide = $derived((app.railPinned && !narrow) || hovered);
  let pointed = $state<number | null>(null);
  const shown = $derived(app.projects.find((p) => p.id === (pointed ?? (app.page === "conversation" ? app.project : null))));

  // Naming a new project happens where the reading was, under the Orb.
  let naming = $state(false);
  let name = $state("");
  let nameBox = $state<HTMLInputElement>();
  function startNaming() {
    hovered = true;
    naming = true;
    name = "";
    queueMicrotask(() => nameBox?.focus());
  }
  async function create() {
    const n = name.trim();
    naming = false;
    if (n) await app.projectsDo("createProject", n);
  }
  let switching = $state(false);
  function keys(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      switching = !switching;
    }
  }
  // Arrow keys walk the project rows; Enter opens one (a button does that itself).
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
</script>

<svelte:window onkeydown={keys} bind:innerWidth={width} />
<div class="slot" class:pinned={app.railPinned && !narrow}>
  <nav class="rail" class:wide class:floating={wide && !(app.railPinned && !narrow)} aria-label="Main" onmouseenter={() => (hovered = true)} onmouseleave={() => !naming && (hovered = false)}>
    {#if wide}
      <div class="sky" style:width="{W}px">
        <svg class="ring" width={W} height="176" aria-hidden="true"><circle cx={CX} cy={CY} r={R} /></svg>
        <button class="home" data-place="Home" class:here={atHome()} style:left="{CX - 38}px" style:top="{CY - 38}px" onclick={goHome} aria-label="OSCAR, the main chat" title="Home: the main chat">
          <Orb state={app.orb} size={76} />
        </button>
        {#each moons as m, i (m.p?.id ?? "add")}
          {#if m.p}
            {@const p = m.p}
            <button
              class="moon"
              class:here={inProject(p.id)}
              class:lively={lively(p)}
              style:left="{m.x - 14}px"
              style:top="{m.y - 14}px"
              style:--c={tint(p)}
              style:--i={i}
              onclick={() => app.openProject(p.id)}
              onpointerenter={() => (pointed = p.id)}
              onpointerleave={() => (pointed = null)}
              tabindex="-1"
              aria-hidden="true">{initials(p.name)}</button>
          {:else}
            <button class="moon add" style:left="{m.x - 14}px" style:top="{m.y - 14}px" title="New project" aria-label="New project" onclick={startNaming}><Icon name="plus" size={14} /></button>
          {/if}
        {/each}
      </div>
      <div class="where" aria-live="polite">
        {#if naming}
          <input class="naming" bind:this={nameBox} bind:value={name} placeholder="Name the project" aria-label="New project name" onkeydown={(e) => (e.key === "Enter" ? create() : e.key === "Escape" && (naming = false))} onblur={() => (naming = false)} />
          <span>a focus, same memory</span>
        {:else if shown}
          <b class="name">{shown.name}</b>
          <span>{shown.chats} {shown.chats === 1 ? "chat" : "chats"} · same memory</span>
        {:else}
          <b class="wordmark">OSCAR</b>
          <span>{homeReading()}</span>
        {/if}
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div class="projects" role="group" aria-label="Projects" onkeydown={walk}>
        {#each listed as p (p.id)}
          <button class="item proj" data-walk aria-current={inProject(p.id) ? "page" : undefined} onclick={() => ((hovered = false), app.openProject(p.id))} onpointerenter={() => (pointed = p.id)} onpointerleave={() => (pointed = null)} onfocus={() => (pointed = p.id)} onblur={() => (pointed = null)}>
            <i class="dot" class:lively={lively(p)} style:--c={tint(p)}></i>
            <span class="label">{p.name}</span>
            <span class="reading" class:live={lively(p)}>{projectReading(p)}</span>
          </button>
        {:else}
          <button class="item invite" data-walk onclick={startNaming}><Icon name="plus" size={16} /><span class="label">Start a project</span></button>
        {/each}
        {#if more}
          <button class="item all" data-walk onclick={() => (switching = true)}><span></span><span class="label">All projects</span><kbd class="reading">Ctrl K</kbd></button>
        {/if}
      </div>
      <div class="places">
        {#each groups as g (g.name)}
          <div class="group" aria-label={g.name} role="group">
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
          </div>
        {/each}
      </div>
      <span class="spacer"></span>
      <div class="foot">
        <Meter left={268} />
        <button class="item icon" data-place="Settings" aria-current={app.page === "settings" ? "page" : undefined} onclick={() => place("settings")} title="Settings" aria-label="Settings"><Icon name="settings" /></button>
        {#if !narrow}<button class="item icon" onclick={() => app.togglePin()} aria-pressed={app.railPinned} title={app.railPinned ? "Let the sidebar fold" : "Keep the sidebar open"} aria-label={app.railPinned ? "Let the sidebar fold" : "Keep the sidebar open"}><Icon name="pin" size={16} /></button>{/if}
      </div>
    {:else}
      <!-- Folded: the Orb, the project dots, the places as icons. -->
      <button class="mini-home" data-place="Home" class:here={atHome()} onclick={goHome} aria-label="OSCAR, the main chat" title="Home"><Orb state={app.orb} size={34} /></button>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div class="dots" role="group" aria-label="Projects" onkeydown={walk}>
        {#each ringed as p (p.id)}
          <button class="dotbtn" data-walk aria-current={inProject(p.id) ? "page" : undefined} onclick={() => app.openProject(p.id)} title={p.name} aria-label={p.name}>
            <i class="dot" class:lively={lively(p)} style:--c={tint(p)}></i>
          </button>
        {/each}
        <button class="dotbtn add" data-walk onclick={startNaming} title="New project" aria-label="New project"><Icon name="plus" size={14} /></button>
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

<style>
  .slot { position: relative; z-index: 20; width: 60px; flex: none; height: 100vh; transition: width var(--mid) var(--ease); }
  .slot.pinned { width: 256px; }
  .rail {
    position: absolute; top: 0; left: 0; height: 100vh; width: 60px; display: flex; flex-direction: column; align-items: center; gap: 2px;
    padding: 12px 0; border-right: 1px solid var(--rule); background: var(--paper); overflow: hidden;
    transition: width var(--mid) var(--ease), box-shadow var(--mid) var(--ease);
  }
  .rail.wide { width: 256px; align-items: stretch; padding: 6px 0 12px; }
  .rail.floating { box-shadow: var(--shadow-pop); }

  /* Wide: the sky. */
  .sky { position: relative; height: 176px; flex: none; }
  .ring { position: absolute; inset: 0; }
  .ring circle { fill: none; stroke: var(--rule-2); stroke-width: 1; stroke-dasharray: 2 5; }
  .home { position: absolute; width: 76px; height: 76px; border-radius: 50%; transition: transform var(--mid) var(--ease); }
  .home:hover { transform: scale(1.04); }
  .home:focus-visible, .mini-home:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 4px; }
  .home.here::after { content: ""; position: absolute; inset: -7px; border-radius: 50%; border: 1.5px solid var(--accent-fill); opacity: .55; }
  .moon {
    position: absolute; width: 28px; height: 28px; border-radius: 50%; display: grid; place-items: center;
    background: color-mix(in srgb, var(--c) 22%, var(--raised)); color: var(--ink); font: 400 11px/1 "Neuhade"; letter-spacing: .02em;
    box-shadow: inset 0 0 0 1.5px var(--c), var(--shadow); transition: transform var(--mid) var(--ease);
  }
  .moon:hover { transform: scale(1.18); }
  .moon.here { background: var(--c); color: var(--paper); }
  .moon.add { background: var(--paper); color: var(--ink-3); box-shadow: inset 0 0 0 1px var(--rule-2); }
  .moon.add:hover, .moon.add:focus-visible { color: var(--ink); box-shadow: inset 0 0 0 1px var(--ink-3); }
  /* Something is happening there: a soft ring breathes out of the moon. */
  .lively::after { content: ""; position: absolute; inset: -1px; border-radius: 50%; box-shadow: 0 0 0 0 var(--c); animation: breathe 2.4s var(--ease) infinite; }
  @keyframes breathe { 0% { box-shadow: 0 0 0 0 color-mix(in srgb, var(--c) 55%, transparent); } 70%, 100% { box-shadow: 0 0 0 7px transparent; } }

  .where { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 0 16px 10px; text-align: center; min-height: 48px; }
  .where b { font-weight: 400; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .wordmark { font-family: "Azonix"; letter-spacing: .18em; font-size: 14px; }
  .name { font-size: 16px; }
  .where span { font-size: 12.5px; color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .naming { width: 100%; height: 26px; text-align: center; font: 400 16px "Neuhade"; color: var(--ink); background: none; border: 0; border-bottom: 1px solid var(--accent-fill); outline: none; }
  .naming::placeholder { color: var(--ink-4); }

  .projects { flex: none; display: flex; flex-direction: column; gap: 1px; padding: 6px 10px 8px; border-top: 1px solid var(--rule); }
  .proj, .all, .invite { grid-template-columns: 20px minmax(0, 1fr) auto; }
  .proj .label { overflow: hidden; text-overflow: ellipsis; }
  .proj .reading.live { color: var(--accent); }
  .invite { color: var(--ink-3); }
  .invite :global(.icon) { justify-self: center; }
  .all { color: var(--ink-3); }
  kbd.reading { font: 10.5px "DM Mono", monospace; }
  .dot { position: relative; justify-self: center; display: block; width: 10px; height: 10px; border-radius: 50%; background: var(--c); }
  .rail.wide :global(.item) { height: 34px; }
  .places { display: flex; flex-direction: column; gap: 6px; padding: 8px 10px 0; mask-image: linear-gradient(#000 calc(100% - 14px), transparent); border-top: 1px solid var(--rule); min-height: 0; overflow-y: auto; scrollbar-width: none; }
  .group { display: flex; flex-direction: column; gap: 1px; }
  .spacer { flex: 1 0 8px; }
  .foot { display: grid; grid-template-columns: 1fr auto auto; gap: 2px; padding: 0 10px; }
  .rail :global(.item):focus-visible { outline: 2px solid var(--accent-fill); outline-offset: -2px; }

  /* Folded. */
  .mini-home { width: 40px; height: 40px; display: grid; place-items: center; border-radius: 50%; margin-bottom: 8px; position: relative; }
  .mini-home.here::after { content: ""; position: absolute; inset: -2px; border-radius: 50%; border: 1.5px solid var(--accent-fill); opacity: .55; }
  .dots { display: flex; flex-direction: column; align-items: center; gap: 2px; padding-bottom: 8px; margin-bottom: 8px; border-bottom: 1px solid var(--rule); width: 36px; }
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
    .home, .moon, .slot, .rail { transition: none; }
    .home:hover, .moon:hover { transform: none; }
    .lively::after { animation: none; box-shadow: 0 0 0 2px color-mix(in srgb, var(--c) 45%, transparent); }
  }
</style>
