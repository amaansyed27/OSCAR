<!--
  Direction B, "Orb home": not a list. The Orb is home (the main chat), and each project is a
  moon on a ring around it. Under the Orb, the name and reading of where you are (or of the
  moon you point at). The other places sit below as a few quiet rows, grouped by space alone.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import Icon from "../Icon.svelte";
  import Orb from "../Orb.svelte";
  import Meter from "./Meter.svelte";
  import { groups, go, here, homeReading } from "./readings";

  const W = 256, CX = 128, CY = 104, R = 78;
  // Moons fill the ring from the upper left, clockwise, leaving the bottom for the words.
  const angles = [-140, -40, -90, 180, 0, -165, -15, -115, -65];
  const moons = $derived(
    [...app.projects.map((p) => ({ ...p, add: false })), { id: -1, name: "New project", chats: 0, color: "", add: true }].slice(0, angles.length).map((p, i) => {
      const a = ((angles[i] ?? 0) * Math.PI) / 180;
      return { ...p, x: CX + R * Math.cos(a), y: CY + R * Math.sin(a) };
    }),
  );
  // Two letters, so "Thesis" and "Trip to Goa" never look alike: word initials, else the first two.
  const initials = (n: string) => { const w = n.split(/\s+/).filter((x) => !/^(to|of|the|and|a)$/i.test(x)); return w.length > 1 ? (w[0]![0]! + w[1]![0]!).toUpperCase() : n[0]!.toUpperCase() + n.slice(1, 2).toLowerCase(); };
  let pointed = $state<number | null>(null);
  const focus = $derived(pointed ?? (app.page === "conversation" ? app.project : null));
  const focused = $derived(app.projects.find((p) => p.id === focus));
</script>

<div class="slot">
  <nav class="rail b" aria-label="Main">
    <div class="sky" style:width="{W}px">
      <svg class="ring" width={W} height="196" aria-hidden="true"><circle cx={CX} cy={CY} r={R} /></svg>
      <button class="home" class:here={here("conversation", null)} style:left="{CX - 40}px" style:top="{CY - 40}px" onclick={() => go("conversation")} aria-label="OSCAR, the main chat">
        <Orb state={app.orb} size={80} />
      </button>
      {#each moons as m (m.id)}
        {#if m.add}
          <button class="moon add" style:left="{m.x - 14}px" style:top="{m.y - 14}px" title="New project" aria-label="New project"><Icon name="plus" size={14} /></button>
        {:else}
          <button
            class="moon"
            class:here={here("conversation", m.id)}
            style:left="{m.x - 14}px"
            style:top="{m.y - 14}px"
            style:--c={m.color}
            onclick={() => go("conversation", m.id)}
            onpointerenter={() => (pointed = m.id)}
            onpointerleave={() => (pointed = null)}
            onfocus={() => (pointed = m.id)}
            onblur={() => (pointed = null)}
            aria-label="{m.name}, {m.chats} chats">{initials(m.name)}</button>
        {/if}
      {/each}
    </div>
    <div class="where" aria-live="polite">
      {#if focused}
        <b class="name">{focused.name}</b>
        <span>{focused.chats} chats · a focus, same memory</span>
      {:else}
        <b class="wordmark">OSCAR</b>
        <span>{homeReading()}</span>
      {/if}
    </div>
    <div class="places">
      {#each groups as g (g.name)}
        <div class="group" aria-label={g.name} role="group">
          {#each g.places as p (p.label)}
            {#if p.page}
              {@const page = p.page}
              <button class="item" aria-current={here(page) ? "page" : undefined} onclick={() => go(page)}>
                <Icon name={p.icon} />
                <span class="label">{p.label}</span>
                <span class="reading">{p.reading()}</span>
              </button>
            {:else}
              <span class="item later" title={p.later}>
                <Icon name={p.icon} />
                <span class="label">{p.label}</span>
                <span class="reading">{p.reading()}</span>
              </span>
            {/if}
          {/each}
        </div>
      {/each}
    </div>
    <span class="spacer"></span>
    <div class="foot">
      <Meter left={268} />
      <button class="item gear" aria-current={app.page === "settings" ? "page" : undefined} onclick={() => (app.page = "settings")} title="Settings" aria-label="Settings">
        <Icon name="settings" />
      </button>
    </div>
  </nav>
</div>

<style>
  .slot { position: relative; z-index: 20; width: 256px; flex: none; height: 100vh; }
  .rail { position: absolute; inset: 0; display: flex; flex-direction: column; padding: 8px 0 12px; border-right: 1px solid var(--rule); background: var(--paper); overflow: hidden; }
  .sky { position: relative; height: 196px; flex: none; }
  .ring { position: absolute; inset: 0; }
  .ring circle { fill: none; stroke: var(--rule-2); stroke-width: 1; stroke-dasharray: 2 5; }
  .home { position: absolute; width: 80px; height: 80px; border-radius: 50%; transition: transform var(--mid) var(--ease); }
  .home:hover { transform: scale(1.04); }
  .home.here::after { content: ""; position: absolute; inset: -7px; border-radius: 50%; border: 1.5px solid var(--accent-fill); opacity: .55; }
  .moon {
    position: absolute; width: 28px; height: 28px; border-radius: 50%; display: grid; place-items: center;
    background: color-mix(in srgb, var(--c) 22%, var(--raised)); color: var(--ink); font: 400 11px/1 "Neuhade"; letter-spacing: .02em;
    box-shadow: inset 0 0 0 1.5px var(--c), var(--shadow); transition: transform var(--mid) var(--ease), box-shadow var(--mid) var(--ease);
  }
  .moon:hover, .moon:focus-visible { transform: scale(1.18); }
  .moon.here { background: var(--c); color: var(--paper); }
  .moon.add { background: var(--paper); color: var(--ink-3); box-shadow: inset 0 0 0 1px var(--rule-2); border: 0; }
  .moon.add:hover { color: var(--ink); }
  .where { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 0 16px 14px; text-align: center; min-height: 54px; }
  .where b { font-weight: 400; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .wordmark { font-family: "Azonix"; letter-spacing: .18em; font-size: 14px; }
  .name { font-size: 16px; }
  .where span { font-size: 12.5px; color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%; }
  .places { display: flex; flex-direction: column; gap: 10px; padding: 10px 10px 0; border-top: 1px solid var(--rule); }
  .group { display: flex; flex-direction: column; gap: 1px; }
  .spacer { flex: 1; }
  .foot { display: grid; grid-template-columns: 1fr auto; gap: 4px; padding: 0 10px; }
  .gear { grid-template-columns: 20px; width: 40px; padding: 0 10px; }
  @media (prefers-reduced-motion: reduce) { .home, .moon { transition: none; } .home:hover, .moon:hover { transform: none; } }
</style>
