<!--
  You: the owner as OSCAR knows them. People, rhythms, what's on their mind, and what's
  coming up or still open. Every item is a memory, a task or a learned pattern, so it shows
  where it came from and can be corrected or forgotten like anywhere else.
  Two looks are open for the owner to pick (options.you): shelves, or a portrait with the
  day drawn as a dial.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Message, YouItem, YouView } from "../../lib/types";
  import { options } from "../../lib/options.svelte";
  import { fold, rise } from "../../lib/motion";
  import Orb from "../Orb.svelte";

  let you = $state<YouView | null>(null);
  let error = $state<string | null>(null);
  let chosen = $state<YouItem | null>(null);
  let source = $state<Message | null>(null);
  let editing = $state(false);
  let draft = $state("");
  let confirm = $state(false);
  let busy = $state(false);

  async function load() {
    try {
      you = await app.call("you", null);
      error = null;
      if (chosen && !all().some((i) => i.kind === chosen!.kind && i.id === chosen!.id)) chosen = null;
    } catch (e) {
      error = (e as Error).message;
    }
  }
  const all = () => (you ? [...you.people, ...you.rhythms, ...you.worries, ...you.followups] : []);
  $effect(() => {
    void app.status?.memories;
    void load();
  });
  $effect(() => {
    const c = chosen;
    editing = confirm = false;
    source = null;
    if (c?.source) void app.call("source", c.source).then((s) => (source = s)).catch(() => {});
  });

  /** People grouped by who, most talked-about first. */
  const people = $derived.by(() => {
    const m = new Map<string, YouItem[]>();
    for (const p of you?.people ?? []) m.set(p.who ?? "", [...(m.get(p.who ?? "") ?? []), p]);
    return [...m];
  });
  let person = $state<string | null>(null);
  /** The learned day, as minutes after midnight: drawn as the dial. */
  const day = $derived.by(() => {
    const r = you?.rhythms.find((x) => x.id === "rhythm.day");
    const m = r?.text.match(/(\d\d):(\d\d) to (\d\d):(\d\d)/);
    if (!m) return null;
    return { start: +m[1]! * 60 + +m[2]!, end: +m[3]! * 60 + +m[4]!, item: r! };
  });
  const point = (min: number, r: number) => {
    const a = (min / 1440) * Math.PI * 2 - Math.PI / 2;
    return [100 + r * Math.cos(a), 100 + r * Math.sin(a)] as const;
  };
  const hand = $derived.by(() => {
    const now = new Date(app.minute);
    return point(now.getHours() * 60 + now.getMinutes(), 62);
  });
  const arc = (a: number, b: number, r: number) => {
    const span = (b - a + 1440) % 1440;
    const [x1, y1] = point(a, r), [x2, y2] = point(b, r);
    return `M${x1} ${y1} A${r} ${r} 0 ${span > 720 ? 1 : 0} 1 ${x2} ${y2}`;
  };

  async function correct() {
    const c = chosen;
    if (!c || !draft.trim() || draft.trim() === c.text) return void (editing = false);
    busy = true;
    try {
      if (c.kind === "pattern") await app.call("correctPattern", { key: c.id, text: draft.trim() });
      else await app.call("edit", { id: Number(c.id), text: draft.trim() });
      chosen = null;
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function forget() {
    const c = chosen;
    if (!c) return;
    busy = true;
    try {
      if (c.kind === "pattern") await app.call("forgetPattern", c.id);
      else await app.call("forget", Number(c.id));
      chosen = null;
      await load();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  const when = (iso?: string) => (iso ? new Date(iso.length === 10 ? `${iso}T00:00` : iso).toLocaleDateString(undefined, { day: "numeric", month: "short" }) : "");
  const isChosen = (i: YouItem) => chosen?.kind === i.kind && chosen?.id === i.id;
  const empty = $derived(you && !all().length);
</script>

{#snippet row(i: YouItem)}
  <button class="row" aria-current={isChosen(i)} onclick={() => (chosen = isChosen(i) ? null : i)} out:fold>
    <span class="text">{i.text}</span>
    {#if i.when && i.kind !== "pattern"}<span class="when mono">{when(i.when)}</span>{/if}
    {#if i.kind === "task"}<span class="tag">open</span>{/if}
    {#if i.corrected}<span class="tag">your words</span>{/if}
  </button>
{/snippet}

{#snippet shelf(title: string, items: YouItem[], none: string)}
  <section class="shelf">
    <h2>{title} <span>{items.length || ""}</span></h2>
    {#each items as i (i.kind + i.id)}{@render row(i)}{:else}<p class="none">{none}</p>{/each}
  </section>
{/snippet}

<div class="you">
  <div class="main scroll">
    {#if error}<p class="error">{error} <button onclick={load}>Try again</button></p>{/if}
    {#if empty}
      <div class="empty" in:rise>
        <Orb size={56} />
        <h2>OSCAR is still getting to know you</h2>
        <p>Talk about the people in your life, your plans and what's on your mind. Your rhythm shows up after a week or so of talking. You can also bring memories from another assistant.</p>
      </div>
    {:else if you && options.you === "shelves"}
      <div class="shelves" in:rise>
        <section class="shelf">
          <h2>People <span>{people.length || ""}</span></h2>
          {#each people as [who, items] (who)}
            <p class="who">{who}</p>
            {#each items as i (i.kind + i.id)}{@render row(i)}{/each}
          {:else}<p class="none">No one yet. Mention someone and OSCAR keeps them here.</p>{/each}
        </section>
        {@render shelf("Your rhythm", you.rhythms, "Learned from when you talk, after a week or so.")}
        {@render shelf("On your mind", you.worries, "Nothing you've said you're worried about.")}
        {@render shelf("Coming up and open", you.followups, "Nothing dated or unfinished.")}
      </div>
    {:else if you}
      <div class="portrait" in:rise>
        <h1>{app.settings?.personalization.name || "You"}, as OSCAR knows you</h1>
        <div class="top">
          <figure class="dial" aria-label={day ? day.item.text : "Your day isn't learned yet"}>
            <svg viewBox="-12 -12 224 224" width="200" height="200">
              <circle cx="100" cy="100" r="78" class="track" />
              {#if day}
                <path d={arc(day.start, day.end, 78)} class="awake" />
                {#each [day.start, day.end] as m (m)}{@const [x, y] = point(m, 78)}<circle cx={x} cy={y} r="4.5" class="end" />{/each}
              {/if}
              {#each [0, 6, 12, 18] as h (h)}{@const [x, y] = point(h * 60, 96)}<text {x} {y} class="hour">{String(h).padStart(2, "0")}</text>{/each}
              <line x1="100" y1="100" x2={hand[0]} y2={hand[1]} class="hand" />
            </svg>
            {#if day}<button class="cap" onclick={() => (chosen = day.item)}>{day.item.text}</button>{:else}<figcaption class="cap">Your day shows here once OSCAR has a week of talk.</figcaption>{/if}
          </figure>
          <div class="people">
            <h2>People</h2>
            <div class="names">
              {#each people as [who, items] (who)}
                <button class="name" aria-pressed={person === who} onclick={() => (person = person === who ? null : who)}>{who}<span>{items.length}</span></button>
              {:else}<p class="none">No one yet.</p>{/each}
            </div>
            {#if person}{#each people.find(([w]) => w === person)?.[1] ?? [] as i (i.kind + i.id)}{@render row(i)}{/each}{/if}
          </div>
        </div>
        <div class="cols">
          {@render shelf("More about your rhythm", you.rhythms.filter((r) => r.id !== "rhythm.day"), "Nothing else learned yet.")}
          {@render shelf("On your mind", you.worries, "Nothing you've said you're worried about.")}
          {@render shelf("Coming up and open", you.followups, "Nothing dated or unfinished.")}
        </div>
      </div>
    {/if}
  </div>

  {#if chosen}
    {@const c = chosen}
    <aside class="detail scroll" in:rise={{ distance: 8 }}>
      <p class="kind">{c.kind === "pattern" ? `Learned from ${c.count ?? 0} of your messages` : c.kind === "task" ? "Still open" : c.who ? `About ${c.who}` : "A memory"}</p>
      {#if editing}
        <textarea bind:value={draft} rows="3" aria-label="In your words"></textarea>
        <div class="actions">
          <button class="primary" disabled={busy} onclick={correct}>Save</button>
          <button class="ghost" onclick={() => (editing = false)}>Cancel</button>
        </div>
      {:else}
        <h2 class="fact">{c.text}</h2>
        {#if c.kind !== "task"}
          <div class="actions">
            <button class="ghost" onclick={() => ((draft = c.text), (editing = true))}>Correct</button>
            {#if confirm}
              <span class="warn">{c.kind === "pattern" ? "OSCAR stops using it and never learns it again." : "OSCAR stops using this everywhere. This can't be undone."}</span>
              <button class="danger" disabled={busy} onclick={forget}>Forget</button>
              <button class="ghost" onclick={() => (confirm = false)}>Keep</button>
            {:else}
              <button class="ghost" onclick={() => (confirm = true)}>Forget</button>
            {/if}
          </div>
        {/if}
      {/if}
      <section class="said">
        <h3>{c.kind === "pattern" ? "One of the messages it came from" : "In your words"}</h3>
        {#if source}
          <blockquote>{source.content}</blockquote>
          <p class="meta">{new Date(source.created).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}</p>
        {:else}<p class="meta">…</p>{/if}
      </section>
    </aside>
  {/if}
</div>

<style>
  .you { display: grid; grid-template-columns: 1fr auto; min-height: 0; height: 100%; }
  .main { padding: 24px 32px 40px; min-width: 0; }
  .shelves { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 8px 28px; align-items: start; }
  .shelf h2, .people h2 { display: flex; justify-content: space-between; margin: 6px 8px 4px; font-weight: 400; font-size: 12px; color: var(--ink-3); letter-spacing: .02em; }
  .who { margin: 10px 8px 2px; font-size: 13px; color: var(--ink); }
  .row { display: flex; align-items: baseline; gap: 10px; width: 100%; padding: 7px 8px; border-radius: 8px; text-align: left; font-size: 14px; color: var(--ink-2); transition: background var(--fast) var(--ease); }
  .row .text { flex: 1; min-width: 0; }
  .row:hover { background: var(--hover); color: var(--ink); }
  .row[aria-current="true"] { background: var(--sunk); color: var(--ink); }
  .when { font-size: 11px; color: var(--ink-3); }
  .tag { font-size: 11px; color: var(--accent); }
  .none { margin: 6px 8px 14px; font-size: 13.5px; color: var(--ink-3); }

  .portrait h1 { margin: 6px 0 22px; font-weight: 300; font-size: 26px; }
  .top { display: grid; grid-template-columns: 240px 1fr; gap: 36px; align-items: start; margin-bottom: 26px; }
  .dial { margin: 0; display: grid; justify-items: center; gap: 8px; }
  .track { fill: none; stroke: var(--rule-2); stroke-width: 10; }
  .awake { fill: none; stroke: var(--accent-fill); stroke-width: 10; stroke-linecap: round; }
  .end { fill: var(--paper); stroke: var(--accent-fill); stroke-width: 3; }
  .hand { stroke: var(--ink-3); stroke-width: 1.5; stroke-linecap: round; }
  .hour { font: 10px "DM Mono", monospace; fill: var(--ink-3); text-anchor: middle; dominant-baseline: middle; }
  .cap { font-size: 13px; color: var(--ink-2); text-align: center; max-width: 230px; }
  button.cap:hover { color: var(--ink); text-decoration: underline; text-underline-offset: 3px; }
  .names { display: flex; flex-wrap: wrap; gap: 6px; margin: 4px 8px 10px; }
  .name { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border-radius: 15px; border: 1px solid var(--rule-2); font-size: 13.5px; color: var(--ink-2); }
  .name span { font: 11px "DM Mono", monospace; color: var(--ink-3); }
  .name[aria-pressed="true"] { background: var(--ink); color: var(--paper); border-color: var(--ink); }
  .name[aria-pressed="true"] span { color: var(--paper); }
  .cols { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 24px; }

  .detail { width: min(420px, 40vw); padding: 28px 32px; border-left: 1px solid var(--rule); }
  .kind { margin: 0 0 10px; font-size: 12.5px; color: var(--ink-3); }
  .fact { margin: 0 0 16px; font-weight: 300; font-size: 22px; line-height: 1.35; }
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .ghost, .primary, .danger { display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 12px; border-radius: 9px; font-size: 13.5px; }
  .ghost { border: 1px solid var(--rule-2); color: var(--ink-2); }
  .ghost:hover { color: var(--ink); background: var(--hover); }
  .primary { background: var(--ink); color: var(--paper); }
  .danger { background: var(--accent-fill); color: #fff; }
  .warn { font-size: 13px; color: var(--ink-2); margin: 0 4px; }
  textarea { width: 100%; padding: 10px 12px; margin-bottom: 8px; border: 1px solid var(--rule-2); border-radius: 12px; background: var(--raised); font-size: 17px; font-weight: 300; line-height: 1.4; resize: vertical; outline: none; }
  textarea:focus { border-color: var(--accent-fill); }
  .said { margin-top: 28px; padding-top: 16px; border-top: 1px solid var(--rule); }
  h3 { margin: 0 0 10px; font-weight: 400; font-size: 12px; letter-spacing: .03em; color: var(--ink-3); }
  blockquote { margin: 0; padding-left: 14px; border-left: 2px solid var(--accent-fill); white-space: pre-wrap; }
  .meta { margin: 6px 0 0; font-size: 12px; color: var(--ink-3); }
  .empty { max-width: 460px; padding-top: 8vh; color: var(--ink-2); }
  .empty h2 { margin: 18px 0 6px; font-weight: 300; font-size: 24px; color: var(--ink); }
  .error { color: var(--accent); font-size: 14px; }
  @media (max-width: 1100px) { .cols { grid-template-columns: 1fr 1fr; } .top { grid-template-columns: 1fr; } }
  @media (max-width: 860px) { .you { grid-template-columns: 1fr; } .detail { width: auto; border-left: 0; border-top: 1px solid var(--rule); } .cols { grid-template-columns: 1fr; } }
</style>
