// The real OSCAR Box moved from Settings → Storage, on the owner's real data: Move… on the box,
// the folder picked (OSCAR_TEST_PICK_FOLDER_FILE stands in for the dialog), the confirm, Move,
// the progress, the result. One leg per run: BOX_TO is where it goes, THEME the theme it is
// shot in (the other theme shoots the result too). The theme setting is put back afterwards.
// Back up ~/.oscar first, and leave other WSL distros and Docker stopped: WSL frees the disk
// only when its VM idles. Screenshots go to .oscar/evidence/slice07/box-move-ui/.
// Usage: BOX_TO=D:\OSCAR-box-test THEME=light node tests/desktop-box-move-real.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const to = process.env.BOX_TO;
const theme = process.env.THEME || "light";
if (!to) throw new Error("set BOX_TO");
const leg = /^c:/i.test(to) ? "to-c" : "to-d";
const out = path.join(__dirname, "..", ".oscar", "evidence", "slice07", "box-move-ui");
const pickFile = path.join(os.tmpdir(), `oscar-pick-${Date.now()}.txt`);
fs.writeFileSync(pickFile, to);
fs.mkdirSync(out, { recursive: true });

(async () => {
  const env = { ...process.env, OSCAR_TEST_PICK_FOLDER_FILE: pickFile };
  delete env.OSCAR_DATA_DIR;
  const app = await desktop.launch({ env });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const shot = async (name) => {
    await page.mouse.move(1270, 715);
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(out, `${leg}-${name}.png`) });
  };
  const place = () => page.locator(".places li").filter({ has: page.locator("b", { hasText: "OSCAR Box" }) });
  let was = null;
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    was = (await core("settings")).theme;
    const before = await core("storage");
    console.log(`box at ${before.box.path} (${before.box.bytes} B), version ${before.box.status.version}`);
    const open = async (t) => {
      await core("setSettings", { theme: t });
      await page.reload();
      await page.waitForFunction((x) => document.documentElement.dataset.theme === x, t);
      await page.locator('.rail [data-place="Settings"] >> visible=true').click();
      await page.locator(".sections button", { hasText: "Storage" }).click();
      await place().waitFor({ timeout: 60000 });
      await page.waitForTimeout(400);
    };
    await open(theme);
    await place().getByRole("button", { name: "Move…", exact: true }).click();
    const confirm = page.locator(".confirm");
    await confirm.waitFor();
    console.log(`confirm: ${(await confirm.innerText()).replace(/\s+/g, " ")}`);
    await confirm.scrollIntoViewIfNeeded();
    await shot(`confirm-${theme}`);
    const started = Date.now();
    await confirm.getByRole("button", { name: "Move", exact: true }).click();
    const moving = page.locator(".moving");
    await moving.waitFor();
    await moving.scrollIntoViewIfNeeded();
    await shot(`waiting-${theme}`);
    // The bar fills as the new disk grows; shoot it part-way.
    let shotProgress = false;
    let last = "";
    while (await moving.count()) {
      const text = (await moving.innerText().catch(() => "")).replace(/\s+/g, " ");
      if (text) last = text;
      if (!shotProgress && / of /.test(text)) {
        await page.waitForTimeout(1200);
        if (await moving.count()) {
          await shot(`progress-${theme}`);
          console.log(`progress: ${(await moving.innerText().catch(() => "")).replace(/\s+/g, " ")} after ${Math.round((Date.now() - started) / 1000)} s`);
          shotProgress = true;
        }
      }
      if (Date.now() - started > 8 * 60 * 1000) throw new Error("the move took over 8 minutes");
      await page.waitForTimeout(500);
    }
    const secs = Math.round((Date.now() - started) / 1000);
    console.log(`last progress seen: ${last}`);
    const problem = await page.locator("p.bad").innerText().catch(() => "");
    await page.waitForTimeout(600);
    await shot(`result-${theme}`);
    assert.equal(problem, "", `the move said: ${problem}`);
    const after = await core("storage");
    console.log(`moved in ${secs} s: box now at ${after.box.path} (${after.box.bytes} B), version ${after.box.status.version}, registered ${after.box.status.registered}`);
    assert.equal(path.resolve(after.box.path).toLowerCase(), path.resolve(to).toLowerCase(), "the box is where it was sent");
    assert.equal(after.box.status.version, before.box.status.version);
    assert.ok(after.box.status.registered);
    assert.ok(!fs.existsSync(path.join(before.box.path, "disk", "ext4.vhdx")), "nothing is left behind");
    const other = theme === "light" ? "dark" : "light";
    await open(other);
    await shot(`result-${other}`);
    assert.deepEqual(errors, [], "no page errors");
    console.log(`ok - the box moved from the UI to ${to}; screenshots in ${out}`);
  } catch (e) {
    await shot("failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    process.exitCode = 1;
  } finally {
    if (was) await core("setSettings", { theme: was }).catch(() => {});
    await app.close().catch(() => {});
    fs.rmSync(pickFile, { force: true });
  }
})();
