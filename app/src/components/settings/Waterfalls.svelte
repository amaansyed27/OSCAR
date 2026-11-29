<!--
  Waterfalls: what answers now and how hard waterfalls think, then every waterfall on the left
  (OSCAR's three, then the owner's own) with the chosen one open beside it. The model picker's
  "New waterfall" and pencil land here through app.waterfallFocus.
-->
<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { AUTO, isWaterfall, shortName } from "../../lib/models";
  import Icon from "../Icon.svelte";
  import WaterfallEditor from "./WaterfallEditor.svelte";

  const profiles = $derived(app.settings?.waterfall_profiles ?? []);
  const selected = $derived(app.settings?.model ?? "auto:free");
  const current = (sel: string) => (sel.startsWith("waterfall:") ? sel.slice(10) : sel.startsWith("auto:") ? sel : "auto:free");
  /** "auto:*" is one of OSCAR's, "" is a new one, anything else is the owner's waterfall id. */
  let focus = $state<string>(app.waterfallFocus ?? current(app.settings?.model ?? ""));
  $effect(() => {
    if (app.waterfallFocus !== null) (focus = app.waterfallFocus), (app.waterfallFocus = null);
  });
  const builtIn = $derived(AUTO.find((a) => a.id === focus));
  const name = $derived(shortName(selected, app.models, profiles));
  const thinking = [
    { id: "off", label: "Off" },
    { id: "auto", label: "Auto" },
    { id: "deep", label: "Deep" },
  ] as const;
</script>

<h2>Waterfalls</h2>
<p class="lede">A waterfall tries models in order. When one fails or runs out, the next answers.</p>

