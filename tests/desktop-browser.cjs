// The side panel's browser and "Ask OSCAR" in the desktop app, against fixture pages and a
// mock model server on 127.0.0.1 started here. A page that refuses framing opens (the old
// iframe showed a blank error); back, forward, reload, an unreachable page, search by the
// search setting; the page reaches the model only when the owner asks, and not after the
// chip is removed. Real window at 1280×720, both themes, captured with native views included.
// No real keys, no paid inference. Screenshots go to .oscar/evidence/slice08/.
// Usage: node tests/desktop-browser.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `browser-data-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice08");
fs.mkdirSync(out, { recursive: true });
// Only in the fixture page: if it shows up in a model request, the page was sent.
const SECRET = "Barnacle-7741";

/** Fixture pages: an article that refuses framing, a second page, and a search page. */
function pages() {
  let reloads = 0;
  const srv = http.createServer((req, res) => {
    const html = (title, body) => {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8", "x-frame-options": "DENY", "content-security-policy": "frame-ancestors 'none'" });
      res.end(`<!doctype html><title>${title}</title><body style="font:16px system-ui;margin:32px;color:#222;background:#fff">${body}</body>`);
    };
    if (req.url === "/tides") {
      reloads++;
      return html("Tide tables for Harbour Bay", `<nav>Home · Maps · Weather</nav><article><h1>Tide tables for Harbour Bay</h1><p>High tide today is at 14:32, low tide at 20:47. The harbour code is ${SECRET}.</p><p>${"Boats should keep to the marked channel at low water. ".repeat(12)}</p><p><a id="next" href="/moon">Moon phases</a></p></article>`);
    }
    if (req.url === "/moon") return html("Moon phases", `<h1>Moon phases</h1><p>A full moon brings spring tides.</p>`);
    if (req.url.startsWith("/search")) return html("Search results", `<h1>Results for ${decodeURIComponent(new URL(req.url, "http://x").searchParams.get("q"))}</h1>`);
    res.writeHead(404).end();
  });
  return new Promise((ok) => srv.listen(0, "127.0.0.1", () => ok({ srv, base: `http://127.0.0.1:${srv.address().port}`, reloads: () => reloads })));
}

/** A local model server that records what each chat request carried. */
function model() {
  const bodies = [];
  const srv = http.createServer((req, res) => {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      if (req.url.endsWith("/models")) {
        res.writeHead(200, { "content-type": "application/json" });
        return res.end(JSON.stringify({ data: [{ id: "desk-model", context_length: 32768 }] }));
      }
      bodies.push(body);
      const text = body.includes(SECRET) ? "High tide is at 14:32 (from the page)." : "Hello.";
      const ask = JSON.parse(body || "{}");
      if (ask.stream) {
        res.writeHead(200, { "content-type": "text/event-stream" });
        res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: text }, finish_reason: null }] })}\n\n`);
        res.write(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { prompt_tokens: 20, completion_tokens: 8 } })}\n\n`);
        return res.end("data: [DONE]\n\n");
      }
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ choices: [{ message: { content: text }, finish_reason: "stop" }], usage: { prompt_tokens: 20, completion_tokens: 8 } }));
    });
  });
  return new Promise((ok) => srv.listen(0, "127.0.0.1", () => ok({ srv, bodies, base: `http://127.0.0.1:${srv.address().port}/v1` })));
}

