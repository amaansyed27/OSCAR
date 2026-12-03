// How models are described to the owner: price on their own keys, live check, privacy, quota.
import type { CatalogModel, Provider, Waterfall } from "./types";

export const AUTO = [
  { id: "auto:free", name: "Auto Free", hint: "The best checked free model for each message. Never paid." },
  { id: "auto:efficient", name: "Auto Efficient", hint: "Fast and cheap first, stronger when the message needs it." },
  { id: "auto:super", name: "Auto Super", hint: "The strongest model your keys can reach." },
] as const;

/** Waterfalls try models in order: the three built in, then the owner's own. */
export const isWaterfall = (selection: string) => selection.startsWith("auto:") || selection.startsWith("waterfall:");

export function shortName(selection: string, models: CatalogModel[], profiles: Waterfall[] = []): string {
  const auto = AUTO.find((a) => a.id === selection);
  if (auto) return auto.name;
  if (selection.startsWith("waterfall:")) return profiles.find((p) => `waterfall:${p.id}` === selection)?.name ?? "Waterfall";
  const m = models.find((x) => x.id === selection);
  // Listings without a display name repeat the id; show the part after the vendor.
  const name = m?.name && m.name !== m.model ? m.name : (selection.split("::").pop() ?? "");
  return name.split("/").pop() || "No model";
}

const usd = (n: number) => `$${n < 1 ? n.toFixed(n < 0.1 ? 3 : 2).replace(/0+$/, "").replace(/\.$/, "") : n.toFixed(2)}`;

/** What one message costs the owner here. Free keys cost nothing on providers that cannot bill them. */
export function price(m: CatalogModel): { text: string; free: boolean; known: boolean } {
  if (m.free_here) return { text: "Free on your key", free: true, known: true };
  if (m.input_price === 0 && m.output_price === 0) return { text: "Free", free: true, known: true };
  if (m.input_price === null || m.output_price === null) return { text: "Price unknown", free: false, known: false };
  return { text: `${usd(m.input_price)} in · ${usd(m.output_price)} out per 1M`, free: false, known: true };
}

/** A short privacy note, from the provider's published terms. */
export function privacy(provider: Provider | undefined): { trains: boolean; text: string; label: string } {
  const policy = provider?.data_policy ?? "No policy checked.";
  // An unofficial relay: its handling is unknown, so it's shown as a risk, never as "doesn't train".
  if (provider?.relay) return { trains: true, text: policy, label: "Unofficial relay · may log prompts" };
  const trains = /improve|may use/i.test(policy);
  return { trains, text: policy, label: trains ? "May train on prompts" : "Doesn't train on prompts" };
}

export function quota(m: CatalogModel): { share: number; text: string } | null {
  const q = m.quota;
  if (!q) return null;
  const fmt = new Intl.NumberFormat();
  if (q.requests_left !== null && q.requests_limit)
    return { share: q.requests_left / q.requests_limit, text: `${fmt.format(q.requests_left)} of ${fmt.format(q.requests_limit)} requests left` };
  if (q.tokens_left !== null && q.tokens_limit)
    return { share: q.tokens_left / q.tokens_limit, text: `${compact(q.tokens_left)} of ${compact(q.tokens_limit)} tokens left` };
  return null;
}

/** "1 model", "3 models". */
export const count = (n: number, word: string) => `${n} ${n === 1 ? word : `${word}s`}`;
export function compact(n: number): string {
  return new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 }).format(n);
}

export function checkedOn(m: CatalogModel): string | null {
  const latest = Math.max(0, ...m.checks.filter((c) => c.status === "works").map((c) => c.checked));
  return latest ? new Date(latest * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short" }) : null;
}

const LEVEL_NAMES: Record<string, string> = { xhigh: "X-high", off: "Off", on: "On" };
/** A model's thinking levels in words, and where they came from (shown in its details only). */
export function levelsText(m: CatalogModel): { levels: string; from: string } {
  const levels = m.reasoning.length ? m.reasoning.map((l) => LEVEL_NAMES[l] ?? l.charAt(0).toUpperCase() + l.slice(1)).join(", ") : "No thinking levels";
  const from: Record<string, string> = {
    hand: "your setting",
    guess: "not confirmed yet",
    listed: "listed by the provider · not confirmed yet",
    unconfirmed: "not confirmed yet · took the field without showing thought",
    confirmed: "confirmed by the check",
    refused: "the provider refused the thinking field",
  };
  return { levels, from: m.levels_source ? from[m.levels_source] ?? "" : m.reasoning.length ? "from the provider" : "" };
}
