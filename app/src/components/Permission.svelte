<!--
  How freely OSCAR may act, chosen where the owner writes. Full access asks for nothing and
  lasts until OSCAR restarts. Automations keep their own grants either way.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import type { PermissionMode } from "../lib/types";
  import Icon, { type IconName } from "./Icon.svelte";
  const modes: { id: PermissionMode; icon: IconName; label: string; hint: string }[] = [
    { id: "ask", icon: "eye", label: "Ask every time", hint: "Reads and look-ups run. Anything that changes something asks first." },
    { id: "secure", icon: "hand", label: "Ask for changes", hint: "Changes ask, unless you allowed one for this conversation. Deletes always ask." },
    { id: "full", icon: "alert", label: "Full access", hint: "Everything runs without asking, until OSCAR restarts. Still logged in Activity." },
  ];
  const now = $derived(modes.find((m) => m.id === (app.settings?.permission_mode ?? "secure"))!);
  let open = $state(false);
  let chip = $state<HTMLButtonElement>();
  let box = $state<HTMLDivElement>();
  $effect(() => {
    if (!open) return;
    queueMicrotask(() => box?.querySelector<HTMLButtonElement>("[aria-checked='true']")?.focus());
    const outside = (e: PointerEvent) => !box?.contains(e.target as Node) && !chip?.contains(e.target as Node) && (open = false);
    window.addEventListener("pointerdown", outside);
    return () => window.removeEventListener("pointerdown", outside);
  });
  function keys(e: KeyboardEvent) {
    const items = [...(box?.querySelectorAll<HTMLButtonElement>("button") ?? [])];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") {
      e.preventDefault();
      open = false;
      chip?.focus();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      items[(at + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length]?.focus();
    }
  }
  function choose(id: PermissionMode) {
    open = false;
    void app.choose({ permission_mode: id });
    chip?.focus();
  }
</script>

<div class="perm">
  <button class="chip" class:full={now.id === "full"} bind:this={chip} aria-haspopup="dialog" aria-expanded={open} onclick={() => (open = !open)} title="How freely OSCAR may act">
    <Icon name={now.icon} size={15} /><span class="lbl">{now.label}</span><Icon name="down" size={13} />
  </button>
  {#if open}
    <!-- svelte-ignore a11y_interactive_supports_focus -->
    <div class="pop" role="radiogroup" aria-label="How freely OSCAR may act" bind:this={box} onkeydown={keys}>
      <p class="q">How freely may OSCAR act?</p>
      {#each modes as m (m.id)}
        <button role="radio" aria-checked={m.id === now.id} class:full={m.id === "full"} onclick={() => choose(m.id)}>
          <Icon name={m.icon} size={16} />
          <span class="text"><b>{m.label}</b><span>{m.hint}</span></span>
          <span class="tick">{#if m.id === now.id}<Icon name="check" size={15} />{/if}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .perm { position: relative; }
  .chip { display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 9px; border-radius: 8px; color: var(--ink-2); font-size: 13px; white-space: nowrap; }
  .chip:hover, .chip[aria-expanded="true"] { background: var(--sunk); color: var(--ink); }
  .chip.full { color: var(--accent); background: var(--accent-soft); }
  .pop { position: absolute; bottom: 40px; left: 0; z-index: 30; width: 330px; padding: 6px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); animation: up var(--fast) var(--ease); }
  .q { margin: 4px 8px 6px; font-size: 12px; color: var(--ink-3); }
  .pop button { display: grid; grid-template-columns: 18px 1fr 16px; gap: 10px; align-items: start; width: 100%; padding: 8px; border-radius: 8px; text-align: left; color: var(--ink-2); }
  .pop button:hover, .pop button:focus-visible { background: var(--hover); }
  .pop button :global(.icon) { margin-top: 2px; } /* centred on the 20px title line */
  .text { display: grid; gap: 1px; }
  b { font-weight: 400; color: var(--ink); font-size: 13.5px; line-height: 20px; }
  .text span { font-size: 12px; line-height: 1.4; color: var(--ink-3); }
  .pop button.full, .pop button.full b { color: var(--accent); }
  .tick { display: grid; place-items: center; height: 20px; color: var(--sage); }
  @keyframes up { from { opacity: 0; transform: translateY(4px); } }
  @container (max-width: 700px) { .lbl { display: none; } }
</style>
