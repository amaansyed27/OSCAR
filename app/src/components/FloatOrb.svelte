<!--
  The floating Orb's whole window, as the Archive OSCAR's companion: the Orb with a state dot,
  and under it a small handle that grows on hover or focus into a row of five icons: Open,
  Access and Mic (native menus ticked at what is true now), Voice (not here yet) and More (the
  same menu as a right-click: Open OSCAR, Preferences, Quiet, Hide Orb). Click the Orb to open
  OSCAR, drag it to move. Everything chosen is done by the main window.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import Orb from "./Orb.svelte";
  import Icon from "./Icon.svelte";
  import { kick, shared, type Face } from "../lib/orb";
  import { access, mic, quietWords, type Act, type Look } from "../lib/quick.svelte";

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

  const choices = (kind: "mic" | "access") => call("orb_choices", { kind, now: kind === "mic" ? look.mic : look.access });
  const more = () => call("orb_menu", { quiet });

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
  function menuKey(e: KeyboardEvent) {
    if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) (e.preventDefault(), void more());
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<main class="companion" class:hovered={hover} aria-label="OSCAR" onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)} oncontextmenu={(e) => (e.preventDefault(), void more())} onkeydown={menuKey}>
  <div class="area">
    <button class="orb" aria-label="Open OSCAR" title={status} onpointerdown={press} onpointermove={move} onpointerup={() => (down = null)} onclick={click}>
      <Orb size={72} />
    </button>
    <span class="dot {dot}" title={status}></span>
  </div>
  <span class="status" role="status">{status}</span>
  <div class="toolbar" aria-label="Quick controls">
    <span class="handle"></span>
    <div class="row">
      <button aria-label="Open OSCAR" title="Open OSCAR" onclick={() => send({ do: "open" })}><Icon name="chat" size={14} /></button>
      <button aria-label="Access: {access(look.access).label}" title="Access · {access(look.access).label}" onclick={() => choices("access")}><Icon name={access(look.access).icon} size={14} /></button>
      <button aria-label="Mic: {mic(look.mic).label}" aria-pressed={look.mic !== "off"} title="Mic · {mic(look.mic).label}" onclick={() => choices("mic")}><Icon name={mic(look.mic).icon} size={14} /></button>
      <span title="Voice isn't available yet"><button aria-label="Use voice" disabled><Icon name="mic" size={14} /></button></span>
      <button aria-label="More" title="More · right-click" onclick={more}><Icon name="more" size={14} /></button>
    </div>
  </div>
</main>

<style>
  :global(html.floating), :global(html.floating body) { background: transparent !important; overflow: hidden; }
  /* The Archive companion's layout and motion, on OSCAR's theme tokens. */
  .companion { width: 136px; height: 136px; padding: 6px 6px 4px; display: flex; align-items: center; flex-direction: column; user-select: none; overflow: hidden; }
  .area { position: relative; width: 84px; height: 86px; display: grid; place-items: center; }
  .orb { position: relative; padding: 0; border: 0; border-radius: 50%; background: transparent; line-height: 0; cursor: pointer; z-index: 1; touch-action: none; }
  .dot { position: absolute; bottom: 6px; right: 8px; width: 6px; height: 6px; border-radius: 50%; background: #c5a26c; box-shadow: 0 0 0 2px var(--paper); pointer-events: none; z-index: 2; }
  .dot.online { background: #7eab95; }
  .dot.attention { background: #edc375; width: 8px; height: 8px; }
  .dot.error { background: #e5a188; }
  .status { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; }
  .toolbar { position: relative; display: flex; align-items: center; justify-content: center; margin-top: 4px; width: 22px; height: 6px; border-radius: 4px; background: var(--rule); overflow: hidden; transform-origin: center; transition: width 260ms cubic-bezier(.16, 1, .3, 1), height 240ms cubic-bezier(.16, 1, .3, 1), border-radius 200ms, background 180ms, box-shadow 200ms; }
  .handle { position: absolute; width: 20px; height: 6px; opacity: 1; transition: opacity 100ms; }
  .row { display: flex; align-items: center; gap: 1px; padding: 3px; opacity: 0; transform: translateY(5px) scale(.92); transition: opacity 130ms ease, transform 220ms cubic-bezier(.16, 1, .3, 1); pointer-events: none; flex-shrink: 0; }
  .hovered .toolbar, .companion:has(:focus-visible) .toolbar { width: 110px; height: 30px; border-radius: 8px; background: var(--raised); box-shadow: var(--shadow-pop); }
  .hovered .row, .companion:has(:focus-visible) .row { opacity: 1; transform: none; pointer-events: auto; transition-delay: 45ms; }
  .hovered .handle, .companion:has(:focus-visible) .handle { opacity: 0; pointer-events: none; }
  .row button { display: grid; place-items: center; width: 20px; height: 24px; min-height: 24px; padding: 0; border: 0; border-radius: 5px; color: var(--ink-2); background: transparent; cursor: pointer; transition: background 120ms, color 120ms, transform 160ms ease; }
  .row button:hover:not(:disabled) { background: var(--hover); color: var(--ink); transform: translateY(-1px); }
  .row button:active:not(:disabled) { transform: none; }
  .row button[aria-pressed="true"] { color: var(--blue); }
  .row button:disabled { color: var(--ink-3); cursor: default; opacity: .55; }
  .companion button:focus-visible { outline: 2px solid var(--blue); outline-offset: 2px; }
  @media (prefers-reduced-motion: reduce) { .companion *, .companion *::before, .companion *::after { transition: none !important; animation: none !important; } }
  @media (forced-colors: active) { .toolbar { background: Canvas; border: 1px solid ButtonText; } .row button { color: ButtonText; } .dot { background: CanvasText; } }
</style>
