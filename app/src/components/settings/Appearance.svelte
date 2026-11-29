<!-- Appearance: pick a theme from miniatures of OSCAR itself, and choose how replies show data. -->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import type { Theme } from "../../lib/types";
  import Switch from "../Switch.svelte";

  const themes: { id: Theme; label: string }[] = [
    { id: "system", label: "Follow Windows" },
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
  ];
</script>

<h2>Appearance</h2>
<p class="lede">How OSCAR looks.</p>

<div class="group">
  <h3>Theme</h3>
  <div class="themes" role="radiogroup" aria-label="Theme">
    {#each themes as t (t.id)}
      <button role="radio" aria-checked={app.settings?.theme === t.id} onclick={() => app.choose({ theme: t.id })}>
        <span class="mini {t.id}">
          {#each t.id === "system" ? ["light", "dark"] : [t.id] as half}
            <span class="half {half}">
              <i class="rail"></i>
              <i class="orb"></i>
              <i class="owner"></i>
              <i class="l1"></i><i class="l2"></i><i class="l3"></i>
              <i class="box"></i>
            </span>
          {/each}
        </span>
        <span class="label">{t.label}</span>
      </button>
    {/each}
  </div>
</div>

<div class="group">
  <h3>Replies</h3>
  <div class="line">
    <div class="what">
      <b>Interactive views in replies</b>
      <span>Tables you can sort, charts, checklists you can tick and small calculators, when a reply has data. Off shows the data as text.</span>
    </div>
    <Switch on={app.settings?.rich_ui ?? true} label="Interactive views in replies" change={(v) => app.choose({ rich_ui: v })} />
  </div>
</div>

<style>
  .themes { display: grid; grid-template-columns: repeat(3, minmax(0, 200px)); gap: 14px; }
  .themes button { display: grid; gap: 8px; text-align: left; }
  .mini { display: flex; height: 120px; border-radius: 12px; overflow: hidden; border: 1px solid var(--rule-2); transition: box-shadow var(--fast) var(--ease); }
  [aria-checked="true"] .mini { box-shadow: 0 0 0 2px var(--accent-fill); border-color: transparent; animation: pick 420ms var(--spring); }
  @keyframes pick { 40% { transform: scale(.96); } }
  .orb { left: 3px; top: 6px; width: 8px; height: 8px; border-radius: 50% !important; background: radial-gradient(circle at 35% 35%, #fee144, #c47855 70%); }
  /* Hovered, the window types its reply again and the Orb breathes. */
  .themes button:hover .l1, .themes button:hover .l2, .themes button:hover .l3 { animation: type 700ms var(--ease) both; }
  .themes button:hover .l2 { animation-delay: 120ms; }
  .themes button:hover .l3 { animation-delay: 240ms; }
  .themes button:hover .orb { animation: breathe 1.4s var(--ease) infinite; }
  @keyframes type { from { clip-path: inset(0 100% 0 0); } }
  @keyframes breathe { 50% { transform: scale(1.35); box-shadow: 0 0 6px #fee144; } }
  @media (prefers-reduced-motion: reduce) { .mini, .half i { animation: none !important; } }
  .half { position: relative; flex: 1; --p: #fcf8f5; --i: rgb(25 27 29 / .55); --r: rgb(25 27 29 / .1); --b: #fff; background: var(--p); }
  .half.dark { --p: #151617; --i: rgb(236 231 225 / .55); --r: rgb(236 231 225 / .12); --b: #1d1f21; }
  .half i { position: absolute; display: block; border-radius: 3px; }
  .rail { left: 0; top: 0; bottom: 0; width: 14px; border-right: 1px solid var(--r); border-radius: 0 !important; }
  .owner { left: 24px; top: 16px; width: 44%; height: 6px; background: var(--i); box-shadow: -4px 0 0 -1px #c47855; }
  .l1, .l2, .l3 { left: 24px; height: 4px; background: var(--r); }
  .l1 { top: 34px; width: 62%; }
  .l2 { top: 44px; width: 54%; }
  .l3 { top: 54px; width: 40%; }
  .box { left: 24px; right: 12px; bottom: 12px; height: 20px; background: var(--b); border: 1px solid var(--r); border-radius: 5px !important; }
  .label { font-size: 14px; color: var(--ink-2); }
  [aria-checked="true"] .label { color: var(--ink); }
  @media (max-width: 640px) { .themes { grid-template-columns: repeat(2, 1fr); } }
</style>
