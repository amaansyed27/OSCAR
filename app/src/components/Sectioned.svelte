<!--
  A page of sections: the list flush to the left (each with a live reading), the section beside it.
  Settings and Tools share it so their rows, buttons and fields read the same. Sections may be
  grouped and carry an icon; with `find`, a box at the top narrows the list as you type.
-->
<script lang="ts" generics="S extends string">
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  type Item = { id: S; label: string; reading: () => string; group?: string; icon?: IconName; words?: string };
  let { title, sections, current = $bindable(), find = false, home, add, bare = false, children }: {
    title: string; sections: Item[]; current: S; find?: boolean;
    /** The title opens this section, when given. */
    home?: S;
    /** A + beside the title, when given. */
    add?: () => void;
    /** No list column at all (nothing to list yet). */
    bare?: boolean;
    children: Snippet;
  } = $props();
  let pane = $state<HTMLElement>();
  let query = $state("");
  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return q ? sections.filter((s) => `${s.label} ${s.words ?? ""} ${s.group ?? ""}`.toLowerCase().includes(q)) : sections;
  });
  const groups = $derived.by(() => {
    const out: { name: string; items: Item[] }[] = [];
    for (const s of shown) {
      const name = s.group ?? "";
      const last = out.at(-1);
      if (last && last.name === name) last.items.push(s);
      else out.push({ name, items: [s] });
    }
    return out;
  });
  function pick(e: KeyboardEvent) {
    if (e.key === "Enter" && shown[0]) (current = shown[0].id), (query = "");
    if (e.key === "Escape") query = "";
  }
  // A new section starts at its top, not where the last one was scrolled to.
  $effect(() => {
    void current;
    if (pane) pane.scrollTop = 0;
  });
</script>

<main class="sectioned" class:bare>
  {#if !bare}
  <nav class="sections" aria-label="{title} sections">
    <div class="head">
      {#if home !== undefined}<h1><button class="home" aria-current={current === home ? "page" : undefined} onclick={() => (current = home)}>{title}</button></h1>{:else}<h1>{title}</h1>{/if}
      {#if add}<button class="add" onclick={add} aria-label="New" title="New"><Icon name="plus" size={16} /></button>{/if}
    </div>
    {#if find}
      <label class="find"><Icon name="search" size={15} /><input bind:value={query} onkeydown={pick} placeholder="Search settings" aria-label="Search settings" /></label>
    {/if}
    {#each groups as g (g.name)}
      {#if g.name}<h2 class="gname">{g.name}</h2>{/if}
      {#each g.items as s (s.id)}
        <button class:iconed={!!s.icon} aria-current={current === s.id ? "page" : undefined} onclick={() => ((current = s.id), (query = ""))}>
          {#if s.icon}<span class="ic"><Icon name={s.icon} size={16} /></span>{/if}
          <span class="lb">{s.label}</span><small>{s.reading()}</small>
        </button>
      {/each}
    {/each}
    {#if find && !shown.length}<p class="none">Nothing called “{query}”.</p>{/if}
  </nav>
  {/if}
  <div class="pane scroll" bind:this={pane}>
    {#key current}
      <div class="inner">{@render children()}</div>
    {/key}
  </div>
</main>

<style>
  .sectioned { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-columns: 250px 1fr; }
  .sections { border-right: 1px solid var(--rule); padding: 14px 10px; display: flex; flex-direction: column; gap: 2px; }
  .sectioned.bare { grid-template-columns: 1fr; }
  .head { display: flex; align-items: center; justify-content: space-between; margin: 4px 4px 12px 10px; }
  h1 { margin: 0; font-weight: 400; font-size: 19px; height: 30px; display: flex; align-items: center; }
  .sections .home { all: unset; cursor: pointer; }
  .sections .home:hover, .sections .home[aria-current="page"] { color: var(--ink); background: none; }
  .sections .add { display: grid; place-items: center; width: 28px; height: 28px; padding: 0; border-radius: 8px; color: var(--ink-3); transition: background var(--fast) var(--ease), color var(--fast) var(--ease); }
  .sections .add:hover { background: var(--hover); color: var(--ink); }
  .sections button { display: grid; gap: 0; padding: 8px 10px; border-radius: 9px; text-align: left; color: var(--ink-2); font-size: 14px; }
  .sections small { font-size: 12px; color: var(--ink-3); }
  .sections button:hover { background: var(--hover); color: var(--ink); }
  .sections { overflow-y: auto; scrollbar-width: none; }
  .find { display: flex; align-items: center; gap: 8px; height: 32px; margin: 0 2px 10px; padding: 0 10px; border-radius: 9px; background: var(--sunk); color: var(--ink-3); flex: none; }
  .find:focus-within { box-shadow: 0 0 0 1px var(--rule-2); }
  .find input { flex: 1; min-width: 0; border: 0; outline: none; background: none; font-size: 13.5px; }
  .gname { margin: 14px 10px 4px; font-weight: 400; font-size: 11px; letter-spacing: .08em; text-transform: uppercase; color: var(--ink-4); }
  .find + .gname { margin-top: 4px; }
  /* An iconed row: icon, name, and its live reading pushed to the right. */
  .sections button.iconed { grid-template-columns: 18px 1fr auto; align-items: center; gap: 11px; padding: 7px 10px; flex: none; }
  .sections button.iconed small { justify-self: end; max-width: 96px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .ic { display: grid; place-items: center; color: var(--ink-3); transition: transform var(--mid) var(--spring), color var(--fast) var(--ease); }
  .sections button:hover .ic { transform: scale(1.14) rotate(-8deg); color: var(--ink); }
  .sections [aria-current="page"] .ic { color: var(--accent); }
  .lb { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .none { margin: 6px 10px; font-size: 13px; color: var(--ink-3); }
  @media (prefers-reduced-motion: reduce) { .ic { transition: none; } .sections button:hover .ic { transform: none; } }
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
  .inner :global(.fold) { display: inline-flex; align-items: center; gap: 6px; color: var(--ink-3); font-size: 13px; padding: 6px 0; }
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
    .sections small, .gname, .find, .ic { display: none; }
    .sections button.iconed { display: block; }
    .inner { padding: 24px 20px 48px; }
  }
  @media (max-width: 560px) { .sections { padding-left: 52px; } }
</style>
