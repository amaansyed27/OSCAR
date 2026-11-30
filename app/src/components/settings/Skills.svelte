<!--
  Skills and plugins. A skill is instructions OSCAR reads only when a request needs them; a
  plugin is a folder of skills and servers. A plugin is opened and shown before it is added.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { PluginRecord, PluginSummary, Skill, SkillListing } from "../../lib/types";
  import Switch from "../Switch.svelte";

  let skills = $state<Skill[]>([]);
  let plugins = $state<PluginRecord[]>([]);
  let problem = $state<string | null>(null);
  let draft = $state<{ name: string; description: string; body: string } | null>(null);
  let drafting = $state(false);
  let folder = $state("");
  let preview = $state<PluginSummary | null>(null);
  // skills.sh: a search, then one skill added into OSCAR's own skills folder.
  let query = $state("");
  let found = $state<SkillListing[] | null>(null);
  let searching = $state(false);
  let installing = $state<string | null>(null);
  let addedNote = $state<string | null>(null);
  async function search() {
    searching = true;
    found = (await act(() => app.call("searchSkills", query.trim()))) ?? null;
    searching = false;
  }
  async function add(l: SkillListing) {
    installing = `${l.source}/${l.skillId}`;
    const out = await act(() => app.call("installSkill", { source: l.source, skillId: l.skillId }));
    installing = null;
    if (!out) return;
    addedNote = `Added ${out.name}${out.license ? ` · ${out.license}` : " · no licence stated"}${out.scripts.length ? ` · its ${out.scripts.length === 1 ? "script runs" : "scripts run"} only after you allow ${out.scripts.length === 1 ? "it" : "them"}` : ""}.`;
    if (found) found = found.map((f) => (f === l ? { ...f, installed: true } : f));
    await load();
  }

  const sourceWord = (s: string) => (s.startsWith("plugin:") ? s.slice(7) : s === "app" ? "with OSCAR" : s === "user" ? "yours" : s);
  async function load() {
    [skills, plugins] = await Promise.all([app.call("skills", null), app.call("plugins", null)]);
  }
  $effect(() => void load().catch((e) => (problem = (e as Error).message)));
  async function act<T>(run: () => Promise<T>): Promise<T | undefined> {
    problem = null;
    try {
      const out = await run();
      void app.loadTools();
      return out;
    } catch (e) {
      problem = (e as Error).message;
    }
  }
  async function startDraft() {
    drafting = true;
    draft = (await act(() => app.call("draftSkill", null))) ?? null;
    drafting = false;
  }
  async function save(replace = false) {
    if (!draft) return;
    const d = draft;
    const out = await act(() => app.call("saveSkill", { ...d, replace }));
    if (out) (skills = out), (draft = null);
  }
  async function inspect() {
    preview = (await act(() => app.call("inspectPlugin", folder.trim()))) ?? null;
  }
  async function install() {
    if (await act(() => app.call("installPlugin", { folder: folder.trim(), digest: preview?.digest ?? "" }))) {
      preview = null;
      folder = "";
      await load();
    }
  }
</script>

