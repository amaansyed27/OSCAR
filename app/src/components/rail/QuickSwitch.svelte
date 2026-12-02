<!--
  Ctrl+K: go anywhere by typing. Home, every project (archived ones come back when picked),
  and the other places. Arrow keys and Enter; Escape closes.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { app, type Page } from "../../lib/state.svelte";
  import type { Project } from "../../lib/types";
  import Icon, { type IconName } from "../Icon.svelte";
  import { groups, projectReading, tint, chatTitle } from "./readings";

  let { close }: { close: () => void } = $props();
  let query = $state("");
  let at = $state(0);
  let box = $state<HTMLInputElement>();
  let archived = $state<Project[]>([]);
  onMount(() => {
    box?.focus();
    if (app.archivedProjects) void app.call("archivedProjects", null).then((a) => (archived = a));
  });

  type Row = { key: string; label: string; reading: string; icon?: IconName; color?: string; run: () => void };
  const rows = $derived.by((): Row[] => {
    const all: Row[] = [
      { key: "home", label: "Home", reading: "the main chat", icon: "chat", run: () => app.openChat(0) },
      ...app.projects.map((p) => ({ key: `p${p.id}`, label: p.name, reading: projectReading(p), color: tint(p), run: () => app.openProject(p.id) })),
      ...Object.entries(app.chatsOf).flatMap(([pid, list]) => {
        const p = app.projects.find((x) => x.id === Number(pid));
        return list.map((c) => ({ key: `c${c.id}`, label: chatTitle(c), reading: p ? `chat in ${p.name}` : "chat", icon: "chat" as IconName, run: () => app.openChat(c.id) }));
      }),
      ...groups.flatMap((g) => g.places.filter((p) => p.page).map((p) => ({ key: p.label, label: p.label, reading: p.reading(), icon: p.icon, run: () => (app.page = p.page as Page) }))),
      { key: "settings", label: "Settings", reading: "", icon: "settings" as IconName, run: () => (app.page = "settings") },
      ...archived.map((p) => ({ key: `a${p.id}`, label: p.name, reading: "archived · bring back", color: tint(p), run: () => void app.projectsDo("archiveProject", { id: p.id, archived: false }).then(() => app.openProject(p.id)) })),
    ];
    const q = query.trim().toLowerCase();
    return q ? all.filter((r) => r.label.toLowerCase().includes(q)) : all;
  });
  $effect(() => {
    void query;
    at = 0;
  });
  function pick(r: Row | undefined) {
    if (!r) return;
    close();
    r.run();
  }
  function keys(e: KeyboardEvent) {
    if (e.key === "Escape") close();
    else if (e.key === "ArrowDown") at = (at + 1) % Math.max(1, rows.length);
    else if (e.key === "ArrowUp") at = (at - 1 + rows.length) % Math.max(1, rows.length);
    else if (e.key === "Enter") pick(rows[at]);
    else return;
    e.preventDefault();
  }
</script>

<div class="veil" role="presentation" onclick={close}></div>
<div class="switch" role="dialog" aria-label="Go to">
  <label class="q"><Icon name="search" size={16} /><input bind:this={box} bind:value={query} onkeydown={keys} placeholder="Go to a chat, project or place" aria-label="Go to" /></label>
  <ul role="listbox" aria-label="Places">
    {#each rows as r, i (r.key)}
      <li role="option" aria-selected={i === at}>
        <button class:on={i === at} onclick={() => pick(r)} onpointermove={() => (at = i)}>
          {#if r.color}<i class="dot" style:background={r.color}></i>{:else if r.icon}<Icon name={r.icon} size={16} />{/if}
          <span>{r.label}</span>
          <span class="reading">{r.reading}</span>
        </button>
      </li>
    {:else}
      <li class="none">Nothing called that.</li>
    {/each}
  </ul>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 40; background: color-mix(in srgb, var(--ink) 12%, transparent); }
  .switch {
    position: fixed; z-index: 41; top: 14vh; left: 50%; width: min(480px, calc(100vw - 32px)); transform: translateX(-50%);
    border-radius: 16px; background: var(--raised); box-shadow: var(--shadow-pop); overflow: hidden; animation: rise var(--mid) var(--ease);
  }
  @keyframes rise { from { opacity: 0; transform: translate(-50%, 6px); } }
  .q { display: flex; align-items: center; gap: 10px; padding: 0 16px; height: 50px; border-bottom: 1px solid var(--rule); color: var(--ink-3); }
  .q input { flex: 1; height: 100%; border: 0; outline: none; background: none; font: 400 15px "Neuhade"; color: var(--ink); }
  ul { list-style: none; margin: 0; padding: 6px; max-height: 50vh; overflow: auto; }
  li button { width: 100%; display: grid; grid-template-columns: 20px 1fr auto; align-items: center; gap: 12px; height: 38px; padding: 0 10px; border-radius: 10px; color: var(--ink-2); text-align: left; }
  li button.on { background: var(--hover); color: var(--ink); }
  li button :global(.icon) { justify-self: center; }
  .dot { justify-self: center; width: 10px; height: 10px; border-radius: 50%; }
  .reading { font-size: 12px; color: var(--ink-3); }
  .none { padding: 12px 10px; color: var(--ink-3); font-size: 13px; }
  @media (prefers-reduced-motion: reduce) { .switch { animation: none; } }
</style>
