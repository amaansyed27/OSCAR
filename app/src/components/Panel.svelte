<!--
  What this conversation drew on: the pages OSCAR read and the memories it used, newest
  first. It appears only when there is something to list.
-->
<script lang="ts" module>
  import { app } from "../lib/state.svelte";
  export type Drawn = { sources: { ref: string; title: string; url: string }[]; memories: { source: number; text: string }[] };
  /** Gathered from the replies on screen, deduplicated, newest first. */
  export function drawn(): Drawn {
    const sources = new Map<string, Drawn["sources"][number]>();
    const memories = new Map<number, Drawn["memories"][number]>();
    const replies = app.rows.filter((r) => r.role === "assistant" && !r.superseded_by).sort((a, b) => b.id - a.id);
    for (const r of replies) {
      const d = app.details[r.id];
      for (const s of d?.sources ?? []) if (!sources.has(s.url)) sources.set(s.url, s);
      for (const m of d?.memories ?? []) if (!m.replaced && !memories.has(m.source)) memories.set(m.source, m);
    }
    return { sources: [...sources.values()], memories: [...memories.values()] };
  }
</script>

<script lang="ts">
  import Icon from "./Icon.svelte";
  let { items, close }: { items: Drawn; close: () => void } = $props();
  let all = $state(false);
  const host = (url: string) => {
    try {
      return new URL(url).hostname.replace(/^www\./, "");
    } catch {
      return url;
    }
  };
  const shown = $derived(all ? items.sources : items.sources.slice(0, 6));
</script>

<aside class="panel" aria-label="What this conversation drew on">
  <button class="close" onclick={close} title="Hide this panel" aria-label="Hide this panel"><Icon name="x" size={14} /></button>
  {#if items.sources.length}
    <section>
      <h2>Sources <span>{items.sources.length}</span></h2>
      {#each shown as s (s.url)}
        <button class="item" onclick={() => app.openLink(s.url)} title={s.url}>
          <span class="t">{s.title || host(s.url)}</span>
          <span class="h mono">{host(s.url)}</span>
        </button>
      {/each}
      {#if items.sources.length > 6}<button class="more" onclick={() => (all = !all)}>{all ? "Show fewer" : `${items.sources.length - 6} more`}</button>{/if}
    </section>
  {/if}
  {#if items.memories.length}
    <section>
      <h2>From memory <span>{items.memories.length}</span></h2>
      {#each items.memories.slice(0, 6) as m (m.source)}
        <p class="mem">{m.text}</p>
      {/each}
    </section>
  {/if}
</aside>

<style>
  .panel { position: relative; padding: 12px 14px 8px; border-radius: 14px; background: var(--raised); box-shadow: var(--shadow); border: 1px solid var(--rule); font-size: 13px; animation: in var(--mid) var(--ease); }
  section + section { margin-top: 10px; padding-top: 10px; border-top: 1px solid var(--rule); }
  h2 { margin: 0 0 6px; font-size: 12px; font-weight: 400; color: var(--ink-3); letter-spacing: .02em; }
  h2 span { margin-left: 4px; color: var(--ink-4); }
  .item { display: grid; width: calc(100% + 12px); padding: 5px 6px; margin: 0 -6px; border-radius: 8px; text-align: left; }
  .item:hover { background: var(--hover); }
  .t { color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .h { font-size: 11px; color: var(--ink-3); }
  .mem { margin: 0 0 6px; color: var(--ink-2); line-height: 1.45; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .more { margin-top: 2px; font-size: 12px; color: var(--ink-3); }
  .more:hover { color: var(--ink); }
  .close { position: absolute; top: 8px; right: 8px; display: grid; place-items: center; width: 24px; height: 24px; border-radius: 6px; color: var(--ink-3); }
  .close:hover { background: var(--hover); color: var(--ink); }
  @keyframes in { from { opacity: 0; transform: translateY(-4px); } }
</style>
