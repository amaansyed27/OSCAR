// A real conversation in the desktop app: the Rust core, live free models, an isolated data
// folder under .oscar/. Screenshots in both themes at 1280×800 go to .oscar/ui-real/.
// Usage: node tests/desktop-chat.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = process.env.OSCAR_TEST_DATA || path.join(root, ".oscar", `ui-real-data-${Date.now()}`);
const out = path.join(root, ".oscar", "ui-real");
fs.mkdirSync(out, { recursive: true });
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-120b";
const questions = [
  "Hi! I'm Amaan. My Kochi flight is on 16 December, IndiGo 6E-532, seat 21A. Please remember that.",
  "Compare three ways to back up a thesis folder on Windows: OneDrive, an external SSD with File History, and a git repo. Use a table with cost, effort and what each protects against.",
  "When is my Kochi flight, and what seat did I pick?",
];

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const log = [];
  page.on("pageerror", (e) => log.push(`page error: ${e.message}`));
  try {
    await page.setViewportSize({ width: 1280, height: 800 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
    // The owner's keys are free accounts; a fresh data folder needs telling once.
    await core("credentialAction", { id: "environment", free_account: true });
    await core("setSettings", { model, reasoning: "low", theme: "light" });
    await page.reload();
    await page.locator(".conversation").waitFor();
    await page.screenshot({ path: path.join(out, "empty-light.png") });
    for (const q of questions) {
      await page.locator("textarea").fill(q);
      await page.keyboard.press("Enter");
      await page.locator(".send.stop").waitFor({ state: "visible", timeout: 15000 }).catch(() => {});
      if (q === questions[1]) {
        await page.waitForTimeout(2500);
        await page.screenshot({ path: path.join(out, "streaming-light.png") });
      }
      await page.locator(".send.stop").waitFor({ state: "detached", timeout: 180000 });
      const notice = await page.locator(".notice").textContent().catch(() => null);
      const answer = await page.locator(".turn .reply").last().innerText().catch(() => "");
      log.push({ q, notice, answer: answer.slice(0, 400) });
      if (notice) break;
      await page.waitForTimeout(1500);
    }
    // Switch models mid-conversation; memory must carry over.
    const second = process.env.OSCAR_SECOND || "nvidia::mistralai/mistral-large-4-1t-a52b";
    const provider = second.split("::")[0];
    log.push({ discovered: await core("discoverModels", { provider }).catch((e) => String(e)) });
    log.push({ switched: await core("setSettings", { model: second }).then(() => second).catch((e) => String(e)) });
    await page.reload();
    await page.locator(".conversation").waitFor();
    await page.locator("textarea").fill("Which airline am I flying with to Kochi?");
    await page.keyboard.press("Enter");
    await page.locator(".send.stop").waitFor({ state: "visible", timeout: 15000 }).catch(() => {});
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 180000 });
    log.push({
      q: "after switch",
      notice: await page.locator(".notice").textContent().catch(() => null),
      answer: (await page.locator(".turn .reply").last().innerText().catch(() => "")).slice(0, 300),
      model: await page.locator(".turn .meta .mono").last().innerText().catch(() => ""),
    });
    await page.waitForTimeout(1200);
    await page.screenshot({ path: path.join(out, "chat-light.png") });
    await page.locator(".rail .item:has(> .label:text-is(\"Memories\"))").click();
    await page.waitForTimeout(800);
    await page.screenshot({ path: path.join(out, "memories-light.png") });
    await page.locator(".rail .item:has(> .label:text-is(\"Settings\"))").click();
    await page.locator(".sections button", { hasText: "Providers" }).click();
    await page.waitForTimeout(600);
    await page.screenshot({ path: path.join(out, "settings-providers-light.png") });
    await page.locator(".sections button", { hasText: "Models" }).click();
    await page.waitForTimeout(600);
    await page.screenshot({ path: path.join(out, "settings-models-light.png") });
    await page.locator(".rail .item:has(> .label:text-is(\"Conversation\"))").click();
    await core("setSettings", { theme: "dark" });
    await page.reload();
    await page.locator(".conversation").waitFor();
    await page.waitForTimeout(1500);
    await page.screenshot({ path: path.join(out, "chat-dark.png") });
    await page.locator(".stream").evaluate((e) => e.scrollTo({ top: 0 }));
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(out, "chat-top-dark.png") });
    await core("setSettings", { theme: "system" });
  } finally {
    fs.writeFileSync(path.join(out, "log.json"), JSON.stringify(log, null, 2));
    console.log(JSON.stringify(log, null, 2));
    await app.close().catch((e) => console.log(e.message));
  }
})();
