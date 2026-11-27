<!--
  Memory and privacy: what OSCAR learns, which providers may do background work with personal
  conversation, key rotation, web search, and the difference between clearing and forgetting.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { privacy } from "../../lib/models";
  import type { SearchMode } from "../../lib/types";
  import Switch from "../Switch.svelte";

  const s = $derived(app.settings!);
  const inference = $derived(app.providers.filter((p) => p.kind === "inference" && p.credentials.length));
  let confirmFresh = $state(false);
  let freshDone = $state(false);
  let credits = $state(app.settings?.search_paid_credits ?? "0");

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
  const modes: { id: SearchMode; label: string; hint: string }[] = [
    { id: "auto", label: "When needed", hint: "Searches when a message asks about fresh or outside facts." },
    { id: "on", label: "Always", hint: "Searches for every message." },
    { id: "off", label: "Never", hint: "Answers from the model and your memory only." },
  ];
</script>

<h2>Memory and privacy</h2>
<p class="lede">Your conversation and memory live in one file on this computer. These settings decide what OSCAR learns and who sees what.</p>

<div class="group">
  <h3>Learning</h3>
  <div class="line">
    <div class="what">
      <b>Learn from the conversation</b>
      <span>Keeps facts, plans and decisions you mention, with your own words beside each. You can correct or forget any of them in Memories.</span>
    </div>
    <Switch on={s.learn} label="Learn from the conversation" change={(v) => app.choose({ learn: v })} />
  </div>
  <div class="line">
    <div class="what">
      <b>Tidy memory in the background</b>
      <span>A model reads recent conversation to learn and summarise, using free calls with a daily limit. Only providers you approve below are used.{app.status?.learningDelayed ? " Currently waiting for a free limit." : ""}</span>
    </div>
    <Switch on={s.background_models} label="Tidy memory in the background" change={(v) => app.choose({ background_models: v })} />
  </div>
  <div class="line">
    <div class="what">
      <b>Recall by meaning</b>
      {#if s.recall.model}
        <span>Finds memories by what they mean as well as their words, with {s.recall.model.split("@")[0]}, a {s.recall.megabytes} MB model that runs on this computer. {s.recall.memories_indexed} memories indexed.</span>
      {:else}
        <span>Word search only. {s.recall.problem || "No local model."}</span>
      {/if}
    </div>
    <span class="reading mono" title={s.recall.folder}>{s.recall.model ? "on this computer" : "words only"}</span>
  </div>
</div>

<div class="group" class:muted={!s.background_models}>
  <h3>Providers allowed to read personal conversation in the background</h3>
  {#each inference as p (p.id)}
    {@const pol = privacy(p)}
    <div class="line">
      <div class="what">
        <b>{p.name} {#if pol.trains}<em class="warn">may train on prompts</em>{/if}</b>
        <span>{pol.text}</span>
      </div>
      <Switch on={s.background_providers.includes(p.id)} disabled={!s.background_models} label="Allow {p.name}" change={(v) => approve(p.id, v)} />
    </div>
  {/each}
  {#if !inference.length}<p class="quiet">Add a provider key first.</p>{/if}
</div>

<div class="group">
  <h3>Keys and limits</h3>
  <div class="line">
    <div class="what">
      <b>Move to another key when one hits its limit</b>
      <span>Off by default. Groq's and OpenRouter's terms forbid using several accounts to get around limits; turn this on only for keys you're allowed to pool.</span>
    </div>
    <Switch on={s.rotate_keys} label="Move to another key at a limit" change={(v) => app.choose({ rotate_keys: v })} />
  </div>
</div>

<div class="group">
  <h3>Web search</h3>
  <div class="seg" role="radiogroup" aria-label="When to search the web">
    {#each modes as m (m.id)}
      <button role="radio" aria-checked={s.search_mode === m.id} onclick={() => app.choose({ search_mode: m.id })}><b>{m.label}</b><span>{m.hint}</span></button>
    {/each}
  </div>
  <div class="line">
    <div class="what">
      <b>Paid search credits allowed per answer</b>
      <span>0 keeps search on the free monthly allowance. If the account could be charged, OSCAR refuses to search rather than spend.</span>
    </div>
    <input class="field small mono" style="width:90px" inputmode="numeric" bind:value={credits} onchange={() => app.choose({ search_paid_credits: credits.trim() || "0" })} aria-label="Paid search credits per answer" />
  </div>
</div>

<div class="group">
  <h3>Clearing and forgetting</h3>
  <table class="compare">
    <tbody>
      <tr><th>Clear view</th><td>Hides messages from the conversation window. Nothing is forgotten.</td><td class="where">Conversation</td></tr>
      <tr><th>Start fresh</th><td>OSCAR stops reading earlier conversation as recent context and closes open work. Memories stay.</td><td class="where">
        {#if confirmFresh}
          <button class="btn danger" onclick={startFresh}>Start fresh</button> <button class="btn" onclick={() => (confirmFresh = false)}>Cancel</button>
        {:else if freshDone}
          <span class="done">Done</span>
        {:else}
          <button class="btn" onclick={() => (confirmFresh = true)}>Start fresh…</button>
        {/if}
      </td></tr>
      <tr><th>Forget</th><td>OSCAR stops using one memory, including where old replies repeated it. Your own messages stay readable in the conversation. Can't be undone.</td><td class="where"><button class="btn" onclick={() => (app.page = "memories")}>Memories</button></td></tr>
    </tbody>
  </table>
</div>

<style>
  .muted { opacity: .55; }
  .reading { font-size: 12.5px; color: var(--ink-3); white-space: nowrap; }
  .quiet { color: var(--ink-3); font-size: 14px; }
  em.warn { font-style: normal; font-size: 12px; color: var(--warn); margin-left: 6px; }
  .group .small { width: 90px; flex: none; text-align: right; }
  .seg { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; margin-bottom: 8px; }
  .seg button { display: grid; gap: 2px; padding: 12px 14px; border-radius: 12px; border: 1px solid var(--rule-2); text-align: left; }
  .seg b { font-weight: 400; }
  .seg span { font-size: 12.5px; color: var(--ink-3); }
  .seg [aria-checked="true"] { border-color: var(--accent-fill); background: var(--accent-soft); }
  .compare { width: 100%; border-collapse: collapse; font-size: 14px; }
  .compare th { text-align: left; font-weight: 400; width: 120px; padding: 12px 12px 12px 0; vertical-align: top; }
  .compare td { padding: 12px 12px 12px 0; color: var(--ink-2); border-top: 1px solid var(--rule); vertical-align: top; }
  .compare th { border-top: 1px solid var(--rule); }
  .where { text-align: right; white-space: nowrap; width: 1%; }
  .done { color: var(--sage); }
  @media (max-width: 700px) { .seg { grid-template-columns: 1fr; } }
</style>
