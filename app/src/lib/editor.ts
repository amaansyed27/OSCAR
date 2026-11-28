// The canvas editor: CodeMirror 6 (MIT), loaded only when a canvas opens. Colours come from
// the app's tokens, so both themes follow without a second theme.
import { basicSetup } from "codemirror";
import { EditorView, keymap } from "@codemirror/view";
import { EditorState, Compartment, type Extension } from "@codemirror/state";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";

const look = EditorView.theme({
  "&": { height: "100%", background: "var(--paper)", color: "var(--ink)", fontSize: "13.5px" },
  ".cm-scroller": { fontFamily: '"DM Mono", monospace', lineHeight: "1.65" },
  ".cm-content": { padding: "16px 0", caretColor: "var(--accent)" },
  ".cm-gutters": { background: "var(--paper)", color: "var(--ink-3)", border: "none" },
  ".cm-activeLine, .cm-activeLineGutter": { background: "var(--hover)" },
  "&.cm-focused": { outline: "none" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": { background: "var(--accent-soft) !important" },
  ".cm-cursor": { borderLeftColor: "var(--accent)" },
  ".cm-panels": { background: "var(--raised)", color: "var(--ink)" },
  ".cm-searchMatch": { background: "var(--accent-soft)" },
  ".cm-tooltip": { background: "var(--raised)", border: "1px solid var(--rule-2)" },
});

const colours = HighlightStyle.define([
  { tag: [t.keyword, t.modifier, t.controlKeyword, t.operatorKeyword], color: "var(--accent)" },
  { tag: [t.string, t.special(t.string), t.regexp], color: "var(--sage)" },
  { tag: [t.comment, t.lineComment, t.blockComment], color: "var(--ink-3)", fontStyle: "italic" },
  { tag: [t.number, t.bool, t.null, t.atom], color: "var(--accent)" },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], color: "var(--ink)", fontWeight: "500" },
  { tag: [t.heading], fontWeight: "600", color: "var(--ink)" },
  { tag: [t.emphasis], fontStyle: "italic" },
  { tag: [t.strong], fontWeight: "600" },
  { tag: [t.link, t.url], color: "var(--accent)", textDecoration: "underline" },
  { tag: [t.typeName, t.className, t.tagName], color: "var(--ink-2)", fontWeight: "500" },
]);

async function language(lang: string): Promise<Extension> {
  switch (lang.toLowerCase()) {
    case "js": case "javascript": case "jsx":
      return (await import("@codemirror/lang-javascript")).javascript({ jsx: true });
    case "ts": case "typescript": case "tsx":
      return (await import("@codemirror/lang-javascript")).javascript({ typescript: true, jsx: lang.endsWith("x") });
    case "py": case "python":
      return (await import("@codemirror/lang-python")).python();
    case "html": case "svelte": case "xml":
      return (await import("@codemirror/lang-html")).html();
    case "css":
      return (await import("@codemirror/lang-css")).css();
    case "json":
      return (await import("@codemirror/lang-json")).json();
    case "md": case "markdown": case "":
      return (await import("@codemirror/lang-markdown")).markdown();
    default:
      return [];
  }
}

export interface Editor {
  text(): string;
  set(text: string): void;
  selection(): { from: number; to: number; text: string };
  replace(from: number, to: number, text: string): void;
  readOnly(on: boolean): void;
  focus(): void;
  destroy(): void;
}

export async function editor(
  parent: HTMLElement,
  o: { text: string; lang: string; onChange: () => void; onSelect: () => void; keys: { save: () => void; change: () => void } },
): Promise<Editor> {
  const lock = new Compartment();
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc: o.text,
      extensions: [
        keymap.of([
          { key: "Mod-s", run: () => (o.keys.save(), true), preventDefault: true },
          { key: "Mod-k", run: () => (o.keys.change(), true), preventDefault: true },
        ]),
        basicSetup,
        look,
        syntaxHighlighting(colours),
        EditorView.lineWrapping,
        await language(o.lang),
        lock.of(EditorState.readOnly.of(false)),
        EditorView.updateListener.of((u) => {
          if (u.docChanged) o.onChange();
          if (u.selectionSet || u.docChanged) o.onSelect();
        }),
      ],
    }),
  });
  return {
    text: () => view.state.doc.toString(),
    set: (text) => view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } }),
    selection: () => {
      const { from, to } = view.state.selection.main;
      return { from, to, text: view.state.sliceDoc(from, to) };
    },
    replace: (from, to, text) => view.dispatch({ changes: { from, to, insert: text }, selection: { anchor: from, head: from + text.length } }),
    readOnly: (on) => view.dispatch({ effects: lock.reconfigure(EditorState.readOnly.of(on)) }),
    focus: () => view.focus(),
    destroy: () => view.destroy(),
  };
}
