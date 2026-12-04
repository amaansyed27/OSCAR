<!--
  The floating Orb's whole window: the Orb on a transparent ground, with OSCAR's face, its mic
  mode and quiet as small marks. Opening it shows the quick controls (ring, card, or a ring on
  press-and-hold, while picks are open); the window grows around the Orb and shrinks back.
  Drag to move. Everything chosen here is done by the main window.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import Orb from "./Orb.svelte";
  import Icon from "./Icon.svelte";
  import QuickControls from "./QuickControls.svelte";
  import { kick, shared, type Face } from "../lib/orb";
  import { mic, type Act, type Look } from "../lib/quick.svelte";

  const desktop = "__TAURI_INTERNALS__" in window;
  const SMALL = 84;
  let look = $state<Look>({ face: "idle", theme: "light", mic: "off", access: "secure", quiet: "", model: "", busy: false, reply: "", asking: false, shape: "ring" });
  let open = $state(false);
  let at = $state({ x: SMALL / 2, y: SMALL / 2 });
  let box = $state({ w: SMALL, h: SMALL });
  const shape = $derived(look.shape === "card" ? "card" : "ring");
  // The way the controls open: from the Orb toward the middle of the room it has.
  const toward = $derived(Math.hypot(box.w / 2 - at.x, box.h / 2 - at.y) < 12 ? -Math.PI / 2 : Math.atan2(box.h / 2 - at.y, box.w / 2 - at.x));

  async function send(a: Act) {
    if (!desktop) return console.log("quick", a);
    const { emitTo } = await import("@tauri-apps/api/event");
    await emitTo("main", "oscar:quick", a);
    if (a.do === "open" || a.do === "hide") void close();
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
    const center = () => !open && (at = { x: innerWidth / 2, y: innerHeight / 2 }, box = { w: innerWidth, h: innerHeight });
    center();
    addEventListener("resize", center);
    const keys = (e: KeyboardEvent) => e.key === "Escape" && close();
    addEventListener("keydown", keys);
    const blur = () => open && close();
    addEventListener("blur", blur);
    let stop = () => {};
    if (desktop) {
      void import("@tauri-apps/api/event").then(async ({ listen, emitTo }) => {
        stop = await listen<Look>("oscar:orb", (e) => apply(e.payload));
        await emitTo("main", "oscar:orb-hello");
      });
    } else {
      // A browser preview: the same window at the size it is given, with a made-up state.
      const q = new URLSearchParams(location.search);
      apply({ ...look, theme: q.get("theme") ?? "light", shape: q.get("shape") ?? "ring", mic: (q.get("mic") as Look["mic"]) ?? "wake", quiet: q.has("quiet") ? new Date(Date.now() + 3600e3).toISOString() : "", model: "auto:free", reply: q.get("reply") ?? "" });
      if (q.has("open")) void openUp();
    }
    return () => (stop(), removeEventListener("resize", center), removeEventListener("keydown", keys), removeEventListener("blur", blur));
  });

  async function room(w: number, h: number) {
    if (!desktop) {
      // The preview keeps its window; the Orb sits near the bottom right, as on a desktop.
      box = { w: innerWidth, h: innerHeight };
      at = w > SMALL ? { x: innerWidth - 70, y: innerHeight - 70 } : { x: innerWidth / 2, y: innerHeight / 2 };
      return;
    }
    const { invoke } = await import("@tauri-apps/api/core");
    const [x, y] = await invoke<[number, number]>("orb_room", { w, h, cx: at.x, cy: at.y });
    at = { x, y };
    box = { w: innerWidth, h: innerHeight };
  }
  async function openUp() {
    if (open) return;
    await room(shape === "card" ? 380 : 480, shape === "card" ? 480 : 480);
    open = true;
  }
  async function close() {
    if (!open) return;
    open = false;
    await room(SMALL, SMALL);
  }

  // Click: the controls (ring, card) or OSCAR itself (hold). Hold: the ring (hold). Drag: move.
  let down: { x: number; y: number; t: ReturnType<typeof setTimeout> | undefined } | null = null;
  function press(e: PointerEvent) {
    const t = look.shape === "hold" && !open ? setTimeout(() => ((down = null), void openUp()), 380) : undefined;
    down = { x: e.screenX, y: e.screenY, t };
  }
  async function move(e: PointerEvent) {
    if (!down || Math.hypot(e.screenX - down.x, e.screenY - down.y) < 4) return;
    clearTimeout(down.t);
    down = null;
    if (!desktop) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().startDragging();
  }
  function release() {
    if (!down) return;
    clearTimeout(down.t);
    down = null;
    if (open) return void close();
    if (look.shape === "hold") return void send({ do: "open" });
    void openUp();
  }
  // The card sits on the side of the Orb with room, inside the window.
  const card = $derived({ left: Math.max(8, Math.min(box.w - 348, at.x - 170)), above: at.y > box.h / 2 });
</script>

<button
  class="float"
  class:full={look.access === "full"}
  style:left="{at.x}px"
  style:top="{at.y}px"
  aria-label={open ? "Close the quick controls" : look.shape === "hold" ? "Open OSCAR (hold for quick controls)" : "OSCAR's quick controls"}
  aria-expanded={open}
  onpointerdown={press}
  onpointermove={move}
  onpointerup={release}
>
  <Orb size={64} />
  {#if look.mic !== "off"}<span class="mark mic" title={mic(look.mic).label}><Icon name={mic(look.mic).icon} size={11} /></span>{/if}
  {#if look.quiet !== ""}<span class="mark quiet" title="Quiet"><Icon name="moon" size={11} /></span>{/if}
</button>

{#if open}
  {#if shape === "ring"}
    <QuickControls {look} act={send} shape="ring" {at} {toward} radius={124} step={(19 * Math.PI) / 180} {box} />
  {:else}
    <div class="panel" style:left="{card.left}px" style:top={card.above ? "auto" : `${at.y + 44}px`} style:bottom={card.above ? `${box.h - at.y + 44}px` : "auto"}>
      <QuickControls {look} act={send} shape="card" />
    </div>
  {/if}
{/if}

<style>
  :global(html.floating), :global(html.floating body) { background: transparent !important; overflow: hidden; }
  .float { position: absolute; transform: translate(-50%, -50%); display: grid; place-items: center; width: 72px; height: 72px; border-radius: 50%; cursor: grab; touch-action: none; }
  .float:active { cursor: grabbing; }
  .float.full::after { content: ""; position: absolute; inset: 2px; border-radius: 50%; border: 2px solid var(--accent); pointer-events: none; }
  .mark { position: absolute; display: grid; place-items: center; width: 20px; height: 20px; border-radius: 50%; background: var(--raised); color: var(--blue); box-shadow: var(--shadow-pop); pointer-events: none; }
  .mark.mic { right: 0; bottom: 2px; }
  .mark.quiet { right: 0; top: 2px; color: var(--ink-2); }
  .panel { position: absolute; width: 340px; padding: 10px; border-radius: 14px; background: var(--raised); box-shadow: var(--shadow-pop); animation: pop var(--mid) var(--arrive) both; }
  @keyframes pop { from { opacity: 0; transform: translateY(6px) scale(0.98); } }
</style>
