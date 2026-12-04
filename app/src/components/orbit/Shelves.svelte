<!--
  Direction A, "Shelves": one list flush left (Connected, Shelf, Library), the picked thing beside it.
  Reach and Tricks are two halves of one switch at the top, the same one the map has.
-->
<script lang="ts">
  import Detail from "./Detail.svelte";
  import AddOwn from "./AddOwn.svelte";
  import Tricks from "./Tricks.svelte";
  import Mark from "./Mark.svelte";
  import ViewSwitch from "./ViewSwitch.svelte";
  import { orbit, reading, tone, type Place } from "./data.svelte";

  let picked = $state<string>("google");
  const items = $derived(orbit.items);
  const shelves: [Place, string][] = [["connected", "Connected"], ["shelf", "Shelf"]];
  const current = $derived(items.find((i) => i.id === picked));
</script>

<div class="shelves" class:bare={orbit.half === "tricks" && !orbit.skills.length}>
  <nav class="list scroll">
    <div class="head">
      <h1>Orbit</h1>
      <ViewSwitch />
    </div>
    {#if orbit.half === "reach"}
      {#each shelves as [place, name] (place)}
        {@const rows = items.filter((i) => i.place === place)}
        {#if rows.length}
          <h2>{name}</h2>
          {#each rows as i (i.id)}
            <button class="row" aria-current={picked === i.id ? "page" : undefined} onclick={() => (picked = i.id)}>
              <span class="m"><Mark name={i.mark || i.id} label={i.name} size={17} tint={!!i.connection} /></span>
              <span class="lb">{i.name}</span>
              {#if i.connection}<i class="dot {tone(i)}"></i>{/if}
              <small>{i.connection ? reading(i) : ""}</small>
            </button>
          {/each}
        {/if}
      {/each}
      <button class="row own" aria-current={picked === "+" ? "page" : undefined} onclick={() => (picked = "+")}><span class="m">+</span><span class="lb">Add your own</span></button>
    {:else if orbit.skills.length}
      <h2>Skills</h2>
      {#each orbit.skills as s (s.name)}
        <button class="row" aria-current={orbit.trick === s.name ? "page" : undefined} onclick={() => orbit.openTrick(s.name)}><span class="m mono">@</span><span class="lb">{s.name}</span><small>{s.enabled ? "" : "off"}</small></button>
      {/each}
    {/if}
  </nav>
  <div class="pane scroll">
    <div class="inner">
      {#if orbit.half === "tricks"}
        <Tricks />
      {:else if picked === "+"}
        <h2 class="t">Add your own</h2>
        <AddOwn done={() => (picked = "google")} />
      {:else if current}
        {#key current.id}<Detail item={current} />{/key}
      {/if}
    </div>
  </div>
</div>

<style>
  .shelves { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-columns: 290px 1fr; }
  .list { border-right: 1px solid var(--rule); padding: 14px 10px 24px; display: flex; flex-direction: column; gap: 1px; scrollbar-width: none; }
  .head { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 10px; margin: 4px 4px 10px 10px; }
  /* No skills: no column to fill, so the head runs across the top and the pane takes the width. */
  .bare { grid-template-columns: 1fr; grid-template-rows: auto 1fr; }
  .bare .list { border-right: 0; border-bottom: 1px solid var(--rule); padding-bottom: 6px; }
  .bare .head { margin-bottom: 4px; }
  h1 { margin: 0; font-weight: 400; font-size: 19px; }
  h2 { margin: 14px 10px 4px; font-weight: 400; font-size: 11px; letter-spacing: .08em; text-transform: uppercase; color: var(--ink-4); }
  .row { display: grid; grid-template-columns: 18px minmax(0, 1fr) auto auto; align-items: center; gap: 11px; padding: 7px 10px; border-radius: 9px; text-align: left; color: var(--ink-2); font-size: 14px; flex: none; }
  .row:hover { background: var(--hover); color: var(--ink); }
  .row[aria-current="page"] { background: var(--sunk); color: var(--ink); }
  .m { display: grid; place-items: center; color: var(--ink-3); font-size: 15px; }
  .row[aria-current="page"] .m { color: var(--ink); }
  .lb { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  small { font-size: 12px; color: var(--ink-3); max-width: 110px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { width: 6px; height: 6px; border-radius: 50%; background: var(--ink-4); }
  .dot.on { background: var(--sage); }
  .dot.lapsed { background: var(--accent-fill); }
  .dot.wait { background: var(--warn); }
  .own { margin-top: 12px; }
  .pane { min-width: 0; }
  .inner { padding: 36px 48px 64px; max-width: 860px; animation: rise var(--mid) var(--ease); }
  .inner .t { margin: 0 0 18px; font-weight: 300; font-size: 26px; letter-spacing: 0; text-transform: none; color: var(--ink); }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
  @media (prefers-reduced-motion: reduce) { .inner { animation: none; } }
</style>
