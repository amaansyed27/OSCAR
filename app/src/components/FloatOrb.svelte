<!--
  The floating Orb's whole window, after the Archive OSCAR's companion: the Orb, and under it
  a small handle that grows into a toolbar on hover or focus (mic, access, quiet, ask). Each
  control opens a native menu ticked at what is true now; Ask turns the toolbar into a text
  field and OSCAR answers in a bubble above the Orb. Click the Orb to open OSCAR, drag it to
  move, right-click for Open OSCAR and Hide Orb. Everything chosen is done by the main window.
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
  let asking = $state(false);
  let text = $state("");
  // The Orb's centre in the window: fixed while compact, wherever the grown window puts it while asking.
  let at = $state({ x: 74, y: 62 });
  let box = $state({ w: 148, h: 164 });
  const quiet = $derived(look.quiet !== "");

  async function send(a: Act) {
    if (!desktop) return console.log("quick", a);
    const { emitTo } = await import("@tauri-apps/api/event");
    await emitTo("main", "oscar:quick", a);
  }
  async function call<T>(cmd: string, args?: Record<string, unknown>) {
    if (!desktop) return console.log(cmd, args) as T;
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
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
    const keys = (e: KeyboardEvent) => e.key === "Escape" && stopAsking();
    addEventListener("keydown", keys);
    const blur = () => asking && !text && stopAsking();
    addEventListener("blur", blur);
    let stop = () => {};
    if (desktop) {
      void import("@tauri-apps/api/event").then(async ({ listen, emitTo }) => {
        stop = await listen<Look>("oscar:orb", (e) => apply(e.payload));
        await emitTo("main", "oscar:orb-hello");
      });
    } else {
      // A browser preview at the window's size, with a made-up state.
      const q = new URLSearchParams(location.search);
      apply({ ...look, theme: q.get("theme") ?? "light", mic: (q.get("mic") as Look["mic"]) ?? "off", access: (q.get("access") as Look["access"]) ?? "secure", quiet: q.has("quiet") ? new Date(Date.now() + 3600e3).toISOString() : "", reply: q.get("reply") ?? "" });
      if (q.has("hover")) hover = true;
      if (q.has("ask")) void startAsking();
    }
    return () => (stop(), removeEventListener("keydown", keys), removeEventListener("blur", blur));
  });

  // Ask: the window grows around the Orb for the bubble and the field, and shrinks back after.
  async function startAsking() {
    if (asking) return;
    if (desktop) {
      // Centred 80 px above the Orb, so the bubble above it gets most of the room.
      const [x, y] = await call<[number, number]>("orb_room", { w: 280, h: 340, cx: at.x, cy: at.y - 80 });
      at = { x, y: y + 80 };
    } else at = { x: innerWidth / 2, y: innerHeight - 102 };
    box = { w: innerWidth, h: innerHeight };
    asking = true;
  }
  async function stopAsking() {
    if (!asking) return;
    asking = false;
    text = "";
    // Back to the companion's size with the Orb where it was (its centre is 20 px above the window's).
    if (desktop) await call("orb_room", { w: 148, h: 164, cx: at.x, cy: at.y + 20 });
    at = { x: 74, y: 62 };
    box = { w: 148, h: 164 };
  }
  function ask(e: SubmitEvent) {
    e.preventDefault();
    if (!text.trim() || look.busy) return;
    void send({ do: "ask", value: text });
    text = "";
  }
  const choices = (kind: "mic" | "access" | "quiet") =>
    call("orb_choices", {
      kind,
      now: kind === "mic" ? look.mic : kind === "access" ? look.access : quiet ? "" : "off",
      title: kind === "mic" ? mic(look.mic).label : kind === "access" ? access(look.access).label : quietWords(look.quiet),
    });

  // Click the Orb: OSCAR. Drag (past 5 px): move. Right-click: Open OSCAR and Hide Orb.
  let down: { x: number; y: number } | null = null;
  function press(e: PointerEvent) {
    if (e.button === 0) down = { x: e.screenX, y: e.screenY };
  }
  async function move(e: PointerEvent) {
    if (!down || Math.hypot(e.screenX - down.x, e.screenY - down.y) < 5) return;
    down = null;
    if (!desktop) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().startDragging();
  }
  function release() {
    if (!down) return;
    down = null;
    void send({ do: "open" });
  }
  function menu(e: MouseEvent) {
    e.preventDefault();
    down = null;
    void call("orb_menu");
  }
</script>

