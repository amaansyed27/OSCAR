<!--
  Companion: who OSCAR is with you. A big live Orb with its own controls (mic, access, quiet,
  Auto), and one pad for character: drag across humour and down bluntness and hear how it
  answers. Two layouts while picks are open: the controls as a card under the Orb (pad), or
  as a ring around it (ring).
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { InitiativeKind, Personalization } from "../../lib/types";
  import { options } from "../../lib/options.svelte";
  import Orb from "../Orb.svelte";
  import Icon from "../Icon.svelte";
  import QuickControls from "../QuickControls.svelte";

  let p = $state<Personalization>({ areas: [], ...app.settings!.personalization });
  const lvl = (v: string | undefined) => {
    const n = Number.parseInt(v ?? "", 10);
    return v === "less" ? 1 : v === "more" ? 3 : Number.isFinite(n) ? Math.max(0, Math.min(4, n)) : 2;
  };
  const HUMOUR = ["Straight", "Light", "Dry", "Playful", "Cheeky"];
  const BLUNT = ["Gentle", "Soft", "Honest", "Direct", "Blunt"];
  // An illustration of the pad on one question; OSCAR's real replies follow the same settings.
  const SAY = [
    "It's close. One small thing: the second paragraph says what the first already did, so you could let it go.",
    "It's nearly there. The second paragraph repeats the first; trimming it would help.",
    "It's fine. The second paragraph repeats the first, so cut it.",
    "Cut the second paragraph. It repeats the first. Then it's done.",
    "It's done. Delete paragraph two and stop touching it.",
  ];
  const TAIL = ["", "", " Four drafts is plenty.", " A fifth draft would be showing off.", " A fifth draft gets its own museum wing."];

  // The pad: humour across, bluntness up. Dragging previews; letting go keeps it.
  let pad = $state({ h: lvl(app.settings!.personalization.humor), b: lvl(app.settings!.personalization.bluntness) });
  const sample = $derived(SAY[pad.b]! + TAIL[pad.h]!);
  let area = $state<HTMLDivElement>();
  let dragging = $state(false);
  function at(e: PointerEvent) {
    const r = area!.getBoundingClientRect();
    const h = Math.round(((e.clientX - r.left) / r.width) * 4);
    const b = Math.round((1 - (e.clientY - r.top) / r.height) * 4);
    pad = { h: Math.max(0, Math.min(4, h)), b: Math.max(0, Math.min(4, b)) };
  }
  async function keep() {
    if (String(pad.h) === p.humor && String(pad.b) === p.bluntness) return;
    p.humor = String(pad.h);
    p.bluntness = String(pad.b);
    await app.choose({ personalization: $state.snapshot(p) });
  }
  function keys(e: KeyboardEvent) {
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key];
    if (!d) return;
    e.preventDefault();
    pad = { h: Math.max(0, Math.min(4, pad.h + d[0]!)), b: Math.max(0, Math.min(4, pad.b + d[1]!)) };
    void keep();
  }

  // Speaking first, per kind: lit means it may; unlit is hushed for good.
  const KINDS: { id: InitiativeKind; label: string }[] = [
    { id: "follow-up", label: "Follow-ups" },
    { id: "rhythm", label: "Check-ins" },
    { id: "done", label: "Work that needs you" },
  ];
  const hushed = $derived(new Set(app.hushes.map(([k]) => k)));
  async function allow(kind: InitiativeKind) {
    app.hushes = await app.call("hush", { kind, span: hushed.has(kind) ? "off" : "forever" });
  }

  let floatProblem = $state("");
  async function float() {
    floatProblem = "";
    const on = !app.floating;
    if (!(await app.setFloating(on)) && on) floatProblem = "The floating Orb is only in the desktop app.";
  }
  const look = $derived(app.look(options.orb));
  const act = (a: Parameters<typeof app.quick>[0]) => void app.quick(a);
  const ringParts = ["mic", "access", "quiet", "model"] as const;
</script>

<h2>Companion</h2>

