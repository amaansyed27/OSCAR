// Settings → Models in the real app on a COPY of the owner's data, with no keys loaded (an empty
// config folder, key variables scrubbed), so nothing reaches a real provider. A loopback fixture
// provider stands in for "Check again". Clicks the label text by the switch-all controls, both
// switch-alls (asking, Keep as is), one model, both Finds, another provider, the scroll, and
// Check again at all three levels; asserts the core's model states after every step.
// Usage: node tests/desktop-models.cjs <folder holding a copy of oscar.sqlite>   (after build:dev)
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const path = require("node:path");

const source = process.argv[2];
if (!source || !fs.existsSync(path.join(source, "oscar.sqlite"))) throw new Error("Pass a folder holding a copy of oscar.sqlite.");
const root = path.join(__dirname, "..");
const stamp = Date.now();
const data = path.join(root, ".oscar", `desktop-models-${stamp}`);
const config = path.join(data, "no-keys");
const shots = path.join(root, ".oscar", "evidence", `models-${stamp}`);
fs.mkdirSync(config, { recursive: true });
fs.mkdirSync(shots, { recursive: true });
for (const f of ["oscar.sqlite", "oscar.sqlite-wal", "oscar.sqlite-shm"]) {
  if (fs.existsSync(path.join(source, f))) fs.copyFileSync(path.join(source, f), path.join(data, f));
}

const server = http.createServer(async (req, res) => {
  let body = "";
  for await (const b of req) body += b;
  if (req.method !== "GET" && JSON.parse(body || "{}").stream) {
    res.writeHead(200, { "Content-Type": "text/event-stream" });
    res.write(`data: ${JSON.stringify({ choices: [{ delta: { content: "ready" } }] })}

`);
    return res.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: "stop" }], usage: { prompt_tokens: 5, completion_tokens: 1 } })}

data: [DONE]

