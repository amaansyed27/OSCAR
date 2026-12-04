<!--
  Companion: who OSCAR is with you. The hero is a sample answer that changes with the two
  dials (humour and bluntness shape how it talks, nothing else); then when it may speak first,
  the floating Orb, and how the app moves.
-->
<script lang="ts">
  import { app, utc } from "../../lib/state.svelte";
  import type { InitiativeKind, Personalization } from "../../lib/types";
  import { FEELS, feel, setFeel, still, type Feel } from "../../lib/motion";
  import Switch from "../Switch.svelte";
  import Orb from "../Orb.svelte";

  let p = $state<Personalization>({ areas: [], ...app.settings!.personalization });
  const lvl = (v: string | undefined) => {
    const n = Number.parseInt(v ?? "", 10);
    return v === "less" ? 1 : v === "more" ? 3 : Number.isFinite(n) ? Math.max(0, Math.min(4, n)) : 2;
  };
  async function dial(key: "humor" | "bluntness", v: number) {
    p[key] = String(v);
    await app.choose({ personalization: $state.snapshot(p) });
  }
  const HUMOUR = ["Straight", "Light", "Dry", "Playful", "Cheeky"];
  const BLUNT = ["Gentle", "Soft", "Honest", "Direct", "Blunt"];
  // An illustration of the dials on one question; OSCAR's real replies follow the same settings.
  const SAY = [
    "It's close. One small thing: the second paragraph says what the first already did, so you could let it go.",
    "It's nearly there. The second paragraph repeats the first; trimming it would help.",
    "It's fine. The second paragraph repeats the first, so cut it.",
    "Cut the second paragraph. It repeats the first. Then it's done.",
    "It's done. Delete paragraph two and stop touching it.",
  ];
  const TAIL = ["", "", " Four drafts is plenty.", " A fifth draft would be showing off.", " A fifth draft gets its own museum wing."];
  const sample = $derived(SAY[lvl(p.bluntness)]! + TAIL[lvl(p.humor)]!);

  // Speaking first, per kind: on, hushed until a time, or hushed for good.
  const KINDS: { id: InitiativeKind; label: string; about: string }[] = [
    { id: "follow-up", label: "Follow-ups", about: "Asks how something you mentioned went." },
    { id: "rhythm", label: "Check-ins", about: "When it's unusually late, or you've been away for days." },
    { id: "done", label: "Work that needs you", about: "An automation stopped or finished and needs a look." },
  ];
  let hushed = $state<Map<InitiativeKind, string | null>>(new Map());
  $effect(() => {
    void app.call("hushes", null).then((h) => (hushed = new Map(h))).catch(() => {});
  });
  async function allow(kind: InitiativeKind, on: boolean) {
    hushed = new Map(await app.call("hush", { kind, span: on ? "off" : "forever" }));
  }
  const until = (kind: InitiativeKind) => {
    if (!hushed.has(kind)) return "";
    const u = hushed.get(kind);
    return u ? `Hushed until ${utc(u).toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" })}` : "Hushed for good";
  };

  let floatProblem = $state("");
  async function float(on: boolean) {
    floatProblem = "";
    if (!(await app.setFloating(on)) && on) floatProblem = "The floating Orb is only in the desktop app.";
  }

  let picked = $state<Feel>(feel());
  let play = $state(0);
  function choose(f: Feel) {
    picked = f;
    setFeel(f);
    play++;
  }
</script>

<h2>Companion</h2>
<p class="lede">Who OSCAR is with you. These change how it talks, never what it may do.</p>

