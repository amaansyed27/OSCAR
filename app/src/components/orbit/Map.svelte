<!--
  Direction B, "Orbit map": the Orb at the centre; what is connected circles close, the shelf
  circles further out, skills ride the outermost ring as small dots. Pick anything: it opens beside.
  The rings turn slowly (CSS transforms only). The ring holding the picked item stands still,
  everything stops while the window is hidden or unfocused, and nothing moves under reduced motion.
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
  import { cubicOut } from "svelte/easing";

  let picked = $state<string>("google");
  let own = $state(false);
  let w = $state(700);
  let h = $state(600);
  let awake = $state(document.visibilityState === "visible" && document.hasFocus());
  const items = $derived(orbit.items);
  const inner = $derived(items.filter((i) => i.connection));
  const outer = $derived(items.filter((i) => !i.connection));
  const r = $derived(Math.min(w, h) / 2 - 44);
  const rings = $derived([r * 0.42, r * 0.72, r * 0.96] as const);
  /** A slot on a ring, as an offset from the centre. */
  const at = (k: number, n: number, ring: number, turn = 0) => {
    const rr = rings[ring] ?? 0;
    const a = -Math.PI / 2 + turn + (2 * Math.PI * k) / Math.max(n, 1);
    return { x: rr * Math.cos(a), y: rr * Math.sin(a) };
  };
  const current = $derived(orbit.items.find((i) => i.id === picked) ?? inner[0] ?? outer[0]);
  const side = $derived(orbit.half === "tricks" ? "tricks" : own ? "own" : "item");
  const pick = (id: string) => ((picked = id), (own = false), (orbit.half = "reach"));
  const holds = (list: typeof items) => side === "item" && list.some((i) => i.id === current?.id);

  // What was on the shelf a moment ago: only those travel in when they connect.
  let wasOut = new Set<string>();
  $effect(() => {
    wasOut = new Set(outer.map((i) => i.id));
  });
  /** A newly connected thing comes in from the outer ring to its place on the inner one. */
  function arrive(node: Element, { id, x, y }: { id: string; x: number; y: number }) {
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (still || !wasOut.has(id)) return { duration: 0 };
    const out = rings[1] / rings[0] - 1;
    return { duration: 250, easing: cubicOut, css: (t: number) => `transform: translate(${x * out * (1 - t)}px, ${y * out * (1 - t)}px)` };
  }

  $effect(() => {
    const wake = () => (awake = document.visibilityState === "visible" && document.hasFocus());
    window.addEventListener("focus", wake);
    window.addEventListener("blur", wake);
    document.addEventListener("visibilitychange", wake);
    return () => {
      window.removeEventListener("focus", wake);
      window.removeEventListener("blur", wake);
      document.removeEventListener("visibilitychange", wake);
    };
  });
</script>

