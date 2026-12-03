// Upgrades rendered reply HTML in place: code highlighting with a copy button, Mermaid
// diagrams, KaTeX math and citation chips. Heavy libraries load only when a reply needs them.
import DOMPurify from "dompurify";
import hljs from "highlight.js/lib/common";

export interface EnhanceOptions {
  dark: boolean;
  /** The rendered HTML, so the action re-runs whenever it changes. */
  html?: string;
  /** Called when a citation chip is clicked. */
  cite: (ref: string, el: HTMLElement) => void;
  /** Opens a code block in the canvas; without it, blocks have no Open button. */
  open?: (source: string, lang: string, index: number) => void;
}

// [#12], [W1], [D:id:3]; models sometimes write [Memory #12], [Message #12] or, in older
// replies, their own notes after the id ("[#31 + new memory]"): the chip keeps only the id.
const CITE = /\[(?:(?:Memory|Message|Source)\s*)?(?:(#\d+)[^\[\]\n]{0,80}?|(W\d+|D:[\w-]+:\d+))\]/gi;
const MATH = /\$\$([\s\S]+?)\$\$|\\\[([\s\S]+?)\\\]|\\\((.+?)\\\)|(?<![\\\w$])\$(?=\S)([^$\n]+?)(?<=\S)\$(?!\d)/g;

export function enhance(root: HTMLElement, options: EnhanceOptions) {
  let current = options;
  const run = () => void upgrade(root, current);
  run();
  const onClick = (e: MouseEvent) => {
    const chip = (e.target as HTMLElement).closest<HTMLElement>("cite[data-ref]");
    if (chip) current.cite(chip.dataset.ref!, chip);
  };
  root.addEventListener("click", onClick);
  return {
    update(next: EnhanceOptions) {
      current = next;
      run();
    },
    destroy() {
      root.removeEventListener("click", onClick);
    },
  };
}

async function upgrade(root: HTMLElement, o: EnhanceOptions) {
  let index = root.querySelectorAll("pre > code[data-done]").length;
  for (const code of root.querySelectorAll<HTMLElement>("pre > code:not([data-done])")) {
    code.dataset.done = "1";
    const at = index++;
    const lang = [...code.classList].find((c) => c.startsWith("language-"))?.slice(9) ?? "";
    const pre = code.parentElement!;
    const source = code.textContent ?? "";
    if (lang === "mermaid") {
      void diagram(pre, source, o.dark);
      continue;
    }
    if (source.length < 50_000 && lang && hljs.getLanguage(lang))
      code.innerHTML = DOMPurify.sanitize(hljs.highlight(source, { language: lang, ignoreIllegals: true }).value);
    const bar = document.createElement("div");
    bar.className = "code-bar";
    const name = document.createElement("span");
    name.textContent = lang || "text";
    const copy = document.createElement("button");
    copy.type = "button";
    copy.textContent = "Copy";
    copy.onclick = () =>
      navigator.clipboard.writeText(source).then(
        () => ((copy.textContent = "Copied"), setTimeout(() => (copy.textContent = "Copy"), 1400)),
        () => (copy.textContent = "Select to copy"),
      );
    bar.append(name, copy);
    if (o.open) {
      const open = document.createElement("button");
      open.type = "button";
      open.textContent = "Open in canvas";
      open.onclick = () => o.open?.(source, lang, at);
      copy.before(open);
    }
    pre.prepend(bar);
  }
  await inline(root);
}

/** Math and citation chips live in plain text, never inside code. */
async function inline(root: HTMLElement) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  while (walker.nextNode()) {
    const n = walker.currentNode as Text;
    if (n.parentElement?.closest("pre, code, svg, .katex, cite")) continue;
    if (CITE.test(n.data) || /\$|\\\(|\\\[/.test(n.data)) nodes.push(n);
    CITE.lastIndex = 0;
  }
  if (!nodes.length) return;
  const needsMath = nodes.some((n) => MATH.test(n.data));
  MATH.lastIndex = 0;
  const katex = needsMath ? (await import("katex")).default : null;
  if (needsMath) await import("katex/dist/katex.min.css");
  for (const node of nodes) {
    const text = node.data;
    const frag = document.createDocumentFragment();
    let last = 0;
    const marks = [...text.matchAll(CITE)].map((m) => ({ at: m.index!, end: m.index! + m[0].length, cite: m[1] ?? m[2] }) as Mark);
    if (katex) for (const m of text.matchAll(MATH)) marks.push({ at: m.index!, end: m.index! + m[0].length, math: m[1] ?? m[2] ?? m[3] ?? m[4], display: !!(m[1] || m[2]) });
    marks.sort((a, b) => a.at - b.at);
    for (const mark of marks) {
      if (mark.at < last) continue;
      frag.append(text.slice(last, mark.at));
      if (mark.cite) {
        const chip = document.createElement("cite");
        chip.dataset.ref = mark.cite;
        chip.tabIndex = 0;
        chip.textContent = mark.cite.startsWith("D:") ? `p${Number(mark.cite.split(":")[2]) + 1}` : mark.cite;
        frag.append(chip);
      } else if (katex && mark.math) {
        const span = document.createElement("span");
        try {
          katex.render(mark.math, span, { throwOnError: false, trust: false, strict: "ignore", displayMode: mark.display, maxExpand: 200, output: "htmlAndMathml" });
        } catch {
          span.textContent = text.slice(mark.at, mark.end);
        }
        frag.append(span);
      }
      last = mark.end;
    }
    if (!last) continue;
    frag.append(text.slice(last));
    node.replaceWith(frag);
  }
}
interface Mark {
  at: number;
  end: number;
  cite?: string;
  math?: string;
  display?: boolean;
}

let mermaidReady: Promise<typeof import("mermaid").default> | null = null;
let diagrams = 0;
async function diagram(pre: HTMLElement, source: string, dark: boolean) {
  if (source.length > 8000) return;
  try {
    mermaidReady ??= import("mermaid").then((m) => m.default);
    const mermaid = await mermaidReady;
    mermaid.initialize({ startOnLoad: false, securityLevel: "strict", suppressErrorRendering: true, theme: dark ? "dark" : "neutral", fontFamily: "Neuhade, system-ui", flowchart: { htmlLabels: false } });
    const { svg } = await mermaid.render(`oscar-diagram-${diagrams++}`, source);
    const figure = document.createElement("figure");
    figure.className = "diagram";
    figure.innerHTML = DOMPurify.sanitize(svg, { USE_PROFILES: { svg: true, svgFilters: true }, FORBID_TAGS: ["foreignObject", "script", "a"] });
    if (pre.isConnected) pre.replaceWith(figure);
  } catch {
    pre.insertAdjacentHTML("beforebegin", '<p class="quiet-note">This diagram could not be drawn, so its source is shown.</p>');
  }
}
