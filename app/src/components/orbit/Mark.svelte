<!--
  A connector's brand mark from Simple Icons (CC0-1.0), drawn in the current ink so the list
  stays calm; `tint` uses the brand's own colour. Without a mark, a quiet ring: never a letter.
-->
<script lang="ts" module>
  import { siGoogle, siGmail, siGoogledrive, siGooglecalendar, siGoogletasks, siGithub, siNotion, siObsidian, siHuggingface, siArxiv, siFigma, siLinear } from "simple-icons";
  const marks: Record<string, { path: string; hex: string }> = {
    google: siGoogle, gmail: siGmail, drive: siGoogledrive, googledrive: siGoogledrive, calendar: siGooglecalendar, googlecalendar: siGooglecalendar,
    tasks: siGoogletasks, googletasks: siGoogletasks, github: siGithub, notion: siNotion, obsidian: siObsidian, huggingface: siHuggingface,
    arxiv: siArxiv, figma: siFigma, linear: siLinear,
  };
  export const hasMark = (name: string) => name in marks;
</script>

<script lang="ts">
  import Icon from "../Icon.svelte";
  let { name, size = 18, tint = false }: { name: string; size?: number; tint?: boolean } = $props();
  const m = $derived(marks[name]);
  // Black or near-black marks would vanish in the dark theme: they keep the ink.
  const color = $derived(tint && m && !["000000", "181717"].includes(m.hex) ? `#${m.hex}` : "currentColor");
</script>

{#if m}
  <svg class="mark" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" style:color={color}><path d={m.path} fill="currentColor" /></svg>
{:else if name === "contacts"}
  <Icon name="people" {size} />
{:else}
  <svg class="mark ring" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
    <circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" stroke-width="1.6" />
    <circle cx="15.5" cy="9" r="2.4" fill="currentColor" />
  </svg>
{/if}

<style>
  .mark { flex: none; display: block; }
  .ring { opacity: .7; }
</style>
