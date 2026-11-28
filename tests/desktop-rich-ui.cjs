// Rich replies and message actions driven by clicks, with no live models: a local fixture model
// and an isolated data folder. Covers personalisation reaching the prompt, a form round trip,
// the canvas (edit, change a selection, versions and restore, the sandboxed HTML preview),
// select-to-explain, edit and resend, branch and restore, the "why" view and the Again menu
// from the keyboard. Screenshots in both themes, at a narrow width and with reduced motion in
// .oscar/ui-rich-ui/.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-rich-ui.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `rich-ui-${Date.now()}`);
const out = path.join(root, ".oscar", "ui-rich-ui");
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(data, { recursive: true });

const FORM = '```oscar-ui\n{"version":1,"type":"form","title":"Trip details","fields":[{"id":"to","label":"Destination"},{"id":"days","label":"Days","kind":"number"},{"id":"pace","label":"Pace","kind":"choice","options":["Slow","Packed"]}],"submit":"Plan it"}\n```';
const PAGE = '<!doctype html>\n<h1 id="t">Counter</h1>\n<button id="b">Add one</button>\n<p id="n">0</p>\n<script>\nlet c = 0;\nb.onclick = () => (document.getElementById(\'n\').textContent = ++c);\n</script>';

// The fixture model answers by what the last message asks; the system prompt is kept to check
// personalisation.
const requests = [];
const hits = []; // every URL that reached the fixture, to catch a frame leaking by navigation
const server = http.createServer(async (req, res) => {
  hits.push(req.url);
  let body = "";
  for await (const b of req) body += b;
  const request = JSON.parse(body || "{}");
  requests.push(request);
  const messages = request.messages ?? [];
  if (!request.stream) {
    res.writeHead(200, { "Content-Type": "application/json" });
    return res.end(JSON.stringify({ choices: [{ message: { content: "{}" }, finish_reason: "stop" }] }));
  }
  const last = String(messages[messages.length - 1]?.content ?? "");
  let reply = "Plain answer. The mitochondria is the powerhouse of the cell, and that is all.";
  if (/shorter/i.test(last)) reply = "<h1>Short</h1>";
  else if (/^Explain /.test(last)) reply = "It means the part of the cell that makes energy.";
  else if (/trip form/i.test(last)) reply = `A few questions first.\n\n${FORM}`;
  else if (/^Trip details/.test(last)) reply = "Got it: a slow trip. Here is the plan.";
  else if (/counter page/i.test(last)) reply = "Here is the page.\n\n```html\n" + PAGE + "\n```";
  else if (/cats/i.test(last)) reply = "Cats sleep a lot.";
  else if (/dogs/i.test(last)) reply = "Dogs like walks.";
  res.writeHead(200, { "Content-Type": "text/event-stream" });
  res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: reply }, finish_reason: null }] })}\n\n`);
  res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { prompt_tokens: 100, completion_tokens: 20 } })}\n\ndata: [DONE]\n\n`);
});

