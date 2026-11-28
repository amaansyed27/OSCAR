<!-- One exchange: the owner's words, the reply, and the margin that annotates it. -->
<script lang="ts">
  import { app, type LiveStep } from "../lib/state.svelte";
  import { shortName } from "../lib/models";
  import type { Message } from "../lib/types";
  import Icon from "./Icon.svelte";
  import Margin from "./Margin.svelte";
  import McpApp from "./McpApp.svelte";
  import Reply from "./Reply.svelte";
  import Approval from "./Approval.svelte";
  import ProposalCard from "./Proposal.svelte";
  import Selection from "./Selection.svelte";
  import Why from "./Why.svelte";
  import type { Proposal } from "../lib/types";
  import { price } from "../lib/models";

  type Live = { id: number; text: string; steps: LiveStep[] };
  let { user, reply, live, asides = [], liveAside }: { user: Message; reply?: Message; live?: Live; asides?: Message[]; liveAside?: Live & { question: string } } = $props();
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
  // Edit and resend, regenerate (perhaps with another model), branch: earlier turns are set
  // aside and stay restorable, never deleted.
  let editing = $state(false);
  let draft = $state("");
  // A canvas change sends the model its working instructions; the owner sees only what they asked.
  function asked(q: string) {
    const m = q.match(/^Change just this selection in the canvas \([^)]*\): (.*)\n/);
    return m ? `Canvas change: ${m[1]}` : q;
  }
  let menu = $state(false);
  let editButton = $state<HTMLButtonElement>();
  let againButton = $state<HTMLButtonElement>();
  let menuBox = $state<HTMLDivElement>();
  // The Again menu: focus goes in when it opens; arrows move, Escape or a click outside closes.
  $effect(() => {
    if (!menu) return;
    queueMicrotask(() => menuBox?.querySelector<HTMLButtonElement>("button")?.focus());
    const outside = (e: PointerEvent) => !menuBox?.contains(e.target as Node) && e.target !== againButton && (menu = false);
    window.addEventListener("pointerdown", outside);
    return () => window.removeEventListener("pointerdown", outside);
  });
  function menuKeys(e: KeyboardEvent) {
    const items = [...(menuBox?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") {
      e.preventDefault();
      menu = false;
      againButton?.focus();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      items[(at + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length]?.focus();
    }
  }
  let why = $state(false);
  let body = $state<HTMLElement>();
  const idle = $derived(!app.streaming);
  const others = $derived(app.models.filter((m) => m.enabled && price(m).free && m.id !== app.settings?.model).slice(0, 8));
  function startEdit() {
    draft = user.content;
    editing = true;
  }
  function resend(text = draft, model?: string) {
    editing = false;
    menu = false;
    if (text.trim()) void app.send(text.trim(), user.attachments.map((a) => a.id), undefined, { edits: user.id, model });
  }
  const pairs = $derived(asides.reduce<{ q: Message; a?: Message }[]>((out, m) => (m.role === "user" ? out.push({ q: m }) : out.at(-1) && (out.at(-1)!.a = m), out), []));
  let copied = $state(false);
  function copy() {
    if (!reply) return;
    void navigator.clipboard.writeText(reply.content).then(() => ((copied = true), setTimeout(() => (copied = false), 1400)));
  }
</script>

<section class="turn" data-id={user.id}>
  <div class="owner">
    {#if editing}
      <form class="edit" onsubmit={(e) => (e.preventDefault(), resend())}>
        <!-- svelte-ignore a11y_autofocus -->
        <textarea bind:value={draft} rows={Math.min(8, draft.split("\n").length + 1)} autofocus aria-label="Edit your message" onkeydown={(e) => { if (e.key === "Escape") { e.preventDefault(); editing = false; editButton?.focus(); } else if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); resend(); } }}></textarea>
        <div class="row">
          <span>The earlier version is kept, folded.</span>
          <button type="button" class="act on" onclick={() => (editing = false)}>Cancel</button>
          <button type="submit" class="act on strong" disabled={!draft.trim() || draft.trim() === user.content}>Send</button>
        </div>
      </form>
    {:else}
      <p>{user.content}</p>
    {/if}
    <span class="when">
      {time(user.created)}
      {#each user.attachments as a}<span class="file"><Icon name={a.mime.startsWith("image/") ? "image" : "file"} size={13} />{a.name}</span>{/each}
      {#if reply && idle && !editing}<button class="act" bind:this={editButton} onclick={startEdit} title="Edit and send again"><Icon name="edit" size={13} />Edit</button>{/if}
    </span>
  </div>

  <div class="body" bind:this={body}>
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
      {#each details?.apps ?? [] as view, i (i)}
        {#if details?.visuals === "off"}
          <p class="app-off">{view.tool} from {view.server} has a page; visuals are off in Settings, so it isn't shown.</p>
        {:else}
          <McpApp reply={reply.id} {view} />
        {/if}
      {/each}
      {#if idle}<Selection reply={reply.id} within={body} />{/if}
      {#each cards as card (card.id)}<ProposalCard {card} reload={loadCards} />{/each}
      <div class="meta">
        {#if reply.status === "interrupted"}<span class="stopped">Stopped</span>{/if}
        {#if model}<span class="mono">{model}</span>{/if}
        {#if cost}<span>{cost}</span>{/if}
        {#if seconds}<span>{seconds}</span>{/if}
        <button class="act" onclick={copy} title="Copy this reply"><Icon name={copied ? "check" : "copy"} size={14} />{copied ? "Copied" : "Copy"}</button>
        {#if idle}
          <span class="again">
            <button class="act" bind:this={againButton} onclick={() => (menu = !menu)} aria-expanded={menu} aria-haspopup="menu" title="Answer this again"><Icon name="retry" size={14} />Again</button>
            {#if menu}
              <!-- svelte-ignore a11y_interactive_supports_focus -->
              <div class="menu" role="menu" bind:this={menuBox} onkeydown={menuKeys}>
                <button role="menuitem" onclick={() => resend(user.content)}>Same model</button>
                {#each others as m (m.id)}<button role="menuitem" onclick={() => resend(user.content, m.id)}><span class="mono">{shortName(m.id, app.models)}</span></button>{/each}
              </div>
            {/if}
          </span>
          <button class="act" onclick={() => app.openCanvas(reply!.id, "Reply", "markdown", reply!.content)} title="Open this reply in the canvas to edit it"><Icon name="edit" size={14} />Canvas</button>
          {#if details}<button class="act" class:on={why} onclick={() => (why = !why)} aria-expanded={why} title="What shaped this reply"><Icon name="eye" size={14} />Why</button>{/if}
          <button class="act" onclick={() => app.branch(reply!.id)} title="Carry on from here. Later turns are set aside and can be restored."><Icon name="branch" size={14} />Branch</button>
        {/if}
      </div>
      {#if why && details}<Why {details} />{/if}
      {#each pairs as p (p.q.id)}
        <div class="asked">
          <p class="q">{asked(p.q.content)}</p>
          {#if p.a}<Reply id={p.a.id} text={p.a.content} details={app.details[p.a.id]} />{/if}
        </div>
      {/each}
      {#if liveAside}
        <div class="asked">
          <p class="q">{asked(liveAside.question)}</p>
          {#if liveAside.text}<Reply id={liveAside.id} text={liveAside.text} streaming details={app.details[liveAside.id]} />{:else}<p class="thinking">{app.narration}<span class="dots"><i></i><i></i><i></i></span></p>{/if}
        </div>
      {/if}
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
  .act.on { opacity: 1; margin-left: 0; }
  .act.strong { background: var(--ink); color: var(--paper); }
  .act:disabled { opacity: .45; }
  .edit textarea { width: 100%; resize: vertical; padding: 8px 10px; border: 1px solid var(--rule-2); border-radius: 10px; background: var(--raised); color: var(--ink); font: inherit; }
  .edit textarea:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 1px; }
  .edit .row { display: flex; align-items: center; gap: 6px; margin-top: 6px; font-size: 12px; color: var(--ink-3); }
  .edit .row span { margin-right: auto; }
  .again { position: relative; }
  .menu { position: absolute; bottom: 30px; left: -7px; z-index: 20; display: grid; min-width: 200px; padding: 4px; border-radius: 10px; background: var(--raised); box-shadow: var(--shadow-pop); }
  .menu button { height: 30px; padding: 0 10px; border-radius: 7px; text-align: left; font-size: 13px; color: var(--ink-2); }
  .menu button:hover, .menu button:focus-visible { background: var(--hover); color: var(--ink); }
  .asked { margin: 14px 0 0; padding-left: 14px; border-left: 2px solid var(--rule-2); font-size: 14.5px; }
  .asked .q { margin: 0 0 6px; color: var(--ink-3); font-size: 13px; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; white-space: pre-wrap; }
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
  .app-off { margin: 10px 0 0; font-size: 12.5px; color: var(--ink-3); }
</style>
