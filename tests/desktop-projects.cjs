// Slice 08 "Quiet" sidebar in the desktop app: the Orb and OSCAR on top are home; under it, home
// and each project, which folds open to show its chats on a thread. First run, a new project, the working
// pulse and the unread reply, New chat on hover, moving home talk into a project, many projects,
// right-click and the header's ⋯ menu, Ctrl+K, arrow keys, the side panel toggle, folded,
// narrow, reduced motion, both themes. Two short live turns on a free model.
// Screenshots go to .oscar/evidence/slice08/.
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
  const project = (name) => page.locator(".rail .project", { has: page.locator(".item.proj", { hasText: name }) });
  // Projects fold; open one (it stays open) before reaching for its chats.
  const unfold = async (name) => {
    const row = project(name).locator(".item.proj");
    if ((await row.getAttribute("aria-expanded")) !== "true") await row.click();
    await until(`${name} open`, async () => (await row.getAttribute("aria-expanded")) === "true");
  };
  const crumb = () => page.locator(".chatbar .pname").innerText();
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("credentialAction", { id: "environment", free_account: true });
    await core("setSettings", { model, reasoning: "low", theme: "light" });
    await page.evaluate(() => localStorage.setItem("oscar.rail", "pinned"));
    await page.reload();
    await page.locator(".rail.wide").waitFor();
    await park();

    await check("first run: the Orb and OSCAR on top, home under Talk, and New project", async () => {
      assert.equal(await page.locator(".rail .brand .wordmark").innerText(), "OSCAR");
      assert.equal(await page.locator(".rail .talk .item.home").getAttribute("aria-current"), "page");
      assert.equal(await page.locator(".rail .project").count(), 0);
      assert.equal(await page.locator(".rail .item.new").getAttribute("aria-label"), "New project");
      assert.equal(await page.locator("header .side").count(), 1, "the side panel toggle is there even at home");
      await shot("01-first-run-light");
    });

    await check("New project names it in place; it opens with its first chat listed under it", async () => {
      await page.locator(".rail .item.new").click();
      await page.locator(".rail input.rename").fill("Thesis");
      await shot("02-naming-light");
      await page.keyboard.press("Enter");
      await until("the crumb", async () => (await crumb()) === "Thesis");
      await until("its chat", async () => (await project("Thesis").locator(".item.chat").count()) === 1);
      assert.equal(await project("Thesis").locator('.item.chat[aria-current="page"]').count(), 1, "the open chat is marked");
    });

    await check("a reply in a project while you're home: working…, then new reply, and the dot pulses", async () => {
      await ask("In one short sentence: what is a good first step when starting a thesis literature review?");
      // Leave as soon as the question shows: a fast free model can finish before a stop button is seen.
      await page.locator(".turn .owner").first().waitFor({ timeout: 15000 });
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await park();
      const row = project("Thesis").locator(".item.proj");
      await until("working…", async () => (await row.locator(".reading").innerText()) === "working…", 15000).catch(() => {});
      await shot("03-working-light");
      await until("the reply lands", async () => (await row.locator(".reading").innerText()) === "new reply", 90000);
      assert.equal(await row.locator(".dot.lively").count(), 1);
      await shot("04-unread-light");
      await unfold("Thesis");
      await project("Thesis").locator(".item.chat").first().click();
      await park();
      await until("read", async () => (await row.locator(".reading").count()) === 0);
      assert.ok((await project("Thesis").locator(".item.chat").first().innerText()).length > 3, "the chat is named by its talk");
    });

    await check("New chat on hover of a project row; both chats are listed under it, newest first", async () => {
      await project("Thesis").locator(".item.proj").hover();
      await page.locator(".rail .newchat").first().waitFor({ state: "visible" });
      await shot("05-new-chat-hover-light");
      await page.locator(".rail .newchat").first().click();
      await park();
      await until("two chats", async () => (await project("Thesis").locator(".item.chat").count()) === 2);
      assert.equal(await project("Thesis").locator(".item.chat").first().getAttribute("aria-current"), "page");
      assert.equal(await page.locator(".chatbar .cname").innerText(), "New chat");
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
      await shot("06-move-menu-light");
      await page.locator(".turn .menu.down button", { hasText: "Trip to Goa" }).click();
      await until("moved", async () => (await crumb()) === "Trip to Goa");
      assert.match(await page.locator(".turn .owner").first().innerText(), /40k/);
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await until("home is empty", async () => (await page.locator(".turn").count()) === 0);
    });

    await check("many projects: every one is a row under Talk, and Talk scrolls on its own", async () => {
      for (const n of ["Kochi move", "Guitar", "Dawn reading", "Taxes", "Garden", "Running", "Recipes", "Old notes"]) await core("createProject", n);
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await park();
      await until("ten projects", async () => (await page.locator(".rail .item.proj").count()) === 10);
      const talk = await page.locator(".rail .talk").evaluate((e) => ({ scroll: e.scrollHeight, client: e.clientHeight, overflow: getComputedStyle(e).overflowY }));
      assert.ok(talk.overflow === "auto" || talk.overflow === "scroll", JSON.stringify(talk));
      assert.ok(await page.locator('.rail [data-place="Settings"]').isVisible(), "the places stay in view");
      await shot("07-many-light");
    });

    await check("arrow keys walk the rows under Talk", async () => {
      await page.locator(".rail .talk .item.home").focus();
      await page.keyboard.press("ArrowDown");
      // Only rows you can see are walked; folded chats are skipped.
      const walk = () =>
        page.evaluate(() => {
          const rows = [...document.querySelectorAll(".rail .talk [data-walk]")].filter((r) => r.offsetHeight > 4 && getComputedStyle(r).visibility !== "hidden");
          return { at: rows.indexOf(document.activeElement), n: rows.length };
        });
      assert.equal((await walk()).at, 1);
      await page.keyboard.press("ArrowUp");
      await page.keyboard.press("ArrowUp");
      const w = await walk();
      assert.equal(w.at, w.n - 1);
      await shot("08-focus-light");
      await page.keyboard.press("Escape");
    });

    await check("right-click a chat row: rename it in place", async () => {
      await unfold("Thesis");
      await page.locator(".rail .talk").evaluate((e) => (e.scrollTop = e.scrollHeight));
      const chat = project("Thesis").locator(".item.chat").first();
      await chat.click({ button: "right" });
      await page.locator('.menu[role="menu"] button', { hasText: "Rename chat" }).waitFor();
      await shot("09-row-menu-light");
      await page.locator('.menu[role="menu"] button', { hasText: "Rename chat" }).click();
      await page.locator(".rail input.rename.sub").fill("Reading plan");
      await page.keyboard.press("Enter");
      await until("renamed", async () => (await project("Thesis").locator(".item.chat", { hasText: "Reading plan" }).count()) === 1);
      await park();
    });

    await check("Ctrl+K finds a chat by typing and opens it", async () => {
      await page.locator(".conversation").click({ position: { x: 600, y: 300 } });
      await page.keyboard.press("Control+k");
      await page.locator(".switch input").waitFor();
      await page.keyboard.type("reading plan");
      await shot("10-quick-switch-light");
      await page.keyboard.press("Enter");
      await until("open", async () => (await page.locator(".chatbar .cname").innerText()) === "Reading plan");
      assert.equal(await crumb(), "Thesis");
    });

    await check("the header's ⋯ archives the project; it comes back through Ctrl+K", async () => {
      await page.locator('.chatbar button[aria-label="Chat actions"]').click();
      await shot("11-header-menu-light");
      await page.locator('.menu[role="menu"] button', { hasText: "Archive project" }).click();
      await until("gone", async () => (await page.locator(".rail .item.proj", { hasText: "Thesis" }).count()) === 0);
      await page.keyboard.press("Control+k");
      await page.keyboard.type("thesis");
      await until("archived row", async () => /archived/.test(await page.locator(".switch li").first().innerText()));
      await page.keyboard.press("Enter");
      await until("back", async () => (await crumb()) === "Thesis");
    });

    await check("the side panel opens from the header toggle and Ctrl+\\ for any chat", async () => {
      await page.locator("header .side").click();
      await page.locator('aside.work[aria-label="Side panel"]').waitFor();
      await page.locator('aside.work [role="tab"]', { hasText: "Files" }).click();
      await shot("12-panel-files-light");
      await page.keyboard.press("Control+\\");
      await until("hidden", async () => (await page.locator("aside.work").count()) === 0);
      await page.locator('.rail [data-place="Home"] >> visible=true').click();
      await page.keyboard.press("Control+\\");
      await page.locator("aside.work").waitFor();
      await page.keyboard.press("Control+\\");
    });

    await check("dark theme at 1280×720", async () => {
      await theme("dark");
      await project("Thesis").locator(".item.proj").hover().catch(() => {});
      await shot("13-hover-dark");
      await park();
      await page.locator("header .side").click();
      await shot("14-panel-dark");
      await page.locator("header .side").click();
    });

    await check("folded: the Orb, the dots and icons; hover brings the names back", async () => {
      await page.evaluate(() => localStorage.setItem("oscar.rail", ""));
      await page.reload();
      await page.locator(".conversation").waitFor();
      await park();
      await page.locator(".rail .mini-home").waitFor();
      await until("eight dots", async () => (await page.locator(".rail .dotbtn").count()) === 8, 10000);
      await shot("15-folded-dark");
      await page.mouse.move(30, 300);
      await page.locator(".rail.wide.floating").waitFor();
      await page.waitForTimeout(400);
      await shot("16-folded-hover-dark");
      await park();
      await theme("light");
      await shot("17-folded-light");
    });

    await check("narrow window (<560 px) folds to the Orb and icons", async () => {
      await page.evaluate(() => localStorage.setItem("oscar.rail", "pinned"));
      await page.setViewportSize({ width: 520, height: 720 });
      await page.reload();
      await page.locator(".conversation").waitFor();
      await park();
      await page.locator(".rail .mini-home").waitFor();
      assert.ok((await page.locator(".rail").boundingBox()).width <= 60);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "nothing spills sideways");
      await shot("18-narrow-light");
      await page.setViewportSize({ width: 1280, height: 720 });
    });

    await check("reduced motion turns the pulse off", async () => {
      await page.reload();
      await page.locator(".rail.wide").waitFor();
      // Mark a moon lively and read its pulse in one go (the rail may redraw its classes in between).
      const pulse = () =>
        page.locator(".rail .item.proj .dot").first().evaluate((e) => {
          e.classList.add("lively");
          return getComputedStyle(e, "::after").animationName;
        });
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
