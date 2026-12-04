<!--
  The floating Orb's whole window: the Orb on a transparent ground. It shows the face the
  main window sends, with the same physics, so both move together. Drag to move it; a click
  (no drag) brings OSCAR forward.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import Orb from "./Orb.svelte";
  import { kick, shared, type Face } from "../lib/orb";

  let down: { x: number; y: number } | null = null;
  onMount(() => {
    document.documentElement.classList.add("floating");
    let stop = () => {};
    void import("@tauri-apps/api/event").then(async ({ listen, emitTo }) => {
      stop = await listen<{ face: Face; theme: string }>("oscar:orb", (e) => {
        document.documentElement.dataset.theme = e.payload.theme;
        document.documentElement.dataset.face = e.payload.face;
        shared.set(e.payload.face);
        kick();
      });
      await emitTo("main", "oscar:orb-hello");
    });
    return () => stop();
  });
  async function press(e: PointerEvent) {
    down = { x: e.screenX, y: e.screenY };
  }
  async function move(e: PointerEvent) {
    if (!down || Math.hypot(e.screenX - down.x, e.screenY - down.y) < 4) return;
    down = null;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().startDragging();
  }
  async function release() {
    if (!down) return;
    down = null;
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("orb_click");
  }
</script>

<button class="float" aria-label="Open OSCAR" onpointerdown={press} onpointermove={move} onpointerup={release}>
  <Orb size={64} />
</button>

<style>
  :global(html.floating), :global(html.floating body) { background: transparent !important; overflow: hidden; }
  .float { display: grid; place-items: center; width: 100vw; height: 100vh; cursor: grab; touch-action: none; }
  .float:active { cursor: grabbing; }
</style>
