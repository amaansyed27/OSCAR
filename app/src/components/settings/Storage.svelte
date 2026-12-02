<!--
  Storage: OSCAR's three places on the drives they sit on, drawn to scale. OSCAR's share is
  usually a sliver of a drive, so it is drawn to scale with only a small floor (a few pixels
  per place, so each colour shows), named beside its bracket, with its places hanging below. The box and the OSCAR folder move; a move asks first with the
  destination drive's free space, shows progress, and is checked before the old copy goes.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { StoragePlace } from "../../lib/types";

  type Key = "insides" | "box" | "folder";
  const NAMES: Record<Key, string> = { insides: "OSCAR's own files", box: "OSCAR Box", folder: "OSCAR folder" };
  const NOTES: Record<Key, string> = { insides: "Memory, history, settings and kept versions. Stays here.", box: "Where OSCAR runs code, sealed off from your PC.", folder: "Creations and Received: yours to open." };
  const fmt = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(b >= 1e10 ? 0 : 1)} GB` : b >= 1e6 ? `${Math.round(b / 1e6)} MB` : b > 0 ? `${Math.max(1, Math.round(b / 1e3))} KB` : "empty");

  let problem = $state("");
  // A move or reset being asked about, or under way.
  let ask = $state<{ what: "box" | "folder"; to: string; free: number; need: number } | { what: "reset" } | null>(null);
  let busy = $state<"" | "box" | "folder" | "reset" | "setup">("");
  $effect(() => void app.loadStorage());

  const s = $derived(app.storage);
  const places = $derived(s ? (["insides", "box", "folder"] as Key[]).map((k) => ({ key: k, ...s[k] })) : []);
  const total = $derived(places.reduce((n, p) => n + p.bytes, 0));
  const drives = $derived.by(() => {
    const by = new Map<string, { drive: string; free: number; total: number; here: (StoragePlace & { key: Key })[] }>();
    for (const p of places) {
      const d = by.get(p.drive) ?? { drive: p.drive, free: p.free, total: p.total, here: [] };
      d.here.push(p);
      by.set(p.drive, d);
    }
    return [...by.values()];
  });

  async function move(what: "box" | "folder") {
    problem = "";
    const to = await app.pickFolder();
    if (!to || !s) return;
    const space = await app.call("driveSpace", to).catch(() => null);
    ask = { what, to, free: space?.free ?? 0, need: s[what].bytes };
  }
  async function go() {
    const a = ask;
    if (!a) return;
    ask = null;
    problem = "";
    busy = a.what === "reset" ? "reset" : a.what;
    try {
      if (a.what === "reset") await app.storageAction("resetBox", null);
      else await app.storageAction(a.what === "box" ? "moveBox" : "moveOscarFolder", a.to);
    } catch (e) {
      problem = (e as Error).message;
    }
    busy = "";
  }
  async function setUp() {
    busy = "setup";
    problem = "";
    try {
      await app.storageAction("setUpBox", null);
    } catch (e) {
      problem = (e as Error).message;
    }
    busy = "";
  }
  const pct = (n: number, of: number) => `${Math.min(100, (n / Math.max(of, 1)) * 100)}%`;
  const enough = $derived(ask && ask.what !== "reset" ? ask.free === 0 || ask.free > ask.need + 256e6 : true);
</script>

<h2>Storage</h2>
<p class="lede">Where OSCAR keeps things on this PC. The box and your OSCAR folder can move to another drive.</p>

{#if !s}
  <p class="quiet">Measuring…</p>
{:else}
  <p class="big">{fmt(total)}<small>used by OSCAR</small></p>
  {#each drives as d (d.drive)}
    {@const mine = d.here.reduce((n, p) => n + p.bytes, 0)}
    {@const others = Math.max(0, d.total - d.free - mine)}
    <section class="drive" style:--mine="max({d.here.length * 4 - 1}px, {pct(mine, d.total)})">
      <div class="head"><span>{d.drive} drive</span><span class="quiet">{fmt(d.free)} free of {fmt(d.total)}</span></div>
      <!-- To scale; OSCAR's part only keeps a few pixels per place so each colour shows. -->
      <div class="bar" role="img" aria-label="{d.drive}: OSCAR {fmt(mine)}, other files {fmt(others)}, free {fmt(d.free)}">
        <span class="mine">
          {#each d.here as p (p.key)}<span class="piece {p.key}" style:flex-grow={p.bytes / Math.max(mine, 1)}></span>{/each}
        </span>
        <span class="other" style:flex-basis={pct(others, d.total)}></span>
      </div>
      <div class="tie"><span class="bracket" aria-hidden="true"></span><span class="label mono">OSCAR {fmt(mine)}</span></div>
      <ul class="places">
        {#each d.here as p (p.key)}
          <li>
            <span class="sw {p.key}"></span>
            <span class="what">
              <b>{NAMES[p.key]}</b> <span class="size">{fmt(p.bytes)}</span>
              <span class="mono path" title={p.path}>{p.path}</span>
              {#if p.key === "box" && s.box.status}
                <span class="quiet">{s.box.status.registered ? s.box.status.version.split(" ").slice(1).join(" · ") || "Set up" : "Not set up yet"}</span>
              {:else if p.key === "folder"}
                <span class="quiet">Creations {fmt(s.folder.creations ?? 0)} · Received {fmt(s.folder.received ?? 0)}</span>
              {:else}
                <span class="quiet">{NOTES[p.key]}</span>
              {/if}
            </span>
            <span class="acts">
              {#if p.key === "box"}
                {#if s.box.status?.registered}
                  <button class="btn" onclick={() => move("box")} disabled={!!busy}>Move…</button>
                  <button class="btn" onclick={() => (ask = { what: "reset" })} disabled={!!busy}>Reset</button>
                {:else if s.box.status?.image}
                  <button class="btn" onclick={setUp} disabled={!!busy}>{busy === "setup" ? "Setting up…" : "Set up"}</button>
                {/if}
              {:else if p.key === "folder"}
                <button class="btn" onclick={() => move("folder")} disabled={!!busy}>Move…</button>
                <button class="btn" onclick={() => app.openPlace("folder").catch((e) => (problem = e.message))}>Open</button>
              {/if}
            </span>
            {#if ask && ((ask.what === "reset" && p.key === "box") || ask.what === p.key)}
              <div class="confirm" role="alertdialog" aria-label="Confirm">
                {#if ask.what === "reset"}
                  <p>Reset the box to its clean state? Anything left inside it goes. What OSCAR made is kept.</p>
                {:else}
                  <p>Move the {NAMES[ask.what]} ({fmt(ask.need)}) to <span class="mono">{ask.to}</span>?</p>
                  <p class="quiet">{ask.free ? `${fmt(ask.free)} free there.` : "Free space there is unknown."} OSCAR copies it, checks every file, then removes the old copy.</p>
                  {#if !enough}<p class="bad">Not enough room there.</p>{/if}
                {/if}
                <span class="acts">
                  <button class="btn" onclick={() => (ask = null)}>Cancel</button>
                  <button class="btn primary" onclick={go} disabled={!enough}>{ask.what === "reset" ? "Reset" : "Move"}</button>
                </span>
              </div>
            {/if}
            {#if (busy === p.key || (busy === "reset" && p.key === "box"))}
              <div class="moving" role="status">
                {#if busy === "reset"}
                  <span>Resetting the box…</span><span class="track"><span class="run"></span></span>
                {:else}
                  {@const m = app.moving?.what === p.key && app.moving.done > 0 ? app.moving : null}
                  <span>Moving… {m ? `${fmt(m.done)} of ${fmt(m.total)}` : ""}</span>
                  <span class="track">{#if m && m.total}<span class="fill" style:width={pct(m.done, m.total)}></span>{:else}<span class="run"></span>{/if}</span>
                {/if}
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/each}
  {#if problem}<p class="bad">{problem}</p>{/if}
{/if}

<style>
  .lede { margin-bottom: 18px; }
  .quiet { font-size: 12.5px; color: var(--ink-3); }
  .bad { color: var(--accent); font-size: 13px; }
  .big { margin: 0 0 6px; font-size: 40px; font-weight: 300; letter-spacing: -.02em; line-height: 1; }
  .big small { margin-left: 8px; font-size: 15px; color: var(--ink-3); letter-spacing: 0; }
  /* The three places: the Kit's terracotta, sage and blue, lifted for the dark. */
  .drive { --c-insides: #c47855; --c-box: #59715c; --c-folder: #0e4490; margin-top: 26px; }
  :global(:root[data-theme="dark"]) .drive { --c-insides: #e0997a; --c-box: #8faa92; --c-folder: #a8daf9; }
  .head { display: flex; justify-content: space-between; align-items: baseline; margin-bottom: 8px; font-size: 14px; color: var(--ink-2); }
  .bar { display: flex; height: 30px; border-radius: 8px; overflow: hidden; background: var(--sunk); }
  .mine { display: flex; flex: 0 0 var(--mine); gap: 1px; }
  /* Not .seg: Orbit styles a global .seg. */
  .piece { flex-basis: 0; min-width: 3px; }
  .piece.insides, .sw.insides { background: var(--c-insides); }
  .piece.box, .sw.box { background: var(--c-box); }
  .piece.folder, .sw.folder { background: var(--c-folder); }
  .other { flex-shrink: 1; min-width: 0; background: repeating-linear-gradient(135deg, var(--rule-2) 0 1px, transparent 1px 7px); }
  /* The bracket ties the places below to OSCAR's part of the bar. */
  .tie { display: flex; align-items: flex-start; gap: 8px; }
  .bracket { flex: 0 0 var(--mine); height: 10px; border: 1px solid var(--ink-4); border-top: 0; border-radius: 0 0 3px 3px; }
  .label { margin-top: 2px; font-size: 11.5px; color: var(--ink-3); }
  .places { --mid: min(calc(var(--mine) / 2), 41px); list-style: none; margin: 0; padding: 0 0 0 var(--mid); position: relative; }
  .places::before { content: ""; position: absolute; left: var(--mid); top: 0; bottom: 18px; width: 1px; background: var(--ink-4); }
  li { position: relative; display: grid; grid-template-columns: 10px minmax(0, 1fr) auto; gap: 4px 12px; align-items: start; padding: 14px 0 12px 18px; }
  li::before { content: ""; position: absolute; left: 0; top: 21px; width: 12px; height: 1px; background: var(--ink-4); }
  .sw { width: 10px; height: 10px; margin-top: 5px; border-radius: 3px; }
  .what { display: grid; gap: 2px; min-width: 0; }
  .what b { font-weight: 400; font-size: 15px; }
  .size { font-size: 15px; color: var(--ink-2); }
  .path { font-size: 11.5px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .acts { display: flex; gap: 8px; }
  .btn { height: 30px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--rule-2); font-size: 13px; color: var(--ink); }
  .btn:hover:not(:disabled) { background: var(--hover); }
  .btn.primary { background: var(--ink); color: var(--paper); border-color: transparent; }
  .btn:disabled { opacity: .45; }
  .confirm, .moving { grid-column: 2 / -1; margin-top: 8px; padding: 12px 14px; border-radius: 10px; background: var(--raised); box-shadow: 0 0 0 1px var(--rule-2); font-size: 13.5px; }
  .confirm p { margin: 0 0 6px; }
  .confirm .acts { justify-content: flex-end; margin-top: 8px; }
  .moving { display: grid; gap: 8px; }
  .track { position: relative; height: 4px; border-radius: 2px; background: var(--sunk); overflow: hidden; }
  .fill { position: absolute; inset: 0 auto 0 0; background: var(--accent-fill); transition: width var(--mid) var(--ease); }
  .run { position: absolute; inset: 0 auto 0 0; width: 30%; background: var(--accent-fill); animation: run 1.4s var(--ease) infinite; }
  @keyframes run { from { transform: translateX(-100%); } to { transform: translateX(340%); } }
  @media (prefers-reduced-motion: reduce) { .run { animation: none; width: 100%; opacity: .5; } }
</style>