<div class="hero">
  <Orb size={56} />
  <div class="say">
    <small>I've rewritten this intro four times. Is it fine?</small>
    {#key sample}<blockquote aria-live="polite">{sample}</blockquote>{/key}
  </div>
</div>

<div class="group">
  <h3>Character</h3>
  <div class="line">
    <div class="what"><b>Humour</b></div>
    <div class="seg" role="group" aria-label="Humour">{#each HUMOUR as h, i (h)}<button aria-pressed={lvl(p.humor) === i} onclick={() => dial("humor", i)}>{h}</button>{/each}</div>
  </div>
  <div class="line">
    <div class="what"><b>Bluntness</b></div>
    <div class="seg" role="group" aria-label="Bluntness">{#each BLUNT as h, i (h)}<button aria-pressed={lvl(p.bluntness) === i} onclick={() => dial("bluntness", i)}>{h}</button>{/each}</div>
  </div>
</div>

<div class="group">
  <h3>Speaking first</h3>
  <p class="quiet">At most once a day, never while you're in the middle of something, and always says why.</p>
  {#each KINDS as k (k.id)}
    <div class="line">
      <div class="what"><b>{k.label}</b><span>{until(k.id) || k.about}</span></div>
      <Switch on={!hushed.has(k.id)} label={k.label} change={(on) => allow(k.id, on)} />
    </div>
  {/each}
</div>

<div class="group">
  <h3>On your desktop</h3>
  <div class="line">
    <div class="what"><b>Floating Orb</b><span>Stays on top with OSCAR's face. Drag it anywhere; click to bring OSCAR forward.</span></div>
    <Switch on={app.floating} label="Floating Orb" change={float} />
  </div>
  {#if floatProblem}<p class="quiet">{floatProblem}</p>{/if}
</div>

<div class="group">
  <h3>Motion</h3>
  <div class="feels" role="radiogroup" aria-label="How OSCAR moves">
    {#each Object.entries(FEELS) as [id, f] (id)}
      <button role="radio" aria-checked={picked === id} onclick={() => choose(id as Feel)} onmouseenter={() => play++} style:--e={f.ease} style:--d="{f.mid}ms" style:--t="{f.travel * 3}px">
        <span class="demo" aria-hidden="true">{#key play}<i class:go={!still()}></i>{/key}</span>
        <b>{f.name}</b><span>{f.about}</span>
      </button>
    {/each}
  </div>
  {#if still()}<p class="quiet">Your system asks for reduced motion, so OSCAR stays still whichever you pick.</p>{/if}
</div>

<style>
  .hero { display: flex; gap: 18px; align-items: flex-start; }
  .say { flex: 1; min-width: 0; }
  .say small { font-size: 12px; color: var(--ink-3); }
  blockquote { margin: 4px 0 0; min-height: 56px; font-size: 19px; font-weight: 300; line-height: 1.45; color: var(--ink); animation: in var(--mid) var(--arrive) both; }
  @keyframes in { from { opacity: 0; transform: translateY(var(--travel)); } }
  .what span { display: block; font-size: 13px; color: var(--ink-3); }
  .quiet { margin: 0 0 6px; color: var(--ink-3); font-size: 13.5px; }
  .feels { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px; }
  .feels button { display: grid; gap: 2px; padding: 12px 14px; border-radius: 12px; border: 1px solid var(--rule-2); text-align: left; font-size: 13px; color: var(--ink-3); }
  .feels b { font-weight: 400; font-size: 14px; color: var(--ink); }
  .feels [aria-checked="true"] { border-color: var(--accent-fill); background: var(--accent-soft); }
  .demo { position: relative; height: 26px; margin-bottom: 6px; border-radius: 13px; background: var(--sunk); overflow: hidden; }
  .demo i { position: absolute; top: 5px; left: 6px; width: 16px; height: 16px; border-radius: 50%; background: var(--accent-fill); transform: translateX(calc(100% * 0 + 60px)); }
  .demo i.go { animation: glide var(--d) var(--e) both; }
  @keyframes glide { from { transform: translateX(0) scale(.7); opacity: .4; } to { transform: translateX(60px) scale(1); opacity: 1; } }
  @media (max-width: 720px) { .feels { grid-template-columns: 1fr; } }
</style>
