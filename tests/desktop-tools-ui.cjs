// The Tools screens driven by clicks, with no live models: a local fixture model, the fake MCP
// server and an isolated data folder. Covers adding a catalog server and a custom server,
// rules, the on/off switch, removing, a tool call through the approval card, a blocked call,
// drafting and saving a skill, installing, switching off and removing a plugin, and Activity
// search, with screenshots in both themes in .oscar/ui-tools-ui/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-tools-ui.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `tools-ui-${Date.now()}`);
const notes = path.join(data, "notes");
const out = path.join(root, ".oscar", "ui-tools-ui");
const fake = path.join(root, "crates", "oscar-core", "tests", "fixtures", "fake_mcp.mjs");
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(notes, { recursive: true });
fs.writeFileSync(path.join(notes, "plan.md"), "# Demo plan\n\n- Record the demo video\n");

// A plugin folder as a third party would ship it: a manifest, a skill and a server.
const plugin = path.join(data, "plugin-src");
const put = (p, text) => (fs.mkdirSync(path.dirname(p), { recursive: true }), fs.writeFileSync(p, text));
put(path.join(plugin, ".claude-plugin", "plugin.json"), JSON.stringify({ name: "demo", version: "1.0.0", description: "A demo plugin." }));
put(path.join(plugin, "skills", "release-notes", "SKILL.md"), "---\nname: release-notes\ndescription: Write release notes from a list of changes.\n---\n\nGroup changes by Added, Fixed, Removed.\n");
fs.copyFileSync(fake, path.join(plugin, "server.mjs"));
put(path.join(plugin, ".mcp.json"), JSON.stringify({ mcpServers: { helper: { command: "node", args: ["${CLAUDE_PLUGIN_ROOT}/server.mjs"] } } }));

// The fixture model: the first message of a turn calls the tool the user names, then it answers.
const requests = [];
const DRAFT = { name: "weekly-review", description: "Use when reviewing the week's notes.", body: "1. Read the notes.\n2. List what is done and what is next." };
const server = http.createServer(async (req, res) => {
  let body = "";
  for await (const b of req) body += b;
  const request = JSON.parse(body || "{}");
  requests.push(request);
  const messages = request.messages ?? [];
  if (!request.stream) {
    const drafting = JSON.stringify(messages).includes("weekly") || JSON.stringify(messages[0] ?? {}).toLowerCase().includes("skill");
    res.writeHead(200, { "Content-Type": "application/json" });
    return res.end(JSON.stringify({ choices: [{ message: { content: JSON.stringify(drafting ? DRAFT : {}) }, finish_reason: "stop" }] }));
  }
  res.writeHead(200, { "Content-Type": "text/event-stream" });
  const send = (delta, finish = null) => res.write(`data: ${JSON.stringify({ choices: [{ delta, finish_reason: finish }] })}\n\n`);
  const last = messages[messages.length - 1] ?? {};
  const asked = typeof last.content === "string" ? last.content : JSON.stringify(last.content ?? "");
  const tool = (request.tools ?? []).map((t) => t.function?.name).find((n) => n && last.role === "user" && asked.includes(n.split("__").pop()));
  if (tool) {
    const args = tool.endsWith("echo") ? { text: "weekly notes" } : {};
    send({ tool_calls: [{ index: 0, id: `call_${requests.length}`, type: "function", function: { name: tool, arguments: JSON.stringify(args) } }] });
    return res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "tool_calls" }], usage: { prompt_tokens: 100, completion_tokens: 10 } })}\n\ndata: [DONE]\n\n`);
  }
  const reply = last.role === "tool" ? `The tool said: ${String(last.content).slice(0, 80)}` : "Your plan has one item: record the demo video.";
  send({ content: reply });
  res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { prompt_tokens: 100, completion_tokens: 20 } })}\n\ndata: [DONE]\n\n`);
});

