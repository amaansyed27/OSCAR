// Slice 08 sidebar B in the desktop app: the Orb is home, projects are moons and a named list.
// First run, creating, the working pulse and the unread reply, moving home talk into a project,
// ring overflow, Ctrl+K, arrow keys, folded, hover, narrow, reduced motion, both themes.
// Two short live turns on a free model. Screenshots go to .oscar/evidence/slice08/.
// Usage: node tests/desktop-projects.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `projects-data-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice08");
fs.mkdirSync(out, { recursive: true });
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-120b";

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  let passed = 0;
  const check = async (name, f) => {
    await f();
    passed++;
    console.log(`ok  ${name}`);
  };
  const until = async (what, f, ms = 60000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await f().catch(() => false)) return;
      await page.waitForTimeout(200);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  const shot = (name) => page.screenshot({ path: path.join(out, `${name}.png`) });
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const park = () => page.mouse.move(900, 400);
  const theme = async (t) => {
    await core("setSettings", { theme: t });
    await page.reload();
    await page.locator(".conversation").waitFor();
    await park();
  };
  const ask = async (q) => {
    await page.locator("textarea").first().fill(q);
    await page.keyboard.press("Enter");
  };
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("credentialAction", { id: "environment", free_account: true });
    await core("setSettings", { model, reasoning: "low", theme: "light" });
    await page.evaluate(() => localStorage.setItem("oscar.rail", "pinned"));
    await page.reload();
    await page.locator(".rail.wide").waitFor();
    await park();

    await check("first run: only the + moon and one invite line", async () => {
      assert.equal(await page.locator(".rail .moon:not(.add)").count(), 0);
      assert.equal(await page.locator(".rail .moon.add").count(), 1);
      assert.equal(await page.locator(".rail .projects .item").count(), 1);
      assert.equal(await page.locator(".rail .item.invite").innerText(), "Start a project");
      await shot("01-first-run-light");
    });

    await check("the + moon names a project under the Orb; it opens with its colour in the crumb", async () => {
      await page.locator(".rail .moon.add").click();
      await page.locator(".rail input.naming").fill("Thesis");
      await shot("02-naming-light");
      await page.keyboard.press("Enter");
      await until("the crumb", async () => (await page.locator(".chatbar .pname").innerText()) === "Thesis");
      assert.equal(await page.locator(".rail .moon:not(.add)").count(), 1);
      const moon = await page.locator(".rail .moon:not(.add)").evaluate((e) => getComputedStyle(e).getPropertyValue("--c"));
      const dot = await page.locator(".rail .projects .dot").first().evaluate((e) => getComputedStyle(e).getPropertyValue("--c"));
      assert.equal(moon, dot);
    });

    await check("a reply in a project while you're home: working…, then new reply, and the moon pulses", async () => {
      await ask("In one short sentence: what is a good first step when starting a thesis literature review?");
      await page.locator(".send.stop").waitFor({ state: "visible", timeout: 15000 });
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await park();
      const row = page.locator(".rail .projects .item.proj", { hasText: "Thesis" });
      await until("working…", async () => (await row.locator(".reading").innerText()) === "working…", 15000).catch(() => {});
      await shot("03-working-light");
      await until("the reply lands", async () => (await row.locator(".reading").innerText()) === "new reply", 90000);
      assert.equal(await page.locator(".rail .moon.lively").count(), 1);
      assert.equal(await row.locator(".dot.lively").count(), 1);
      await shot("04-unread-light");
      await row.click();
      await park();
      await until("read", async () => (await row.locator(".reading").innerText()) !== "new reply");
      assert.equal(await page.locator(".rail .moon.lively").count(), 0);
    });

    await check("home talk moves into a project from a message on", async () => {
      await core("createProject", "Trip to Goa");
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await park();
      await ask("Note for the Goa trip: the budget is 40k rupees. Just say noted.");
      await until("the reply", async () => (await page.locator(".turn").count()) === 1 && !(await page.locator(".send.stop").isVisible()), 90000);
      await page.waitForTimeout(500);
      await page.locator(".turn .owner").hover();
      await page.locator('.turn button[title="Move this and what follows into a project"]').click();
      await shot("05-move-menu-light");
      await page.locator(".turn .menu.down button", { hasText: "Trip to Goa" }).click();
      await until("moved", async () => (await page.locator(".chatbar .pname").innerText()) === "Trip to Goa");
      assert.match(await page.locator(".turn .owner").first().innerText(), /40k/);
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await until("home is empty", async () => (await page.locator(".turn").count()) === 0);
    });

    await check("past 8 projects: 8 moons and the + moon; the list shows 5 and All projects", async () => {
      for (const n of ["Kochi move", "Guitar", "Dawn reading", "Taxes", "Garden", "Running", "Recipes", "Old notes"]) await core("createProject", n);
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await park();
      await until("ten projects", async () => (await page.locator(".rail .moon").count()) === 9);
      assert.equal(await page.locator(".rail .projects .item.proj").count(), 5);
      assert.equal(await page.locator(".rail .item.all").count(), 1);
      await shot("06-many-light");
      await page.locator(".rail .projects .item.proj").nth(1).hover();
      await shot("07-hover-light");
      await park();
    });

    await check("arrow keys walk the project rows", async () => {
      await page.locator(".rail .projects .item").first().focus();
      await page.keyboard.press("ArrowDown");
      assert.equal(await page.evaluate(() => [...document.querySelectorAll(".rail .projects .item")].indexOf(document.activeElement)), 1);
      await page.keyboard.press("ArrowUp");
      await page.keyboard.press("ArrowUp");
      assert.equal(await page.evaluate(() => [...document.querySelectorAll(".rail .projects .item")].indexOf(document.activeElement)), 5);
      await shot("08-focus-light");
      await page.keyboard.press("Escape");
    });

    await check("Ctrl+K finds a project by typing and opens it", async () => {
      await page.locator(".conversation").click({ position: { x: 600, y: 300 } });
      await page.keyboard.press("Control+k");
      await page.locator(".switch input").waitFor();
      await page.keyboard.type("goa");
      await shot("09-quick-switch-light");
      await page.keyboard.press("Enter");
      await until("Goa open", async () => (await page.locator(".chatbar .pname").innerText()) === "Trip to Goa");
    });

    await check("archive from the crumb; it comes back through Ctrl+K", async () => {
      await page.locator(".chatbar .crumb").click();
      await shot("10-crumb-menu-light");
      await page.locator(".chatbar .menu button", { hasText: "Archive Trip to Goa" }).click();
      await until("gone", async () => (await page.locator(".rail .projects .item.proj", { hasText: "Trip to Goa" }).count()) === 0);
      await page.keyboard.press("Control+k");
      await page.keyboard.type("goa");
      await until("archived row", async () => /archived/.test(await page.locator(".switch li").first().innerText()));
      await page.keyboard.press("Enter");
      await until("back", async () => (await page.locator(".chatbar .pname").innerText()) === "Trip to Goa");
    });

    await check("dark theme at 1280×720", async () => {
      await theme("dark");
      await shot("11-many-dark");
      await page.locator(".rail .projects .item.proj").nth(1).hover();
      await shot("12-hover-dark");
    });

    await check("folded: the Orb, the dots and icons; hover brings the names back", async () => {
      await page.evaluate(() => localStorage.setItem("oscar.rail", ""));
      await page.reload();
      await page.locator(".conversation").waitFor();
      await park();
      await page.locator(".rail .mini-home").waitFor();
      assert.equal(await page.locator(".rail .dotbtn:not(.add)").count(), 8);
      await shot("13-folded-dark");
      await page.mouse.move(30, 300);
      await page.locator(".rail.wide.floating").waitFor();
      await page.waitForTimeout(400);
      await shot("14-folded-hover-dark");
      await park();
      await theme("light");
      await shot("15-folded-light");
    });

    await check("narrow window (<560 px) folds to the Orb and icons", async () => {
      await page.evaluate(() => localStorage.setItem("oscar.rail", "pinned"));
      await page.setViewportSize({ width: 520, height: 720 });
      await page.reload();
      await page.locator(".conversation").waitFor();
      await park();
      await page.locator(".rail .mini-home").waitFor();
      assert.ok((await page.locator(".rail").boundingBox()).width <= 56);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "nothing spills sideways");
      await shot("16-narrow-light");
      await page.setViewportSize({ width: 1280, height: 720 });
    });

    await check("reduced motion turns the pulse off", async () => {
      await page.reload();
      await page.locator(".rail.wide").waitFor();
      // The pulse belongs to a lively moon; mark one so the style can be read with motion off and on.
      await page.evaluate(() => document.querySelector(".rail .moon:not(.add)")?.classList.add("lively"));
      const pulse = () => page.locator(".rail .moon.lively").first().evaluate((e) => getComputedStyle(e, "::after").animationName);
      await page.emulateMedia({ reducedMotion: "reduce" });
      assert.equal(await pulse(), "none");
      await page.emulateMedia({ reducedMotion: "no-preference" });
      assert.match(await pulse(), /breathe/);
    });

    assert.deepEqual(errors, []);
    console.log(`\n${passed} checks passed. Screenshots: ${out}`);
  } catch (e) {
    await shot("failure").catch(() => {});
    console.error(e);
    process.exitCode = 1;
  } finally {
    await app.close();
  }
})();
