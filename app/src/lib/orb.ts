// The Orb's motion: one pose, sprung toward the face for OSCAR's real state, drawn by every
// Orb body in the window (the rail, the Growth core, the floating Orb's own window gets the
// same face by event and runs the same physics, so they move together).
// Under reduced motion every face is fully still: the pose snaps and nothing loops.
import { still } from "./motion";

export type Face =
  | "idle" | "listening" | "thinking" | "working" | "writing" | "speaking"
  | "pleased" | "curious" | "concerned" | "unsure"
  | "nudge" | "limit" | "offline" | "error" | "asleep";

export const FACES: { id: Face; label: string; group: string; why: string }[] = [
  { id: "idle", group: "Talking", label: "Resting", why: "Rests, blinks now and then, follows your cursor." },
  { id: "listening", group: "Talking", label: "Listening", why: "You're typing: it turns toward you." },
  { id: "thinking", group: "Talking", label: "Thinking", why: "The sun takes a lap round the planet as it works it out." },
  { id: "working", group: "Talking", label: "Using a tool", why: "Looks down at the work with a small nod." },
  { id: "writing", group: "Talking", label: "Writing", why: "Reads along the line it's writing." },
  { id: "speaking", group: "Talking", label: "Speaking", why: "Voice comes in Slice 13." },
  { id: "pleased", group: "Feeling", label: "Pleased", why: "A reply landed: one small hop, a warm glow." },
  { id: "curious", group: "Feeling", label: "Asking", why: "It needs your answer before it acts." },
  { id: "concerned", group: "Feeling", label: "Concerned", why: "Something of yours stopped and needs you." },
  { id: "unsure", group: "Feeling", label: "Unsure", why: "A step didn't work; it's working around it." },
  { id: "nudge", group: "Its world", label: "Wants to talk", why: "It spoke first. The sun peeks up until you look." },
  { id: "limit", group: "Its world", label: "Waiting out a limit", why: "A free limit was hit. Settles low and waits." },
  { id: "offline", group: "Its world", label: "Provider down", why: "It can't reach a model: the sun sets." },
  { id: "error", group: "Its world", label: "Something broke", why: "One shake, then rests off-centre." },
  { id: "asleep", group: "Its world", label: "Asleep", why: "Late, and you've gone. Eyes closed." },
];

export interface Pose {
  fx: number; fy: number; tilt: number; rot: number; set: number; dim: number; glow: number; scale: number;
  lo: number; lc: number; lr: number; lt: number; ro: number; rc: number; rr: number; rt: number; gx: number; gy: number;
}
const P0: Pose = { fx: 0, fy: 0, tilt: 0, rot: 0, set: 0, dim: 0, glow: 0, scale: 1, lo: 1, lc: 1, lr: 1, lt: 0, ro: 0, rc: 1, rr: 1, rt: 0, gx: 0, gy: 0 };
const POSES: Record<Face, Partial<Pose>> = {
  idle: {},
  listening: { fx: 10, fy: 12, ro: 0.75, rr: 0.9, gx: 4, gy: 4 },
  thinking: { gx: -6, gy: -10, ro: 0.55, rr: 0.9 },
  working: { fx: -8, fy: 16, lo: 0.62, ro: 0.5, rr: 0.9, gy: 8 },
  writing: { fx: -4, fy: 4, lo: 0.8, ro: 0.6, rr: 0.9, gy: 4 },
  speaking: { ro: 0.8, rr: 0.92, fy: -4 },
  pleased: { lo: 0, lc: 1, ro: 0, rc: 1, fy: -8, glow: 0.45 },
  curious: { lr: 1.16, ro: 0.7, rr: 0.82, tilt: 10, fx: 6, fy: -8, gx: 4, gy: -4 },
  concerned: { lo: 0.55, lt: 14, ro: 0.55, rr: 0.95, rt: -14, fy: 12, gy: 6 },
  unsure: { lo: 0.8, lr: 0.9, ro: 0.28, rr: 1, tilt: -7, gx: -10, gy: 2 },
  limit: { fx: -6, fy: 20, lo: 0.45, ro: 0.45, rr: 0.95, gy: 6 },
  offline: { set: 0.78, dim: 0.55, lo: 0.3, lc: -0.4, ro: 0.3, rc: -0.4 },
  error: { fx: -14, fy: 6, lo: 0.55, lt: 12, ro: 0.5, rt: -12, gy: 4 },
  asleep: { lo: 0, lc: -1, ro: 0, rc: -1, fy: 24, dim: 0.3 },
  nudge: { ro: 0.85, rr: 0.95, fy: -14, glow: 0.35, gx: 6, gy: -2 },
};
const KEYS = Object.keys(P0) as (keyof Pose)[];
const BLINKY: Face[] = ["idle", "listening", "curious", "speaking", "limit", "unsure", "nudge"];
const ATTENTIVE: Face[] = ["idle", "listening", "curious", "nudge"];

