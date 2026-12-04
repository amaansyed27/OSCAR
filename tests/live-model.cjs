// The model a live desktop suite runs on, free only: Gemini Hydrogen, then Flash-Lite, then
// OpenRouter's best free models, then Groq, each asked for one line through OSCAR's own
// connection test; a rate limit (or any failure) moves on. OSCAR_MODEL pins one, no fallback.
// A suite about one provider pins that provider itself. Prints the chain and the model used.
const CHAIN = ["gemini::gemini-4-hydrogen", "gemini::gemini-3.5-flash-lite"];
const OPENROUTER_TRIES = 3;
const GROQ_LAST = "groq::openai/gpt-oss-120b";
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

async function firstAnswering(chain, probe, log = console.log) {
  for (const model of chain) {
    try {
      await probe(model);
      log(`live model: ${model}`);
      return model;
    } catch (e) {
      log(`live model: passed over ${model}: ${String(e?.message ?? e).split("\n")[0]}`);
    }
  }
  return null;
}

async function liveModel(core, { wait = 2000, log = console.log } = {}) {
  await core("credentialAction", { id: "environment", free_account: true });
  let model = process.env.OSCAR_MODEL;
  if (model) {
    await core("discoverModels", { provider: model.split("::")[0] }).catch(() => {});
    log(`live model: ${model} (pinned)`);
  } else {
    const listed = [];
    for (const provider of ["gemini", "openrouter", "groq"]) {
      await core("discoverModels", { provider }).catch(() => {});
      listed.push(...((await core("cloudModels", { provider }).catch(() => [])) ?? []));
    }
    // Never a paid model: only what costs nothing through these keys.
    const free = new Set(listed.filter((m) => m.free_here).map((m) => m.id));
    const openrouter = listed.filter((m) => m.provider === "openrouter" && m.free_here).sort((a, b) => (b.quality ?? 0) - (a.quality ?? 0));
    const chain = [...CHAIN, ...openrouter.slice(0, OPENROUTER_TRIES).map((m) => m.id), GROQ_LAST].filter((m) => free.has(m));
    log(`live chain: ${chain.join(", ")}`);
    model = await firstAnswering(chain, async (m) => {
      try {
        await core("testConnection", { model: m, allow_billable: true });
      } catch (e) {
        await pause(wait); // throttle before the next one
        throw e;
      }
    }, log);
    if (!model) throw new Error("no free model answered; see the lines above");
  }
  await core("setSettings", { model, background_providers: [model.split("::")[0]] });
  return model;
}

module.exports = { liveModel, firstAnswering, CHAIN };