<main class="companion" class:open={hover || asking} aria-label="OSCAR" onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)} oncontextmenu={menu}>
  {#if asking && (look.reply || look.asking)}
    <p class="bubble" aria-live="polite" style:left="{Math.max(8, Math.min(box.w - 248, at.x - 120))}px" style:bottom="{box.h - at.y + 52}px">{look.reply || "…"}</p>
  {/if}
  <button class="orb" style:left="{at.x}px" style:top="{at.y}px" aria-label="Open OSCAR" onpointerdown={press} onpointermove={move} onpointerup={release}>
    <Orb size={92} />
  </button>
  <div class="toolbar" class:asking style:left="{at.x}px" style:top="{at.y + 54}px">
    {#if asking}
      <form class="ask" onsubmit={ask}>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={text} placeholder="Ask OSCAR" aria-label="Ask OSCAR" autofocus />
        <button aria-label="Send" disabled={!text.trim() || look.busy}><Icon name="up" size={15} /></button>
      </form>
    {:else}
      <span class="handle"></span>
      <div class="row" role="toolbar" aria-label="Quick controls">
        <button class:on={look.mic !== "off"} aria-label="Mic: {mic(look.mic).label}" title="Mic · {mic(look.mic).label}" onclick={() => choices("mic")}><Icon name={mic(look.mic).icon} size={16} /></button>
        <button class:warn={look.access === "full"} aria-label="Access: {access(look.access).label}" title="Access · {access(look.access).label}" onclick={() => choices("access")}><Icon name={access(look.access).icon} size={16} /></button>
        <button class:on={quiet} aria-label="Quiet: {quietWords(look.quiet)}" title={quietWords(look.quiet)} onclick={() => choices("quiet")}><Icon name="moon" size={16} /></button>
        <button aria-label="Ask OSCAR" title="Ask OSCAR" onclick={startAsking}><Icon name="chat" size={16} /></button>
      </div>
    {/if}
  </div>
</main>

<style>
  :global(html.floating), :global(html.floating body) { background: transparent !important; overflow: hidden; }
  .companion { position: fixed; inset: 0; user-select: none; }
  .orb { position: absolute; translate: -50% -50%; display: grid; place-items: center; width: 100px; height: 100px; border-radius: 50%; cursor: pointer; touch-action: none; }
  /* The Archive companion's toolbar: a small handle that grows into the row of controls. */
  .toolbar { position: absolute; translate: -50% 0; display: flex; align-items: center; justify-content: center; width: 26px; height: 7px; border-radius: 5px; background: var(--rule); overflow: hidden; transition: width 260ms cubic-bezier(.16, 1, .3, 1), height 240ms cubic-bezier(.16, 1, .3, 1), border-radius 200ms, background 180ms, box-shadow 200ms; }
  .open .toolbar { width: 128px; height: 36px; border-radius: 9px; background: var(--raised); box-shadow: var(--shadow-pop); }
  .open .toolbar.asking { width: 240px; }
  .handle { position: absolute; width: 24px; height: 7px; transition: opacity 100ms; }
  .open .handle { opacity: 0; }
  .row { display: flex; align-items: center; gap: 2px; padding: 4px; opacity: 0; transform: translateY(5px) scale(.92); transition: opacity 130ms ease, transform 220ms cubic-bezier(.16, 1, .3, 1); pointer-events: none; flex-shrink: 0; }
  .open .row { opacity: 1; transform: none; pointer-events: auto; transition-delay: 45ms; }
  .row button { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 6px; color: var(--ink-2); transition: background 120ms, color 120ms, transform 160ms ease; }
  .row button:hover { background: var(--hover); color: var(--ink); transform: translateY(-1px); }
  .row button.on { color: var(--blue); }
  .row button.warn { color: var(--accent); }
  .ask { display: flex; align-items: center; gap: 4px; width: 100%; padding: 0 4px 0 10px; }
  .ask input { flex: 1; min-width: 0; border: 0; background: none; color: var(--ink); font: inherit; font-size: 13px; outline: none; }
  .ask input::placeholder { color: var(--ink-3); }
  .ask button { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 7px; background: var(--ink); color: var(--paper); }
  .ask button:disabled { background: var(--rule); color: var(--ink-3); }
  .bubble { position: absolute; width: 240px; max-height: 150px; margin: 0; padding: 9px 11px; overflow: hidden auto; overflow-wrap: anywhere; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); color: var(--ink); font-size: 13px; line-height: 1.45; scrollbar-width: thin; animation: rise 180ms cubic-bezier(.16, 1, .3, 1) both; }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } }
  @media (prefers-reduced-motion: reduce) { .companion *, .companion *::before, .companion *::after { transition: none !important; animation: none !important; } }
</style>
