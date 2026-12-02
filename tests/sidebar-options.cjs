// Slice 08 options stop: the three sidebar directions, shot at 1280×720 in light and dark.
// Set 1 is the owner's real data (no OSCAR_DATA_DIR; the theme is set on the page only, so no
// setting is written). Set 2 is the Made-library test folder (things earlier live runs really
// made), with three SAMPLE project names, since projects don't exist until step 2.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/sidebar-options.cjs
const desktop = require("./desktop-driver.cjs");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const out = path.join(root, ".oscar", "evidence", "slice08", "sidebar-options");
fs.mkdirSync(out, { recursive: true });
const sets = [
  { name: "real", dataDir: null, query: "" },
  { name: "made-sample-projects", dataDir: path.join(root, ".oscar", "made-library-1796214555674"), query: "&projects=sample" },
];

(async () => {
  for (const set of sets) {
    const env = { ...process.env };
    delete env.OSCAR_DATA_DIR;
    if (set.dataDir) env.OSCAR_DATA_DIR = set.dataDir;
    const app = await desktop.launch({ env });
    const page = await app.firstWindow();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    try {
      await page.setViewportSize({ width: 1280, height: 720 }).catch(() => {});
      await page.locator(".conversation").waitFor({ timeout: 20000 });
      const base = page.url().split("?")[0];
      await page.evaluate(() => localStorage.setItem("oscar.rail", "pinned"));
      // MCP servers report in over the first seconds; shoot once Orbit's count has settled.
      await page.waitForTimeout(6000);
      for (const dir of ["a", "b", "c"]) {
        await page.goto(`${base}?rail=${dir}${set.query}`);
        await page.locator(".conversation").waitFor({ timeout: 20000 });
        await page.waitForTimeout(1500);
        for (const theme of ["light", "dark"]) {
          await page.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
          await page.mouse.move(900, 400);
          await page.waitForTimeout(400);
          const file = path.join(out, `${dir}-${set.name}-${theme}.png`);
          await page.screenshot({ path: file });
          console.log("shot", path.relative(root, file));
        }
      }
      if (errors.length) console.error("page errors:", errors);
    } finally {
      await app.close();
    }
  }
})().catch((e) => {
  console.error("not ok -", e.message);
  process.exitCode = 1;
});
