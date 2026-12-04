<!--
  Accounts: which signed-in accounts are OSCAR's own, which one is yours, and the rest of
  yours. Identity and grouping only; the label is yours to change. Signing in happens in Orbit.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Connection } from "../../lib/types";
  import { fold } from "../../lib/motion";

  let list = $state<Connection[]>([]);
  let problem = $state("");
  $effect(() => {
    void app.call("connections", null).then((c) => (list = c.connections.filter((x) => x.kind !== "server"))).catch(() => {});
  });
  type Role = NonNullable<Connection["role"]>;
  const GROUPS: { role: Role; title: string; about: string }[] = [
    { role: "oscar", title: "OSCAR's own", about: "Accounts OSCAR acts as itself." },
    { role: "personal", title: "Yours", about: "Your main personal account. One at most." },
    { role: "other", title: "Your others", about: "Work, college and the rest." },
  ];
  const group = (r: Role) => list.filter((c) => (c.role || "other") === r);
  async function set(id: string, arg: { role?: Role; label?: string }) {
    problem = "";
    try {
      const c = await app.call("setAccount", { id, ...arg });
      list = c.connections.filter((x) => x.kind !== "server");
    } catch (e) {
      problem = (e as Error).message;
    }
  }
</script>

<h2>Accounts</h2>
<p class="lede">Whose each account is. This only names and groups them; what OSCAR may do stays in Orbit.</p>

{#if !list.length}
  <p class="quiet">No accounts yet. Sign in to Google or another account in Orbit and it shows here.</p>
  <button class="btn" onclick={() => (app.page = "orbit")}>Open Orbit</button>
{:else}
  {#each GROUPS as g (g.role)}
    <div class="group">
      <h3>{g.title}</h3>
      {#each group(g.role) as c (c.id)}
        <div class="line" transition:fold>
          <div class="what">
            <input class="name" value={c.label} maxlength="40" aria-label="Label for {c.who || c.label}" onchange={(e) => set(c.id, { label: (e.target as HTMLInputElement).value })} />
            <span class="mono">{c.who || c.id}{c.role ? "" : " · not sorted yet"}</span>
          </div>
          <div class="seg" role="group" aria-label="Whose is {c.label}">
            {#each GROUPS as o (o.role)}<button aria-pressed={(c.role || "") === o.role} onclick={() => set(c.id, { role: o.role })}>{o.role === "oscar" ? "OSCAR" : o.role === "personal" ? "Mine" : "Other"}</button>{/each}
          </div>
        </div>
      {:else}
        <p class="quiet">{g.about}</p>
      {/each}
    </div>
  {/each}
{/if}
{#if problem}<p class="bad">{problem}</p>{/if}

<style>
  .what { min-width: 0; }
  .name { display: block; width: 100%; max-width: 320px; padding: 2px 6px; margin-left: -6px; border: 1px solid transparent; border-radius: 7px; background: none; font-size: 14.5px; color: var(--ink); outline: none; }
  .name:hover { border-color: var(--rule-2); }
  .name:focus { border-color: var(--accent-fill); background: var(--raised); }
  .mono { font-size: 11.5px; color: var(--ink-3); }
  .quiet { margin: 0 0 6px; color: var(--ink-3); font-size: 13.5px; }
  .bad { color: var(--accent); font-size: 13px; }
</style>
