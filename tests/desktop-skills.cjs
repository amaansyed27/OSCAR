// Two real third-party SKILL.md skills used from live free-model turns in the real desktop app:
// internal-comms (instructions and an example file) and webapp-testing (a gated script, approved once).
// Usage: OSCAR_LIVE_SKILLS=<anthropics/skills>/skills OSCAR_MODEL=<provider::model> node tests/desktop-skills.cjs
const desktop = require("./desktop-driver.cjs");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `ui-skills-data-${Date.now()}`);
const out = path.join(root, ".oscar", "ui-skills");
const live = process.env.OSCAR_LIVE_SKILLS;
if (!live) throw new Error("Set OSCAR_LIVE_SKILLS to a folder holding internal-comms and webapp-testing.");
fs.mkdirSync(out, { recursive: true });
for (const name of ["internal-comms", "webapp-testing"]) fs.cpSync(path.join(live, name), path.join(data, "skills", name), { recursive: true });
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-20b";

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const log = [];
  const say = (x) => {
    log.push(x);
    console.log(JSON.stringify(x));
  };
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const turn = async (name, text, answer) => {
    const before = (await core("toolCalls", {})).length;
    await page.locator("textarea").fill(text);
    await page.keyboard.press("Enter");
    const cards = [];
    const deadline = Date.now() + 300000;
    await page.waitForTimeout(1500);
    while (Date.now() < deadline) {
      const card = page.locator(".ask[role=alertdialog]").first();
      if (await card.isVisible().catch(() => false)) {
        cards.push(await card.getAttribute("aria-label"));
        await page.mouse.move(1000, 300);
        await page.waitForTimeout(400);
        await card.locator("button", { hasText: answer }).click({ timeout: 10000 });
        await page.waitForTimeout(800);
        continue;
      }
      if (!(await page.locator(".send.stop").count())) break;
      await page.waitForTimeout(500);
    }
    const all = await core("toolCalls", {});
    const calls = all.slice(0, all.length - before).reverse().map((c) => ({ tool: c.tool, risk: c.risk, decision: c.decision || "ran", ok: c.ok }));
    const steps = await page.locator(".turn").last().locator(".steps, .activity").allInnerTexts().catch(() => []);
    const reply = (await page.locator(".turn .reply").last().innerText().catch(() => "")).slice(0, 300);
    say({ name, cards, calls, steps: steps.map((s) => s.replace(/\s+/g, " ").slice(0, 200)), reply });
    await page.mouse.move(600, 600);
    await page.screenshot({ path: path.join(out, `${name}.png`) });
    await page.waitForTimeout(8000);
  };
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("credentialAction", { id: "environment", free_account: true });
    await core("discoverModels", { provider: model.split("::")[0] });
    await core("toggleModel", { id: model, enabled: true });
    if (process.env.OSCAR_CONTEXT) await core("registerModel", { provider: model.split("::")[0], model: model.split("::")[1], context: Number(process.env.OSCAR_CONTEXT) });
    const checked = await core("checkModels", { provider: model.split("::")[0], force: false });
    say({ checked: checked.models.filter((m) => m.model === model).map((m) => m.status ?? m.chat ?? m) });
    await core("setSettings", { model, permission_mode: "ask", background_models: false, theme: "light" });
    say({ skills: (await core("skills")).map((s) => ({ name: s.name, source: s.source, problem: s.problem || null })) });
    await page.reload();
    await page.locator(".conversation").waitFor();
    await turn("skill-internal-comms", "Use the internal-comms skill to write a short 3P update for my team: progress is that MCP connections now work in all three permission modes; plans are automations next week; problems: free-tier rate limits.", "Allow once");
    await turn("skill-webapp-testing", "Use the webapp-testing skill: run its with_server.py script with --help and tell me what options it takes.", "Allow once");
  } finally {
    fs.writeFileSync(path.join(out, "log.json"), JSON.stringify(log, null, 2));
    await app.close().catch((e) => console.log(e.message));
  }
})();
