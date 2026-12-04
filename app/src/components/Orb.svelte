<!--
  The canonical OSCAR Orb (assets/brand/oscar-orb.svg geometry and colours) with a face for
  every real state. With no `face`, it shows OSCAR's face right now, shared by every Orb in the
  window (and the floating Orb), so they move together. A fixed `face` gets its own motion.
  Under reduced motion every face is still.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { attach, kick, OrbMotion, shared, type Face } from "../lib/orb";

  let { face, size = 32, label, follow = true }: { face?: Face; size?: number; label?: string; follow?: boolean } = $props();
  const id = Math.random().toString(36).slice(2, 8);
  let svg: SVGSVGElement;
  // A fixed face moves on its own; the default follows OSCAR. Decided once, at mount.
  const motion = (() => (face ? new OrbMotion() : shared))();
  $effect(() => {
    if (face) (motion.set(face), kick());
  });
  onMount(() => attach(svg, motion, follow && size >= 24));
</script>

<svg bind:this={svg} class="orb" viewBox="-20 -20 622 622" width={size} height={size} role={label ? "img" : undefined} aria-label={label} aria-hidden={label ? undefined : "true"}>
  <defs>
    <radialGradient id="s{id}" cx="36%" cy="17%" r="84%"><stop offset="0" stop-color="#4A93C9" /><stop offset=".42" stop-color="#3786C5" /><stop offset="1" stop-color="#3282C1" /></radialGradient>
    <linearGradient id="e{id}" x1="0" y1="0" x2=".88" y2="1"><stop offset="0" stop-color="#EEB035" /><stop offset=".55" stop-color="#E9AC2D" /><stop offset="1" stop-color="#DFAE42" /></linearGradient>
    <radialGradient id="f{id}" cx="42%" cy="32%" r="76%"><stop offset="0" stop-color="#FACA43" /><stop offset=".7" stop-color="#F9C840" /><stop offset="1" stop-color="#F8C441" /></radialGradient>
    <radialGradient id="g{id}"><stop offset=".55" stop-color="#FFD12B" stop-opacity=".9" /><stop offset="1" stop-color="#FFD12B" stop-opacity="0" /></radialGradient>
    <filter id="d{id}" x="-35%" y="-35%" width="180%" height="190%"><feDropShadow dx="-7" dy="15" stdDeviation="7" flood-color="#17669F" flood-opacity=".58" /></filter>
    <clipPath id="c{id}"><circle class="clip" cx="288" cy="292" r="320" /></clipPath>
  </defs>
  <circle class="halo" cx="288" cy="292" r="330" fill="url(#g{id})" opacity="0" />
  <circle cx="288" cy="292" r="264" fill="url(#s{id})" />
  <g clip-path="url(#c{id})">
    <g class="sun" filter="url(#d{id})" transform="translate(374 289)">
      <circle cx="0" cy="0" r="187" fill="url(#e{id})" />
      <circle cx="7" cy="0" r="177" fill="url(#f{id})" />
      <g fill="#E74A49" stroke="#E74A49" stroke-linecap="round">
        <ellipse class="le" cx="-75" cy="-14" rx="42" ry="42" />
        <path class="la" fill="none" stroke-width="21" opacity="0" />
        <ellipse class="re" cx="82" cy="-17" rx="36" ry=".01" opacity="0" />
        <path class="ra" fill="none" stroke-width="21" d="M47 -12 Q82 -51 117 -12" />
      </g>
    </g>
  </g>
</svg>

<style>
  .orb { display: block; flex: none; overflow: visible; }
</style>
