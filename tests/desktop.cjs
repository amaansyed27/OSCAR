// The desktop app end to end without live models: the real Rust core and WebView, a local
// fixture model, an isolated data folder. Covers a streamed reply with an interactive view,
// a dropped connection, a restart and retry without a duplicate turn, every page, the theme,
// and clearing the view. Usage: npm run test:desktop
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `desktop-${Date.now()}`);
const shots = path.join(root, ".oscar", "desktop-evidence");
fs.mkdirSync(shots, { recursive: true });

let fail = false;
let limitOnce = false;
const requests = [];
const REPLY = [
  "Here is how the chapters compare.\n\n",
  "```oscar-ui\n",
  JSON.stringify({ version: 1, type: "chart", title: "Words per chapter", data: [{ label: "Intro", value: 900 }, { label: "Related work", value: 1900 }] }),
  "\n```\n\nThe related-work chapter is the long one.",
];
const server = http.createServer(async (req, res) => {
  let body = "";
  for await (const b of req) body += b;
  const request = JSON.parse(body || "{}");
  requests.push(request);
  if (fail) return req.socket.destroy();
  if (limitOnce && request.stream) {
    limitOnce = false;
    res.writeHead(429, { "Retry-After": "4", "Content-Type": "application/json" });
    return res.end("{}");
  }
  if (!request.stream) {
    res.writeHead(200, { "Content-Type": "application/json" });
    return res.end(JSON.stringify({ choices: [{ message: { content: "{}" }, finish_reason: "stop" }] }));
  }
  res.writeHead(200, { "Content-Type": "text/event-stream" });
  for (const text of REPLY) {
    res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: text } }] })}\n\n`);
    await new Promise((r) => setTimeout(r, 60));
  }
  res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { prompt_tokens: 100, completion_tokens: 40 } })}\n\ndata: [DONE]\n\n`);
});