/** One Orb's moving pose. Bodies that share a face share one of these. */
export class OrbMotion {
  face: Face = "idle";
  cur: Pose = { ...P0 };
  vel = Object.fromEntries(KEYS.map((k) => [k, 0])) as unknown as Pose;
  target: Pose = { ...P0 };
  since = performance.now();
  thinkFace = 0;
  nextBlink = 0;
  blinkAt = -1;
  /** The pose drawn this frame: springs plus the face's own performance. */
  shown: Pose = { ...P0 };
  set(face: Face) {
    if (face === this.face) return;
    this.face = face;
    this.since = performance.now();
    this.target = { ...P0, ...POSES[face] };
    if (face === "pleased") this.vel.fy -= 420;
    if (face === "nudge") this.vel.fy -= 520;
    if (face === "error") this.vel.fx += 900;
    if (still()) this.cur = { ...this.target };
  }
  frame(now: number, dt: number) {
    const reduced = still();
    const w = 15, z = 0.8;
    for (const k of KEYS) {
      if (reduced) {
        this.cur[k] = this.target[k];
        continue;
      }
      this.vel[k] += (w * w * (this.target[k] - this.cur[k]) - 2 * z * w * this.vel[k]) * dt;
      this.cur[k] += this.vel[k] * dt;
    }
    const v = { ...this.cur };
    const t = (now - this.since) / 1000;
    const s = this.face;
    if (!reduced) {
      if (s === "thinking") {
        const c = (t % 5.4) / 5.4, e = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
        v.rot = c < 0.14 ? 0 : c < 0.46 ? -180 * e((c - 0.14) / 0.32) : c < 0.58 ? -180 : c < 0.9 ? -180 - 180 * e((c - 0.58) / 0.32) : -360;
        const f = Math.floor(t / 1.8) % 3;
        if (f !== this.thinkFace) {
          this.thinkFace = f;
          Object.assign(this.target, f === 0 ? { lo: 1, ro: 0, rc: 1, gy: -4 } : f === 1 ? { lo: 0.8, ro: 0.8, gy: -14 } : { lo: 0, lc: 1, ro: 0, rc: 1, gy: -2 });
        }
      }
      if (s === "working") v.fy += 4 * Math.sin((t * Math.PI * 2) / 1.1);
      if (s === "writing") {
        const k = Math.sin((t * Math.PI * 2) / 1.6);
        v.gx += 10 * k;
        v.fx += 9 * k;
      }
      if (s === "speaking") {
        v.fy -= 7 * Math.pow(Math.abs(Math.sin(t * 3.4)), 3);
        v.ro = 0.62 + 0.25 * Math.abs(Math.sin(t * 5.1));
      }
      if (s === "limit" || s === "asleep") {
        v.scale = 1 + 0.018 * Math.sin((t * Math.PI * 2) / 4.2);
        v.fy += 3 * Math.sin((t * Math.PI * 2) / 4.2);
      }
      if (s === "nudge") v.glow = 0.3 + 0.25 * Math.pow(Math.sin(t * 2.2), 2) * Math.exp(-Math.max(0, t - 3) * 0.6);
      if (s === "offline") v.glow = 0;
      if (BLINKY.includes(s) && now > this.nextBlink) {
        this.blinkAt = now;
        this.nextBlink = now + (s === "limit" ? 3500 : 3000 + Math.random() * 4500);
      }
      if (this.blinkAt > 0 && now - this.blinkAt < 170) {
        const k = 1 - Math.sin(((now - this.blinkAt) / 170) * Math.PI) * 0.9;
        v.lo *= k;
        v.ro = v.ro > 0.1 ? v.ro * k : v.ro;
      }
    }
    this.shown = v;
  }
  /** Whether eyes may follow the cursor now. */
  get attentive() {
    return ATTENTIVE.includes(this.face);
  }
}

/** The face every default Orb in this window shows. */
export const shared = new OrbMotion();

// ---- Bodies: SVG drawings of a pose ----

