// Opens Settings → Usage in the real desktop app on a data folder a live probe just filled
// (`live_usage::usage_bars_match_what_the_providers_report`), screenshots both themes and
// prints what the bars say, so they can be set beside the provider's own numbers.
// Usage: OSCAR_DATA_DIR=<the probe's PROBE_DATA> node tests/desktop-usage.cjs
const desktop = require("./desktop-driver.cjs");
const fs = require("node:fs");
const path = require("node:path");

const out = path.join(__dirname, "..", ".oscar", "ui-usage");
fs.mkdirSync(out, { recursive: true });
if (!process.env.OSCAR_DATA_DIR) throw new Error("Set OSCAR_DATA_DIR to the probe's folder.");

(async () => {
  const app = await desktop.launch({ env: { ...process.env } });
  const page = await app.firstWindow();
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  try {
    await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
    await page.locator(".shell").waitFor({ timeout: 20000 });
    for (const t of ["light", "dark"]) {
      await core("setSettings", { theme: t });
      await page.reload();
      await page.waitForFunction((t) => document.documentElement.dataset.theme === t, t);
      await page.locator(".rail .item:has(> .label:text-is(\"Settings\"))").click();
      await page.locator(".sections button", { hasText: "Usage" }).click();
      await page.waitForTimeout(1200);
      await page.mouse.move(600, 600);
      await page.screenshot({ path: path.join(out, `usage-${t}.png`) });
      if (t === "light") {
        const shelves = await page.locator(".stack").allInnerTexts();
        for (const s of shelves) console.log(s.replace(/\n+/g, " | "));
      }
    }
    await core("setSettings", { theme: "system" });
  } finally {
    await app.close().catch((e) => console.log(e.message));
  }
})();
