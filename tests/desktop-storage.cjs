// Storage in the real window, on an isolated data folder: the drives drawn to scale with
// OSCAR's part readable, the nav's live reading, and a real move of the OSCAR folder to
// another drive (D: to C:), which copies, checks every file, then removes the old copy.
// The box's Move and Reset are only looked at, never clicked: the WSL box is the real one.
// Screenshots in both themes go to .oscar/evidence/slice07/storage/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-storage.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `storage-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice07", "storage");
const pickFile = path.join(data, "picked-folder.txt");
const folder = path.join(data, "OSCAR folder");
// Another drive than the data folder, so the move is a real copy, not a rename.
const target = path.join(os.tmpdir(), `oscar-folder-move-${Date.now()}`);
assert.notEqual(path.parse(target).root.toLowerCase(), path.parse(data).root.toLowerCase(), "the target is on another drive");
const put = (p, bytes) => (fs.mkdirSync(path.dirname(p), { recursive: true }), fs.writeFileSync(p, bytes));
put(path.join(folder, "Creations", "Plan", "Plan.pdf"), Buffer.alloc(3_000_000, 7));
put(path.join(folder, "Creations", "Plan", "Plan.docx"), Buffer.alloc(800_000, 3));
put(path.join(folder, "Received", "notes.txt"), "kept as it was");
fs.mkdirSync(out, { recursive: true });
fs.writeFileSync(pickFile, target);

const results = [];
const check = async (name, run) => {
  await run();
  results.push(name);
  console.log(`ok - ${name}`);
};
const shot = async (page, name) => {
  await page.mouse.move(1270, 715);
  await page.waitForTimeout(350);
  await page.screenshot({ path: path.join(out, `${name}.png`) });
};

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_TEST_PICK_FOLDER_FILE: pickFile } });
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
  const storage = async () => {
    await page.locator('.rail [data-place="Settings"] >> visible=true').click();
    await page.mouse.move(1270, 715);
    await page.locator(".sections button", { hasText: "Storage" }).click();
    await page.locator("h2", { hasText: "Storage" }).waitFor();
    await page.locator(".drive").first().waitFor({ timeout: 60000 });
  };
  const place = (name) => page.locator(".places li", { has: page.locator("b", { hasText: new RegExp(`^${name}$`) }) });
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("setSettings", { theme: "light" });
    await page.reload();
    await page.locator(".conversation").waitFor();

    await check("Storage shows each drive to scale, OSCAR's part readable, and its places tied below", async () => {
      await storage();
      const s = await core("storage");
      const reading = await page.locator(".sections button", { hasText: "Storage" }).locator("small").innerText();
      assert.match(reading, /MB|GB/, `the nav reads the size: ${reading}`);
      const mine = await page.locator(".bar .mine").first().evaluate((e) => e.getBoundingClientRect().width);
      // A small part is a readable sliver (3 px a piece), never a blob that over-claims.
      assert.ok(mine >= 3 && mine <= 16, `OSCAR's part is a sliver, not a blob (${mine}px)`);
      assert.match(await page.locator(".tie .label").first().innerText(), /^OSCAR .*(B|KB|MB|GB)$/);
      for (const name of ["OSCAR's own files", "OSCAR Box", "OSCAR folder"]) await place(name).waitFor();
      assert.ok(await place("OSCAR folder").getByRole("button", { name: "Move…" }).isVisible());
      assert.ok(await place("OSCAR folder").getByRole("button", { name: "Open" }).isVisible());
      if (s.box.status.registered) {
        assert.ok(await place("OSCAR Box").getByRole("button", { name: "Move…" }).isVisible());
        assert.ok(await place("OSCAR Box").getByRole("button", { name: "Reset" }).isVisible());
      }
      assert.match(await place("OSCAR folder").innerText(), /Creations 4 MB · Received/);
      await shot(page, "storage-light");
    });

    await check("Reset asks first and does nothing on Cancel", async () => {
      const box = place("OSCAR Box");
      if (!(await box.getByRole("button", { name: "Reset" }).count())) return;
      await box.getByRole("button", { name: "Reset" }).click();
      await box.locator(".confirm", { hasText: "clean state" }).waitFor();
      await shot(page, "reset-confirm-light");
      await box.getByRole("button", { name: "Cancel" }).click();
      await box.locator(".confirm").waitFor({ state: "detached" });
    });

    await check("moving the OSCAR folder asks with the other drive's free space, then copies, checks and removes", async () => {
      const f = place("OSCAR folder");
      await f.getByRole("button", { name: "Move…" }).click();
      const confirm = f.locator(".confirm");
      await confirm.waitFor();
      assert.match(await confirm.innerText(), /\d+(\.\d)? GB free there/);
      assert.ok((await confirm.innerText()).includes(target));
      await shot(page, "move-confirm-light");
      await confirm.getByRole("button", { name: "Move" }).click();
      await until("the new place", async () => (await f.locator(".path").innerText()).startsWith(target), 120000);
      assert.equal(fs.statSync(path.join(target, "Creations", "Plan", "Plan.pdf")).size, 3_000_000);
      assert.equal(fs.readFileSync(path.join(target, "Received", "notes.txt"), "utf8"), "kept as it was");
      assert.ok(!fs.existsSync(folder), "the old copy is gone once the new one checked out");
      assert.equal((await core("storage")).folder.path, target);
    });

    await check("the same screen reads well in the dark theme", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
      await storage();
      await shot(page, "storage-dark");
    });

    assert.deepEqual(errors, [], "no page errors");
    console.log(`passed ${results.length} checks; screenshots in ${out}`);
  } catch (e) {
    await shot(page, "failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    process.exitCode = 1;
  } finally {
    await core("setSettings", { theme: "system" }).catch(() => {});
    await app.close().catch(() => {});
    fs.rmSync(target, { recursive: true, force: true });
  }
})();
