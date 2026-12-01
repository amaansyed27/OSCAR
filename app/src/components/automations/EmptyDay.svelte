<!--
  Automations with none yet: the day as an arc over a horizon, the Orb on it, and three moments
  OSCAR could act on. The arc fills up to the real time of day. Tapping a moment drafts it.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import Orb from "../Orb.svelte";

  let { draft }: { draft: (text: string) => void } = $props();

  const W = 760, H = 230, cx = 380, base = 192, rx = 300, ry = 150;
  const at = (deg: number): [number, number] => [cx + rx * Math.cos((deg * Math.PI) / 180), base - ry * Math.sin((deg * Math.PI) / 180)];
  const moments = [
    { kind: "sun", deg: 148, time: "08:00", say: "Plan my day", text: "Every weekday at 8, plan my day" },
    { kind: "folder", deg: 90, time: "on change", say: "Tell me what's new in my notes", text: "When my notes folder changes, tell me what's new" },
    { kind: "moon", deg: 32, time: "Fri 17:00", say: "Remind me to back up", text: "Every Friday at 5 pm, remind me to back up my laptop" },
  ].map((m) => ({ ...m, x: at(m.deg)[0], y: at(m.deg)[1], side: m.deg > 120 ? "l" : m.deg < 60 ? "r" : "c" }));

  // Daylight runs 06:00 → 18:00 along the arc; the filled part is the day so far.
  let now = $state(new Date());
  $effect(() => {
    const t = setInterval(() => (now = new Date()), 60_000);
    return () => clearInterval(t);
  });
  const share = $derived(Math.min(1, Math.max(0, (now.getHours() + now.getMinutes() / 60 - 6) / 12)));
  const hand = $derived(at(180 - share * 180));
  const night = $derived(share === 0 || share === 1);
  let hover = $state<number | null>(null);
</script>

