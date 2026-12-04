<script lang="ts">
  let { on, label, change, disabled = false }: { on: boolean; label: string; change: (v: boolean) => void; disabled?: boolean } = $props();
</script>

<button class="switch" role="switch" aria-checked={on} aria-label={label} {disabled} onclick={() => change(!on)}><i></i></button>

<style>
  .switch { position: relative; width: 38px; height: 22px; flex: none; border-radius: 11px; background: var(--rule-2); transition: background var(--fast) var(--ease); }
  .switch[aria-checked="true"] { background: var(--sage); }
  .switch:disabled { opacity: .45; cursor: default; }
  i { position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: #fff; box-shadow: 0 1px 2px rgb(0 0 0 / .25); transition: transform var(--mid) var(--arrive, var(--ease)); }
  [aria-checked="true"] i { transform: translateX(16px); }
</style>
