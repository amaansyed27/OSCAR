// What OSCAR makes, in the real window: a fixture model asks for a deck, a document and one
// changed slide; the real OSCAR Box makes them. Then the cards under the replies, the sheet
// beside the conversation (page at full width, filmstrip, "Change slide N" into the composer,
// the version trail, Save as) are driven by clicks. Screenshots in both themes go to
// .oscar/evidence/slice07/made/. Needs the box (box/build.ps1, then live_box set_up).
// Open and Show in folder are clicked too: the deck opens in PowerPoint and its file is shown in
// Explorer; both are checked from Windows' side, then exactly those windows are closed again.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-made.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const { execFileSync } = require("node:child_process");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `made-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice07", "made");
const saveFile = path.join(data, "save-as.txt");
const savedTo = path.join(data, "saved", "copy.pdf");
fs.mkdirSync(path.dirname(savedTo), { recursive: true });
fs.mkdirSync(out, { recursive: true });
fs.writeFileSync(saveFile, savedTo);

const DECK = {
  title: "OSCAR Box", subtitle: "A sealed place to make things", theme: "dawnlight",
  slides: [
    { layout: "title", title: "OSCAR Box", subtitle: "A sealed place to make things" },
    { layout: "statement", title: "The idea", text: "Code runs in a box that can't see your PC." },
    { layout: "points", title: "What it holds", points: ["Python: pandas, matplotlib, python-pptx", "Node: pptxgenjs, docx", "Typst and LaTeX for documents", "LibreOffice to turn Office files into PDF"] },
    { layout: "numbers", title: "Limits per run", numbers: [{ value: "300 s", label: "wall clock" }, { value: "3 GB", label: "memory" }, { value: "0", label: "network, unless asked" }] },
    { layout: "closing", title: "Thanks", subtitle: "Ask for a change to any slide" },
  ],
};
const DOC = {
  title: "The OSCAR Box", subtitle: "How making things stays safe", theme: "paper", author: "OSCAR", formats: ["pdf", "docx"],
  sections: [
    { heading: "Why a box", text: "OSCAR writes and runs code to make documents and decks. That code runs in a **sealed** Debian system, not on Windows.\n\n- No Windows drives inside\n- No network unless you allow it" },
    { heading: "Versions", text: "Every change makes a new version. Old versions are kept read-only.", table: { head: ["Tool", "Use"], rows: [["Typst", "PDF documents"], ["python-pptx", "Decks"]] } },
  ],
};

