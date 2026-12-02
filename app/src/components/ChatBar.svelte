<!--
  Where the conversation is: home's day, or a project › chat. It only says where you are;
  finding chats is the sidebar's job. The ⋯ holds rename, move and archive, as a right-click
  on the sidebar row does.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import RowMenu, { type MenuRow } from "./rail/RowMenu.svelte";
  import { chatTitle, chatMenu, projectMenu, tint } from "./rail/readings";

  let { day }: { day: string } = $props();
  const project = $derived(app.projects.find((p) => p.id === app.project));
  const chat = $derived((app.chatsOf[app.project ?? 0] ?? app.chats).find((c) => c.id === app.chat) ?? app.chats.find((c) => c.id === app.chat));
  let renaming = $state<"project" | "chat" | null>(null);
  let value = $state("");
  let menu = $state<{ x: number; y: number; rows: MenuRow[] } | null>(null);
  function rename(what: "project" | "chat") {
    renaming = what;
    value = what === "project" ? (project?.name ?? "") : (chat?.title ?? "");
  }
  async function done() {
    const v = value.trim();
    const what = renaming;
    renaming = null;
    if (what === "project" && project && v) await app.projectsDo("renameProject", { id: project.id, name: v });
    if (what === "chat" && chat) await app.projectsDo("renameChat", { id: chat.id, name: v });
  }
  function more(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const rows: MenuRow[] = chat ? chatMenu(chat, () => rename("chat")) : [];
    if (project) rows.push(...projectMenu(project, () => rename("project")).map((r, i) => (i === 0 ? { ...r, rule: rows.length > 0 } : r)));
    menu = { x: r.left, y: r.bottom + 6, rows };
  }
</script>

{#if app.chat !== 0}
  <div class="chatbar">
    {#if renaming}
      <!-- svelte-ignore a11y_autofocus -->
      <input autofocus bind:value aria-label="New name" placeholder={renaming === "chat" ? "Name this chat" : "Name the project"} onkeydown={(e) => (e.key === "Enter" ? done() : e.key === "Escape" && (renaming = null))} onblur={done} />
    {:else}
      <p class="crumb" aria-label="You are in">
        {#if project}
          <i class="dot" style:background={tint(project)}></i>
          <span class="pname">{project.name}</span>
          <Icon name="right" size={13} />
        {/if}
        <span class="cname">{chatTitle(chat)}</span>
      </p>
      <button class="more" aria-label="Chat actions" title="Rename, move or archive" aria-haspopup="menu" aria-expanded={!!menu} onclick={more}><Icon name="more" size={16} /></button>
    {/if}
  </div>
  {#if menu}<RowMenu x={menu.x} y={menu.y} rows={menu.rows} close={() => (menu = null)} label="Chat actions" />{/if}
{:else}
  <span class="day">{day}</span>
{/if}

<style>
  .chatbar { display: flex; align-items: center; gap: 4px; min-width: 0; }
  .crumb { display: flex; align-items: center; gap: 8px; margin: 0; min-width: 0; font-size: 13.5px; color: var(--ink-3); }
  .crumb :global(.icon) { flex: none; color: var(--ink-4); }
  .pname { color: var(--ink-2); white-space: nowrap; }
  .cname { color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .dot { flex: none; display: inline-block; width: 9px; height: 9px; border-radius: 50%; }
  .more { flex: none; width: 28px; height: 28px; display: grid; place-items: center; border-radius: 8px; color: var(--ink-3); }
  .more:hover, .more[aria-expanded="true"] { background: var(--hover); color: var(--ink); }
  .more:focus-visible { outline: 2px solid var(--accent-fill); }
  input { height: 32px; width: 280px; font: 400 14px "Neuhade"; color: var(--ink); background: none; border: 0; border-bottom: 1px solid var(--accent-fill); outline: none; }
  .day { font-size: 13px; color: var(--ink-3); }
</style>
