<!--
  Made: everything OSCAR made, as real covers on shelves by kind, newest first. A thing with
  several versions is one stack with its count. A click opens it in the sheet beside the page.
  Two looks while the direction is picked: "sheet" (a contact sheet) and "rows" (the newest
  large, the rest as compact rows). localStorage "oscar.madeLook" picks one.
-->
<script lang="ts">
  import { app, utc } from "../lib/state.svelte";
  import type { Artifact } from "../lib/types";
  import Icon from "./Icon.svelte";

  let look = $state<"sheet" | "rows">((() => { try { return localStorage.getItem("oscar.madeLook") === "rows" ? "rows" : "sheet"; } catch { return "sheet"; } })());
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
  const hero = $derived(look === "rows" && !query ? shown[0] : undefined);

  // Each newest cover, read once.
  $effect(() => {
    for (const a of app.made) {
      const v = newest(a);
      const key = `${a.id}/${v.n}`;
      if (v.preview[0] && !covers[key]) app.pageImage(a.id, v.n, v.preview[0]).then((url) => (covers[key] = url), () => {});
    }
  });
  const cover = (a: Artifact) => covers[`${a.id}/${newest(a).n}`];
  const ext = (a: Artifact) => (newest(a).files.find((f) => !f.includes("/"))?.split(".").pop() ?? "").toUpperCase();
  function day(a: Artifact) {
    const d = when(a);
    return d.toDateString() === new Date().toDateString()
      ? d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })
      : d.toLocaleDateString(undefined, { day: "numeric", month: "short" });
  }
  const what = (a: Artifact) => {
    const v = newest(a);
    if (a.kind === "deck") return `${v.pages} slides`;
    if (a.kind === "doc" && v.pages) return `${v.pages} ${v.pages === 1 ? "page" : "pages"}`;
    return v.files.filter((f) => !f.includes("/")).map((f) => f.split(".").pop()?.toUpperCase()).join(", ");
  };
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

{#snippet paper(a: Artifact, big = false)}
  <span class="paper" class:deck={a.kind === "deck"} class:big class:stack={a.versions.length > 1} class:on={app.sheet?.id === a.id}>
    {#if a.versions.length > 1}<i class="leaf two"></i><i class="leaf one"></i>{/if}
    <span class="face">{#if cover(a)}<img src={cover(a)} alt="" />{:else if !newest(a).preview.length}<span class="ext mono">{ext(a)}</span>{/if}</span>
    {#if a.versions.length > 1}<span class="vs mono" title="{a.versions.length} versions">v{a.versions.length}</span>{/if}
  </span>
{/snippet}

<main class="made" class:rows={look === "rows"}>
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
    {:else if look === "sheet"}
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
    {:else}
      <div class="split">
        {#if hero}
          <button class="hero" onclick={() => app.openSheet(hero.id)}>
            {@render paper(hero, true)}
            <span class="name">{hero.name}</span>
            <span class="meta">{what(hero)} · {day(hero)}</span>
          </button>
        {/if}
        <div class="list">
          {#each shelves as s (s.kind)}
            <section>
              <h2>{s.label} <span>{s.items.length}</span></h2>
              {#each s.items.filter((a) => a !== hero) as a (a.id)}
                <button class="row" class:on={app.sheet?.id === a.id} onclick={() => app.openSheet(a.id)} title={a.name}>
                  {@render paper(a)}
                  <span class="name">{a.name}</span>
                  <span class="meta">{what(a)}</span>
                  <span class="meta when">{day(a)}</span>
                </button>
              {/each}
            </section>
          {/each}
        </div>
      </div>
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
  .ext { font-size: 12px; letter-spacing: .08em; color: rgb(25 27 29 / .5); }
  .vs { position: absolute; right: 6px; bottom: 6px; padding: 1px 6px; border-radius: 6px; font-size: 11px; background: rgb(25 27 29 / .72); color: #fcf8f5; }
  .thing:hover .paper, .hero:hover .paper { transform: translateY(-2px); }

  /* Look A, the contact sheet: every cover the same height, names under them. */
  .sheetgrid { display: flex; flex-wrap: wrap; align-items: flex-start; gap: 22px 26px; }
  .thing { display: grid; gap: 4px; justify-items: start; text-align: left; max-width: 260px; --h: 136px; }
  .thing .paper { margin: 10px 10px 0 0; }
  .thing .name { margin-top: 8px; font-size: 14px; line-height: 1.3; color: var(--ink); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; max-width: 100%; }
  .meta { font-size: 12px; color: var(--ink-3); white-space: nowrap; }
  .sheetgrid .thing:has(.paper:not(.deck)) { max-width: 160px; }

  /* Look B: the newest large on the left, everything else as rows on shelves. */
  .split { display: grid; grid-template-columns: minmax(320px, 1fr) minmax(360px, 1.1fr); gap: 48px; padding-top: 22px; align-items: start; }
  .hero { position: sticky; top: 0; display: grid; gap: 6px; justify-items: start; text-align: left; --h: 300px; }
  .hero .paper:not(.deck) { --h: 380px; }
  .hero .paper.deck { height: auto; width: min(100%, 560px); }
  .hero .name { margin-top: 14px; font-size: 22px; line-height: 1.25; }
  .list section:first-child { padding-top: 0; }
  .row { display: grid; grid-template-columns: 72px 1fr auto auto; align-items: center; gap: 14px; width: 100%; padding: 6px 10px 6px 6px; border-radius: 10px; text-align: left; --h: 40px; }
  .row:hover { background: var(--hover); }
  .row.on { background: var(--sunk); }
  .row .paper { justify-self: center; }
  .row .paper.stack { margin: 4px 4px 0 0; }
  .row .leaf.one { transform: translate(3px, -3px); }
  .row .leaf.two { display: none; }
  .row .vs { right: -6px; bottom: -6px; font-size: 10px; padding: 0 4px; }
  .row .ext { font-size: 9px; }
  .row .name { font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .when { min-width: 48px; text-align: right; }
  @media (max-width: 900px) { .split { grid-template-columns: 1fr; } .hero { position: static; } }
  @media (prefers-reduced-motion: reduce) { .paper, .find { transition: none; } .find input { animation: none; } .thing:hover .paper, .hero:hover .paper { transform: none; } }
</style>
