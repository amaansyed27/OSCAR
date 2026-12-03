<!--
  Your own endpoint: a name, a base URL, the protocol it speaks, an optional key (a server on
  this computer needs none), and its models: fetched from the endpoint and ticked, or added by
  ID, each with an optional context window and its Thinking (Automatic unless set). The same
  form edits an endpoint later.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Provider, Thinking } from "../../lib/types";
  import ThinkingSetting from "./ThinkingSetting.svelte";

  let { editing = null, done, cancel }: { editing?: Provider | null; done: (id: string) => void; cancel: () => void } = $props();

  const PROTOCOLS = [
    { id: "openai", label: "OpenAI Chat Completions" },
    { id: "anthropic", label: "Anthropic Messages" },
    { id: "gemini", label: "Gemini" },
  ];
  type Row = { model: string; context: string; on: boolean; thinking: Thinking | null };

  // svelte-ignore state_referenced_locally
  let id = $state(editing?.id ?? "");
  // svelte-ignore state_referenced_locally
  let name = $state(editing?.name ?? "");
  // svelte-ignore state_referenced_locally
  let base = $state(editing?.base ?? "");
  // svelte-ignore state_referenced_locally
  let protocol = $state(editing?.protocol ?? "openai");
  let key = $state("");
  // svelte-ignore state_referenced_locally
  let rows = $state<Row[]>(app.models.filter((m) => m.provider === editing?.id).map((m) => ({ model: m.model, context: m.context ? String(m.context) : "", on: true, thinking: m.thinking })));
  let byId = $state("");
  let byIdContext = $state("");
  let byIdThinking = $state<Thinking | null>(null);
  // Starts the new row's Thinking control over after each add.
  let added = $state(0);
  let busy = $state<"" | "fetch" | "save">("");
  let error = $state("");
  let fetched = $state(false);
  // A new endpoint is saved as soon as models are fetched; Cancel takes that back.
  let draft = $state(false);

  const local = $derived(/^https?:\/\/(localhost|127\.\d+\.\d+\.\d+|\[::1\])(:\d+)?(\/|$)/i.test(base.trim()));
  const hasKey = $derived(!!key.trim() || !!editing?.credentials.length);
  const picked = $derived(rows.filter((r) => r.on));
  const ready = $derived(name.trim() && base.trim() && (hasKey || local));

  /** Saves the endpoint (and a new key) so it can be listed or used. */
  async function store(): Promise<string> {
    const auth = !hasKey ? "none" : protocol === "gemini" ? "google-key" : undefined;
    const p = await app.call("saveProvider", { id, name: name.trim(), base: base.trim(), protocol, auth });
    if (!id && !editing) draft = true;
    id = p.id;
    if (key.trim()) {
      await app.call("saveCredential", { provider: id, secret: key.trim(), nickname: `${name.trim()} key` });
      key = "";
    }
    return id;
  }
  async function fetchModels() {
    busy = "fetch";
    error = "";
    try {
      const listed = await app.call("listModels", { provider: await store() });
      for (const m of listed) {
        if (!rows.some((r) => r.model === m.model)) rows.push({ model: m.model, context: m.context ? String(m.context) : "", on: false, thinking: null });
      }
      fetched = true;
      if (!listed.length) error = "The endpoint listed no chat models. Add one by its ID.";
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = "";
    }
  }
  function addById() {
    const model = byId.trim();
    if (!model) return;
    const row = rows.find((r) => r.model === model);
    if (row) row.on = true;
    else rows.push({ model, context: byIdContext.trim(), on: true, thinking: byIdThinking });
    byId = "";
    byIdContext = "";
    byIdThinking = null;
    added++;
  }
  async function save() {
    busy = "save";
    error = "";
    try {
      const provider = await store();
      const bad = picked.find((r) => r.context && !(Number(r.context) >= 2048));
      if (bad) throw new Error(`The context window for ${bad.model} should be at least 2048 tokens, or left empty.`);
      await app.call("setCustomModels", { provider, models: picked.map((r) => ({ model: r.model, context: r.context ? Number(r.context) : undefined, thinking: r.thinking })) });
      await app.refresh();
      draft = false;
      done(provider);
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = "";
    }
  }
  async function back() {
    if (draft && id) await app.call("removeProvider", id).catch(() => {});
    await app.refresh();
    cancel();
  }
</script>

