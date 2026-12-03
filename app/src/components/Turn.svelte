<!-- One exchange: the owner's words, the trail of what OSCAR did, and the reply. -->
<script lang="ts">
  import { app, type LiveStep } from "../lib/state.svelte";
  import { shortName } from "../lib/models";
  import type { Message } from "../lib/types";
  import Icon from "./Icon.svelte";
  import Trail from "./Trail.svelte";
  import Thought from "./Thought.svelte";
  import McpApp from "./McpApp.svelte";
  import Reply from "./Reply.svelte";
  import Made from "./Made.svelte";
  import Approval from "./Approval.svelte";
  import ProposalCard from "./Proposal.svelte";
  import Selection from "./Selection.svelte";
  import Why from "./Why.svelte";
  import type { Proposal } from "../lib/types";
  import { price } from "../lib/models";

  type Live = { id: number; text: string; steps: LiveStep[] };
  let { user, reply, live, asides = [], liveAside, last = false }: { user: Message; reply?: Message; live?: Live; asides?: Message[]; liveAside?: Live & { question: string }; last?: boolean } = $props();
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
  // At home, talk can move into a project from this message on (later turns go with it).
  let moving = $state(false);
  function moveTo(project: number) {
    moving = false;
    void app.projectsDo("moveHomeTail", { from: user.id, project });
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

<section class="turn" class:last data-id={user.id}>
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
      {#each user.attachments as a}<span class="file"><Icon name={a.mime.startsWith("image/") ? "image" : "file"} size={13} />{a.name}</span>{/each}
      {#if reply && idle && !editing && app.chat === 0 && app.projects.length}
        <span class="again">
          <button class="act" onclick={() => (moving = !moving)} aria-expanded={moving} aria-haspopup="menu" title="Move this and what follows into a project"><Icon name="move" size={14} /><span class="sr">Move</span></button>
          {#if moving}
            <!-- svelte-ignore a11y_interactive_supports_focus -->
            <div class="menu down" role="menu" onkeydown={(e) => e.key === "Escape" && (moving = false)}>
              <h6>Move from here to</h6>
              {#each app.projects as p (p.id)}<button role="menuitem" onclick={() => moveTo(p.id)}><i class="dot" style:background="var(--p{p.color})"></i>{p.name}</button>{/each}
            </div>
          {/if}
        </span>
      {/if}
      {#if reply && idle && !editing}<button class="act" bind:this={editButton} onclick={startEdit} title="Edit and send again"><Icon name="edit" size={14} /><span class="sr">Edit</span></button>{/if}
      {time(user.created)}
    </span>
  </div>

  <div class="body" bind:this={body}>
    {#if live}
      <Trail steps={live.steps} {details} live narration={app.narration} />
      {#each app.approvals.filter((a) => a.turn === live.id) as request (request.id)}
        <Approval {request} />
      {/each}
      {#if live.text}
        <Reply id={live.id} text={live.text} streaming {details} />
      {/if}
    {:else if reply}
      <Trail {details} />
      <Thought {details} />
      <Reply id={reply.id} text={reply.content} {details} />
      <Made reply={reply.id} />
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
        <button class="act" onclick={copy} title={copied ? "Copied" : "Copy this reply"}><Icon name={copied ? "check" : "copy"} size={15} /><span class="sr">{copied ? "Copied" : "Copy"}</span></button>
        {#if idle}
          <span class="again">
            <button class="act" bind:this={againButton} onclick={() => (menu = !menu)} aria-expanded={menu} aria-haspopup="menu" title="Answer this again"><Icon name="retry" size={15} /><span class="sr">Again</span></button>
            {#if menu}
              <!-- svelte-ignore a11y_interactive_supports_focus -->
              <div class="menu" role="menu" bind:this={menuBox} onkeydown={menuKeys}>
                <button role="menuitem" onclick={() => resend(user.content)}>Same model</button>
                {#each others as m (m.id)}<button role="menuitem" onclick={() => resend(user.content, m.id)}><span class="mono">{shortName(m.id, app.models)}</span></button>{/each}
              </div>
            {/if}
          </span>
          <button class="act" onclick={() => app.openCanvas(reply!.id, "Reply", "markdown", reply!.content)} title="Open this reply in the canvas to edit it"><Icon name="output" size={15} /><span class="sr">Canvas</span></button>
          {#if details}<button class="act" class:on={why} onclick={() => (why = !why)} aria-expanded={why} title="What shaped this reply"><Icon name="eye" size={15} /><span class="sr">Why</span></button>{/if}
          <button class="act" onclick={() => app.branch(reply!.id)} title="Carry on from here. Later turns are set aside and can be restored."><Icon name="branch" size={15} /><span class="sr">Branch</span></button>
        {/if}
        <span class="facts">
          {#if reply.status === "interrupted"}<span class="stopped">Stopped</span>{/if}
          {#if model}<span class="mono">{model}</span>{/if}
          {#if cost}<span>{cost}</span>{/if}
          {#if seconds}<span>{seconds}</span>{/if}
        </span>
      </div>
      {#if why && details}<Why {details} message={reply.id} />{/if}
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

</section>

<style>
  .turn { display: grid; padding-bottom: 30px; }
  .owner { justify-self: end; display: grid; justify-items: end; max-width: min(85%, 560px); margin-bottom: 14px; }
  .owner p { margin: 0; padding: 9px 15px; border-radius: 18px; background: var(--bubble); white-space: pre-wrap; overflow-wrap: anywhere; }
  .owner:has(.edit) { justify-self: stretch; justify-items: stretch; max-width: none; }
  .when { display: flex; flex-wrap: wrap; justify-content: flex-end; align-items: center; gap: 4px 10px; min-height: 26px; margin-top: 2px; font-size: 12px; color: var(--ink-3); }
  .file { display: inline-flex; gap: 5px; align-items: center; }
  .body { min-width: 0; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; margin-top: 4px; font-size: 12px; color: var(--ink-3); }
  .facts { display: inline-flex; gap: 10px; margin-left: 8px; opacity: 0; transition: opacity var(--fast) var(--ease); }
  .facts .mono { font-size: 11.5px; }
  .turn:hover .facts, .meta:focus-within .facts { opacity: 1; }
  .stopped { color: var(--accent); }
  .act { display: inline-grid; place-items: center; min-width: 28px; height: 28px; padding: 0 6px; border-radius: 7px; color: var(--ink-3); opacity: 0; transition: opacity var(--fast) var(--ease); }
  .meta .act:first-child { margin-left: -6px; }
  .turn:hover .act, .turn.last .meta .act, .act:focus-visible, .act[aria-expanded="true"] { opacity: 1; }
  .act:hover { background: var(--hover); color: var(--ink); }
  .act.on { opacity: 1; color: var(--ink); }
  .edit .act { display: inline-flex; opacity: 1; padding: 0 10px; }
  .act.strong { background: var(--ink); color: var(--paper); }
  .act:disabled { opacity: .45; }
  .edit textarea { width: 100%; resize: vertical; padding: 8px 10px; border: 1px solid var(--rule-2); border-radius: 10px; background: var(--raised); color: var(--ink); font: inherit; }
  .edit textarea:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 1px; }
  .edit .row { display: flex; align-items: center; gap: 6px; margin-top: 6px; font-size: 12px; color: var(--ink-3); }
  .edit .row span { margin-right: auto; }
  .again { position: relative; }
  .menu { position: absolute; bottom: 32px; left: -6px; z-index: 20; display: grid; min-width: 200px; padding: 4px; border-radius: 10px; background: var(--raised); box-shadow: var(--shadow-pop); }
  .menu button { height: 30px; padding: 0 10px; border-radius: 7px; text-align: left; font-size: 13px; color: var(--ink-2); }
  .menu.down { bottom: auto; top: 30px; left: auto; right: -6px; }
  .menu h6 { margin: 4px 10px 2px; font: 400 11px/14px "Neuhade"; letter-spacing: .06em; color: var(--ink-4); text-align: left; }
  .menu .dot { display: inline-block; width: 8px; height: 8px; margin-right: 8px; border-radius: 50%; }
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
  .app-off { margin: 10px 0 0; font-size: 12.5px; color: var(--ink-3); }
</style>
