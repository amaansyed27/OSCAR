// Storage on the owner's real data: no OSCAR_DATA_DIR, so the app reads the real ~/.oscar,
// the real OSCAR Box and the real OSCAR folder. Nothing is moved or reset: Move… (box and
// folder) and Reset are clicked only as far as their confirm, which is shot, then cancelled.
// The theme setting is put back as it was. Back up ~/.oscar (without the box) first.
// Screenshots in both themes go to .oscar/evidence/slice07/storage-real/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-storage-real.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const root = path.join(__dirname, "..");
const out = path.join(root, ".oscar", "evidence", "slice07", "storage-real");
const pickFile = path.join(os.tmpdir(), `oscar-pick-${Date.now()}.txt`);
// A folder on the other drive, only ever named in a confirm; Cancel means nothing goes there.
fs.writeFileSync(pickFile, "D:\\OSCAR-move-target");
fs.mkdirSync(out, { recursive: true });
const shot = async (page, name) => {
  await page.mouse.move(1270, 715);
  await page.waitForTimeout(350);
  await page.screenshot({ path: path.join(out, `${name}.png`) });
};

(async () => {
  const env = { ...process.env, OSCAR_TEST_PICK_FOLDER_FILE: pickFile };
  delete env.OSCAR_DATA_DIR;
  const app = await desktop.launch({ env });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  let theme = null;
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    theme = (await core("settings")).theme;
    const s = await core("storage");
    assert.ok(s.box.path.toLowerCase().startsWith(path.join(os.homedir(), ".oscar").toLowerCase()), `the real box: ${s.box.path}`);
    console.log(`real data: insides ${s.insides.path} ${s.insides.bytes} B, box ${s.box.path} ${s.box.bytes} B, folder ${s.folder.path} ${s.folder.bytes} B`);
    const confirm = page.locator(".confirm");
    const place = (name) => page.locator(".places li").filter({ has: page.locator("b", { hasText: name }) });
    for (const t of ["light", "dark"]) {
      await core("setSettings", { theme: t });
      await page.reload();
      await page.waitForFunction((x) => document.documentElement.dataset.theme === x, t);
      await page.locator('.rail .item:has(> .label:text-is("Settings"))').click();
      await page.locator(".sections button", { hasText: "Storage" }).click();
      await page.locator(".drive").first().waitFor({ timeout: 60000 });
      await page.waitForTimeout(500);
      await shot(page, `storage-${t}`);
      // The sliver: drawn to scale with a few pixels per place, not a blob.
      for (const d of await page.locator(".drive").all()) {
        const w = await d.locator(".mine").evaluate((e) => e.getBoundingClientRect().width);
        const bar = await d.locator(".bar").evaluate((e) => e.getBoundingClientRect().width);
        console.log(`  ${t}: ${await d.locator(".head span").first().innerText()} OSCAR part ${w.toFixed(1)}px of ${bar.toFixed(0)}px; label "${await d.locator(".label").innerText()}"`);
      }
      if (t === "dark") break;
      for (const [name, button, words] of [["OSCAR Box", "Move…", /Move the OSCAR Box .* to D:\\OSCAR-move-target/], ["OSCAR Box", "Reset", /Reset the box/], ["OSCAR folder", "Move…", /Move the OSCAR folder .* to D:\\OSCAR-move-target/]]) {
        await place(name).getByRole("button", { name: button, exact: true }).click();
        await confirm.waitFor();
        assert.match((await confirm.innerText()).replace(/\s+/g, " "), words);
        await confirm.scrollIntoViewIfNeeded();
        await shot(page, `confirm-${name.split(" ")[1].toLowerCase()}-${button === "Reset" ? "reset" : "move"}-light`);
        await confirm.getByRole("button", { name: "Cancel" }).click();
        await confirm.waitFor({ state: "detached" });
        console.log(`ok - ${name} ${button} reached its confirm and Cancel closed it`);
      }
    }
    const after = await core("storage");
    assert.equal(after.box.path, s.box.path, "the box did not move");
    assert.equal(after.folder.path, s.folder.path, "the folder did not move");
    assert.ok(!fs.existsSync("D:\\OSCAR-move-target"), "nothing was written to the picked folder");
    assert.deepEqual(errors, [], "no page errors");
    console.log("ok - nothing moved; screenshots in " + out);
  } catch (e) {
    await shot(page, "failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    process.exitCode = 1;
  } finally {
    if (theme) await core("setSettings", { theme }).catch(() => {});
    await app.close().catch(() => {});
    fs.rmSync(pickFile, { force: true });
  }
})();
