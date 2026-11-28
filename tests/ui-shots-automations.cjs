// Screenshots of the Automations screens, the chat confirm card and the usage pool against
// the preview bridge, in both themes, desktop and narrow. Needs `npx vite` on 5174.
const { chromium } = require("@playwright/test");
const path = require("path");
const fs = require("fs");

const out = path.join(__dirname, "..", ".oscar", "ui-shots");
fs.mkdirSync(out, { recursive: true });
const sizes = { desktop: [1280, 720], narrow: [760, 900] };

(async () => {
  const browser = await chromium.launch({ channel: "msedge" });
  const problems = [];
  async function shoot(theme, size, scene, steps, name) {
    const [width, height] = sizes[size];
    const page = await browser.newPage({ viewport: { width, height }, colorScheme: theme, deviceScaleFactor: 1 });
    page.on("pageerror", (e) => problems.push(`${name}: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && problems.push(`${name}: ${m.text()}`));
    await page.goto(`http://localhost:5174/?scene=${scene}`);
    await page.waitForTimeout(700);
    for (const step of steps) await step(page);
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(out, `${name}-${size}-${theme}.png`) });
    await page.close();
  }
  const go = (page) => page.locator(".rail .item", { hasText: "Automations" }).click({ force: true });
  const section = (label) => async (page) => page.locator(".sections button", { hasText: label }).first().click();
  for (const theme of ["light", "dark"]) {
    for (const size of Object.keys(sizes)) {
      await shoot(theme, size, "chat", [go], "auto-overview");
      await shoot(theme, size, "automations-empty", [go], "auto-empty");
      await shoot(theme, size, "chat", [go, section("Morning brief"), async (p) => p.locator(".run .head").first().click()], "auto-detail");
      await shoot(theme, size, "chat", [go, section("Course page")], "auto-paused");
      await shoot(theme, size, "chat", [go, section("New automation")], "auto-new");
      await shoot(theme, size, "propose", [], "auto-propose");
      await shoot(theme, size, "propose", [async (p) => p.getByRole("button", { name: "Edit first" }).click()], "auto-propose-edit");
      await shoot(theme, size, "chat", [async (p) => p.locator(".rail .meter").click({ force: true })], "usage-pool");
      await shoot(theme, size, "pool-low", [async (p) => p.locator(".rail .meter").click({ force: true })], "usage-pool-low");
    }
  }
  await browser.close();
  console.log(problems.length ? problems.join("\n") : "no page errors");
})();
