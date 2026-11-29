// Reply text → safe pieces. Markdown becomes sanitized HTML; fenced oscar-ui JSON becomes a
// typed view spec rendered by Svelte. While a reply streams, an unfinished view shows as a
// placeholder instead of raw JSON.
import DOMPurify from "dompurify";
import { marked } from "marked";

export type ViewType = "table" | "chart" | "comparison" | "timeline" | "calculator" | "checklist" | "slider" | "form" | "choices" | "explainer";
export interface ViewSpec {
  version: 1;
  type: ViewType;
  title?: string;
  [key: string]: unknown;
}
export type Piece =
  | { kind: "md"; html: string }
  | { kind: "view"; spec: ViewSpec; index: number; source: string }
  | { kind: "pending"; type: string }
  | { kind: "broken"; source: string };

const TYPES: ViewType[] = ["table", "chart", "comparison", "timeline", "calculator", "checklist", "slider", "form", "choices", "explainer"];
// Models sometimes label a view block `json`; such a block is a view only if it is one.
const FENCE = /```(oscar-ui|json)[ \t]*\n([\s\S]*?)\n?```/g;

marked.setOptions({ gfm: true, breaks: false });

/** Marks where a streaming reply ends, so the caret sits after the last word. */
export const CARET = "\uE000";

export function toHtml(text: string): string {
  // Narrow no-break spaces ("16\u202FDecember") have no glyph in the UI font and fall back
  // to a hairline; a normal no-break space keeps the words apart.
  const html = marked.parse(text.replaceAll("\u202F", "\u00A0"), { async: false }) as string;
  const clean = DOMPurify.sanitize(html, { FORBID_TAGS: ["style", "form", "input", "iframe"], FORBID_ATTR: ["style"] });
  return clean.replace(CARET, '<span class="caret" aria-hidden="true"></span>');
}

export function pieces(text: string, streaming = false): Piece[] {
  const out: Piece[] = [];
  let last = 0;
  let index = 0;
  for (const m of text.matchAll(FENCE)) {
    const piece = view(m[2] ?? "", index);
    if (m[1] === "json" && piece.kind !== "view") continue;
    pushText(out, text.slice(last, m.index!));
    out.push(piece);
    index++;
    last = m.index! + m[0].length;
  }
  let rest = text.slice(last);
  const open = rest.indexOf("```oscar-ui");
  if (streaming && open >= 0) {
    pushText(out, rest.slice(0, open));
    out.push({ kind: "pending", type: rest.slice(open).match(/"type"\s*:\s*"(\w+)"/)?.[1] ?? "view" });
    rest = "";
  }
  pushText(out, rest);
  return out;
}

function pushText(out: Piece[], text: string) {
  if (text.trim()) out.push({ kind: "md", html: toHtml(text) });
}

function view(source: string, index: number): Piece {
  try {
    const spec = JSON.parse(source) as ViewSpec;
    if (spec?.version !== 1 || !TYPES.includes(spec.type) || source.length > 40000) throw 0;
    if (spec.title !== undefined && typeof spec.title !== "string") throw 0;
    return { kind: "view", spec, index, source };
  } catch {
    return { kind: "broken", source };
  }
}

/** A short noun for a view still being written: "Building a chart…" */
export function viewNoun(type: string): string {
  return ({ table: "table", chart: "chart", comparison: "comparison", timeline: "timeline", calculator: "calculator", checklist: "checklist", slider: "slider", form: "form", choices: "choice", explainer: "explainer" } as Record<string, string>)[type] ?? "view";
}