<form class="custom" onsubmit={(e) => (e.preventDefault(), save())}>
  <div class="grid">
    <label><span>Name</span><input class="field" bind:value={name} placeholder="Desk GPU" aria-label="Endpoint name" /></label>
    <label><span>Base URL</span><input class="field mono" bind:value={base} placeholder="http://localhost:1234/v1" aria-label="Base URL" spellcheck="false" /></label>
  </div>
  <div class="seg" role="group" aria-label="Protocol">
    {#each PROTOCOLS as x (x.id)}<button type="button" aria-pressed={protocol === x.id} onclick={() => (protocol = x.id)}>{x.label}</button>{/each}
  </div>
  <label class="keyline">
    <span>Key</span>
    <input class="field" type="password" autocomplete="off" bind:value={key} aria-label="Endpoint key" placeholder={editing?.credentials.length ? "Kept · paste to add another" : local ? "Not needed on this computer" : "Paste the key"} />
  </label>

  <div class="models">
    <div class="mh">
      <b>Models</b><span class="count">{picked.length} chosen</span>
      <span class="push"></span>
      <button type="button" class="btn" disabled={!ready || !!busy} onclick={fetchModels}>{busy === "fetch" ? "Fetching…" : fetched ? "Fetch again" : "Fetch available models"}</button>
    </div>
    {#if rows.length}
      <ul class="rows">
        {#each rows as r (r.model)}
          <li class:on={r.on}>
            <label class="tick"><input type="checkbox" bind:checked={r.on} /><span class="mono">{r.model}</span></label>
            <input class="field ctx mono" inputmode="numeric" bind:value={r.context} placeholder="context" aria-label="Context window for {r.model}" />
            <ThinkingSetting value={r.thinking} label={r.model} change={(t) => (r.thinking = t)} />
          </li>
        {/each}
      </ul>
    {/if}
    <div class="byid">
      <input class="field mono" bind:value={byId} placeholder="+ Add model by ID" aria-label="Model ID" onkeydown={(e) => e.key === "Enter" && (e.preventDefault(), addById())} />
      <input class="field ctx mono" inputmode="numeric" bind:value={byIdContext} placeholder="context" aria-label="Context window for the new model" />
      {#key added}<ThinkingSetting value={null} label="the new model" change={(t) => (byIdThinking = t)} />{/key}
      <button type="button" class="btn" disabled={!byId.trim()} onclick={addById}>Add</button>
    </div>
  </div>

  {#if error}<p class="err">{error}</p>{/if}
  <div class="act">
    <button class="btn primary" disabled={!ready || !picked.length || !!busy}>{busy === "save" ? "Saving…" : editing ? "Save changes" : "Add endpoint"}</button>
    <button type="button" class="btn" onclick={back}>Cancel</button>
  </div>
</form>

<style>
  .custom { display: flex; flex-direction: column; gap: 14px; padding: 12px 0 6px; }
  .grid { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.6fr); gap: 10px; }
  label > span { display: block; margin-bottom: 4px; font-size: 12.5px; color: var(--ink-3); }
  .field { width: 100%; }
  .mono { font-family: "DM Mono", monospace; font-size: 13px; }
  .seg { align-self: flex-start; max-width: 100%; flex-wrap: wrap; height: auto; }
  .keyline { max-width: 420px; }
  .models { border-top: 1px solid var(--rule); padding-top: 10px; }
  .mh { display: flex; align-items: center; gap: 10px; }
  .mh b { font-weight: 400; font-size: 14.5px; }
  .count { font-size: 12.5px; color: var(--ink-3); }
  .push { flex: 1; }
  .rows { list-style: none; margin: 8px 0 0; padding: 0; max-height: 260px; overflow-y: auto; }
  .rows li { display: grid; grid-template-columns: minmax(0, 1fr) 110px 170px; align-items: center; gap: 10px; padding: 3px 0; color: var(--ink-3); }
  .rows li.on { color: var(--ink); }
  .tick { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .tick span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ctx { height: 30px; }
  .byid { display: grid; grid-template-columns: minmax(0, 1fr) 110px 170px auto; gap: 10px; margin-top: 10px; }
  .err { margin: 0; font-size: 13px; color: var(--accent); }
  .act { display: flex; gap: 8px; }
  @media (max-width: 700px) { .grid { grid-template-columns: 1fr; } }
</style>
