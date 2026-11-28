<!--
  Something OSCAR posted on its own: an automation's result. It sits in the conversation
  like a reply, marked with where it came from, and opens the run it belongs to.
-->
<script lang="ts">
  import { app, utc } from "../lib/state.svelte";
  import type { Message } from "../lib/types";
  import Reply from "./Reply.svelte";

  let { item }: { item: Message } = $props();
  const parts = $derived(item.origin?.split(":") ?? []);
  const automation = $derived(parts[1] ?? "0");
  const run = $derived(parts[2] ?? "0");
  const name = $derived(app.automations.find((a) => a.id === Number(automation))?.name ?? "An automation");
  const time = $derived(utc(item.created).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }));
  function open() {
    app.page = "automations";
    app.openRun = { automation: Number(automation), run: Number(run) };
  }
</script>

<section class="initiated" data-origin={item.origin}>
  <p class="from"><span class="dot"></span>{name} · {time} · <button onclick={open}>Open the run</button></p>
  <Reply id={item.id} text={item.content} />
</section>

<style>
  .initiated { max-width: var(--measure); padding: 0 0 30px; }
  .from { display: flex; align-items: center; gap: 8px; margin: 0 0 8px; font-size: 12.5px; color: var(--ink-3); }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--sage); }
  .from button { color: var(--ink-2); text-decoration: underline; text-decoration-color: var(--rule-2); text-underline-offset: 3px; }
  .from button:hover { color: var(--ink); }
</style>
