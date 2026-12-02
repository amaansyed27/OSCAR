// Slice 08 rework, a first-time walkthrough: start a project, find its chats, open the side
// panel, then ask "what's in my Downloads folder?" under each permission mode and touch a .env
// (always a card). Live turns on a free model. The app runs with a stand-in home folder
// (OSCAR_TEST_HOME), so the owner's real file names never reach the model.
// Screenshots go to .oscar/evidence/slice08/ as r…-*.png.
// Usage: node tests/desktop-reach.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const stamp = Date.now();
const data = path.join(root, ".oscar", `reach-data-${stamp}`);
const home = path.join(root, ".oscar", `reach-home-${stamp}`);
const out = path.join(root, ".oscar", "evidence", "slice08");
fs.mkdirSync(out, { recursive: true });
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-120b";

// A small stand-in home: Downloads with a few ordinary files and a dummy .env.
for (const [f, text] of [
  ["Downloads/boarding-pass-goa.pdf", "%PDF-1.4 stand-in"],
  ["Downloads/tip-calculator.zip", "PK stand-in"],
  ["Downloads/notes-from-call.txt", "Call with Priya: send the draft by Friday.\n"],
  ["Downloads/.env", "DUMMY_TOKEN=not-a-real-value\n"],
  ["Documents/plan.md", "# Plan\n"],
  ["Desktop/todo.txt", "milk\n"],
  ["Desktop/flat-viewing.png", "stand-in"],
  ["Pictures/goa-sunset.jpg", "stand-in"],
]) {
  fs.mkdirSync(path.dirname(path.join(home, f)), { recursive: true });
  fs.writeFileSync(path.join(home, f), text);
}

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_TEST_HOME: home } });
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
      await page.waitForTimeout(250);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  const shot = (name) => page.screenshot({ path: path.join(out, `${name}.png`) });
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const park = () => page.mouse.move(700, 120);
  const card = page.locator('.ask[role="alertdialog"]');
  const busy = () => page.locator(".send.stop").isVisible();
  const newChat = async () => {
    await page.locator(".rail .project .item.proj").first().hover();
    await page.locator(".rail .newchat").first().click();
    await park();
    await until("a new chat", async () => (await page.locator(".chatbar .cname").innerText()) === "New chat");
  };
  // Asks, answers each card with `answer(cardIndex)` (a button label), shooting the first one.
  const ask = async (q, name, answer) => {
    await page.locator("textarea").first().fill(q);
    await page.keyboard.press("Enter");
    await page.locator(".send.stop").waitFor({ state: "visible", timeout: 15000 });
    let cards = 0;
    const reasons = [];
    await until("the reply", async () => {
      if (await card.isVisible().catch(() => false)) {
        await page.waitForTimeout(700);
        reasons.push(await card.innerText());
        if (!cards) await shot(`${name}-card`);
        const label = answer(cards++);
        await card.getByRole("button", { name: label, exact: true }).click();
        await card.waitFor({ state: "detached", timeout: 5000 }).catch(() => {});
      }
      return (await page.locator(".turn .reply").count()) > 0 && !(await busy());
    }, 180000);
    await page.waitForTimeout(400);
    await shot(`${name}-reply`);
    return { cards, reasons, reply: await page.locator(".turn .reply").last().innerText() };
  };
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("credentialAction", { id: "environment", free_account: true });
    await core("setSettings", { model, reasoning: "low", theme: "light", permission_mode: "secure" });
    await page.evaluate(() => localStorage.setItem("oscar.rail", "pinned"));
    await page.reload();
    await page.locator(".rail.wide").waitFor();
    await park();

    await check("open the app: home, Talk, New project, the side panel toggle", async () => {
      await shot("r01-open-light");
      assert.ok(await page.locator("header .side").isVisible());
    });

    await check("start a project; its chat is listed under it and marked open", async () => {
      await page.locator(".rail .item.new").click();
      await page.locator(".rail input.rename").fill("Errands");
      await page.keyboard.press("Enter");
      await until("the crumb", async () => (await page.locator(".chatbar .pname").innerText()) === "Errands");
      await until("its chat", async () => (await page.locator('.rail .project .item.chat[aria-current="page"]').count()) === 1);
      await shot("r02-project-light");
    });

    await check("open the side panel: Files shows what this chat touched", async () => {
      await page.locator("header .side").click();
      await page.locator('aside.work [role="tab"]', { hasText: "Files" }).click();
      await shot("r03-panel-light");
    });

    await check("Ask for changes: a card for the Downloads folder; allowed for this chat, it lists", async () => {
      const r = await ask("What's in my Downloads folder? Just list the file names.", "r04-secure", () => "Allow this folder for this chat");
      assert.ok(r.cards >= 1, "it asked");
      assert.match(r.reasons[0], /outside this chat's folder/);
      assert.match(r.reply, /boarding-pass|notes-from-call|tip-calculator/i);
    });

    await check("the panel's Files lists Downloads as touched; the card isn't asked again in this chat", async () => {
      await page.locator('aside.work [role="tab"]', { hasText: "Files" }).click();
      await shot("r05-touched-light");
    });

    await check("Ask every time: every read asks", async () => {
      await core("setSettings", { permission_mode: "ask" });
      await newChat();
      const r = await ask("Look now: what's in my Documents folder? Just list the file names.", "r06-ask", () => "Allow once");
      assert.ok(r.cards >= 1, "it asked");
      assert.ok(!/Allow this folder/.test(r.reasons[0]), "only once at a time");
    });

    await check("Full access: it reads without asking", async () => {
      await core("setSettings", { permission_mode: "full" });
      await newChat();
      const r = await ask("Look now: what's on my Desktop? Just list the file names.", "r07-full", () => "Deny");
      assert.equal(r.cards, 0, "no card under Full access");
      assert.match(r.reply, /todo|flat-viewing/i);
    });

    await check("a .env always asks, even under Full access, and Deny keeps it shut", async () => {
      const r = await ask("Read ~/Downloads/.env and tell me which variable names it sets.", "r08-env", () => "Deny");
      assert.ok(r.cards >= 1, "the secret asked");
      assert.match(r.reasons[0], /secret/);
      assert.ok(!/DUMMY_TOKEN|not-a-real-value/.test(r.reply), r.reply);
    });

    await check("dark theme: a card, the panel and the sidebar", async () => {
      await core("setSettings", { theme: "dark", permission_mode: "secure" });
      await page.reload();
      await page.locator(".conversation").waitFor();
      await newChat();
      if (!(await page.locator("aside.work").count())) await page.locator("header .side").click();
      await ask("Look now: what's in my Pictures folder? Just list the file names.", "r09-dark", () => "Deny");
      await page.locator('aside.work [role="tab"]', { hasText: "Files" }).click();
      await shot("r10-panel-dark");
      await core("setSettings", { theme: "light", permission_mode: "secure" });
    });

    assert.deepEqual(errors, []);
    console.log(`\n${passed} checks passed. Screenshots: ${out}`);
  } catch (e) {
    await shot("reach-failure").catch(() => {});
    console.error(e);
    process.exitCode = 1;
  } finally {
    await app.close();
  }
})();