<div class="day" style="aspect-ratio: {W} / {H}">
  <svg viewBox="0 0 {W} {H}" aria-hidden="true">
    <line class="horizon" x1="20" y1={base} x2={W - 20} y2={base} />
    <path class="arc" d="M {cx - rx} {base} A {rx} {ry} 0 0 1 {cx + rx} {base}" pathLength="1" />
    {#if !night}
      <path class="sofar" d="M {cx - rx} {base} A {rx} {ry} 0 0 1 {hand[0]} {hand[1]}" />
      <circle class="nowdot" cx={hand[0]} cy={hand[1]} r="4" />
    {:else}
      {#each [[130, 60], [210, 34], [560, 44], [620, 80], [300, 70]] as [x, y], i (i)}<circle class="star" cx={x} cy={y} r="1.6" style="animation-delay: {i * 60}ms" />{/each}
    {/if}
    {#each moments as m, i (m.kind)}
      <line class="tick" class:lit={hover === i} x1={m.x} y1={m.y} x2={m.x} y2={m.y + 14} />
    {/each}
  </svg>
  <div class="orb"><Orb state={app.orb} size={38} /></div>
  {#each moments as m, i (m.kind)}
    <button class="moment {m.side}" style="left: {(m.x / W) * 100}%; top: {(m.y / H) * 100}%; animation-delay: {80 + i * 70}ms"
      onmouseenter={() => (hover = i)} onmouseleave={() => (hover = null)} onfocus={() => (hover = i)} onblur={() => (hover = null)}
      onclick={() => draft(m.text)} aria-label="Draft: {m.text}">
      <span class="glyph {m.kind}">
        {#if m.kind === "sun"}
          <svg viewBox="0 0 32 32"><circle cx="16" cy="16" r="7" />{#each [0, 45, 90, 135, 180, 225, 270, 315] as r (r)}<line x1="16" y1="3" x2="16" y2="6.5" transform="rotate({r} 16 16)" />{/each}</svg>
        {:else if m.kind === "folder"}
          <svg viewBox="0 0 32 32"><path d="M5 10.5a2 2 0 0 1 2-2h5.5l2.5 2.5h10a2 2 0 0 1 2 2V23a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2z" /><path class="spark" d="M24 3.5l.9 2.1 2.1.9-2.1.9-.9 2.1-.9-2.1-2.1-.9 2.1-.9z" /></svg>
        {:else}
          <svg viewBox="0 0 32 32"><path d="M20.5 5.5a10.5 10.5 0 1 0 6 18.2A9 9 0 0 1 20.5 5.5z" /></svg>
        {/if}
      </span>
      <span class="time mono">{m.time}</span>
      <span class="say">{m.say}</span>
    </button>
  {/each}
</div>

<style>
  .day { position: relative; width: 100%; max-width: 900px; margin: 6px 0 8px; }
  svg { display: block; }
  .day > svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
  .horizon { stroke: var(--rule-2); stroke-width: 1; }
  .arc { fill: none; stroke: var(--rule-2); stroke-width: 1.5; stroke-dasharray: .004 .012; stroke-linecap: round; }
  .sofar { fill: none; stroke: var(--accent-fill); stroke-width: 2; stroke-linecap: round; opacity: .55; }
  .nowdot { fill: var(--accent-fill); }
  .star { fill: var(--ink-3); animation: twinkle 220ms var(--ease) both; }
  .tick { stroke: var(--rule-2); stroke-width: 1; transition: stroke 180ms var(--ease); }
  .tick.lit { stroke: var(--ink-3); }
  .orb { position: absolute; left: 50%; top: calc(192 / 230 * 100%); transform: translate(-50%, -60%); }
  /* The glyph sits on the arc; side moments put their words beside it, inside the arc. */
  .moment { position: absolute; transform: translate(-50%, -31px); display: grid; justify-items: center; gap: 2px; padding: 4px 8px 6px; border-radius: 12px; text-align: center; animation: rise 220ms var(--ease) both; transition: background 180ms var(--ease); }
  .moment.l, .moment.r { grid-template-columns: auto auto; column-gap: 10px; align-items: center; row-gap: 0; }
  .moment.l { transform: translate(-35px, -50%); justify-items: start; text-align: left; }
  .moment.l .glyph { grid-row: 1 / 3; }
  .moment.r { transform: translate(calc(-100% + 35px), -50%); justify-items: end; text-align: right; }
  .moment.r .glyph { grid-row: 1 / 3; grid-column: 2; }
  .moment.r .time, .moment.r .say { grid-column: 1; }
  .moment.l .time, .moment.r .time { align-self: end; }
  .moment.l .say, .moment.r .say { align-self: start; }
  .moment:hover, .moment:focus-visible { background: var(--hover); }
  .glyph { width: 54px; height: 54px; display: grid; place-items: center; border-radius: 50%; background: var(--paper); transition: transform 200ms var(--spring); }
  .moment:hover .glyph, .moment:focus-visible .glyph { transform: scale(1.12) rotate(-6deg); }
  .glyph svg { width: 38px; height: 38px; }
  .sun circle { fill: #ffd12b; }
  .sun line { stroke: #f2b705; stroke-width: 2; stroke-linecap: round; }
  .folder path { fill: none; stroke: var(--blue); stroke-width: 1.8; stroke-linejoin: round; }
  .folder .spark { fill: var(--accent-fill); stroke: none; }
  .moon path { fill: var(--blue); }
  .time { font-size: 11.5px; color: var(--ink-3); }
  .say { font-size: 13.5px; color: var(--ink-2); white-space: nowrap; }
  .moment:hover .say { color: var(--ink); }
  @keyframes rise { from { opacity: 0; translate: 0 6px; } }
  @keyframes twinkle { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) {
    .moment, .star { animation: none; }
    .glyph, .tick, .moment { transition: none; }
    .moment:hover .glyph { transform: none; }
  }
</style>
