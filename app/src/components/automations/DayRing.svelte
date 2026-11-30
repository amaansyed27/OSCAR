<!--
  Today as a clock face: midnight at the top, the hand at now. Runs that happened sit on the
  ring in their state; times still due today are open circles. Each mark opens its automation.
-->
<script lang="ts">
  import { app, utc } from "../../lib/state.svelte";
  import type { DayMark } from "../../lib/types";

  let { day, pick }: { day: { start: string; now: string; marks: DayMark[] } | null; pick: (section: string) => void } = $props();
  const R = 88;
  const C = 110;
  const start = $derived(day ? utc(day.start).getTime() : 0);
  // A day is 24 h here even across a clock change; the core already picked its midnight.
  const angle = (iso: string) => ((utc(iso).getTime() - start) / 864e5) * 2 * Math.PI;
  const at = (a: number, r = R) => ({ x: C + r * Math.sin(a), y: C - r * Math.cos(a) });
  const now = $derived(day ? angle(day.now) : 0);
  // The hand starts off the centre, so the words in the middle stay clear.
  const from = $derived(at(now, 40));
  const to = $derived(at(now, R - 14));
  const passed = $derived.by(() => {
    const e = at(now);
    return `M ${C} ${C - R} A ${R} ${R} 0 ${now > Math.PI ? 1 : 0} 1 ${e.x.toFixed(2)} ${e.y.toFixed(2)}`;
  });
  const tone = (k: string) => (k === "due" ? "due" : k === "done" ? "done" : k === "missed" ? "missed" : k === "skipped" ? "skipped" : k === "running" || k === "waiting" ? "live" : "bad");
  const name = (m: DayMark) => app.automations.find((a) => a.id === m.automation)?.name ?? "An automation";
  const time = (iso: string) => utc(iso).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  const due = $derived(day ? day.marks.filter((m) => m.kind === "due").sort((a, b) => +utc(a.at) - +utc(b.at)) : []);
  const words: Record<string, string> = { due: "due", done: "done", missed: "missed, OSCAR was off", skipped: "skipped", live: "running", bad: "didn't finish" };
</script>

<svg class="ring" viewBox="0 0 220 220" width="220" height="220" role="group" aria-label={due.length ? `${due.length} more ${due.length === 1 ? "run" : "runs"} today, next at ${time(due[0]!.at)}` : "Nothing more today"}>
  <circle cx={C} cy={C} r={R} class="track" />
  {#if day}<path d={passed} class="past" />{/if}
  {#each [0, 6, 12, 18] as h}
    {@const p = at((h / 24) * 2 * Math.PI, R + 13)}
    {@const q = at((h / 24) * 2 * Math.PI)}
    <circle cx={q.x} cy={q.y} r="1.5" class="tick" />
    <text x={p.x} y={p.y} class="hour">{h}</text>
  {/each}
  {#if day}<line x1={from.x} y1={from.y} x2={to.x} y2={to.y} class="hand" />{/if}
  {#each day?.marks ?? [] as m, i (m.run ? `r${m.run}` : `d${m.automation}-${m.at}-${i}`)}
    {@const p = at(angle(m.at))}
    <g class="mark {tone(m.kind)}" role="button" tabindex="0" aria-label="{name(m)}, {time(m.at)}, {words[tone(m.kind)]}"
      onclick={() => pick(`a${m.automation}`)} onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), pick(`a${m.automation}`))}>
      <title>{name(m)} · {time(m.at)} · {words[tone(m.kind)]}</title>
      <circle cx={p.x} cy={p.y} r="6" />
    </g>
  {/each}
  {#if due[0]}
    <text x={C} y={C - 16} class="sub">next</text>
    <text x={C} y={C + 2} class="next">{time(due[0].at)}</text>
    {#if due.length > 1}<text x={C} y={C + 19} class="sub">then {due.length - 1} more</text>{/if}
  {:else if day}
    <text x={C} y={C + 4} class="sub">nothing more today</text>
  {/if}
</svg>

<style>
  .ring { flex: none; overflow: visible; }
  .track { fill: none; stroke: var(--rule-2); stroke-width: 1; }
  .past { fill: none; stroke: var(--ink-4); stroke-width: 3; stroke-linecap: round; }
  .tick { fill: var(--ink-4); }
  .hour { font: 10px "DM Mono", monospace; fill: var(--ink-3); text-anchor: middle; dominant-baseline: middle; }
  .hand { stroke: var(--accent-fill); stroke-width: 2; stroke-linecap: round; }
  .next { font: 400 15px var(--font, inherit); fill: var(--ink); text-anchor: middle; }
  .sub { font: 10.5px "DM Mono", monospace; fill: var(--ink-3); text-anchor: middle; }
  .mark { cursor: pointer; outline: none; }
  .mark circle { transition: r var(--fast) var(--ease); }
  .mark:hover circle, .mark:focus-visible circle { r: 8; }
  .mark:focus-visible circle { stroke: var(--ink); stroke-width: 2; }
  .done circle { fill: var(--sage); }
  .due circle { fill: var(--raised); stroke: var(--sage); stroke-width: 1.5; }
  .missed circle { fill: var(--paper); stroke: var(--ink-3); stroke-width: 1.5; }
  .skipped circle { fill: var(--ink-4); }
  .live circle { fill: var(--blue); }
  .bad circle { fill: var(--accent-fill); }
</style>
