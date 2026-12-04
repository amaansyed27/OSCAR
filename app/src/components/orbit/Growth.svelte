<!--
  Growth: OSCAR's mind as a hologram (the prototype's B · Circuit), on real data. One trace per
  memory, seeded by its id so it never moves when others are added; one inner ring per learned
  pattern. Drag to turn it, hover a trace's node to read its memory, click to open it. Pulses run
  along the traces while OSCAR works; it dims when OSCAR is asleep or offline. The scrubber
  replays the real dates. Two looks for the owner to pick (options.growth): stage or panel.
-->
<script lang="ts">
  import { app, utc } from "../../lib/state.svelte";
  import type { Memory, YouItem } from "../../lib/types";
  import { options } from "../../lib/options.svelte";
  import { still } from "../../lib/motion";
  import ViewSwitch from "./ViewSwitch.svelte";

  type P3 = [number, number, number];
  let memories = $state<Memory[]>([]);
  let patterns = $state<YouItem[]>([]);
  let loaded = $state(false);
  $effect(() => {
    const load = () =>
      Promise.all([app.call("memories", { state: "active" }), app.call("you", null)])
        .then(([m, y]) => ((memories = m), (patterns = y.rhythms), (loaded = true)))
        .catch(() => (loaded = true));
    void load();
    const t = setInterval(load, 15000);
    return () => clearInterval(t);
  });

  const DAY = 86400000;
  const first = $derived(memories.length ? Math.min(...memories.map((m) => utc(m.created).getTime())) : Date.now());
  const span = $derived(Math.max(1, Math.ceil((Date.now() - first) / DAY)));
  /** Days from the first memory; null means today, so new memories show as they come. */
  let scrub = $state<number | null>(null);
  const day = $derived(scrub ?? span);
  const cutoff = $derived(first + day * DAY);
  const shown = $derived(memories.filter((m) => utc(m.created).getTime() <= cutoff));
  const lately = $derived([...memories].sort((a, b) => utc(b.created).getTime() - utc(a.created).getTime()).slice(0, 8));
  const date = (t: number) => new Date(t).toLocaleDateString(undefined, { day: "numeric", month: "short" });

  // ── Geometry, seeded per memory ──
  const rad = Math.PI / 180;
  const rng = (seed: number) => () => ((seed = (seed * 16807) % 2147483647), (seed - 1) / 2147483646);
  const sph = (lat: number, lon: number, r = 1): P3 => [r * Math.cos(lat) * Math.sin(lon), r * Math.sin(lat), r * Math.cos(lat) * Math.cos(lon)];
  const traces = new Map<number, { pts: P3[]; ph: number }>();
  function trace(id: number) {
    let t = traces.get(id);
    if (t) return t;
    const R = rng((id * 7919 + 13) % 2147483646 || 7);
    let lat = (R() * 150 - 75) * rad, lon = R() * 360 * rad, dir = R() < 0.5 ? 0 : 1;
    const pts: P3[] = [sph(lat, lon)];
    const n = 5 + Math.floor(R() * 16);
    for (let i = 0; i < n; i++) {
      if (R() < 0.32) dir = 1 - dir;
      const st = (2 + R() * 3) * rad * (R() < 0.5 ? -1 : 1);
      if (dir) lat = Math.max(-1.35, Math.min(1.35, lat + st));
      else lon += st;
      pts.push(sph(lat, lon));
    }
    traces.set(id, (t = { pts, ph: R() }));
    return t;
  }
  function ring(i: number) {
    const R = rng(i * 104729 + 31);
    const r = 0.3 + R() * 0.2, tilt = R() * Math.PI, rot = R() * Math.PI * 2, pts: P3[] = [];
    for (let k = 0; k <= 40; k++) {
      const a = (k / 40) * Math.PI * 2;
      const p: P3 = [Math.cos(a) * r, Math.sin(a) * r * Math.cos(tilt), Math.sin(a) * r * Math.sin(tilt)];
      pts.push([p[0] * Math.cos(rot) - p[2] * Math.sin(rot), p[1], p[0] * Math.sin(rot) + p[2] * Math.cos(rot)]);
    }
    return pts;
  }
  const rings = $derived(patterns.map((_, i) => ring(i)));
  const stars = (() => {
    const R = rng(7);
    return Array.from({ length: 160 }, () => ({ x: R(), y: R(), r: R() * 1.1 + 0.2, p: R() * 6 }));
  })();

  // ── Drawing ──
  let host: HTMLElement;
  let canvas: HTMLCanvasElement;
  let W = $state(0), H = $state(0);
  let ay = 0.4, ax = -0.32;
  let drag: { x: number; y: number; ay: number; ax: number; moved: boolean } | null = null;
  let nodes: { id: number; x: number; y: number }[] = [];
  let hover = $state<{ m: Memory; x: number; y: number } | null>(null);
  const byId = $derived(new Map(memories.map((m) => [m.id, m])));

  /** The theme's hologram tokens, read when the theme changes. */
  let tok = { line: "14 68 144", hot: "196 120 85", star: "14 68 144", glow: false };
  function readTokens() {
    const s = getComputedStyle(document.documentElement);
    tok = { line: s.getPropertyValue("--holo-line").trim(), hot: s.getPropertyValue("--holo-hot").trim(), star: s.getPropertyValue("--holo-star").trim(), glow: s.getPropertyValue("--holo-glow").trim() === "1" };
  }
  $effect(() => {
    void app.theme;
    requestAnimationFrame(readTokens);
  });

  $effect(() => {
    const ctx = canvas.getContext("2d")!;
    let raf = 0, last = performance.now();
    readTokens();
    const frame = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const dpr = devicePixelRatio || 1;
      if (canvas.width !== Math.round(W * dpr)) canvas.width = Math.round(W * dpr);
      if (canvas.height !== Math.round(H * dpr)) canvas.height = Math.round(H * dpr);
      const quiet = still(), busy = app.busy, face = app.face;
      const life = face === "offline" ? 0.35 : face === "asleep" ? 0.55 : 1;
      if (!drag && !quiet) ay += dt * (busy ? 0.22 : life < 1 ? 0.015 : 0.06);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, W, H);
      const cx = W / 2, cy = H / 2, S = Math.min(W, H) * 0.34;
      const ca = Math.cos(ay), sa = Math.sin(ay), cb = Math.cos(ax), sb = Math.sin(ax);
      const P = (p: P3): P3 => {
        const x = p[0] * ca + p[2] * sa, z = -p[0] * sa + p[2] * ca, y = p[1];
        const y2 = y * cb - z * sb, z2 = y * sb + z * cb, f = 3.2 / (3.2 - z2);
        return [cx + x * S * f, cy + y2 * S * f, z2];
      };
      const t = now / 1000;
      const rgba = (c: string, a: number) => `rgb(${c} / ${Math.max(0, Math.min(1, a))})`;
      for (const s of stars) {
        ctx.fillStyle = rgba(tok.star, (tok.glow ? 0.15 + 0.2 * Math.sin(t * 0.7 + s.p) : 0.12 + 0.06 * Math.sin(t * 0.7 + s.p)) * (quiet ? 1 : life));
        ctx.beginPath();
        ctx.arc(s.x * W, s.y * H, s.r, 0, 7);
        ctx.fill();
      }
      ctx.globalCompositeOperation = tok.glow ? "lighter" : "source-over";
      const line = (pts: P3[], w: number, a: number, c: string) => {
        ctx.beginPath();
        let za = 0;
        pts.forEach((p, i) => {
          const q = P(p);
          za += q[2];
          i ? ctx.lineTo(q[0], q[1]) : ctx.moveTo(q[0], q[1]);
        });
        ctx.strokeStyle = rgba(c, a * (0.18 + (0.82 * (za / pts.length + 1)) / 2) * life);
        ctx.lineWidth = w;
        ctx.stroke();
      };
      // The globe's edge, so a young mind with few traces still reads as one sphere.
      ctx.beginPath();
      ctx.arc(cx, cy, S * 1.02, 0, 7);
      ctx.strokeStyle = rgba(tok.line, (tok.glow ? 0.14 : 0.1) * life);
      ctx.lineWidth = 1;
      ctx.stroke();
      // Patterns: the inner rings.
      for (const r of rings) line(r, 0.9, tok.glow ? 0.55 : 0.45, tok.line);
      // Memories: one trace each; the newest week of the scrubbed day runs hot.
      const next: typeof nodes = [];
      for (const m of shown) {
        const k = trace(m.id), fresh = cutoff - utc(m.created).getTime() < 7 * DAY, picked = hover?.m.id === m.id;
        line(k.pts, picked ? 1.8 : tok.glow ? 0.9 : 1.2, picked ? 1 : tok.glow ? 0.65 : 0.75, fresh || picked ? tok.hot : tok.line);
        const end = P(k.pts[k.pts.length - 1]!);
        ctx.fillStyle = rgba(tok.hot, 0.8 * life * (0.3 + (0.7 * (end[2] + 1)) / 2));
        ctx.beginPath();
        ctx.arc(end[0], end[1], picked ? 3.2 : 1.8, 0, 7);
        ctx.fill();
        if (end[2] > -0.1) next.push({ id: m.id, x: end[0], y: end[1] });
        if (busy && !quiet) {
          const u = ((t * 0.5 + k.ph) % 1) * (k.pts.length - 1), q = P(k.pts[Math.floor(u)]!);
          if (q[2] > -0.2) {
            ctx.fillStyle = rgba(tok.hot, 0.95);
            ctx.beginPath();
            ctx.arc(q[0], q[1], 2.2, 0, 7);
            ctx.fill();
          }
        }
      }
      nodes = next;
      ctx.globalCompositeOperation = "source-over";
      if (!quiet || drag) raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    // Under reduced motion it draws once per change, not every frame.
    const redraw = () => (cancelAnimationFrame(raf), (raf = requestAnimationFrame(frame)));
    void [shown, rings, hover, W, H, app.busy, app.face, app.theme];
    redraw();
    return () => cancelAnimationFrame(raf);
  });

  function down(e: PointerEvent) {
    drag = { x: e.clientX, y: e.clientY, ay, ax, moved: false };
    canvas.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (drag) {
      const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
      if (Math.hypot(dx, dy) > 4) drag.moved = true;
      ay = drag.ay + dx * 0.006;
      ax = Math.max(-1.2, Math.min(1.2, drag.ax + dy * 0.006));
      if (still()) hover = hover ? null : hover;
      return;
    }
    const r = canvas.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
    let best: (typeof nodes)[number] | null = null, d = 10;
    for (const n of nodes) {
      const k = Math.hypot(n.x - x, n.y - y);
      if (k < d) ((d = k), (best = n));
    }
    const m = best && byId.get(best.id);
    hover = m && best ? { m, x: best.x, y: best.y } : null;
  }
  function up() {
    const clicked = drag && !drag.moved;
    drag = null;
    if (clicked && hover) app.openMemory(hover.m.id);
  }
