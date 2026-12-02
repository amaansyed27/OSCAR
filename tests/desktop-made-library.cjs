// The Made library in the real window, on real made things: tests/made-library-data.py copies
// the decks and documents earlier live runs made into a fresh data folder in the old layout;
// opening Made files them (names, shelves, earlier versions). Then an item is opened in the
// sheet and Show in folder is clicked; the Explorer window is checked from Windows' side and
// closed again. Screenshots in both themes go to .oscar/evidence/slice07/made-library/final/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-made-library.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `made-library-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice07", "made-library", "final");
fs.mkdirSync(out, { recursive: true });
execFileSync("python", [path.join(__dirname, "made-library-data.py"), data], { stdio: "inherit" });
const creations = path.join(data, "OSCAR folder", "Creations");

const results = [];
const check = async (name, run) => {
  await run();
  results.push(name);
  console.log(`ok - ${name}`);
};
const ps = (script) => execFileSync("powershell", ["-NoProfile", "-Command", `${script}; exit 0`], { encoding: "utf8" }).trim();
const explorerAt = () => ps("(New-Object -ComObject Shell.Application).Windows() | % { $_.Document.Folder.Self.Path }").split(/\s*\n/).filter(Boolean);
const tree = (dir, at = "") =>
  fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? tree(path.join(dir, e.name), `${at}${e.name}/`) : [`${at}${e.name}`]));

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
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
  const shot = async (name) => {
    await page.mouse.move(1270, 710);
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(out, `${name}.png`) });
  };
  // Every cover is a loaded page or image, or the thing's own first lines.
  const covers = async () =>
    until("the covers", () => page.locator(".made .face").evaluateAll((faces) => faces.every((f) => f.querySelector(".lines") || [...f.querySelectorAll("img")].some((i) => i.complete && i.naturalWidth > 0))));
  const open = async () => {
    await page.reload();
    await page.locator("nav.rail").waitFor();
    await page.locator('.rail [data-place="Made"] >> visible=true').click();
    await page.locator("main.made").waitFor();
    await covers();
  };
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("setSettings", { background_models: false, theme: "light" });

    await check("the rail has Made with a live reading", async () => {
      await page.reload();
      await until("the reading", async () => /Made\W*15/.test(await page.locator('.rail [data-place="Made"] >> visible=true').getAttribute("aria-label")));
    });

    await check("opening Made files the old layout: human names, shelves by kind, no number soup", async () => {
      await open();
      const made = await core("made");
      const names = made.map((a) => a.name);
      console.log(`    ${names.join(" | ")}`);
      const keys = made.map((a) => `${a.kind}/${a.name.toLowerCase()}`);
      assert.equal(new Set(keys).size, keys.length, "every name is distinct on its shelf");
      assert.ok(names.every((n) => !/\(\d+\)|-{1}[A-Z]|^Run \d/.test(n)), "no slugs, \"(2)\" or \"Run <date>\"");
      const files = tree(creations);
      fs.writeFileSync(path.join(out, "creations-after.txt"), files.join("\n") + "\n");
      assert.ok(files.every((f) => /^(Decks|Documents|From code)\//.test(f)), `everything on a shelf: ${files.filter((f) => !/^(Decks|Documents|From code)\//.test(f))}`);
      assert.ok(files.some((f) => /\/Earlier versions\/v1\//.test(f)), "earlier versions sit together beside the newest");
      assert.ok(!files.some((f) => /\(\d\)\./.test(f)), "no \"(2)\" copies left");
    });

    for (const theme of ["light", "dark"]) {
      await core("setSettings", { theme });
      await open();
      await page.waitForFunction((t) => document.documentElement.dataset.theme === t, theme);
      await shot(`made-${theme}`);
      await page.locator(".body").evaluate((b) => b.scrollTo(0, b.scrollHeight));
      await shot(`made-${theme}-end`);
    }
    await core("setSettings", { theme: "light" });

    await check("an item opens in the sheet beside Made; Show in folder shows its place in Creations", async () => {
      await open();
      const deck = page.locator(".thing", { has: page.locator(".paper.stack.deck") }).first();
      const name = await deck.locator(".name").innerText();
      await deck.click();
      const sheet = page.locator("aside.sheet");
      await sheet.locator(".title b", { hasText: name }).waitFor();
      await covers();
      await until("the page", async () => (await sheet.locator("img.page").count()) > 0);
      await shot("made-open-light");
      const before = explorerAt();
      await sheet.getByRole("button", { name: "Show in folder" }).click();
      let shown = [];
      await until("an Explorer window", async () => (shown = explorerAt().filter((f) => !before.includes(f))).length > 0, 20000);
      const want = path.join(creations, "Decks", name);
      for (const f of shown) ps(`(New-Object -ComObject Shell.Application).Windows() | ? { $_.Document.Folder.Self.Path -eq '${f.replaceAll("'", "''")}' } | % { $_.Quit() }`);
      assert.ok(shown.some((f) => f.toLowerCase() === want.toLowerCase()), `Explorer showed ${shown}, wanted ${want}`);
      console.log(`    Explorer showed ${shown.join(", ")} (closed again)`);
    });

    await check("a rename from the sheet renames the folder and the files", async () => {
      const sheet = page.locator("aside.sheet");
      const from = await sheet.locator(".title b").innerText();
      await sheet.locator(".title b").click();
      const input = sheet.locator(".title input");
      await input.fill("Exam sleep plan");
      await input.press("Enter");
      await sheet.locator(".title b", { hasText: "Exam sleep plan" }).waitFor();
      const dir = path.join(creations, "Decks", "Exam sleep plan");
      assert.ok(fs.existsSync(path.join(dir, "Exam sleep plan.pptx")), "the newest file carries the new name");
      assert.ok(!fs.existsSync(path.join(creations, "Decks", from)), "the old folder is gone");
      assert.ok(tree(dir).some((f) => /^Earlier versions\/v1\/Exam sleep plan\./.test(f)), "earlier versions follow");
      await page.locator(".made .thing .name", { hasText: "Exam sleep plan" }).waitFor();
    });
    // The day is said, not only the time.
    assert.ok((await page.locator(".made .meta").allInnerTexts()).every((t) => /^(Today|Yesterday) \d\d:\d\d$|^\d{1,2} \w{3}/.test(t)), "every date says its day");
    assert.deepEqual(errors, []);
    console.log(`\n${results.length} checks passed. Data: ${data}\nShots: ${out}`);
  } catch (e) {
    await shot("failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    process.exitCode = 1;
  } finally {
    await core("setSettings", { theme: "system" }).catch(() => {});
    await app.close().catch(() => {});
  }
})();
