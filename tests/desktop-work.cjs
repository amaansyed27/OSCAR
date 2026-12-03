// Slice 08 Work mode in the desktop app: Add folder from the composer makes a project at home,
// the side canvas shows Files, a Terminal (the real OSCAR Box, then natively under Full access),
// Changes as diffs and a Browser; one short live turn writes a file after the owner allows it,
// with the trace card beside it. Both themes. Screenshots go to .oscar/evidence/slice08/.
// Usage: node tests/desktop-work.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const stamp = Date.now();
const data = path.join(root, ".oscar", `work-data-${stamp}`);
const folder = path.join(root, ".oscar", `work-sample-${stamp}`, "tip-calculator");
const pick = path.join(root, ".oscar", `work-pick-${stamp}.txt`);
const out = path.join(root, ".oscar", "evidence", "slice08");
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-120b";
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(path.join(folder, "src"), { recursive: true });
fs.mkdirSync(path.join(folder, ".oscar"), { recursive: true });
fs.writeFileSync(path.join(folder, "README.md"), "# Tip calculator\n\nSplits a bill and works out the tip.\n");
fs.writeFileSync(path.join(folder, "src", "app.js"), "// Tip calculator\nfunction split(total, people) {\n  return total / people;\n}\n\nmodule.exports = { split };\n");
fs.writeFileSync(path.join(folder, ".oscar", "rules.md"), "Plain JavaScript, two-space indent, no dependencies.\n");
fs.writeFileSync(pick, folder);

