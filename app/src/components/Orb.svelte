<!--
  The canonical OSCAR Orb (assets/brand/oscar-orb.svg). Only the face moves, and only to
  show a real state; while thinking it goes round the orb. Under reduced motion every state
  holds still.
-->
<script lang="ts">
  import type { OrbState } from "../lib/state.svelte";
  let { state = "idle", size = 32, label }: { state?: OrbState; size?: number; label?: string } = $props();
  const id = Math.random().toString(36).slice(2, 8);
</script>

<svg class="orb {state}" viewBox="0 0 582 582" width={size} height={size} role={label ? "img" : undefined} aria-label={label} aria-hidden={label ? undefined : "true"}>
  <defs>
    <radialGradient id="s{id}" cx="36%" cy="17%" r="84%"><stop offset="0" stop-color="#4A93C9" /><stop offset=".42" stop-color="#3786C5" /><stop offset="1" stop-color="#3282C1" /></radialGradient>
    <linearGradient id="e{id}" x1="0" y1="0" x2=".88" y2="1"><stop offset="0" stop-color="#EEB035" /><stop offset=".55" stop-color="#E9AC2D" /><stop offset="1" stop-color="#DFAE42" /></linearGradient>
    <radialGradient id="f{id}" cx="42%" cy="32%" r="76%"><stop offset="0" stop-color="#FACA43" /><stop offset=".7" stop-color="#F9C840" /><stop offset="1" stop-color="#F8C441" /></radialGradient>
    <filter id="d{id}" x="-35%" y="-35%" width="180%" height="190%"><feDropShadow dx="-7" dy="15" stdDeviation="7" flood-color="#17669F" flood-opacity=".58" /></filter>
  </defs>
  <circle cx="288" cy="292" r="264" fill="url(#s{id})" />
  <!-- Thinking: the sun goes round the orb, staying upright, and its face changes on the way. -->
  <g class="orbit">
    <g class="upright">
      <g class="face" filter="url(#d{id})">
        <circle cx="374" cy="289" r="187" fill="url(#e{id})" />
        <circle cx="381" cy="289" r="177" fill="url(#f{id})" />
        <g class="eyes wink">
          <circle class="eye" cx="299" cy="275" r="42" fill="#E74A49" />
          <path d="M426 276 C444 261, 465 258, 485 272" fill="none" stroke="#E74A49" stroke-width="21" stroke-linecap="round" />
        </g>
        <g class="eyes up" fill="#E74A49">
          <circle class="eye" cx="312" cy="250" r="36" />
          <circle class="eye" cx="456" cy="250" r="36" />
        </g>
        <g class="eyes squint" fill="none" stroke="#E74A49" stroke-width="21" stroke-linecap="round">
          <path d="M268 284 Q299 254 330 284" />
          <path d="M424 284 Q455 254 486 284" />
        </g>
      </g>
    </g>
  </g>
</svg>

<style>
  .orb { display: block; flex: none; overflow: visible; }
  .face { transform-box: view-box; transform-origin: 66% 50%; transition: transform 320ms var(--ease); }
  .eye { transform-box: fill-box; transform-origin: center; }
  .eyes.up, .eyes.squint { opacity: 0; }
  .orbit { transform-box: view-box; transform-origin: 288px 292px; }
  .upright { transform-box: view-box; transform-origin: 374px 289px; }
  /* Idle: an occasional blink, nothing else. */
  .idle .eye { animation: blink 7s var(--ease) infinite 2s; }
  /* Listening: turns towards what the owner is writing. */
  .listening .face { transform: translate(10px, 14px); }
  /* Thinking: the sun takes a slow lap round the orb, pausing to look, and its face changes
     as it goes: a wink, eyes up to remember, a squint to work it out. */
  .thinking .orbit { animation: lap 5.4s cubic-bezier(.45, 0, .25, 1) infinite; }
  .thinking .upright { animation: stay 5.4s cubic-bezier(.45, 0, .25, 1) infinite; }
  .thinking .wink { animation: face-a 16.2s steps(1) infinite; }
  .thinking .up { animation: face-b 16.2s steps(1) infinite; }
  .thinking .squint { animation: face-c 16.2s steps(1) infinite; }
  .thinking .eye { animation: blink 2.7s var(--ease) infinite; }
  /* Using a tool: looks down at its work, with a small working nod. */
  .tool .face { animation: work 1.1s var(--ease) infinite; }
  /* Writing: reads along the line it is writing. */
  .writing .face { animation: read 1.6s ease-in-out infinite; }
  /* Waiting out a limit: settles low and patient. */
  .waiting .face { transform: translate(-6px, 20px); }
  .waiting .eye { animation: blink 3.5s var(--ease) infinite; }
  /* Error: one small shake, then rests off-centre. */
  .error .face { animation: shake 420ms var(--ease) 1; transform: translate(-14px, 6px); }
  @keyframes blink { 0%, 94%, 100% { transform: scaleY(1); } 97% { transform: scaleY(.12); } }
  @keyframes lap { 0%, 14% { transform: rotate(0deg); } 46%, 58% { transform: rotate(-180deg); } 90%, 100% { transform: rotate(-360deg); } }
  @keyframes stay { 0%, 14% { transform: rotate(0deg); } 46%, 58% { transform: rotate(180deg); } 90%, 100% { transform: rotate(360deg); } }
  @keyframes face-a { 0% { opacity: 1; } 33.3%, 100% { opacity: 0; } }
  @keyframes face-b { 0% { opacity: 0; } 33.3% { opacity: 1; } 66.6%, 100% { opacity: 0; } }
  @keyframes face-c { 0%, 33.3% { opacity: 0; } 66.6%, 100% { opacity: 1; } }
  @keyframes work { 0%, 100% { transform: translate(-8px, 16px); } 50% { transform: translate(-8px, 22px); } }
  @keyframes read { 0%, 100% { transform: translate(-6px, 4px); } 50% { transform: translate(14px, 4px); } }
  @keyframes shake { 0%, 100% { transform: translate(-14px, 6px); } 25% { transform: translate(-2px, 6px); } 50% { transform: translate(-24px, 6px); } 75% { transform: translate(-8px, 6px); } }
  @media (prefers-reduced-motion: reduce) {
    .face, .eye, .orbit, .upright, .eyes { animation: none !important; transition: none; }
  }
</style>
