<!--
  Bring memories from another assistant. Claude's export (a ZIP or Markdown files) or a file
  from anywhere goes straight in; for the others, OSCAR gives a prompt to paste into that
  assistant and takes its answer back. Nothing is kept until the owner reviews each fact.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { MemoryImport } from "../../lib/types";
  import { fold, rise } from "../../lib/motion";

  let { close }: { close: () => void } = $props();
  const FROM = [
    { id: "claude", label: "Claude", how: "file" },
    { id: "chatgpt", label: "ChatGPT", how: "prompt" },
    { id: "gemini", label: "Gemini", how: "prompt" },
    { id: "other", label: "Another assistant", how: "prompt" },
  ] as const;
  let from = $state<(typeof FROM)[number]["id"]>("claude");
  const how = $derived(FROM.find((f) => f.id === from)!.how);
  let prompt = $state("");
  let pasted = $state("");
  let copied = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let open = $state<MemoryImport[]>([]);
  /** item id → keep? and edited text */
  let keep = $state<Record<number, boolean>>({});
  let edits = $state<Record<number, string>>({});
  let editing = $state<number | null>(null);
  let kept = $state<number | null>(null);

  $effect(() => {
    void app.call("importPrompt", null).then((p) => (prompt = p)).catch(() => {});
    void loadOpen();
  });
  async function loadOpen() {
    open = await app.call("imports", null).catch(() => []);
    for (const i of open.flatMap((o) => o.items)) keep[i.id] ??= true;
  }
  const items = $derived(open.flatMap((o) => o.items.filter((i) => i.state === "pending").map((i) => ({ ...i, from: o.source }))));
  const chosen = $derived(items.filter((i) => keep[i.id]).length);

  async function copy() {
    await navigator.clipboard.writeText(prompt).catch(() => {});
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
  async function stage(arg: { name: string; data?: string; text?: string }) {
    busy = true;
    error = null;
    try {
      await app.call("importMemories", { source: FROM.find((f) => f.id === from)!.label, ...arg });
      await loadOpen();
      pasted = "";
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function files(e: Event) {
    const list = [...((e.target as HTMLInputElement).files ?? [])];
    for (const f of list) {
      const bytes = new Uint8Array(await f.arrayBuffer());
      let binary = "";
      for (let i = 0; i < bytes.length; i += 32768) binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
      await stage({ name: f.name, data: btoa(binary) });
    }
    (e.target as HTMLInputElement).value = "";
  }
  async function review() {
    busy = true;
    error = null;
    try {
      let n = 0;
      for (const o of open) {
        const decisions = o.items.filter((i) => i.state === "pending").map((i) => ({ id: i.id, keep: !!keep[i.id], text: edits[i.id] }));
        n += decisions.filter((d) => d.keep).length;
        if (decisions.length) await app.call("reviewImport", { id: o.id, decisions });
      }
      kept = n;
      await loadOpen();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  const CAT: Record<string, string> = { profile: "About you", preferences: "Preferences", people: "People", projects: "Projects", topics: "Topics", areas: "Areas" };
</script>

<div class="bring" in:rise>
  <header>
    <h2>Bring your memories</h2>
    <button class="ghost" onclick={close}>Done</button>
  </header>

  {#if items.length}
    <section class="review">
      <p class="lede">Check each one. Only what you keep becomes a memory, linked to where it came from. Click a line to put it in your own words.</p>
      <ul>
        {#each items as i (i.id)}
          <li out:fold class:off={!keep[i.id]}>
            <input type="checkbox" bind:checked={keep[i.id]} aria-label="Keep" />
            <div class="it">
              {#if editing === i.id}
                <!-- svelte-ignore a11y_autofocus -->
                <input class="field" autofocus value={edits[i.id] ?? i.text} onchange={(e) => (edits[i.id] = (e.target as HTMLInputElement).value)} onblur={() => (editing = null)} onkeydown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()} />
              {:else}
                <button class="text" onclick={() => (editing = i.id)}>{edits[i.id] ?? i.text}</button>
              {/if}
              <span class="src mono">{i.from} · {CAT[i.category] ?? (i.title || i.path)}</span>
            </div>
          </li>
        {/each}
      </ul>
      <div class="actions">
        <button class="primary" disabled={busy} onclick={review}>Keep {chosen} {chosen === 1 ? "memory" : "memories"}</button>
        <button class="ghost" onclick={() => items.forEach((i) => (keep[i.id] = !chosen))}>{chosen ? "Untick all" : "Tick all"}</button>
      </div>
    </section>
  {:else}
    {#if kept !== null}<p class="ok" role="status">Kept {kept} {kept === 1 ? "memory" : "memories"}. They're under Known, each linked to where it came from.</p>{/if}
    <div class="from" role="radiogroup" aria-label="From">
      {#each FROM as f (f.id)}<button role="radio" aria-checked={from === f.id} onclick={() => (from = f.id)}>{f.label}</button>{/each}
    </div>

    {#if how === "file"}
      <ol class="steps">
        <li>In Claude, open Settings → Your Claude → Manage your memory, and export it (a ZIP of Markdown files) or copy it into a file.</li>
        <li>Drop the ZIP or the files here. OSCAR reads profile, preferences, people, projects, topics and areas.</li>
      </ol>
      <label class="drop"><input type="file" accept=".zip,.md,.markdown,.json,.txt" multiple onchange={files} disabled={busy} /><span>{busy ? "Reading…" : "Choose the export"}</span></label>
      <p class="or">No export? Use the prompt instead: <button class="link" onclick={() => (from = "other")}>show it</button></p>
    {:else}
      <ol class="steps">
        <li>Copy this prompt and send it to {FROM.find((f) => f.id === from)!.label}.</li>
        <li>Paste its whole answer below. A file it gives you works too.</li>
      </ol>
      <div class="prompt"><p>{prompt}</p><button class="ghost" onclick={copy}>{copied ? "Copied" : "Copy prompt"}</button></div>
      <textarea class="field" rows="6" bind:value={pasted} placeholder="Paste the answer here"></textarea>
      <div class="actions">
        <button class="primary" disabled={busy || !pasted.trim()} onclick={() => stage({ name: `${FROM.find((f) => f.id === from)!.label} answer`, text: pasted })}>Read it</button>
        <label class="ghost file"><input type="file" accept=".zip,.md,.markdown,.json,.txt" onchange={files} disabled={busy} />Or a file</label>
      </div>
    {/if}
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
</div>

<style>
  .bring { max-width: 760px; padding: 24px 32px 40px; }
  header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 14px; }
  h2 { margin: 0; font-weight: 300; font-size: 24px; }
  .lede, .or { color: var(--ink-2); font-size: 14px; }
  .from { display: inline-flex; gap: 2px; padding: 3px; border-radius: 10px; background: var(--sunk); margin-bottom: 14px; }
  .from button { height: 28px; padding: 0 12px; border-radius: 8px; font-size: 13px; color: var(--ink-2); }
  .from [aria-checked="true"] { background: var(--raised); color: var(--ink); box-shadow: var(--shadow); }
  .steps { margin: 0 0 14px; padding-left: 20px; color: var(--ink-2); font-size: 14px; display: grid; gap: 4px; }
  .drop { display: grid; place-items: center; height: 120px; border: 1.5px dashed var(--rule-2); border-radius: 14px; color: var(--ink-2); cursor: pointer; transition: border-color var(--fast) var(--ease), background var(--fast) var(--ease); }
  .drop:hover { border-color: var(--accent-fill); background: var(--accent-soft); }
  .drop input, .file input { display: none; }
  .prompt { display: flex; gap: 14px; align-items: flex-start; padding: 14px 16px; margin-bottom: 12px; border-radius: 12px; background: var(--sunk); font-size: 13.5px; color: var(--ink-2); }
  .prompt p { margin: 0; flex: 1; }
  .field { width: 100%; padding: 10px 12px; border: 1px solid var(--rule-2); border-radius: 10px; background: var(--raised); font-size: 14px; outline: none; }
  .field:focus { border-color: var(--accent-fill); }
  textarea.field { resize: vertical; margin-bottom: 10px; }
  .actions { display: flex; gap: 8px; align-items: center; margin-top: 12px; }
  .ghost, .primary { display: inline-flex; align-items: center; height: 32px; padding: 0 12px; border-radius: 9px; font-size: 13.5px; cursor: pointer; }
  .ghost { border: 1px solid var(--rule-2); color: var(--ink-2); }
  .ghost:hover { background: var(--hover); color: var(--ink); }
  .primary { background: var(--ink); color: var(--paper); }
  .primary:disabled { opacity: .5; }
  .link { color: var(--accent); text-decoration: underline; text-underline-offset: 3px; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  li { display: flex; gap: 12px; align-items: flex-start; padding: 8px 10px; border-radius: 10px; transition: opacity var(--fast) var(--ease); }
  li:hover { background: var(--hover); }
  li.off { opacity: .45; }
  li input[type="checkbox"] { margin-top: 5px; accent-color: var(--accent-fill); }
  .it { flex: 1; min-width: 0; display: grid; gap: 2px; }
  .text { text-align: left; font-size: 14.5px; color: var(--ink); }
  .src { font-size: 11px; color: var(--ink-3); }
  .ok { color: var(--sage); font-size: 14px; }
  .error { color: var(--accent); font-size: 14px; }
</style>
