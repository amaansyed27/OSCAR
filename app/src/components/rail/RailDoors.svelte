<!--
  Direction C, "Four doors": a slim strip of the four groups (Talk, Things, Help, Reach), each
  door reading its group's liveliest number. The open door's places stand in a column beside
  it, at full height. Projects get room to grow in Talk's column without crowding the rest.
-->
<script lang="ts">
  import { app, utc } from "../../lib/state.svelte";
  import Icon, { type IconName } from "../Icon.svelte";
  import Orb from "../Orb.svelte";
  import Meter from "./Meter.svelte";
  import { groups, go, here, homeReading } from "./readings";

  // When the owner last talked: the time today, else the day.
  function lastTalk() {
    const last = app.rows.findLast((r) => r.role === "user");
    if (!last) return "home";
    const d = utc(last.created);
    return d.toDateString() === new Date().toDateString() ? d.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" }) : d.toLocaleDateString(undefined, { day: "numeric", month: "short" });
  }
  type Door = "Talk" | "Things" | "Help" | "Reach";
  const doors: { name: Door; icon: IconName; reading: () => string }[] = [
    { name: "Talk", icon: "chat", reading: () => (app.busy ? "now" : lastTalk()) },
    { name: "Things", icon: "made", reading: () => app.madeReading || (app.status?.memories ? `${app.status.memories}` : "—") },
    { name: "Help", icon: "clock", reading: () => app.automationsReading || "—" },
    { name: "Reach", icon: "orbit", reading: () => (app.tools.ready ? `${app.tools.ready}` : "—") },
  ];
  const doorOf = (page: string): Door => (page === "made" || page === "memories" ? "Things" : page === "automations" ? "Help" : page === "orbit" ? "Reach" : "Talk");
  let door = $state<Door | null>(doorOf(app.page));
  const places = $derived(groups.find((g) => g.name === door)?.places ?? []);
</script>

<div class="slot" class:open={door}>
  <nav class="rail c" aria-label="Main">
    <div class="strip">
      <button class="orb" onclick={() => ((door = "Talk"), go("conversation"))} aria-label="OSCAR, {app.narration}" title="OSCAR">
        <Orb state={app.orb} size={34} />
      </button>
      {#each doors as d (d.name)}
        <button class="door" class:on={door === d.name} aria-expanded={door === d.name} onclick={() => (door = door === d.name ? null : d.name)}>
          <Icon name={d.icon} />
          <span class="name">{d.name}</span>
          <span class="num">{d.reading()}</span>
        </button>
      {/each}
      <span class="spacer"></span>
      <Meter left={door ? 300 : 76} label={false} compact />
      <button class="door gear" class:on={app.page === "settings"} onclick={() => (app.page = "settings")} title="Settings" aria-label="Settings"><Icon name="settings" /></button>
    </div>
    {#if door}
      <div class="column">
        <h2>{door}</h2>
        {#if door === "Talk"}
          <button class="item home" aria-current={here("conversation", null) ? "page" : undefined} onclick={() => go("conversation")}>
            <Icon name="chat" />
            <span class="label">OSCAR</span>
            <span class="reading">{homeReading()}</span>
          </button>
          {#if app.projects.length}<h6>Projects</h6>{/if}
          {#each app.projects as p (p.id)}
            <button class="item" aria-current={here("conversation", p.id) ? "page" : undefined} onclick={() => go("conversation", p.id)}>
              <i class="dot" style:background={p.color}></i>
              <span class="label">{p.name}</span>
              <span class="reading">{p.chats}</span>
            </button>
          {/each}
          <button class="item new"><Icon name="plus" size={16} /><span class="label">New project</span></button>
        {:else}
          {#each places as p (p.label)}
            {#if p.page}
              {@const page = p.page}
              <button class="item" aria-current={here(page) ? "page" : undefined} onclick={() => go(page)}>
                <Icon name={p.icon} />
                <span class="label">{p.label}</span>
                <span class="reading">{p.reading()}</span>
              </button>
            {:else}
              <span class="item later" title={p.later}><Icon name={p.icon} /><span class="label">{p.label}</span><span class="reading">{p.reading()}</span></span>
            {/if}
          {/each}
        {/if}
      </div>
    {/if}
  </nav>
</div>

<style>
  .slot { position: relative; z-index: 20; width: 68px; flex: none; height: 100vh; transition: width var(--mid) var(--ease); }
  .slot.open { width: 292px; }
  .rail { position: absolute; inset: 0; display: flex; border-right: 1px solid var(--rule); background: var(--paper); overflow: hidden; }
  .strip { width: 68px; flex: none; display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 12px 0; }
  .open .strip { background: var(--sunk); border-right: 1px solid var(--rule); }
  .orb { width: 44px; height: 44px; display: grid; place-items: center; border-radius: 12px; margin-bottom: 10px; }
  .door { width: 56px; display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 8px 0 6px; border-radius: 12px; color: var(--ink-3); }
  .door:hover { color: var(--ink); background: var(--hover); }
  .door.on { color: var(--ink); background: var(--paper); box-shadow: var(--shadow); }
  .name { font-size: 11px; line-height: 1.2; }
  .num { font: 10px/1.2 "DM Mono", monospace; color: var(--ink-3); max-width: 52px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .door.on .num { color: var(--accent); }
  .gear { padding: 10px 0; }
  .strip :global(.meter) { width: 56px; border-radius: 12px; }
  .spacer { flex: 1; }
  .column { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; padding: 14px 10px; animation: in var(--mid) var(--ease); }
  @keyframes in { from { opacity: 0; transform: translateX(-6px); } }
  h2 { margin: 6px 10px 12px; font: 300 24px/1.1 "Neuhade"; letter-spacing: -.01em; }
  h6 { margin: 12px 10px 3px; font: 400 11px/14px "Neuhade"; letter-spacing: .06em; color: var(--ink-4); }
  .dot { justify-self: center; width: 9px; height: 9px; border-radius: 50%; }
  .new { color: var(--ink-3); }
  .new :global(.icon) { justify-self: center; }
  .column .item { grid-template-columns: 20px auto 1fr; }
  @media (prefers-reduced-motion: reduce) { .column { animation: none; } }
</style>
