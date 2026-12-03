// Part D in the desktop app, against a mock model on 127.0.0.1 started here: a reply with the
// model's own memory notation ("[#1 + new memory]") shows and saves only a plain citation; the
// reply's eye shows its trace; a picked model at its daily limit (a Groq-style 429, TPD) gets
// one card at once that names the limit and its reset, and answers this message with another
// free model on one click, leaving the chosen model as it was. Both themes at 1280×720.
// No real keys, no paid inference. Screenshots go to .oscar/evidence/slice08/.
// Usage: node tests/desktop-trace.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `trace-data-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice08");
fs.mkdirSync(out, { recursive: true });

/** A local model server: "desk-model" can be put at its daily limit; the free fixture model always answers. */
function model() {
  const state = { limited: false, asked: [] };
  const srv = http.createServer((req, res) => {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      if (req.url.endsWith("/models")) {
        res.writeHead(200, { "content-type": "application/json" });
        return res.end(JSON.stringify({ data: [{ id: "desk-model", context_length: 32768 }] }));
      }
      const ask = JSON.parse(body || "{}");
      state.asked.push(ask.model);
      if (state.limited && ask.model === "desk-model" && ask.stream) {
        const error = { error: { message: "Rate limit reached for model `desk-model` in organization `org_01deskdeskdesk` service tier `on_demand` on tokens per day (TPD): Limit 100000, Used 99990, Requested 500. Please try again in 7m2.5s.", type: "tokens", code: "rate_limit_exceeded" } };
        res.writeHead(429, { "content-type": "application/json", "retry-after": "423", "x-ratelimit-remaining-tokens": "5000", "x-ratelimit-remaining-requests": "900", "x-ratelimit-reset-requests": "2m59.56s" });
        return res.end(JSON.stringify(error));
      }
      const text = ask.model !== "desk-model" ? "Answered by the spare model." : "Got it, I've noted that you're testing me [#1 + new memory] [new memory].";
      if (ask.stream) {
        res.writeHead(200, { "content-type": "text/event-stream", "x-ratelimit-remaining-tokens": "5800", "x-ratelimit-limit-tokens": "6000" });
        res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: text }, finish_reason: null }] })}\n\n`);
        res.write(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { prompt_tokens: 1840, completion_tokens: 21, prompt_tokens_details: { cached_tokens: 1024 } } })}\n\n`);
        return res.end("data: [DONE]\n\n");
      }
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ choices: [{ message: { content: "{}" }, finish_reason: "stop" }], usage: { prompt_tokens: 20, completion_tokens: 2 } }));
    });
  });
  return new Promise((ok) => srv.listen(0, "127.0.0.1", () => ok({ srv, state, base: `http://127.0.0.1:${srv.address().port}/v1` })));
}

