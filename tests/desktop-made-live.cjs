// Live, in the desktop app: a real free model is asked in plain words for a deck, a document as
// PDF and DOCX, and a LaTeX PDF, then for one change to a slide. Nothing names a tool; the
// model has to pick the wizards itself. Real OSCAR Box, isolated data folder, throttled (a few
// free requests each). Replies and the panel are shot in both themes to
// .oscar/evidence/slice07/made-live/. OSCAR_MODEL picks the model (default: Groq gpt-oss-120b).
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-made-live.cjs
const desktop = require("./desktop-driver.cjs");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `made-live-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice07", "made-live");
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-120b";
const only = (process.env.ONLY || "").split(",").filter(Boolean);
fs.mkdirSync(out, { recursive: true });

const ASKS = [
  { key: "deck", text: "make me a 5-slide deck on how to sleep better during exam season", want: (a) => a.kind === "deck" },
  { key: "doc", text: "write a one-page doc on starting a small balcony herb garden, as PDF and DOCX", want: (a) => a.kind === "doc" && a.versions[0].files.some((f) => f.endsWith(".pdf")) && a.versions[0].files.some((f) => f.endsWith(".docx")) },
  { key: "latex", text: "write a short LaTeX note explaining the Pythagorean theorem with one worked example, compiled to PDF", want: (a) => a.versions[0].files.some((f) => f.endsWith(".tex")) && a.versions[0].files.some((f) => f.endsWith(".pdf")) },
];
const report = [];
const log = (line) => (console.log(line), report.push(line));

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const until = async (what, test, ms) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if (await test()) return;
      await page.waitForTimeout(500);
    }
    throw new Error(`timed out waiting for ${what}`);
  };
  const shot = async (name) => {
    await page.mouse.move(640, 700);
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(out, `${name}.png`) });
  };
  // Sends like the owner, allows a card once if one asks, waits for the turn to end.
  const say = async (text) => {
    const before = await page.locator(".turn .reply").count();
    await page.locator("textarea").fill(text);
    await page.keyboard.press("Enter");
    let retries = 0;
    await until("the reply", async () => {
      const allow = page.locator("button", { hasText: "Allow once" });
      if (await allow.count()) await allow.first().click().catch(() => {});
      // A free provider can end a reply before a word; the app offers Retry, used like the owner would.
      const retry = page.getByRole("button", { name: "Retry" });
      if (retries < 2 && (await retry.count()) && !(await page.locator(".send.stop").count())) {
        retries++;
        const said = (await page.locator(".turn-error, [role=alert]").first().innerText().catch(() => "")).replace(/\s+/g, " ");
        // Wait as long as the app says the free quota needs, up to 10 minutes.
        const wait = Math.min(Number(said.match(/comes back in (\d+) s/)?.[1] ?? 25) + 5, 600);
        log(`    (provider error, retry ${retries} after ${wait} s: ${said.slice(0, 120)})`);
        await page.waitForTimeout(wait * 1000);
        await retry.first().click().catch(() => {});
      }
      return (await page.locator(".turn .reply").count()) > before && !(await page.locator(".send.stop").count());
    }, 1500000);
    const history = await core("history");
    const reply = [...history].reverse().find((m) => m.role === "assistant");
    return { reply, made: await core("artifactsOf", reply.id) };
  };
  const tools = async (replyId) => {
    // The reply's details as stored; the making tools named in them, in order of first mention.
    const d = JSON.stringify((await core("responseDetails", replyId).catch(() => null)) ?? {});
    const names = ["run_code", "make_deck", "make_document", "revise_artifact"];
    return names.map((n) => [n, d.indexOf(`"${n}"`)]).filter(([, i]) => i >= 0).sort((a, b) => a[1] - b[1]).map(([n]) => n);
  };
  let failed = 0;
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("credentialAction", { id: "environment", free_account: true });
    await core("setSettings", { model, search_mode: "off", background_models: false, theme: "light", permission_mode: "secure" });
    await page.reload();
    await page.locator(".conversation").waitFor();
    log(`model: ${model}`);

    let deck = null;
    for (const ask of ASKS) {
      if (only.length && !only.includes(ask.key)) continue;
      if (report.length > 1) await page.waitForTimeout(20000); // throttle free requests
      const { reply, made } = await say(ask.text);
      const used = await tools(reply.id);
      const hit = made.find(ask.want);
      log(`${hit ? "ok" : "not ok"} - ${ask.key}: "${ask.text}" -> tools [${used.join(", ")}], made ${made.map((a) => `${a.kind} "${a.title}" v${a.versions.length} [${a.versions.at(-1).files.join(", ")}] problems ${a.versions.at(-1).problems.length}`).join("; ") || "nothing"}`);
      log(`    reply: ${reply.content.replace(/\s+/g, " ").slice(0, 240)}`);
      // The card shows the thing: the reply is a line or two, and any page count it claims is the real one.
      if (hit) {
        const pages = hit.versions.at(-1).pages;
        const words = reply.content.split(/\s+/).filter(Boolean).length;
        const claims = [...reply.content.matchAll(/\b(one|two|three|1|2|3)[‑-]?\s?pages?\b/gi)].map((m) => ({ one: 1, two: 2, three: 3 })[m[1].toLowerCase()] ?? Number(m[1]));
        const honest = claims.every((n) => n === pages);
        log(`    ${hit.kind}: ${pages} page(s); reply ${words} words${claims.length ? `, claims ${claims.join("/")} page(s)` : ""}`);
        if (words > 80 || !honest) {
          log(`not ok - ${ask.key}: the reply ${words > 80 ? "repeats the content" : "claims a page count the card doesn't show"}`);
          failed++;
        }
      }
      if (!hit) failed++;
      if (hit && ask.key === "deck") deck = hit;
      if (hit) {
        await page.locator(".made .card", { has: page.locator("b", { hasText: hit.title }) }).last().click();
        await page.locator("aside.sheet .stage img.page").waitFor({ timeout: 30000 }).catch(() => {});
        await shot(`${ask.key}-light`);
      }
    }

    if (deck && (!only.length || only.includes("revise"))) {
      await page.waitForTimeout(20000);
      const { reply } = await say("make slide 3 a quote");
      const used = await tools(reply.id);
      const after = await core("artifact", deck.id);
      const v = after.versions.at(-1);
      const ok = after.versions.length === deck.versions.length + 1;
      log(`${ok ? "ok" : "not ok"} - revise: "make slide 3 a quote" -> tools [${used.join(", ")}], ${after.title} now v${v.n} (${v.note})`);
      log(`    reply: ${reply.content.replace(/\s+/g, " ").slice(0, 240)}`);
      if (!ok) failed++;
      await page.locator(".made .card", { has: page.locator("b", { hasText: after.title }) }).first().click();
      await page.locator("aside.sheet .strip .thumb").nth(2).click().catch(() => {});
      await page.waitForTimeout(800);
      await shot("revise-light");
    }

    await core("setSettings", { theme: "dark" });
    await page.reload();
    await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
    const cards = page.locator(".made .card");
    for (let i = 0; i < (await cards.count()); i++) {
      await cards.nth(i).click();
      await page.waitForTimeout(900);
      await shot(`panel-${i + 1}-dark`);
    }
    if (errors.length) log(`page errors: ${errors.join(" | ")}`);
  } catch (e) {
    failed++;
    log(`not ok - ${e.message}`);
    await shot("failure").catch(() => {});
  } finally {
    fs.writeFileSync(path.join(out, "run.txt"), report.join("\n") + "\n");
    await core("setSettings", { theme: "system" }).catch(() => {});
    await app.close().catch(() => {});
    process.exitCode = failed ? 1 : 0;
  }
})();
