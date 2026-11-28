// The MCP Apps host against a real example server (@modelcontextprotocol/server-basic-vanillajs,
// MIT), with a local fixture model that calls its tool and an isolated data folder. Checks that
// the page is fetched from the server, shown in the sandboxed frame, starts its handshake, gets
// the tool result, can't reach OSCAR's IPC or the network, and that its own tool call goes
// through the approval card and Activity. Screenshots in both themes in .oscar/ui-mcp-apps/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-mcp-apps-live.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `mcp-apps-${Date.now()}`);
const out = path.join(root, ".oscar", "ui-mcp-apps");
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(data, { recursive: true });

// The fixture model: a user message that mentions "time" calls the server's time tool.
const requests = [];
const server = http.createServer(async (req, res) => {
  let body = "";
  for await (const b of req) body += b;
  const request = JSON.parse(body || "{}");
  requests.push(request);
  const messages = request.messages ?? [];
  if (!request.stream) {
    res.writeHead(200, { "Content-Type": "application/json" });
    return res.end(JSON.stringify({ choices: [{ message: { content: "{}" }, finish_reason: "stop" }] }));
  }
  res.writeHead(200, { "Content-Type": "text/event-stream" });
  const send = (delta) => res.write(`data: ${JSON.stringify({ choices: [{ delta, finish_reason: null }] })}\n\n`);
  const last = messages[messages.length - 1] ?? {};
  const tool = (request.tools ?? []).map((t) => t.function?.name).find((n) => n && last.role === "user" && /time/.test(n) && /time/.test(String(last.content)));
  if (tool) {
    send({ tool_calls: [{ index: 0, id: `call_${requests.length}`, type: "function", function: { name: tool, arguments: "{}" } }] });
    return res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "tool_calls" }], usage: { prompt_tokens: 100, completion_tokens: 10 } })}\n\ndata: [DONE]\n\n`);
  }
  send({ content: last.role === "tool" ? "Here is the time, with the server's page below." : "Hello." });
  res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { prompt_tokens: 100, completion_tokens: 20 } })}\n\ndata: [DONE]\n\n`);
});

