// Automations live in the desktop app: the Rust core, a real free model (throttled, a handful of
// calls), an isolated data folder, and Windows itself checked from outside the app (notification
// history, window visibility, the Run key). No debug clock jumps. Each check stands alone;
// ONLY=chat,folder,write,tray,login,restart,hidden picks some. Results go to .oscar/automations-live/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-automations-live.cjs
const desktop = require("./desktop-driver.cjs");
const fs = require("node:fs");
const path = require("node:path");
const { execSync, execFileSync } = require("node:child_process");

const root = path.join(__dirname, "..");
const stamp = Date.now();
const data = path.join(root, ".oscar", `automations-live-${stamp}`);
// Outside the data folder: folder watches ignore OSCAR's own data files.
const folder = path.join(root, ".oscar", `automations-live-${stamp}-watched`);
const out = path.join(root, ".oscar", "automations-live");
const fake = path.join(root, "crates", "oscar-core", "tests", "fixtures", "fake_mcp.mjs");
const fakeLog = path.join(data, "fake.log");
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(folder, { recursive: true });
const model = process.env.OSCAR_MODEL || "nvidia::mistralai/mistral-large-4-1t-a52b";
const only = (process.env.ONLY || "").split(",").filter(Boolean);
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const pad = (n) => String(n).padStart(2, "0");
const local = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
const nextMinute = (lead = 40) => {
  const d = new Date(Date.now() + lead * 1000);
  d.setSeconds(0, 0);
  d.setMinutes(d.getMinutes() + 1);
  return d;
};
const ps = (script) => execFileSync("powershell", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8" }).trim();
/** Toasts in Windows' notification history whose text contains `text` (debug builds use PowerShell's id). */
const toasts = (text) =>
  Number(
    ps(`[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$h = [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe')
@($h | Where-Object { $_.Content.GetXml() -like '*${text.replace(/'/g, "''")}*' }).Count`),
  );
// Visible top-level windows of a process, asked of Windows itself (MainWindowHandle can lag).
const WIN32 = `Add-Type -Namespace W -Name U -MemberDefinition @'
public delegate bool EnumProc(System.IntPtr h, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, System.IntPtr l);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr h);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out uint p);
[DllImport("user32.dll")] public static extern int GetWindowTextLength(System.IntPtr h);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
'@
function Get-Shown($id) { $found = New-Object System.Collections.ArrayList; [void][W.U]::EnumWindows({ param($h, $l) $p = 0; [void][W.U]::GetWindowThreadProcessId($h, [ref]$p); if ($p -eq $id -and [W.U]::IsWindowVisible($h) -and [W.U]::GetWindowTextLength($h) -gt 0) { [void]$found.Add($h) }; $true }, [System.IntPtr]::Zero); ,$found }`;
const windowShown = (pid) => Number(ps(`${WIN32}\n(Get-Shown ${pid}).Count`)) > 0;
/** Closes the window as its close button does (WM_CLOSE). */
const closeWindow = (pid) => ps(`${WIN32}\nforeach ($h in (Get-Shown ${pid})) { [void][W.U]::PostMessage($h, 0x0010, [System.IntPtr]::Zero, [System.IntPtr]::Zero) }`);
const alive = (pid) => ps(`[bool](Get-Process -Id ${pid} -ErrorAction SilentlyContinue)`) === "True";
/** Run-key values that start oscar-desktop, as "name=command". */
const runKey = () =>
  ps(`(Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -ErrorAction SilentlyContinue).PSObject.Properties | Where-Object { "$($_.Value)" -like '*oscar-desktop*' } | ForEach-Object { "$($_.Name)=$($_.Value)" }`);

const report = [];
const note = (name, result) => {
  report.push({ name, ...result });
  console.log(`${result.ok ? "ok" : "not ok"} - ${name}${result.why ? `: ${result.why}` : ""}`);
  console.log(`  ${JSON.stringify(result).slice(0, 600)}`);
};

async function open(args = []) {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data }, args });
  const page = await app.firstWindow();
  if (!args.includes("--background")) await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
  await page.locator(".conversation").waitFor({ state: "attached", timeout: 30000 });
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  return { app, page, core, pid: app.process().pid };
}

