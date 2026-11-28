<!-- One exchange: the owner's words, the reply, and the margin that annotates it. -->
<script lang="ts">
  import { app, type LiveStep } from "../lib/state.svelte";
  import { shortName } from "../lib/models";
  import type { Message } from "../lib/types";
  import Icon from "./Icon.svelte";
  import Margin from "./Margin.svelte";
  import Reply from "./Reply.svelte";
  import Approval from "./Approval.svelte";
  import ProposalCard from "./Proposal.svelte";
  import type { Proposal } from "../lib/types";

  let { user, reply, live }: { user: Message; reply?: Message; live?: { id: number; text: string; steps: LiveStep[] } } = $props();
  const details = $derived(reply ? app.details[reply.id] : live ? app.details[live.id] : undefined);
  const time = (iso: string) => new Date(iso).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  const usage = $derived(details?.usage);
  const model = $derived(usage?.model ? shortName(`${usage.provider}::${usage.model}`, app.models) : null);
  const cost = $derived(usage?.estimated_cost ? `$${usage.estimated_cost.toFixed(4)}` : usage ? "free" : null);
  const seconds = $derived((reply?.elapsed_ms ?? details?.elapsed_ms) ? `${(((reply?.elapsed_ms ?? details?.elapsed_ms) as number) / 1000).toFixed(1)} s` : null);
  // A reply that proposed an automation carries its card(s).
  let cards = $state<Proposal[]>([]);
  const proposed = $derived(!!reply && !!details?.activity?.some((a) => a.tool === "propose_automation"));
  const loadCards = () => reply && app.call("automationProposals", reply.id).then((c) => (cards = c)).catch(() => {});
  $effect(() => {
    if (proposed) void loadCards();
  });
  let copied = $state(false);
  function copy() {
    if (!reply) return;
    void navigator.clipboard.writeText(reply.content).then(() => ((copied = true), setTimeout(() => (copied = false), 1400)));
  }
</script>

<section class="turn" data-id={user.id}>
  <div class="owner">
    <p>{user.content}</p>
    <span class="when">
      {time(user.created)}
      {#each user.attachments as a}<span class="file"><Icon name={a.mime.startsWith("image/") ? "image" : "file"} size={13} />{a.name}</span>{/each}
    </span>
  </div>

  <div class="body">
    {#if live}
      {#each app.approvals.filter((a) => a.turn === live.id) as request (request.id)}
        <Approval {request} />
      {/each}
      {#if live.text}
        <Reply id={live.id} text={live.text} streaming {details} />
      {:else if !app.approvals.some((a) => a.turn === live.id)}
        <p class="thinking">{app.narration}<span class="dots"><i></i><i></i><i></i></span></p>
      {/if}
    {:else if reply}
      <Reply id={reply.id} text={reply.content} {details} />
      {#each cards as card (card.id)}<ProposalCard {card} reload={loadCards} />{/each}
      <div class="meta">
        {#if reply.status === "interrupted"}<span class="stopped">Stopped</span>{/if}
        {#if model}<span class="mono">{model}</span>{/if}
        {#if cost}<span>{cost}</span>{/if}
        {#if seconds}<span>{seconds}</span>{/if}
        <button class="act" onclick={copy} title="Copy this reply"><Icon name={copied ? "check" : "copy"} size={14} />{copied ? "Copied" : "Copy"}</button>
      </div>
    {/if}
  </div>

  <div class="side">
    {#if live}
      <Margin steps={live.steps} {details} live narration={app.narration} />
    {:else}
      <Margin {details} />
    {/if}
  </div>
</section>

<style>
  .turn { display: grid; grid-template-columns: minmax(0, var(--measure)) minmax(220px, 1fr); column-gap: 48px; padding-bottom: 34px; }
  .owner { grid-column: 1; margin-bottom: 18px; padding: 2px 0 2px 14px; border-left: 2px solid var(--accent-fill); }
  .owner p { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .when { display: flex; flex-wrap: wrap; gap: 4px 12px; margin-top: 3px; font-size: 12px; color: var(--ink-3); }
  .file { display: inline-flex; gap: 5px; align-items: center; }
  .body { grid-column: 1; min-width: 0; }
  .side { grid-column: 2; grid-row: 1 / span 2; padding-top: 4px; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 14px; margin-top: 2px; font-size: 12px; color: var(--ink-3); }
  .meta .mono { font-size: 11.5px; }
  .stopped { color: var(--accent); }
  .act { display: inline-flex; align-items: center; gap: 5px; height: 26px; padding: 0 7px; margin-left: -7px; border-radius: 7px; opacity: 0; transition: opacity var(--fast) var(--ease); }
  .turn:hover .act, .act:focus-visible { opacity: 1; }
  .act:hover { background: var(--hover); color: var(--ink); }
  .thinking { margin: 0; color: var(--ink-3); display: flex; gap: 8px; align-items: baseline; }
  .dots { display: inline-flex; gap: 3px; }
  .dots i { width: 4px; height: 4px; border-radius: 50%; background: var(--accent-fill); animation: dot 1.2s var(--ease) infinite; }
  .dots i:nth-child(2) { animation-delay: .15s; }
  .dots i:nth-child(3) { animation-delay: .3s; }
  @keyframes dot { 0%, 80%, 100% { opacity: .25; } 40% { opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { .dots i { animation: none; opacity: .6; } }
  @media (max-width: 1040px) {
    .turn { grid-template-columns: minmax(0, 1fr); }
    .side { grid-column: 1; grid-row: auto; order: 3; }
    .side :global(.margin) { margin-top: 12px; padding: 10px 12px; border-radius: 10px; background: var(--sunk); max-width: none; }
  }
</style>
