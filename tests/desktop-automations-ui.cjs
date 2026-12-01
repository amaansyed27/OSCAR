// The Automations screens driven by clicks, with no live models: a local fixture model, the fake
// MCP server and an isolated data folder. Covers making an automation from the chat card, editing
// it, running it now, its thread and the item in the conversation, pausing and resuming, a low
// free pool pausing it, an unattended change held until it is approved, telling OSCAR one in
// words, and a reply on its page that stays out of the main chat, with screenshots in both themes
// in .oscar/ui-automations-ui/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-automations-ui.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `automations-ui-${Date.now()}`);
const out = path.join(root, ".oscar", "ui-automations-ui");
const fake = path.join(root, "crates", "oscar-core", "tests", "fixtures", "fake_mcp.mjs");
const fakeLog = path.join(data, "fake.log");
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(data, { recursive: true });

// The fixture model. In chat, "every weekday" proposes an automation; in an unattended run,
// instructions that mention a note delete it; anything else answers in words. Every reply carries
// Groq-style quota headers so the free pool has a measured figure the test can move.
const requests = [];
const quota = { left: 95, limit: 100 };
const PROPOSAL = { name: "Weekday notes", instructions: "Tell me what is due this week.", kind: "schedule", cron: "0 8 * * 1-5", notify: "problems", missed: "once" };
const server = http.createServer(async (req, res) => {
  let body = "";
  for await (const b of req) body += b;
  const request = JSON.parse(body || "{}");
  requests.push(request);
  const messages = request.messages ?? [];
  const headers = { "x-ratelimit-remaining-requests": String(quota.left), "x-ratelimit-limit-requests": String(quota.limit), "x-ratelimit-reset-requests": "6h" };
  if (!request.stream) {
    res.writeHead(200, { ...headers, "Content-Type": "application/json" });
    // "Tell OSCAR": one question first, then the draft once it is answered.
    const asked = JSON.stringify(messages);
    const told = asked.includes("Turn what the owner wants OSCAR to do on its own");
    const content = told
      ? JSON.stringify({ name: "Morning plan", instructions: "Tell me what is due today.", kind: "schedule", cron: "0 9 * * *", question: asked.includes("Which list") ? null : "Which list?", options: ["Work", "Home"] })
      : "{}";
    return res.end(JSON.stringify({ choices: [{ message: { content }, finish_reason: "stop" }] }));
  }
  res.writeHead(200, { ...headers, "Content-Type": "text/event-stream" });
  const send = (delta) => res.write(`data: ${JSON.stringify({ choices: [{ delta, finish_reason: null }] })}\n\n`);
  const end = (finish) => res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: finish }], usage: { prompt_tokens: 100, completion_tokens: 12 } })}\n\ndata: [DONE]\n\n`);
  const all = JSON.stringify(messages);
  const unattended = all.includes("running an automation");
  const last = messages[messages.length - 1] ?? {};
  const names = (request.tools ?? []).map((t) => t.function?.name);
  const call = (name, args) => {
    send({ tool_calls: [{ index: 0, id: `call_${requests.length}`, type: "function", function: { name, arguments: JSON.stringify(args) } }] });
    end("tool_calls");
  };
  if (last.role === "user" && !unattended && all.includes("every weekday") && names.includes("propose_automation")) return call("propose_automation", PROPOSAL);
  // Like a real model under lazy loading: pick the held server first, then use its tool once.
  const deleted = messages.some((m) => (m.tool_calls ?? []).some((c) => c.function?.name === "mcp__fake__delete_note"));
  if (unattended && all.includes("old note") && !deleted && names.includes("mcp__fake__delete_note")) return call("mcp__fake__delete_note", { name: "old" });
  if (last.role === "user" && unattended && all.includes("old note") && names.includes("more_tools")) return call("more_tools", { server: "fake" });
  const reply = last.role === "tool" ? (unattended ? `Done. The tool said: ${String(last.content).slice(0, 60)}` : "I've put a card above; nothing runs until you create it.") : unattended ? "Due this week: the related-work chapter on Friday." : "Noted.";
  send({ content: reply });
  end("stop");
});

const results = [];
const check = async (name, run) => {
  await run();
  results.push(name);
  console.log(`ok - ${name}`);
};
const shot = async (page, name) => {
  await page.mouse.move(900, 650);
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
  const rail = (label) => page.locator(`.rail .item:has(> .label:text-is("${label}"))`).click();
  const automations = async () => {
    await rail("Automations");
    // The list's title opens the overview; with none yet there is no list at all.
    if (await page.locator(".sections .home").count()) await page.locator(".sections .home").click();
    await page.locator("form.tell input").waitFor();
  };
  const open = async (name) => {
    await page.locator(".sections button", { hasText: name }).first().click();
    await page.locator(".inner h2", { hasText: name }).waitFor();
  };
  let replies = 0;
  const say = async (text) => {
    await rail("Conversation");
    await page.locator(".conversation").waitFor();
    replies = await page.locator(".turn .reply").count();
    await page.locator("textarea").fill(text);
    await page.locator(".send:not([disabled])").waitFor({ timeout: 10000 });
    await page.keyboard.press("Enter");
    await until("the reply", async () => (await page.locator(".turn .reply").count()) > replies, 60000);
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 60000 });
  };
  const list = async () => (await core("automations")).automations ?? (await core("automations"));
  const find = async (name) => (await list()).find((a) => a.name === name);
  const runs = async (id) => core("automationRuns", { automation: id, limit: 20 });
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("setSettings", { model: "fixture::fixture", reasoning: "auto", background_models: true, theme: "light", permission_mode: "secure" });
    await core("saveMcpServer", { server: { name: "fake", transport: { kind: "stdio", command: "node", args: [fake], env: { FAKE_LOG: fakeLog } }, timeoutSeconds: 10 }, secrets: [] });
    await page.reload();
    await page.locator(".conversation").waitFor();

    await check("the empty screen says how to make one and that runs need OSCAR running", async () => {
      await automations();
      await page.locator(".day .moment", { hasText: "Plan my day" }).waitFor({ timeout: 20000 });
      assert.equal(await page.locator("nav.sections").count(), 0, "no list column while empty");
      await page.locator(".lede", { hasText: "while OSCAR is open on this PC" }).waitFor();
      await page.locator("form.tell input").waitFor();
      await shot(page, "empty-light");
    });

    await check("asking in chat shows a card and creates nothing until Create", async () => {
      await say("every weekday at 8, tell me what is due this week");
      const card = page.locator('.card[aria-label="Proposed automation: Weekday notes"]');
      await card.waitFor({ timeout: 15000 });
      assert.equal((await list()).length, 0, "nothing exists before the owner confirms");
      const text = await card.innerText();
      assert.match(text, /0 8 \* \* 1-5|Weekdays at 08:00/);
      assert.match(text, /only while OSCAR is running on this PC/);
      await shot(page, "proposal-light");
      await card.getByRole("button", { name: "Create" }).click();
      await card.locator(".done", { hasText: "Created" }).waitFor();
      assert.equal((await list()).length, 1);
      await card.getByRole("button", { name: "Open in Automations" }).click();
      await page.locator(".inner h2", { hasText: "Weekday notes" }).waitFor();
    });

    await check("editing renames it and changes its schedule", async () => {
      await page.getByRole("button", { name: "Advanced", exact: true }).click();
      await page.getByRole("button", { name: "Edit everything" }).click();
      await page.getByLabel("Name").fill("Weekday brief");
      await page.getByLabel("Pattern (minute hour day month weekday)").fill("30 7 * * 1-5");
      await page.getByRole("button", { name: "Save changes" }).click();
      await page.locator(".inner h2", { hasText: "Weekday brief" }).waitFor();
      const a = await find("Weekday brief");
      assert.equal(a.trigger.cron, "30 7 * * 1-5");
      if (!(await page.locator(".facts").count())) await page.getByRole("button", { name: "Advanced", exact: true }).click();
      await page.locator(".facts", { hasText: "07:30" }).waitFor();
    });

    let id;
    await check("run now adds a run to its history and an item to the conversation", async () => {
      id = (await find("Weekday brief")).id;
      await page.getByRole("button", { name: "Run now" }).click();
      await until("the run to finish", async () => (await runs(id)).some((r) => r.status === "done"), 60000);
      const run = page.locator(".msg.run", { hasText: "related-work chapter" }).first();
      await run.waitFor();
      await run.locator(".meta").click();
      await run.locator("dl", { hasText: "Requests" }).waitFor();
      await shot(page, "history-light");
      await rail("Conversation");
      const item = page.locator(".initiated", { hasText: "related-work chapter" });
      await item.waitFor();
      await item.getByRole("button", { name: "Open the run" }).click();
      await page.locator(".inner h2", { hasText: "Weekday brief" }).waitFor();
    });

    await check("pause and resume change its state", async () => {
      await page.getByRole("button", { name: "Pause" }).click();
      await page.locator(".play .paused", { hasText: "Paused by you" }).waitFor();
      assert.equal((await find("Weekday brief")).state, "paused");
      await page.getByRole("button", { name: "Resume" }).click();
      await page.locator(".play .quiet", { hasText: "Next:" }).waitFor();
    });

    await check("a nearly empty free pool pauses it and says why", async () => {
      quota.left = 3;
      await say("hello"); // a reply records the provider's new figure
      await automations();
      await open("Weekday brief");
      await page.getByRole("button", { name: "Run now" }).click();
      await page.locator(".play .paused", { hasText: "free pool is nearly used up" }).waitFor({ timeout: 20000 });
      const r = (await runs(id))[0];
      assert.equal(r.status, "skipped");
      assert.match(r.error, /free pool/);
      await shot(page, "pool-paused-light");
      await rail("Settings");
      await page.locator(".sections button", { hasText: "Usage" }).click();
      await page.locator(".stack.low .v b", { hasText: "3%" }).waitFor();
      await page.locator(".say.low", { hasText: "Running low" }).waitFor();
      quota.left = 95;
      await say("hello again");
      await automations();
      await open("Weekday brief");
      await page.getByRole("button", { name: "Resume" }).click();
      await page.locator(".play .quiet", { hasText: "Next:" }).waitFor();
    });

    await check("an unattended change waits for approval and runs only once allowed", async () => {
      const saved = await core("saveAutomation", { draft: { name: "Tidy notes", instructions: "Delete the old note.", trigger: { kind: "schedule", cron: "0 9 * * *" }, zone: (await find("Weekday brief")).zone, grants: [], budget: { steps: 4, seconds: 300, tokens: 40000, cost: 0, runsPerDay: 24 }, notify: "problems", missed: "skip" } });
      await page.reload(); // made through the core, not the screen
      await page.locator(".conversation").waitFor();
      await automations();
      await open("Tidy notes");
      await page.getByRole("button", { name: "Run now" }).click();
      const ask = page.locator('[role="alertdialog"]');
      await ask.waitFor({ timeout: 30000 });
      assert.match(await ask.innerText(), /delete_note/);
      const log = () => (fs.existsSync(fakeLog) ? fs.readFileSync(fakeLog, "utf8") : "");
      assert.ok(!log().includes("deleted"), "nothing reaches the server before the owner answers");
      await page.locator(".play .quiet", { hasText: "Waiting for your OK" }).waitFor();
      await shot(page, "approval-light");
      await ask.getByRole("button", { name: "Allow once" }).click();
      const sid = saved.id ?? saved.automation?.id ?? (await find("Tidy notes")).id;
      await until("the run to finish", async () => (await runs(sid)).some((r) => r.status === "done"), 60000);
      assert.ok(log().includes("deleted"), "the allowed call reached the server");
      const calls = await core("toolCalls");
      const mine = calls.filter((c) => String(c.origin).startsWith(`automation:${sid}:`));
      assert.equal(mine.length, 1);
      assert.match(mine[0].decision, /once|allowed/i);
      assert.deepEqual((await find("Tidy notes")).grants, [], "allow once grants nothing for later runs");
    });

    await check("telling OSCAR in words plays a sentence, asks once, and saves only on Save it", async () => {
      await automations();
      const before = (await list()).length;
      await page.locator("form.tell input").fill("every morning at 9, tell me what is due today");
      await page.locator("form.tell button", { hasText: "Draft" }).click();
      await page.locator(".back .q", { hasText: "Which list?" }).waitFor({ timeout: 30000 });
      assert.match(await page.locator(".back .play").innerText(), /Tell me what is due today/i);
      await page.locator(".back .q button", { hasText: "Work" }).click();
      await page.locator(".back .q").waitFor({ state: "detached", timeout: 30000 });
      assert.equal((await list()).length, before, "nothing exists before Save it");
      await shot(page, "tell-light");
      await page.locator(".back button", { hasText: "Save it" }).click();
      await until("saved", async () => !!(await find("Morning plan")));
      assert.equal((await find("Morning plan")).trigger.cron, "0 9 * * *");
      // The start-at-sign-in ask may show; the test never answers it, so the owner's setting is untouched.
      await page.locator(".shelf .row", { hasText: "Morning plan" }).waitFor();
    });

    await check("a reply on an automation's page answers there and stays out of the main chat", async () => {
      await rail("Conversation");
      await page.locator(".conversation").waitFor();
      const inChat = await page.locator(".turn").count();
      await automations();
      await open("Weekday brief");
      await page.getByLabel("Reply about Weekday brief").fill("Why did it skip earlier?");
      await page.keyboard.press("Enter");
      await page.locator(".thread .msg.me", { hasText: "Why did it skip earlier?" }).waitFor({ timeout: 10000 });
      await page.locator(".thread .msg.oscar:not(.live)", { hasText: "Noted." }).waitFor({ timeout: 30000 });
      await shot(page, "thread-reply-light");
      await rail("Conversation");
      await page.locator(".conversation").waitFor();
      await page.waitForTimeout(500);
      assert.equal(await page.locator(".turn").count(), inChat, "the reply is not in the main chat");
      assert.equal(await page.locator(".turn", { hasText: "Why did it skip earlier?" }).count(), 0);
    });

    await check("the same screens read well in the dark theme", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
      await automations();
      await shot(page, "overview-dark");
      await open("Weekday brief");
      await page.locator(".msg.run .meta").first().click();
      await shot(page, "history-dark");
      await automations();
      await page.getByRole("button", { name: "Make one by hand" }).click();
      await shot(page, "new-dark");
    });

    assert.deepEqual(errors, [], "no page errors");
    console.log(`passed ${results.length} checks; ${requests.length} fixture requests; screenshots in ${out}`);
  } catch (e) {
    await shot(page, "failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    process.exitCode = 1;
  } finally {
    await core("setSettings", { theme: "system" }).catch(() => {});
    await app.close().catch(() => {});
    server.close();
  }
})();