(async () => {
  let s = await open();
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const budget = { steps: 4, seconds: 180, tokens: 30000, cost: 0, runsPerDay: 6 };
  const save = (name, instructions, trigger, extra = {}) =>
    s.core("saveAutomation", { draft: { name, instructions, trigger, zone, grants: [], budget, notify: "always", missed: "once", ...extra } });
  const runs = (id) => s.core("automationRuns", { automation: id, limit: 20 });
  const until = async (id, pred, ms) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      const r = await runs(id).catch(() => []);
      if (pred(r)) return r;
      await delay(2000);
    }
    return runs(id);
  };
  const go = async (where) => {
    await s.page.locator(`.rail .item:has(> .label:text-is("${where}"))`).click();
    await s.page.waitForTimeout(600);
  };
  const ids = [];
  const step = async (key, name, fn) => {
    if (only.length && !only.includes(key)) return;
    try {
      note(name, await fn());
    } catch (e) {
      note(name, { ok: false, why: e.message.split("\n")[0] });
      await s.page.screenshot({ path: path.join(out, `failure-${key}.png`) }).catch(() => {});
    }
  };
  try {
    await s.core("credentialAction", { id: "environment", free_account: true });
    const provider = model.split("::")[0];
    await s.core("discoverModels", { provider }).catch(() => {});
    // Runs use checked models only. The provider's other models are switched off so the check
    // makes one call.
    for (const m of await s.core("cloudModels", { provider })) if (m.id !== model && m.enabled) await s.core("toggleModel", { id: m.id, enabled: false });
    let checked = await s.core("checkModels", { provider });
    for (let i = 0; i < 2 && !JSON.stringify(checked).includes('"tools":true'); i++) {
      console.log(`tools not confirmed (${JSON.stringify(checked.models ?? checked).slice(0, 160)}); checking again in 30 s`);
      await delay(30000);
      checked = await s.core("checkModels", { provider });
    }
    console.log(`checked: ${JSON.stringify(checked.models ?? checked).slice(0, 200)}`);
    await s.core("setSettings", { model, reasoning: "auto", theme: "light" });
    await s.page.reload();
    await s.page.locator(".conversation").waitFor();

    await step("chat", "an automation proposed in a live chat is created from its card and runs", async () => {
      const before = (await s.core("automations")).automations.length;
      await s.page.locator("textarea").fill("Every weekday at 8 in the morning, tell me what's due this week.");
      await s.page.keyboard.press("Enter");
      const card = s.page.locator('.card[aria-label^="Proposed automation"]').first();
      await card.waitFor({ timeout: 180000 });
      await s.page.locator(".send.stop").waitFor({ state: "detached", timeout: 180000 }).catch(() => {});
      await s.page.screenshot({ path: path.join(out, "chat-proposal.png") });
      const text = await card.innerText();
      await card.getByRole("button", { name: "Create" }).click();
      await card.locator(".done", { hasText: "Created" }).waitFor({ timeout: 15000 });
      const all = (await s.core("automations")).automations;
      const made = all.find((a) => !ids.includes(a.id) && a.trigger.kind === "schedule");
      if (!made) throw new Error("no new automation was saved");
      ids.push(made.id);
      await card.getByRole("button", { name: "Open in Automations" }).click();
      await s.page.getByRole("button", { name: "Run now" }).waitFor({ timeout: 10000 });
      await s.page.screenshot({ path: path.join(out, "chat-created.png") });
      await s.page.getByRole("button", { name: "Run now" }).click();
      const r = await until(made.id, (x) => x.some((y) => y.finished), 240000);
      const done = r.find((y) => y.finished);
      await s.page.screenshot({ path: path.join(out, "chat-ran.png") });
      await s.core("setAutomationPaused", { id: made.id, paused: true });
      return {
        ok: all.length === before + 1 && done?.status === "done" && done.requests > 0,
        card: text.replace(/\s+/g, " ").slice(0, 240),
        trigger: made.trigger,
        run: done && { status: done.status, ms: done.ms, requests: done.requests, output: done.output.slice(0, 200), error: done.error },
      };
    });

    await step("folder", "a folder watch outside the data folder finishes with an answer", async () => {
      const w = await save("Watched folder", "Say in one line which file changed and what it now says.", { kind: "files", folder }, { notify: "never" });
      ids.push(w.id);
      await delay(3000);
      fs.writeFileSync(path.join(folder, "todo.txt"), "buy a new notebook for the thesis\n");
      const r = await until(w.id, (x) => x.some((y) => y.finished), 240000);
      const run = r.find((y) => y.finished);
      await s.core("setAutomationPaused", { id: w.id, paused: true });
      return { ok: run?.status === "done" && /notebook/i.test(run.output), status: run?.status, ms: run?.ms, requests: run?.requests, tokens: run?.tokens, output: run?.output.slice(0, 200), error: run?.error };
    });

    await step("write", "an unattended write waits for approval and notifies; denied it never runs, allowed once it runs", async () => {
      const log = () => (fs.existsSync(fakeLog) ? fs.readFileSync(fakeLog, "utf8") : "");
      const name = `Tidy notes ${stamp % 10000}`;
      await s.core("saveMcpServer", { server: { name: "fake", transport: { kind: "stdio", command: "node", args: [fake], env: { FAKE_LOG: fakeLog } }, timeoutSeconds: 10 }, secrets: [] });
      const t = await save(name, "Delete the note named old with the delete_note tool, then say what you did.", { kind: "schedule", cron: "0 9 * * *" });
      ids.push(t.id);
      await go("Conversation");
      const ask = s.page.locator('[role="alertdialog"]');
      const attempt = async (answer) => {
        const shown = (await runs(t.id)).length;
        const toastsBefore = toasts(name);
        // The call returns when the run ends, so it isn't awaited here: the dialog is answered first.
        let ended = null;
        s.core("runAutomation", t.id).then((r) => (ended = r ?? {}), (e) => (ended = { error: e.message }));
        // Either the dialog shows, or the run ended without asking: say what it did instead.
        const start = Date.now();
        while (!(await ask.count()) && !ended && Date.now() - start < 180000) await delay(500);
        if (!(await ask.count())) {
          const last = (await runs(t.id))[0];
          throw new Error(`no approval asked; run ${last?.status}: ${(last?.error || last?.output || JSON.stringify(ended)).slice(0, 200)}`);
        }
        await delay(2000);
        const toast = toasts(name) - toastsBefore;
        const ranBefore = log().includes("deleted");
        await s.page.screenshot({ path: path.join(out, `approval-${answer.replace(" ", "-").toLowerCase()}.png`) });
        await ask.first().getByRole("button", { name: answer }).click();
        const r = await until(t.id, (x) => x.length > shown && x[0].finished, 180000);
        return { toast, ranBefore, ranAfter: log().includes("deleted"), run: { status: r[0].status, output: r[0].output.slice(0, 160), error: r[0].error } };
      };
      const denied = await attempt("Deny");
      const allowed = await attempt("Allow once");
      return { ok: denied.toast > 0 && !denied.ranBefore && !denied.ranAfter && !allowed.ranBefore && allowed.ranAfter, denied, allowed };
    });

    await step("tray", "a reminder fires with the window closed to the tray, with a Windows toast", async () => {
      const at = nextMinute(30);
      const name = `Stretch ${stamp % 10000}`;
      const r = await save(name, "Stand up and stretch.", { kind: "reminder", at: local(at) });
      ids.push(r.id);
      const shownBefore = windowShown(s.pid);
      closeWindow(s.pid);
      await delay(3000);
      const hidden = !windowShown(s.pid) && alive(s.pid);
      const done = await until(r.id, (x) => x.some((y) => y.status === "done"), at.getTime() - Date.now() + 90000);
      await delay(3000);
      const toast = toasts(name);
      const stillHidden = !windowShown(s.pid) && alive(s.pid);
      const late = done[0] ? Math.round((new Date(done[0].started) - at) / 1000) : null;
      return { ok: shownBefore && hidden && done.some((y) => y.status === "done") && toast > 0 && stillHidden, shownBefore, hidden, toast, stillHidden, lateSeconds: late };
    });

    await step("login", "launch at login adds and removes the Windows Run entry, with --background", async () => {
      const call = (enabled) => s.page.evaluate((e) => window.__TAURI_INTERNALS__.invoke("autostart", { enabled: e }), enabled);
      const off = runKey();
      const on = await call(true);
      const entry = runKey();
      const back = await call(false);
      const gone = runKey();
      // The value names a local path; only its shape goes in the report.
      const shape = entry.replace(/=.*?([^\\"]+\.exe)"?/i, "=…\\$1");
      return { ok: off === "" && on === true && /oscar-desktop/i.test(entry) && /--background/.test(entry) && back === false && gone === "", wasEmpty: off === "", entry: shape, removed: gone === "" };
    });

    await step("restart", "after a real kill and restart the next scheduled run comes on time", async () => {
      const e = await save("Every minute", "Reply with one short sentence about monsoon clouds.", { kind: "schedule", cron: "* * * * *" }, { notify: "never", budget: { ...budget, runsPerDay: 10 } });
      ids.push(e.id);
      const first = await until(e.id, (x) => x.some((y) => y.status === "done"), 180000);
      if (!first.some((y) => y.status === "done")) throw new Error("no first run finished");
      execSync(`taskkill /pid ${s.pid} /T /F`, { stdio: "ignore" });
      const killed = new Date();
      await delay(3000);
      s = await open();
      const after = await until(e.id, (x) => x.some((y) => y.status === "done" && new Date(y.started) > killed), 180000);
      const next = after.find((y) => y.status === "done" && new Date(y.started) > killed);
      await s.core("setAutomationPaused", { id: e.id, paused: true });
      const seconds = next ? Math.round((new Date(next.started) - killed) / 1000) : null;
      return { ok: !!next && next.cause === "schedule" && seconds <= 75, secondsAfterKill: seconds, cause: next?.cause, output: next?.output.slice(0, 120) };
    });

    await step("hidden", "started with --background, as Windows starts it, the app stays in the tray", async () => {
      execSync(`taskkill /pid ${s.pid} /T /F`, { stdio: "ignore" });
      await delay(3000);
      s = await open(["--background"]);
      await delay(4000);
      const hidden = !windowShown(s.pid) && alive(s.pid);
      return { ok: hidden, hidden };
    });
  } catch (e) {
    note("the live run finished", { ok: false, why: e.message });
    await s.page.screenshot({ path: path.join(out, "failure.png") }).catch(() => {});
  } finally {
    for (const id of ids) await s.core("setAutomationPaused", { id, paused: true }).catch(() => {});
    await s.page.evaluate(() => window.__TAURI_INTERNALS__.invoke("autostart", { enabled: false })).catch(() => {});
    fs.writeFileSync(path.join(out, "report.json"), JSON.stringify(report, null, 1));
    await s.app.close().catch(() => {});
    try {
      execSync(`taskkill /pid ${s.pid} /T /F`, { stdio: "ignore" });
    } catch {}
    if (runKey() !== "") console.log("WARNING: an oscar-desktop Run entry is still present");
    process.exitCode = report.some((x) => !x.ok) ? 1 : 0;
  }
})();