(async () => {
  const mock = await model();
  // The free fixture model (debug builds only) is the "another free model" on the same server.
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_FIXTURE_ENDPOINT: mock.base } });
  const page = await app.firstWindow();
  const win = (...args) => execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(__dirname, "win-window.ps1"), "-ProcessId", String(app.process().pid), ...args], { encoding: "utf8" });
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
  const shot = async (name) => {
    await page.waitForTimeout(400);
    win("-Shot", path.join(out, `${name}.png`));
  };
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const theme = async (t) => {
    await core("setSettings", { theme: t });
    await page.reload();
    await page.locator(".conversation").waitFor();
  };
  const say = async (text) => {
    await page.locator("textarea").first().fill(text);
    await page.keyboard.press("Enter");
  };
  const openTrace = async () => {
    const eye = page.locator('button[title="What shaped this reply"]').first();
    await eye.click();
    await until("the trace", async () => (await page.locator(".why .trace").count()) === 1);
    await page.locator(".why").scrollIntoViewIfNeeded();
  };
  try {
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    win("-Size", "1280x720");
    const p = await core("saveProvider", { name: "Desk", base: mock.base, protocol: "openai", auth: "none" });
    await core("setCustomModels", { provider: p.id, models: [{ model: "desk-model" }] });
    await core("checkEndpoint", p.id);
    const models = (await core("cloudModels", null)).filter((x) => x.provider === p.id);
    const picked = models.find((m) => m.id.endsWith("desk-model"));
    assert.ok(picked?.verified, "the fixture model answers its check");
    await core("setSettings", { model: picked.id, theme: "light", background_models: false });
    await page.reload();
    await page.locator(".conversation").waitFor();

    await check("the model's own memory notation never shows; only a plain citation", async () => {
      await say("I'm testing you while building with Claude Code, remember that.");
      await until("the reply", async () => /noted that you're testing me/.test(await page.locator(".turn .reply").last().innerText()));
      await until("the turn to finish", async () => !(await page.locator(".send.stop").isVisible()));
      const text = await page.locator(".turn .reply").last().innerText();
      assert.doesNotMatch(text, /new memory|\+/, text);
      const rows = await core("history", {});
      const saved = JSON.stringify(rows);
      assert.doesNotMatch(saved, /new memory/, "the saved reply is the tidy one");
    });

    await check("the reply's eye shows its trace: the call, key label, tokens, parts", async () => {
      await openTrace();
      const t = await page.locator(".why .trace").innerText();
      assert.match(t, /1 model call/);
      assert.match(t, /1,840 in · 21 out · 1,024 cached/);
      assert.match(t, /Copy trace/);
      assert.match(t, /system/);
      await shot("t01-trace-light");
      await theme("dark");
      await openTrace();
      await shot("t02-trace-dark");
      await theme("light");
    });

    await check("a picked model at its daily limit: one card, at once, naming TPD and the reset", async () => {
      mock.state.limited = true;
      const started = Date.now();
      await say("Hi again.");
      await until("the limit card", async () => (await page.locator(".notice.limit").count()) === 1, 12000);
      assert.ok(Date.now() - started < 10000, "no waiting out a seven-minute limit");
      const card = await page.locator(".notice.limit").innerText();
      assert.match(card, /tokens per day \(TPD\)/, card);
      assert.match(card, /resets in 7 min/, card);
      assert.match(card, /Back in 7 min/, card);
      assert.doesNotMatch(card, /retry after/i, card);
      assert.equal(mock.state.asked.at(-1), "desk-model", "no silent switch");
      await shot("t03-limit-light");
      await theme("dark");
      // The card is for the message that failed; send again to bring it back in this theme.
      await say("Hi again.");
      await until("the limit card", async () => (await page.locator(".notice.limit").count()) === 1, 12000);
      await shot("t04-limit-dark");
      await theme("light");
      await say("Hi again.");
      await until("the limit card", async () => (await page.locator(".notice.limit").count()) === 1, 12000);
    });

    await check("the failed turn kept its trace: rate-limited, the 429, Groq's headers, no account id", async () => {
      const rows = await core("history", {});
      const list = Array.isArray(rows) ? rows : rows.messages ?? rows.rows ?? [];
      const user = list.filter((m) => m.role === "user").sort((x, y) => y.id - x.id)[0];
      const trace = await core("turnTrace", user.id);
      const limited = trace.calls.find((c) => c.status === 429);
      assert.ok(limited, JSON.stringify(trace));
      assert.equal(limited.limits["retry-after"], "423");
      assert.doesNotMatch(JSON.stringify(trace), /org_01desk/);
    });

    await check("one click answers this message with another free model; the chosen one stays", async () => {
      const other = page.locator(".notice.limit .btn", { hasText: "Answer with" });
      await until("the other-model button", async () => (await other.count()) === 1, 5000);
      await other.click();
      await until("the spare's reply", async () => /Answered by the spare model/.test(await page.locator(".turn .reply").last().innerText()));
      assert.equal(mock.state.asked.at(-1), "fixture");
      const settings = await core("settings", null);
      assert.equal(settings.model, picked.id, "the chosen model is unchanged");
    });

    assert.deepEqual(errors, []);
    console.log(`\n${passed} checks passed. Screenshots: ${out}`);
  } catch (e) {
    await shot("trace-failure").catch(() => {});
    console.error(e);
    process.exitCode = 1;
  } finally {
    await app.close();
    mock.srv.close();
  }
})();