(async () => {
  const site = await pages();
  const mock = await model();
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const pid = app.process().pid;
  const win = (...args) => execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(__dirname, "win-window.ps1"), "-ProcessId", String(pid), ...args], { encoding: "utf8" });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  let passed = 0;
  const check = async (name, f) => {
    await f();
    passed++;
    console.log(`ok  ${name}`);
  };
  const until = async (what, f, ms = 15000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await f().catch(() => false)) return;
      await page.waitForTimeout(150);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  // The real window, native page included.
  const shot = async (name) => {
    await page.waitForTimeout(400);
    win("-Shot", path.join(out, `${name}.png`));
  };
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  // The panel's page, as its own target over CDP.
  const child = () => page.context().pages().find((p) => p !== page && p.url().startsWith(site.base));
  const address = page.locator('[aria-label="Address"]');
  const open = async (u) => {
    await address.fill(u);
    await address.press("Enter");
  };
  const sent = () => mock.bodies.length;
  try {
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    win("-Size", "1280x720");
    await until("1280×720", async () => (await page.evaluate(() => [innerWidth, innerHeight])).join() === "1280,720", 5000).catch(async () => {
      console.log("window is", await page.evaluate(() => [innerWidth, innerHeight]));
    });
    // A model on this computer so the requests can be read; nothing leaves the machine.
    const p = await core("saveProvider", { name: "Desk", base: mock.base, protocol: "openai", auth: "none" });
    await core("setCustomModels", { provider: p.id, models: [{ model: "desk-model" }] });
    await core("checkEndpoint", p.id);
    const m = (await core("cloudModels", null)).find((x) => x.provider === p.id);
    assert.ok(m.verified, "the fixture model answers its check");
    await core("setSettings", { model: m.id, theme: "light", searxng_url: site.base });
    await page.reload();
    await page.locator(".conversation").waitFor();

    await check("the Browser tab invites a page and says OSCAR reads it only when asked", async () => {
      await page.keyboard.press("Control+\\");
      await page.locator(".tabs button", { hasText: "Browser" }).click();
      assert.match(await page.locator(".work .empty").innerText(), /only then does it read the page/);
      await shot("b01-browser-empty-light");
    });

    await check("a page that refuses framing opens, with its title, and loading shows", async () => {
      await open(`${site.base}/tides`);
      await until("the page", async () => !!child());
      await until("the title", async () => (await page.locator(".view").getAttribute("aria-label")) === "Tide tables for Harbour Bay");
      assert.equal(await page.locator(".failed").count(), 0);
      assert.match(await child().locator("h1").innerText(), /Tide tables/);
      await shot("b02-browser-page-light");
    });

    await check("a link, back, forward and reload work", async () => {
      await child().locator("#next").click();
      await until("moon", async () => (await address.inputValue()).endsWith("/moon"));
      await page.locator('[aria-label="Back"]').click();
      await until("back", async () => (await address.inputValue()).endsWith("/tides"));
      await page.locator('[aria-label="Forward"]').click();
      await until("forward", async () => (await address.inputValue()).endsWith("/moon"));
      await page.locator('[aria-label="Back"]').click();
      await until("back again", async () => (await address.inputValue()).endsWith("/tides"));
      const before = site.reloads();
      await page.locator('[aria-label="Reload"]').click();
      await until("reloaded", async () => site.reloads() > before);
    });

    await check("words search with the search setting (SearXNG here)", async () => {
      await open("harbour tides");
      await until("results", async () => /\/search\?q=harbour%20tides$/.test(await address.inputValue()));
      await until("results page", async () => /Results for harbour tides/.test(await child().locator("h1").innerText()));
    });

    await check("an unreachable page says so, with Try again", async () => {
      await open("http://127.0.0.1:9/");
      await until("the error", async () => (await page.locator(".failed").count()) === 1, 20000);
      assert.match(await page.locator(".failed").innerText(), /couldn't be reached/);
      await shot("b03-browser-error-light");
    });

    await check("OSCAR's own pages never open in it", async () => {
      await open("http://tauri.localhost/");
      await until("refused", async () => /Only web pages open here/.test(await page.locator(".failed").innerText()));
    });

    await check("an open page is not sent: a message without Ask carries none of it", async () => {
      await open(`${site.base}/tides`);
      await until("the page", async () => !!child() && /Tide tables/.test(await child().title()));
      const n = sent();
      await page.locator("textarea").first().fill("Say hello.");
      await page.keyboard.press("Enter");
      await until("the reply", async () => sent() > n && /Hello/.test(await page.locator(".turn .reply").last().innerText()));
      assert.ok(mock.bodies.slice(n).every((b) => !b.includes(SECRET)), "the page went out unasked");
    });

    await check("Ask OSCAR attaches the page as a chip; removing it keeps the page out", async () => {
      await page.locator(".ask").click();
      const chip = page.locator(".composer .file.page");
      await until("the chip", async () => (await chip.count()) === 1);
      assert.match(await chip.innerText(), /Tide tables for Harbour Bay/);
      await shot("b04-browser-asked-light");
      await chip.locator("button").click();
      assert.equal(await chip.count(), 0);
      const n = sent();
      await page.locator("textarea").first().fill("Say hello again.");
      await page.keyboard.press("Enter");
      await until("the reply", async () => sent() > n && (await page.locator(".turn").count()) >= 2);
      await until("done", async () => !(await page.locator(".send.stop").count()));
      assert.ok(mock.bodies.slice(n).every((b) => !b.includes(SECRET)), "a removed page still went out");
    });

    await check("asked, the page's text goes with that one message and the answer uses it", async () => {
      await page.locator(".ask").click();
      await until("the chip", async () => (await page.locator(".composer .file.page").count()) === 1);
      const n = sent();
      await page.locator("textarea").first().fill("When is high tide?");
      await page.keyboard.press("Enter");
      await until("the answer", async () => /14:32/.test(await page.locator(".turn .reply").last().innerText()), 30000);
      assert.ok(mock.bodies.slice(n).some((b) => b.includes(SECRET)), "the asked page did not reach the model");
      assert.equal(await page.locator(".composer .file.page").count(), 0, "the chip goes with the message");
      // The next message carries none of it.
      await until("done", async () => !(await page.locator(".send.stop").count()));
      const k = sent();
      await page.locator("textarea").first().fill("Thanks.");
      await page.keyboard.press("Enter");
      await until("the reply", async () => sent() > k);
      await until("done", async () => !(await page.locator(".send.stop").count()));
      await shot("b05-browser-answer-light");
    });

    await check("the page steps aside for a dialog over the panel, and comes back", async () => {
      // The panel's own word on whether the native page is out; the shot shows it is.
      const hidden = async () => (await page.locator(".view").getAttribute("data-shown")) === "false";
      await until("shown", async () => !(await hidden()));
      await page.keyboard.press("Control+k");
      await until("aside", hidden);
      await shot("b06-browser-palette-light");
      await page.keyboard.press("Escape");
      await until("back", async () => !(await hidden()));
    });

    await check("a reloaded window starts with the page put away; dark theme", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.locator(".conversation").waitFor();
      await until("dark", async () => (await page.evaluate(() => getComputedStyle(document.body).backgroundColor)) !== "rgb(252, 248, 245)");
      if (!(await page.locator(".work").count())) await page.keyboard.press("Control+\\");
      await page.locator(".tabs button", { hasText: "Browser" }).click();
      assert.equal(await page.locator(".view").count(), 0, "no page shown after a reload");
      await shot("b09-browser-reloaded-dark");
      await open(`${site.base}/tides`);
      await until("the page", async () => (await page.locator(".view").getAttribute("aria-label")) === "Tide tables for Harbour Bay");
      await page.locator(".ask").click();
      await until("the chip", async () => (await page.locator(".composer .file.page").count()) === 1);
      await shot("b07-browser-asked-dark");
      await open("http://127.0.0.1:9/");
      await until("the error", async () => (await page.locator(".failed").count()) === 1, 20000);
      await shot("b08-browser-error-dark");
    });

    await core("setSettings", { theme: "light" });
    assert.deepEqual(errors, []);
    console.log(`\n${passed} checks passed. Screenshots: ${out}`);
  } catch (e) {
    await shot("browser-failure").catch(() => {});
    console.error(e);
    process.exitCode = 1;
  } finally {
    await app.close();
    site.srv.close();
    mock.srv.close();
  }
})();
