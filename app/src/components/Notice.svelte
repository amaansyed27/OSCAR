<!-- Says what happened and what to do next. Limits count down; errors offer a retry. -->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  let { pickModel }: { pickModel: () => void } = $props();
  const n = $derived(app.notice!);
  let left = $state(0);
  $effect(() => {
    left = n.seconds ?? 0;
    if (!left) return;
    const t = setInterval(() => (left = Math.max(0, left - 1)), 1000);
    return () => clearInterval(t);
  });
  const offline = $derived(/network|connect|offline|dns|timed out|reach/i.test(n.text));
  function retry() {
    const user = app.rows.find((r) => r.id === n.retry);
    if (user) void app.send(user.content, user.attachments.map((a) => a.id), user.id);
  }
</script>

<div class="notice {n.kind}" role={n.kind === "info" ? "status" : "alert"}>
  <div class="text">
    {#if n.kind === "limit"}
      <b>{n.text}</b>
      <span>{left ? `Free quota comes back in ${left} s. I'll keep your message.` : "The limit should have reset."} Or switch to another model now.</span>
    {:else if n.kind === "error"}
      <b>{offline ? "Can't reach the provider." : n.text}</b>
      <span>{offline ? "Check the internet connection, then try again. Your message is kept." : "Your message is kept. Try again, or pick another model."}</span>
    {:else}
      <span>{n.text}</span>
    {/if}
  </div>
  <div class="acts">
    {#if n.kind !== "info" && n.retry}
      <button class="btn" onclick={retry} disabled={n.kind === "limit" && left > 0}><Icon name="retry" size={15} />{n.kind === "limit" && left > 0 ? `Retry in ${left}s` : "Retry"}</button>
      <button class="btn ghost" onclick={pickModel}>Switch model</button>
    {/if}
    <button class="close" aria-label="Dismiss" onclick={() => (app.notice = null)}><Icon name="x" size={15} /></button>
  </div>
</div>

<style>
  .notice { display: flex; align-items: center; gap: 16px; margin-bottom: 10px; padding: 10px 10px 10px 14px; border-radius: 12px; border: 1px solid var(--rule-2); background: var(--raised); font-size: 13.5px; line-height: 1.45; animation: rise var(--mid) var(--ease); }
  .error { border-color: color-mix(in srgb, var(--accent-fill) 50%, var(--rule)); }
  .limit { border-color: color-mix(in srgb, var(--warn) 45%, var(--rule)); }
  .text { flex: 1; display: grid; min-width: 0; }
  b { font-weight: 400; color: var(--ink); }
  span { color: var(--ink-2); }
  .acts { display: flex; gap: 4px; align-items: center; }
  .btn { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 11px; border-radius: 8px; background: var(--ink); color: var(--paper); font-size: 13px; white-space: nowrap; }
  .btn:disabled { opacity: .5; cursor: default; }
  .ghost { background: none; color: var(--ink-2); }
  .ghost:hover { background: var(--hover); color: var(--ink); }
  .close { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 7px; color: var(--ink-3); }
  .close:hover { background: var(--hover); color: var(--ink); }
  @keyframes rise { from { opacity: 0; transform: translateY(4px); } }
  @media (max-width: 640px) { .notice { flex-direction: column; align-items: stretch; } .acts { justify-content: flex-end; } }
</style>
