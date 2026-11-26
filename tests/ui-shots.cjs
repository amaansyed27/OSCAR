// Screenshots of the app against the preview bridge, in both themes and three widths.
// Usage: node tests/ui-shots.cjs [scene ...]   (needs `npx vite` running on 5174)
const { chromium } = require("@playwright/test");
const path = require("path");
const fs = require("fs");

const out = path.join(__dirname, "..", ".oscar", "ui-shots");
fs.mkdirSync(out, { recursive: true });
const scenes = process.argv.slice(2).length ? process.argv.slice(2) : ["chat", "empty", "streaming", "long", "error", "limited", "nokey"];
const sizes = { desktop: [1280, 800], narrow: [860, 900], phone: [400, 820] };

(async () => {
  const browser = await chromium.launch({ channel: "msedge" });
  for (const theme of ["light", "dark"]) {
    for (const scene of scenes) {
      for (const [name, [width, height]] of Object.entries(sizes)) {
        if (name !== "desktop" && !["chat", "empty", "long"].includes(scene)) continue;
        const page = await browser.newPage({ viewport: { width, height }, colorScheme: theme, deviceScaleFactor: 1 });
        const errors = [];
        page.on("pageerror", (e) => errors.push(e.message));
        page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
        await page.goto(`http://localhost:5174/?scene=${scene}`);
        await page.waitForTimeout(scene === "streaming" ? 1700 : 900);
        const file = path.join(out, `${scene}-${name}-${theme}.png`);
        await page.screenshot({ path: file });
        if (errors.length) console.log(`${scene}/${name}/${theme}: ${errors.join(" | ")}`);
        await page.close();
      }
    }
  }
  // The model picker, open, in both themes.
  for (const theme of ["light", "dark"]) {
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, colorScheme: theme });
    await page.goto("http://localhost:5174/?scene=chat");
    await page.waitForTimeout(700);
    await page.click(".chip");
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(out, `picker-desktop-${theme}.png`) });
    await page.close();
  }
  await browser.close();
  console.log(`saved to ${out}`);
})();
