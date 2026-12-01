<!--
  A connector's mark: its brand from Simple Icons (CC0-1.0) in the current ink (`tint` uses the
  brand colour), a plain glyph for the built-ins, else a clean monogram tile. Never a blank glyph.
-->
<script lang="ts" module>
  import { siGoogle, siGmail, siGoogledrive, siGooglecalendar, siGoogletasks, siGithub, siNotion, siObsidian, siHuggingface, siArxiv, siFigma, siLinear, siUpstash } from "simple-icons";
  const marks: Record<string, { path: string; hex: string }> = {
    google: siGoogle, gmail: siGmail, drive: siGoogledrive, calendar: siGooglecalendar, tasks: siGoogletasks,
    github: siGithub, notion: siNotion, obsidian: siObsidian, huggingface: siHuggingface, arxiv: siArxiv,
    figma: siFigma, linear: siLinear,
    // Context7 is Upstash's; its own mark is not in Simple Icons.
    context7: siUpstash,
  };
  const glyphs: Record<string, "people" | "folder" | "globe"> = { contacts: "people", filesystem: "folder", files: "folder", fetch: "globe" };
</script>

<script lang="ts">
  import Icon from "../Icon.svelte";
  let { name, label = "", size = 18, tint = false }: { name: string; label?: string; size?: number; tint?: boolean } = $props();
  const m = $derived(marks[name]);
  // Black or near-black marks would vanish in the dark theme: they keep the ink.
  const color = $derived(tint && m && !["000000", "181717"].includes(m.hex) ? `#${m.hex}` : "currentColor");
  const letter = $derived(((label || name).replace(/[^\p{L}\p{N}]/gu, "")[0] ?? "·").toUpperCase());
</script>

{#if m}
  <svg class="mark" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" style:color={color}><path d={m.path} fill="currentColor" /></svg>
{:else if glyphs[name]}
  <Icon name={glyphs[name]} {size} />
{:else}
  <span class="mono-tile" style:width="{size}px" style:height="{size}px" style:font-size="{Math.round(size * 0.62)}px" aria-hidden="true">{letter}</span>
{/if}

<style>
  .mark { flex: none; display: block; }
  .mono-tile { flex: none; display: grid; place-items: center; border-radius: 28%; border: 1.4px solid currentColor; line-height: 1; font-weight: 400; }
</style>
