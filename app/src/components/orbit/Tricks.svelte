<!--
  Tricks: the skills OSCAR knows (SKILL.md), then skills.sh to find more. "+" makes one: write
  it, draft it from this conversation, or bring a skill folder in. @name in the composer forces one.
-->
<script lang="ts">
  import type { SkillListing } from "../../lib/types";
  import { app } from "../../lib/state.svelte";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";
  import { orbit } from "./data.svelte";

  let { dense = false }: { dense?: boolean } = $props();
  let q = $state("");
  let hits = $state<SkillListing[] | null>(null);
  let searching = $state(false);
  let menu = $state(false);
  let draft = $state<{ name: string; description: string; body: string } | null>(null);
  let rows = $state<Record<string, HTMLElement>>({});
  const fmt = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(n >= 10000 ? 0 : 1)}k` : `${n}`);
  const from = (s: string) => (s === "app" ? "with OSCAR" : s === "user" ? "yours" : s.startsWith("plugin:") ? s.slice(7) : s);

  // A dot picked on the map brings its row into view.
  $effect(() => {
    const el = orbit.trick ? rows[orbit.trick] : null;
    el?.scrollIntoView({ block: "nearest", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  });

  async function search(e: Event) {
    e.preventDefault();
    if (!q.trim()) return;
    searching = true;
    hits = await orbit.searchSkills(q.trim());
    searching = false;
  }
  async function install(l: SkillListing) {
    await orbit.installSkill(l);
    if (hits) hits = hits.map((h) => (h === l ? { ...h, installed: true } : h));
  }
  async function make(how: "write" | "draft" | "import") {
    menu = false;
    if (how === "write") draft = { name: "", description: "", body: "" };
    else if (how === "draft") draft = (await orbit.draftSkill()) ?? null;
    else await orbit.importSkill();
  }
  async function save(replace = false) {
    if (draft && (await orbit.saveSkill(draft, replace))) draft = null;
  }
</script>

<section class="tricks" class:dense>
  <header>
    <h2>Tricks</h2>
    <div class="plus">
      <button class="add" aria-label="New skill" aria-haspopup="menu" aria-expanded={menu} onclick={() => (menu = !menu)}><Icon name="plus" size={16} /></button>
      {#if menu}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="menu" role="menu" tabindex="-1" onkeydown={(e) => e.key === "Escape" && (menu = false)}>
          <button role="menuitem" onclick={() => make("write")}>Write a new skill</button>
          <button role="menuitem" disabled={!app.rows.length} onclick={() => make("draft")}>Draft from this conversation</button>
          <button role="menuitem" onclick={() => make("import")}>Import a skill folder…</button>
        </div>
      {/if}
    </div>
  </header>
  {#if orbit.problem}<p class="bad">{orbit.problem}</p>{/if}

  {#if draft}
    <form class="editor" onsubmit={(e) => (e.preventDefault(), save())}>
      <input class="field mono" bind:value={draft.name} placeholder="name-in-small-words" aria-label="Skill name" required />
      <input class="field" bind:value={draft.description} placeholder="When OSCAR should use it" aria-label="When to use it" required />
      <textarea class="field mono" bind:value={draft.body} rows="10" placeholder="The instructions, in Markdown" aria-label="Instructions"></textarea>
      <div class="row">
        <button class="btn primary" disabled={orbit.busy === "save"}>Save skill</button>
        {#if orbit.problem?.includes("already")}<button type="button" class="btn" onclick={() => save(true)}>Replace it</button>{/if}
        <button type="button" class="btn" onclick={() => (draft = null)}>Discard</button>
      </div>
    </form>
  {:else if orbit.busy === "draft"}<p class="quiet">Writing a draft…</p>{/if}

  <ul>
    {#each orbit.skills as s (s.name)}
      <li bind:this={rows[s.name]} class:picked={orbit.trick === s.name}>
        <span class="what">
          <b><span class="mono at">@</span>{s.name}</b>
          <span class:bad={s.problem}>{s.problem ?? s.description}</span>
          {#if orbit.trick === s.name}<span class="mono meta">{from(s.source)}{s.license ? ` · ${s.license}` : ""}{s.scripts.length ? ` · ${s.scripts.length} ${s.scripts.length === 1 ? "script" : "scripts"}, each asks first` : ""}</span>{/if}
        </span>
        <Switch on={s.enabled && !s.problem} disabled={!!s.problem} label="Use {s.name}" change={(v) => orbit.setSkill(s.name, v)} />
      </li>
    {:else}
      <li class="quiet">No skills yet. Use + to make one.</li>
    {/each}
  </ul>

  <form class="find" onsubmit={search}>
    <Icon name="search" size={15} />
    <input bind:value={q} placeholder="Find a skill on skills.sh" aria-label="Find a skill on skills.sh" />
    {#if searching}<span class="quiet">…</span>{/if}
  </form>
  {#if hits}
    <ul>
      {#each hits as h (h.source + h.skillId)}
        <li>
          <span class="what"><b>{h.name}</b><span class="mono">{h.source}</span></span>
          <span class="mono n">{fmt(h.installs)}</span>
          {#if h.installed}<span class="quiet">Installed</span>
          {:else}<button class="btn" disabled={orbit.busy !== null} onclick={() => install(h)}>Install</button>{/if}
        </li>
      {:else}
        <li class="quiet">Nothing on skills.sh for “{q}”.</li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .tricks { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; align-content: start; }
  header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 4px; }
  h2 { margin: 0; font-weight: 300; font-size: 26px; }
  .dense h2 { font-size: 22px; }
  .plus { position: relative; }
  .add { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 9px; color: var(--ink-2); background: var(--sunk); transition: background var(--fast) var(--ease); }
  .add:hover, .add[aria-expanded="true"] { color: var(--ink); background: var(--raised); box-shadow: var(--shadow); }
  .menu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 5; display: grid; min-width: 230px; padding: 5px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); animation: drop var(--fast) var(--ease); }
  .menu button { text-align: left; padding: 8px 10px; border-radius: 8px; font-size: 13.5px; color: var(--ink-2); }
  .menu button:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .menu button:disabled { opacity: .45; }
  @keyframes drop { from { opacity: 0; transform: translateY(-3px); } }
  .editor { display: grid; gap: 8px; }
  .editor textarea { resize: vertical; font-size: 12.5px; line-height: 1.55; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  .find { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 12px; margin-top: 8px; border-radius: 10px; background: var(--sunk); color: var(--ink-3); }
  .find:focus-within { box-shadow: 0 0 0 1px var(--rule-2); }
  .find input { flex: 1; min-width: 0; border: 0; outline: none; background: none; font-size: 14px; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 12px; padding: 10px 8px; margin: 0 -8px; border-top: 1px solid var(--rule); border-radius: 0; transition: background var(--fast) var(--ease); }
  li.picked { background: var(--sunk); border-radius: 10px; border-top-color: transparent; }
  li.picked + li { border-top-color: transparent; }
  .dense li { padding: 7px 8px; }
  .what { flex: 1; min-width: 0; }
  .what b { display: block; font-weight: 400; font-size: 14px; }
  .what > span { display: block; font-size: 12.5px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .picked .what > span { white-space: normal; }
  .what .meta { margin-top: 4px; font-size: 11.5px; }
  .at { color: var(--accent); font-size: 13px; margin-right: 1px; }
  .n { font-size: 11.5px; color: var(--ink-3); }
  .quiet { color: var(--ink-3); font-size: 13px; }
  .bad { color: var(--accent); font-size: 13px; margin: 0; }
  @media (prefers-reduced-motion: reduce) { .menu { animation: none; } li { transition: none; } }
</style>
