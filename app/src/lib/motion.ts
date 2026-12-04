// One motion module for the whole app: tokens, a spring, a few transitions and actions.
// Motion is short (150–250 ms), has a purpose, and is fully still under reduced motion.
import type { TransitionConfig } from "svelte/transition";

interface Tokens {
  /** Short and mid durations, ms. */
  fast: number;
  mid: number;
  /** How far things travel as they arrive, px. */
  travel: number;
  /** Scale while pressed. */
  press: number;
  /** Easing for arrivals: a gentle settle, no bounce. */
  ease: string;
  /** Spring for knobs and helpers: angular frequency and damping ratio. */
  spring: { w: number; z: number };
}
/** Calm: soft fades and short glides (picked 2026-12-04 over springy and crisp). */
const CALM: Tokens = { fast: 160, mid: 220, travel: 4, press: 0.98, ease: "cubic-bezier(.2,.8,.2,1)", spring: { w: 18, z: 1 } };

const media = typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : null;
/** Reduced motion: everything is still. Read live, so a change applies at once. */
export const still = () => media?.matches ?? false;
export const tokens = () => CALM;

/** Writes the tokens every component already uses (--fast, --mid, --ease…); zero under reduced motion. */
export function apply() {
  const t = CALM;
  const root = document.documentElement.style;
  root.setProperty("--fast", still() ? "0ms" : `${t.fast}ms`);
  root.setProperty("--mid", still() ? "0ms" : `${t.mid}ms`);
  root.setProperty("--ease", t.ease);
  root.setProperty("--arrive", t.ease);
  root.setProperty("--travel", `${t.travel}px`);
  root.setProperty("--press", String(t.press));
}
media?.addEventListener("change", apply);

/**
 * A damped spring toward `target`, one step of `dt` seconds. Shared by the Orb, the
 * hologram and knobs so everything moves with the same physics.
 */
export function step(x: number, v: number, target: number, dt: number, w = tokens().spring.w, z = tokens().spring.z): [number, number] {
  const a = w * w * (target - x) - 2 * z * w * v;
  v += a * dt;
  return [x + v * dt, v];
}

/** Springs a number toward a target on each animation frame; returns a setter and a stop. */
export function spring(initial: number, onFrame: (value: number) => void, opts: { w?: number; z?: number } = {}) {
  let x = initial,
    v = 0,
    target = initial,
    raf = 0,
    last = 0;
  const tick = (now: number) => {
    const dt = Math.min(0.033, (now - (last || now)) / 1000 || 0.016);
    last = now;
    [x, v] = step(x, v, target, dt, opts.w, opts.z);
    onFrame(x);
    if (Math.abs(target - x) > 0.001 || Math.abs(v) > 0.001) raf = requestAnimationFrame(tick);
    else ((x = target), onFrame(x), (raf = 0), (last = 0));
  };
  return {
    set(t: number) {
      target = t;
      if (still()) return void ((x = t), (v = 0), onFrame(x));
      if (!raf) raf = requestAnimationFrame(tick);
    },
    stop: () => cancelAnimationFrame(raf),
  };
}

/** Arriving: a message, a list item, a page. Rises a few pixels and fades in. */
export function rise(_: Element, { delay = 0, distance, skip = false }: { delay?: number; distance?: number; skip?: boolean } = {}): TransitionConfig {
  if (still() || skip) return { duration: 0 };
  const t = tokens();
  const d = distance ?? t.travel;
  return { delay, duration: t.mid, easing: ease(t.ease), css: (k, u) => `opacity:${k};transform:translateY(${u * d}px)` };
}
/** A panel or sheet opening: a short slide from its edge, with a fade. */
export function slide(_: Element, { from = "right" }: { from?: "right" | "left" | "bottom" } = {}): TransitionConfig {
  if (still()) return { duration: 0 };
  const t = tokens();
  const axis = from === "bottom" ? "Y" : "X";
  const sign = from === "left" ? -1 : 1;
  return { duration: t.mid, easing: ease(t.ease), css: (k, u) => `opacity:${0.4 + 0.6 * k};transform:translate${axis}(${sign * u * t.travel * 3}px)` };
}
/** A popover or card appearing: scales up from just under its size. */
export function pop(_: Element): TransitionConfig {
  if (still()) return { duration: 0 };
  const t = tokens();
  return { duration: t.fast, easing: ease(t.ease), css: (k, u) => `opacity:${k};transform:scale(${1 - u * 0.03})` };
}
/** A list item leaving: folds its height away so the rest close up. */
export function fold(node: Element): TransitionConfig {
  if (still()) return { duration: 0 };
  const h = (node as HTMLElement).offsetHeight;
  return { duration: tokens().fast, easing: ease(CALM.ease), css: (k) => `opacity:${k};height:${k * h}px;overflow:hidden` };
}

/** Press: a pressable thing dips under the finger and springs back. */
export function press(node: HTMLElement) {
  let s = 1;
  const set = spring(1, (v) => ((s = v), (node.style.transform = s === 1 ? "" : `scale(${s})`)));
  const down = () => set.set(tokens().press);
  const up = () => set.set(1);
  node.addEventListener("pointerdown", down);
  node.addEventListener("pointerup", up);
  node.addEventListener("pointerleave", up);
  return { destroy: () => (set.stop(), node.removeEventListener("pointerdown", down), node.removeEventListener("pointerup", up), node.removeEventListener("pointerleave", up)) };
}

/** A cubic-bezier string as an easing function (Newton's method on x). */
function ease(css: string): (t: number) => number {
  const m = css.match(/cubic-bezier\(([^)]+)\)/);
  if (!m) return (t) => t;
  const [x1, y1, x2, y2] = m[1]!.split(",").map(Number) as [number, number, number, number];
  const b = (a1: number, a2: number, t: number) => 3 * (1 - t) * (1 - t) * t * a1 + 3 * (1 - t) * t * t * a2 + t * t * t;
  const db = (a1: number, a2: number, t: number) => 3 * (1 - t) * (1 - t) * a1 + 6 * (1 - t) * t * (a2 - a1) + 3 * t * t * (1 - a2);
  return (x) => {
    let t = x;
    for (let i = 0; i < 6; i++) {
      const d = db(x1, x2, t);
      if (Math.abs(d) < 1e-6) break;
      t -= (b(x1, x2, t) - x) / d;
    }
    return b(y1, y2, Math.max(0, Math.min(1, t)));
  };
}
