// Usage split by provider, for the stacked bars on Usage and limits and the rail's ring.
// Each part keeps its provider's colour; a bar is the parts side by side, and opened, each part
// stretches to its own scale (its own allowance, or the limit it counts against).
import { app } from "./state.svelte";
import { colorOf, nameOf } from "./colors";

export interface Part {
  id: string;
  label: string;
  color: string;
  /** What this part has used, in the bar's unit. */
  used: number;
  /** Its own scale when opened; null when the provider reports no allowance. */
  of: number | null;
  note: string;
}
export interface Stacked {
  parts: Part[];
  used: number;
  total: number;
}

const n = (x: number) => x.toLocaleString();
export const usd = (x: number) => `$${x < 10 ? x.toFixed(2) : x.toFixed(0)}`;

/** Today's free pool, provider by provider. OpenRouter's shared allowance counts once. */
export function poolParts(): Stacked {
  const pool = app.pool?.pool;
  const by = new Map<string, { used: number; of: number | null; counted: number; shared: boolean; resets: string | null }>();
  for (const m of pool?.members ?? []) {
    const e = by.get(m.provider) ?? { used: 0, of: null, counted: 0, shared: false, resets: null };
    const measured = m.limit !== null && m.left !== null;
    if (measured && !(m.source === "measured, shared" && e.shared)) {
      e.used += m.limit! - m.left!;
      e.of = (e.of ?? 0) + m.limit!;
      e.shared ||= m.source === "measured, shared";
    }
    e.counted += m.countedToday;
    e.resets ??= m.resets;
    by.set(m.provider, e);
  }
  const parts = [...by].map(([id, e]) => ({
    id,
    label: nameOf(id),
    color: colorOf(id),
    used: e.of === null ? 0 : e.used,
    of: e.of,
    note: e.of === null ? `${e.counted} today · not reported` : `${n(e.of - e.used)} of ${n(e.of)} left${e.resets && e.resets !== "daily" ? ` · ${e.resets}` : ""}`,
  }));
  const total = pool?.limit ?? 0;
  return { parts: sortByColour(parts), used: total - (pool?.left ?? 0), total };
}

/** Dollars by provider since the start of today or the month, against a limit if one is set. */
export function spendParts(when: "today" | "month", cap: number | null): Stacked {
  const by = app.pool?.spending.byProvider?.[when] ?? {};
  const used = Object.values(by).reduce((a, b) => a + b, 0);
  const total = cap ?? used;
  const parts = Object.entries(by)
    .filter(([, d]) => d > 0)
    .map(([id, d]) => ({ id, label: nameOf(id), color: colorOf(id), used: d, of: total || null, note: `${usd(d)} · ${Math.round((d / (used || 1)) * 100)}%` }));
  return { parts: sortByColour(parts), used, total };
}

function sortByColour(parts: Part[]): Part[] {
  return parts.sort((a, b) => a.color.localeCompare(b.color, undefined, { numeric: true }));
}
