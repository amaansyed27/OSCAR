<!--
  What a reply made, as small cards under it: the cover, the title and the newest version.
  A click opens it in the sheet beside the conversation.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import type { Artifact } from "../lib/types";

  let { reply }: { reply: number } = $props();
  let made = $state<Artifact[]>([]);
  let covers = $state<Record<number, string>>({});
  $effect(() => {
    void app.sheet?.versions.length; // a revision made from the sheet shows its new version here
    app.call("artifactsOf", reply).then((list) => {
      made = list;
      for (const a of list) {
        const v = a.versions.at(-1);
        if (v?.preview[0]) app.pageImage(a.id, v.n, v.preview[0]).then((url) => (covers[a.id] = url), () => {});
      }
    }, () => (made = []));
  });
  const what = (a: Artifact) => {
    const v = a.versions.at(-1)!;
    if (a.kind === "run") return `${v.files.length} ${v.files.length === 1 ? "file" : "files"}`;
    return `${a.kind === "deck" ? "Deck" : "Document"} · ${v.pages} ${a.kind === "deck" ? "slides" : v.pages === 1 ? "page" : "pages"}`;
  };
</script>

{#if made.length}
  <div class="made">
    {#each made as a (a.id)}
      <button class="card" class:on={app.sheet?.id === a.id} onclick={() => app.openSheet(a.id)} title="Open {a.title}">
        <span class="cover" class:deck={a.kind === "deck"}>{#if covers[a.id]}<img src={covers[a.id]} alt="" />{/if}</span>
        <span class="text"><b>{a.title}</b><span>{what(a)}</span></span>
        <span class="mono v">v{a.versions.at(-1)?.n}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .made { display: flex; flex-wrap: wrap; gap: 8px; margin: 4px 0 10px; }
  .card { display: flex; align-items: center; gap: 12px; max-width: 100%; padding: 7px 12px 7px 7px; border-radius: 12px; background: var(--raised); box-shadow: 0 0 0 1px var(--rule-2); text-align: left; transition: box-shadow var(--fast) var(--ease); }
  .card:hover { box-shadow: 0 0 0 1px var(--rule-2), var(--shadow); }
  .card.on { box-shadow: 0 0 0 1.5px var(--accent-fill); }
  .cover { flex: none; width: 42px; aspect-ratio: 1 / 1.414; border-radius: 3px; overflow: hidden; background: #fff; box-shadow: 0 0 0 1px var(--rule); }
  .cover.deck { width: 64px; aspect-ratio: 16 / 9; }
  .cover img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .text { display: grid; min-width: 0; line-height: 1.3; }
  .text b { font-weight: 400; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .text span { font-size: 12px; color: var(--ink-3); }
  .v { margin-left: 6px; font-size: 11.5px; color: var(--ink-3); }
</style>
