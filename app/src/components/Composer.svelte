<!--
  Where the owner writes. Enter sends, Shift+Enter breaks a line. Files can be dropped or
  pasted. Left: attach and how freely OSCAR may act. Then search; right: the model
  (and how hard it thinks, in the picker) and send.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { shortName, price } from "../lib/models";
  import type { AttachmentRef, SearchMode } from "../lib/types";
  import Icon from "./Icon.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import Permission from "./Permission.svelte";

  let { text = $bindable(""), picking = $bindable(false) }: { text?: string; picking?: boolean } = $props();
  // A page from the panel's browser carries its title, shown instead of the file name.
  let files = $state<(AttachmentRef & { page?: string })[]>([]);
  let uploading = $state(0);
  let box: HTMLTextAreaElement;
  let input: HTMLInputElement;
  let dragging = $state(false);
  let adding = $state(false);

  const model = $derived(app.currentModel);
  const cost = $derived(model ? price(model) : null);
  const keyless = $derived(app.status?.configured === false);
  const canSend = $derived(!!text.trim() && !uploading && !app.busy && !keyless);
  const searchLabel: Record<SearchMode, string> = { auto: "Search: auto", on: "Search: always", off: "Search: off" };
  const searchHint: Record<SearchMode, string> = { auto: "Searches the web when a message needs fresh facts", on: "Searches the web for every message", off: "Never searches the web" };

  $effect(() => {
    void app.call("draft", null).then((d) => (text ||= d ?? "")).catch(() => {});
  });
  // Text a page offered (an MCP App's message): it waits here, never sent for the owner.
  $effect(() => {
    if (!app.prefill) return;
    text = app.prefill;
    app.prefill = "";
    box?.focus();
  });
  // The open page, read because the owner asked: it waits here as a chip they can remove.
  $effect(() => {
    const f = app.attachThis;
    if (!f) return;
    app.attachThis = null;
    if (files.length >= 8) return void (app.notice = { kind: "info", text: "Attach at most eight files to one message." });
    files = [...files.filter((x) => x.id !== f.id), f];
    void app.call("saveDraftAttachments", files.map((x) => x.id)).catch(() => {});
    box?.focus();
  });
  let draftTimer: ReturnType<typeof setTimeout>;
  $effect(() => {
    const t = text;
    app.typing = !!t.trim() && !app.busy;
    clearTimeout(draftTimer);
    draftTimer = setTimeout(() => app.call("saveDraft", t).catch(() => {}), 400);
    size();
  });
  export function focus() {
    box?.focus();
  }
  function size() {
    if (!box) return;
    box.style.height = "auto";
    box.style.height = `${Math.min(box.scrollHeight, 240)}px`;
  }
  function send() {
    if (!canSend) return;
    const t = text.trim();
    const ids = files.map((f) => f.id);
    text = "";
    files = [];
    void app.call("saveDraftAttachments", []).catch(() => {});
    void app.send(t, ids);
  }
  function keydown(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    }
    if (e.key === "Escape" && app.busy) app.stop();
  }
  async function add(list: FileList | File[]) {
    for (const file of list) {
      if (files.length >= 8) {
        app.notice = { kind: "info", text: "Attach at most eight files to one message." };
        break;
      }
      if (file.size > 25 * 1024 * 1024) {
        app.notice = { kind: "info", text: `${file.name} is over 25 MB, so it wasn't attached.` };
        continue;
      }
      uploading++;
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        let binary = "";
        for (let i = 0; i < bytes.length; i += 32768) binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
        const saved = await app.call("importAttachment", { name: file.name, data: btoa(binary) });
        files = [...files, saved];
        void app.call("saveDraftAttachments", files.map((f) => f.id)).catch(() => {});
      } catch (e) {
        app.notice = { kind: "info", text: `${file.name} couldn't be read: ${(e as Error).message}` };
      } finally {
        uploading--;
      }
    }
  }
  function cycleSearch() {
    const order: SearchMode[] = ["auto", "on", "off"];
    const now = app.settings?.search_mode ?? "auto";
    void app.choose({ search_mode: order[(order.indexOf(now) + 1) % 3] });
  }
  const kb = (n: number) => (n > 1e6 ? `${(n / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1e3))} KB`);
</script>

<svelte:window onclick={(e) => adding && !(e.target as HTMLElement).closest(".add") && (adding = false)} onkeydown={(e) => e.key === "Escape" && (adding = false)} />
<div
  class="composer"
  class:dragging
  role="group"
  aria-label="Message"
  ondragover={(e) => (e.preventDefault(), (dragging = true))}
  ondragleave={() => (dragging = false)}
  ondrop={(e) => (e.preventDefault(), (dragging = false), e.dataTransfer && add(e.dataTransfer.files))}
