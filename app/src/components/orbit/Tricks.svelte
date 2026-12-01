<!--
  Tricks: the skills OSCAR knows, then skills.sh to find more. The same calm rows as Reach;
  @name in the composer forces one.
-->
<script lang="ts">
  import type { SkillListing } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";
  import { orbit } from "./data.svelte";

  let { dense = false }: { dense?: boolean } = $props();
  let q = $state("");
  let hits = $state<SkillListing[] | null>(null);
  let searching = $state(false);
  const fmt = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(n >= 10000 ? 0 : 1)}k` : `${n}`);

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
</script>

<section class="tricks" class:dense>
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
  <ul>
    {#each orbit.skills as s (s.name)}
      <li>
        <span class="what"><b><span class="mono at">@</span>{s.name}</b><span>{s.problem ?? s.description}</span></span>
        <Switch on={s.enabled} label="Use {s.name}" change={(v) => orbit.setSkill(s.name, v)} />
      </li>
    {:else}
      <li class="quiet">No skills yet.</li>
    {/each}
  </ul>
</section>

<style>
  .tricks { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; align-content: start; }
  .find { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 12px; border-radius: 10px; background: var(--sunk); color: var(--ink-3); }
  .find:focus-within { box-shadow: 0 0 0 1px var(--rule-2); }
  .find input { flex: 1; min-width: 0; border: 0; outline: none; background: none; font-size: 14px; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 12px; padding: 10px 0; border-top: 1px solid var(--rule); }
  .dense li { padding: 7px 0; }
  .what { flex: 1; min-width: 0; }
  .what b { display: block; font-weight: 400; font-size: 14px; }
  .what > span { display: block; font-size: 12.5px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .at { color: var(--accent); font-size: 13px; margin-right: 1px; }
  .n { font-size: 11.5px; color: var(--ink-3); }
  .quiet { color: var(--ink-3); font-size: 13px; }
</style>
