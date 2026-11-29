<!--
  Memory and privacy. The hero is what OSCAR remembers and whether it's learning; then what
  happens in the background and who may read it; then the difference between clearing,
  starting fresh and forgetting.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { privacy } from "../../lib/models";
  import Switch from "../Switch.svelte";
  import type { Memory } from "../../lib/types";

  const s = $derived(app.settings!);
  const inference = $derived(app.providers.filter((p) => p.kind === "inference" && p.credentials.length));
  const memories = $derived(app.status?.memories ?? 0);
  // The newest few memories, fanned like a hand of cards. Hover spreads them.
  let deck = $state<Memory[]>([]);
  $effect(() => {
    void memories;
    app.call("memories", { state: "active" }).then((m) => (deck = m.slice(0, 4).reverse())).catch(() => null);
  });
  const ago = (iso: string) => {
    const d = Math.round((Date.now() - new Date(iso).getTime()) / 86400000);
    return d < 1 ? "today" : d === 1 ? "yesterday" : `${d} days ago`;
  };
  let confirmFresh = $state(false);
  let freshDone = $state(false);

  function approve(id: string, on: boolean) {
    const list = new Set(s.background_providers);
    if (on) list.add(id);
    else list.delete(id);
    void app.choose({ background_providers: [...list] });
  }
  async function startFresh() {
    await app.call("clear", null);
    confirmFresh = false;
    freshDone = true;
    await app.refresh();
    app.tasks = await app.call("tasks", null).catch(() => []);
  }
</script>

<h2>Memory and privacy</h2>
<p class="lede">Your conversation and memory live in one file on this computer.</p>

<div class="hero">
  {#if deck.length}
    <button class="deck" class:still={!s.learn} onclick={() => (app.page = "memories")} aria-label="Open Memories">
      {#each deck as m, i (m.id)}
        <span class="card" style:--k={i - (deck.length - 1) / 2} style:--d="{i * 60}ms"><span class="txt">{m.text}</span><small>{ago(m.created)}</small></span>
      {/each}
    </button>
  {/if}
  <div class="big">{memories}<small> {memories === 1 ? "memory" : "memories"}</small></div>
  <div class="say">
    <b>{s.learn ? "Learning from the conversation" : "Not learning"}</b>
    {s.learn ? "Each memory keeps your own words beside it." : "OSCAR keeps what it has, and adds nothing new."}
  </div>
  <Switch on={s.learn} label="Learn from the conversation" change={(v) => app.choose({ learn: v })} />
  <button class="btn" onclick={() => (app.page = "memories")}>Open Memories</button>
</div>

<div class="group">
  <h3>In the background</h3>
  <div class="line">
    <div class="what">
      <b>Tidy memory in the background</b>
      <span>{app.status?.learningDelayed ? "Waiting for a free limit" : "Free calls only, within the daily limit in Usage and limits"}</span>
    </div>
    <Switch on={s.background_models} label="Tidy memory in the background" change={(v) => app.choose({ background_models: v })} />
  </div>
  <div class="line">
    <div class="what">
      <b>Recall by meaning</b>
      <span>{s.recall.model ? `${s.recall.model.split("@")[0]}, ${s.recall.megabytes} MB · ${s.recall.memories_indexed} memories indexed` : (s.recall.problem || "No local model, so words only")}</span>
    </div>
    <span class="reading" title={s.recall.folder}>{s.recall.model ? "On this computer" : "Words only"}</span>
  </div>
  <div class="who" class:muted={!s.background_models}>
    <h4>May read personal conversation</h4>
    {#each inference as p (p.id)}
      {@const pol = privacy(p)}
      <div class="line">
        <div class="what">
          <b>{p.name}</b>
          <span class:trains={pol.trains}>{pol.trains ? "May train on prompts" : "Doesn't train on prompts"}</span>
        </div>
        <Switch on={s.background_providers.includes(p.id)} disabled={!s.background_models} label="Allow {p.name}" change={(v) => approve(p.id, v)} />
      </div>
    {/each}
    {#if !inference.length}<p class="quiet">Add a provider key first.</p>{/if}
  </div>
</div>

<div class="group">
  <h3>Clearing and forgetting</h3>
  <div class="line">
    <div class="what"><b>Clear view</b><span>Hides messages from the window. Nothing is forgotten.</span></div>
    <span class="reading">In Conversation</span>
  </div>
  <div class="line">
    <div class="what"><b>Start fresh</b><span>Stops reading earlier conversation as context and closes open work. Memories stay.</span></div>
    {#if confirmFresh}
      <span class="pair"><button class="btn" onclick={() => (confirmFresh = false)}>Cancel</button><button class="btn danger" onclick={startFresh}>Start fresh</button></span>
    {:else if freshDone}
      <span class="reading done">Done</span>
    {:else}
      <button class="btn" onclick={() => (confirmFresh = true)}>Start fresh…</button>
    {/if}
  </div>
  <div class="line">
    <div class="what"><b>Forget</b><span>Stops using one memory everywhere, for good. Your messages stay readable.</span></div>
    <button class="btn" onclick={() => (app.page = "memories")}>In Memories</button>
  </div>
</div>

<style>
  .deck { position: relative; width: 190px; height: 100px; flex: none; margin: -6px 8px -6px -6px; }
  .card {
    position: absolute; left: calc(50% - 52px); top: 6px; width: 104px; height: 86px; padding: 8px 9px; border-radius: 9px; text-align: left;
    display: flex; flex-direction: column; justify-content: space-between;
    background: var(--raised); box-shadow: 0 1px 3px rgb(0 0 0 / .12), 0 0 0 1px var(--rule);
    transform-origin: 50% 140%; transform: rotate(calc(var(--k) * 6deg)) translateX(calc(var(--k) * 6px));
    transition: transform 380ms var(--spring); transition-delay: var(--d);
    animation: deal 520ms var(--spring) both; animation-delay: var(--d);
  }
  .card .txt { display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; font-size: 10.5px; line-height: 1.35; color: var(--ink-2); }
  .card small { font-size: 9.5px; color: var(--ink-3); }
  .card:last-child { box-shadow: 0 4px 14px rgb(0 0 0 / .18), 0 0 0 1px var(--accent-fill); }
  .deck:hover .card { transform: rotate(calc(var(--k) * 10deg)) translateX(calc(var(--k) * 12px)) translateY(-3px); transition-delay: 0ms; }
  .deck.still .card { filter: grayscale(1); opacity: .7; }
  @keyframes deal { from { transform: rotate(0) translateY(30px); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .card { animation: none; transition: none; } }
  .reading { font-size: 12.5px; color: var(--ink-3); white-space: nowrap; }
  .done { color: var(--sage); }
  .who { margin-top: 14px; transition: opacity var(--fast) var(--ease); }
  .who.muted { opacity: .5; }
  h4 { margin: 0 0 6px; font-weight: 400; font-size: 12px; color: var(--ink-3); }
  .trains { color: var(--warn) !important; }
  .quiet { color: var(--ink-3); font-size: 14px; }
  .pair { display: inline-flex; gap: 8px; }
</style>
