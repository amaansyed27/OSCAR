<!--
  A small menu for a chat or a project: from a right-click in the sidebar or the ⋯ in the
  header. Rows are plain actions; "Move to" opens the projects in place. Escape or a click
  elsewhere closes it.
-->
<script lang="ts" module>
  export interface MenuRow {
    label: string;
    run?: () => unknown;
    /** A list that opens in place (Move to …). */
    sub?: { label: string; color?: string; run: () => unknown }[];
    rule?: boolean;
  }
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "../Icon.svelte";

  let { x, y, rows, close, label = "Actions" }: { x: number; y: number; rows: MenuRow[]; close: () => void; label?: string } = $props();
  let open = $state<MenuRow | null>(null);
  let menu = $state<HTMLElement>();
  // Keep the menu inside the window.
  let at = $state({ x: 0, y: 0 });
  onMount(() => {
    const r = menu!.getBoundingClientRect();
    at = { x: Math.min(x, innerWidth - r.width - 8), y: Math.min(y, innerHeight - r.height - 8) };
    menu?.querySelector<HTMLElement>("button")?.focus();
  });
  function run(f?: () => unknown) {
    close();
    void f?.();
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && close()} />
<div class="veil" role="presentation" onclick={close} oncontextmenu={(e) => (e.preventDefault(), close())}></div>
<div class="menu" bind:this={menu} role="menu" aria-label={label} style:left="{at.x || x}px" style:top="{at.y || y}px">
  {#if open?.sub}
    <button role="menuitem" class="back" onclick={() => (open = null)}><Icon name="left" size={14} />{open.label}</button>
    {#each open.sub as s (s.label)}
      <button role="menuitem" onclick={() => run(s.run)}>{#if s.color}<i class="dot" style:background={s.color}></i>{/if}{s.label}</button>
    {:else}
      <p class="none">No other project yet.</p>
    {/each}
  {:else}
    {#each rows as r (r.label)}
      {#if r.rule}<hr />{/if}
      <button role="menuitem" onclick={() => (r.sub ? (open = r) : run(r.run))}>{r.label}{#if r.sub}<Icon name="right" size={14} />{/if}</button>
    {/each}
  {/if}
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 60; }
  .menu { position: fixed; z-index: 61; width: 230px; padding: 6px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); animation: rise var(--fast) var(--ease); }
  @keyframes rise { from { opacity: 0; transform: translateY(-3px); } }
  button { width: 100%; display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px; border-radius: 8px; font-size: 13.5px; color: var(--ink-2); text-align: left; }
  button :global(.icon:last-child) { margin-left: auto; color: var(--ink-4); }
  button:hover, button:focus-visible { background: var(--hover); color: var(--ink); outline: none; }
  .back { color: var(--ink-3); }
  .back :global(.icon) { margin-left: 0 !important; }
  .dot { width: 9px; height: 9px; border-radius: 50%; flex: none; }
  hr { border: 0; border-top: 1px solid var(--rule); margin: 5px 4px; }
  .none { margin: 6px 10px; font-size: 13px; color: var(--ink-3); }
  @media (prefers-reduced-motion: reduce) { .menu { animation: none; } }
</style>
