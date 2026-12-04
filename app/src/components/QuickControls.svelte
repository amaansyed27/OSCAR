<!--
  OSCAR's quick controls, as a ring around the Orb or as a small card. Each control shows what
  is true now; choosing sends one Act to the main window, which does it. Used by the floating
  Orb and by Settings → Companion.
-->
<script lang="ts">
  import Icon, { type IconName } from "./Icon.svelte";
  import { ACCESS, AUTOS, MIC, QUIET, VOICE_LATER, access, autoShort, mic, quietWords, type Act, type Look } from "../lib/quick.svelte";

  type Part = "mic" | "access" | "quiet" | "model" | "ask" | "open" | "hide";
  let {
    look,
    act,
    shape,
    parts = ["mic", "access", "quiet", "ask"],
    at = { x: 0, y: 0 },
    toward = -Math.PI / 2,
    radius = 82,
    step = (30 * Math.PI) / 180,
    labelled = false,
    box = { w: 460, h: 460 },
  }: {
    look: Look;
    act: (a: Act) => void;
    shape: "ring" | "card";
    parts?: Part[];
    /** Ring only: the Orb's centre, the way the ring opens, and the room it has. */
    at?: { x: number; y: number };
    toward?: number;
    radius?: number;
    /** Ring only: the angle between controls. */
    step?: number;
    /** Ring only: each control's reading under it, where there is room. */
    labelled?: boolean;
    box?: { w: number; h: number };
  } = $props();

  const quiet = $derived(look.quiet !== "");
  type Item = { id: Part; icon: IconName; label: string; reading: string; lit: boolean; warn?: boolean };
  const items = $derived<Item[]>(
    (
      [
        { id: "mic", icon: mic(look.mic).icon, label: "Mic", reading: mic(look.mic).label, lit: look.mic !== "off" },
        { id: "access", icon: access(look.access).icon, label: "Access", reading: access(look.access).label, lit: false, warn: look.access === "full" },
        { id: "quiet", icon: "moon", label: "Quiet", reading: quietWords(look.quiet), lit: quiet },
        { id: "model", icon: "spark", label: "Auto", reading: AUTOS.find((a) => a.id === look.model)?.label ?? "A model you chose", lit: autoShort(look.model) !== "" },
        { id: "ask", icon: "chat", label: "Ask", reading: "Ask OSCAR", lit: false },
        { id: "open", icon: "window", label: "Open", reading: "Open OSCAR", lit: false },
        { id: "hide", icon: "hide", label: "Hide", reading: "Hide the Orb", lit: false },
      ] satisfies Item[]
    ).filter((i) => parts.includes(i.id)),
  );
  const choicesOf = (id: Part) =>
    id === "mic" ? MIC.map((c) => ({ ...c, on: look.mic === c.id, go: () => act({ do: "mic", value: c.id }) }))
    : id === "access" ? ACCESS.map((c) => ({ ...c, on: look.access === c.id, go: () => act({ do: "access", value: c.id }) }))
    : id === "quiet" ? QUIET.map((c) => ({ ...c, on: c.id === "off" ? !quiet : false, go: () => act({ do: "quiet", value: c.id }) }))
    : id === "model" ? AUTOS.map((c) => ({ ...c, on: look.model === c.id, go: () => act({ do: "model", value: c.id }) }))
    : [];

  let chosen = $state<Part | null>(null);
  let text = $state("");
  function press(id: Part) {
    if (id === "open" || id === "hide") return act({ do: id });
    chosen = chosen === id ? null : id;
  }
  function ask(e: SubmitEvent) {
    e.preventDefault();
    if (!text.trim() || look.busy) return;
    act({ do: "ask", value: text });
    text = "";
  }

  // Ring geometry: items spread on an arc facing `toward`; a chosen item's choices on an outer arc.
  const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
  function spot(i: number, n: number, r: number, centre: number, gap = step) {
    const a = centre + (i - (n - 1) / 2) * gap;
    return { a, x: at.x + Math.cos(a) * r, y: at.y + Math.sin(a) * r };
  }
  // The text that goes with the ring: what the chosen control is, or the ask box.
  const note = $derived.by(() => {
    if (!chosen) return null;
    // Just past the fan, growing away from the Orb: the corner nearest the Orb sits there.
    const w = 236;
    const c = Math.cos(toward);
    const n = Math.sin(toward);
    const fx = clamp((1 - c * Math.SQRT2) / 2, 0, 1);
    const fy = clamp((1 - n * Math.SQRT2) / 2, 0, 1);
    return { x: clamp(at.x + c * (radius + 34), 6 + w * fx, box.w - 6 - w * (1 - fx)), y: at.y + n * (radius + 34), w, fx, fy };
  });
