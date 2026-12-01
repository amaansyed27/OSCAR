<!--
  Direction B, "Orbit map": the Orb at the centre; what is connected circles close, the shelf
  circles further out, skills ride the outermost ring as small dots. Pick anything: it opens beside.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import Orb from "../Orb.svelte";
  import Detail from "./Detail.svelte";
  import AddOwn from "./AddOwn.svelte";
  import Tricks from "./Tricks.svelte";
  import Mark from "./Mark.svelte";
  import ViewSwitch from "./ViewSwitch.svelte";
  import { orbit, reading, tone } from "./data.svelte";

  let picked = $state<string>("google");
  let side = $state<"item" | "tricks" | "own">("item");
  let w = $state(700);
  let h = $state(600);
  const items = $derived(orbit.items);
  const inner = $derived(items.filter((i) => i.connection));
  const outer = $derived(items.filter((i) => !i.connection));
  const r = $derived(Math.min(w, h) / 2 - 44);
  const rings = $derived([r * 0.42, r * 0.72, r * 0.96] as const);
  const at = (k: number, n: number, ring: number, turn = 0) => {
    const rr = rings[ring] ?? 0;
    const a = -Math.PI / 2 + turn + (2 * Math.PI * k) / Math.max(n, 1);
    return { x: w / 2 + rr * Math.cos(a), y: h / 2 + rr * Math.sin(a) };
  };
  const current = $derived(orbit.items.find((i) => i.id === picked));
  const pick = (id: string) => ((picked = id), (side = "item"));
</script>

<div class="map">
  <section class="sky" bind:clientWidth={w} bind:clientHeight={h}>
    <div class="top"><h1>Orbit</h1><ViewSwitch /></div>
    <p class="sum mono">{inner.length} connected · {outer.length} within reach · {orbit.skills.length} {orbit.skills.length === 1 ? "skill" : "skills"}</p>
    <svg class="rings" width={w} height={h} aria-hidden="true">
      {#each rings as rr, i}<circle cx={w / 2} cy={h / 2} r={rr} class:dash={i > 0} />{/each}
    </svg>
    <div class="centre" style:left="{w / 2}px" style:top="{h / 2}px"><Orb state={app.orb} size={Math.round(r * 0.42)} /></div>
    {#each inner as i, k (i.id)}
      {@const p = at(k, inner.length, 0, 0.35)}
      <button class="body on" class:picked={picked === i.id && side === "item"} style:left="{p.x}px" style:top="{p.y}px" onclick={() => pick(i.id)} title="{i.name} · {reading(i)}" aria-label="{i.name}, {reading(i)}">
        <Mark name={i.mark || i.id} label={i.name} size={20} tint /><span class="tag">{i.name}</span><i class="dot {tone(i)}"></i>
      </button>
    {/each}
    {#each outer as i, k (i.id)}
      {@const p = at(k, outer.length, 1, 0.2)}
      <button class="body" class:picked={picked === i.id && side === "item"} style:left="{p.x}px" style:top="{p.y}px" onclick={() => pick(i.id)} title={i.name} aria-label="{i.name}, not connected">
        <Mark name={i.mark || i.id} label={i.name} size={17} /><span class="tag">{i.name}</span>
      </button>
    {/each}
    {#each orbit.skills as s, k (s.name)}
      {@const p = at(k, orbit.skills.length, 2, 0.1)}
      <button class="moon" class:off={!s.enabled} style:left="{p.x}px" style:top="{p.y}px" onclick={() => (side = "tricks")} title="@{s.name}" aria-label="@{s.name}"></button>
    {/each}
    <div class="keys">
      <button class:on={side === "tricks"} onclick={() => (side = "tricks")}>Tricks</button>
      <button class:on={side === "own"} onclick={() => (side = "own")}>Add your own</button>
    </div>
  </section>
  <aside class="side scroll">
    {#if side === "tricks"}
      <h2>Tricks</h2>
      <Tricks dense />
    {:else if side === "own"}
      <h2>Add your own</h2>
      <AddOwn done={() => (side = "item")} />
    {:else if current}
      {#key current.id}<Detail item={current} compact />{/key}
    {/if}
  </aside>
</div>

<style>
  .map { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-columns: minmax(0, 1fr) 400px; }
  .sky { position: relative; overflow: hidden; }
  .top { position: absolute; z-index: 1; top: 14px; left: 24px; display: flex; align-items: center; gap: 14px; }
  h1 { margin: 0; font-weight: 400; font-size: 19px; }
  .sum { position: absolute; top: 50px; left: 24px; margin: 0; font-size: 11.5px; color: var(--ink-3); }
  .rings { position: absolute; inset: 0; }
  .rings circle { fill: none; stroke: var(--rule-2); stroke-width: 1; }
  .rings circle.dash { stroke: var(--rule); stroke-dasharray: 2 6; }
  .centre { position: absolute; transform: translate(-50%, -50%); }
  .body { position: absolute; transform: translate(-50%, -50%); display: grid; justify-items: center; gap: 4px; padding: 10px; border-radius: 14px; color: var(--ink-3); transition: background var(--fast) var(--ease), color var(--fast) var(--ease), transform var(--mid) var(--spring); }
  .body:not(.on) { opacity: .55; }
  .body:not(.on):hover, .body:not(.on):focus-visible, .body.picked { opacity: 1; }
  .body.on { color: var(--ink); background: var(--raised); box-shadow: var(--shadow); }
  .body:hover { color: var(--ink); transform: translate(-50%, -50%) scale(1.06); }
  .body.picked { box-shadow: 0 0 0 1.5px var(--accent-fill), var(--shadow); color: var(--ink); background: var(--raised); }
  .tag { font-size: 11.5px; line-height: 1; white-space: nowrap; }
  .body .dot { position: absolute; top: 6px; right: 6px; width: 6px; height: 6px; border-radius: 50%; background: var(--ink-4); }
  .dot.on { background: var(--sage); }
  .dot.lapsed { background: var(--accent-fill); }
  .dot.wait { background: var(--warn); }
  .moon { position: absolute; width: 9px; height: 9px; transform: translate(-50%, -50%); border-radius: 50%; background: var(--accent-fill); padding: 0; transition: transform var(--fast) var(--ease); }
  .moon.off { background: var(--ink-4); }
  .moon:hover { transform: translate(-50%, -50%) scale(1.5); }
  .keys { position: absolute; bottom: 18px; left: 24px; display: flex; gap: 6px; }
  .keys button { height: 30px; padding: 0 12px; border-radius: 9px; font-size: 13px; color: var(--ink-2); background: var(--sunk); }
  .keys button.on, .keys button:hover { color: var(--ink); background: var(--raised); box-shadow: var(--shadow); }
  .side { border-left: 1px solid var(--rule); padding: 26px 24px 40px; }
  h2 { margin: 0 0 16px; font-weight: 300; font-size: 22px; }
  @media (prefers-reduced-motion: reduce) { .body, .moon { transition: none; } .body:hover { transform: translate(-50%, -50%); } }
</style>
