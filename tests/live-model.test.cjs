// The live-model chain without live calls: a fake OSCAR whose first model is rate limited.
// Usage: node tests/live-model.test.cjs
const assert = require("node:assert/strict");
const { liveModel } = require("./live-model.cjs");

(async () => {
  delete process.env.OSCAR_MODEL;
  const calls = [];
  const models = {
    gemini: [{ id: "gemini::gemini-4-hydrogen", provider: "gemini", free_here: true }, { id: "gemini::gemini-3.5-flash-lite", provider: "gemini", free_here: true }],
    openrouter: [{ id: "openrouter::paid/model", provider: "openrouter", free_here: false, quality: 99 }, { id: "openrouter::good:free", provider: "openrouter", free_here: true, quality: 80 }],
    groq: [{ id: "groq::openai/gpt-oss-120b", provider: "groq", free_here: true }],
  };
  const limited = new Set(["gemini::gemini-4-hydrogen", "gemini::gemini-3.5-flash-lite"]);
  const core = async (action, arg) => {
    calls.push([action, arg]);
    if (action === "cloudModels") return models[arg.provider];
    if (action === "testConnection" && limited.has(arg.model)) throw new Error("HTTP 429 Too Many Requests");
    return {};
  };
  const lines = [];
  const model = await liveModel(core, { wait: 0, log: (l) => lines.push(l) });
  assert.equal(model, "openrouter::good:free", "both Gemini models rate limited: OpenRouter's best free one");
  assert.ok(!calls.some(([a, g]) => a === "testConnection" && g.model === "openrouter::paid/model"), "never a paid model");
  assert.deepEqual(calls.filter(([a]) => a === "testConnection").map(([, g]) => g.model), ["gemini::gemini-4-hydrogen", "gemini::gemini-3.5-flash-lite", "openrouter::good:free"]);
  assert.deepEqual(calls.at(-1), ["setSettings", { model: "openrouter::good:free", background_providers: ["openrouter"] }]);
  assert.ok(lines.includes("live model: openrouter::good:free"), "says which model it used");
  console.log("ok - a rate-limited model hands over to the next, never a paid one");

  process.env.OSCAR_MODEL = "groq::openai/gpt-oss-120b";
  calls.length = 0;
  assert.equal(await liveModel(core, { wait: 0, log: () => {} }), "groq::openai/gpt-oss-120b");
  assert.ok(!calls.some(([a]) => a === "testConnection"), "a pinned model gets no fallback");
  console.log("ok - a pinned model is used as it is");
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
