<!--
  The floating Orb's whole window: the Orb with a state dot and, on hover, four controls on a
  gentle arc under it, like the sidebar's dock: Open OSCAR, Access, Mic and Quiet. A click
  steps a control to its next state; the one under the pointer grows and says its name and
  state. Click the Orb to open OSCAR, drag it to move, right-click for Open OSCAR,
  Preferences and Hide Orb. Everything chosen is done by the main window.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import Orb from "./Orb.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import { kick, shared, type Face } from "../lib/orb";
  import { ACCESS, MIC, access, mic, quietWords, type Act, type Look } from "../lib/quick.svelte";

  const desktop = "__TAURI_INTERNALS__" in window;
  let look = $state<Look>({ face: "idle", theme: "light", mic: "off", access: "secure", quiet: "", model: "", busy: false, reply: "", asking: false, shape: "" });
  let hover = $state(false);
  const quiet = $derived(look.quiet !== "");
  // The Archive's state dot: attention, error, offline or online.
  const dot: string = $derived(["approvals", "nudge", "concerned"].includes(look.face) ? "attention" : look.face === "error" ? "error" : look.face === "offline" ? "offline" : "online");
  const status: string = $derived(dot === "attention" ? "Review needed" : dot === "error" ? "Needs attention" : dot === "offline" ? "Offline" : look.busy ? "Working" : quiet ? quietWords(look.quiet) : "Ready");

  async function send(a: Act) {
    if (!desktop) return console.log("quick", a);
    const { emitTo } = await import("@tauri-apps/api/event");
    await emitTo("main", "oscar:quick", a);
  }
  async function call(cmd: string, args?: Record<string, unknown>) {
    if (!desktop) return console.log(cmd, args);
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke(cmd, args);
  }
  function apply(next: Look) {
    look = next;
    document.documentElement.dataset.theme = next.theme;
    document.documentElement.dataset.face = next.face;
    shared.set(next.face as Face);
    kick();
  }
  onMount(() => {
    document.documentElement.classList.add("floating");
    let stop = () => {};
    if (desktop) {
      void import("@tauri-apps/api/event").then(async ({ listen, emitTo }) => {
        stop = await listen<Look>("oscar:orb", (e) => apply(e.payload));
        await emitTo("main", "oscar:orb-hello");
      });
    } else {
      // A browser preview at the window's size, with a made-up state.
      const q = new URLSearchParams(location.search);
      apply({ ...look, theme: q.get("theme") ?? "light", mic: (q.get("mic") as Look["mic"]) ?? "off", access: (q.get("access") as Look["access"]) ?? "secure", quiet: q.has("quiet") ? new Date(Date.now() + 3600e3).toISOString() : "" });
      if (q.has("hover")) hover = true;
    }
    return () => stop();
  });

  // A click steps a control to its next state; the label under the pointer shows it.
  const after = <T,>(list: { id: T }[], now: T) => list[(list.findIndex((x) => x.id === now) + 1) % list.length]!.id;
  const more = () => call("orb_menu");

  // Click the Orb: OSCAR. Drag (past 5 px): move.
  let down: { x: number; y: number } | null = null;
  let dragged = false;
  function press(e: PointerEvent) {
    if (e.button === 0) (down = { x: e.clientX, y: e.clientY }), (dragged = false);
  }
  async function move(e: PointerEvent) {
    if (!down || !(e.buttons & 1) || Math.hypot(e.clientX - down.x, e.clientY - down.y) < 5) return;
    dragged = true;
    down = null;
    if (!desktop) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().startDragging();
  }
  function click(e: MouseEvent) {
    if (e.detail > 0 && dragged) return;
    void send({ do: "open" });
  }
  // Windows sends a leave when a click focuses this window; only a pointer really outside counts.
  function leave(e: PointerEvent) {
    if (e.clientX > 0 && e.clientY > 0 && e.clientX < innerWidth - 1 && e.clientY < innerHeight - 1) return;
    hover = false;
    near = null;
  }
  function menuKey(e: KeyboardEvent) {
    if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) (e.preventDefault(), void more());
  }

  // The controls on a gentle arc under the Orb, like the sidebar's dock: the one under the
  // pointer (or focus) grows and says its name and reading; the far ones step back.
  const W = 180;
  const arcY = (x: number) => 4 + 64 * ((x - 10) / 160) * (1 - (x - 10) / 160);
  type Spot = { label: string; reading: string; icon: IconName; on?: boolean; run: () => unknown };
  const spots = $derived<Spot[]>([
    { label: "Open OSCAR", reading: "", icon: "chat", run: () => send({ do: "open" }) },
    { label: "Access", reading: access(look.access).label, icon: access(look.access).icon, run: () => send({ do: "access", value: after(ACCESS, look.access) }) },
    { label: "Mic", reading: look.mic === "off" ? "off" : mic(look.mic).label, icon: mic(look.mic).icon, on: look.mic !== "off", run: () => send({ do: "mic", value: after(MIC, look.mic) }) },
    { label: "Quiet", reading: quiet ? quietWords(look.quiet) : "off", icon: "moon", on: quiet, run: () => send({ do: "quiet", value: quiet ? "off" : "hour" }) },
  ]);
  const xs = [34, 70, 110, 146];
  let near = $state<number | null>(null);
  const grow = (i: number) => (near === null ? 1 : ([1.4, 1.12][Math.abs(i - near)] ?? 0.9));
  const back = (i: number) => near !== null && Math.abs(i - near) > 1;
  const shown = $derived(near === null ? null : spots[near]);
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<main class="companion" class:hovered={hover} aria-label="OSCAR" onpointerenter={() => (hover = true)} onpointerleave={leave} oncontextmenu={(e) => (e.preventDefault(), void more())} onkeydown={menuKey}>
  <div class="area">
    <button class="orb" aria-label="Open OSCAR" title={status} onpointerdown={press} onpointermove={move} onpointerup={() => (down = null)} onclick={click}>
      <Orb size={72} />
    </button>
    <span class="dot {dot}" title={status}></span>
  </div>
  <span class="status" role="status">{status}</span>
  <div class="dock" role="toolbar" aria-label="Quick controls" onpointerleave={(e) => document.elementFromPoint(e.clientX, e.clientY)?.closest(".spot") || (near = null)}>
    <svg class="arc" viewBox="0 0 {W} 40" aria-hidden="true"><path d="M 10 4 Q 90 36 170 4" /></svg>
    {#each spots as s, i (s.label)}
      <button class="spot" class:back={back(i)} class:on={s.on} style:left="{xs[i]}px" style:top="{arcY(xs[i]!) - 15}px" style:--s={grow(i)} style:--i={Math.round(Math.abs(i - 1.5))} aria-label={s.reading ? `${s.label}: ${s.reading}` : s.label} onpointerenter={() => (near = i)} onfocus={() => (near = i)} onblur={() => (near = null)} onclick={() => s.run()}>
        <span class="face"><Icon name={s.icon} size={15} /></span>
      </button>
    {/each}
    <span class="name" aria-live="polite">{#if shown}{shown.label}{#if shown.reading}<span class="r">{shown.reading}</span>{/if}{/if}</span>
  </div>
</main>

<style>
  :global(html.floating), :global(html.floating body) { background: transparent !important; overflow: hidden; }
  /* The Archive companion's layout and motion, on OSCAR's theme tokens. */
  .companion { width: 180px; height: 150px; padding: 6px 0 0; display: flex; align-items: center; flex-direction: column; user-select: none; overflow: hidden; }
  .area { position: relative; width: 84px; height: 86px; display: grid; place-items: center; }
  .orb { position: relative; padding: 0; border: 0; border-radius: 50%; background: transparent; line-height: 0; cursor: pointer; z-index: 1; touch-action: none; }
  .dot { position: absolute; bottom: 15px; right: 14px; width: 6px; height: 6px; border-radius: 50%; background: #c5a26c; box-shadow: 0 0 0 2px var(--paper); pointer-events: none; z-index: 2; }
  .dot.online { background: #7eab95; }
  .dot.attention { background: #edc375; width: 8px; height: 8px; }
  .dot.error { background: #e5a188; }
  .status { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; }
  /* The dock: a faint arc under the Orb; on hover the controls rise onto it. */
  .dock { position: relative; width: 180px; height: 56px; margin-top: -2px; }
  .arc { position: absolute; left: 0; top: 0; width: 180px; height: 40px; overflow: visible; pointer-events: none; }
  .arc path { fill: none; stroke: var(--rule-2); stroke-width: 1; opacity: .7; transition: opacity 200ms; }
  /* Each button keeps a fixed hit area; only its face grows, so a grown neighbour never takes the pointer. */
  .spot { position: absolute; width: 30px; height: 30px; margin-left: -15px; display: grid; place-items: center; padding: 0; border: 0; background: none; color: var(--ink-2); cursor: pointer; pointer-events: none; }
  .face { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 50%; background: var(--raised); box-shadow: var(--shadow-pop); pointer-events: none; transform-origin: 50% 100%;
    opacity: 0; transform: translateY(6px) scale(.6);
    transition: transform 220ms cubic-bezier(.16, 1, .3, 1), opacity 150ms ease, filter 180ms ease, color 120ms; transition-delay: calc(var(--i) * 30ms); }
  .hovered .spot, .companion:has(:focus-visible) .spot { pointer-events: auto; }
  .hovered .face, .companion:has(:focus-visible) .face { opacity: 1; transform: scale(var(--s, 1)); }
  .hovered .spot.back .face { filter: blur(1px); opacity: .5; }
  .spot:hover, .spot:focus-visible { color: var(--ink); }
  .spot:hover .face { transition-delay: 0ms; }
  .spot.on { color: var(--blue); }
  /* The hovered control's name and state, as a small pill readable on any desktop. */
  .name { position: absolute; left: 50%; top: 38px; translate: -50% 0; display: flex; gap: 6px; padding: 0 8px; border-radius: 8px; background: var(--raised); box-shadow: var(--shadow-pop); font-size: 12px; line-height: 18px; color: var(--ink); white-space: nowrap; pointer-events: none; }
  .name:empty { display: none; }
  .name .r { font: 10.5px/18px "DM Mono", monospace; color: var(--ink-3); }
  .orb:focus-visible { outline: 2px solid var(--blue); outline-offset: 2px; }
  .spot:focus-visible { outline: none; }
  .spot:focus-visible .face { outline: 2px solid var(--blue); outline-offset: 1px; }
  @media (prefers-reduced-motion: reduce) { .companion *, .companion *::before, .companion *::after { transition: none !important; animation: none !important; } }
  @media (forced-colors: active) { .face { color: ButtonText; border: 1px solid ButtonText; } .dot { background: CanvasText; } }
</style>