const results = [];
const check = async (name, run) => {
  await run();
  results.push(name);
  console.log(`ok - ${name}`);
};

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data, OSCAR_FIXTURE_ENDPOINT: `http://127.0.0.1:${server.address().port}/v1` } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const until = async (what, test, ms = 30000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await test()) return;
      await page.waitForTimeout(250);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  const shot = async (name) => {
    await page.mouse.move(1100, 300);
    await page.waitForTimeout(350);
    await save(name, await page.screenshot());
  };
  // Windows can hold a just-written PNG for a moment (virus scan, indexer): retry the write briefly.
  const save = async (name, png) => {
    for (let i = 0; ; i++) {
      try {
        return fs.writeFileSync(path.join(out, `${name}.png`), png);
      } catch (e) {
        if (i >= 4 || !["UNKNOWN", "EBUSY", "EPERM"].includes(e.code)) throw e;
        await page.waitForTimeout(300);
      }
    }
  };
  const turns = page.locator(".conversation .turn");
  let before = 0;
  const say = async (text) => {
    before = requests.length;
    await page.locator(".composer textarea, textarea").first().fill(text);
    await page.locator(".send:not([disabled])").waitFor({ timeout: 10000 });
    await page.keyboard.press("Enter");
    await settled();
  };
  const settled = async () => {
    await until("the model", async () => requests.length > before, 30000);
    await page.locator(".send.stop").waitFor({ state: "detached", timeout: 30000 });
    await page.waitForTimeout(300);
  };
  const lastTurn = () => turns.last();
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("setSettings", { model: "fixture::fixture", reasoning: "auto", background_models: true, theme: "light", permission_mode: "secure" });
    await page.reload();
    await page.locator(".conversation").waitFor();

    await check("personalisation layers reach the prompt, in order", async () => {
      const settings = await core("settings");
      await core("setSettings", { personalization: { ...settings.personalization, name: "Test Owner", warmth: "more", emoji: "less", instructions: "Answer in British English.", areas: [{ name: "cooking", instructions: "Give metric units." }] } });
      await page.reload();
      await page.locator(".conversation").waitFor();
      await say("Tell me about cooking rice");
      const system = JSON.stringify(requests.at(-1).messages.filter((m) => m.role === "system"));
      assert.ok(system.includes("Test Owner"), "the name is in the prompt");
      assert.ok(system.includes("British English"), "global instructions are in the prompt");
      assert.ok(system.includes("metric units"), "the area's instructions apply when the message names it");
      assert.ok(system.indexOf("metric units") < system.indexOf("British English"), "the area outranks the global instructions");
      await say("Tell me about cats");
      const other = JSON.stringify(requests.at(-1).messages.filter((m) => m.role === "system"));
      assert.ok(!other.includes("metric units"), "the area stays out when the message is about something else");
    });

    await check("the why view shows what shaped a reply", async () => {
      await lastTurn().locator("button.act", { hasText: "Why" }).click();
      const why = lastTurn().locator(".why");
      await why.waitFor();
      assert.match(await why.innerText(), /Visuals/);
      await shot("why-light");
      await lastTurn().locator("button.act", { hasText: "Why" }).click();
    });

    await check("a form is filled and its answers come back as the next message", async () => {
      await say("Show me the trip form");
      const form = lastTurn().locator("section.view.form form");
      await form.waitFor();
      await shot("form-light");
      await form.getByLabel("Destination").fill("Goa");
      await form.getByLabel("Days").fill("4");
      await form.locator("label", { hasText: "Slow" }).or(form.getByRole("radio", { name: "Slow" })).or(form.locator("button", { hasText: "Slow" })).first().click();
      before = requests.length;
      await form.locator("button[type=submit]").click();
      await settled();
      const sent = requests.at(-1).messages.at(-1).content;
      assert.match(sent, /Destination: Goa/);
      assert.match(sent, /Days: 4/);
      await lastTurn().locator(".reply", { hasText: "Got it: a slow trip" }).waitFor();
      // The answered form stays read-only after a restart.
      await page.reload();
      await page.locator("section.view.form .done", { hasText: "Sent" }).waitFor();
    });

    await check("a code block opens in the canvas; edits, a changed selection and a restore are versions", async () => {
      await say("Make me a counter page");
      await lastTurn().locator("button", { hasText: "Open in canvas" }).first().click();
      const canvas = page.locator("aside.canvas");
      await canvas.waitFor();
      const versions = () => canvas.locator("select option").count();
      assert.equal(await versions(), 1);
      await canvas.locator(".cm-content").click();
      await page.keyboard.press("Control+End");
      await page.keyboard.type("\n<!-- edited -->");
      await page.keyboard.press("Control+s");
      await until("version 2", async () => (await versions()) === 2);
      // Change just a selection: select the heading line and ask.
      await canvas.locator(".cm-line", { hasText: "Counter" }).first().click({ clickCount: 3 });
      await canvas.locator("footer input").fill("make it shorter");
      before = requests.length;
      await canvas.locator("footer button[type=submit]").click();
      await until("version 3", async () => (await versions()) === 3, 30000);
      assert.match(await canvas.locator(".cm-content").innerText(), /<h1>Short<\/h1>/);
      assert.match(await canvas.locator(".cm-content").innerText(), /Add one/, "only the selection changed");
      await until("the aside", async () => (await page.locator(".asked .q").allInnerTexts()).some((t) => t.includes("Canvas change: make it shorter")), 10000).catch(async (e) => { console.log(await page.locator(".asked .q").allInnerTexts()); throw e; });
      assert.equal(await page.locator(".asked .q", { hasText: "Reply with only" }).count(), 0, "the working instructions stay hidden");
      await shot("canvas-light");
      // Version 1 is read-only until restored as the newest.
      await canvas.locator("select").selectOption({ index: 2 });
      await canvas.locator(".old").waitFor();
      assert.doesNotMatch(await canvas.locator(".cm-content").innerText(), /edited/);
      await canvas.locator(".old button", { hasText: "Restore" }).click();
      await until("version 4", async () => (await versions()) === 4);
      assert.doesNotMatch(await canvas.locator(".cm-content").innerText(), /edited|Short/);
    });

    await check("an HTML canvas previews in a sealed frame that runs but can't reach OSCAR", async () => {
      const canvas = page.locator("aside.canvas");
      await canvas.locator("button", { hasText: "Preview" }).click();
      const iframe = canvas.locator("iframe.preview");
      await iframe.waitFor();
      assert.equal(await iframe.getAttribute("sandbox"), "allow-scripts");
      let frame;
      await until("the preview frame", async () => (frame = page.frames().find((f) => f.url().startsWith("http://mcpapp.localhost/preview"))) && (await frame.locator("#b").count().catch(() => 0)) > 0);
      await frame.locator("#b").click();
      await frame.locator("#n", { hasText: "1" }).waitFor({ timeout: 5000 });
      // The newest version (4, version 1 restored) is what runs, not an older save.
      assert.equal(await frame.locator("h1").innerText(), "Counter", "the preview shows the newest version");
      const probe = await frame.evaluate(async () => ({
        origin: window.origin,
        invoke: await Promise.race([
          Promise.resolve().then(() => window.__TAURI_INTERNALS__?.invoke("oscar", { action: "setSettings", arg: { theme: "dark" } })).then((r) => (r === undefined ? "blocked" : "reached"), () => "blocked"),
          new Promise((r) => setTimeout(() => r("blocked (no answer)"), 4000)),
        ]),
        web: await fetch("https://example.com/").then(() => "reached", () => "blocked"),
        parent: (() => { try { return window.parent.document.title, "reached"; } catch { return "blocked"; } })(),
      }));
      fs.writeFileSync(path.join(out, "preview-probe.json"), JSON.stringify(probe, null, 1));
      assert.equal(probe.origin, "null");
      assert.ok(probe.invoke.startsWith("blocked"), probe.invoke);
      assert.equal(probe.web, "blocked");
      assert.equal(probe.parent, "blocked");
      await page.waitForTimeout(1000);
      assert.equal((await core("settings")).theme, "light", "the preview could not change a setting");
      await shot("canvas-preview-light");
      // A frame that sends itself somewhere else is stopped by the window's frame policy:
      // nothing reaches a local server.
      const port = server.address().port;
      const seen = hits.length;
      await frame.evaluate((p) => void (location.href = `http://127.0.0.1:${p}/leak?x=1`), port).catch(() => {});
      await page.waitForTimeout(1500);
      assert.ok(!hits.slice(seen).some((u) => u.startsWith("/leak")), "a navigation from the preview reached a local server");
      // An older version previews as that version.
      await canvas.locator("button", { hasText: "Edit" }).click();
      await canvas.locator("select").selectOption({ index: 1 });
      await canvas.locator(".old").waitFor();
      await canvas.locator("button", { hasText: "Preview" }).click();
      await until("version 3 in the preview", async () => {
        const f = page.frames().find((f) => f.url().startsWith("http://mcpapp.localhost/preview"));
        return f && (await f.locator("h1").innerText().catch(() => "")) === "Short";
      });
      await canvas.locator("button", { hasText: "Edit" }).click();
      await canvas.locator(".old button", { hasText: "Back to newest" }).click();
      await canvas.locator("button[aria-label='Close the canvas']").click();
      await canvas.waitFor({ state: "detached" });
    });

    await check("select-to-explain asks about the words, under the reply", async () => {
      const target = turns.filter({ hasText: "mitochondria" }).first();
      await target.locator(".reply").first().scrollIntoViewIfNeeded();
      await page.waitForTimeout(800); // the popup closes on scroll, as it should; let this one finish
      await target.locator(".reply").first().evaluate((el) => {
        const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
        let node;
        while ((node = walker.nextNode())) if (node.textContent.includes("mitochondria")) break;
        const at = node.textContent.indexOf("mitochondria");
        const range = document.createRange();
        range.setStart(node, at);
        range.setEnd(node, at + "mitochondria".length);
        getSelection().removeAllRanges();
        getSelection().addRange(range);
        node.parentElement.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
      });
      const pop = page.locator(".pop[role=toolbar]");
      await pop.waitFor();
      await save("select-light", await page.screenshot());
      before = requests.length;
      await pop.locator("button", { hasText: "Explain" }).click();
      await settled();
      await target.locator(".asked .q", { hasText: "mitochondria" }).waitFor();
      await target.locator(".asked .reply", { hasText: "makes energy" }).waitFor();
    });

    await check("edit and resend sets the old turn aside, and it can be restored", async () => {
      await say("Tell me about cats again");
      const turn = lastTurn();
      await turn.locator("button.act", { hasText: "Edit" }).click();
      const field = turn.locator("textarea");
      await field.fill("Tell me about dogs");
      before = requests.length;
      await turn.locator("button[type=submit]", { hasText: "Send" }).click();
      await settled();
      await lastTurn().locator(".reply", { hasText: "Dogs like walks" }).waitFor();
      const fold = page.locator(".aside .fold").last();
      await fold.waitFor();
      assert.match(await fold.innerText(), /Earlier version/);
      // The context the model got has dogs, not cats.
      assert.ok(!JSON.stringify(requests.at(-1).messages.slice(-3)).includes("cats again"));
      await fold.click();
      await page.locator(".aside .restore").last().click();
      await lastTurn().locator(".reply", { hasText: "Cats sleep" }).waitFor();
    });

    await check("branch sets later turns aside, and restore brings them back", async () => {
      const count = await turns.count();
      await turns.first().locator("button.act", { hasText: "Branch" }).click();
      await until("later turns folded", async () => (await turns.count()) < count);
      const folded = page.locator(".aside", { has: page.locator(".fold", { hasText: "by a branch" }) });
      await folded.locator(".fold").click();
      await shot("branch-light");
      await folded.locator(".restore").click();
      await until("turns back", async () => (await turns.count()) === count);
    });

    await check("the Again menu works from the keyboard", async () => {
      const again = lastTurn().locator("button.act", { hasText: "Again" });
      await again.focus();
      await page.keyboard.press("Enter");
      const menu = lastTurn().locator(".menu[role=menu]");
      await menu.waitFor();
      assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("role")), "menuitem");
      await page.keyboard.press("Escape");
      await menu.waitFor({ state: "detached" });
      assert.equal(await page.evaluate(() => document.activeElement?.textContent?.trim()), "Again");
      // Same model answers again as a new version.
      await again.click();
      before = requests.length;
      await menu.locator("button", { hasText: "Same model" }).click();
      await settled();
    });

    await check("the same surfaces read well dark, narrow and without motion", async () => {
      await core("setSettings", { theme: "dark" });
      await page.reload();
      await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
      await page.locator("section.view.form").first().scrollIntoViewIfNeeded();
      await shot("form-dark");
      await turns.filter({ hasText: "counter page" }).first().locator("button", { hasText: "Open in canvas" }).first().click();
      await page.locator("aside.canvas").waitFor();
      await shot("canvas-dark");
      await page.locator("aside.canvas button", { hasText: "Preview" }).click();
      await page.locator("aside.canvas iframe.preview").waitFor();
      await shot("canvas-preview-dark");
      await page.locator("aside.canvas button", { hasText: "Edit" }).click();
      await page.locator("aside.canvas button[aria-label='Close the canvas']").click();
      await lastTurn().locator("button.act", { hasText: "Why" }).click();
      await shot("why-dark");
      await page.setViewportSize({ width: 860, height: 720 }).catch(() => {});
      await page.emulateMedia({ reducedMotion: "reduce" }).catch(() => {});
      await page.waitForTimeout(400);
      await shot("narrow-dark");
      const wide = await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1);
      assert.ok(wide, "nothing overflows sideways at 860px");
      await core("setSettings", { theme: "light" });
      await page.reload();
      await page.waitForFunction(() => document.documentElement.dataset.theme === "light");
      await page.waitForTimeout(400);
      await shot("narrow-light");
    });

    assert.deepEqual(errors, [], "no page errors");
    console.log(`passed ${results.length} checks; ${requests.length} fixture requests; screenshots in ${out}`);
  } catch (e) {
    await shot("failure").catch(() => {});
    console.error(`not ok - ${e.message}`);
    if (errors.length) console.error(`page errors: ${errors.join(" | ").slice(0, 1500)}`);
    process.exitCode = 1;
  } finally {
    await core("setSettings", { theme: "system" }).catch(() => {});
    await app.close().catch(() => {});
    server.close();
  }
})();
