// Screenshots each direction in both themes at desktop, narrow and tiny widths.
const { chromium } = require("@playwright/test");
const path = require("node:path");
const fs = require("node:fs");
const here = __dirname;
const out = path.join(here, "shots");
fs.mkdirSync(out, { recursive: true });
const pages = process.argv.slice(2).length ? process.argv.slice(2) : ["a-margin", "b-presence", "c-desk"];
const sizes = [["desktop", 1280, 800], ["narrow", 760, 900], ["tiny", 400, 820]];
(async () => {
  const browser = await chromium.launch({ channel: "msedge" });
  for (const name of pages) {
    for (const theme of ["light", "dark"]) {
      for (const [size, width, height] of [...sizes, ["empty", 1280, 800]]) {
        const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
        const errors = [];
        page.on("pageerror", (e) => errors.push(e.message));
        await page.goto("file://" + path.join(here, `${name}.html`).replace(/\\/g, "/") + `?theme=${theme}${size === "empty" ? "&state=empty" : ""}`);
        await page.evaluate(() => document.fonts.ready);
        await page.waitForTimeout(150);
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
        await page.screenshot({ path: path.join(out, `${name}-${theme}-${size}.png`), animations: "disabled" });
        if (errors.length || overflow) console.log(name, theme, size, { errors, overflow });
        await page.close();
      }
    }
  }
  await browser.close();
  console.log("shots in", out);
})();
