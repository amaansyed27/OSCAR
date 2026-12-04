<!--
  The live line while OSCAR thinks before its first word: a small Orb taking laps, a word
  from OSCAR's own list that changes every few seconds, and, after a while, how long.
-->
<script lang="ts">
  import { nextMusing } from "../lib/musings";
  import Orb from "./Orb.svelte";

  let word = $state(nextMusing());
  let seconds = $state(0);
  $effect(() => {
    const started = Date.now();
    const words = setInterval(() => (word = nextMusing(word)), 2700);
    const clock = setInterval(() => (seconds = Math.floor((Date.now() - started) / 1000)), 1000);
    return () => (clearInterval(words), clearInterval(clock));
  });
</script>

<p class="musing" role="status" aria-label="Thinking">
  <Orb face="thinking" size={20} follow={false} />
  {#key word}<span class="word">{word}…</span>{/key}
  {#if seconds >= 3}<span class="secs mono">{seconds}s</span>{/if}
</p>

<style>
  .musing { display: inline-flex; align-items: center; gap: 8px; min-height: 24px; margin: 0; color: var(--ink-2); }
  .word { animation: rise 220ms var(--ease); }
  .secs { font-size: 11.5px; color: var(--ink-3); }
  @keyframes rise { from { opacity: 0; transform: translateY(3px); } }
  @media (prefers-reduced-motion: reduce) { .word { animation: none; } }
</style>