const clamp = (v: number, a = 0, b = 1) => Math.max(a, Math.min(b, v));
export interface Body {
  motion: OrbMotion;
  follow: boolean;
  host: Element;
  gx: number;
  gy: number;
  draw(v: Pose, gx: number, gy: number): void;
}
const bodies = new Set<Body>();
let pointer: { x: number; y: number } | null = null;
let raf = 0;
let last = 0;

function loop(now: number) {
  const dt = Math.min(0.033, (now - (last || now)) / 1000);
  last = now;
  const engines = new Set<OrbMotion>();
  for (const b of bodies) engines.add(b.motion);
  for (const e of engines) e.frame(now, dt);
  const reduced = still();
  for (const b of bodies) {
    let tx = 0, ty = 0;
    if (pointer && b.follow && b.motion.attentive && !reduced) {
      const r = b.host.getBoundingClientRect();
      const ax = pointer.x - (r.left + r.width / 2), ay = pointer.y - (r.top + r.height / 2), d = Math.hypot(ax, ay) || 1, m = Math.min(1, d / 400);
      tx = (ax / d) * 13 * m;
      ty = (ay / d) * 10 * m;
    }
    b.gx += (tx - b.gx) * (reduced ? 1 : 0.12);
    b.gy += (ty - b.gy) * (reduced ? 1 : 0.12);
    b.draw(b.motion.shown, b.gx, b.gy);
  }
  // Under reduced motion one frame per change is enough: nothing loops.
  raf = bodies.size && !reduced ? requestAnimationFrame(loop) : 0;
}
/** Draws again (after a face change under reduced motion, or a new body). */
export function kick() {
  if (!raf) raf = requestAnimationFrame(loop);
}
if (typeof window !== "undefined") window.addEventListener("pointermove", (e) => (pointer = { x: e.clientX, y: e.clientY }), { passive: true });

/** Wires an Orb SVG's parts to a motion; returns the cleanup. */
export function attach(host: SVGSVGElement, motion: OrbMotion, follow: boolean): () => void {
  const q = <T extends Element>(s: string) => host.querySelector(s) as T;
  const sun = q<SVGGElement>(".sun"), clip = q<SVGCircleElement>(".clip"), halo = q<SVGCircleElement>(".halo");
  const le = q<SVGEllipseElement>(".le"), la = q<SVGPathElement>(".la"), re = q<SVGEllipseElement>(".re"), ra = q<SVGPathElement>(".ra");
  const filter = sun.getAttribute("filter") ?? "";
  const eye = (el: SVGEllipseElement, arc: SVGPathElement, cx: number, cy: number, r: number, open: number, curve: number, tilt: number) => {
    el.setAttribute("cx", String(cx));
    el.setAttribute("cy", String(cy));
    el.setAttribute("rx", String(r));
    el.setAttribute("ry", String(Math.max(r * clamp(open), 0.01)));
    el.setAttribute("transform", `rotate(${tilt} ${cx} ${cy})`);
    el.setAttribute("opacity", String(clamp((open - 0.06) * 4)));
    const w = r * 0.98, k = -curve * r * 0.95;
    arc.setAttribute("d", `M${cx - w} ${cy - k * 0.25} Q${cx} ${cy + k} ${cx + w} ${cy - k * 0.25}`);
    arc.setAttribute("transform", `rotate(${tilt} ${cx} ${cy})`);
    arc.setAttribute("opacity", String(clamp(1 - open * 2.6)));
  };
  const body: Body = {
    motion,
    follow,
    host,
    gx: 0,
    gy: 0,
    draw(v, gx, gy) {
      const a = (v.rot * Math.PI) / 180, dx = 86, dy = -3;
      const sx = 288 + dx * Math.cos(a) - dy * Math.sin(a) + v.fx, sy = 292 + dx * Math.sin(a) + dy * Math.cos(a) + v.fy + v.set * 250;
      sun.setAttribute("transform", `translate(${sx} ${sy}) rotate(${v.tilt}) scale(${v.scale})`);
      sun.style.filter = v.dim ? `${filter} saturate(${1 - v.dim * 0.7}) brightness(${1 - v.dim * 0.35})` : "";
      clip.setAttribute("r", String(264 + 56 * (1 - clamp(v.set * 3))));
      halo.setAttribute("opacity", String(clamp(v.glow)));
      const x = v.gx + gx, y = v.gy + gy;
      eye(le, la, -75 + x, -14 + y, 42 * v.lr, v.lo, v.lc, v.lt);
      eye(re, ra, 82 + x * 1.1, -17 + y, 36 * v.rr, v.ro, v.rc, v.rt);
    },
  };
  bodies.add(body);
  kick();
  return () => void bodies.delete(body);
}
