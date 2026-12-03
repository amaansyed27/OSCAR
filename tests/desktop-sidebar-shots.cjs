// Slice 08 "Quiet" sidebar: screenshots at 1280×720 in both themes, with projects folded and
// open, the lens on a chat, and the dock hovered and focused. No model calls.
// Usage: node tests/desktop-sidebar-shots.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `sidebar-data-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice08");
fs.mkdirSync(out, { recursive: true });

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const shot = (name) => page.screenshot({ path: path.join(out, `${name}.png`) });
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  let passed = 0;
  const check = async (name, f) => {
    await f();
    passed++;
    console.log(`ok  ${name}`);
  };
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await page.evaluate(() => localStorage.setItem("oscar.rail", "pinned"));
    for (const [name, chats] of [["Thesis", ["Reading plan", "Chapter 2 outline", "Supervisor notes"]], ["Errands", ["Groceries"]], ["Website", ["Hero copy"]]]) {
      await core("createProject", name);
      const v = await core("projects");
      for (const [i, c] of chats.entries()) {
        if (i) await core("newChat", v.project);
        const now = await core("projects");
        await core("renameChat", { id: now.chat, name: c });
      }
    }
    await core("openChat", 0);
    for (const theme of ["light", "dark"]) {
      await core("setSettings", { theme });
      await page.reload();
      await page.locator(".rail.wide").waitFor();
      await page.mouse.move(700, 300);
      await check(`${theme}: home, projects folded, no section labels`, async () => {
        await page.waitForTimeout(400);
        assert.equal(await page.locator(".rail h6").count(), 0);
        assert.ok(!/none yet/.test(await page.locator(".rail").innerText()));
        assert.ok(!/\d{1,2}:\d{2}|Yesterday/.test(await page.locator(".rail .talk").innerText()), "no times in the top part");
        await shot(`q01-home-${theme}`);
      });
      await check(`${theme}: open a project, its chats on the thread, the open chat marked by its text alone`, async () => {
        const proj = page.locator(".rail .item.proj", { hasText: "Thesis" });
        if ((await proj.getAttribute("aria-expanded")) !== "true") await proj.click();
        const chat = page.locator(".rail .project.open .item.chat", { hasText: "Chapter 2 outline" });
        await chat.click();
        await page.mouse.move(700, 300);
        await page.waitForTimeout(500);
        const look = await chat.evaluate((e) => {
          const s = getComputedStyle(e);
          return { bg: s.backgroundColor, img: s.backgroundImage, weight: s.fontWeight, current: e.getAttribute("aria-current") };
        });
        assert.equal(look.current, "page");
        assert.ok(/rgba\(0, 0, 0, 0\)|transparent/.test(look.bg) && look.img === "none" && look.weight === "400", JSON.stringify(look));
        assert.equal(await page.locator(".rail .lens").count(), 0);
        const filled = (name) => page.locator(".rail .item.proj", { hasText: name }).locator(".moon").evaluate((e) => getComputedStyle(e, "::before").transform);
        assert.notEqual(await filled("Thesis"), "matrix(0, 0, 0, 0, 0, 0)", "an open project's moon is filled");
        assert.equal(await filled("Website"), "matrix(0, 0, 0, 0, 0, 0)", "a folded project's moon is empty");
        await shot(`q02-project-${theme}`);
      });
      await check(`${theme}: the Projects header folds the section, by keyboard too, and it's remembered`, async () => {
        const head = page.locator(".rail .shelf-head");
        await head.focus();
        await page.keyboard.press("Enter");
        await page.waitForTimeout(350);
        assert.equal(await head.getAttribute("aria-expanded"), "false");
        assert.equal(await page.locator(".rail .item.proj").first().isVisible(), false);
        await shot(`q05-projects-folded-${theme}`);
        await page.reload();
        await page.locator(".rail.wide").waitFor();
        assert.equal(await page.locator(".rail .shelf-head").getAttribute("aria-expanded"), "false", "remembered");
        await page.locator(".rail .shelf-head").click();
        await page.waitForTimeout(350);
        assert.equal(await page.locator(".rail .item.proj").first().isVisible(), true);
        await page.emulateMedia({ reducedMotion: "reduce" });
        assert.equal(await page.locator(".rail .shelf").evaluate((e) => getComputedStyle(e).transitionDuration), "0s", "still under reduced motion");
        await page.emulateMedia({ reducedMotion: "no-preference" });
      });
      await check(`${theme}: the dock grows the hovered place and names it`, async () => {
        const made = page.locator('.dock .spot[data-place="Memories"]');
        await made.hover();
        await page.waitForTimeout(400);
        assert.equal(await page.locator(".dock .name").innerText().then((t) => t.split("\n")[0].trim()), "Memories");
        assert.equal(await made.evaluate((e) => new DOMMatrix(getComputedStyle(e).transform).a), 1.5, "the hovered place grows");
        await shot(`q03-dock-hover-${theme}`);
      });
      await check(`${theme}: keyboard focus moves along the dock like hover`, async () => {
        await page.mouse.move(700, 300);
        await page.locator('.dock .spot[data-place="Made"]').focus();
        await page.keyboard.press("ArrowRight");
        await page.keyboard.press("ArrowRight");
        await page.waitForTimeout(350);
        assert.match(await page.locator(".dock .name").innerText(), /Automations/);
        await shot(`q04-dock-keys-${theme}`);
        await page.locator(".conversation").click({ position: { x: 600, y: 300 } }).catch(() => {});
      });
    }
    await core("setSettings", { theme: "light" });
    assert.deepEqual(errors, []);
    console.log(`\n${passed} checks passed. Screenshots: ${out}`);
  } catch (e) {
    await shot("sidebar-failure").catch(() => {});
    console.error(e);
    process.exitCode = 1;
  } finally {
    await app.close();
  }
})();
