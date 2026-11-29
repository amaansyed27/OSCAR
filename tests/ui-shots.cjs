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
  // Memories and each Settings section, in both themes.
  if (scenes.includes("pages")) {
    for (const theme of ["light", "dark"]) {
      const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, colorScheme: theme });
      const errors = [];
      page.on("pageerror", (e) => errors.push(e.message));
      await page.goto("http://localhost:5174/?scene=chat");
      await page.waitForTimeout(600);
      await page.click(".rail .item:nth-of-type(2)");
      await page.waitForTimeout(600);
      await page.screenshot({ path: path.join(out, `memories-${theme}.png`) });
      await page.click(".rail .item[title='Settings'], .rail .item:has-text('Settings')");
      for (const [label, name] of [["Providers", "providers"], ["Models", "models"], ["Search", "search"], ["Usage", "usage"], ["Memory", "privacy"], ["About you", "you"], ["Appearance", "appearance"]]) {
        await page.locator(".sections button", { hasText: label }).click();
        await page.waitForTimeout(450);
        await page.screenshot({ path: path.join(out, `settings-${name}-${theme}.png`) });
      }
      if (errors.length) console.log(`pages/${theme}: ${errors.join(" | ")}`);
      await page.close();
    }
  }
  // First run: no key, straight to Settings from the empty conversation.
  for (const theme of ["light", "dark"]) {
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, colorScheme: theme });
    await page.goto("http://localhost:5174/?scene=nokey");
    await page.waitForTimeout(600);
    await page.click(".empty .primary");
    await page.waitForTimeout(500);
    await page.screenshot({ path: path.join(out, `firstrun-${theme}.png`) });
    await page.close();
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
