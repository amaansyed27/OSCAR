<!--
  Add your own: an address that signs in, or a program run on this machine. One plain sheet.
  Above it, a search of the MCP Registry; anything not on Orbit's shelf is marked untested.
-->
<script lang="ts">
  import type { RegistryHit } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import { orbit } from "./data.svelte";

  let { done }: { done?: () => void } = $props();
  let kind = $state<"url" | "command">("url");
  let name = $state("");
  let url = $state("");
  let command = $state("");
  let args = $state("");
  let q = $state("");
  let hits = $state<RegistryHit[] | null>(null);
  let hidden = $state(0);
  let searching = $state(false);

  async function search(e: Event) {
    e.preventDefault();
    if (!q.trim()) return;
    searching = true;
    ({ results: hits, hidden } = await orbit.searchRegistry(q.trim()));
    searching = false;
  }
  function use(h: RegistryHit) {
    name = h.title || h.name.split("/").pop() || "";
    if (h.url) (kind = "url"), (url = h.url);
    else if (h.package) {
      kind = "command";
      const p = h.package;
      command = p.kind === "pypi" ? "uvx" : "npx";
      args = p.kind === "pypi" ? `${p.id}==${p.version}` : `-y\n${p.id}@${p.version}`;
    }
  }
  async function add(e: Event) {
    e.preventDefault();
    const ok = kind === "url" ? await orbit.addAddress(url, name) : await orbit.addCommand(name, command, args.split("\n").map((a) => a.trim()).filter(Boolean));
    if (ok !== undefined) ((name = url = command = args = ""), done?.());
  }
</script>

<section class="own">
  <form class="find" onsubmit={search}>
    <Icon name="search" size={15} />
    <input bind:value={q} placeholder="Search the MCP Registry" aria-label="Search the MCP Registry" />
    {#if searching}<span class="quiet">…</span>{/if}
  </form>
  {#if hits}
    <ul class="hits">
      {#each hits as h (h.name + h.version)}
        <li>
          <span class="what"><b>{h.title || h.name}</b><span>{h.description}</span></span>
          <span class="mono v">{h.tested ? "on the shelf" : "untested"}</span>
          <button class="btn" disabled={!h.url && !h.package} onclick={() => use(h)}>Use</button>
        </li>
      {:else}
        <li class="quiet">Nothing free in the Registry for “{q}”.</li>
      {/each}
    </ul>
    {#if hidden}<p class="quiet">{hidden} more left out: they charge per use or take payments.</p>{/if}
  {/if}

  <form class="sheet" onsubmit={add}>
    <div class="seg" role="radiogroup" aria-label="What it is">
      <button type="button" aria-pressed={kind === "url"} onclick={() => (kind = "url")}>An address</button>
      <button type="button" aria-pressed={kind === "command"} onclick={() => (kind = "command")}>A program</button>
    </div>
    <input class="field" placeholder="Name" aria-label="Name" bind:value={name} required={kind === "command"} />
    {#if kind === "url"}
      <input class="field mono" placeholder="https://mcp.example.com/mcp" aria-label="Address" bind:value={url} required />
    {:else}
      <input class="field mono" placeholder="Command, e.g. npx" aria-label="Command" bind:value={command} required />
      <textarea class="field mono" rows="3" placeholder="Arguments, one per line" aria-label="Arguments" bind:value={args}></textarea>
    {/if}
    <button class="btn primary" disabled={orbit.busy !== null}>{kind === "url" ? "Connect" : "Add"}</button>
  </form>
</section>

<style>
  .own { display: grid; grid-template-columns: minmax(0, 1fr); gap: 14px; }
  .find { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 12px; border-radius: 10px; background: var(--sunk); color: var(--ink-3); }
  .find:focus-within { box-shadow: 0 0 0 1px var(--rule-2); }
  .find input { flex: 1; min-width: 0; border: 0; outline: none; background: none; font-size: 14px; }
  .hits { list-style: none; margin: 0; padding: 0; }
  .hits li { display: flex; align-items: center; gap: 12px; padding: 10px 0; border-top: 1px solid var(--rule); }
  .what { flex: 1; min-width: 0; }
  .what b { display: block; font-weight: 400; font-size: 14px; }
  .what span { display: block; font-size: 12.5px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .v { font-size: 11px; color: var(--ink-3); white-space: nowrap; }
  .sheet { display: grid; gap: 8px; max-width: 520px; }
  .sheet .seg { justify-self: start; }
  .sheet .primary { justify-self: start; }
  .sheet textarea { resize: vertical; font-size: 12.5px; }
  .quiet { margin: 0; color: var(--ink-3); font-size: 13px; }
</style>