</script>

<div class="growth {options.growth}">
  <section class="stage" class:dim={app.face === "asleep" || app.face === "offline"} bind:this={host} bind:clientWidth={W} bind:clientHeight={H}>
    <canvas bind:this={canvas} style:width="{W}px" style:height="{H}px" class:point={!!hover} onpointerdown={down} onpointermove={move} onpointerup={up} onpointerleave={() => !drag && (hover = null)} aria-label="OSCAR's growth: {shown.length} memories and {patterns.length} patterns. Drag to turn it."></canvas>
    <div class="top"><h1>Orbit</h1><ViewSwitch /></div>
    {#if hover}
      <div class="tip" style:left="{hover.x}px" style:top="{hover.y}px">
        <p>{hover.m.text}</p>
        <span class="mono">{date(utc(hover.m.created).getTime())} · click to open</span>
      </div>
    {/if}
    {#if loaded && !memories.length}
      <p class="empty">Nothing has grown yet. Every memory OSCAR keeps becomes a trace here.</p>
    {:else}
      <div class="hud">
        <span class="mono">{date(first)}</span>
        <input type="range" min="1" max={span} value={day} oninput={(e) => (scrub = +(e.target as HTMLInputElement).value >= span ? null : +(e.target as HTMLInputElement).value)} aria-label="Replay growth by day" />
        <span class="n mono">{scrub === null ? "today" : date(cutoff)} · {shown.length} {shown.length === 1 ? "memory" : "memories"} · {patterns.length} {patterns.length === 1 ? "pattern" : "patterns"}</span>
      </div>
    {/if}
  </section>
  {#if options.growth === "panel"}
    <aside class="lately">
      <h2>Lately grown</h2>
      <ul>
        {#each lately as m (m.id)}
          <li><button onclick={() => app.openMemory(m.id)} onmouseenter={() => (scrub = null)}><span>{m.text}</span><span class="mono">{date(utc(m.created).getTime())}</span></button></li>
        {/each}
      </ul>
      {#if patterns.length}
        <h2>Patterns</h2>
        <ul>{#each patterns as p (p.id)}<li class="pat">{p.text}</li>{/each}</ul>
      {/if}
    </aside>
  {/if}
</div>

<style>
  .growth { flex: 1; min-width: 0; display: flex; }
  .stage { position: relative; flex: 1; min-width: 0; overflow: hidden; background: var(--holo-bg); transition: opacity var(--mid) var(--ease); }
  .stage.dim { opacity: .82; }
  canvas { position: absolute; inset: 0; cursor: grab; touch-action: none; }
  canvas:active { cursor: grabbing; }
  canvas.point { cursor: pointer; }
  .top { position: absolute; top: 0; left: 0; right: 0; display: flex; align-items: center; gap: 10px; padding: 18px 24px; pointer-events: none; }
  .top :global(*) { pointer-events: auto; }
  h1 { margin: 0 6px 0 0; font-weight: 300; font-size: 24px; }
  .tip { position: absolute; transform: translate(14px, -50%); max-width: 300px; padding: 8px 11px; border-radius: 10px; background: var(--raised); box-shadow: var(--shadow-pop); pointer-events: none; z-index: 3; }
  .tip p { margin: 0 0 3px; font-size: 13.5px; line-height: 1.35; }
  .tip span { font-size: 11px; color: var(--ink-3); }
  .hud { position: absolute; left: 24px; right: 24px; bottom: 18px; display: flex; align-items: center; gap: 12px; font-size: 11.5px; color: var(--ink-3); }
  .hud input { flex: 1; max-width: 420px; accent-color: var(--accent-fill); }
  .hud .n { margin-left: auto; }
  .empty { position: absolute; left: 0; right: 0; bottom: 28px; text-align: center; color: var(--ink-3); font-size: 14px; }
  .lately { width: 320px; flex: none; padding: 22px 20px; border-left: 1px solid var(--rule); overflow: auto; }
  .lately h2 { margin: 0 0 8px; font-size: 12px; font-weight: 400; color: var(--ink-3); text-transform: uppercase; letter-spacing: .06em; }
  .lately ul { list-style: none; margin: 0 0 22px; padding: 0; display: grid; gap: 1px; }
  .lately button { display: grid; gap: 2px; width: 100%; padding: 7px 9px; border-radius: 9px; text-align: left; font-size: 13.5px; color: var(--ink); }
  .lately button:hover { background: var(--hover); }
  .lately button .mono, .pat { font-size: 11px; color: var(--ink-3); }
  .pat { padding: 5px 9px; font-size: 13px; color: var(--ink-2); }
</style>
