<!--
  The canvas: a piece of a reply opened beside the conversation to edit. Saves are versions;
  an old version is restored by copying it forward. "Change just this selection" asks the
  model about the selected part only, as an aside under the reply.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { app } from "../lib/state.svelte";
  import type { Editor } from "../lib/editor";
  import Icon from "./Icon.svelte";

  const c = $derived(app.canvas!);
  // The editor belongs to one canvas: a save replaces the canvas object, not the editor.
  const canvasId = $derived(app.canvas!.id);
  let host = $state<HTMLDivElement>();
  let ed: Editor | undefined;
  let dirty = $state(false);
  let picked = $state(""); // the selected text, if any
  let viewing = $state<number | null>(null); // an older version's id, shown read-only
  let instruction = $state("");
  let changing = $state(false);
  let status = $state("");
  let ask = $state<HTMLInputElement>();
  let panel = $state<HTMLElement>();
  // An HTML canvas can be previewed: the saved version runs in a sandboxed frame with no
  // same-origin, no network and no bridge to OSCAR, served under the MCP App page policy.
  let previewing = $state(false);
  let shown = $state(0);
  const html = $derived(c.lang === "html");
  const previewSrc = $derived(
    // The version is always named, so every save (an edit, a change, a restore) reloads it.
    `http://mcpapp.localhost/preview?canvas=${canvasId}&version=${viewing ?? c.versions[0]?.id ?? ""}&n=${shown}`,
  );
  async function preview() {
    if (previewing) return void (previewing = false);
    if (!(await save())) return;
    shown++;
    previewing = true;
  }
  const newest = $derived(c.versions[0]);
  const number = (id: number) => c.versions.length - c.versions.findIndex((v) => v.id === id);
  const time = (iso: string) => new Date(iso.replace(" ", "T") + (iso.endsWith("Z") ? "" : "Z")).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });

  $effect(() => {
    const id = canvasId;
    // Another canvas opens in the editor, never in a previous canvas's preview.
    previewing = false;
    if (!host) return;
    let gone = false;
    void import("../lib/editor").then(async ({ editor }) => {
      const made = await editor(host!, {
        text: untrack(() => app.canvas?.versions[0]?.content ?? ""),
        lang: untrack(() => app.canvas?.lang ?? ""),
        onChange: () => (dirty = viewing === null && ed?.text() !== app.canvas?.versions[0]?.content),
        onSelect: () => (picked = ed?.selection().text ?? ""),
        keys: { save: () => void save(), change: () => ask?.focus() },
      });
      if (gone) made.destroy();
      else ((ed = made), (viewing = null), (dirty = false), made.focus());
    });
    return () => ((gone = true), ed?.destroy(), (ed = undefined), void id);
  });

  /** Saves a version; false if it could not be saved (the reason is shown). */
  async function save(note = "Edited"): Promise<boolean> {
    if (!ed || viewing !== null || !dirty) return true;
    try {
      await app.saveCanvas(ed.text(), note);
      dirty = false;
      flash(`Saved as version ${app.canvas?.versions.length ?? ""}`);
      return true;
    } catch (e) {
      flash((e as Error).message);
      return false;
    }
  }
  async function view(id: number) {
    if (!ed) return;
    if (dirty && !(await save())) return;
    const v = app.canvas?.versions.find((x) => x.id === id);
    if (!v) return;
    viewing = id === newest?.id ? null : id;
    ed.set(v.content);
    ed.readOnly(viewing !== null);
    dirty = false;
  }
  async function restore() {
    if (!ed || viewing === null) return;
    const n = number(viewing);
    const text = ed.text();
    viewing = null;
    ed.readOnly(false);
    await app.saveCanvas(text, `Restored version ${n}`);
    flash(`Version ${n} restored as version ${c.versions.length}`);
  }
  async function change() {
    if (!ed || !instruction.trim() || changing) return;
    const { from, to, text } = ed.selection();
    if (!text) return;
    changing = true;
    // Locked while the model works, so the range it answers for is still the selection.
    ed.readOnly(true);
    const whole = ed.text();
    const context = whole.length > 6000 ? `${whole.slice(Math.max(0, from - 3000), from)}[selection]${whole.slice(to, to + 3000)}` : whole;
    try {
      const answer = await app.ask(
        `Change just this selection in the canvas (${c.lang || "text"}): ${instruction.trim()}\nReply with only the replacement text, nothing else.\n\nSelection:\n\`\`\`\n${text}\n\`\`\`\n\nThe whole text, for context:\n\`\`\`\n${context}\n\`\`\``,
        c.reply,
      );
      const replacement = answer.replace(/^\s*```[\w-]*\n([\s\S]*?)\n```\s*$/, "$1");
      ed.readOnly(false);
      ed.replace(from, to, replacement);
      dirty = true;
      await save(`Changed: ${instruction.trim()}`);
      instruction = "";
    } catch (e) {
      flash((e as Error).message);
    } finally {
      changing = false;
      ed?.readOnly(viewing !== null);
    }
  }
  async function download() {
    const ext: Record<string, string> = { python: "py", py: "py", javascript: "js", js: "js", typescript: "ts", ts: "ts", html: "html", css: "css", json: "json", rust: "rs", markdown: "md", md: "md", "": "md" };
    try {
      flash(`Saved to ${await app.download(`${c.title.replace(/\s+\d+$/, "") || "canvas"}.${ext[c.lang] ?? "txt"}`, ed?.text() ?? "")}`);
    } catch (e) {
      flash((e as Error).message);
    }
  }
  function flash(text: string) {
    status = text;
    setTimeout(() => status === text && (status = ""), 3500);
  }
  $effect(() => {
    app.canvasFlush = () => save();
    return () => (app.canvasFlush = null);
  });
  async function close() {
    if (await save()) app.canvas = null;
  }