// A stand-in dev server for the Browser tab.
const server = http.createServer((_, res) => res.end("<!doctype html><body style='font:16px sans-serif;padding:24px'><h1>Tip calculator</h1><p>Hello from the dev server.</p></body>"));

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const port = server.address().port;
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_TEST_PICK_FOLDER_FILE: pick } });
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
  const park = () => page.mouse.move(700, 400);
  const tab = (name) => page.locator(".work .tabs button", { hasText: name }).click();
  const panelPage = () => page.context().pages().find((p) => p !== page && p.url().includes(`:${port}`));
  const terminal = async (command, expect) => {
    await tab("Terminal");
    await page.locator(".work .prompt input").fill(command);
    await page.keyboard.press("Enter");
    await until(`${command} ran`, async () => (await page.locator(".work .busy").count()) === 0 && (await page.locator(".work .ran").last().locator("pre").innerText()).includes(expect), 120000);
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

    await check("the composer's + offers Add folder; at home it starts a project named after the folder", async () => {
      await page.locator('.composer button[aria-label="Add"]').click();
      await shot("w17-add-menu-light");
      await page.locator(".addmenu button", { hasText: "Add folder" }).click();
      await until("the project", async () => (await page.locator(".chatbar .pname").innerText()) === "tip-calculator");
      await page.locator(".work").waitFor();
      assert.equal(await page.locator(".rail .item.proj").count(), 1);
      assert.match(await page.locator("header .folder").getAttribute("aria-label"), /tip-calculator/);
    });

    await check("Files lists the folder and opens a file", async () => {
      await tab("Files");
      await until("entries", async () => (await page.locator(".work .entry").count()) === 3);
      assert.deepEqual(await page.locator(".work .entry .ename").allInnerTexts(), [".oscar", "src", "README.md"]);
      await page.locator(".work .entry", { hasText: "src" }).click();
      await page.locator(".work .entry", { hasText: "app.js" }).click();
      await until("the file", async () => (await page.locator(".work pre.file").innerText()).includes("function split"));
      await shot("w18-files-light");
    });

    await check("the Terminal runs in the OSCAR Box on a copy, and what it made comes back", async () => {
      assert.equal(await page.locator(".work .tabs button", { hasText: "Terminal" }).locator(".reading").innerText(), "box");
      await terminal("ls src && printf '# Notes\\n\\nTip is a percent of the total.\\n' > NOTES.md && echo made notes", "made notes");
      assert.match(fs.readFileSync(path.join(folder, "NOTES.md"), "utf8"), /Tip is a percent/);
      assert.match(await page.locator(".work .ran").last().innerText(), /app\.js/);
      await shot("w19-terminal-box-light");
      await tab("Changes");
      await until("the change", async () => (await page.locator(".work .change .path").first().innerText()) === "NOTES.md");
    });

    await check("a live turn: OSCAR asks before writing, then the change shows as a diff, with the trace beside it", async () => {
      await page.locator("textarea").first().fill("In src/app.js add a function tip(total, percent) that returns total * percent / 100, export it next to split, and keep everything else. Use write_file once, then reply in one sentence.");
      await page.keyboard.press("Enter");
      let allowed = 0;
      await until("the reply", async () => {
        const allow = page.getByRole("button", { name: "Allow once" });
        if (await allow.isVisible().catch(() => false)) {
          if (!allowed) await shot("w20-approval-light");
          await allow.click();
          allowed++;
        }
        return (await page.locator(".turn .reply").count()) > 0 && !(await page.locator(".send.stop").isVisible());
      }, 180000);
      assert.ok(allowed >= 1, "the write asked first");
      const code = fs.readFileSync(path.join(folder, "src", "app.js"), "utf8");
      assert.match(code, /function tip\s*\(/);
      assert.match(code, /function split/);
      await tab("Changes");
      await until("the diff", async () => (await page.locator(".work .change .path").first().innerText()) === "src/app.js");
      assert.match(await page.locator(".work pre.diff").first().innerText(), /\+.*tip/);
      await page.locator(".work .trace").waitFor({ timeout: 3000 });
      await shot("w21-changes-trace-light");
    });

    await check("the trace pins, fades when idle and hides", async () => {
      await page.waitForTimeout(4500);
      assert.equal(await page.locator(".work .trace").count(), 0, "faded once idle");
      await page.locator(".work .trace-toggle").click();
      await page.locator(".work .trace").waitFor();
      await page.waitForTimeout(4500);
      assert.equal(await page.locator(".work .trace").count(), 1, "pinned stays");
      await page.locator(".work .trace-toggle").click();
      assert.equal(await page.locator(".work .trace").count(), 0, "hidden");
      await page.locator(".work .trace-toggle").click();
    });

    await check("the Browser shows a local page without driving it", async () => {
      await tab("Browser");
      await page.locator(".work .bar input").fill(`127.0.0.1:${port}`);
      await page.keyboard.press("Enter");
      // The panel's page is a native webview: its own target over CDP.
      await until("the page", async () => (await panelPage()?.locator("h1").innerText()) === "Tip calculator", 15000);
      await shot("w22-browser-light");
    });

    await check("a live turn: \"open … in your browser\" opens the Browser tab on that page", async () => {
      // Somewhere else first, so the turn has to bring the page back.
      await page.locator(".work .bar input").fill(`127.0.0.1:${port}/elsewhere`);
      await page.keyboard.press("Enter");
      await until("elsewhere", async () => panelPage()?.url().endsWith("/elsewhere"), 15000);
      await tab("Changes");
      await page.locator("textarea").first().fill(`Open 127.0.0.1:${port} in your browser. Use open_page, then reply in one short sentence.`);
      await page.keyboard.press("Enter");
      await until("the reply", async () => (await page.locator(".turn .reply").count()) > 1 && !(await page.locator(".send.stop").isVisible()), 120000);
      await until("the Browser tab", async () => (await page.locator('.work [role="tab"][aria-selected="true"]').innerText()).startsWith("Browser"), 10000);
      await until("the page", async () => panelPage()?.url().endsWith(`:${port}/`) && (await panelPage().locator("h1").innerText()) === "Tip calculator", 15000);
      await shot("w22b-open-page-light");
    });

    await check("under Full access the Terminal runs in the folder itself", async () => {
      await core("setSettings", { permission_mode: "full" });
      await page.reload();
      await page.locator(".work").waitFor();
      await park();
      assert.equal(await page.locator(".work .tabs button", { hasText: "Terminal" }).locator(".reading").innerText(), "here");
      await terminal("echo native> here.txt && echo done here", "done here");
      assert.match(fs.readFileSync(path.join(folder, "here.txt"), "utf8"), /native/);
      assert.match(await page.locator(".work .ran").last().locator(".place").innerText(), /here/);
      await shot("w23-terminal-here-light");
      await core("setSettings", { permission_mode: "secure" });
    });

    await check("dark theme at 1280×720", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.locator(".work").waitFor();
      await park();
      await tab("Changes");
      await page.locator(".work .change .row").nth(1).click();
      await shot("w24-changes-dark");
      await tab("Terminal");
      await shot("w25-terminal-dark");
      await tab("Files");
      await shot("w26-files-dark");
      await core("setSettings", { theme: "light" });
    });

    await check("closing the panel: the header toggle and the folder chip bring it back", async () => {
      await page.reload();
      await page.locator(".work").waitFor();
      await page.locator(".work .close").click();
      assert.equal(await page.locator(".work").count(), 0);
      assert.equal(await page.locator("header .side").getAttribute("aria-pressed"), "false");
      await page.locator("header .side").click();
      await page.locator(".work").waitFor();
      await page.locator(".work .close").click();
      await page.locator("header .folder").click();
      await page.locator(".work").waitFor();
      assert.equal(await page.locator('.work [role="tab"][aria-selected="true"]').innerText(), "Files");
    });

    assert.deepEqual(errors, []);
    console.log(`\n${passed} checks passed. Screenshots: ${out}`);
  } catch (e) {
    await shot("work-failure").catch(() => {});
    console.error(e);
    process.exitCode = 1;
  } finally {
    await app.close();
    server.close();
  }
})();
