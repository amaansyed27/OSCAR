// "Your own endpoint" in the desktop app, against a mock OpenAI-compatible server on
// 127.0.0.1 started here: add it with no key, fetch its models, tick one and add one by ID,
// check them, get a chat reply from it, edit it, delete it. Both themes at 1280×720.
// No real keys, no paid inference. Screenshots go to .oscar/evidence/slice08/.
// Usage: node tests/desktop-custom-endpoint.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `custom-endpoint-data-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice08");
fs.mkdirSync(out, { recursive: true });

/** A local model server: three models listed, one streamed answer. */
function server() {
  const seen = [];
  const srv = http.createServer((req, res) => {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      seen.push({ method: req.method, url: req.url, auth: req.headers.authorization || "" });
      if (req.url.endsWith("/models")) {
        res.writeHead(200, { "content-type": "application/json" });
        return res.end(JSON.stringify({ object: "list", data: [{ id: "local-a", context_length: 32768 }, { id: "local-b" }, { id: "qwen-coder-7b" }] }));
      }
      const ask = JSON.parse(body || "{}");
      const text = "Hello from the desk GPU.";
      if (ask.stream) {
        res.writeHead(200, { "content-type": "text/event-stream" });
        res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: text }, finish_reason: null }] })}\n\n`);
        res.write(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { prompt_tokens: 20, completion_tokens: 6 } })}\n\n`);
        return res.end("data: [DONE]\n\n");
      }
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ choices: [{ message: { content: text }, finish_reason: "stop" }], usage: { prompt_tokens: 20, completion_tokens: 6 } }));
    });
  });
  return new Promise((ok) => srv.listen(0, "127.0.0.1", () => ok({ srv, seen, base: `http://127.0.0.1:${srv.address().port}/v1` })));
}