<div class="hero">
  <div class="say">
    <small>Answering now</small>
    {#key name}<b class="now"><i class="drop" aria-hidden="true"></i>{name}</b>{/key}
    {isWaterfall(selected) ? "A waterfall" : "A hand-picked model, answering alone"}
  </div>
  <div class="think">
    <small>Thinking</small>
    <div class="seg" role="group" aria-label="How hard waterfalls think">
      {#each thinking as t}<button aria-pressed={app.settings?.waterfall_thinking === t.id} onclick={() => app.choose({ waterfall_thinking: t.id })}>{t.label}</button>{/each}
    </div>
  </div>
</div>

<div class="split">
  <nav class="list" aria-label="Waterfalls">
    <h3>OSCAR's</h3>
    {#each AUTO as a (a.id)}
      <button class="w" aria-current={focus === a.id ? "true" : undefined} onclick={() => (focus = a.id)}>
        <span>{a.name}</span>{#if selected === a.id}<i class="live" title="Answering now"></i>{/if}
      </button>
    {/each}
    <h3>Yours <span>{profiles.length} of 12</span></h3>
    {#each profiles as p (p.id)}
      <button class="w" aria-current={focus === p.id ? "true" : undefined} onclick={() => (focus = p.id)}>
        <span>{p.name}</span><small>{p.models.filter((m) => m.enabled).length}</small>{#if selected === `waterfall:${p.id}`}<i class="live" title="Answering now"></i>{/if}
      </button>
    {/each}
    {#if profiles.length < 12}
      <button class="w new" aria-current={focus === "" ? "true" : undefined} onclick={() => (focus = "")}><Icon name="plus" size={14} />New waterfall</button>
    {/if}
  </nav>

  <section class="open">
    {#if builtIn}
      <div class="built">
        <div class="name-row">
          <span class="title">{builtIn.name}</span>
          {#if selected === builtIn.id}<span class="using"><i class="live"></i>Answering now</span>
          {:else}<button class="btn" onclick={() => app.choose({ model: builtIn.id })}>Use this</button>{/if}
        </div>
        <p>{builtIn.hint}</p>
        <p class="quiet">OSCAR picks its models for each message from the ones that answered the live check. To set the order yourself, make your own.</p>
        <button class="btn" onclick={() => (focus = "")}><Icon name="plus" size={14} />New waterfall</button>
      </div>
    {:else}
      {#key focus}
        <WaterfallEditor
          id={profiles.some((p) => p.id === focus) ? focus : null}
          saved={(id) => (focus = id)}
          removed={() => (focus = current(app.settings?.model ?? ""))}
        />
      {/key}
    {/if}
  </section>
</div>

<style>
  .hero small, .think small { display: block; font-size: 12px; color: var(--ink-3); margin-bottom: 2px; }
  .now { position: relative; display: inline-block; font-size: 24px !important; font-weight: 300 !important; animation: land 520ms var(--spring) 260ms both; }
  /* A drop falls onto the name; it lands, ripples, and the name settles in. */
  .drop { position: absolute; left: -18px; top: 50%; width: 8px; height: 8px; margin-top: -4px; border-radius: 50% 50% 50% 0; background: var(--blue); opacity: 0; animation: fall 520ms cubic-bezier(.5, 0, .9, .5) both; }
  .drop::after { content: ""; position: absolute; inset: -2px; border-radius: 50%; border: 1.5px solid var(--blue); opacity: 0; animation: ripple 700ms var(--ease) 480ms; }
  @keyframes fall { 0% { opacity: 0; transform: translateY(-46px) rotate(-45deg); } 20% { opacity: 1; } 85% { opacity: 1; transform: translateY(0) rotate(-45deg); } 100% { opacity: 0; transform: translateY(2px) rotate(-45deg) scale(1.6, .4); } }
  @keyframes ripple { from { opacity: .9; transform: scale(.6); } to { opacity: 0; transform: scale(5); } }
  @keyframes land { from { opacity: 0; transform: translateY(-10px); } }
  @media (prefers-reduced-motion: reduce) { .now, .drop, .drop::after { animation: none; } .drop { display: none; } }
  .think { display: grid; gap: 4px; }
  .split { display: grid; grid-template-columns: 240px minmax(0, 1fr); gap: 32px; max-width: 980px; }
  .list { display: flex; flex-direction: column; gap: 2px; }
  .list h3 { display: flex; justify-content: space-between; margin: 14px 10px 6px; font-weight: 400; font-size: 12px; color: var(--ink-3); }
  .list h3:first-child { margin-top: 0; }
  .list h3 span { font-family: "DM Mono", monospace; font-size: 11.5px; }
  .w { display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 10px; border-radius: 9px; text-align: left; font-size: 14px; color: var(--ink-2); }
  .w span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .w small { font-size: 11.5px; color: var(--ink-3); font-family: "DM Mono", monospace; }
  .w:hover { background: var(--hover); color: var(--ink); }
  .w[aria-current="true"] { background: var(--sunk); color: var(--ink); }
  .live { position: relative; display: inline-block; width: 7px; height: 7px; border-radius: 50%; background: var(--sage); flex: none; }
  .live::after { content: ""; position: absolute; inset: 0; border-radius: 50%; border: 1px solid var(--sage); animation: ring 900ms var(--ease) both; }
  @keyframes ring { from { transform: scale(1); opacity: 1; } to { transform: scale(3.2); opacity: 0; } }
  .using { display: inline-flex; align-items: center; gap: 7px; }
  @media (prefers-reduced-motion: reduce) { .live::after { animation: none; opacity: 0; } }
  .new { color: var(--accent); }
  .open { min-width: 0; }
  .built { display: grid; gap: 12px; justify-items: start; }
  .built p { margin: 0; max-width: 560px; color: var(--ink-2); }
  .built .quiet { color: var(--ink-3); font-size: 13.5px; }
  .name-row { display: flex; align-items: center; gap: 12px; width: 100%; padding-bottom: 8px; border-bottom: 1px solid var(--rule); }
  .title { flex: 1; font-size: 20px; font-weight: 300; padding-top: 4px; }
  .using { font-size: 12.5px; color: var(--sage); }
  @media (max-width: 860px) { .split { grid-template-columns: 1fr; } }
</style>
