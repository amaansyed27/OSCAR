// Orbit's three directions in the real app, from a copy of the owner's data: Reach, Tricks and
// Google's detail, at 1280×720 in both themes. Out: .oscar/evidence/slice06/orbit-options/.
const path = require("node:path");
const fs = require("node:fs");
const { launch } = require("./desktop-driver.cjs");
const delay = (ms) => new Promise((r) => setTimeout(r, ms));
const out = path.join(__dirname, "../.oscar/evidence/slice06/orbit-options");
fs.mkdirSync(out, { recursive: true });

(async () => {
  const data = path.join(__dirname, "../.oscar/shots-data");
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
      await delay(500);
      await page.screenshot({ path: path.join(out, `${name}.png`) });
      console.log("shot", name);
    };
    for (const theme of ["dark", "light"]) {
      await page.evaluate((t) => window.__TAURI__.core.invoke("oscar", { action: "setSettings", arg: { theme: t } }), theme);
      await page.reload();
      await page.waitForSelector("nav", { timeout: 20000 });
      await delay(800);
      for (const look of ["a", "b", "c"]) {
        await page.evaluate((l) => localStorage.setItem("orbit.look", l), look);
        await page.getByRole("button", { name: /^Automations/ }).first().click();
        await delay(200);
        await page.getByRole("button", { name: /^Orbit/ }).first().click();
        await delay(2500); // the shelf, connections and Google's real tool lists
        if (look === "a") {
          await shot(`${look}-reach-google-${theme}`);
          await page.getByRole("button", { name: "Gmail", exact: false }).first().click().catch(() => {});
          await shot(`${look}-google-gmail-${theme}`);
          await page.getByRole("button", { name: "Tricks" }).first().click();
          await shot(`${look}-tricks-${theme}`);
        } else if (look === "b") {
          await shot(`${look}-reach-google-${theme}`);
          await page.locator(".map .body").nth(3).click().catch(() => {});
          await shot(`${look}-detail-${theme}`);
          await page.getByRole("button", { name: "Tricks" }).first().click();
          await shot(`${look}-tricks-${theme}`);
        } else {
          await shot(`${look}-reach-tricks-${theme}`);
          await page.locator(".ledger .head").first().click();
          await shot(`${look}-google-open-${theme}`);
        }
      }
    }
    // The searches, live, once.
    await page.evaluate(() => localStorage.setItem("orbit.look", "a"));
    await page.getByRole("button", { name: /^Automations/ }).first().click();
    await page.getByRole("button", { name: /^Orbit/ }).first().click();
    await delay(1500);
    await page.getByRole("button", { name: "Add your own" }).first().click();
    await page.getByPlaceholder("Search the MCP Registry").fill("weather");
    await page.getByPlaceholder("Search the MCP Registry").press("Enter");
    await page.waitForSelector(".hits li", { timeout: 30000 });
    await shot("a-registry-search-light");
    await page.getByRole("button", { name: "Tricks" }).first().click();
    await page.getByPlaceholder("Find a skill on skills.sh").fill("pdf");
    await page.getByPlaceholder("Find a skill on skills.sh").press("Enter");
    await page.waitForSelector(".tricks ul li button", { timeout: 30000 });
    await shot("a-skills-search-light");
    if (errors.length) console.log("page errors:", errors.join(" | "));
  } finally {
    await app.close();
  }
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
