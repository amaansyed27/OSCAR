// Live, in the desktop app: a PDF given to OSCAR lands in the OSCAR folder's Received byte for
// byte, and a real free model answers from what is in it. The file goes in the way the
// composer's drop does (importAttachment), the question through the real send. One or two free
// requests. Isolated data folder, so the OSCAR folder is a throwaway one too.
// Usage: npm run ui:build && cargo build -p oscar-desktop && node tests/desktop-files-live.cjs
const desktop = require("./desktop-driver.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..");
const data = path.join(root, ".oscar", `files-live-${Date.now()}`);
const out = path.join(root, ".oscar", "evidence", "slice07");
const model = process.env.OSCAR_MODEL || "groq::openai/gpt-oss-120b";
const pdf = fs.readFileSync(path.join(root, "tests", "attachments", "project.pdf"));

(async () => {
  const app = await desktop.launch({ env: { ...process.env, OSCAR_DATA_DIR: data } });
  const page = await app.firstWindow();
  const core = (action, arg = null) => page.evaluate(([a, g]) => window.__TAURI_INTERNALS__.invoke("oscar", { action: a, arg: g }), [action, arg]);
  try {
    await page.locator(".conversation").waitFor({ timeout: 20000 });
    await core("credentialAction", { id: "environment", free_account: true });
    await core("setSettings", { model, search_mode: "off", background_models: false });

    const file = await core("importAttachment", { name: "project.pdf", data: pdf.toString("base64") });
    const received = path.join((await core("storage")).folder.path, "Received");
    assert.ok(received.startsWith(data), `a throwaway OSCAR folder: ${received}`);
    const landed = fs.readdirSync(received).map((f) => path.join(received, f));
    assert.ok(landed.some((f) => fs.readFileSync(f).equals(pdf)), `the PDF is in Received as dropped: ${landed}`);
    console.log(`ok - project.pdf landed in Received byte for byte (${file.chunks} chunk)`);

    await core("send", { text: "From the attached PDF only: when does Juniper launch? One line.", attachments: [file.id] });
    const history = await core("history");
    const reply = [...history].reverse().find((m) => m.role === "assistant")?.content ?? "";
    fs.mkdirSync(out, { recursive: true });
    fs.writeFileSync(path.join(out, "files-in.txt"), `project.pdf (${pdf.length} bytes) landed in Received byte for byte.\nmodel: ${model}\nreply: ${reply}\n`);
    console.log(`reply: ${reply}`);
    assert.match(reply.replaceAll("*", ""), /18\s+December|December\s+18/, "the date from the PDF (models often write a narrow no-break space)");
    console.log("ok - a free model answered from the PDF");
  } catch (e) {
    console.error(`not ok - ${e.message}`);
    process.exitCode = 1;
  } finally {
    await app.close().catch(() => {});
  }
})();