</script>

{#snippet askBox()}
  <form class="ask" onsubmit={ask}>
    <!-- svelte-ignore a11y_autofocus -->
    <input bind:value={text} placeholder="Ask OSCAR" aria-label="Ask OSCAR" autofocus />
    <button class="send" aria-label="Send" disabled={!text.trim() || look.busy}><Icon name="up" size={15} /></button>
  </form>
  {#if look.reply || look.asking}<p class="reply" aria-live="polite">{look.reply || "…"}</p>{/if}
{/snippet}

{#snippet choices(id: Part)}
  <div class="pills">{#each choicesOf(id) as c (c.id)}<button class="pill" class:on={c.on} class:warn={c.id === "full"} aria-pressed={c.on} title={c.label} onclick={c.go}>{labelled ? c.label : c.short}</button>{/each}</div>
  {#if id === "mic" && look.mic !== "off"}<span class="later2">{VOICE_LATER}</span>{/if}
{/snippet}

{#if shape === "ring"}
  <div class="ring" role="toolbar" aria-label="OSCAR's quick controls">
    {#each items as it, i (it.id)}
      {@const p = spot(i, items.length, radius, toward)}
      <button
        class="item"
        class:lit={it.lit}
        class:warn={it.warn}
        class:chosen={chosen === it.id}
        style:left="{p.x}px"
        style:top="{p.y}px"
        style:--from-x="{at.x - p.x}px"
        style:--from-y="{at.y - p.y}px"
        style:animation-delay="{i * 18}ms"
        aria-label="{it.label}: {it.reading}"
        aria-expanded={["mic", "access", "quiet", "model", "ask"].includes(it.id) ? chosen === it.id : undefined}
        data-tip={labelled ? undefined : it.reading}
        onclick={() => press(it.id)}
      >
        <Icon name={it.icon} size={17} />
        {#if it.id === "model" && it.lit}<small>{autoShort(look.model)[0]}</small>{/if}
        {#if labelled}<span class="cap">{it.reading}</span>{/if}
      </button>
    {/each}
    {#if chosen && labelled && chosen !== "ask"}
      <div class="below" style:top="{box.h + 4}px">{@render choices(chosen)}</div>
    {:else if chosen && note}
      <div class="note" style:left="{note.x}px" style:top="{note.y}px" style:width="{note.w}px" style:translate="{-note.fx * 100}% {-note.fy * 100}%">
        {#if chosen === "ask"}{@render askBox()}{:else}<b>{items.find((i) => i.id === chosen)?.reading}</b>{@render choices(chosen)}{/if}
      </div>
    {/if}
  </div>
{:else}
  <div class="card" role="group" aria-label="OSCAR's quick controls">
    {#if parts.includes("ask")}{@render askBox()}{/if}
    {#each items.filter((i) => ["mic", "access", "quiet", "model"].includes(i.id)) as it (it.id)}
      <div class="qline">
        <span class="what" class:warn={it.warn}><Icon name={it.icon} size={15} /><span>{it.reading}</span></span>
        <span class="chips" role="group" aria-label={it.label}>
          {#each choicesOf(it.id) as c (c.id)}
            <button aria-pressed={c.on} class:warn={c.id === "full"} title={c.label} onclick={c.go}>
              {#if it.id === "mic" || it.id === "access"}<Icon name={c.icon} size={15} />{:else}{c.short}{/if}
            </button>
          {/each}
        </span>
      </div>
      {#if it.id === "mic" && look.mic !== "off"}<p class="later">{VOICE_LATER}</p>{/if}
    {/each}
    {#if parts.includes("open") || parts.includes("hide")}
      <div class="foot">
        {#if parts.includes("open")}<button onclick={() => act({ do: "open" })}><Icon name="window" size={14} />Open OSCAR</button>{/if}
        {#if parts.includes("hide")}<button onclick={() => act({ do: "hide" })}><Icon name="hide" size={14} />Hide Orb</button>{/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .ring { position: absolute; inset: 0; pointer-events: none; }
  .ring > * { pointer-events: auto; }
  .item, .pill { position: absolute; transform: translate(-50%, -50%); display: grid; place-items: center; background: var(--raised); color: var(--ink-2); box-shadow: var(--shadow-pop); transition: background var(--fast) var(--ease), color var(--fast) var(--ease); }
  .item { width: 40px; height: 40px; border-radius: 50%; animation: out var(--mid) var(--arrive) both; }
  .item small { position: absolute; right: 2px; bottom: 0; font: 600 9.5px/1 "DM Mono", monospace; color: var(--blue); }
  .below { position: absolute; left: 50%; width: 440px; transform: translateX(-50%); display: grid; justify-items: center; gap: 6px; font-size: 12px; color: var(--ink-3); }
  .pills { display: flex; flex-wrap: wrap; justify-content: center; gap: 6px; }
  /* The control's state in words, on hover or focus. */
  .item[data-tip]::after { content: attr(data-tip); position: absolute; bottom: calc(100% + 6px); left: 50%; translate: -50% 2px; padding: 3px 8px; border-radius: 6px; background: var(--ink); color: var(--paper); font-size: 11.5px; white-space: nowrap; pointer-events: none; opacity: 0; transition: opacity var(--fast) var(--ease), translate var(--fast) var(--ease); }
  .item[data-tip]:hover::after, .item[data-tip]:focus-visible::after { opacity: 1; translate: -50% 0; transition-delay: 120ms; }
  .item.chosen[data-tip]::after { opacity: 0; }
  .cap { position: absolute; top: 46px; left: 50%; transform: translateX(-50%); font-size: 11.5px; color: var(--ink-3); white-space: nowrap; }
  .item:hover, .item.chosen { color: var(--ink); background: var(--hover); }
  .item.lit { color: var(--blue); }
  .item.warn, .pill.warn.on { color: var(--accent); }
  .note .pills { justify-content: flex-start; margin-top: 4px; }
  .note .pill, .below .pill { position: static; transform: none; box-shadow: none; background: var(--sunk); }
  .note .pill { min-width: 0; padding: 0 10px; }
  .note .pill.on, .below .pill.on { background: var(--accent-soft); }
  .later2 { color: var(--ink-3); font-size: 11.5px; }
  .pill { height: 30px; min-width: 62px; padding: 0 11px; border-radius: 15px; font-size: 12.5px; white-space: nowrap; animation: pop var(--fast) var(--arrive) both; }
  .pill.on { background: var(--accent-soft); color: var(--ink); }
  .pill:hover { color: var(--ink); }
  .note { position: absolute; display: grid; gap: 3px; padding: 8px 10px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); font-size: 12.5px; animation: pop var(--fast) var(--arrive) both; }
  .note b { font-weight: 400; color: var(--ink); }
  .note span { color: var(--ink-3); font-size: 11.5px; }
  @keyframes out { from { opacity: 0; transform: translate(calc(-50% + var(--from-x)), calc(-50% + var(--from-y))) scale(0.4); } }
  @keyframes pop { from { opacity: 0; scale: 0.9; } }

  .card { display: grid; gap: 6px; }
  .ask { display: flex; align-items: center; gap: 4px; height: 36px; padding: 0 4px 0 11px; border-radius: 10px; background: var(--sunk); }
  .ask input { flex: 1; min-width: 0; border: 0; background: none; color: var(--ink); font: inherit; font-size: 13.5px; outline: none; }
  .ask input::placeholder { color: var(--ink-3); }
  .send { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 8px; background: var(--ink); color: var(--paper); }
  .send:disabled { background: var(--rule); color: var(--ink-3); }
  .reply { margin: 2px 2px 4px; max-height: 96px; overflow: hidden auto; overflow-wrap: anywhere; scrollbar-width: thin; font-size: 13px; line-height: 1.45; color: var(--ink-2); white-space: pre-wrap; }
  .qline { display: flex; align-items: center; justify-content: space-between; gap: 10px; min-height: 34px; }
  .what { display: flex; align-items: center; gap: 8px; min-width: 0; font-size: 13px; color: var(--ink); }
  .what span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .what :global(.icon) { color: var(--ink-3); flex: none; }
  .what.warn, .what.warn :global(.icon) { color: var(--accent); }
  .chips { display: flex; gap: 2px; padding: 2px; border-radius: 9px; background: var(--sunk); }
  .chips button { display: grid; place-items: center; white-space: nowrap; height: 26px; min-width: 30px; padding: 0 7px; border-radius: 7px; color: var(--ink-3); font-size: 12px; transition: background var(--fast) var(--ease), color var(--fast) var(--ease); }
  .chips button:hover { color: var(--ink); }
  .chips [aria-pressed="true"] { background: var(--raised); color: var(--ink); box-shadow: 0 1px 2px rgb(0 0 0 / 0.12); }
  .chips [aria-pressed="true"].warn { color: var(--accent); }
  .later { margin: -4px 0 2px 23px; font-size: 11.5px; color: var(--ink-3); }
  .foot { display: flex; justify-content: space-between; margin-top: 4px; padding-top: 8px; border-top: 1px solid var(--rule); }
  .foot button { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 8px; border-radius: 7px; color: var(--ink-2); font-size: 12.5px; }
  .foot button:hover { background: var(--hover); color: var(--ink); }
</style>