// The fixture model: the owner's words pick the tool; after the tool answers, a short reply.
const requests = [];
const server = http.createServer(async (req, res) => {
  let body = "";
  for await (const b of req) body += b;
  const request = JSON.parse(body || "{}");
  requests.push(request);
  const messages = request.messages ?? [];
  if (!request.stream) {
    res.writeHead(200, { "Content-Type": "application/json" });
    return res.end(JSON.stringify({ choices: [{ message: { content: "{}" }, finish_reason: "stop" }] }));
  }
  res.writeHead(200, { "Content-Type": "text/event-stream" });
  const send = (delta) => res.write(`data: ${JSON.stringify({ choices: [{ delta, finish_reason: null }] })}\n\n`);
  const end = (finish) => res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: finish }], usage: { prompt_tokens: 100, completion_tokens: 20 } })}\n\ndata: [DONE]\n\n`);
  const last = messages[messages.length - 1] ?? {};
  const asked = typeof last.content === "string" ? last.content : JSON.stringify(last.content ?? "");
  let call = null;
  if (last.role === "user" && /a deck/i.test(asked)) call = ["make_deck", DECK];
  else if (last.role === "user" && /a document/i.test(asked)) call = ["make_document", DOC];
  else if (last.role === "user" && /slide 2/i.test(asked)) call = ["revise_artifact", { artifact: 1, part: "slide 2", replacement: { layout: "statement", title: "The idea", text: "Code runs in a box that cannot see your files." } }];
  if (call) {
    send({ tool_calls: [{ index: 0, id: `call_${requests.length}`, type: "function", function: { name: call[0], arguments: JSON.stringify(call[1]) } }] });
    return end("tool_calls");
  }
  send({ content: last.role === "tool" ? "Done. It is open beside the conversation when you click it." : "Ready." });
  end("stop");
});

const results = [];
const check = async (name, run) => {
  await run();
  results.push(name);
  console.log(`ok - ${name}`);
};
const ps = (script) => execFileSync("powershell", ["-NoProfile", "-Command", `${script}; exit 0`], { encoding: "utf8" }).trim();
// Explorer windows showing a folder, by path; PowerPoint's window titles.
const explorerAt = () => ps("(New-Object -ComObject Shell.Application).Windows() | % { $_.Document.Folder.Self.Path }").split(/\s*\n/).filter(Boolean);
const powerpoint = () => ps("Get-Process POWERPNT -ErrorAction SilentlyContinue | % { $_.MainWindowTitle }");
const shot = async (page, name) => {
  await page.mouse.move(640, 700);
  await page.waitForTimeout(350);
  await page.screenshot({ path: path.join(out, `${name}.png`) });
};

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_TEST_SAVE_AS_FILE: saveFile, OSCAR_FIXTURE_ENDPOINT: `http://127.0.0.1:${server.address().port}/v1` } });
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
  let replies = 0;
  // Sends, allows the making tool once if a card asks, and waits for the turn to end.
  const say = async (text) => {
    replies = await page.locator(".turn .reply").count();
    await page.locator("textarea").fill(text);
    await page.locator(".send:not([disabled])").waitFor({ timeout: 10000 });
    await page.keyboard.press("Enter");
    await until("the reply", async () => {
      const allow = page.locator("button", { hasText: "Allow once" });
      if (await allow.count()) await allow.first().click().catch(() => {});
      return (await page.locator(".turn .reply").count()) > replies;
    }, 240000);
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 240000 });
  };
  const card = (title) => page.locator(".made .card", { has: page.locator("b", { hasText: new RegExp(`^${title}$`) }) });
  const sheet = () => page.locator("aside.sheet");
  const loaded = (img) => img.evaluate((el) => el.complete && el.naturalWidth > 0);
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("setSettings", { model: "fixture::fixture", background_models: false, theme: "light", permission_mode: "secure" });
    await page.reload();
    await page.locator(".conversation").waitFor();

    await check("a deck made in the box shows as a card under its reply: cover, title, size, v1", async () => {
      await say("Make me a deck about the OSCAR Box");
      const c = card("OSCAR Box");
      await c.waitFor({ timeout: 30000 });
      await until("the cover", async () => (await c.locator(".cover img").count()) && loaded(c.locator(".cover img")));
      assert.match(await c.innerText(), /Deck · 5 slides/);
      assert.match(await c.locator(".v").innerText(), /^v1$/);
    });

    await check("the card opens the sheet: the page fills the sheet's width, the filmstrip has every slide", async () => {
      await card("OSCAR Box").click();
      await sheet().waitFor();
      const img = sheet().locator(".stage img.page");
      await until("the page", async () => (await img.count()) && loaded(img));
      const [pw, sw] = [await img.evaluate((e) => e.getBoundingClientRect().width), await sheet().evaluate((e) => e.getBoundingClientRect().width)];
      assert.ok(pw >= sw - 46, `page ${pw}px in a ${sw}px sheet`);
      assert.equal(await sheet().locator(".strip .thumb").count(), 5);
      await until("thumbnails", async () => (await sheet().locator(".strip .thumb img").count()) === 5);
      await shot(page, "deck-light");
    });

    await check("a filmstrip click shows that slide, and Change slide N puts the words in the composer", async () => {
      await sheet().locator(".strip .thumb").nth(2).click();
      await until("slide 3", async () => /slide 3 \/ 5/.test(await sheet().locator(".count").innerText()));
      await page.keyboard.press("ArrowRight");
      await until("slide 4", async () => /slide 4 \/ 5/.test(await sheet().locator(".count").innerText()));
      await sheet().getByRole("button", { name: "Change slide 4…" }).click();
      await until("the composer", async () => (await page.locator("textarea").inputValue()).startsWith("In “OSCAR Box”, change slide 4: "));
      await page.locator("textarea").fill("");
    });

    await check("Save as copies the chosen file where the owner picks", async () => {
      await sheet().getByRole("radio", { name: "PDF" }).click();
      await sheet().getByRole("button", { name: "Save as…" }).click();
      await until("the copy", async () => fs.existsSync(savedTo) && fs.statSync(savedTo).size > 1000);
      await sheet().locator(".status", { hasText: "Saved to" }).waitFor();
    });

    await check("Open starts PowerPoint on the deck; Show in folder shows its file in Explorer", async () => {
      assert.equal(powerpoint(), "", "PowerPoint is not already open, so closing it later closes only this");
      const before = explorerAt();
      await sheet().getByRole("radio", { name: "PPTX" }).click();
      await sheet().getByRole("button", { name: "Open" }).click();
      await until("PowerPoint with the deck", async () => /OSCAR/.test(powerpoint()), 60000);
      await page.waitForTimeout(1500);
      await shot(page, "open-clicked-light");
      ps("Get-Process POWERPNT | Stop-Process -Force");
      await sheet().getByRole("button", { name: "Show in folder" }).click();
      let shown = [];
      await until("an Explorer window on the deck's folder", async () => (shown = explorerAt().filter((f) => !before.includes(f))).length > 0, 20000);
      assert.ok(shown.some((f) => f.startsWith(data)), `Explorer shows ${shown}`);
      for (const f of shown) ps(`(New-Object -ComObject Shell.Application).Windows() | ? { $_.Document.Folder.Self.Path -eq '${f.replaceAll("'", "''")}' } | % { $_.Quit() }`);
      console.log(`    PowerPoint opened the deck; Explorer showed ${shown.join(", ")} (both closed again)`);
    });

    await check("a changed slide is a new version: the card says v2, the trail shows both, v1 stays read-only", async () => {
      await say("Change slide 2 so it says files");
      await until("v2 on the card", async () => /^v2$/.test(await card("OSCAR Box").locator(".v").innerText()), 30000);
      await card("OSCAR Box").click();
      await until("the trail", async () => (await sheet().locator(".trail button").count()) === 2);
      assert.equal(await sheet().locator(".trail button.on").innerText(), "2");
      await sheet().locator(".strip .thumb").nth(1).click();
      await shot(page, "deck-v2-light");
      await sheet().locator(".trail button", { hasText: "1" }).click();
      await sheet().locator(".note", { hasText: "kept, read-only" }).waitFor();
      assert.equal(await sheet().getByRole("button", { name: /^Change slide/ }).count(), 0, "an old version is not changed from here");
    });

    await check("a document opens as a portrait page at the sheet's width", async () => {
      await say("Make me a document about the box");
      await card("The OSCAR Box").waitFor({ timeout: 30000 });
      assert.match(await card("The OSCAR Box").innerText(), /Document · \d+ pages?/);
      await card("The OSCAR Box").click();
      const img = sheet().locator(".stage img.page");
      await until("the doc page", async () => (await sheet().locator(".title b").innerText()) === "The OSCAR Box" && (await img.count()) && loaded(img));
      const r = await img.evaluate((e) => e.naturalHeight / e.naturalWidth);
      assert.ok(r > 1.3, `portrait (${r})`);
      await shot(page, "doc-light");
    });

    await check("the same screens read well in the dark theme", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
      await card("OSCAR Box").waitFor({ timeout: 20000 });
      await card("OSCAR Box").click();
      await until("the page", async () => (await sheet().locator(".stage img.page").count()) > 0);
      await page.waitForTimeout(400);
      await shot(page, "deck-dark");
      await card("The OSCAR Box").click();
      await page.waitForTimeout(600);
      await shot(page, "doc-dark");
      await sheet().getByRole("button", { name: "Close" }).click();
      await sheet().waitFor({ state: "detached" });
    });

    assert.deepEqual(errors, [], "no page errors");
    console.log(`passed ${results.length} checks; ${requests.length} fixture requests; screenshots in ${out}`);
  } catch (e) {
    await shot(page, "failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    process.exitCode = 1;
  } finally {
    await core("setSettings", { theme: "system" }).catch(() => {});
    await app.close().catch(() => {});
    server.close();
  }
})();
