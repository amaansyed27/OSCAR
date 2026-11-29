<!--
  A reply's body. Markdown and interactive views render as they stream; a view still being
  written shows as a quiet placeholder, never raw JSON. Citation chips open a small peek.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { enhance } from "../lib/enhance";
  import { CARET, pieces, viewNoun } from "../lib/markdown";
  import type { ReplyDetails } from "../lib/types";
  import View from "./rich/View.svelte";

  let { id, text, streaming = false, details }: { id: number; text: string; streaming?: boolean; details?: ReplyDetails } = $props();
  // While streaming, a caret marker rides at the end of the text so it sits after the last word.
  const parts = $derived(pieces(streaming ? `${text}${CARET}` : text, streaming));
  let peek = $state<{ x: number; y: number; title: string; body: string; url?: string } | null>(null);

  async function cite(ref: string, el: HTMLElement) {
    const box = el.getBoundingClientRect();
    const at = { x: Math.min(box.left, innerWidth - 340), y: box.bottom + 6 };
    if (ref.startsWith("#")) {
      const m = await app.call("source", Number(ref.slice(1))).catch(() => null);
      peek = m
        ? { ...at, title: `You, ${new Date(m.created).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}`, body: m.content }
        : { ...at, title: `Message ${ref}`, body: "That message is no longer kept." };
    } else if (ref.startsWith("W")) {
      const s = details?.sources?.find((x) => x.ref === ref);
      peek = { ...at, title: s?.title ?? `Web source ${ref}`, body: s?.url ?? "Source not recorded.", url: s?.url };
    } else {
      const [, attachment = "", chunk = "0"] = ref.split(":");
      const info = await app.call("attachmentPreview", { id: attachment, chunk: Number(chunk) }).catch(() => null);
      peek = { ...at, title: `${info?.name ?? "Document"} · part ${Number(chunk) + 1}`, body: info?.text?.slice(0, 600) ?? "This passage is not available." };
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (peek = null)} onscroll={() => (peek = null)} />

<div class="reply" class:streaming>
  {#each parts as part, i (part.kind === "view" ? `v${part.index}` : `${part.kind}${i}`)}
    {#if part.kind === "md"}
      <div class="md" use:enhance={{ dark: app.theme === "dark", html: part.html, cite, open: streaming || id <= 0 ? undefined : (source, lang, n) => app.openCanvas(id, `${lang || "text"} ${n + 1}`, lang, source) }}>{@html part.html}</div>
    {:else if part.kind === "view"}
      {#if app.settings?.rich_ui === false}
        <pre><code>{part.source}</code></pre>
      {:else}
        <View spec={part.spec} message={id} index={part.index} source={part.source} />
      {/if}
    {:else if part.kind === "pending"}
      <div class="pending" role="status"><span class="shimmer"></span>Building a {viewNoun(part.type)}…</div>
    {:else}
      <p class="quiet-note">A view in this reply couldn't be read, so its data is shown as written.</p>
      <pre><code>{part.source}</code></pre>
    {/if}
  {/each}
</div>

{#if peek}
  <button class="scrim" aria-label="Close" onclick={() => (peek = null)}></button>
  <div class="peek" style:left="{peek.x}px" style:top="{peek.y}px" role="dialog" aria-label={peek.title}>
    <b>{peek.title}</b>
    <p>{peek.body}</p>
    {#if peek.url}<button class="open" onclick={() => app.openLink(peek!.url!)}>Open in browser</button>{/if}
  </div>
{/if}

<style>
  .reply { font-size: 16px; line-height: 1.65; overflow-wrap: anywhere; }
  .md :global(p) { margin: 0 0 12px; }
  .md :global(h1), .md :global(h2), .md :global(h3) { font-weight: 300; line-height: 1.25; margin: 22px 0 8px; }
  .md :global(h1) { font-size: 24px; }
  .md :global(h2) { font-size: 21px; }
  .md :global(h3) { font-size: 18.5px; }
  .md :global(h4) { font-size: 16px; font-weight: 400; margin: 18px 0 6px; }
  .md:first-child > :global(:first-child) { margin-top: 0; }
  .md :global(ul), .md :global(ol) { margin: 0 0 12px; padding-left: 22px; }
  .md :global(li) { margin: 3px 0; }
  .md :global(li::marker) { color: var(--ink-3); }
  .md :global(strong) { font-weight: 400; color: var(--ink); background: linear-gradient(transparent 58%, var(--accent-soft) 58%, var(--accent-soft) 94%, transparent 94%); padding: 0 1px; }
  .md :global(a) { color: var(--accent); text-decoration-thickness: 1px; text-underline-offset: 3px; }
  .md :global(blockquote) { margin: 12px 0 14px; padding: 2px 0 2px 16px; border-left: 2px solid var(--rule-2); color: var(--ink-2); }
  .md :global(hr) { border: 0; border-top: 1px solid var(--rule); margin: 20px 0; }
  .md :global(:not(pre) > code) { font-family: "DM Mono", monospace; font-size: .86em; padding: 1px 5px; border-radius: 5px; background: var(--sunk); }
  .reply :global(pre) { position: relative; margin: 14px 0 16px; padding: 0 0 14px; border-radius: 12px; background: var(--sunk); border: 1px solid var(--rule); overflow: auto; font-size: 13px; line-height: 1.6; }
  .reply :global(pre code) { display: block; padding: 0 16px; font-family: "DM Mono", monospace; white-space: pre; }
  .reply :global(pre > code:first-child) { padding-top: 14px; }
  .reply :global(.code-bar) { position: sticky; left: 0; display: flex; justify-content: space-between; align-items: center; padding: 6px 8px 6px 16px; margin-bottom: 8px; border-bottom: 1px solid var(--rule); font-family: "DM Mono", monospace; font-size: 11.5px; color: var(--ink-3); }
  .reply :global(.code-bar span + button) { margin-left: auto; }
  .reply :global(.code-bar button) { padding: 3px 8px; border-radius: 6px; font-size: 12px; color: var(--ink-2); }
  .reply :global(.code-bar button:hover) { background: var(--hover); color: var(--ink); }
  .md :global(table) { border-collapse: collapse; margin: 12px 0 16px; font-size: 14.5px; display: block; overflow-x: auto; }
  .md :global(th) { text-align: left; font-weight: 400; color: var(--ink-3); font-size: 12.5px; border-bottom: 1px solid var(--rule-2); padding: 4px 14px 8px 0; }
  .md :global(td) { border-bottom: 1px solid var(--rule); padding: 8px 14px 8px 0; }
  .md :global(cite) { font-style: normal; font-family: "DM Mono", monospace; font-size: 11px; color: var(--accent); background: var(--accent-soft); border-radius: 4px; padding: 1px 5px; vertical-align: 1px; cursor: pointer; white-space: nowrap; }
  .md :global(cite:hover) { background: color-mix(in srgb, var(--accent-fill) 24%, transparent); }
  .md :global(.diagram) { margin: 14px 0; padding: 16px; border: 1px solid var(--rule); border-radius: 12px; background: var(--raised); overflow: auto; }
  .md :global(.katex-display) { overflow-x: auto; padding: 4px 0; }
  .reply :global(.quiet-note) { font-size: 13px; color: var(--ink-3); margin: 8px 0 4px; }
  /* Code colours, from the palette. */
  .md :global(.hljs-keyword), .md :global(.hljs-built_in) { color: var(--accent); }
  .md :global(.hljs-string), .md :global(.hljs-attr) { color: var(--sage); }
  .md :global(.hljs-number), .md :global(.hljs-literal) { color: var(--blue); }
  .md :global(.hljs-comment) { color: var(--ink-3); font-style: italic; }
  .md :global(.hljs-title), .md :global(.hljs-function) { color: var(--ink); }

  .pending { display: flex; align-items: center; gap: 12px; margin: 16px 0; padding: 18px; border: 1px dashed var(--rule-2); border-radius: 12px; color: var(--ink-3); font-size: 14px; }
  .shimmer { width: 56px; height: 8px; border-radius: 4px; background: linear-gradient(90deg, var(--rule) 0%, var(--accent-soft) 50%, var(--rule) 100%); background-size: 200% 100%; animation: shimmer 1.2s linear infinite; }
  @keyframes shimmer { to { background-position: -200% 0; } }
  .reply :global(.caret) { display: inline-block; width: 7px; height: 17px; margin-left: 2px; vertical-align: -3px; border-radius: 1px; background: var(--accent-fill); animation: blink 1s steps(2) infinite; }
  @keyframes blink { 50% { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .reply :global(.caret), .shimmer { animation: none; } }

  .scrim { position: fixed; inset: 0; z-index: 40; cursor: default; }
  .peek { position: fixed; z-index: 41; width: 320px; max-height: 260px; overflow: auto; padding: 12px 14px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); font-size: 13.5px; line-height: 1.5; animation: pop var(--fast) var(--ease); }
  .peek b { display: block; font-weight: 400; font-size: 12px; color: var(--ink-3); margin-bottom: 4px; }
  .peek p { margin: 0; white-space: pre-wrap; }
  .open { margin-top: 8px; color: var(--accent); font-size: 13px; }
  @keyframes pop { from { opacity: 0; transform: translateY(-3px); } }
</style>