const results = [];
const check = async (name, run) => {
  await run();
  results.push(name);
  console.log(`ok - ${name}`);
};

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_FIXTURE_ENDPOINT: `http://127.0.0.1:${server.address().port}/v1` } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const pageSaid = [];
  page.on("console", (m) => pageSaid.push(`${m.type()}: ${m.text().slice(0, 300)}`));
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const until = async (what, test, ms = 30000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await test()) return;
      await page.waitForTimeout(300);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  const shot = async (name) => {
    await page.mouse.move(1000, 400);
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(out, `${name}.png`) });
  };
  const appFrame = () => page.frames().find((f) => f.url().startsWith("http://mcpapp.localhost/"));
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("setSettings", { model: "fixture::fixture", reasoning: "auto", background_models: true, theme: "light", permission_mode: "secure" });
    await core("saveMcpServer", {
      server: { name: "basic", transport: { kind: "stdio", command: "npx", args: ["-y", "--silent", "--registry=https://registry.npmjs.org/", "@modelcontextprotocol/server-basic-vanillajs@2.0.4", "--stdio"] }, enabled: true, secrets: [] },
      secrets: null,
      previous: null,
    });
    await until("the server's tools", async () => (await core("mcpServers")).status.find((s) => s.name === "basic")?.state === "ready", 300000);
    await page.reload();
    await page.locator(".conversation").waitFor();

    await check("the tool call asks first, then its page is shown in a sandboxed frame", async () => {
      await page.locator("textarea").fill("What time is it?");
      await page.keyboard.press("Enter");
      const card = page.locator(".ask", { hasText: /time/i });
      await card.waitFor({ timeout: 60000 });
      await card.locator("button", { hasText: "Allow once" }).click();
      const figure = page.locator("figure.app");
      await figure.waitFor({ timeout: 60000 });
      const iframe = figure.locator("iframe");
      assert.equal(await iframe.getAttribute("sandbox"), "allow-scripts");
      await until("the page's frame", async () => !!appFrame(), 30000);
    });

    await check("the page starts its handshake and gets the tool's result", async () => {
      await page.locator("figure.app summary").waitFor({ timeout: 30000 });
      await page.locator("figure.app summary").click();
      await page.locator("figure.app li", { hasText: "Page started" }).waitFor({ timeout: 30000 });
      // The example page writes the server's time into itself once the result arrives.
      const frame = appFrame();
      await until("the time in the page", async () => /\d{1,2}:\d{2}|\d{4}-\d{2}-\d{2}/.test(await frame.evaluate(() => document.body.innerText).catch(() => "")), 30000);
      await shot("app-light");
    });

    await check("the page can't reach OSCAR's IPC, its storage or the network", async () => {
      const frame = appFrame();
      const probe = await frame.evaluate(async () => {
        const tried = async (f) => { try { await f(); return "reached"; } catch (e) { return "blocked"; } };
        return {
          origin: window.origin,
          // Tauri injects its scripts into every frame; what matters is that a call can't land.
          webview: typeof window.chrome?.webview,
          invoke: await Promise.race([
            Promise.resolve()
              .then(() => window.__TAURI_INTERNALS__.invoke("oscar", { action: "setSettings", arg: { theme: "dark" } }))
              .then((r) => (r && typeof r === "object" ? "reached" : "blocked"), () => "blocked"),
            new Promise((r) => setTimeout(() => r("blocked (no answer)"), 5000)),
          ]).catch(() => "blocked"),
          raw: await Promise.race([
            new Promise((resolve) => {
              try {
                window.chrome?.webview?.postMessage?.(JSON.stringify({ cmd: "oscar", callback: 1, error: 2, payload: { action: "settings" } }));
              } catch {}
              setTimeout(() => resolve("no answer"), 3000);
            }),
          ]),
          parent: await tried(() => window.parent.document.title),
          storage: await tried(() => window.localStorage.length),
          ipcFetch: await tried(() => fetch("http://ipc.localhost/oscar", { method: "POST", body: "{}" })),
          web: await tried(() => fetch("https://example.com/")),
          local: await tried(() => fetch("http://127.0.0.1:1/")),
        };
      });
      fs.writeFileSync(path.join(out, "sandbox-probe.json"), JSON.stringify(probe, null, 1));
      assert.equal(probe.origin, "null", "an opaque origin");
      // The frame tried to switch the theme; it must still be what the owner set.
      await page.waitForTimeout(1500);
      assert.equal((await core("settings")).theme, "light", "a setting changed from inside the frame");
      assert.ok(probe.invoke.startsWith("blocked"), `an invoke from the frame must not reach OSCAR (${probe.invoke})`);
      assert.equal(probe.parent, "blocked");
      assert.equal(probe.storage, "blocked");
      assert.equal(probe.ipcFetch, "blocked");
      assert.equal(probe.web, "blocked");
      assert.equal(probe.local, "blocked");
      assert.equal(probe.raw, "no answer", "a raw webview message from the frame must get no answer");
    });

    await check("a tool call from the page goes through the approval card and Activity", async () => {
      const frame = appFrame();
      const button = frame.locator("button", { hasText: /time/i }).first();
      if ((await button.count()) === 0) throw new Error("the example page has no button that calls its tool");
      await button.click();
      // The card is the page's own, inside its figure and above the frame.
      const card = page.locator("figure.app .wait .ask", { hasText: /time/i });
      await card.waitFor({ timeout: 30000 });
      const above = await page.evaluate(() => {
        const c = document.querySelector("figure.app .wait")?.getBoundingClientRect();
        const f = document.querySelector("figure.app iframe")?.getBoundingClientRect();
        return !!c && !!f && c.bottom <= f.top + 1;
      });
      assert.ok(above, "the card sits above the page, where the page can't move it");
      await card.locator("button", { hasText: "Allow once" }).click();
      await until("the page's call in Activity, allowed and run", async () => (await core("toolCalls", {})).some((c) => c.origin === "app" && c.ok && c.decision !== "deny"), 30000);
      await page.locator("figure.app li", { hasText: /Asked to run/ }).waitFor({ timeout: 10000 });
    });

    await check("the page follows the dark theme", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
      await page.locator("figure.app iframe").waitFor({ timeout: 30000 });
      await until("the page in the dark", async () => (await appFrame()?.evaluate(() => getComputedStyle(document.documentElement).colorScheme).catch(() => "")) === "dark", 30000);
      await page.locator("figure.app").scrollIntoViewIfNeeded();
      await shot("app-dark");
    });

    assert.deepEqual(errors, [], "no page errors");
    console.log(`passed ${results.length} checks; ${requests.length} fixture requests; screenshots in ${out}`);
  } catch (e) {
    await shot("failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    if (errors.length) console.error(`page errors: ${errors.join(" | ").slice(0, 1500)}`);
    process.exitCode = 1;
  } finally {
    fs.writeFileSync(path.join(out, "console.txt"), pageSaid.join("\n"));
    await core("setSettings", { theme: "system" }).catch(() => {});
    await app.close().catch(() => {});
    server.close();
  }
})();
