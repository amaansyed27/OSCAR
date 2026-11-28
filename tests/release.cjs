// The release build: optimized executable, isolated data, one live free question, both
// themes, and the installer on disk. Usage: npm run build && node tests/release.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const exe = path.join(root, "target", "release", "oscar-desktop.exe");
const bundle = path.join(root, "target", "release", "bundle", "nsis");
const data = path.join(root, ".oscar", `release-${Date.now()}`);
const out = path.join(root, ".oscar", "release-evidence");
fs.mkdirSync(out, { recursive: true });
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-20b";

(async () => {
  assert(fs.existsSync(exe), "build first: npm run build");
  const version = require("../package.json").version;
  const installer = fs.readdirSync(bundle).find((f) => f.endsWith(`_${version}_x64-setup.exe`));
  assert(installer, `the NSIS installer for ${version} exists`);
  const app = await desktop.launch({ executablePath: exe, env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  const receipt = { installer, installerBytes: fs.statSync(path.join(bundle, installer)).size, exeBytes: fs.statSync(exe).size };
  try {
    await page.setViewportSize({ width: 1280, height: 800 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    assert.equal(await page.evaluate(() => typeof window.require), "undefined", "no Node in the window");
    assert(await page.evaluate(() => document.fonts.check("16px Neuhade")), "brand font loaded");
    const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
    await core("credentialAction", { id: "environment", free_account: true });
    await core("setSettings", { model, reasoning: "auto", theme: "light", search_mode: "off" });
    await page.reload();
    await page.locator(".conversation").waitFor();
    const started = Date.now();
    await page.locator("textarea").fill("Reply with one short sentence: the release build works.");
    await page.keyboard.press("Enter");
    await page.locator(".send.stop").waitFor({ state: "visible", timeout: 15000 }).catch(() => {});
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 120000 });
    const notice = await page.locator(".notice").innerText().catch(() => null);
    receipt.notice = notice;
    receipt.answer = await page.locator(".turn .reply").last().innerText().catch(() => "");
    receipt.seconds = (Date.now() - started) / 1000;
    assert(!notice || /rate limit/i.test(notice), `no failure other than a free limit: ${notice}`);
    await page.screenshot({ path: path.join(out, "release-light.png") });
    await core("setSettings", { theme: "dark" });
    await page.waitForFunction(() => document.documentElement.dataset.theme === "dark").catch(async () => (await page.reload(), page.locator(".conversation").waitFor()));
    await page.screenshot({ path: path.join(out, "release-dark.png") });
    await core("setSettings", { theme: "system" });
    receipt.pageErrors = errors;
    assert.equal(errors.length, 0, errors.join("\n"));
    console.log(JSON.stringify({ passed: true, ...receipt }, null, 2));
  } finally {
    fs.writeFileSync(path.join(out, "receipt.json"), JSON.stringify(receipt, null, 2));
    await app.close().catch(() => {});
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
