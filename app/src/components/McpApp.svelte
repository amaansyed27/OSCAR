<!--
  An MCP App: the page a tool shows with its result (MCP Apps, 2026-01-26). The page is
  untrusted. It runs in an iframe sandboxed without same-origin, served with its own CSP that
  blocks the network. It talks to OSCAR only through postMessage JSON-RPC, checked against
  this frame. Its tool calls go through the owner's permissions and are logged in Activity.
  Links open only after the owner says yes, and messages land in the composer unsent.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { app } from "../lib/state.svelte";
  import type { AppView } from "../lib/types";
  import Approval from "./Approval.svelte";

  let { reply, view }: { reply: number; view: AppView } = $props();
  let frame = $state<HTMLIFrameElement>();
  let height = $state(160);
  let ready = $state(false);
  let failed = $state("");
  let link = $state<{ url: string; answer: (ok: boolean) => void } | null>(null);
  let log = $state<{ at: string; what: string; ok: boolean }[]>([]);
  // Calls this page has waiting on the owner; a page can't queue up more than a couple.
  let asking = $state(0);
  const MAX_ASKING = 2;
  let loads = 0;
  const MAX_HEIGHT = 640;
  const desktop = "__TAURI_INTERNALS__" in window;
  // WebView2 serves custom schemes as http://<scheme>.localhost.
  const src = $derived(
    desktop ? `http://mcpapp.localhost/page?server=${encodeURIComponent(view.server)}&uri=${encodeURIComponent(view.uri)}` : "",
  );

  function note(what: string, ok = true) {
    log = [{ at: new Date().toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", second: "2-digit" }), what, ok }, ...log].slice(0, 40);
  }
  function post(message: object) {
    // The frame's origin is opaque ("null"), so it can only be addressed with "*"; what is sent
    // is this page's own tool data.
    // A plain copy: reactive state can't cross into the frame.
    frame?.contentWindow?.postMessage(JSON.parse(JSON.stringify({ jsonrpc: "2.0", ...message })), "*");
  }
  const reply_ = (id: unknown, result: unknown) => post({ id, result });
  const fail = (id: unknown, message: string) => post({ id, error: { code: -32000, message } });

  function context() {
    const css = getComputedStyle(document.documentElement);
    const v = (n: string) => css.getPropertyValue(n).trim();
    return {
      theme: app.theme,
      displayMode: "inline",
      availableDisplayModes: ["inline"],
      containerDimensions: { maxHeight: MAX_HEIGHT, width: frame?.clientWidth ?? 600 },
      locale: navigator.language,
      timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
      platform: "desktop",
      styles: {
        variables: {
          "--color-background-primary": v("--paper"),
          "--color-text-primary": v("--ink"),
          "--color-text-secondary": v("--ink-2"),
          "--color-border-primary": v("--rule-2"),
          "--color-ring-primary": v("--accent"),
          "--font-sans": v("--font") || "system-ui, sans-serif",
          "--font-mono": '"DM Mono", monospace',
          "--border-radius-md": "10px",
        },
      },
    };
  }

  async function request(id: unknown, method: string, params: Record<string, unknown>) {
    switch (method) {
      case "ui/initialize":
        note("Page started");
        return reply_(id, {
          protocolVersion: "2026-01-26",
          hostInfo: { name: "OSCAR", version: "0.5" },
          hostCapabilities: { openLinks: {}, serverTools: {}, logging: {} },
          hostContext: context(),
        });
      case "ping":
        return reply_(id, {});
      case "tools/call": {
        const name = String(params.name ?? "");
        if (asking >= MAX_ASKING) return (note(`Asked to run ${name} while calls were waiting (refused)`, false), fail(id, "Too many calls are waiting."));
        note(`Asked to run ${name}`);
        asking++;
        try {
          const result = await app.call("appCall", { reply, server: view.server, tool: name, arguments: (params.arguments as Record<string, unknown>) ?? {} });
          note(`Ran ${name}`);
          return reply_(id, result);
        } catch (e) {
          note(`${name}: ${(e as Error).message}`, false);
          return fail(id, (e as Error).message);
        } finally {
          asking--;
        }
      }
      case "ui/open-link": {
        const url = String(params.url ?? "");
        let ok = false;
        try {
          ok = ["http:", "https:"].includes(new URL(url).protocol);
        } catch {}
        if (!ok) return (note(`Refused a link that isn't a web address`, false), fail(id, "Only web links can be opened."));
        const yes = await new Promise<boolean>((answer) => (link = { url, answer }));
        link = null;
        note(yes ? `Opened ${url}` : `Did not open ${url}`, yes);
        if (yes) app.openLink(url);
        return yes ? reply_(id, {}) : fail(id, "The owner did not open the link.");
      }
      case "ui/message": {
        const content = params.content as { type?: string; text?: string } | { type?: string; text?: string }[] | undefined;
        const text = (Array.isArray(content) ? content : [content]).filter((c) => c?.type === "text").map((c) => c!.text).join("\n").slice(0, 4000);
        if (!text) return fail(id, "Only text messages are taken.");
        // Never sent for the owner: it waits in the composer.
        app.prefill = text;
        note("Put a message in the composer");
        return reply_(id, {});
      }
      case "ui/request-display-mode":
        return reply_(id, { mode: "inline" });
      case "ui/update-model-context":
        // Not passed to the model: a page doesn't get to write OSCAR's context.
        note("Offered context for the model (not used)");
        return reply_(id, {});
      case "resources/read":
        note("Asked to read a resource (refused)", false);
        return fail(id, "Pages can't read other resources in OSCAR.");
      default:
        note(`Unknown request ${method.slice(0, 40)}`, false);
        return post({ id, error: { code: -32601, message: "Method not found" } });
    }
  }

  function notification(method: string, params: Record<string, unknown>) {
    if (method === "ui/notifications/initialized") {
      ready = true;
      post({ method: "ui/notifications/tool-input", params: { arguments: view.input ?? {} } });
      post({ method: "ui/notifications/tool-result", params: view.result ?? { content: [] } });
    } else if (method === "ui/notifications/size-changed") {
      const h = Number(params.height);
      // Frozen while a card waits, so the page can't move the buttons under the pointer.
      if (Number.isFinite(h) && h > 0 && asking === 0) height = Math.min(Math.ceil(h), MAX_HEIGHT);
    } else if (method === "notifications/message") {
      note(`Page said: ${String((params as { data?: unknown }).data ?? "").slice(0, 120)}`);
    }
  }

  onMount(() => {
    const on = (e: MessageEvent) => {
      if (!frame || e.source !== frame.contentWindow) return; // Only this page's own frame.
      const m = e.data as { jsonrpc?: string; id?: unknown; method?: unknown; params?: unknown };
      if (!m || m.jsonrpc !== "2.0" || typeof m.method !== "string") return;
      const params = (m.params && typeof m.params === "object" ? m.params : {}) as Record<string, unknown>;
      if (m.id !== undefined && m.id !== null) void request(m.id, m.method, params);
      else notification(m.method, params);
    };
    window.addEventListener("message", on);
    return () => {
      window.removeEventListener("message", on);
      if (ready) post({ id: "teardown", method: "ui/resource-teardown", params: {} });
    };
  });
  // Theme changes reach the page.
  $effect(() => {
    void app.theme;
    if (ready) post({ method: "ui/notifications/host-context-changed", params: context() });
  });
</script>

<figure class="app" aria-label="{view.tool} from {view.server}">
  <figcaption><span class="mono">{view.server}</span> · {view.tool} <span class="untrusted">page from the server, sandboxed</span></figcaption>
  <!-- The page's own tool calls wait above it, where the page can't move them. -->
  {#if asking > 0}
    {#each app.approvals.filter((r) => r.turn === reply && r.server === view.server) as request (request.id)}
      <div class="wait"><Approval {request} /></div>
    {/each}
  {/if}
  {#if !desktop}
    <p class="fallback">This page shows in the desktop app.</p>
  {:else if failed}
    <p class="fallback">{failed}</p>
  {:else}
    <iframe
      bind:this={frame}
      {src}
      title="{view.tool} from {view.server}"
      sandbox="allow-scripts"
      referrerpolicy="no-referrer"
      style:height="{height}px"
      onerror={() => (failed = "The page could not be shown.")}
      onload={() => {
        // A page that loads another page in its frame is stopped: it would take over this
        // frame's channel with something the owner didn't open.
        if (++loads > 1) failed = "The page tried to load another page, so it was stopped.";
      }}
    ></iframe>
  {/if}
  {#if link}
    <div class="ask" role="alertdialog" aria-label="Open a link from this page">
      <span>The page wants to open <b class="mono">{link.url}</b></span>
      <button class="yes" onclick={() => link?.answer(true)}>Open</button>
      <button onclick={() => link?.answer(false)}>Don't open</button>
    </div>
  {/if}
  {#if log.length}
    <details>
      <summary>What the page did · {log.length}</summary>
      <ol>{#each log as l}<li class:bad={!l.ok}><span class="mono">{l.at}</span> {l.what}</li>{/each}</ol>
    </details>
  {/if}
</figure>

<style>
  .app { margin: 14px 0 4px; border: 1px solid var(--rule-2); border-radius: 12px; overflow: hidden; background: var(--raised); }
  figcaption { display: flex; gap: 6px; align-items: baseline; padding: 8px 12px; font-size: 12.5px; color: var(--ink-2); border-bottom: 1px solid var(--rule); }
  .mono { font-family: "DM Mono", monospace; font-size: 11.5px; }
  .untrusted { margin-left: auto; color: var(--ink-3); font-size: 11.5px; }
  iframe { display: block; width: 100%; border: 0; background: var(--paper); transition: height var(--fast) var(--ease); }
  .fallback { margin: 0; padding: 14px 12px; color: var(--ink-3); font-size: 13px; }
  .ask { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; padding: 10px 12px; border-top: 1px solid var(--rule); background: var(--accent-soft); font-size: 13px; }
  .ask span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .ask button { height: 30px; padding: 0 12px; border-radius: 8px; font-size: 13px; color: var(--ink-2); }
  .ask .yes { background: var(--ink); color: var(--paper); }
  details { border-top: 1px solid var(--rule); font-size: 12.5px; color: var(--ink-3); }
  summary { padding: 6px 12px; cursor: pointer; }
  ol { margin: 0; padding: 0 12px 8px 28px; }
  li.bad { color: var(--accent); }
  button:focus-visible, summary:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 2px; }
  @media (prefers-reduced-motion: reduce) { iframe { transition: none; } }
  .wait { padding: 10px 14px 0; border-bottom: 1px solid var(--rule); }
</style>
