<!--
  Something OSCAR made, open beside the conversation: the page at the sheet's full width, a
  filmstrip of every page, the versions as a trail, and the files to open, show or save. Old
  versions are kept read-only; picking one only shows it.
-->
<script lang="ts">
  import { app, madeWhen } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  const a = $derived(app.sheet!);
  let n = $state(0); // the version shown; 0 is the newest
  let page = $state(0);
  let file = $state("");
  let status = $state("");
  const v = $derived(a.versions.find((x) => x.n === n) ?? a.versions.at(-1)!);
  const unit = $derived(a.kind === "deck" ? "slide" : "page");
  // A new artifact or a new version resets the view to its newest version.
  $effect(() => {
    void a.id;
    void a.versions.length;
    n = a.versions.at(-1)?.n ?? 0;
  });
  $effect(() => {
    void v.n;
    page = Math.min(page, Math.max(0, v.preview.length - 1));
    if (!v.files.includes(file)) file = v.files[0] ?? "";
  });
  let shown = $state("");
  $effect(() => {
    const f = v.preview[page];
    if (!f) return void (shown = "");
    const id = a.id, at = v.n;
    app.pageImage(id, at, f).then((url) => {
      if (a.id === id && v.n === at && v.preview[page] === f) shown = url;
    }, () => (shown = ""));
  });
  let thumbs = $state<Record<string, string>>({});
  $effect(() => {
    const id = a.id, at = v.n;
    for (const f of v.preview) {
      const key = `${id}/${at}/${f}`;
      if (!thumbs[key]) app.pageImage(id, at, f).then((url) => (thumbs[key] = url), () => {});
    }
  });
  let strip = $state<HTMLDivElement>();
  function pick(i: number) {
    page = i;
    strip?.children[i]?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
  function keys(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, textarea, [contenteditable]")) return;
    if (e.key === "ArrowRight" && page < v.preview.length - 1) pick(page + 1);
    else if (e.key === "ArrowLeft" && page > 0) pick(page - 1);
    else if (e.key === "Escape") app.sheet = null;
  }
  async function act(how: "open" | "reveal" | "save") {
    if (!file) return;
    try {
      const where = await app.artifactFile(a.id, v.n, file, how);
      status = how === "save" ? (where ? `Saved to ${where}` : "") : "";
    } catch (e) {
      status = (e as Error).message;
    }
    if (status) setTimeout(() => (status = ""), 4000);
  }
  // "Change slide 3": the composer takes the words; the owner finishes the sentence.
  function change() {
    app.page = "conversation";
    app.prefill = a.kind === "deck" ? `In “${a.name}”, change slide ${page + 1}: ` : `In “${a.name}”, change `;
  }
  const ext = (f: string) => f.split(".").pop()?.toUpperCase() ?? f;
  // A rename: the name, its folder in Creations and its files all follow.
  let naming = $state<string | null>(null);
  async function rename() {
    const to = naming?.trim();
    naming = null;
    if (!to || to === a.name) return;
    try {
      await app.renameMade(a.id, to);
    } catch (e) {
      status = (e as Error).message;
      setTimeout(() => (status = ""), 4000);
    }
  }
</script>

<svelte:window onkeydown={keys} />

<aside class="sheet" aria-label="{a.name}, version {v.n}">
  <header>
    <span class="title">{#if naming !== null}<!-- svelte-ignore a11y_autofocus --><input bind:value={naming} autofocus aria-label="Name" onkeydown={(e) => (e.key === "Enter" ? rename() : e.key === "Escape" && ((naming = null), e.stopPropagation()))} onblur={rename} />{:else}<b role="button" tabindex="0" title="Rename" onclick={() => (naming = a.name)} onkeydown={(e) => e.key === "Enter" && (naming = a.name)}>{a.name}</b>{/if}<span class="mono">{a.kind === "deck" ? "Deck" : a.kind === "doc" ? "Document" : "Files"}</span></span>
    {#if a.versions.length > 1}
      <span class="trail" role="group" aria-label="Versions">
        {#each a.versions as x, i (x.n)}
          {#if i}<i></i>{/if}
          <button class:on={x.n === v.n} aria-pressed={x.n === v.n} onclick={() => (n = x.n)} title="v{x.n} · {x.note}">{x.n}</button>
        {/each}
      </span>
    {/if}
    <button class="close" onclick={() => (app.sheet = null)} title="Close" aria-label="Close"><Icon name="x" size={15} /></button>
  </header>
  <p class="note">
    <span class="mono">v{v.n}</span> · {v.note} · {madeWhen(v.at)}{#if v.n !== a.versions.at(-1)?.n} · kept, read-only{/if}
    {#if v.problems.length}<span class="warn" title={v.problems.join("\n")}> · {v.problems.length} to check</span>{/if}
  </p>

  {#if v.preview.length}
    <div class="stage" class:deck={a.kind === "deck"}>
      {#if shown}<img class="page" class:deck={a.kind === "deck"} src={shown} alt="{unit} {page + 1} of {v.preview.length}" />{:else}<div class="page blank" class:deck={a.kind === "deck"}></div>{/if}
    </div>
    <div class="under">
      <span class="mono count">{unit} {page + 1} / {v.preview.length}</span>
      {#if v.n === a.versions.at(-1)?.n}<button class="link" onclick={change}>Change {a.kind === "deck" ? `slide ${page + 1}` : "a part"}…</button>{/if}
    </div>
    <div class="strip" class:deck={a.kind === "deck"} bind:this={strip} role="listbox" aria-label="Pages">
      {#each v.preview as f, i (f)}
        <button class="thumb" class:on={i === page} class:deck={a.kind === "deck"} role="option" aria-selected={i === page} onclick={() => pick(i)} title="{unit} {i + 1}">
          {#if thumbs[`${a.id}/${v.n}/${f}`]}<img src={thumbs[`${a.id}/${v.n}/${f}`]} alt="" />{/if}
          <span class="mono">{i + 1}</span>
        </button>
      {/each}
    </div>
  {:else}
    <div class="stage files">
      {#each v.files as f (f)}<p class="mono">{f}</p>{/each}
    </div>
  {/if}

  <footer>
    <span class="acts">
      <button class="btn primary" onclick={() => act("open")} disabled={!file}>Open</button>
      <button class="btn" onclick={() => act("reveal")} disabled={!file}>Show in folder</button>
      <button class="btn" onclick={() => act("save")} disabled={!file}>Save as…</button>
    </span>
    {#if v.files.length > 1}
      <span class="files" role="radiogroup" aria-label="Which file">
        {#each v.files as f (f)}<button class="mono" class:on={f === file} role="radio" aria-checked={f === file} onclick={() => (file = f)} title={f}>{ext(f)}</button>{/each}
      </span>
    {/if}
  </footer>
  {#if status}<p class="status" role="status">{status}</p>{/if}
</aside>

<style>
  .sheet { flex: 0 0 min(44vw, 680px); min-width: 0; height: 100vh; display: flex; flex-direction: column; border-left: 1px solid var(--rule); background: var(--paper); animation: in var(--fast) var(--ease); }
  header { display: flex; align-items: center; gap: 12px; height: 52px; padding: 0 12px 0 22px; flex: none; }
  .title { display: flex; align-items: baseline; gap: 10px; min-width: 0; margin-right: auto; }
  .title b { font-weight: 400; font-size: 15px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; cursor: text; border-radius: 6px; padding: 2px 6px; margin: 0 -6px; }
  .title b:hover { background: var(--hover); }
  .title input { flex: 1; min-width: 0; font-size: 15px; padding: 2px 6px; margin: 0 -6px; border: 0; border-radius: 6px; outline: none; background: var(--sunk); box-shadow: 0 0 0 1.5px var(--accent-fill); }
  .title .mono { font-size: 11.5px; color: var(--ink-3); }
  .trail { display: flex; align-items: center; }
  .trail button { display: grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; box-shadow: 0 0 0 1px var(--rule-2); color: var(--ink-3); font-size: 12px; background: var(--paper); }
  .trail button:hover { color: var(--ink); }
  .trail button.on { background: var(--ink); color: var(--paper); box-shadow: none; }
  .trail i { width: 14px; height: 1px; background: var(--rule-2); }
  .close { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 8px; color: var(--ink-3); }
  .close:hover { background: var(--hover); color: var(--ink); }
  .note { margin: 0; padding: 0 22px 10px; font-size: 12.5px; color: var(--ink-3); flex: none; }
  .warn { color: var(--accent); }
  /* The page takes the sheet's width; a tall page scrolls instead of shrinking into grey. */
  .stage { flex: 1 1 auto; min-height: 0; overflow: auto; padding: 4px 22px 0; }
  .page { display: block; width: 100%; height: auto; border-radius: 4px; background: #fff; box-shadow: var(--shadow), 0 0 0 1px var(--rule); }
  .page.blank { aspect-ratio: 1 / 1.414; } .page.blank.deck { aspect-ratio: 16 / 9; }
  .files { display: grid; align-content: start; gap: 4px; padding-top: 12px; font-size: 13px; color: var(--ink-2); }
  .files p { margin: 0; }
  .under { display: flex; justify-content: space-between; align-items: center; padding: 10px 22px 4px; font-size: 12.5px; flex: none; }
  .count { color: var(--ink-3); font-size: 11.5px; }
  .link { color: var(--accent); font-size: 13px; }
  .link:hover { text-decoration: underline; }
  .strip { display: flex; gap: 10px; overflow-x: auto; padding: 8px 22px 14px; flex: none; scrollbar-width: thin; }
  /* A deck's slide is short: it keeps its height, and every slide lays out below it. */
  .stage.deck { flex: none; overflow: visible; }
  .strip.deck { flex: 1 1 auto; min-height: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(118px, 1fr)); align-content: start; overflow: auto; }
  .strip.deck .thumb { height: auto; width: 100%; }
  .thumb { position: relative; flex: none; height: 68px; aspect-ratio: 1 / 1.414; border-radius: 4px; background: #fff; box-shadow: 0 0 0 1px var(--rule-2); overflow: hidden; opacity: .78; transition: opacity var(--fast) var(--ease), box-shadow var(--fast) var(--ease); }
  .thumb.deck { aspect-ratio: 16 / 9; }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .thumb span { position: absolute; right: 4px; bottom: 3px; padding: 0 4px; border-radius: 3px; font-size: 10px; background: rgb(25 27 29 / .55); color: #fff; }
  .thumb:hover { opacity: 1; }
  .thumb.on { opacity: 1; box-shadow: 0 0 0 2px var(--accent-fill); }
  footer { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px 22px 16px; border-top: 1px solid var(--rule); flex: none; }
  .acts { display: flex; gap: 8px; }
  .btn { height: 30px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--rule-2); font-size: 13px; color: var(--ink); }
  .btn:hover:not(:disabled) { background: var(--hover); }
  .btn.primary { background: var(--ink); color: var(--paper); border-color: transparent; }
  .btn:disabled { opacity: .45; }
  .files[role="radiogroup"] { display: flex; gap: 2px; padding: 2px; border-radius: 8px; box-shadow: 0 0 0 1px var(--rule-2); }
  .files[role="radiogroup"] button { height: 24px; padding: 0 8px; border-radius: 6px; font-size: 11px; color: var(--ink-3); }
  .files[role="radiogroup"] button.on { background: var(--sunk); color: var(--ink); }
  .status { margin: 0; padding: 0 22px 12px; font-size: 12.5px; color: var(--ink-2); overflow-wrap: anywhere; }
  @keyframes in { from { opacity: 0; transform: translateX(8px); } }
  @media (prefers-reduced-motion: reduce) { .sheet { animation: none; } .thumb { transition: none; } }
</style>
