// Connections, skills and tools in the real desktop app: a real MCP server, real third-party skills, live free-model
// turns that ask for approval (one allowed, one denied), then Accounts, Skills, Activity and Usage in
// both themes. Isolated data under .oscar/. Screenshots go to .oscar/ui-tools/.
// Usage: OSCAR_LIVE_SKILLS=<anthropics/skills>/skills node tests/desktop-tools.cjs
//        (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `ui-tools-data-${Date.now()}`);
const notes = path.join(data, "notes");
const out = path.join(root, ".oscar", "ui-tools");
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(notes, { recursive: true });
fs.writeFileSync(path.join(notes, "plan.md"), "# Demo plan\n\n- Record the demo video\n- Finish the pitch slides\n");
const live = process.env.OSCAR_LIVE_SKILLS;
for (const name of ["internal-comms", "webapp-testing"]) {
  if (live) fs.cpSync(path.join(live, name), path.join(data, "skills", name), { recursive: true });
}
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-120b";
// The rail opens under a resting pointer; park it over the content before each shot.
const shot = async (page, name) => {
  await page.mouse.move(600, 600);
  await page.waitForTimeout(300);
  await page.screenshot({ path: path.join(out, `${name}.png`) });
};

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const log = [];
  page.on("pageerror", (e) => log.push(`page error: ${e.message}`));
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const theme = async (t) => {
    await core("setSettings", { theme: t });
    await page.reload();
    await page.locator(".shell").waitFor();
    await page.waitForFunction((t) => document.documentElement.dataset.theme === t, t);
  };
  const ask = async (text, answer) => {
    await page.locator("textarea").fill(text);
    await page.keyboard.press("Enter");
    const card = page.locator(".ask");
    const appeared = await card.waitFor({ timeout: 120000 }).then(() => true).catch(() => false);
    log.push({ text, approvalShown: appeared });
    if (appeared) {
      await page.waitForTimeout(700);
      await shot(page, `approval-${await page.evaluate(() => document.documentElement.dataset.theme)}`);
      await card.locator("button", { hasText: answer }).click();
    }
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 180000 });
    log.push({ reply: (await page.locator(".turn .reply").last().innerText().catch(() => "")).slice(0, 300) });
    await page.waitForTimeout(2000);
  };
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("credentialAction", { id: "environment", free_account: true });
    await core("setSettings", { model, reasoning: "low", permission_mode: "ask" });
    await core("addConnector", { id: "filesystem", name: "filesystem", folder: notes });
    for (let i = 0; i < 60; i++) {
      const o = await core("mcpServers");
      if (o.status.some((s) => s.state === "ready" || s.state === "failed")) {
        log.push({ servers: o.status.map((s) => ({ name: s.name, state: s.state, tools: s.tools.length, problem: s.problem })) });
        break;
      }
      await page.waitForTimeout(1000);
    }
    log.push({ skills: (await core("skills")).map((s) => ({ name: s.name, source: s.source, problem: s.problem })) });
    await page.reload();
    await theme("light");
    await page.locator(".conversation").waitFor();

    await ask(`Using your filesystem tools, create checklist.md in ${notes} with three short items for a hackathon demo.`, "Allow once");
    // Free accounts limit tokens per minute; let the window pass before the next live turn.
    await page.waitForTimeout(65000);
    await theme("dark");
    await ask(`Now overwrite plan.md in ${notes} with a single line: "cancelled".`, "Deny");
    log.push({ planUnchanged: fs.readFileSync(path.join(notes, "plan.md"), "utf8").includes("Record the demo video"), checklistWritten: fs.existsSync(path.join(notes, "checklist.md")) });
    await shot(page, "conversation-after-dark");

    for (const t of ["light", "dark"]) {
      await theme(t);
      await page.locator(".rail .item:has(> .label:text-is(\"Settings\"))").click();
      await page.locator(".sections button", { hasText: "Accounts" }).first().click();
      await page.locator(".inner h2", { hasText: "Accounts" }).waitFor();
      await shot(page, `tools-connections-top-${t}`);
      await page.locator(".acc button", { hasText: "Manage" }).first().click();
      await page.waitForTimeout(500);
      await shot(page, `tools-connections-${t}`);
      await page.locator(".sections button", { hasText: "Skills and plugins" }).click();
      await page.waitForTimeout(600);
      await shot(page, `tools-skills-${t}`);
      await page.locator(".sections button", { hasText: "Activity" }).click();
      await page.locator(".call .head").first().waitFor({ timeout: 5000 }).catch(() => {});
      await page.locator(".call .head").first().click().catch(() => {});
      await page.waitForTimeout(500);
      await shot(page, `tools-activity-${t}`);
      await page.locator(".sections button", { hasText: "Usage" }).click();
      await page.waitForTimeout(1200);
      await shot(page, `settings-usage-${t}`);
      await page.locator(".rail .item:has(> .label:text-is(\"Conversation\"))").click();
    }
    await theme("light");
    await page.setViewportSize({ width: 760, height: 720 }).catch(() => {});
    await page.locator(".rail .item:has(> .label:text-is(\"Settings\"))").click();
    await page.locator(".sections button", { hasText: "Accounts" }).first().click();
    await page.waitForTimeout(600);
    await shot(page, "tools-connections-narrow-light");
    await page.locator(".sections button", { hasText: "Usage" }).click();
    await page.waitForTimeout(800);
    await shot(page, "settings-usage-narrow-light");
    log.push({ calls: (await core("toolCalls", {})).map((c) => ({ server: c.server, tool: c.tool, risk: c.risk, decision: c.decision, ok: c.ok })) });
    await core("setSettings", { theme: "system" });
  } finally {
    fs.writeFileSync(path.join(out, "log.json"), JSON.stringify(log, null, 2));
    console.log(JSON.stringify(log, null, 2));
    await app.close().catch((e) => console.log(e.message));
  }
})();
