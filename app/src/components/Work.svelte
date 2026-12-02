<!--
  The side panel for any chat: what changed (diffs), files, a terminal and a browser. With a
  work folder, Files is the folder and the terminal runs there (the OSCAR Box, or here under
  Full access). Without one, Files is what this chat touched, received and made. The trace card
  floats over it while OSCAR works and fades once it's idle, unless pinned or hidden.
-->
<script lang="ts">
  import { app } from "../lib/state.svelte";
  import type { WorkChange, WorkEntry, WorkRun } from "../lib/types";
  import Icon from "./Icon.svelte";
  import { talkWhen, chatTitle } from "./rail/readings";

  const folder = $derived(app.workFolder);
  const chatName = $derived(app.chat === 0 ? "OSCAR" : chatTitle((app.chatsOf[app.project ?? 0] ?? app.chats).find((c) => c.id === app.chat) ?? app.chats.find((c) => c.id === app.chat)));
  const name = $derived(folder ? (folder.split(/[\\/]/).filter(Boolean).pop() ?? folder) : chatName);
  const full = $derived(app.settings?.permission_mode === "full");

  let changes = $state<WorkChange[]>([]);
  let runs = $state<WorkRun[]>([]);
  let entries = $state<WorkEntry[]>([]);
  let touched = $state<{ path: string; how: string; created: string }[]>([]);
  // Without a folder: what came in with the owner's messages, and what OSCAR made in this chat.
  const received = $derived(app.rows.flatMap((r) => (r.role === "user" ? r.attachments : [])));
  const madeHere = $derived(app.made.filter((a) => a.turn !== null && app.rows.some((r) => r.id === a.turn)));
  let dir = $state("");
  let file = $state<{ path: string; text: string } | null>(null);
  let failed = $state("");
  let open = $state<number | null>(null);
  let newest: number | undefined;

  async function load() {
    try {
      failed = "";
      [changes, runs] = await Promise.all([app.call("workChanges", null), app.call("workRuns", null)]);
      if (folder) entries = await app.call("workFiles", dir);
      else touched = await app.call("workTouched", null);
      // A new change opens itself; otherwise the one the owner opened stays open.
      if (changes[0]?.id !== newest || !changes.some((c) => c.id === open)) open = changes[0]?.id ?? null;
      newest = changes[0]?.id;
    } catch (e) {
      failed = (e as Error).message;
    }
  }
  // A new chat, a new folder, or a change OSCAR or the owner made: read again.
  $effect(() => {
    void app.chat;
    void folder;
    void app.workTick;
    void dir;
    void load();
  });
  $effect(() => {
    void app.chat;
    dir = "";
    file = null;
  });
  async function show(e: WorkEntry) {
    if (e.dir) return void ((dir = e.path), (file = null));
    try {
      file = { path: e.path, text: await app.call("workRead", e.path) };
    } catch (err) {
      file = { path: e.path, text: (err as Error).message };
    }
  }
  const crumbs = $derived(dir ? dir.split("/") : []);
  const tidy = (p: string) => p.replace(/^[A-Za-z]:\\Users\\[^\\]+/, "~");
  const size = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)} MB` : n >= 1e3 ? `${Math.round(n / 1e3)} KB` : `${n} B`);
  const lines = (diff: string) => diff.split("\n").filter((l) => !l.startsWith("---") && !l.startsWith("+++"));
  const counted = (diff: string) => {
    let add = 0, del = 0;
    for (const l of lines(diff)) l.startsWith("+") ? add++ : l.startsWith("-") && del++;
    return { add, del };
  };

  // Terminal.
  let command = $state("");
  let running = $state("");
  let log = $state<HTMLDivElement>();
  async function run() {
    const c = command.trim();
    if (!c || running) return;
    running = c;
    command = "";
    try {
      await app.call("workRun", c);
    } catch (e) {
      app.notice = { kind: "info", text: (e as Error).message };
    } finally {
      running = "";
      await load();
    }
  }
  $effect(() => {
    void runs.length;
    void running;
    if (app.workTab === "terminal") queueMicrotask(() => log?.scrollTo({ top: log.scrollHeight }));
  });

  // Browser: look only. OSCAR doesn't drive it here.
  let address = $state(localGet("oscar.work.url"));
  let page = $state("");
  function go() {
    let u = address.trim();
    if (!u) return;
    if (!/^https?:\/\//.test(u)) u = (/^(localhost|127\.0\.0\.1)(:|\/|$)/.test(u) ? "http://" : "https://") + u;
    address = page = u;
    try { localStorage.setItem("oscar.work.url", u); } catch {}
  }
  // A page OSCAR opened for the owner shows here.
  $effect(() => {
    if (!app.workUrl) return;
    address = app.workUrl;
    app.workUrl = "";
    go();
  });

  // Trace: the steps of the reply working in this chat, else the last reply's.
  type Mode = "auto" | "pinned" | "hidden";
  let trace = $state<Mode>((localGet("oscar.trace") as Mode) || "auto");
  function setTrace(m: Mode) {
    trace = m;
    try { localStorage.setItem("oscar.trace", m); } catch {}
  }
  const live = $derived(app.streaming && (app.streamChat ?? app.chat) === app.chat ? app.streaming : null);
  const lastReply = $derived(app.rows.findLast((r) => r.role === "assistant"));
  const steps = $derived(live ? live.steps : (lastReply && app.details[lastReply.id]?.activity) || []);
  let idle = $state(false);
  let idleTimer: ReturnType<typeof setTimeout>;
  $effect(() => {
    void steps.length;
    idle = false;
    clearTimeout(idleTimer);
    if (!live) idleTimer = setTimeout(() => (idle = true), 4000);
  });
  const traceShown = $derived(trace !== "hidden" && steps.length > 0 && (trace === "pinned" || !!live || !idle));

  function localGet(key: string) {
    try { return localStorage.getItem(key) ?? ""; } catch { return ""; }
  }
  const tabs = $derived([
    { id: "changes", label: "Changes", reading: changes.length ? String(changes.length) : "" },
    { id: "files", label: "Files", reading: "" },
    { id: "terminal", label: "Terminal", reading: !folder ? "" : full ? "here" : "box" },
    { id: "browser", label: "Browser", reading: "" },
  ] as const);
</script>

<aside class="work" aria-label="Side panel">
  <header>
    <span class="where" title={folder || name}><Icon name={folder ? "folder" : "side"} size={16} /><b>{name}</b></span>
    <button class="trace-toggle" class:on={trace !== "hidden"} title={trace === "hidden" ? "Show the trace" : trace === "pinned" ? "Unpin the trace" : "Pin the trace"} onclick={() => setTrace(trace === "hidden" ? "auto" : trace === "pinned" ? "hidden" : "pinned")}>
      <Icon name={trace === "pinned" ? "pin" : "eye"} size={14} />{trace === "hidden" ? "Trace off" : trace === "pinned" ? "Trace pinned" : "Trace"}
    </button>
    <button class="close" aria-label="Close the side panel" title="Close (Ctrl+\)" onclick={() => app.showWork(false)}><Icon name="x" size={16} /></button>
  </header>
  <div class="tabs" role="tablist">
    {#each tabs as t (t.id)}
      <button role="tab" aria-selected={app.workTab === t.id} class:on={app.workTab === t.id} onclick={() => (app.workTab = t.id)}>
        {t.label}{#if t.reading}<span class="reading mono">{t.reading}</span>{/if}
      </button>
    {/each}
  </div>

  <div class="body">
    {#if failed}
      <p class="empty">{failed}</p>
    {:else if app.workTab === "changes"}
      {#each changes as c (c.id)}
        {@const n = counted(c.diff)}
        <div class="change" class:open={open === c.id}>
          <button class="row" aria-expanded={open === c.id} onclick={() => (open = open === c.id ? null : c.id)}>
            <span class="path mono">{c.path}</span>
            {#if c.created_file}<span class="tag">new</span>{:else if c.removed}<span class="tag">removed</span>{/if}
            <span class="n mono"><i class="add">+{n.add}</i> <i class="del">−{n.del}</i></span>
            <span class="by">{c.by === "owner" ? "you" : "OSCAR"} · {talkWhen(c.created)}</span>
          </button>
          {#if open === c.id}
            <pre class="diff mono">{#each lines(c.diff) as l, i (i)}<span class:add={l.startsWith("+")} class:del={l.startsWith("-")} class:hunk={l.startsWith("@@")}>{l || " "}</span>{/each}</pre>
          {/if}
        </div>
      {:else}
        <p class="empty">Nothing changed here yet. When OSCAR edits a file or a command changes one, the diff shows up here.</p>
      {/each}
    {:else if app.workTab === "files" && !folder}
      <h6>Touched</h6>
      {#each touched as t (t.path)}
        <div class="entry touched" title={t.path}>
          <Icon name={t.how === "listed" ? "folder" : "file"} size={15} /><span class="ename mono">{tidy(t.path)}</span><span class="size">{t.how} · {talkWhen(t.created)}</span>
        </div>
      {:else}
        <p class="empty small">Files OSCAR reads or writes for this chat show here.</p>
      {/each}
      {#if received.length}
        <h6>Received</h6>
        {#each received as a (a.id)}
          <div class="entry"><Icon name={a.mime.startsWith("image/") ? "image" : "file"} size={15} /><span class="ename">{a.name}</span><span class="size mono">{size(a.bytes)}</span></div>
        {/each}
      {/if}
      {#if madeHere.length}
        <h6>Made</h6>
        {#each madeHere as a (a.id)}
          <button class="entry" onclick={() => app.openSheet(a.id)}><Icon name="file" size={15} /><span class="ename">{a.title || a.name}</span><span class="size">{a.kind}</span></button>
        {/each}
      {/if}
      <button class="add" onclick={() => app.addFolder()}><Icon name="folder" size={15} />Add a folder to work in</button>
    {:else if app.workTab === "terminal" && !folder}
      <p class="empty">The terminal runs in a chat's folder. Add one and commands run there: in the OSCAR Box, or in the folder itself under Full access.</p>
      <button class="add" onclick={() => app.addFolder()}><Icon name="folder" size={15} />Add a folder</button>
    {:else if app.workTab === "files"}
      <nav class="crumbs mono">
        <button onclick={() => ((dir = ""), (file = null))}>{name}</button>
        {#each crumbs as part, i (i)}<span>/</span><button onclick={() => ((dir = crumbs.slice(0, i + 1).join("/")), (file = null))}>{part}</button>{/each}
        {#if file}<span>/</span><b>{file.path.split("/").pop()}</b>{/if}
      </nav>
      {#if file}
        <pre class="file mono">{file.text}</pre>
      {:else}
        {#each entries as e (e.path)}
          <button class="entry" onclick={() => show(e)}>
            <Icon name={e.dir ? "folder" : "file"} size={15} /><span class="ename">{e.name}</span>
            {#if !e.dir}<span class="size mono">{size(e.size)}</span>{/if}
          </button>
        {:else}
          <p class="empty">This folder is empty.</p>
        {/each}
      {/if}
    {:else if app.workTab === "terminal"}
      <div class="log mono" bind:this={log}>
        {#each runs as r (r.id)}
          <div class="ran">
            <div class="cmd"><span class="who">{r.by === "owner" ? "›" : "◆"}</span>{r.command}<span class="place">{r.place === "here" ? "here" : "box"}</span>{#if r.exit !== 0}<span class="exit">{r.exit === null ? "stopped" : `exit ${r.exit}`}</span>{/if}</div>
            {#if r.output.trim()}<pre>{r.output.trimEnd()}</pre>{/if}
          </div>
        {:else}
          {#if !running}<p class="empty sans">Commands OSCAR runs show here, and you can run your own. {full ? "Full access: they run in the folder itself." : "They run in the OSCAR Box on a copy; what they change comes back."}</p>{/if}
        {/each}
        {#if running}<div class="ran"><div class="cmd"><span class="who">›</span>{running}<span class="place busy">running…</span></div></div>{/if}
      </div>
      <form class="prompt" onsubmit={(e) => (e.preventDefault(), run())}>
        <span class="mono">›</span>
        <input class="mono" bind:value={command} placeholder={full ? "Run here, in the folder" : "Run in the OSCAR Box"} aria-label="Command" disabled={!!running} />
      </form>
    {:else}
      <form class="bar" onsubmit={(e) => (e.preventDefault(), go())}>
        <Icon name="globe" size={15} />
        <input class="mono" bind:value={address} placeholder="localhost:5173 or a page's address" aria-label="Address" />
      </form>
      {#if page}
        <iframe title="Page" src={page} sandbox="allow-scripts allow-same-origin allow-forms" referrerpolicy="no-referrer"></iframe>
      {:else}
        <p class="empty">Look at your dev server or a page beside the chat. OSCAR doesn't drive it here.</p>
      {/if}
    {/if}
  </div>

  {#if traceShown}
    <div class="trace" class:above={app.workTab === "terminal"} class:fading={!live && trace !== "pinned"} role="status">
      <div class="th"><span>{live ? "Working" : "Last steps"}</span><button aria-label="Hide the trace" onclick={() => setTrace("hidden")}><Icon name="x" size={13} /></button></div>
      {#each steps.slice(-5) as s, i (i)}
        <div class="step" class:fail={s.ok === false}><i class:run={s.ok === null}></i>{s.label ?? s.tool}</div>
      {/each}
    </div>
  {/if}
</aside>

<style>
  .work { position: relative; flex: 0 0 min(42vw, 620px); min-width: 0; height: 100vh; display: flex; flex-direction: column; border-left: 1px solid var(--rule); background: var(--paper); animation: in var(--fast) var(--ease); }
  @keyframes in { from { opacity: 0; transform: translateX(8px); } }
  header { display: flex; align-items: center; gap: 8px; height: 52px; padding: 0 12px 0 20px; flex: none; }
  .where { display: flex; align-items: center; gap: 8px; min-width: 0; margin-right: auto; color: var(--ink-3); }
  .where b { font-weight: 400; font-size: 14.5px; color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .trace-toggle { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 9px; border-radius: 8px; font-size: 12.5px; color: var(--ink-4); }
  .trace-toggle.on { color: var(--ink-3); }
  .trace-toggle:hover { background: var(--hover); color: var(--ink); }
  .close { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 8px; color: var(--ink-3); }
  .close:hover { background: var(--hover); color: var(--ink); }
  .tabs { display: flex; gap: 18px; padding: 0 20px; border-bottom: 1px solid var(--rule); flex: none; }
  .tabs button { position: relative; display: inline-flex; align-items: center; gap: 6px; height: 34px; font-size: 13.5px; color: var(--ink-3); transition: color var(--fast) var(--ease); }
  .tabs button:hover { color: var(--ink); }
  .tabs button.on { color: var(--ink); }
  .tabs button.on::after { content: ""; position: absolute; left: 0; right: 0; bottom: -1px; height: 2px; border-radius: 1px; background: var(--accent-fill); }
  .tabs button:focus-visible { outline: 2px solid var(--accent-fill); outline-offset: 2px; border-radius: 4px; }
  .reading { font-size: 11px; color: var(--ink-4); }
  .body { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: auto; padding: 10px 12px 16px; }
  .empty { margin: 14px 8px; max-width: 46ch; font-size: 13.5px; line-height: 1.55; color: var(--ink-3); }
  .sans { font-family: "Neuhade"; }

  .change { border-radius: 10px; }
  .change.open { background: var(--sunk); }
  .row { width: 100%; display: flex; align-items: center; gap: 10px; min-height: 36px; padding: 0 10px; border-radius: 10px; text-align: left; color: var(--ink-2); }
  .row:hover { background: var(--hover); }
  .path { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink); }
  .tag { font-size: 11px; color: var(--ink-3); padding: 1px 6px; border-radius: 6px; box-shadow: 0 0 0 1px var(--rule-2); }
  .n i { font-style: normal; font-size: 11.5px; }
  .add { color: var(--sage); }
  .del { color: var(--accent); }
  .by { font-size: 12px; color: var(--ink-4); white-space: nowrap; }
  .diff { margin: 0; padding: 4px 0 10px; overflow-x: auto; font-size: 12px; line-height: 1.6; }
  .diff span { display: block; padding: 0 12px; white-space: pre; }
  .diff span.add { background: var(--sage-soft); color: var(--ink); }
  .diff span.del { background: var(--accent-soft); color: var(--ink); }
  .diff span.hunk { color: var(--ink-4); }

  .crumbs { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; padding: 4px 8px 8px; color: var(--ink-4); }
  .crumbs button { color: var(--ink-3); border-radius: 5px; padding: 1px 3px; }
  .crumbs button:hover { color: var(--ink); background: var(--hover); }
  .crumbs b { font-weight: 400; color: var(--ink); }
  .entry { display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px; border-radius: 8px; color: var(--ink-3); text-align: left; flex: none; }
  .entry:hover, .entry:focus-visible { background: var(--hover); color: var(--ink); outline: none; }
  .ename { flex: 1; min-width: 0; font-size: 13.5px; color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .size { font-size: 11.5px; color: var(--ink-4); white-space: nowrap; }
  h6 { margin: 12px 10px 4px; font: 400 11px "Neuhade"; letter-spacing: .06em; text-transform: uppercase; color: var(--ink-4); }
  h6:first-child { margin-top: 4px; }
  .touched .ename { font-size: 12.5px; }
  .empty.small { margin: 4px 10px 8px; font-size: 13px; }
  .add { display: inline-flex; align-self: flex-start; align-items: center; gap: 8px; height: 32px; margin: 14px 8px 0; padding: 0 12px; border-radius: 9px; font-size: 13.5px; color: var(--ink-2); box-shadow: 0 0 0 1px var(--rule-2); }
  .add:hover { background: var(--hover); color: var(--ink); }
  .file { margin: 0; padding: 12px 14px; border-radius: 10px; background: var(--sunk); font-size: 12px; line-height: 1.6; white-space: pre-wrap; word-break: break-word; }

  .log { flex: 1; min-height: 0; overflow: auto; padding: 4px 8px; font-size: 12px; }
  .ran { padding: 6px 0 10px; }
  .cmd { display: flex; align-items: baseline; gap: 8px; color: var(--ink); }
  .who { color: var(--accent); }
  .place { margin-left: auto; font-size: 11px; color: var(--ink-4); }
  .place.busy { color: var(--accent); }
  .exit { font-size: 11px; color: var(--accent); }
  .ran pre { margin: 4px 0 0 16px; color: var(--ink-2); white-space: pre-wrap; word-break: break-word; }
  .prompt, .bar { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 12px; margin-top: 8px; border-radius: 10px; background: var(--sunk); color: var(--ink-3); flex: none; }
  .bar { margin: 0 0 10px; }
  .prompt:focus-within, .bar:focus-within { box-shadow: 0 0 0 1.5px var(--accent-fill); }
  .prompt input, .bar input { flex: 1; min-width: 0; border: 0; background: none; outline: none; color: var(--ink); }
  iframe { flex: 1; min-height: 0; width: 100%; border: 0; border-radius: 10px; background: #fff; box-shadow: 0 0 0 1px var(--rule); }

  .trace.above { bottom: 66px; }
  .trace { position: absolute; right: 14px; bottom: 14px; width: min(300px, calc(100% - 28px)); padding: 8px 12px 10px; border-radius: 12px; background: var(--raised); box-shadow: var(--shadow-pop); font-size: 12.5px; color: var(--ink-2); animation: in var(--fast) var(--ease); }
  .trace.fading { animation: in var(--fast) var(--ease), out 600ms 3.4s var(--ease) forwards; }
  @keyframes out { to { opacity: 0; } }
  .th { display: flex; align-items: center; justify-content: space-between; margin-bottom: 4px; font-size: 11px; letter-spacing: .06em; color: var(--ink-4); }
  .th button { display: grid; place-items: center; width: 20px; height: 20px; border-radius: 6px; color: var(--ink-4); }
  .th button:hover { background: var(--hover); color: var(--ink); }
  .step { display: flex; align-items: center; gap: 8px; min-height: 22px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .step i { flex: none; width: 6px; height: 6px; border-radius: 50%; background: var(--sage); }
  .step i.run { background: var(--accent-fill); animation: blink 1s var(--ease) infinite; }
  .step.fail i { background: var(--accent); }
  .step.fail { color: var(--accent); }
  @keyframes blink { 50% { opacity: .3; } }
  @media (max-width: 900px) { .work { display: none; } }
  @media (prefers-reduced-motion: reduce) { .work, .trace, .trace.fading, .step i.run { animation: none; } }
</style>