>
  {#if files.length || uploading}
    <div class="files">
      {#each files as f (f.id)}
        <span class="file" class:page={!!f.page} title={f.page ? "This page's text goes with your next message" : undefined}>
          <Icon name={f.page ? "globe" : f.mime.startsWith("image/") ? "image" : "file"} size={14} />
          <span class="fname">{f.page ?? f.name}</span><span class="size">{f.page ? "page" : kb(f.bytes)}</span>
          <button aria-label="Remove {f.name}" onclick={() => (files = files.filter((x) => x.id !== f.id))}><Icon name="x" size={13} /></button>
        </span>
      {/each}
      {#if uploading}<span class="file reading">Reading {uploading} {uploading === 1 ? "file" : "files"}…</span>{/if}
    </div>
  {/if}
  <textarea
    bind:this={box}
    bind:value={text}
    rows="1"
    placeholder={keyless ? "Add a provider key in Settings to start talking" : app.busy ? "OSCAR is answering. Esc stops it." : "Talk to OSCAR"}
    disabled={keyless}
    aria-label="Message to OSCAR"
    onkeydown={keydown}
    onpaste={(e) => e.clipboardData?.files.length && (e.preventDefault(), add(e.clipboardData.files))}
  ></textarea>
  <div class="tools">
    <input bind:this={input} type="file" multiple hidden onchange={() => input.files && add(input.files).then(() => (input.value = ""))} />
    <div class="add">
      <button class="tool" title="Attach files, or work in a folder" aria-label="Add" aria-haspopup="menu" aria-expanded={adding} onclick={() => (adding = !adding)}><Icon name="plus" /></button>
      {#if adding}
        <div class="addmenu" role="menu">
          <button role="menuitem" onclick={() => ((adding = false), input.click())}><Icon name="attach" size={15} />Attach files</button>
          <button role="menuitem" onclick={() => ((adding = false), app.addFolder())}><Icon name="folder" size={15} />{app.workFolder ? "Change work folder" : "Add folder"}<span class="hint">{app.chat === 0 ? "starts a project" : ""}</span></button>
        </div>
      {/if}
    </div>
    {#if app.settings && !keyless}
      <Permission />
      <button class="tool" class:on={app.settings.search_mode === "on"} class:off={app.settings.search_mode === "off"} title={searchHint[app.settings.search_mode]} onclick={cycleSearch}>
        <Icon name="globe" /><span class="lbl">{searchLabel[app.settings.search_mode]}</span>
      </button>
      <span class="push"></span>
      <div class="model">
        <button class="tool chip" aria-haspopup="dialog" aria-expanded={picking} onclick={() => (picking = !picking)} title={cost?.text}>
          <span class="dot" class:paid={cost && !cost.free} class:unchecked={model && !model.verified}></span>
          <span class="mono">{shortName(app.settings.model, app.models, app.settings.waterfall_profiles)}</span>
          <Icon name="down" size={14} />
        </button>
        {#if picking}<ModelPicker close={() => (picking = false)} />{/if}
      </div>
    {/if}
    {#if app.busy}
      <button class="send stop" title="Stop (Esc)" aria-label="Stop" onclick={() => app.stop()}><Icon name="stop" /></button>
    {:else}
      <button class="send" title="Send (Enter)" aria-label="Send" disabled={!canSend} onclick={send}><Icon name="up" /></button>
    {/if}
  </div>
</div>

<style>
  .composer { position: relative; background: var(--raised); border: 1px solid var(--rule-2); border-radius: 14px; box-shadow: var(--shadow); transition: border-color var(--fast) var(--ease), box-shadow var(--fast) var(--ease); }
  .composer:focus-within { border-color: color-mix(in srgb, var(--accent-fill) 45%, var(--rule-2)); }
  .dragging { border-style: dashed; border-color: var(--accent-fill); }
  textarea { display: block; width: 100%; resize: none; border: 0; background: none; outline: none; padding: 14px 16px 4px; min-height: 52px; max-height: 240px; line-height: 1.55; }
  textarea::placeholder { color: var(--ink-3); }
  textarea:disabled { cursor: not-allowed; }
  .files { display: flex; flex-wrap: wrap; gap: 6px; padding: 10px 10px 0; }
  .file { display: inline-flex; align-items: center; gap: 6px; max-width: 260px; height: 30px; padding: 0 4px 0 10px; border-radius: 8px; background: var(--sunk); font-size: 13px; }
  .fname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .size { color: var(--ink-3); font-size: 12px; }
  .file button { display: grid; place-items: center; width: 22px; height: 22px; border-radius: 6px; color: var(--ink-3); }
  .file button:hover { background: var(--hover); color: var(--ink); }
  .reading { padding-right: 10px; color: var(--ink-3); }
  .tools { display: flex; align-items: center; gap: 2px; padding: 6px 8px 8px; }
  .tool { display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 9px; border-radius: 8px; color: var(--ink-2); font-size: 13px; white-space: nowrap; }
  .tool:hover, .tool[aria-expanded="true"] { background: var(--sunk); color: var(--ink); }
  .tool.on { color: var(--accent); }
  .tool.off { color: var(--ink-3); }
  .push { flex: 1; }
  .add { position: relative; }
  .addmenu { position: absolute; bottom: 40px; left: 0; z-index: 30; width: 230px; padding: 6px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); animation: rise var(--fast) var(--ease); }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
  .addmenu button { width: 100%; display: flex; align-items: center; gap: 10px; height: 34px; padding: 0 10px; border-radius: 8px; font-size: 13.5px; color: var(--ink-2); text-align: left; }
  .addmenu button:hover, .addmenu button:focus-visible { background: var(--hover); color: var(--ink); outline: none; }
  .hint { margin-left: auto; font-size: 12px; color: var(--ink-4); }
  @media (prefers-reduced-motion: reduce) { .addmenu { animation: none; } }
  .model { position: relative; }
  .chip .mono { max-width: 200px; overflow: hidden; text-overflow: ellipsis; }
  .dot { width: 6px; height: 6px; border-radius: 50%; background: var(--sage); }
  .dot.unchecked { background: transparent; border: 1.5px solid var(--ink-3); }
  .dot.paid { background: var(--warn); }
  .send { width: 34px; height: 34px; margin-left: 4px; border-radius: 10px; background: var(--ink); color: var(--paper); display: grid; place-items: center; transition: opacity var(--fast) var(--ease), transform var(--fast) var(--ease); }
  .send:disabled { opacity: .22; cursor: default; }
  .send:not(:disabled):active { transform: scale(.94); }
  .stop { background: var(--accent-fill); color: #fff; }
  @container (max-width: 700px) { .lbl { display: none; } }
</style>
