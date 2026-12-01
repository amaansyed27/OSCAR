<!--
  Direction C, "Ledger": a strip of what is in orbit right now across the top, then Reach and
  Tricks side by side as two plain columns. A Reach row opens in place.
-->
<script lang="ts">
  import Detail from "./Detail.svelte";
  import AddOwn from "./AddOwn.svelte";
  import Tricks from "./Tricks.svelte";
  import Mark from "./Mark.svelte";
  import { orbit, reading, tone, type Place } from "./data.svelte";

  let open = $state<string | null>(null);
  const items = $derived(orbit.items);
  const live = $derived(items.filter((i) => i.connection));
  const shelves: [Place, string][] = [["connected", "Connected"], ["shelf", "Shelf"], ["library", "Built in"]];
</script>

<div class="ledger">
  <header class="strip">
    <h1>Orbit</h1>
    <div class="now scroll">
      {#each live as i (i.id)}
        <button class="chip" onclick={() => (open = i.id)}><Mark name={i.mark || i.id} size={15} tint /><span>{i.name}</span><small>{reading(i)}</small><i class="dot {tone(i)}"></i></button>
      {:else}
        <span class="quiet">Nothing connected yet.</span>
      {/each}
    </div>
  </header>
  <div class="cols">
    <section class="col scroll">
      <h2>Reach</h2>
      {#each shelves as [place, name] (place)}
        {@const rows = items.filter((i) => i.place === place)}
        {#if rows.length}
          <h3>{name}</h3>
          {#each rows as i (i.id)}
            <div class="line" class:open={open === i.id}>
              <button class="head" aria-expanded={open === i.id} onclick={() => (open = open === i.id ? null : i.id)}>
                <Mark name={i.mark || i.id} size={17} />
                <span class="what"><b>{i.name}</b><span>{reading(i)}</span></span>
                <span class="chev" aria-hidden="true">›</span>
              </button>
              {#if open === i.id}<div class="body">{#key i.id}<Detail item={i} compact />{/key}</div>{/if}
            </div>
          {/each}
        {/if}
      {/each}
      <h3>Add your own</h3>
      <AddOwn />
    </section>
    <section class="col scroll">
      <h2>Tricks</h2>
      <Tricks dense />
    </section>
  </div>
</div>

<style>
  .ledger { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-rows: auto 1fr; }
  .strip { display: flex; align-items: center; gap: 24px; padding: 16px 28px; border-bottom: 1px solid var(--rule); min-width: 0; }
  h1 { margin: 0; font-weight: 400; font-size: 19px; flex: none; }
  .now { display: flex; gap: 8px; min-width: 0; overflow-x: auto; scrollbar-width: none; }
  .chip { display: inline-flex; align-items: center; gap: 8px; height: 34px; padding: 0 12px; border-radius: 10px; background: var(--sunk); font-size: 13.5px; color: var(--ink); white-space: nowrap; flex: none; }
  .chip small { font-size: 12px; color: var(--ink-3); }
  .chip:hover { background: var(--hover); }
  .dot { width: 6px; height: 6px; border-radius: 50%; background: var(--ink-4); }
  .dot.on { background: var(--sage); }
  .dot.lapsed { background: var(--accent-fill); }
  .dot.wait { background: var(--warn); }
  .cols { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); min-height: 0; }
  .col { padding: 22px 28px 48px; min-height: 0; }
  .col + .col { border-left: 1px solid var(--rule); }
  h2 { margin: 0 0 6px; font-weight: 300; font-size: 22px; }
  h3 { margin: 18px 0 4px; font-weight: 400; font-size: 11px; letter-spacing: .08em; text-transform: uppercase; color: var(--ink-4); }
  .line { border-top: 1px solid var(--rule); }
  .head { width: 100%; display: grid; grid-template-columns: 18px minmax(0, 1fr) auto; align-items: center; gap: 12px; padding: 9px 2px; text-align: left; color: var(--ink-2); }
  .head:hover { color: var(--ink); }
  .what b { display: block; font-weight: 400; font-size: 14px; color: var(--ink); }
  .what span { display: block; font-size: 12.5px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chev { color: var(--ink-4); transition: transform var(--fast) var(--ease); }
  .open .chev { transform: rotate(90deg); }
  .body { padding: 4px 2px 16px 30px; animation: rise var(--mid) var(--ease); }
  .quiet { color: var(--ink-3); font-size: 13px; }
  @keyframes rise { from { opacity: 0; transform: translateY(-3px); } }
  @media (prefers-reduced-motion: reduce) { .chev, .body { transition: none; animation: none; } }
</style>