const results = [];
const check = async (name, run) => {
  await run();
  results.push(name);
  console.log(`ok - ${name}`);
};
const shot = async (page, name) => {
  await page.mouse.move(600, 600);
  await page.waitForTimeout(300);
  await page.screenshot({ path: path.join(out, `${name}.png`) });
};

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_FIXTURE_ENDPOINT: `http://127.0.0.1:${server.address().port}/v1` } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const until = async (what, test, ms = 30000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await test()) return;
      await page.waitForTimeout(300);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  const tools = async () => {
    await page.locator(".rail .item").nth(2).click();
    await page.locator(".inner h2", { hasText: "Connections" }).waitFor();
  };
  const section = async (i) => {
    await page.locator(".sections button").nth(i).click();
    await page.waitForTimeout(400);
  };
  const serverRow = (name) => page.locator(".server", { has: page.locator(".head b", { hasText: new RegExp(`^${name}$`) }) });
  let replies = 0;
  const say = async (text) => {
    await page.locator(".rail .item").nth(0).click();
    await page.locator(".conversation").waitFor();
    replies = await page.locator(".turn .reply").count();
    await page.locator("textarea").fill(text);
    await page.locator(".send:not([disabled])").waitFor({ timeout: 10000 });
    await page.keyboard.press("Enter");
  };
  // A turn is over once its reply is there and the stop button has gone.
  const settled = async () => {
    await until("the reply", async () => (await page.locator(".turn .reply").count()) > replies, 60000);
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 60000 });
  };
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("setSettings", { model: "fixture::fixture", reasoning: "auto", background_models: true, theme: "light", permission_mode: "secure" });
    await page.reload();
    await page.locator(".conversation").waitFor();
    await say("What is in my plan?");
    await settled();

    await check("a catalog server is added from its row, with its folder", async () => {
      await tools();
      const row = page.locator(".line", { has: page.locator("b", { hasText: /^Files$/ }) });
      await row.locator("input.folder").fill(notes);
      await row.locator("button", { hasText: "Add" }).click();
      await serverRow("filesystem").waitFor({ timeout: 10000 });
      await serverRow("filesystem").locator(".reading", { hasText: /tools$/ }).waitFor({ timeout: 120000 });
    });

    await check("a custom server is saved from the form and comes up with its tools", async () => {
      await page.locator("button", { hasText: "Add your own server" }).click();
      await page.getByPlaceholder("Name", { exact: true }).fill("fake");
      await page.getByPlaceholder("Command, e.g. npx").fill("node");
      await page.getByPlaceholder("Arguments", { exact: true }).fill(fake);
      await page.getByPlaceholder("Secret name (optional)").fill("FAKE_TOKEN");
      await page.getByPlaceholder("Value, kept on this computer").fill("fixture-only-value");
      await page.locator("form.custom button", { hasText: "Save" }).click();
      await serverRow("fake").locator(".reading", { hasText: "7 tools" }).waitFor({ timeout: 20000 });
      const o = await core("mcpServers");
      assert.deepEqual(o.servers.find((s) => s.name === "fake").secrets, ["FAKE_TOKEN"]);
    });

    await check("rules are set by clicking, per tool and per server", async () => {
      const row = serverRow("fake");
      await row.locator(".head").click();
      await row.locator(".tool", { hasText: "delete_note" }).locator("button", { hasText: "Block" }).click();
      await row.locator(".tool.all button", { hasText: "Ask" }).click();
      await until("rules saved", async () => {
        const rules = (await core("mcpServers")).rules;
        return rules.some((r) => r.scope === "mcp__fake__delete_note" && r.rule === "block") && rules.some((r) => r.scope === "server:fake" && r.rule === "ask");
      });
      await shot(page, "connections-rules-light");
      await row.locator(".tool.all button", { hasText: "Mode" }).click();
      await until("server rule cleared", async () => !(await core("mcpServers")).rules.some((r) => r.scope === "server:fake"));
    });

    await check("the switch turns a server off and on, keeping its secret and rules", async () => {
      const sw = serverRow("fake").getByRole("switch");
      await sw.click();
      const state = async () => (await core("mcpServers")).status.find((s) => s.name === "fake")?.state;
      await serverRow("fake").locator(".reading", { hasText: /^off$/ }).waitFor({ timeout: 10000 });
      assert.equal(await state(), "off");
      await sw.click();
      await until("back up", async () => (await state()) === "ready", 20000);
      await serverRow("fake").locator(".reading", { hasText: "7 tools" }).waitFor({ timeout: 10000 });
      const o = await core("mcpServers");
      assert.deepEqual(o.servers.find((s) => s.name === "fake").secrets, ["FAKE_TOKEN"]);
      assert.ok(o.rules.some((r) => r.scope === "mcp__fake__delete_note" && r.rule === "block"));
    });

    await check("a tool call asks on the approval card and runs once allowed", async () => {
      await say("Please run echo on my weekly notes.");
      const card = page.locator(".ask");
      await card.waitFor({ timeout: 30000 });
      await shot(page, "approval-light");
      await card.locator("button", { hasText: "Allow once" }).click();
      await settled();
      await page.locator(".turn .reply", { hasText: "echo: weekly notes" }).last().waitFor({ timeout: 10000 });
    });

    await check("a blocked tool is refused without asking", async () => {
      await say("Now run delete_note on everything.");
      await settled();
      assert.equal(await page.locator(".ask").count(), 0);
      const calls = await core("toolCalls", {});
      const blocked = calls.find((c) => c.tool === "delete_note");
      assert.equal(blocked?.decision, "blocked by rule", JSON.stringify(calls.map((c) => [c.tool, c.decision, c.ok])));
    });

    await check("removing a server takes it and its row away", async () => {
      await tools();
      const row = serverRow("filesystem");
      await row.locator(".head").click();
      await row.locator(".detail button", { hasText: "Remove" }).click();
      await serverRow("filesystem").waitFor({ state: "detached", timeout: 10000 });
      assert.ok(!(await core("mcpServers")).servers.some((s) => s.name === "filesystem"));
    });

    await check("a skill is drafted from the conversation and saved", async () => {
      await section(1);
      await page.locator("button", { hasText: "Draft a skill from this conversation" }).click();
      await page.getByLabel("Skill name").waitFor({ timeout: 30000 });
      assert.equal(await page.getByLabel("Skill name").inputValue(), "weekly-review");
      await shot(page, "skills-draft-light");
      await page.locator("button", { hasText: "Save skill" }).click();
      await page.locator(".line b", { hasText: "weekly-review" }).waitFor({ timeout: 10000 });
      assert.ok(fs.existsSync(path.join(data, "skills", "weekly-review", "SKILL.md")));
    });

    await check("a plugin is opened, reviewed, installed, switched off and removed", async () => {
      await page.getByPlaceholder(/Plugin folder/).fill(plugin);
      await page.locator("form.open button", { hasText: "Open" }).click();
      await page.locator(".preview", { hasText: "release-notes" }).waitFor({ timeout: 10000 });
      await shot(page, "plugin-preview-light");
      await page.locator(".preview button", { hasText: "Add plugin" }).click();
      const row = page.locator(".line", { has: page.locator("b", { hasText: "demo" }) });
      await row.waitFor({ timeout: 10000 });
      await until("plugin server up", async () => (await core("mcpServers")).status.some((s) => s.name.includes("helper") && s.state === "ready"));
      await row.getByRole("switch").click();
      await until("plugin off", async () => !(await core("plugins")).find((p) => p.name === "demo")?.enabled);
      await row.locator("button", { hasText: "Remove" }).click();
      await row.waitFor({ state: "detached", timeout: 10000 });
      assert.ok(!(await core("mcpServers")).servers.some((s) => s.name.includes("helper")));
    });

    await check("Activity finds a call by searching", async () => {
      await section(2);
      await page.getByPlaceholder("Search tools, servers, arguments or results").fill("weekly");
      await until("search applied", async () => (await page.locator(".call").count()) >= 1 && (await page.locator(".call", { hasText: "delete_note" }).count()) === 0);
      await page.locator(".call .head").first().click();
      await shot(page, "activity-search-light");
    });

    await check("the same screens read well in the dark theme", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
      await tools();
      await serverRow("fake").locator(".head").click();
      await shot(page, "connections-rules-dark");
      await section(1);
      await shot(page, "skills-dark");
      await section(2);
      await page.getByPlaceholder("Search tools, servers, arguments or results").fill("weekly");
      await page.waitForTimeout(600);
      await page.locator(".call .head").first().click();
      await shot(page, "activity-search-dark");
    });

    assert.deepEqual(errors, [], "no page errors");
    console.log(`passed ${results.length} checks; ${requests.length} fixture requests; screenshots in ${out}`);
  } catch (e) {
    await shot(page, "failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    process.exitCode = 1;
  } finally {
    fs.writeFileSync(path.join(out, "requests.json"), JSON.stringify(requests.map((r) => ({ stream: !!r.stream, tools: (r.tools ?? []).map((t) => t.function?.name), last: r.messages?.at(-1), first: JSON.stringify(r.messages?.[0] ?? {}).slice(0, 300) })), null, 1));
    await core("setSettings", { theme: "system" }).catch(() => {});
    await app.close().catch(() => {});
    server.close();
  }
})();