{#snippet character()}
  <div class="voice">
    <small>I've rewritten this intro four times. Is it fine?</small>
    {#key sample}<blockquote aria-live="polite">{sample}</blockquote>{/key}
    <div
      class="pad"
      class:dragging
      bind:this={area}
      role="slider"
      tabindex="0"
      aria-label="Humour and bluntness"
      aria-valuemin={0}
      aria-valuemax={24}
      aria-valuenow={pad.b * 5 + pad.h}
      aria-valuetext="Humour {HUMOUR[pad.h]}, bluntness {BLUNT[pad.b]}"
      onkeydown={keys}
      onpointerdown={(e) => ((dragging = true), area!.setPointerCapture(e.pointerId), at(e))}
      onpointermove={(e) => dragging && at(e)}
      onpointerup={() => ((dragging = false), void keep())}
    >
      {#each Array(25) as _, i (i)}<i style:left="{(i % 5) * 25}%" style:top="{Math.floor(i / 5) * 25}%"></i>{/each}
      <span class="knob" style:left="{pad.h * 25}%" style:top="{(4 - pad.b) * 25}%"><b>{HUMOUR[pad.h]} · {BLUNT[pad.b]}</b></span>
      <em class="ax x0">Straight</em><em class="ax x1">Cheeky</em><em class="ax y1">Blunt</em><em class="ax y0">Gentle</em>
    </div>
  </div>
{/snippet}

{#snippet speaks()}
  <div class="speaks">
    <span>Speaks first about</span>
    {#each KINDS as k (k.id)}<button aria-pressed={!hushed.has(k.id)} onclick={() => allow(k.id)}>{k.label}</button>{/each}
  </div>
{/snippet}

{#snippet floatChip()}
  <button class="floatchip" aria-pressed={app.floating} onclick={float}><Icon name="spark" size={14} />{app.floating ? "On your desktop" : "Put it on your desktop"}</button>
{/snippet}

{#if options.companion === "ring"}
  <div class="stage">
    <div class="ringbox">
      <div class="big"><Orb size={128} /></div>
      <QuickControls {look} {act} shape="ring" parts={[...ringParts]} at={{ x: 170, y: 150 }} toward={Math.PI / 4} step={Math.PI / 2} radius={112} labelled box={{ w: 340, h: 300 }} />
    </div>
    {@render character()}
  </div>
  <div class="under">{@render floatChip()}{@render speaks()}</div>
{:else}
  <div class="stage">
    <div class="side">
      <div class="big plain"><Orb size={128} /></div>
      {@render floatChip()}
      <div class="controls"><QuickControls {look} {act} shape="card" parts={[...ringParts]} /></div>
    </div>
    {@render character()}
  </div>
  <div class="under">{@render speaks()}</div>
{/if}
{#if floatProblem}<p class="quiet">{floatProblem}</p>{/if}

<style>
  .stage { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 32px; align-items: start; }
  .side { display: grid; justify-items: center; gap: 12px; width: 300px; }
  .controls { width: 100%; padding: 8px 10px; border-radius: 14px; background: var(--sunk); }
  .big { display: grid; place-items: center; }
  .big.plain { height: 150px; }
  .ringbox { position: relative; width: 340px; height: 300px; margin-bottom: 92px; }
  .ringbox .big { position: absolute; inset: 0; }
  .voice { display: grid; gap: 10px; min-width: 0; max-width: 520px; }
  .voice small { font-size: 12px; color: var(--ink-3); }
  blockquote { margin: 0; min-height: 84px; font-size: 19px; font-weight: 300; line-height: 1.45; color: var(--ink); animation: in var(--mid) var(--arrive) both; }
  @keyframes in { from { opacity: 0; transform: translateY(var(--travel)); } }
  .pad { position: relative; height: 200px; margin: 14px 46px 26px 46px; border-radius: 14px; touch-action: none; cursor: crosshair; outline-offset: 22px; }
  .pad::before { content: ""; position: absolute; inset: -14px; border-radius: 16px; background: linear-gradient(to top right, var(--sage-soft), transparent 55%), linear-gradient(to bottom left, var(--accent-soft), transparent 60%), var(--sunk); }
  .pad i { position: absolute; width: 4px; height: 4px; margin: -2px; border-radius: 50%; background: var(--ink-4); }
  .knob { position: absolute; width: 22px; height: 22px; margin: -11px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 0 5px var(--accent-soft); transition: left var(--fast) var(--ease), top var(--fast) var(--ease); }
  .dragging .knob { transition: none; }
  .knob b { position: absolute; left: 50%; bottom: 28px; transform: translateX(-50%); padding: 2px 8px; border-radius: 7px; background: var(--raised); box-shadow: var(--shadow-pop); font: 400 12px/1.5 "DM Mono", monospace; color: var(--ink); white-space: nowrap; pointer-events: none; }
  .ax { position: absolute; font-style: normal; font-size: 11.5px; color: var(--ink-3); pointer-events: none; }
  .x0 { left: -8px; bottom: -34px; }
  .x1 { right: -8px; bottom: -34px; }
  .y1 { left: -50px; top: -6px; }
  .y0 { left: -50px; bottom: -6px; }
  .under { display: flex; flex-wrap: wrap; align-items: center; gap: 16px; margin-top: 22px; }
  .speaks { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; font-size: 13px; color: var(--ink-3); }
  .speaks span { margin-right: 4px; }
  .speaks button, .floatchip { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border-radius: 15px; border: 1px solid var(--rule); color: var(--ink-3); font-size: 13px; transition: background var(--fast) var(--ease), color var(--fast) var(--ease); }
  .speaks [aria-pressed="true"], .floatchip[aria-pressed="true"] { border-color: transparent; background: var(--sage-soft); color: var(--ink); }
  .quiet { margin: 8px 0 0; color: var(--ink-3); font-size: 13.5px; }
  @container (max-width: 760px) { .stage { grid-template-columns: 1fr; } }
</style>
