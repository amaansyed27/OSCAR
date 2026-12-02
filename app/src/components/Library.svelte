<!--
  Made: everything OSCAR made, as real covers on shelves by kind, newest first. A thing with
  several versions is one stack with its count. A click opens it in the sheet beside the page.
  Something with no page preview (LaTeX source, code output) shows its own first lines, or
  the image it is.
-->
<script lang="ts">
  import { app, utc, madeWhen } from "../lib/state.svelte";
  import type { Artifact } from "../lib/types";
  import Icon from "./Icon.svelte";

  let finding = $state(false);
  let query = $state("");
  let find = $state<HTMLInputElement>();
  let covers = $state<Record<string, string>>({});

  $effect(() => {
    void app.loadMade().then(() => app.seeMade());
  });
  const newest = (a: Artifact) => a.versions.at(-1)!;
  const when = (a: Artifact) => utc(newest(a).at || a.created);
  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return app.made
      .filter((a) => !q || a.name.toLowerCase().includes(q) || a.title.toLowerCase().includes(q))
      .sort((x, y) => +when(y) - +when(x));
  });
  const SHELVES: [Artifact["kind"], string][] = [["deck", "Decks"], ["doc", "Documents"], ["run", "From code"]];
  const shelves = $derived(
    SHELVES.map(([kind, label]) => ({ kind, label, items: shown.filter((a) => a.kind === kind) }))
      .filter((s) => s.items.length)
      .sort((x, y) => +when(y.items[0]!) - +when(x.items[0]!)),
  );

  // Each newest cover, read once: its first page; else the image it made; else its first lines.
  let lines = $state<Record<string, string>>({});
  const IMAGE = /\.(png|jpe?g|gif|webp|svg)$/i;
  const TEXT = /\.(tex|md|txt|py|js|ts|csv|json|html|css|typ)$/i;
  $effect(() => {
    for (const a of app.made) {
      const v = newest(a);
      const key = `${a.id}/${v.n}`;
      if (covers[key] || lines[key]) continue;
      const main = v.files.filter((f) => !f.includes("/"));
      const image = main.find((f) => IMAGE.test(f));
      const text = main.find((f) => TEXT.test(f));
      if (v.preview[0]) app.pageImage(a.id, v.n, v.preview[0]).then((url) => (covers[key] = url), () => {});
      else if (image) app.call("artifactFile", { artifact: a.id, version: v.n, file: image }).then((f) => (covers[key] = `data:${image.endsWith(".svg") ? "image/svg+xml" : "image/" + image.split(".").pop()};base64,${f.base64}`), () => {});
      else if (text) app.call("artifactFile", { artifact: a.id, version: v.n, file: text }).then((f) => (lines[key] = firstLines(f.base64)), () => {});
    }
  });
  // The first lines that say something: LaTeX's preamble and formatting left out, its words kept.
  const KEEP = /\\(?:textbf|textit|emph|title|section|subsection|underline|text)\*?\{([^}]*)\}/g;
  const COMMAND = /\\[a-zA-Z@]+\*?(\[[^\]]*\])?(\{[^}]*\})*/g;
  function firstLines(b64: string) {
    const text = new TextDecoder().decode(Uint8Array.from(atob(b64), (c) => c.charCodeAt(0)));
    const start = text.indexOf("\\begin{document}");
    const body = start >= 0 ? text.slice(start + 16) : text;
    return body
      .split("\n")
      .map((l) => l.replace(/(^|[^\\])%.*/, "$1").replace(KEEP, " $1 ").replace(COMMAND, " ").replace(/[{}$\\^_&]/g, " ").replace(/\s+/g, " ").trim())
      .filter((l) => /[a-z]{2}/i.test(l))
      .slice(0, 16)
      .join("\n");
  }
  const cover = (a: Artifact) => covers[`${a.id}/${newest(a).n}`];
  const text = (a: Artifact) => lines[`${a.id}/${newest(a).n}`];
  const day = (a: Artifact) => madeWhen(newest(a).at || a.created);
  function toggleFind() {
    finding = !finding;
    if (finding) queueMicrotask(() => find?.focus());
    else query = "";
  }
  function keys(e: KeyboardEvent) {
    if (e.key === "Escape" && finding && !app.sheet) toggleFind();
    else if (e.key === "/" && !finding && !(e.target as HTMLElement).closest("input, textarea, [contenteditable]")) {
      e.preventDefault();
      toggleFind();
    }
  }
</script>

<svelte:window onkeydown={keys} />

