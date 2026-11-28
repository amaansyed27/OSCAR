// Automations live in the desktop app: the Rust core, real free models (throttled, a handful of
// calls), an isolated data folder. A reminder, a schedule, a folder watch and a page watch each
// fire once; then the app is killed during a run and restarted, and the schedule carries on.
// The page watch's two checks are brought forward with the test-build clock jump; the fetches and
// the model call are real. Results go to .oscar/automations-live/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-automations-live.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { execSync } = require("node:child_process");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `automations-live-${Date.now()}`);
// Outside the data folder: the watch ignores OSCAR's own data files.
const folder = `${data}-watched`;
const out = path.join(root, ".oscar", "automations-live");
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(folder, { recursive: true });
const model = process.env.OSCAR_MODEL || "nvidia::mistralai/mistral-large-4-1t-a52b";
const page_url = process.env.OSCAR_WATCH_URL || "https://httpbin.org/uuid";
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const pad = (n) => String(n).padStart(2, "0");
const local = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
/** The next whole minute at least `lead` seconds away, as a Date. */
const nextMinute = (lead = 40) => {
  const d = new Date(Date.now() + lead * 1000);
  d.setSeconds(0, 0);
  d.setMinutes(d.getMinutes() + 1);
  return d;
};

const report = [];
const note = (name, result) => {
  report.push({ name, ...result });
  console.log(`${result.ok ? "ok" : "not ok"} - ${name}${result.why ? `: ${result.why}` : ""}`);
};

async function open() {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
  await page.locator(".conversation").waitFor({ timeout: 30000 });
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  return { app, page, core };
}