async function launch() {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_FIXTURE_ENDPOINT: `http://127.0.0.1:${server.address().port}/v1` } });
  const page = await app.firstWindow();
  page.on("pageerror", (e) => console.error("page error:", e.message));
  await page.setViewportSize({ width: 1280, height: 800 }).catch(() => {});
  await page.locator(".conversation").waitFor({ timeout: 20000 });
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  return { app, page, core };
}
async function send(page, text) {
  await page.locator("textarea").fill(text);
  // As a person would: send once the button says it can (right after a reload it may not yet).
  await page.locator(".send:not([disabled])").waitFor({ timeout: 10000 });
  await page.keyboard.press("Enter");
}
const step = (name) => console.log(`ok - ${name}`);

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  let { app, page, core } = await launch();
  try {
    await core("setSettings", { model: "fixture::fixture", reasoning: "auto", background_models: false, theme: "light" });
    await page.reload();
    await page.locator(".empty h1").waitFor();
    step("first launch shows the empty conversation");

    await send(page, "How long is each chapter?");
    await page.locator(".view.chart").waitFor({ timeout: 30000 });
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 30000 });
    assert.match(await page.locator(".turn .reply").last().innerText(), /related-work chapter is the long one/);
    assert.equal(await page.locator(".turn .reply pre").count(), 0, "the view is not shown as raw JSON");
    await page.screenshot({ path: path.join(shots, "reply-with-view.png") });
    step("a streamed reply renders its chart view");

    fail = true;
    await send(page, "Reply with exactly: connection restored.");
    await page.locator(".notice.error").waitFor({ timeout: 30000 });
    assert.match(await page.locator(".notice").innerText(), /Retry/);
    await page.screenshot({ path: path.join(shots, "network-error.png") });
    step("a dropped connection says what happened and offers a retry");

    await app.close();
    fail = false;
    ({ app, page, core } = await launch());
    await page.locator(".notice .btn", { hasText: "Retry" }).click();
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 30000 });
    await page.locator(".notice").waitFor({ state: "detached", timeout: 5000 });
    const users = (await core("history", { visible: true })).filter((m) => m.role === "user");
    assert.equal(users.length, 2, "retrying after a restart does not duplicate the message");
    step("after a restart the failed message retries without a duplicate");

    // Let the retried turn finish for real before the next one starts.
    for (let i = 0; i < 60; i++) {
      const h = await core("history", { visible: true });
      if (h.at(-1)?.role === "assistant" && h.at(-1)?.status === "complete") break;
      await page.waitForTimeout(250);
    }
    limitOnce = true;
    await send(page, "Once more, please.");
    await page.getByText(/Waiting for .+'s limit, ~\d+ s/).first().waitFor({ timeout: 15000 });
    await page.screenshot({ path: path.join(shots, "limit-wait.png") });
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 30000 });
    assert.equal(await page.getByText(/Waiting for .+'s limit/).count(), 0, "the countdown clears once the reply resumes");
    const last = (await core("history", { visible: true })).at(-1);
    assert.equal(last.role === "assistant" && last.status, "complete", "the waited reply completes");
    step("a brief provider limit shows a countdown and the reply resumes");

    await page.locator(".rail [data-place=\"Memories\"] >> visible=true").click();
    await page.locator(".memories h1").waitFor();
    await page.locator(".rail [data-place=\"Settings\"] >> visible=true").click();
    // Connectors and skills live in Orbit; Appearance last, for the theme step below.
    for (const title of ["About you", "Style", "Companion", "Memory and privacy", "Activity", "Providers and keys", "Models", "Waterfalls", "Search", "Usage and limits", "Start at sign-in", "Appearance"]) {
      await page.locator(".sections button", { hasText: title }).first().click();
      await page.locator(".inner h2", { hasText: title }).waitFor();
    }
    step("Memories and every Settings section open");

    // The floating Orb: its own transparent window, with OSCAR's state as soon as it opens, and
    // its quick controls (the ring) doing what the main window does.
    await page.locator(".sections button", { hasText: "Companion" }).first().click();
    await page.getByRole("button", { name: "Put it on your desktop" }).click();
    let orb;
    for (let i = 0; i < 50 && !orb; i++) {
      orb = page.context().pages().find((p) => p.url().includes("float=orb"));
      if (!orb) await new Promise((r) => setTimeout(r, 200));
    }
    assert.ok(orb, "the floating Orb's window opens");
    await orb.waitForFunction(() => document.documentElement.dataset.face && document.querySelector("svg.orb"), null, { timeout: 10000 });
    const small = await orb.evaluate(() => innerWidth);
    assert.ok(small < 200, "the companion's window is small");
    // Hover grows the handle into the Archive toolbar: Open, Access, Mic, Voice (not yet), More.
    await orb.locator(".companion").hover();
    for (const name of ["Open OSCAR", /^Access: /, /^Mic: /, "Use voice", "More"]) await orb.getByRole("button", { name }).first().waitFor();
    // A menu choice sends this act (the native menu itself is clicked by hand; tray.rs tests its ids).
    await orb.evaluate(() => window.__TAURI__.event.emitTo("main", "oscar:quick", { do: "mic", value: "wake" }));
    await orb.getByRole("button", { name: "Mic: Wake word" }).waitFor();
    assert.equal((await core("settings")).mic_mode, "wake", "the Orb's choice is OSCAR's setting");
    // The tray's ticks follow the same state.
    assert.equal(await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("tray_sync", { mic: "wake", access: "secure", quiet: false, model: "" }).then(() => "ok", (e) => String(e))), "ok");
    // More's Preferences opens Settings → Companion in OSCAR's window, from wherever it is.
    await page.locator(".sections button", { hasText: "Appearance" }).first().click();
    await page.locator(".inner h2", { hasText: "Appearance" }).waitFor();
    await orb.evaluate(() => window.__TAURI__.event.emitTo("main", "oscar:quick", { do: "prefs" }));
    await page.locator(".inner h2", { hasText: "Companion" }).waitFor();
    await orb.screenshot({ path: path.join(shots, "float-orb-hover.png") });
    assert.equal(await orb.evaluate(() => window.__TAURI_INTERNALS__.invoke("orb_click").then(() => "ok", (e) => String(e))), "ok");
    await core("setSettings", { mic_mode: "off" });
    await page.getByRole("button", { name: "On your desktop" }).click();
    await page.waitForFunction(() => !document.querySelector(".floatchip[aria-pressed='true']"));
    await page.locator(".sections button", { hasText: "Appearance" }).first().click();
    step("the floating Orb grows its Archive toolbar on hover, takes a mic choice, and More opens its preferences");

    await page.getByRole("button", { name: /^Orbit/ }).first().click();
    await page.locator("h1", { hasText: "Orbit" }).first().waitFor();
    await page.getByRole("radio", { name: "List" }).click();
    await page.getByRole("radio", { name: "Map" }).click();
    await page.getByRole("radio", { name: "Growth" }).click();
    await page.locator(".growth canvas").waitFor();
    await page.getByRole("radio", { name: "Reach" }).click();
    step("Orbit opens, as a map or a list, and Growth shows the hologram");
    await page.locator(".rail [data-place=\"Settings\"] >> visible=true").click();
    await page.locator(".sections button", { hasText: "Appearance" }).first().click();

    await page.locator(".themes button", { hasText: "Dark" }).click();
    await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
    await page.screenshot({ path: path.join(shots, "settings-dark.png") });
    await page.locator(".themes button", { hasText: "Follow Windows" }).click();
    step("the theme follows the choice");

    await page.locator(".rail [data-place=\"Home\"] >> visible=true").click();
    await page.locator("header .tool", { hasText: "Clear view" }).click();
    await page.locator("header .tool.strong").click();
    await page.locator(".empty h1").waitFor();
    assert.ok((await core("memories", null)) !== undefined);
    step("clear view empties the window");

    console.log(`passed; ${requests.length} fixture requests; evidence in ${shots}`);
  } finally {
    await app.close().catch(() => {});
    server.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