{#snippet paper(a: Artifact)}
  <span class="paper" class:deck={a.kind === "deck"} class:stack={a.versions.length > 1} class:on={app.sheet?.id === a.id}>
    {#if a.versions.length > 1}<i class="leaf two"></i><i class="leaf one"></i>{/if}
    <span class="face">{#if cover(a)}<img src={cover(a)} alt="" />{:else if text(a)}<span class="lines">{text(a)}</span>{/if}</span>
    {#if a.versions.length > 1}<span class="vs mono" title="{a.versions.length} versions">v{a.versions.length}</span>{/if}
  </span>
{/snippet}

<main class="made">
  <header>
    <h1>Made</h1>
    <span class="count">{app.made.length}</span>
    <span class="find" class:open={finding}>
      {#if finding}<input bind:this={find} bind:value={query} placeholder="Find by name" aria-label="Find by name" />{/if}
      <button class="icon" onclick={toggleFind} title={finding ? "Close" : "Find (/)"} aria-label={finding ? "Close find" : "Find"}><Icon name={finding ? "x" : "search"} size={16} /></button>
    </span>
  </header>

  <div class="body scroll">
    {#if !app.made.length}
      <p class="none">Nothing made yet. Ask for a deck or a document and it lands here.</p>
    {:else if !shown.length}
      <p class="none">Nothing called “{query}”.</p>
    {:else}
      {#each shelves as s (s.kind)}
        <section>
          <h2>{s.label} <span>{s.items.length}</span></h2>
          <div class="sheetgrid">
            {#each s.items as a (a.id)}
              <button class="thing" onclick={() => app.openSheet(a.id)} title={a.name}>
                {@render paper(a)}
                <span class="name">{a.name}</span>
                <span class="meta">{day(a)}</span>
              </button>
            {/each}
          </div>
        </section>
      {/each}
    {/if}
  </div>
</main>

<style>
  .made { flex: 1; min-width: 0; height: 100vh; display: grid; grid-template-rows: auto 1fr; --leaf: #fff; --leaf-2: #f4efe9; }
  :global([data-theme="dark"]) .made { --leaf: #e9e4de; --leaf-2: #5d5a56; }
  header { display: flex; align-items: center; gap: 12px; height: 52px; padding: 0 20px 0 32px; border-bottom: 1px solid var(--rule); }
  h1 { margin: 0; font-weight: 400; font-size: 15px; }
  .count { font-size: 13px; color: var(--ink-3); }
  .find { margin-left: auto; display: flex; align-items: center; gap: 4px; height: 34px; border-radius: 9px; transition: background var(--fast) var(--ease); }
  .find.open { background: var(--sunk); padding-left: 12px; }
  .find input { width: 220px; border: 0; outline: none; background: none; font-size: 14px; animation: grow var(--mid) var(--ease); }
  @keyframes grow { from { width: 0; opacity: 0; } }
  .icon { display: grid; place-items: center; width: 34px; height: 34px; border-radius: 9px; color: var(--ink-3); }
  .icon:hover { color: var(--ink); background: var(--hover); }
  .body { min-height: 0; overflow: auto; padding: 8px 32px 40px; }
  .none { margin: 32px 0; color: var(--ink-3); font-size: 14px; }
  section { padding-top: 18px; }
  h2 { display: flex; gap: 8px; margin: 0 0 14px; font-weight: 400; font-size: 12px; color: var(--ink-3); letter-spacing: .02em; }
  h2 span { color: var(--ink-4); }

  /* A cover: the real first page, as paper. A stack has leaves behind it. */
  .paper { position: relative; display: block; flex: none; height: var(--h, 150px); aspect-ratio: 1 / 1.414; transition: transform var(--fast) var(--ease); }
  .paper.deck { aspect-ratio: 16 / 9; }
  .face, .leaf { position: absolute; inset: 0; border-radius: 3px; box-shadow: 0 0 0 1px var(--rule-2); }
  .face { display: grid; place-items: center; overflow: hidden; background: var(--leaf); box-shadow: 0 0 0 1px var(--rule-2), var(--shadow); }
  .face img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .leaf { background: var(--leaf-2); }
  .leaf.one { transform: translate(5px, -5px); }
  .leaf.two { transform: translate(10px, -10px); opacity: .6; }
  .paper.stack { margin: 10px 10px 0 0; }
  .paper.on .face { box-shadow: 0 0 0 2px var(--accent-fill), var(--shadow); }
  /* Its own first lines, set as a page at half size (small type renders cleaner scaled). */
  .lines { position: absolute; top: 0; left: 0; width: 200%; height: 200%; padding: 22px 18px; transform: scale(.5); transform-origin: 0 0; font-size: 8px; line-height: 1.6; white-space: pre-line; overflow: hidden; color: rgb(25 27 29 / .5); }
  .lines::first-line { font-weight: 600; font-size: 13px; color: rgb(25 27 29 / .9); }
  .vs { position: absolute; right: 6px; bottom: 6px; padding: 1px 6px; border-radius: 6px; font-size: 11px; background: rgb(25 27 29 / .72); color: #fcf8f5; }
  .thing:hover .paper { transform: translateY(-2px); }

  /* A contact sheet: every cover the same height, names under them. */
  .sheetgrid { display: flex; flex-wrap: wrap; align-items: flex-start; gap: 22px 26px; }
  .thing { display: grid; gap: 4px; justify-items: start; text-align: left; max-width: 260px; --h: 136px; }
  .thing .paper { margin: 10px 10px 0 0; }
  .thing .name { margin-top: 8px; font-size: 14px; line-height: 1.3; color: var(--ink); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; max-width: 100%; }
  .meta { font-size: 12px; color: var(--ink-3); white-space: nowrap; }
  .sheetgrid .thing:has(.paper:not(.deck)) { max-width: 160px; }

  @media (prefers-reduced-motion: reduce) { .paper, .find { transition: none; } .find input { animation: none; } .thing:hover .paper { transform: none; } }
</style>
