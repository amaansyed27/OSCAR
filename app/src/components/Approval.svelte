<!--
  A tool call waiting for the owner, inside the turn that wants it. The line under it is
  the time left: it drains, and the call is refused when it runs out.
-->
<script lang="ts">
  import { app, type Approval } from "../lib/state.svelte";

  let { request }: { request: Approval } = $props();
  let now = $state(Date.now());
  const opened = Date.now();
  // Armed after a moment, so a click meant for whatever was there before can't land on Allow.
  let armed = $state(false);
  $effect(() => {
    const t = setTimeout(() => (armed = true), 600);
    return () => clearTimeout(t);
  });
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
  const total = $derived(Math.max(1, request.until - opened));
  const left = $derived(Math.max(0, request.until - now));
  const verb = $derived({ read: "read something", write: "change something", destructive: "change or delete something", egress: "look something up" }[request.risk]);
  // OSCAR's own file tools read as a sentence: "OSCAR wants to look in ~/Downloads".
  const files: Record<string, string> = { list_dir: "look in", read_file: "read", find: "search for", write_file: "change", open_page: "open the page" };
  const fileVerb = $derived(request.server === "oscar" ? files[request.tool] : undefined);
  const tidy = (p: string) => p.replace(/^[A-Za-z]:\\Users\\[^\\]+/, "~").replaceAll("\\", "/");
  const source = $derived(request.server.startsWith("skill:") ? `the ${request.server.slice(6)} skill` : request.server);
  const args = $derived.by(() => {
    try {
      return JSON.stringify(JSON.parse(request.arguments), null, 2);
    } catch {
      return request.arguments;
    }
  });
  /** The card may arrive below the fold: bring it into view once, without a jump under reduced motion. */
  function show(node: HTMLElement) {
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    requestAnimationFrame(() => node.scrollIntoView({ block: "nearest", behavior: still ? "auto" : "smooth" }));
  }
  const clock = $derived(`${Math.floor(left / 60000)}:${String(Math.floor((left % 60000) / 1000)).padStart(2, "0")}`);
</script>

<div class="ask" use:show class:danger={request.risk === "destructive"} role="alertdialog" aria-label="Allow {request.tool}?">
  {#if fileVerb && request.tool !== "write_file"}
    <p class="q">OSCAR wants to {fileVerb} <b class="mono path">{tidy(request.arguments)}</b></p>
  {:else}
    <p class="q"><b class="mono">{request.tool}</b> from {source} wants to {verb}.</p>
  {/if}
  {#if request.reason}<p class="why" class:secret={request.once_only && request.reason.includes("secret")}>{request.reason}</p>{/if}
  {#if args && args !== "{}" && !(fileVerb && request.tool !== "write_file")}<pre class="mono">{args}</pre>{/if}
  <div class="row" inert={!armed}>
    <button class="btn primary" onclick={() => app.answer(request.id, "once")}>Allow once</button>
    {#if request.folder}
      <button class="btn" onclick={() => app.answer(request.id, "session")}>Allow this folder for this chat</button>
    {:else if request.risk !== "destructive" && !request.once_only}
      <!-- Ask mode asks every time, so a conversation-long answer would do nothing there. -->
      {#if app.settings?.permission_mode !== "ask"}<button class="btn" onclick={() => app.answer(request.id, "session")}>For this conversation</button>{/if}
      <button class="btn" onclick={() => app.answer(request.id, "always")}>Always</button>
    {/if}
    <button class="btn" onclick={() => app.answer(request.id, "deny")}>Deny</button>
    <span class="clock mono" title="Refused when this runs out">{clock}</span>
  </div>
  <i class="fuse" style="--left: {left / total}" aria-hidden="true"></i>
</div>

<style>
  .ask { position: relative; margin: 0 0 16px; padding: 14px 16px 16px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); overflow: hidden; }
  .q { margin: 0; }
  .q b { font-weight: 500; }
  .why { margin: 4px 0 0; font-size: 13px; color: var(--ink-3); }
  .why.secret { color: var(--accent); }
  .path { font-size: 13px; overflow-wrap: anywhere; }
  pre { margin: 10px 0 0; padding: 9px 11px; max-height: 160px; overflow: auto; border-radius: 8px; background: var(--sunk); font-size: 12px; line-height: 1.5; white-space: pre-wrap; overflow-wrap: anywhere; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 12px; }
  .btn { height: 30px; padding: 0 12px; border-radius: 8px; border: 1px solid var(--rule-2); font-size: 13px; }
  .btn:hover { background: var(--hover); }
  .btn.primary { background: var(--ink); color: var(--paper); border-color: transparent; }
  .danger .btn.primary { background: var(--accent-fill); color: #fff; }
  .clock { margin-left: auto; font-size: 12px; color: var(--ink-3); }
  .fuse { position: absolute; left: 0; bottom: 0; height: 2px; width: 100%; background: var(--accent-fill); transform-origin: left; transform: scaleX(var(--left)); transition: transform 1s linear; }
  @media (prefers-reduced-motion: reduce) { .fuse { transition: none; } }
</style>
