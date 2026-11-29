<!--
  A page of sections: the list flush to the left (each with a live reading), the section beside it.
  Settings and Tools share it so their rows, buttons and fields read the same.
-->
<script lang="ts" generics="S extends string">
  import type { Snippet } from "svelte";

  let { title, sections, current = $bindable(), children }: { title: string; sections: { id: S; label: string; reading: () => string }[]; current: S; children: Snippet } = $props();
  let pane = $state<HTMLElement>();
  // A new section starts at its top, not where the last one was scrolled to.
  $effect(() => {
    void current;
    if (pane) pane.scrollTop = 0;
  });
</script>

<main class="sectioned">
  <nav class="sections" aria-label="{title} sections">
    <h1>{title}</h1>
    {#each sections as s (s.id)}
      <button aria-current={current === s.id ? "page" : undefined} onclick={() => (current = s.id)}>
        <span>{s.label}</span><small>{s.reading()}</small>
      </button>
    {/each}
  </nav>
  <div class="pane scroll" bind:this={pane}>
    {#key current}
      <div class="inner">{@render children()}</div>
    {/key}
  </div>
</main>

<style>
  .sectioned { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-columns: 250px 1fr; }
  .sections { border-right: 1px solid var(--rule); padding: 14px 10px; display: flex; flex-direction: column; gap: 2px; }
  h1 { margin: 6px 10px 14px; font-weight: 400; font-size: 15px; height: 26px; display: flex; align-items: center; }
  .sections button { display: grid; gap: 0; padding: 8px 10px; border-radius: 9px; text-align: left; color: var(--ink-2); font-size: 14px; }
  .sections small { font-size: 12px; color: var(--ink-3); }
  .sections button:hover { background: var(--hover); color: var(--ink); }
  .sections [aria-current="page"] { background: var(--sunk); color: var(--ink); }
  .pane { min-width: 0; }
  .inner { padding: 36px 48px 64px; animation: rise var(--mid) var(--ease); }
  .inner :global(h2) { margin: 0 0 4px; font-weight: 300; font-size: 26px; }
  .inner :global(.lede) { margin: 0 0 28px; color: var(--ink-2); max-width: 620px; }
  .inner :global(.group) { max-width: 980px; margin: 0 0 34px; }
  .inner :global(.group > h3 .act) { float: right; font-size: 12px; color: var(--ink-3); letter-spacing: 0; }
  .inner :global(.group > h3 .act:hover) { color: var(--ink); }
  /* One big thing per page: its live state, a few words, its one action. */
  .inner :global(.hero) { max-width: 980px; display: flex; align-items: center; gap: 28px; padding: 22px 24px; margin: 0 0 34px; border-radius: 16px; background: var(--sunk); }
  .inner :global(.hero .big) { font-size: 34px; font-weight: 300; line-height: 1.1; font-variant-numeric: tabular-nums; }
  .inner :global(.hero .big small), .inner :global(.hero .big em) { margin-left: 6px; font-size: 15px; font-style: normal; color: var(--ink-3); }
  .inner :global(.hero .say) { flex: 1; min-width: 0; color: var(--ink-2); }
  .inner :global(.hero .say b) { display: block; font-weight: 400; color: var(--ink); font-size: 15.5px; }
  /* Pick one of a few: the only chooser on every page. */
  .inner :global(.seg) { display: inline-flex; padding: 3px; gap: 2px; border-radius: 10px; background: var(--sunk); flex-shrink: 0; }
  .inner :global(.hero .seg), .inner :global(.sunk .seg) { background: var(--paper); }
  .inner :global(.seg button) { height: 28px; padding: 0 11px; border-radius: 8px; font-size: 13px; color: var(--ink-2); white-space: nowrap; }
  .inner :global(.seg button:hover) { color: var(--ink); }
  .inner :global(.seg button[aria-pressed="true"]) { background: var(--raised); color: var(--ink); box-shadow: var(--lift, 0 1px 2px rgb(0 0 0 / .12)); }
  .inner :global(.unit) { display: inline-flex; align-items: center; gap: 6px; color: var(--ink-3); font-size: 13px; }
  .inner :global(.unit .field) { width: 112px; font-size: 13.5px; text-align: right; font-variant-numeric: tabular-nums; }
  .inner :global(.fold) { color: var(--ink-3); font-size: 13px; padding: 6px 0; }
  .inner :global(.fold:hover) { color: var(--ink); }
  .inner :global(.group > h3) { margin: 0 0 10px; font-weight: 400; font-size: 12px; letter-spacing: .03em; color: var(--ink-3); }
  .inner :global(.line) { display: flex; align-items: center; gap: 16px; padding: 14px 0; border-top: 1px solid var(--rule); }
  .inner :global(.line:last-child) { border-bottom: 1px solid var(--rule); }
  .inner :global(.line .what) { flex: 1; min-width: 0; }
  .inner :global(.line .what b) { display: block; font-weight: 400; }
  .inner :global(.line .what span) { display: block; font-size: 13px; color: var(--ink-3); }
  .inner :global(.btn) { display: inline-flex; align-items: center; gap: 6px; height: 34px; padding: 0 13px; border-radius: 9px; font-size: 13.5px; border: 1px solid var(--rule-2); color: var(--ink-2); white-space: nowrap; }
  .inner :global(.btn:hover) { background: var(--hover); color: var(--ink); }
  .inner :global(.btn.primary) { background: var(--ink); color: var(--paper); border-color: transparent; }
  .inner :global(.btn.danger) { background: var(--accent-fill); color: #fff; border-color: transparent; }
  .inner :global(.btn:disabled) { opacity: .5; cursor: default; }
  .inner :global(.field) { width: 100%; padding: 9px 12px; border: 1px solid var(--rule-2); border-radius: 10px; background: var(--raised); font-size: 14.5px; outline: none; }
  .inner :global(.field:focus) { border-color: var(--accent-fill); }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
  @media (max-width: 860px) {
    .sectioned { grid-template-columns: 1fr; grid-template-rows: auto 1fr; }
    .sections { flex-direction: row; overflow-x: auto; border-right: 0; border-bottom: 1px solid var(--rule); padding: 8px 10px; }
    h1 { display: none; }
    .sections button { white-space: nowrap; }
    .sections small { display: none; }
    .inner { padding: 24px 20px 48px; }
  }
  @media (max-width: 560px) { .sections { padding-left: 52px; } }
</style>
