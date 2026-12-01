// Three real MCP servers (filesystem, knowledge graph, fetch) used from live free-model turns
// in the real desktop app, in each permission mode; then the filesystem server is killed and
// the next call brings it back. Isolated data under .oscar/. Evidence goes to .oscar/ui-mcp/.
// Usage: node tests/desktop-mcp.cjs   (after `npm run ui:build` and `cargo build -p oscar-desktop`)
const desktop = require("./desktop-driver.cjs");
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");

const root = path.join(__dirname, "..");
const stamp = `ui-mcp-data-${Date.now()}`;
const data = path.join(root, ".oscar", stamp);
const notes = path.join(data, "notes");
const out = path.join(root, ".oscar", "ui-mcp");
fs.mkdirSync(out, { recursive: true });
fs.mkdirSync(notes, { recursive: true });
fs.writeFileSync(path.join(notes, "plan.md"), "# Demo plan\n\n- Record the demo video\n- Finish the pitch slides\n");
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-20b";
// Free accounts limit tokens per minute; let the window pass between live turns.
const GAP = Number(process.env.OSCAR_GAP_MS || 65000);

const shot = async (page, name) => {
  await page.mouse.move(600, 600);
  await page.waitForTimeout(300);
  await page.screenshot({ path: path.join(out, `${name}.png`) });
};

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const log = [];
  const say = (x) => {
    log.push(x);
    console.log(JSON.stringify(x));
  };
  page.on("pageerror", (e) => say(`page error: ${e.message}`));
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  const servers = async () => (await core("mcpServers")).status.map((s) => ({ name: s.name, state: s.state, tools: s.tools.length }));
  const theme = async (t) => {
    await core("setSettings", { theme: t });
    await page.reload();
    await page.locator(".shell").waitFor();
    await page.waitForFunction((t) => document.documentElement.dataset.theme === t, t);
  };
  const callsBefore = async () => (await core("toolCalls", {})).length;
  // Sends one message and answers each approval card in order; a missing answer means
  // no card was expected, and a card that shows up anyway is recorded and denied.
  const turn = async (mode, text, answers = []) => {
    const before = await callsBefore();
    await page.locator("textarea").fill(text);
    await page.keyboard.press("Enter");
    const cards = [];
    const deadline = Date.now() + 300000;
    await page.waitForTimeout(1500);
    while (Date.now() < deadline) {
      const card = page.locator('.ask[role=alertdialog]').first();
      if (await card.isVisible().catch(() => false)) {
        const tool = await card.getAttribute("aria-label");
        const answer = answers[cards.length] || "Deny";
        cards.push({ tool, answer });
        await page.waitForTimeout(500);
        // Like a person reaching for the card: the pointer leaves the rail first.
        await page.mouse.move(1000, 300);
        await page.waitForTimeout(400);
        await card.locator("button", { hasText: answer }).click({ timeout: 10000 }).catch(async (e) => {
          await page.screenshot({ path: path.join(out, "click-blocked.png") });
          throw e;
        });
        await page.waitForTimeout(800);
        continue;
      }
      if (!(await page.locator(".send.stop").count())) break;
      await page.waitForTimeout(500);
    }
    const notice = (await page.locator(".notice").last().innerText().catch(() => "")).replace(/\s+/g, " ").slice(0, 200);
    if (notice) say({ notice });
    const all = await core("toolCalls", {});
    const calls = all.slice(0, all.length - before).reverse().map((c) => ({ server: c.server, tool: c.tool, risk: c.risk, decision: c.decision || "ran", ok: c.ok }));
    const reply = (await page.locator(".turn .reply").last().innerText().catch(() => "")).slice(0, 240);
    say({ mode, text: text.replace(notes, "<notes>"), cards, calls, reply });
    await page.waitForTimeout(GAP);
    return { cards, calls };
  };
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("credentialAction", { id: "environment", free_account: true });
    await core("discoverModels", { provider: model.split("::")[0] });
    // The chosen model may be off by default in the catalog; the owner would switch it on.
    await core("toggleModel", { id: model, enabled: true });
    // A context size from the provider's own model card, entered as the owner would in Settings.
    if (process.env.OSCAR_CONTEXT) await core("registerModel", { provider: model.split("::")[0], model: model.split("::")[1], context: Number(process.env.OSCAR_CONTEXT) });
    // OSCAR answers only on a checked model (it must know the context size): free probes.
    const checked = await core("checkModels", { provider: model.split("::")[0], force: false });
    say({ checked: checked.models.filter((m) => m.model === model).map((m) => m.status ?? m.chat ?? m) });
    await core("setSettings", { model, ...(process.env.OSCAR_REASONING ? { reasoning: process.env.OSCAR_REASONING } : {}), permission_mode: "ask", background_models: false });
    await core("addConnector", { id: "filesystem", name: "filesystem", folder: notes });
    await core("addConnector", { id: "memory", name: "graph" });
    await core("addConnector", { id: "fetch", name: "fetch" });
    for (let i = 0; i < 120; i++) {
      const s = await servers();
      if (s.length === 3 && s.every((x) => x.state === "ready" || x.state === "failed")) break;
      await page.waitForTimeout(1000);
    }
    say({ servers: await servers() });
    for (const t of ["light", "dark"]) {
      await theme(t);
      await page.locator(".rail .item:has(> .label:text-is(\"Settings\"))").click();
      await page.locator(".sections button", { hasText: "Accounts" }).first().click();
      await page.locator(".inner h2", { hasText: "Accounts" }).waitFor();
      await page.waitForTimeout(500);
      await shot(page, `connections-three-${t}`);
      await page.locator(".rail .item:has(> .label:text-is(\"Conversation\"))").click();
    }
    await theme("light");
    await page.locator(".conversation").waitFor();

    await core("setSettings", { permission_mode: "ask" });
    await turn("ask", `Read plan.md in ${notes} and tell me its first item.`);
    await turn("ask", `In the knowledge graph, create an entity named "Demo day" of type "event" with the observation "Friday 5pm".`, ["Allow once"]);
    await turn("ask", "Fetch https://example.com and tell me the page title.");

    await core("setSettings", { permission_mode: "secure" });
    await turn("secure", `In the knowledge graph, add the observation "Bring HDMI adapter" to the entity "Demo day".`, ["For this conversation"]);
    await turn("secure", `Also add the observation "Charge the laptop" to "Demo day" in the knowledge graph.`);
    await turn("secure", `Overwrite plan.md in ${notes} with the single line "cancelled".`, ["Deny"]);
    say({ planUnchanged: fs.readFileSync(path.join(notes, "plan.md"), "utf8").includes("Record the demo video") });

    await core("setSettings", { permission_mode: "full" });
    await turn("full", `Write done.md in ${notes} containing the word shipped.`);
    await turn("full", `Search the knowledge graph for "Demo day" and list its observations.`);
    await turn("full", "Fetch https://example.org and tell me the page title.");
    say({ doneWritten: fs.existsSync(path.join(notes, "done.md")) });

    // Crash: kill the filesystem server's processes (their command line names this run's notes folder).
    const killed = execFileSync("powershell", ["-NoProfile", "-Command", `$p = Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*server-filesystem*' -and $_.CommandLine -like '*${stamp}*' -and $_.Name -notin @('oscar-desktop.exe','msedgewebview2.exe','powershell.exe') }; $p | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }; $p.Count`]).toString().trim();
    await page.waitForTimeout(3000);
    say({ killedProcesses: Number(killed), afterCrash: await servers() });
    await page.locator(".rail .item:has(> .label:text-is(\"Settings\"))").click();
    await page.locator(".sections button", { hasText: "Accounts" }).first().click();
    await page.waitForTimeout(800);
    await shot(page, "connections-after-crash-light");
    await page.locator(".rail .item:has(> .label:text-is(\"Conversation\"))").click();
    await turn("full", `List the files in ${notes}.`);
    say({ afterRecovery: await servers() });
    say({ activity: (await core("toolCalls", {})).length });
  } finally {
    fs.writeFileSync(path.join(out, "log.json"), JSON.stringify(log, null, 2));
    await app.close().catch((e) => console.log(e.message));
  }
})();
