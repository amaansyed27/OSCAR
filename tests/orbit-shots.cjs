// Orbit's two views in the real app, from a fresh copy of the owner's data (Google really
// connected), at 1280×720 in both themes, and one live Registry search.
// Out: .oscar/evidence/slice06/final/.
const path = require("node:path");
const fs = require("node:fs");
const { launch } = require("./desktop-driver.cjs");
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const out = path.join(__dirname, "../.oscar/evidence/slice06/final");
fs.mkdirSync(out, { recursive: true });

(async () => {
  // A fresh copy each run: the owner's own folder is only ever read.
  const data = path.join(__dirname, `../.oscar/shots-${Date.now()}`);
  fs.mkdirSync(data, { recursive: true });
  const own = path.join(require("node:os").homedir(), ".oscar");
  for (const f of ["oscar.sqlite", "oscar.sqlite-wal", "oscar.sqlite-shm"]) if (fs.existsSync(path.join(own, f))) fs.copyFileSync(path.join(own, f), path.join(data, f));
  const app = await launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.waitForSelector("nav", { timeout: 20000 });
    await page.evaluate(() => window.__TAURI__.core.invoke && null).catch(() => {});
    const shot = async (name) => {
      // Google's apps load after the page; wait for them rather than shoot the loading line.
      await page.getByText("Reading Google's apps", { exact: false }).waitFor({ state: "detached", timeout: 30000 }).catch(() => {});
      await delay(500);
      await page.screenshot({ path: path.join(out, `${name}.png`) });
      console.log("shot", name);
    };
    // Through the view switch, as the owner would.
    const open = async (view) => {
      await page.getByRole("button", { name: /^Automations/ }).first().click();
      await delay(200);
      await page.getByRole("button", { name: /^Orbit/ }).first().click();
      await delay(2500); // the shelf, connections and Google's real tool lists
      await page.getByRole("radio", { name: view === "map" ? "Map" : "List" }).click();
      await page.mouse.move(1270, 715); // off the rail, which opens wide under the pointer
      await delay(400);
    };
    for (const theme of ["dark", "light"]) {
      await page.evaluate((t) => window.__TAURI__.core.invoke("oscar", { action: "setSettings", arg: { theme: t } }), theme);
      await page.reload();
      await page.waitForSelector("nav", { timeout: 20000 });
      await delay(800);
      await open("map");
      await shot(`map-google-${theme}`);
      await page.getByRole("button", { name: /^Obsidian/ }).first().click({ force: true });
      await shot(`map-obsidian-${theme}`);
      await page.getByRole("radio", { name: "Tricks" }).click();
      await shot(`map-tricks-${theme}`);
      await page.getByRole("radio", { name: "Reach" }).click();
      await open("list");
      await shot(`list-reach-${theme}`);
      await page.locator(".list .row", { hasText: "Google" }).first().click();
      await shot(`list-google-${theme}`);
      await page.getByRole("radio", { name: "Tricks" }).click();
      await shot(`list-tricks-${theme}`);
      await page.getByRole("radio", { name: "Reach" }).click();
    }
    // The Registry search, live, once.
    await open("map");
    await page.locator(".keys button", { hasText: "Add your own" }).click();
    await page.getByPlaceholder("Search the MCP Registry").fill("weather");
    await page.getByPlaceholder("Search the MCP Registry").press("Enter");
    await page.waitForSelector(".hits li", { timeout: 30000 });
    await shot("map-registry-light");
    if (errors.length) console.log("page errors:", errors.join(" | "));
  } finally {
    await app.close();
  }
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