(async () => {
  const { srv, seen, base } = await server();
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  let passed = 0;
  const check = async (name, f) => {
    await f();
    passed++;
    console.log(`ok  ${name}`);
  };
  const until = async (what, f, ms = 20000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await f().catch(() => false)) return;
      await page.waitForTimeout(200);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  const shot = (name) => page.screenshot({ path: path.join(out, `${name}.png`) });
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const providers = async () => {
    await page.locator('.rail [data-place="Settings"] >> visible=true').click();
    await page.locator(".sections button", { hasText: "Providers and keys" }).first().click();
    await page.locator(".split").waitFor();
  };
  const form = page.locator("form.custom");
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("setSettings", { theme: "light" });
    await page.evaluate(() => localStorage.setItem("oscar.rail", "pinned"));
    await page.reload();
    await page.locator(".rail.wide").waitFor();

    await check("Your own endpoint offers Add a custom endpoint; the old empty templates are gone", async () => {
      await providers();
      await page.locator(".pick.add").click();
      await page.locator(".seg button", { hasText: "Your own endpoint" }).click();
      assert.equal(await page.locator(".orow .on", { hasText: /Custom OpenAI|Custom Anthropic/ }).count(), 0);
      await page.locator(".orow", { hasText: "Add a custom endpoint" }).locator("button", { hasText: "Add" }).click();
      await form.waitFor();
      await form.locator('[aria-label="Endpoint name"]').fill("Desk GPU");
      await form.locator('[aria-label="Base URL"]').fill(base);
      assert.match(await form.locator('[aria-label="Endpoint key"]').getAttribute("placeholder"), /Not needed on this computer/);
      await shot("c01-custom-form-light");
    });

    await check("Fetch available models lists them; tick one and add one by ID with a context window", async () => {
      await form.locator("button", { hasText: "Fetch available models" }).click();
      await until("the list", async () => (await form.locator(".rows li").count()) === 3);
      await form.locator(".rows li", { hasText: "local-a" }).locator('input[type="checkbox"]').check();
      assert.equal(await form.locator('[aria-label="Context window for local-a"]').inputValue(), "32768", "the listed window is filled in");
      await form.locator('[aria-label="Model ID"]').fill("my-finetune");
      await form.locator('[aria-label="Context window for the new model"]').fill("8192");
      await form.locator(".byid button", { hasText: "Add" }).click();
      assert.match(await form.locator(".count").innerText(), /2 chosen/);
      assert.ok(seen.some((r) => r.url.endsWith("/models") && !r.auth), "listed with no key");
      await shot("c02-custom-models-light");
      await form.locator("button", { hasText: "Add endpoint" }).click();
      await until("saved", async () => (await page.locator(".dh h3").innerText()) === "Desk GPU");
      assert.match(await page.locator(".endpoint").innerText(), /127\.0\.0\.1.*OpenAI Chat Completions/s);
      assert.match(await page.locator(".pick", { hasText: "Desk GPU" }).innerText(), /No key · 2 models/);
    });

    await check("Check models: both answer", async () => {
      await page.locator(".checkbtn").click();
      await until("checked", async () => /2 models answered/.test(await page.locator(".msg").innerText()));
      await shot("c03-custom-checked-light");
    });

    await check("its model answers in chat, through the router like any other", async () => {
      const models = await core("cloudModels", null);
      const mine = models.find((m) => m.model === "local-a" && m.provider.startsWith("custom-"));
      assert.ok(mine && mine.verified && mine.free_here, JSON.stringify(mine));
      await core("setSettings", { model: mine.id });
      await page.reload();
      await page.locator(".rail.wide").waitFor();
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await page.locator("textarea").first().fill("Say hello from the local server.");
      await page.keyboard.press("Enter");
      await until("the reply", async () => /Hello from the desk GPU/.test(await page.locator(".turn .reply").last().innerText()), 30000);
      assert.ok(seen.some((r) => r.url.endsWith("/chat/completions")));
      assert.match(await page.locator(".composer, form").filter({ hasText: "local-a" }).first().innerText(), /local-a/, "the picker names the endpoint's model");
      await shot("c04-custom-chat-light");
    });

    await check("Edit: rename and drop a model", async () => {
      await providers();
      await page.locator(".pick", { hasText: "Desk GPU" }).click();
      await page.locator(".dh button", { hasText: "Edit" }).click();
      await form.waitFor();
      await form.locator('[aria-label="Endpoint name"]').fill("Desk GPU 2");
      await form.locator(".rows li", { hasText: "my-finetune" }).locator('input[type="checkbox"]').uncheck();
      await form.locator("button", { hasText: "Save changes" }).click();
      await until("renamed", async () => (await page.locator(".dh h3").innerText()) === "Desk GPU 2");
      assert.match(await page.locator(".pick", { hasText: "Desk GPU 2" }).innerText(), /1 model/);
    });

    await check("dark theme: the endpoint and its form", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.locator(".conversation, .settings").first().waitFor();
      await providers();
      await page.locator(".pick", { hasText: "Desk GPU 2" }).click();
      await shot("c05-custom-detail-dark");
      await page.locator(".dh button", { hasText: "Edit" }).click();
      await form.waitFor();
      await shot("c06-custom-form-dark");
      await form.locator("button", { hasText: "Cancel" }).click();
    });

    await check("Delete asks first, then the endpoint and its models are gone", async () => {
      await page.locator(".dh button", { hasText: "Delete" }).click();
      await page.locator(".confirm").waitFor();
      await shot("c07-custom-delete-dark");
      await page.locator(".confirm button", { hasText: "Delete" }).click();
      await until("gone", async () => (await page.locator(".pick", { hasText: "Desk GPU" }).count()) === 0);
      const left = (await core("cloudModels", null)).filter((m) => m.provider.startsWith("custom-"));
      assert.equal(left.length, 0);
    });

    await core("setSettings", { theme: "light" });
    assert.deepEqual(errors, []);
    console.log(`\n${passed} checks passed. Screenshots: ${out}`);
  } catch (e) {
    await shot("custom-failure").catch(() => {});
    console.error(e);
    process.exitCode = 1;
  } finally {
    await app.close();
    srv.close();
  }
})();