(async () => {
  let { app, page, core } = await open();
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const budget = { steps: 3, seconds: 180, tokens: 20000, cost: 0, runsPerDay: 3 };
  const save = (name, instructions, trigger, extra = {}) => core("saveAutomation", { draft: { name, instructions, trigger, zone, grants: [], budget, notify: "never", missed: "once", ...extra } });
  const runs = (id) => core("automationRuns", { automation: id, limit: 20 });
  const finished = async (id, n, ms) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      const r = (await runs(id)).filter((x) => x.finished);
      if (r.length >= n) return r;
      await delay(2000);
    }
    return (await runs(id)).filter((x) => x.finished);
  };
  const ids = [];
  try {
    await core("credentialAction", { id: "environment", free_account: true });
    const provider = model.split("::")[0];
    await core("discoverModels", { provider }).catch(() => {});
    // Runs use only checked models. Switch the provider's other models off so the check makes
    // one call (free, throttled), not one per model.
    const listed = await core("cloudModels", { provider });
    for (const m of listed) if (m.id !== model && m.enabled) await core("toggleModel", { id: m.id, enabled: false });
    const checked = await core("checkModels", { provider });
    console.log(`checked: ${JSON.stringify(checked.models ?? checked).slice(0, 300)}`);
    await core("setSettings", { model, reasoning: "auto", theme: "light" });
    await page.reload();
    await page.locator(".conversation").waitFor();

    // A reminder: its text, on time, without a model call.
    const at = nextMinute();
    const reminder = await save("Stretch", "Stand up and stretch.", { kind: "reminder", at: local(at) });
    ids.push(reminder.id);
    // A schedule for the minute after, so the two don't share a minute.
    const when = new Date(at.getTime() + 60000);
    const schedule = await save("Two facts", "Give me two short facts about the Western Ghats, one line each.", { kind: "schedule", cron: `${when.getMinutes()} ${when.getHours()} * * *` });
    ids.push(schedule.id);
    // A folder watch.
    const watch = await save("Watched folder", "Say in one line which file changed and what it now says.", { kind: "files", folder });
    ids.push(watch.id);
    await delay(3000);
    fs.writeFileSync(path.join(folder, "todo.txt"), "buy a new notebook for the thesis\n");

    let r = await finished(watch.id, 1, 180000);
    note("a folder watch runs when a file changes", { ok: r[0]?.status === "done" && r[0].requests > 0, status: r[0]?.status, cause: r[0]?.cause, model: r[0]?.model, output: r[0]?.output?.slice(0, 200), error: r[0]?.error, ms: r[0]?.ms });

    r = await finished(reminder.id, 1, at.getTime() - Date.now() + 90000);
    note("a reminder posts its text on time", { ok: r[0]?.status === "done" && r[0].output.includes("stretch") && r[0].requests === 0, late_seconds: r[0] ? Math.round((new Date(r[0].started).getTime() - at.getTime()) / 1000) : null, output: r[0]?.output, requests: r[0]?.requests });

    r = await finished(schedule.id, 1, when.getTime() - Date.now() + 180000);
    note("a schedule runs at its minute with a real model", { ok: r[0]?.status === "done" && r[0].requests > 0 && r[0].output.length > 20, late_seconds: r[0] ? Math.round((new Date(r[0].started).getTime() - when.getTime()) / 1000) : null, model: r[0]?.model, output: r[0]?.output?.slice(0, 300), error: r[0]?.error, tokens: r[0]?.tokens });
    await page.locator(".rail .item:has(> .label:text-is(\"Conversation\"))").click();
    await page.waitForTimeout(800);
    await page.screenshot({ path: path.join(out, "conversation-initiated.png") });

    // A page watch: the first check records the page, the second sees it changed and runs.
    await core("setAutomationPaused", { id: schedule.id, paused: true });
    const pageWatch = await save("Page", "Say in one line what the page now shows.", { kind: "poll", source: { kind: "url", url: page_url }, everyMinutes: 5 });
    ids.push(pageWatch.id);
    await core("jumpClock", 301);
    await delay(8000);
    await core("jumpClock", 301);
    r = await finished(pageWatch.id, 1, 180000);
    note("a page watch runs when the page changes", { ok: r[0]?.status === "done" && r[0].cause === "change", status: r[0]?.status, cause: r[0]?.cause, output: r[0]?.output?.slice(0, 200), error: r[0]?.error });
    await core("setAutomationPaused", { id: pageWatch.id, paused: true });
    await core("setAutomationPaused", { id: watch.id, paused: true });

    // Killed during a run, then started again: the open run is closed and the schedule goes on.
    const every = await save("Every minute", "Reply with one short sentence about monsoon clouds.", { kind: "schedule", cron: "* * * * *" });
    ids.push(every.id);
    const end = Date.now() + 150000;
    let running = null;
    while (Date.now() < end && !running) {
      running = (await runs(every.id)).find((x) => x.status === "running");
      if (!running) await delay(500);
    }
    assert.ok(running, "a run started within two minutes");
    execSync(`taskkill /pid ${app.process().pid} /T /F`, { stdio: "ignore" });
    await delay(4000);
    ({ app, page, core } = await open());
    const closed = (await runs(every.id)).find((x) => x.id === running.id);
    const after = await finished(every.id, 2, 150000);
    const fresh = after.find((x) => x.id !== running.id && x.status === "done");
    note("a run open when the app was killed is closed at restart and the schedule carries on", { ok: closed?.status === "stopped" && !!fresh, closed: closed && { status: closed.status, error: closed.error }, next: fresh && { cause: fresh.cause, started: fresh.started, output: fresh.output.slice(0, 160) } });
    await page.locator(".rail .item:has(> .label:text-is(\"Automations\"))").click();
    await page.waitForTimeout(800);
    await page.screenshot({ path: path.join(out, "automations-after-restart.png") });
  } catch (e) {
    note("the live run finished", { ok: false, why: e.message });
    await page.screenshot({ path: path.join(out, "failure.png") }).catch(() => {});
    process.exitCode = 1;
  } finally {
    for (const id of ids) await core("setAutomationPaused", { id, paused: true }).catch(() => {});
    fs.writeFileSync(path.join(out, "report.json"), JSON.stringify(report, null, 1));
    // With every automation paused the window closes for good; a kill covers the rest.
    await app.close().catch(() => {});
    try { execSync(`taskkill /pid ${app.process().pid} /T /F`, { stdio: "ignore" }); } catch {}
    if (report.some((x) => !x.ok)) process.exitCode = 1;
  }
})();