<div class="map">
  <section class="sky" class:still={!awake} bind:clientWidth={w} bind:clientHeight={h}>
    <div class="top"><h1>Orbit</h1><ViewSwitch /></div>
    <p class="sum mono">{inner.length} connected · {outer.length} within reach · {orbit.skills.length} {orbit.skills.length === 1 ? "skill" : "skills"}</p>
    <svg class="rings" width={w} height={h} aria-hidden="true">
      {#each rings as rr, i}<circle cx={w / 2} cy={h / 2} r={rr} class:dash={i > 0} />{/each}
    </svg>
    <div class="centre" style:left="{w / 2}px" style:top="{h / 2}px"><Orb state={app.orb} size={Math.round(r * 0.42)} /></div>

    <div class="ring inner" class:held={holds(inner)} style:left="{w / 2}px" style:top="{h / 2}px">
      {#each inner as i, k (i.id)}
        {@const p = at(k, inner.length, 0, 0.35)}
        <div class="slot" style:left="{p.x}px" style:top="{p.y}px" in:arrive={{ id: i.id, x: p.x, y: p.y }}>
          <div class="up">
            <button class="body on" class:picked={current?.id === i.id && side === "item"} onclick={() => pick(i.id)} title="{i.name} · {reading(i)}" aria-label="{i.name}, {reading(i)}">
              <Mark name={i.mark || i.id} label={i.name} size={20} tint /><span class="tag">{i.name}</span><i class="dot {tone(i)}"></i>
            </button>
          </div>
        </div>
      {/each}
    </div>
    <div class="ring outer" class:held={holds(outer)} style:left="{w / 2}px" style:top="{h / 2}px">
      {#each outer as i, k (i.id)}
        {@const p = at(k, outer.length, 1, 0.2)}
        <div class="slot" style:left="{p.x}px" style:top="{p.y}px">
          <div class="up">
            <button class="body" class:picked={current?.id === i.id && side === "item"} onclick={() => pick(i.id)} title={i.name} aria-label="{i.name}, not connected">
              <Mark name={i.mark || i.id} label={i.name} size={17} /><span class="tag">{i.name}</span>
            </button>
          </div>
        </div>
      {/each}
    </div>
    <div class="ring moons" style:left="{w / 2}px" style:top="{h / 2}px">
      {#each orbit.skills as s, k (s.name)}
        {@const p = at(k, orbit.skills.length, 2, 0.1)}
        <div class="slot" style:left="{p.x}px" style:top="{p.y}px">
          <div class="up">
            <button class="moon" class:off={!s.enabled} class:picked={side === "tricks" && orbit.trick === s.name} onclick={() => orbit.openTrick(s.name)} aria-label="@{s.name}"><span class="name mono">@{s.name}</span></button>
          </div>
        </div>
      {/each}
    </div>

    <div class="keys">
      <button class:on={side === "own"} onclick={() => ((own = true), (orbit.half = "reach"))}>Add your own</button>
    </div>
  </section>
  <aside class="side scroll">
    {#if side === "tricks"}
      <Tricks dense />
    {:else if side === "own"}
      <h2>Add your own</h2>
      <AddOwn done={() => (own = false)} />
    {:else if current}
      {#key current.id}<Detail item={current} compact />{/key}
    {/if}
  </aside>
</div>

<style>
  .map { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-columns: minmax(0, 1fr) 400px; }
  .sky { position: relative; overflow: hidden; }
  .top { position: absolute; z-index: 2; top: 14px; left: 24px; right: 24px; display: flex; align-items: center; gap: 14px; }
  h1 { margin: 0; font-weight: 400; font-size: 19px; }
  .sum { position: absolute; top: 50px; left: 24px; margin: 0; font-size: 11.5px; color: var(--ink-3); }
  .rings { position: absolute; inset: 0; }
  .rings circle { fill: none; stroke: var(--rule-2); stroke-width: 1; }
  .rings circle.dash { stroke: var(--rule); stroke-dasharray: 2 6; }
  .centre { position: absolute; transform: translate(-50%, -50%); }

  /* Each ring turns about the centre; each body turns back the same amount, so it stays upright. */
  .ring, .slot, .up { position: absolute; width: 0; height: 0; }
  .ring { animation: turn var(--period) linear infinite; }
  .up { animation: turn var(--period) linear infinite reverse; }
  .inner { --period: 240s; }
  .outer { --period: 420s; animation-direction: reverse; }
  .outer .up { animation-direction: normal; }
  .moons { --period: 180s; }
  .ring.held, .ring.held .up, .sky.still .ring, .sky.still .up { animation-play-state: paused; }
  .ring:has(:hover, :focus-visible), .ring:has(:hover, :focus-visible) .up { animation-play-state: paused; }
  @keyframes turn { to { transform: rotate(360deg); } }

  .body { position: absolute; transform: translate(-50%, -50%); display: grid; justify-items: center; gap: 4px; padding: 10px; border-radius: 14px; color: var(--ink-3); transition: background var(--fast) var(--ease), color var(--fast) var(--ease), opacity var(--fast) var(--ease), transform var(--mid) var(--spring); }
  .body:not(.on) { opacity: var(--shelf-fade); }
  .body:not(.on):hover, .body:not(.on):focus-visible, .body.picked { opacity: 1; }
  .body.on { color: var(--ink); background: var(--raised); box-shadow: var(--shadow); }
  .body:hover { color: var(--ink); transform: translate(-50%, -50%) scale(1.06); }
  .body.picked { box-shadow: 0 0 0 1.5px var(--accent-fill), var(--shadow); color: var(--ink); background: var(--raised); }
  .tag { font-size: 11.5px; line-height: 1; white-space: nowrap; }
  .body .dot { position: absolute; top: 6px; right: 6px; width: 6px; height: 6px; border-radius: 50%; background: var(--ink-4); }
  .dot.on { background: var(--sage); }
  .dot.lapsed { background: var(--accent-fill); }
  .dot.wait { background: var(--warn); }

  .moon { position: absolute; width: 9px; height: 9px; transform: translate(-50%, -50%); border-radius: 50%; background: var(--accent-fill); padding: 0; transition: box-shadow var(--fast) var(--ease); }
  .moon::before { content: ""; position: absolute; inset: -8px; border-radius: 50%; }
  .moon.off { background: var(--ink-4); }
  .moon:hover, .moon:focus-visible { box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent-fill) 28%, transparent); }
  .moon.picked { box-shadow: 0 0 0 2px var(--paper), 0 0 0 3.5px var(--accent-fill); }
  .moon .name { position: absolute; left: 50%; bottom: calc(100% + 7px); transform: translateX(-50%); padding: 3px 7px; border-radius: 6px; background: var(--ink); color: var(--paper); font-size: 11.5px; white-space: nowrap; pointer-events: none; opacity: 0; transition: opacity var(--fast) var(--ease); }
  .moon:hover .name, .moon:focus-visible .name { opacity: 1; }

  .keys { position: absolute; bottom: 18px; left: 24px; display: flex; gap: 6px; }
  .keys button { height: 30px; padding: 0 12px; border-radius: 9px; font-size: 13px; color: var(--ink-2); background: var(--sunk); }
  .keys button.on, .keys button:hover { color: var(--ink); background: var(--raised); box-shadow: var(--shadow); }
  .side { border-left: 1px solid var(--rule); padding: 26px 24px 40px; }
  h2 { margin: 0 0 16px; font-weight: 300; font-size: 22px; }
  @media (prefers-reduced-motion: reduce) {
    .ring, .up { animation: none; }
    .body, .moon, .moon .name { transition: none; }
    .body:hover { transform: translate(-50%, -50%); }
  }
</style>