</script>

<!-- Escape closes only when it isn't already doing something else (a menu, an edit, a field). -->
<svelte:window onkeydown={(e) => e.key === "Escape" && !e.defaultPrevented && !changing && (document.activeElement === document.body || panel?.contains(document.activeElement)) && document.activeElement !== ask && !host?.contains(document.activeElement) && close()} />

<aside class="canvas" aria-label="Canvas: {c.title}" bind:this={panel}>
  <header>
    <span class="title"><b>{c.title}</b>{#if c.lang}<span class="mono">{c.lang}</span>{/if}</span>
    <label class="versions">
      <span class="sr">Version</span>
      <select value={viewing ?? newest?.id} onchange={(e) => void view(Number(e.currentTarget.value))}>
        {#each c.versions as v (v.id)}<option value={v.id}>Version {number(v.id)} · {v.note || "Saved"} · {time(v.at)}</option>{/each}
      </select>
    </label>
    <button class="tool" onclick={() => save()} disabled={!dirty} title="Save a version (Ctrl+S)">Save</button>
    {#if html || previewing}<button class="tool" class:on={previewing} onclick={preview} aria-pressed={previewing} title="Run the saved page in a sealed frame">{previewing ? "Edit" : "Preview"}</button>{/if}
    <button class="tool" onclick={download} title="Save a copy in Downloads"><Icon name="download" size={14} />Download</button>
    <button class="tool icon" onclick={close} aria-label="Close the canvas"><Icon name="x" size={16} /></button>
  </header>
  {#if viewing !== null}
    <div class="old" role="status">Version {number(viewing)}, read-only. <button onclick={restore}>Restore it as the newest</button><button onclick={() => newest && view(newest.id)}>Back to newest</button></div>
  {/if}
  <div class="host" class:hidden={previewing} bind:this={host}></div>
  {#if previewing}
    <iframe class="preview" src={previewSrc} title="Preview of {c.title}" sandbox="allow-scripts" referrerpolicy="no-referrer"></iframe>
  {/if}
  <footer>
    {#if picked && viewing === null && !previewing}
      <form onsubmit={(e) => (e.preventDefault(), change())}>
        <input bind:this={ask} bind:value={instruction} placeholder="Change just this selection, e.g. make it shorter" aria-label="How to change the selection" disabled={changing} />
        <button type="submit" disabled={!instruction.trim() || changing}>{changing ? "Changing…" : "Change"}</button>
      </form>
    {:else}
      <span class="hint">Select text to change just that part · <kbd>Ctrl</kbd> <kbd>S</kbd> saves · <kbd>Ctrl</kbd> <kbd>K</kbd> asks · <kbd>Esc</kbd> closes</span>
    {/if}
    {#if status}<span class="status" role="status">{status}</span>{/if}
  </footer>
</aside>

<style>
  .canvas { flex: 0 0 min(46vw, 760px); min-width: 0; height: 100vh; display: grid; grid-template-rows: auto auto 1fr auto; border-left: 1px solid var(--rule); background: var(--paper); animation: in var(--fast) var(--ease); }
  header { display: flex; align-items: center; gap: 4px; height: 52px; padding: 0 12px 0 20px; border-bottom: 1px solid var(--rule); }
  .title { display: flex; align-items: baseline; gap: 10px; min-width: 0; margin-right: auto; }
  .title b { font-weight: 500; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .title .mono { font-size: 11.5px; color: var(--ink-3); }
  select { height: 30px; max-width: 220px; padding: 0 8px; border: 1px solid var(--rule-2); border-radius: 8px; background: var(--raised); color: var(--ink-2); font: inherit; font-size: 12.5px; }
  .tool { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border-radius: 8px; font-size: 13px; color: var(--ink-2); }
  .tool:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .tool:disabled { opacity: .45; }
  .tool.icon { padding: 0 7px; }
  .old { display: flex; gap: 10px; align-items: center; padding: 8px 20px; background: var(--accent-soft); font-size: 13px; color: var(--ink); }
  .old button { color: var(--accent); font-size: 13px; }
  .host { min-height: 0; overflow: hidden; }
  .host.hidden { display: none; }
  .preview { width: 100%; height: 100%; min-height: 0; border: 0; background: #fff; }
  .tool.on { background: var(--accent-soft); color: var(--ink); }
  .host :global(.cm-editor) { height: 100%; }
  footer { display: flex; align-items: center; gap: 12px; min-height: 52px; padding: 8px 20px; border-top: 1px solid var(--rule); font-size: 12.5px; color: var(--ink-3); }
  form { flex: 1; display: flex; gap: 6px; }
  form input { flex: 1; height: 34px; padding: 0 12px; border: 1px solid var(--rule-2); border-radius: 9px; background: var(--raised); color: var(--ink); font: inherit; font-size: 13.5px; }
  form input:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 1px; }
  form button { height: 34px; padding: 0 14px; border-radius: 9px; background: var(--ink); color: var(--paper); font-size: 13px; }
  form button:disabled { opacity: .45; }
  .hint { flex: 1; }
  kbd { font-family: "DM Mono", monospace; font-size: 11px; padding: 1px 5px; border-radius: 4px; background: var(--sunk); color: var(--ink-2); }
  .status { color: var(--sage); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 50%; }
  .sr { position: absolute; top: 0; left: 0; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  button:focus-visible, select:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 2px; }
  @keyframes in { from { opacity: 0; transform: translateX(12px); } }
  @media (prefers-reduced-motion: reduce) { .canvas { animation: none; } }
  @media (max-width: 900px) { .canvas { position: fixed; inset: 0; z-index: 40; border-left: 0; } .hint { display: none; } }
</style>