<h2>Skills and plugins</h2>
<p class="lede">Skills teach OSCAR a way of working. It reads one only when your request calls for it.</p>
{#if problem}<p class="bad">{problem}</p>{/if}

<section class="group">
  <h3>Skills</h3>
  {#if !skills.length}<p class="empty">None yet. Save one from a conversation, or add a plugin.</p>{/if}
  {#each skills as s (s.name)}
    <div class="line" class:broken={s.problem}>
      <span class="what">
        <b>{s.name}</b>
        <span>{s.problem ?? s.description}</span>
      </span>
      <span class="reading">{sourceWord(s.source)}{s.scripts.length ? ` · ${s.scripts.length} ${s.scripts.length === 1 ? "script" : "scripts"}` : ""}</span>
      <Switch on={s.enabled && !s.problem} disabled={!!s.problem} label="Use {s.name}" change={async (v) => (skills = (await act(() => app.call("setSkillEnabled", { name: s.name, enabled: v }))) ?? skills)} />
    </div>
  {/each}
  {#if draft}
    <form class="editor" onsubmit={(e) => (e.preventDefault(), save())}>
      <input class="field mono" bind:value={draft.name} aria-label="Skill name" required />
      <input class="field" bind:value={draft.description} aria-label="When to use it" required />
      <textarea class="field mono" bind:value={draft.body} rows="12" aria-label="Instructions"></textarea>
      <div class="row">
        <button class="btn primary">Save skill</button>
        {#if problem?.includes("already")}<button type="button" class="btn" onclick={() => save(true)}>Replace it</button>{/if}
        <button type="button" class="btn" onclick={() => (draft = null)}>Discard</button>
      </div>
    </form>
  {:else}
    <button class="btn more" onclick={startDraft} disabled={drafting || !app.rows.length}>{drafting ? "Writing a draft…" : "Draft a skill from this conversation"}</button>
  {/if}
</section>

<section class="group">
  <h3>From skills.sh</h3>
  <form class="open" onsubmit={(e) => (e.preventDefault(), search())}>
    <input class="field" type="search" placeholder="Find a skill, e.g. pdf, changelog, slides" aria-label="Search skills.sh" bind:value={query} />
    <button class="btn" disabled={!query.trim() || searching}>{searching ? "Looking…" : "Search"}</button>
  </form>
  {#if addedNote}<p class="note">{addedNote}</p>{/if}
  {#if found && !found.length}<p class="empty">Nothing on skills.sh for that.</p>{/if}
  {#each found ?? [] as l (`${l.source}/${l.skillId}`)}
    <div class="line">
      <span class="what"><b>{l.name}</b><span class="mono">{l.source}</span></span>
      <span class="reading">{l.installs.toLocaleString()} installs</span>
      {#if l.installed}<span class="reading">added</span>
      {:else}<button class="btn" disabled={!!installing} onclick={() => add(l)}>{installing === `${l.source}/${l.skillId}` ? "Adding…" : "Add"}</button>{/if}
    </div>
  {/each}
</section>

<section class="group">
  <h3>Plugins</h3>
  {#each plugins as p (p.name)}
    <div class="line">
      <span class="what"><b>{p.name} <small class="mono">{p.version}</small></b><span>{p.description}</span></span>
      <button class="btn" onclick={async () => (plugins = (await act(() => app.call("removePlugin", p.name))) ?? plugins, void load())}>Remove</button>
      <Switch on={p.enabled} label="Use {p.name}" change={async (v) => (plugins = (await act(() => app.call("setPluginEnabled", { name: p.name, enabled: v }))) ?? plugins, void load())} />
    </div>
  {/each}
  <form class="open" onsubmit={(e) => (e.preventDefault(), inspect())}>
    <input class="field mono" placeholder="Plugin folder, e.g. D:\plugins\release-tools" bind:value={folder} />
    <button class="btn" disabled={!folder.trim()}>Open</button>
  </form>
  {#if preview}
    <div class="preview">
      <p><b>{preview.name}</b> <span class="mono">{preview.version}</span> — {preview.description}</p>
      {#if preview.refused}<p class="bad">{preview.refused}</p>{/if}
      {#each preview.skills as s}<p class="brings">Skill <b>{s.name}</b>{s.scripts.length ? `, runs ${s.scripts.length} ${s.scripts.length === 1 ? "script" : "scripts"} after you allow it` : ""}</p>{/each}
      {#each preview.servers as s}<p class="brings">Server <b>{s.name}</b> <span class="mono">{s.runs}</span>{s.needs.length ? `, needs ${s.needs.join(", ")}` : ""}</p>{/each}
      {#if preview.ignored.length}<p class="note">Not used by OSCAR: {preview.ignored.join(", ")}</p>{/if}
      <div class="row">
        <button class="btn primary" disabled={!!preview.refused} onclick={install}>Add plugin</button>
        <button class="btn" onclick={() => (preview = null)}>Cancel</button>
      </div>
    </div>
  {/if}
</section>

<style>
  .bad { color: var(--accent); font-size: 13px; }
  .empty { color: var(--ink-3); margin: 0 0 6px; }
  .reading { font-size: 12.5px; color: var(--ink-3); white-space: nowrap; }
  .broken .what span { color: var(--accent); }
  .what > span { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .what small { font-size: 11.5px; color: var(--ink-3); }
  .more { margin-top: 14px; }
  .editor { display: grid; gap: 8px; margin-top: 14px; }
  .editor textarea { resize: vertical; font-size: 12.5px; line-height: 1.55; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  .open { display: flex; gap: 8px; margin-top: 14px; max-width: 620px; }
  .preview { margin-top: 12px; padding: 14px 16px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); max-width: 620px; }
  .preview p { margin: 0 0 6px; font-size: 13.5px; }
  .preview .brings { color: var(--ink-2); }
  .preview b { font-weight: 500; }
  .note { color: var(--ink-3); font-size: 12.5px; }
  .preview .row { margin-top: 10px; }
</style>
