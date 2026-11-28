<!--
  Select words in a reply to ask about them. The answer is an aside: shown under the reply,
  kept out of the conversation's context.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  let { reply, within }: { reply: number; within: HTMLElement | undefined } = $props();
  let picked = $state<{ text: string; x: number; y: number } | null>(null);
  let asking = $state(false);
  let question = $state("");

  function read() {
    const s = window.getSelection();
    const text = s?.toString().trim() ?? "";
    if (!s || !within || !text || text.length > 600 || !s.rangeCount || !within.contains(s.anchorNode) || !within.contains(s.focusNode)) {
      if (!asking) picked = null;
      return;
    }
    const r = s.getRangeAt(0).getBoundingClientRect();
    picked = { text, x: Math.min(Math.max(r.left + r.width / 2, 120), innerWidth - 120), y: r.top };
    asking = false;
  }
  $effect(() => {
    if (!within) return;
    const up = () => setTimeout(read);
    const key = (e: KeyboardEvent) => (e.key === "Escape" ? close() : e.shiftKey && up());
    within.addEventListener("mouseup", up);
    within.addEventListener("keyup", key);
    return () => (within.removeEventListener("mouseup", up), within.removeEventListener("keyup", key));
  });
  function close() {
    picked = null;
    asking = false;
    question = "";
  }
  function send(text: string) {
    close();
    window.getSelection()?.removeAllRanges();
    void app.send(text, [], undefined, { aside: reply });
  }
  const quote = (t: string) => `“${t}”`;
</script>

<svelte:document onscrollcapture={() => picked && close()} />
<svelte:window onkeydown={(e) => e.key === "Escape" && picked && (e.preventDefault(), close())} />

{#if picked}
  <div class="pop" role="toolbar" aria-label="Ask about the selected words" style:left="{picked.x}px" style:top="{picked.y}px">
    {#if asking}
      <form onsubmit={(e) => (e.preventDefault(), question.trim() && send(`About ${quote(picked!.text)}: ${question.trim()}`))}>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={question} placeholder="Ask about this" autofocus aria-label="Your question about the selection" />
        <button type="submit" disabled={!question.trim()}>Ask</button>
      </form>
    {:else}
      <button onclick={() => send(`Explain ${quote(picked!.text)} from your reply.`)}>Explain</button>
      <button onclick={() => send(`Define ${quote(picked!.text)}, briefly.`)}>Define</button>
      <button onclick={() => send(`Say ${quote(picked!.text)} more simply.`)}>Simplify</button>
      <button onclick={() => (asking = true)}>Ask…</button>
    {/if}
  </div>
{/if}

<style>
  .pop { position: fixed; z-index: 30; transform: translate(-50%, calc(-100% - 8px)); display: flex; gap: 2px; padding: 4px; border-radius: 10px; background: var(--raised); box-shadow: var(--shadow-pop); animation: in var(--fast) var(--ease); }
  button { height: 28px; padding: 0 10px; border-radius: 7px; font-size: 13px; color: var(--ink-2); }
  button:hover, button:focus-visible { background: var(--hover); color: var(--ink); }
  form { display: flex; gap: 4px; }
  input { width: 220px; height: 28px; padding: 0 8px; border: 0; border-radius: 7px; background: var(--sunk); color: var(--ink); font: inherit; font-size: 13px; }
  button[type="submit"] { color: var(--accent); }
  button:disabled { opacity: .45; }
  @keyframes in { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .pop { animation: none; } }
</style>
