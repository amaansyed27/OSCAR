<!--
  Where the conversation is: home's day, or a project and its chat. The project's name opens
  its chats and what can be done with it (new chat, rename, move, archive).
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import type { Chat } from "../lib/types";
  import Icon from "./Icon.svelte";
  import { talkWhen } from "./rail/readings";

  let { day }: { day: string } = $props();
  const project = $derived(app.projects.find((p) => p.id === app.project));
  const chat = $derived(app.chats.find((c) => c.id === app.chat));
  const title = (c: Chat | undefined) => c?.title || c?.first?.split("\n")[0] || "New chat";
  let open = $state(false);
  let renaming = $state<"project" | "chat" | null>(null);
  let moving = $state(false);
  let value = $state("");
  function rename(what: "project" | "chat") {
    renaming = what;
    value = what === "project" ? (project?.name ?? "") : (chat?.title ?? "");
    open = false;
  }
  async function done() {
    const v = value.trim();
    const what = renaming;
    renaming = null;
    if (what === "project" && project && v) await app.projectsDo("renameProject", { id: project.id, name: v });
    if (what === "chat" && chat) await app.projectsDo("renameChat", { id: chat.id, name: v });
  }
  function act(f: () => unknown) {
    open = moving = false;
    void f();
  }
  function away(e: MouseEvent) {
    if (open && !(e.target as HTMLElement).closest(".chatbar")) open = moving = false;
  }
</script>

<svelte:window onclick={away} onkeydown={(e) => e.key === "Escape" && (open = moving = false)} />
{#if project}
  <div class="chatbar">
    {#if renaming}
      <!-- svelte-ignore a11y_autofocus -->
      <input autofocus bind:value aria-label="New name" placeholder={renaming === "chat" ? "Name this chat" : "Name the project"} onkeydown={(e) => (e.key === "Enter" ? done() : e.key === "Escape" && (renaming = null))} onblur={done} />
    {:else}
      <button class="crumb" aria-expanded={open} onclick={() => ((open = !open), (moving = false))}>
        <i class="dot" style:background="var(--p{project.color})"></i>
        <span class="pname">{project.name}</span>
        <span class="sep">/</span>
        <span class="cname">{title(chat)}</span>
        <Icon name="down" size={14} />
      </button>
    {/if}
    {#if open}
      <div class="menu" role="menu">
        {#if moving}
          <h6>Move this chat to</h6>
          {#each app.projects.filter((p) => p.id !== project.id) as p (p.id)}
            <button role="menuitem" onclick={() => act(() => app.projectsDo("moveChat", { chat: app.chat, project: p.id }))}><i class="dot" style:background="var(--p{p.color})"></i>{p.name}</button>
          {:else}
            <p class="none">No other project yet.</p>
          {/each}
        {:else}
          <h6>Chats in {project.name}</h6>
          {#each app.chats as c (c.id)}
            <button role="menuitem" class:on={c.id === app.chat} onclick={() => act(() => app.openChat(c.id))}>
              <Icon name="chat" size={14} /><span class="t">{title(c)}</span><span class="r">{c.last ? talkWhen(c.last) : ""}</span>
            </button>
          {/each}
          <button role="menuitem" onclick={() => act(() => app.projectsDo("newChat", project.id))}><Icon name="plus" size={14} />New chat</button>
          <hr />
          <button role="menuitem" onclick={() => rename("chat")}>Rename this chat</button>
          <button role="menuitem" onclick={() => (moving = true)}>Move this chat…</button>
          <button role="menuitem" onclick={() => act(() => app.projectsDo("archiveChat", { id: app.chat }))}>Archive this chat</button>
          <hr />
          <button role="menuitem" onclick={() => rename("project")}>Rename {project.name}</button>
          <button role="menuitem" onclick={() => act(() => app.projectsDo("archiveProject", { id: project.id }))}>Archive {project.name}</button>
        {/if}
      </div>
    {/if}
  </div>
{:else}
  <span class="day">{day}</span>
{/if}

<style>
  .chatbar { position: relative; min-width: 0; }
  .crumb { display: flex; align-items: center; gap: 8px; height: 32px; padding: 0 10px; margin-left: -10px; border-radius: 9px; font-size: 13.5px; color: var(--ink-2); max-width: min(520px, 100%); }
  .crumb:hover, .crumb[aria-expanded="true"] { background: var(--hover); color: var(--ink); }
  .crumb:focus-visible { outline: 2px solid var(--accent-fill); }
  .pname { color: var(--ink); white-space: nowrap; }
  .sep { color: var(--ink-4); }
  .cname { color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .dot { flex: none; display: inline-block; width: 9px; height: 9px; border-radius: 50%; }
  input { height: 32px; width: 280px; font: 400 14px "Neuhade"; color: var(--ink); background: none; border: 0; border-bottom: 1px solid var(--accent-fill); outline: none; }
  .menu {
    position: absolute; top: 38px; left: -10px; z-index: 25; width: 300px; padding: 6px; border-radius: 14px;
    background: var(--raised); box-shadow: var(--shadow-pop); animation: drop var(--fast) var(--ease);
  }
  @keyframes drop { from { opacity: 0; transform: translateY(-4px); } }
  h6 { margin: 6px 10px 4px; font: 400 11px/14px "Neuhade"; letter-spacing: .06em; color: var(--ink-4); }
  .menu button { width: 100%; display: flex; align-items: center; gap: 10px; height: 34px; padding: 0 10px; border-radius: 9px; font-size: 13.5px; color: var(--ink-2); text-align: left; }
  .menu button:hover, .menu button:focus-visible { background: var(--hover); color: var(--ink); outline: none; }
  .menu button.on { color: var(--ink); background: var(--sunk); }
  .t { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .r { font-size: 12px; color: var(--ink-3); }
  hr { border: 0; border-top: 1px solid var(--rule); margin: 6px 4px; }
  .none { margin: 6px 10px; font-size: 13px; color: var(--ink-3); }
  .day { font-size: 13px; color: var(--ink-3); }
  @media (prefers-reduced-motion: reduce) { .menu { animation: none; } }
</style>