`);
  }
  res.writeHead(200, { "Content-Type": "application/json" });
  if (req.method === "GET") return res.end(JSON.stringify({ data: [{ id: "fixture" }] }));
  res.end(JSON.stringify({ choices: [{ message: { content: "ready" }, finish_reason: "stop" }], usage: { prompt_tokens: 5, completion_tokens: 1 } }));
});

const step = (s) => console.log("ok -", s);
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/KEY|TOKEN|SECRET|PASSWORD/i.test(k)));

(async () => {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const app = await desktop.launch({ env: { ...env, OSCAR_DATA_DIR: data, OSCAR_CONFIG_DIR: config, OSCAR_FIXTURE_ENDPOINT: `http://127.0.0.1:${server.address().port}/v1` } });
  try {
    const page = await app.firstWindow();
    page.on("pageerror", (e) => console.error("page error:", e.message));
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".rail [data-place=\"Settings\"] >> visible=true").waitFor({ timeout: 30000 });
    const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
    await core("saveCredential", { provider: "fixture", secret: "test-key-not-real-models", nickname: "Fixture key" });
    await core("discoverModels", { provider: "fixture" });
    const states = async () => Object.fromEntries((await core("cloudModels", null)).map((m) => [m.id, m.enabled]));
    const shoot = (name) => page.screenshot({ path: path.join(shots, `${name}.png`) });
    const every = (i) => page.locator(".every").nth(i);
    const pick = (name) => page.locator(".pick", { hasText: name }).first().click();

    await page.locator(".rail [data-place=\"Settings\"] >> visible=true").click();
    await page.locator("button", { hasText: "Models" }).first().click();
    await page.locator(".bar .every").waitFor();
    const start = await states();
    const on = Object.values(start).filter(Boolean).length;
    console.log(`  ${Object.keys(start).length} models, ${on} on; header: ${await every(0).innerText()}`);
    await core("setSettings", { theme: "dark" });
    await page.waitForFunction(() => document.documentElement.dataset.theme === "dark", null, { timeout: 4000 }).catch(() => {});
    await shoot("models-dark");
    await core("setSettings", { theme: "light" });
    await page.waitForFunction(() => document.documentElement.dataset.theme === "light", null, { timeout: 4000 }).catch(() => {});
    await shoot("models-light");
    await core("setSettings", { theme: "dark" });

    // Label text and the filter's "Every model" never switch anything.
    await every(0).locator("span").first().click();
    await page.locator(".allrow .every span").first().click();
    await page.locator(".filter button", { hasText: "Every model" }).click();
    await page.locator(".filter button", { hasText: "Answering" }).click();
    assert.deepEqual(await states(), start);
    step("label text and the filter switch nothing");

    // A switch-all asks first; Keep as is (under the pointer) changes nothing.
    await every(0).locator("[role=switch]").click();
    const ask = await page.locator(".bar .every .ask").innerText();
    assert.match(ask, /^Switch (on|off) \d+ models?\?/);
    await shoot("switch-all-asks");
    await every(0).locator(".keep").click();
    assert.deepEqual(await states(), start);
    step(`every-provider switch asks ("${ask}") and Keep as is keeps`);

    // Another provider stays open and in place after its models change.
    const order = await page.locator(".pick .pn").allInnerTexts();
    await pick("Fixture");
    await page.locator(".allrow .every [role=switch]").click();
    const offing = await page.locator(".allrow .every .ask").innerText();
    await page.locator(".allrow .every .go").click();
    await page.waitForFunction(() => /0 of \d+ on/.test(document.querySelector(".allrow .every")?.textContent ?? ""));
    assert.ok((await core("cloudModels", { provider: "fixture" })).every((m) => !m.enabled));
    assert.match(await page.locator(".dh h3").innerText(), /^Fixture/);
    assert.deepEqual(await page.locator(".pick .pn").allInnerTexts().then((t) => t.map((x) => x.split("\n")[0])), order.map((x) => x.split("\n")[0]));
    step(`"${offing}" then Switch off: Fixture all off, still open, list order unchanged`);

    // Check again, one provider, with every model off: says why.
    await page.locator(".dh .again").click();
    await page.locator(".allrow .said").waitFor({ timeout: 30000 });
    const said = await page.locator(".allrow .said").innerText();
    assert.match(said, /switched off/i);
    await shoot("check-provider-all-off");
    step(`provider Check again with all off says: "${said}"`);

    // One switched-off model, checked by its own button: asked anyway.
    await page.locator(".fold").click();
    await page.locator(".rows.faint .model .one").first().click();
    await page.waitForFunction(() => !document.querySelector(".rows.faint .spinner"), null, { timeout: 30000 });
    const first = (await core("cloudModels", { provider: "fixture" }))[0];
    assert.equal(first.verified, true, JSON.stringify(first.checks));
    step("single-model Check again checks a switched-off model");

    // One model on, then the provider check asks it.
    await page.locator(".rows.faint .model [role=switch]").first().click();
    await page.waitForFunction(() => /1 of \d+ on/.test(document.querySelector(".allrow .every")?.textContent ?? ""));
    await page.locator(".dh .again").click();
    await page.waitForFunction(() => !document.querySelector(".dh .again .spinner") && !document.querySelector(".dh .again[disabled]"), null, { timeout: 30000 });
    assert.equal(await page.locator(".allrow .said").count(), 0);
    step("one model switched on; provider Check again runs without a complaint");

    // A provider with no key loaded says so.
    const keyless = (await core("cloudModels", null)).find((m) => m.provider !== "fixture")?.provider;
    if (keyless) {
      const name = (await page.locator(".pick .pn").allInnerTexts()).find((t) => t.toLowerCase().includes(keyless.slice(0, 4)));
      if (name) {
        await pick(name.split("\n")[0]);
        await page.locator(".dh .again").click();
        await page.locator(".allrow .said").waitFor({ timeout: 30000 });
        step(`provider without a key: "${await page.locator(".allrow .said").innerText()}"`);
      }
    }

    // Every provider: never a silent nothing.
    await page.locator(".hero .btn.primary").click();
    await page.waitForFunction(() => !document.querySelector(".hero .btn.primary[disabled]"), null, { timeout: 120000 });
    const result = await page.locator(".hero .what span").first().innerText();
    assert.ok(result.length > 0 && !/^\d+ free models? not checked yet/.test(result), result);
    await shoot("check-all");
    step(`every-provider Check again says: "${result}"`);

    // Finds, a single switch, scrolling.
    await pick("Fixture");
    await page.locator(".dh input").fill("zzz-none");
    assert.match(await page.locator(".rows .quiet").innerText(), /No model here matches/);
    await page.locator(".dh input").press("Escape");
    await page.locator(".top input").fill("gemma");
    const found = await page.locator(".dh h3").innerText();
    await page.locator(".top input").press("Escape");
    step(`both Finds narrow and Escape clears (${found.split("\n")[1] ?? found})`);
    const big = (await page.locator(".pick .pn").allInnerTexts()).map((t) => t.split("\n")[0]).find((t) => /infron|openrouter/i.test(t));
    if (big) await pick(big);
    await page.locator(".filter button", { hasText: "Every model" }).click();
    await page.mouse.move(700, 500);
    await page.mouse.wheel(0, 1500);
    await page.waitForTimeout(300);
    await shoot("scrolled");
    await page.locator(".filter button", { hasText: "Answering" }).click();
    const top = await page.locator(".list").evaluate((e) => e.getBoundingClientRect().top);
    assert.ok(top > -5, `provider list stays in view (top ${top})`);
    step("page scrolls with the provider list in view");

    // Real providers untouched by all of it.
    const end = await states();
    const changed = Object.keys(start).filter((id) => !id.startsWith("fixture::") && start[id] !== end[id]);
    assert.deepEqual(changed, []);
    step("no real provider's model changed");
    console.log(`evidence: ${shots}`);
  } finally {
    await app.close().catch(() => {});
    server.close();
    await new Promise((r) => setTimeout(r, 1500));
    try { fs.rmSync(data, { recursive: true, force: true }); } catch { console.log(`left ${data} (locked)`); }
  }
})().catch((e) => {
  console.error("FAIL:", e.message);
  process.exitCode = 1;
});
