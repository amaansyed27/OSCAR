// A stand-in for oscar-core in a plain browser. It answers like the core and can be put
// into any state with ?scene= so every state can be seen and screenshotted.
// The people, places and numbers are fictional fixtures, not the owner's data.
import type { Bridge } from "./bridge";
import type { Actions, Chat, Project, ProjectsView, Automation, CatalogModel, Connection, DayMark, Draft, PoolUsage, Proposal, Run, McpOverview, Memory, Message, OscarEvent, Provider, ReplyDetails, Settings, Task } from "./types";

const scene = new URLSearchParams(location.search).get("scene") ?? "chat";
const day = (d: number, h: number, m: number) => new Date(2026, 10, d, h, m).toISOString();

let nextId = 20;
const messages: Message[] = [];
const details = new Map<number, ReplyDetails>();
const say = (role: Message["role"], content: string, created: string, extra: Partial<Message> = {}) => {
  const m: Message = { id: nextId++, role, content, created, status: "complete", attachments: [], ...extra };
  messages.push(m);
  return m;
};

if (scene !== "empty" && scene !== "nokey") {
  say("user", "Can you read this draft and tell me what's missing from the related-work section?", day(25, 23, 41), {
    attachments: [{ id: "a1", name: "related-work-draft.pdf", mime: "application/pdf", bytes: 412_330 }],
  });
  const r1 = say(
    "assistant",
    [
      "The draft covers classic denoising well but skips the two lines of work your thesis builds on most directly.",
      "",
      "### Missing",
      "- **Self-supervised denoisers** trained without clean targets, which your method is closest to [D:a1:2].",
      "- **Low-light benchmarks**: you report results on two datasets but never introduce them [D:a1:5].",
      "",
      "It is also longer than your supervisor asked for [#150]:",
      "",
      "```oscar-ui",
      JSON.stringify({ version: 1, type: "chart", title: "Section length (words)", data: [{ label: "Classic denoising", value: 820 }, { label: "Deep denoisers", value: 610 }, { label: "Datasets", value: 140 }, { label: "Evaluation", value: 330 }] }),
      "```",
      "",
      "Cutting the classic-denoising part to about 400 words gets you under the 1,200-word target.",
    ].join("\n"),
    day(25, 23, 42),
    { elapsed_ms: 6100 },
  );
  details.set(r1.id, {
    elapsed_ms: 6100,
    activity: [
      { tool: "read_document", label: "Read related-work-draft.pdf", ok: true },
      { tool: "recall", label: "Searched memory for “thesis deadline”", ok: true },
    ],
    memories: [{ source: 150, text: "Still have to write the related-work chapter before the 20th.", replaced: false }],
    usage: { provider: "groq", model: "openai/gpt-oss-120b", prompt_tokens: 5210, completion_tokens: 402, estimated_cost: 0 },
  });
  say("user", "When's my Kochi flight again, and is anything still pending for the hackathon?", day(26, 23, 58));
  const r2 = say(
    "assistant",
    [
      "You fly on **16 December**, IndiGo `6E-532`, seat `21A` [#166]. You moved it from the 14th.",
      "",
      "For the hackathon, the demo video is done. One thing is still open:",
      "",
      "```oscar-ui",
      JSON.stringify({ version: 1, type: "checklist", title: "Hackathon", items: ["Record the demo video", "Finish the pitch slides"] }),
      "```",
      "",
      "Want me to keep an hour free tomorrow evening for the slides?",
    ].join("\n"),
    day(26, 23, 58),
    { elapsed_ms: 3400 },
  );
  details.set(r2.id, {
    elapsed_ms: 3400,
    activity: [
      { tool: "recall", label: "Searched memory for “Kochi flight”", ok: true },
      { tool: "recall", label: "Searched memory for “hackathon to-do”", ok: true },
    ],
    memories: [
      { source: 166, text: "The Kochi flight moved to 16 December, IndiGo 6E-532, seat 21A.", replaced: false },
      { source: 73, text: "Booked the Kochi flight for 14 December.", replaced: true },
      { source: 58, text: "Still need to finish the pitch slides and record the demo video.", replaced: false },
    ],
    usage: {
      provider: "groq", model: "openai/gpt-oss-120b", prompt_tokens: 3102, completion_tokens: 96, estimated_cost: 0, thought_ms: 4200,
      thought: "Two questions. The flight: memory #166 says it moved to 16 December, IndiGo 6E-532, seat 21A, and #73 (the 14th) was corrected by it, so give the 16th and mention the move.\n\nThe hackathon: #58 lists two things, the pitch slides and the demo video. Is the video done? The checklist from yesterday has it ticked. So one thing is still open: the slides. Show it as a checklist so it can be ticked here, and offer to hold time for it.",
    },
  });
  if (scene === "long") {
    say("user", "Compare the three laptops I shortlisted for the thesis work, and write the script I'd use to benchmark them.", day(26, 9, 10));
    const r3 = say(
      "assistant",
      [
        "Here is how the three compare for your experiments. The Yoga is the only one that fits both your RAM need and the budget [#19].",
        "",
        "```oscar-ui",
        JSON.stringify({ version: 1, type: "table", title: "Shortlist", columns: ["Laptop", "RAM", "GPU", "Price (₹)"], rows: [["Lenovo Yoga Slim 7", "32 GB", "Integrated", 104990], ["ASUS Zenbook 14", "16 GB", "Integrated", 89990], ["HP Omen 16", "16 GB", "RTX 5060", 129990]] }),
        "```",
        "",
        "A quick benchmark that times one denoising pass on each:",
        "",
        "```python",
        "import time, torch",
        "",
        "def bench(model, frames, runs=10):",
        "    start = time.perf_counter()",
        "    with torch.no_grad():",
        "        for _ in range(runs):",
        "            model(frames)",
        "    return (time.perf_counter() - start) / runs",
        "```",
        "",
        "Run it with the same 8 frames on each machine and compare the seconds per pass.",
      ].join("\n"),
      day(26, 9, 11),
      { elapsed_ms: 9400 },
    );
    details.set(r3.id, {
      elapsed_ms: 9400,
      activity: [{ tool: "search_web", label: "Searched the web for “Lenovo Yoga Slim 7 32GB price”", ok: true }],
      memories: [{ source: 19, text: "The laptop comes with 32 GB RAM, which I need for the thesis experiments.", replaced: false }],
      sources: [{ ref: "W1", title: "Lenovo Yoga Slim 7 — specifications", url: "https://www.lenovo.com/in/en/p/laptops/yoga" }],
      usage: { provider: "groq", model: "openai/gpt-oss-120b", prompt_tokens: 6402, completion_tokens: 512, estimated_cost: 0 },
    });
  }
  if (scene === "error") {
    say("user", "What's the weather in Kochi on the 16th?", day(26, 23, 59), { status: "failed" });
  }
  if (scene === "limited") {
    say("user", "Draft the email to Prof. Rao.", day(26, 23, 59), { status: "failed" });
  }
}

let memoryId = 1;
const memory = (key: string, text: string, source: number, extra: Partial<Memory> = {}): Memory => ({
  id: memoryId++, key, text, source, quote: text, value: "", aliases: "", state: "active", replaces: null,
  created: day(10 + (source % 16), 21, source % 60), updated: null, statement: text, occurred: null, ...extra,
});
const memories: Memory[] = scene === "empty" || scene === "nokey" ? [] : [
  memory("travel.kochi_flight", "Booked the Kochi flight for 14 December, IndiGo 6E-532.", 73, { state: "superseded" }),
  memory("travel.kochi_flight", "The Kochi flight moved to 16 December, IndiGo 6E-532, seat 21A.", 166, { replaces: 1, occurred: "2026-12-16", quote: "Correction: the flight moved to 16 December, same flight number. I picked seat 21A." }),
  memory("thesis.related_work", "Still have to write the related-work chapter before the 20th.", 150, { occurred: "2026-12-20" }),
  memory("thesis.supervisor", "Supervisor is Prof. Rao; reviews happen on Fridays.", 41),
  memory("thesis.length", "Prof. Rao asked for a related-work section of about 1,200 words.", 152),
  memory("hackathon.client", "Chose Tauri over Electron for the hackathon client because the installer must stay under 15 MB.", 61),
  memory("hackathon.slides", "Still need to finish the hackathon pitch slides.", 58),
  memory("health.physio", "Physio with Dr Menon is on Thursdays at 7 pm.", 88, { occurred: "2026-12-04" }),
  memory("purchases.laptop_warranty", "Lenovo warranty is 2 years, registration LEN-WR-55190.", 112),
  memory("home.rent", "Rent is due on the 5th; ₹18,000 to Mr Kulkarni.", 97),
  memory("family.mum_tablets", "Mum's blood-pressure tablets run out around the 28th each month.", 120),
  memory("preferences.replies", "Prefers short answers with a table when comparing options.", 9),
];

const tasks: Task[] = [
  { id: 1, text: "Finish the hackathon pitch slides", source: 58, state: "open", resolved_source: null },
  { id: 2, text: "Write the related-work chapter before the 20th", source: 150, state: "open", resolved_source: null },
  { id: 3, text: "Email Prof. Rao the thesis draft by Friday", source: 279, state: "open", resolved_source: null },
];

const model = (id: string, name: string, extra: Partial<CatalogModel> = {}): CatalogModel => {
  const [provider = "", ...rest] = id.split("::");
  return {
    id, provider, model: rest.join("::"), name, context: 131072, output: 8192, vision: false, tools: true,
    reasoning: [], reasoning_parameter: null, levels_source: null, thinking: null, input_price: null, output_price: null, kind: "chat", latency_ms: 420, enabled: true,
    free_here: true, verified: true, checks: [], quota: null, ...extra,
  };
};
const models: CatalogModel[] = [
  model("groq::openai/gpt-oss-120b", "GPT OSS 120B", { reasoning: ["low", "medium", "high"], input_price: 0.15, output_price: 0.6, quota: { requests_left: 941, requests_limit: 1000, tokens_left: 162_000, tokens_limit: 200_000, updated: Date.now() / 1000 } }),
  model("groq::openai/gpt-oss-20b", "GPT OSS 20B", { reasoning: ["low", "medium", "high"], input_price: 0.075, output_price: 0.3 }),
  model("groq::qwen/qwen3.8-27b", "Qwen 3.8 27B", { vision: true, reasoning: ["none", "default", "low", "medium", "high"] }),
  model("nvidia::nvidia/nemotron-3.5-super-vl-120b-a12b", "Nemotron 3.5 Super VL", { vision: true }),
  model("nvidia::mistralai/mistral-large-4-1t-a52b", "Mistral Large 4"),
  model("gemini::gemini-3.5-flash", "Gemini 3.5 Flash", { verified: false, context: 1_048_576, vision: true }),
  model("openrouter::nvidia/nemotron-3.5-super-vl:free", "Nemotron 3.5 Super VL (free)", { input_price: 0, output_price: 0 }),
  model("openrouter::anthropic/claude-fable-5.2", "Claude Fable 5.2", { input_price: 3, output_price: 15, free_here: false, verified: false }),
  model("zai::glm-5.3-flash", "GLM 5.3 Flash", { verified: false, context: null }),
];
// Real-sized catalogs, as the owner's: hundreds of models on one provider, every check outcome,
// some switched off by hand, non-chat kinds, and an unpriced relay.
{
  const check = (status: CatalogModel["checks"][number]["status"], detail = "", days = 1): CatalogModel["checks"] => [{ probe: "chat", status, detail, checked: Math.floor(Date.now() / 1000) - days * 86_400 }];
  const outcome = (i: number): Partial<CatalogModel> => {
    switch (i % 7) {
      case 0: case 1: return { verified: true, checks: check("works") };
      case 2: return { verified: false, checks: check("failed", "HTTP 500: upstream error") };
      case 3: return { verified: false, checks: check("unsupported", "HTTP 400: model does not support chat") };
      case 4: return { verified: false, checks: check("auth-failed", "HTTP 401: key refused") };
      default: return { verified: false, checks: [] };
    }
  };
  for (let i = 0; i < 52; i++) {
    const kind = i % 13 === 12 ? "embedding" : i % 13 === 11 ? "image" : "chat";
    models.push(model(`cloudflare::@cf/fam-${i % 9}/model-${i}`, `Workers model ${String(i).padStart(2, "0")}`, { kind, enabled: kind === "chat" && i % 5 !== 0, input_price: null, output_price: null, ...(kind === "chat" ? outcome(i) : { verified: false }) }));
  }
  for (let i = 0; i < 430; i++) {
    const free = i % 6 === 0;
    models.push(model(`openrouter::vendor-${i % 23}/model-${i}${free ? ":free" : ""}`, `Vendor ${i % 23} model ${i}${free ? " (free)" : ""}`, { input_price: free ? 0 : 0.2 + (i % 9) / 10, output_price: free ? 0 : 0.8 + (i % 7) / 5, free_here: free, enabled: free && i % 4 !== 0, ...(free ? outcome(i) : { verified: false }) }));
  }
  for (let i = 0; i < 320; i++) {
    const kind = i % 9 === 8 ? "audio" : "chat";
    models.push(model(`infron::relay/model-${i}`, `Relay model ${i}`, { kind, enabled: kind === "chat", input_price: null, output_price: null, ...(kind === "chat" && i < 40 ? outcome(i) : { verified: false }) }));
  }
}

// "paid": the providers that bill keys carry credit, so spending and its limits show.
const paid = scene === "paid";
const provider = (id: string, name: string, data_policy: string, keys: number, bills = false): Provider => ({
  id, name, base: "", protocol: "openai", auth: "bearer", kind: "inference", enabled: true, model_count: models.filter((m) => m.provider === id).length,
  data_policy, bills_free_accounts: bills, in_waterfalls: true,
  credentials: Array.from({ length: scene === "nokey" ? 0 : keys }, (_, i) => ({ id: `${id}-${i}`, nickname: `${name} ${i + 1}`, source: "env", enabled: 1, cooldown_until: 0, last_success: null, last_error: null, duplicate: 0, free_account: !(paid && bills), last_check: null, last_check_status: "works" })),
});
const providers: Provider[] = [
  provider("groq", "GroqCloud", "Agreement bars training on requests. Content is not kept by default.", 4),
  provider("nvidia", "NVIDIA NIM", "Trial terms are reported to allow using content to improve products.", 2),
  provider("gemini", "Google AI Studio", "Unpaid use: Google may use content to improve products, and people may review it.", 3),
  provider("openrouter", "OpenRouter", "Follows your OpenRouter privacy setting. Background work asks for hosts that don't collect data.", 4, true),
  provider("zai", "Z.ai", "No policy checked.", 2, true),
  provider("cloudflare", "Cloudflare Workers AI", "Agreement bars training on requests.", 1),
  { ...provider("tavily", "Tavily Search", "Search queries are sent to Tavily.", 3), kind: "search" },
  { ...provider("brave", "Brave Search", "Search queries are sent to Brave.", 1), kind: "search" },
  { ...provider("exa", "Exa", "Search queries are sent to Exa.", 0), kind: "search" },
  provider("cerebras", "Cerebras", "Agreement bars training on requests.", 0),
  provider("mistral", "Mistral", "Free tier: content may be used to improve models.", 0),
  provider("anthropic", "Anthropic", "API content is not used for training by default.", 0, true),
  { ...provider("apinex", "Apinex", "Unofficial relay. The owner says it doesn't sell data.", 0), relay: true, in_waterfalls: true },
  { ...provider("infron", "Infron (OneRouter)", "Unofficial relay. The owner says it doesn't sell data.", 1), relay: true, in_waterfalls: true },
];
// One Groq key answered a moment ago (its dot breathes); another is resting for five minutes.
if (scene !== "nokey") {
  const groq = providers[0]!.credentials;
  groq[0]!.last_success = new Date().toISOString();
  groq[1]!.cooldown_until = Date.now() / 1000 + 300;
}

let settings: Settings = {
  model: "groq::openai/gpt-oss-120b", reasoning: "low", waterfall_thinking: "auto", waterfall: [], waterfall_profiles: [{ id: "fallbacks", name: "My fallbacks", models: [{ model: "groq::openai/gpt-oss-120b", enabled: true }, { model: "groq::qwen/qwen3.8-27b", enabled: true }] }], spending_ceiling: paid ? "0.05" : "",
  limits: paid ? { day_dollars: 2, month_dollars: 20, day_requests: null, keep_for_chat: 15, at_limit: "free" } : { day_dollars: null, month_dollars: null, day_requests: null, keep_for_chat: 15, at_limit: "free" },
  background_daily_tokens: 60000,
  search_mode: "auto", search_paid_credits: "0", search_provider: "", oscar_sources: "duckduckgo,brave,wikipedia,marginalia,hn,arxiv", searxng_url: "", rich_ui: true, theme: "system", learn: true,
  background_models: true, background_providers: ["groq", "ollama"], rotate_keys: false, permission_mode: "secure", mic_mode: "off", inputTokens: 16000,
  recall: { model: "potion-base-8M@bf8b056", folder: String.raw`~\.oscar\models\potion-base-8M`, megabytes: 30.9, problem: "", memories_indexed: 24 },
  personalization: { name: "Amaan", background: "", projects: "", profile: "", instructions: "" },
};

const mcp: McpOverview = {
  servers: [{ name: "filesystem", transport: { kind: "stdio", command: "npx", args: ["-y", "@modelcontextprotocol/server-filesystem", "D:\notes"], env: {} }, enabled: true, secrets: [] }],
  status: [{ name: "filesystem", state: "ready", tools: ["read_text_file", "write_file", "list_directory"], reports: "secure-filesystem-server 0.2.0", problem: "", scopes: ["mcp__filesystem__read_text_file", "mcp__filesystem__write_file", "mcp__filesystem__list_directory"] }],
  rules: [],
  mode: "secure",
};

// Automations, for layout only (fictional): the desktop tests use the real core.
const zone = "Asia/Kolkata";
const budget = { steps: 4, seconds: 120, tokens: 40000, cost: 0, runsPerDay: 24 };
const soon = (h: number) => new Date(Date.now() + h * 3600e3).toISOString();
const ago = (h: number) => new Date(Date.now() - h * 3600e3).toISOString();
const runsMock: Run[] = [];
const runOf = (automation: number, hours: number, status: Run["status"], output: string, extra: Partial<Run> = {}): Run => {
  const r: Run = { id: runsMock.length + 1, automation, started: ago(hours), finished: ago(hours - 0.01), status, cause: "schedule", output, error: "", ms: 8400, tokens: 3120, requests: 2, cost: 0, model: "groq::openai/gpt-oss-120b", message: null, ...extra };
  runsMock.unshift(r);
  return r;
};
const autos: Automation[] = scene === "empty" || scene === "automations-empty" ? [] : [
  { id: 1, name: "Morning brief", instructions: "Summarise what is due this week from my notes folder and anything new in the hackathon channel.", trigger: { kind: "schedule", cron: "0 8 * * 1-5" }, zone, grants: [], budget, notify: "always", missed: "once", state: "active", reason: "", failures: 0, nextRun: soon(6.2), lastRun: null, created: ago(80) },
  { id: 2, name: "Bus pass", instructions: "Renew the bus pass before it lapses.", trigger: { kind: "reminder", at: soon(30).slice(0, 16) }, zone, grants: [], budget, notify: "always", missed: "once", state: "active", reason: "", failures: 0, nextRun: soon(30), lastRun: null, created: ago(10) },
  { id: 3, name: "Thesis folder", instructions: "When a chapter changes, list what changed and note any TODOs added.", trigger: { kind: "files", folder: "D:\\notes\\thesis" }, zone, grants: ["mcp__filesystem__write_file"], budget, notify: "problems", missed: "skip", state: "active", reason: "", failures: 0, nextRun: null, lastRun: null, created: ago(50) },
  { id: 4, name: "Course page", instructions: "Tell me what changed on the course page.", trigger: { kind: "poll", source: { kind: "url", url: "https://example.edu/cse4010/announcements" }, everyMinutes: 60 }, zone, grants: [], budget, notify: "always", missed: "once", state: "paused", reason: "Paused after 3 failed runs in a row. The last one said: the page answered 503.", failures: 3, nextRun: null, lastRun: null, created: ago(120) },
];
if (autos.length) {
  runOf(4, 26, "failed", "", { error: "The page answered 503.", ms: 1200, tokens: 0, requests: 0 });
  runOf(3, 20, "done", "Chapter 3 changed: two paragraphs in 3.2 rewritten, one TODO added (cite the low-light benchmark).", { cause: "change" });
  runOf(1, 24, "done", "Due this week: related-work chapter (Fri), hackathon demo upload (Sun).");
  runOf(1, 0.5, "skipped", "", { error: "Deferred: the free pool is low (41 of 300 requests left, measured), so chat keeps the rest.", ms: 0, tokens: 0, requests: 0, cause: "manual" });
  for (const a of autos) a.lastRun = runsMock.find((r) => r.automation === a.id) ?? null;
}
type Card = Proposal & { message: number };
const proposals: Card[] = [];
const low = scene === "pool-low";
const pool: Omit<PoolUsage, "spending"> = {
  pool: {
    members: [
      { model: "groq::openai/gpt-oss-120b", name: "GPT-OSS 120B", provider: "groq", left: low ? 80 : 912, limit: 1000, source: "measured", resets: "2h14m", countedToday: 88 },
      { model: "groq::llama-3.3-70b-versatile", name: "Llama 3.3 70B", provider: "groq", left: low ? 55 : 960, limit: 1000, source: "measured", resets: "2h14m", countedToday: 40 },
      { model: "openrouter::deepseek/deepseek-chat:free", name: "DeepSeek V3", provider: "openrouter", left: low ? 5 : 37, limit: 50, source: "measured, shared", resets: "daily", countedToday: 13 },
      { model: "nvidia::mistralai/mistral-large-4", name: "Mistral Large 4", provider: "nvidia", left: null, limit: null, source: "not reported", resets: null, countedToday: 21 },
    ],
    left: low ? 140 : 1909,
    limit: 2050,
    fraction: (low ? 140 : 1909) / 2050,
    label: "measured: what providers reported is left today",
  },
  windows: [
    { window: "session", label: "Since OSCAR opened", since: 0, requests: 24, rateLimited: 0, tokens: 61200, tokensSource: "measured", automationRequests: 4, automationTokens: 9100 },
    { window: "five_hours", label: "Last 5 hours", since: 0, requests: 31, rateLimited: 1, tokens: 80400, tokensSource: "measured", automationRequests: 4, automationTokens: 9100 },
    { window: "day", label: "Last 24 hours", since: 0, requests: 162, rateLimited: 3, tokens: 402000, tokensSource: "estimated", automationRequests: 18, automationTokens: 41000 },
    { window: "week", label: "Last 7 days", since: 0, requests: 640, rateLimited: 9, tokens: 1520000, tokensSource: "estimated", automationRequests: 70, automationTokens: 160000 },
  ],
  windowsLabel: "OSCAR's own windows, counted from its ledger, not the providers' windows",
  // A month of use: busier on weekdays, a quiet gap, and OpenRouter arriving later.
  history: Array.from({ length: 30 }, (_, i) => {
    const wave = [162, 140, 98, 0, 120, 75, 44, 88, 130, 151, 60, 22, 0, 0, 95, 118, 132, 101, 77, 64, 40, 55, 90, 112, 70, 30, 0, 48, 66, 80][i] ?? 0;
    const split: [string, number][] = [["groq", 0.52], ["openrouter", i < 18 ? 0.22 : 0], ["nvidia", 0.14], ["gemini", 0.08], ["zai", i % 3 ? 0.04 : 0.1]];
    const sum = split.reduce((n, [, f]) => n + f, 0);
    const providers = Object.fromEntries(split.filter(([, f]) => f).map(([p, f]) => [p, Math.round((wave * f) / sum)]));
    return {
      day: new Date(Date.now() - i * 864e5).toISOString().slice(0, 10), requests: wave, rateLimited: wave ? i % 4 : 0, providers,
      tokens: wave * 2480, tokensSource: "measured", automationRuns: Math.round(wave / 28), automationRequests: Math.round(wave / 6),
    };
  }).filter((d) => d.requests),
  breakdown: {
    order: ["groq", "nvidia", "openrouter", "gemini", "zai"],
    days: 30,
    topModels: [
      { provider: "groq", model: "groq::openai/gpt-oss-120b", requests: 912 },
      { provider: "groq", model: "groq::llama-3.3-70b-versatile", requests: 388 },
      { provider: "openrouter", model: "openrouter::deepseek/deepseek-chat:free", requests: 301 },
      { provider: "nvidia", model: "nvidia::mistralai/mistral-large-4", requests: 244 },
      { provider: "gemini", model: "gemini::gemini-3.5-flash", requests: 120 },
      { provider: "zai", model: "zai::glm-5.3-flash", requests: 96 },
    ],
  },
};
// Slice 06, for layout only (fictional): accounts, Tell OSCAR, the ring and the thread.
let google: Connection | null = null;
let googleClient = false;
const replies: Message[] = [];
const connectionList = (): Connection[] => [
  ...(google ? [google] : []),
  ...mcp.servers.map((s): Connection => {
    const st = mcp.status.find((x) => x.name === s.name);
    return { id: s.name, kind: "server", label: s.name, who: "", state: s.enabled ? (st?.state === "ready" ? "connected" : "failed") : "off", reaches: [], trust: ["Can read", "Asks before changing", "Never deletes"], servers: [s.name], tools: st?.tools ?? [], expires: null, problem: st?.problem ?? "",
      activity: scene === "empty" ? [] : [{ id: 1, created: ago(2), origin: "chat", turn: null, server: s.name, tool: "read_text_file", arguments: "{}", result: "", ok: true, ms: 40, risk: "read", decision: "allowed" }] };
  }),
];
// Slice 09 (fictional, layout only): the You view, hushes, memory import and account roles.
const hushed = new Map<string, string | null>();
const roles = new Map<string, { role?: Connection["role"]; label?: string }>();
let importId = 1;
const imported: import("./types").MemoryImport[] = [];
const withRoles = () => connectionList().map((c) => ({ ...c, ...(roles.get(c.id)?.role !== undefined ? { role: roles.get(c.id)!.role } : {}), ...(roles.get(c.id)?.label ? { label: roles.get(c.id)!.label! } : {}) }));
if (scene === "initiative") {
  const m = say("assistant", "You mentioned physio with Dr Menon, today. How did it go?", new Date(Date.now() - 6 * 60000).toISOString(), { origin: `initiative:follow-up:${nextId}` });
  details.set(m.id, { elapsed_ms: 0, activity: [], memories: [], initiative: { kind: "follow-up", reason: "On 26 Nov you said: “Physio with Dr Menon is on Thursdays at 7 pm.”", source: 88, memory: 8 } } as ReplyDetails);
}
const companion: { [A in keyof Actions]?: (arg: Actions[A][0]) => Actions[A][1] } = {
  you: () => {
    const on = memories.filter((m) => m.state === "active");
    const item = (m: Memory, who?: string) => ({ kind: "memory" as const, id: String(m.id), text: m.text, source: m.source, when: m.created, who });
    return {
      people: [item(on.find((m) => m.key === "thesis.supervisor")!, "Prof. Rao"), item(on.find((m) => m.key === "family.mum_tablets")!, "Mum"), item(on.find((m) => m.key === "health.physio")!, "Dr Menon"), item(on.find((m) => m.key === "home.rent")!, "Mr Kulkarni")].filter((x) => x.text),
      rhythms: scene === "empty" ? [] : [
        { kind: "pattern", id: "rhythm.day", text: "Your day with OSCAR usually runs from about 10:30 to 01:30.", source: 150, count: 41 },
        { kind: "pattern", id: "rhythm.late", text: "You often work past midnight.", source: 166, count: 18 },
        { kind: "pattern", id: "rhythm.week", text: "Thursdays and Sundays are your busiest days here.", source: 61, count: 23 },
      ],
      worries: [item(on.find((m) => m.key === "family.mum_tablets")!), item(on.find((m) => m.key === "health.physio")!)].filter((x) => x.text),
      followups: [item(on.find((m) => m.key === "health.physio")!), ...tasks.filter((t) => t.state === "open").map((t) => ({ kind: "task" as const, id: `task.${t.id}`, text: t.text, source: t.source }))].filter((x) => x.text),
    };
  },
  correctPattern: () => null,
  forgetPattern: () => null,
  hush: (h) => {
    const at7 = new Date();
    at7.setDate(at7.getDate() + 1);
    at7.setHours(7, 0, 0, 0);
    const until: Record<string, string | null> = { hour: new Date(Date.now() + 3600e3).toISOString(), tomorrow: at7.toISOString(), day: new Date(Date.now() + 864e5).toISOString(), week: new Date(Date.now() + 7 * 864e5).toISOString(), forever: null };
    if (h.span === "off") hushed.delete(h.kind);
    else hushed.set(h.kind, until[h.span] ?? null);
    return [...hushed] as never;
  },
  hushes: () => [...hushed] as never,
  lookAround: () => null,
  importPrompt: () => "List everything you remember about me: facts, preferences, people, projects and routines. One fact per line, in my own terms, with the date you learned it if you know it. Leave out anything you're unsure of.",
  imports: () => imported.filter((i) => i.items.some((x) => x.state === "pending")),
  importMemories: (f) => {
    const text = f.text ?? "- Prefers dark mode everywhere.\n- Sister Aisha lives in Bengaluru.\n- Training for a 10 km run in January.";
    const items = text.split(/\n+/).map((l) => l.replace(/^\s*(\[[^\]]*\]\s*-\s*|[-*•]\s*)/, "").trim()).filter(Boolean)
      .map((t, i) => ({ id: importId * 100 + i, path: f.name, category: "profile", title: "", text: t, state: "pending" as const }));
    const m = { id: importId++, source: f.source, name: f.name, created: new Date().toISOString(), items };
    imported.push(m);
    return m;
  },
  reviewImport: (r) => {
    const m = imported.find((i) => i.id === r.id)!;
    for (const d of r.decisions) {
      const it = m.items.find((x) => x.id === d.id)!;
      it.state = d.keep ? "kept" : "dropped";
      if (d.keep) memories.push(memory(`imported.${it.id}`, d.text ?? it.text, 900 + it.id));
    }
    emit({ type: "memory" });
    return m;
  },
  setAccount: (a) => {
    const r = roles.get(a.id) ?? {};
    if (a.role === "personal") for (const [, v] of roles) if (v.role === "personal") v.role = "";
    roles.set(a.id, { ...r, ...(a.role !== undefined ? { role: a.role } : {}), ...(a.label !== undefined ? { label: a.label } : {}) });
    return { connections: withRoles(), googleClient, signingIn: null };
  },
};
const slice06: { [A in keyof Actions]?: (arg: Actions[A][0]) => Actions[A][1] } = {
  connections: () => ({ connections: withRoles(), googleClient, signingIn: null }),
  connectAccount: (f) => {
    const id = f.kind === "google" ? "google" : f.name || "server";
    emit({ type: "sign-in", id, state: "waiting", url: null, problem: "" });
    setTimeout(() => {
      if (f.kind === "google") google = { id: "google", kind: "google", label: "Google", who: "you@example.com", state: "connected", reaches: ["Gmail, read", "Calendar, read", "Drive files OSCAR makes"], trust: ["Can read", "Never deletes"], servers: ["google"], tools: ["gmail_search", "calendar_events", "drive_create"], expires: null, problem: "", activity: [] };
      emit({ type: "sign-in", id, state: "connected", url: null, problem: "" });
      if (scene === "connect" && f.kind === "google") emit({ type: "connect-offer", turn: 1, account: "google", label: "Google", reason: "", ready: false });
    }, 2500);
    return null;
  },
  cancelSignIn: () => (emit({ type: "sign-in", id: "google", state: "failed", url: null, problem: "Cancelled." }), null),
  declineConnect: (turn) => (emit({ type: "connect-offer", turn, account: "google", label: "Google", reason: "", ready: false }), null),
  revokeConnection: (id) => (id === "google" && (google = null), null),
  searchSkills: (q) => [
    { source: "example/skills", skillId: `${q}-helper`, name: `${q}-helper`, installs: 1200, installed: false },
    { source: "example/more-skills", skillId: q, name: q, installs: 310, installed: false },
  ],
  installSkill: (s) => ({ name: s.skillId, description: "", license: "MIT", scripts: [], from: s.source }),
  importSkill: (folder) => ({ name: "imported", description: "", license: null, scripts: [], from: folder }),
  describeAutomation: (q) => {
    const weekday = /weekday/i.test(q.text);
    const hour = Number(q.text.match(/\b(\d{1,2})\b/)?.[1] ?? 8);
    const mail = /mail|inbox/i.test(q.text);
    const draft: Draft = { name: q.text.replace(/^every[^,]*,\s*/i, "").slice(0, 40).replace(/^./, (c) => c.toUpperCase()), instructions: q.text.replace(/^every[^,]*,\s*/i, ""), trigger: { kind: "schedule", cron: `0 ${hour} * * ${weekday ? "1-5" : "*"}` }, zone, grants: [], budget, notify: "always", missed: "once" };
    return { draft, question: mail && !q.answer ? { text: "Which inbox?", options: ["Work", "Personal", "Both"] } : null, nextRuns: [soon(4)], worksBestWith: mail ? "google" : null, problem: null };
  },
  automationThread: (id) => ({ automation: autos.find((a) => a.id === id)!, runs: runsMock.filter((r) => r.automation === id), items: replies.filter((m) => m.origin === `automation:${id}:reply`) }),
  automationDay: () => {
    const start = new Date();
    start.setHours(0, 0, 0, 0);
    const today = (iso: string) => new Date(iso) >= start && +new Date(iso) < +start + 864e5;
    const marks: DayMark[] = [
      ...runsMock.filter((r) => today(r.started)).map((r) => ({ automation: r.automation, at: r.started, kind: r.status, run: r.id })),
      ...autos.filter((a) => a.state === "active" && a.nextRun && today(a.nextRun)).map((a) => ({ automation: a.id, at: a.nextRun!, kind: "due" })),
    ];
    return { start: start.toISOString(), now: new Date().toISOString(), zone, marks };
  },
  automationSuggestions: () => memories.filter((m) => m.state === "active" && m.occurred).slice(0, 2).map((m) => ({ text: `Remind me a week before: ${m.text.replace(/\.$/, "")}`, memory: m.id, quote: m.quote || m.text, worksBestWith: null })),
};
const saveAuto = (s: { id?: number; draft: Draft }): Automation => {
  const old = autos.find((a) => a.id === s.id);
  const next = s.draft.trigger.kind === "schedule" || s.draft.trigger.kind === "reminder" ? soon(12) : null;
  if (old) return Object.assign(old, s.draft, { nextRun: next, failures: 0 });
  const a: Automation = { ...s.draft, id: autos.length + 1, state: "active", reason: "", failures: 0, nextRun: next, lastRun: null, created: new Date().toISOString() };
  autos.push(a);
  return a;
};
const automationHandlers: { [A in keyof Actions]?: (arg: Actions[A][0]) => Actions[A][1] } = {
  automations: () => ({ automations: autos, running: {} }),
  automationRuns: (q) => runsMock.filter((r) => !q.automation || r.automation === q.automation).slice(0, q.limit ?? 40),
  saveAutomation: saveAuto,
  setAutomationPaused: (p) => {
    const a = autos.find((x) => x.id === p.id)!;
    return Object.assign(a, { state: p.paused ? "paused" : "active", reason: p.paused ? "Paused by you." : "", failures: 0 } as const);
  },
  runAutomation: (id) => {
    const a = autos.find((x) => x.id === id)!;
    emit({ type: "automation-run", automation: id, run: 0, status: "running" });
    setTimeout(() => {
      a.lastRun = runOf(id, 0, "done", "Nothing new since the last run.", { cause: "manual", ms: 5200 });
      emit({ type: "automation-run", automation: id, run: a.lastRun.id, status: "done" });
    }, 1400);
    return null;
  },
  stopAutomationRun: () => ({ stopped: false }),
  deleteAutomation: (id) => {
    autos.splice(autos.findIndex((a) => a.id === id), 1);
    return { deleted: id };
  },
  automationProposals: (message) => proposals.filter((p) => p.message === message),
  confirmProposal: (c) => {
    const p = proposals.find((x) => x.id === c.id)!;
    const a = saveAuto({ draft: { ...(c.draft ?? p.draft), grants: c.grants.filter((g) => p.asked.includes(g)) } });
    Object.assign(p, { state: "created", automation: a.id });
    return a;
  },
  dismissProposal: (id) => {
    const p = proposals.find((x) => x.id === id);
    if (p) p.state = "dismissed";
    return null;
  },
  usagePool: () => ({ ...pool, spending: { today: paid ? 0.42 : 0, month: paid ? 3.1 : 0, unpriced: false, requestsToday: 162, paidKeys: paid ? 6 : 0, limits: settings.limits,
    byProvider: paid ? { today: { openrouter: 0.31, zai: 0.11 }, month: { openrouter: 2.4, zai: 0.7 } } : { today: {} as Record<string, number>, month: {} as Record<string, number> } } }),
};
/** A reply that proposed an automation, as the model would. */
function proposeInChat(draft: Draft, asked: string[], message: number) {
  const at = (i: number) => new Date(Date.now() + (i + 0.7) * 864e5).toLocaleString(undefined, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  proposals.push({ id: proposals.length + 1, draft, asked, tainted: false, state: "open", automation: null, nextRuns: [at(0), at(1), at(2)], message });
}
if (scene === "propose") {
  say("user", "Every weekday at 8, check my notes folder for anything due this week and tell me. Also tidy the TODO list file if it's messy.", new Date(Date.now() - 60e3).toISOString());
  const r = say("assistant", "I can set that up. The card below shows exactly what would run and when. It only runs while OSCAR is open on this PC, and it won't touch your TODO file unless you tick that.", new Date().toISOString());
  details.set(r.id, { activity: [{ tool: "propose_automation", label: "Proposed an automation: Weekday notes check", ok: true }], usage: { provider: "groq", model: "openai/gpt-oss-120b", prompt_tokens: 3300, completion_tokens: 140, estimated_cost: 0 } });
  proposeInChat(
    { name: "Weekday notes check", instructions: "Look through my notes folder for anything due this week and tell me what's due. If the TODO list is messy, tidy it.", trigger: { kind: "schedule", cron: "0 8 * * 1-5" }, zone, grants: [], budget, notify: "always", missed: "once" },
    ["mcp__filesystem__write_file"],
    r.id,
  );
}

const listeners = new Set<(e: OscarEvent) => void>();
const emit = (e: OscarEvent) => listeners.forEach((l) => l(e));
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
let stopped = false;
let launchAtLogin = false;

// Projects, kept in the preview's memory only.
let chatOpen = 0;
const mockProjects: Project[] = [];
const mockChats: Chat[] = [];
const view = (): ProjectsView => {
  const project = mockChats.find((c) => c.id === chatOpen)?.project ?? null;
  return { projects: mockProjects.filter((p) => !p.archived), archived: mockProjects.filter((p) => p.archived).length, chat: chatOpen, project, chats: mockChats.filter((c) => project !== null && c.project === project && !c.archived) };
};
const mockNewChat = (project: number | null) => {
  const c: Chat = { id: mockChats.length + 1, project, title: "", folder: "", archived: false, last: null, count: 0, first: null };
  mockChats.unshift(c);
  chatOpen = c.id;
  return view();
};

async function reply(user: Message): Promise<Message> {
  stopped = false;
  emit({ type: "submitted", user });
  const id = nextId++;
  emit({ type: "stream-start", id, user: user.id, chat: chatOpen });
  await wait(350);
  emit({ type: "activity", id, tool: "recall", label: null, ok: null });
  await wait(700);
  emit({ type: "activity", id, tool: "recall", label: "Searched memory for “Prof. Rao”", ok: true });
  // A thinking model is quiet before its first word; the preview lingers so the Orb shows it.
  await wait(scene === "streaming" ? 9000 : 1800);
  const text = "Here's a short draft you can send.\n\n> Dear Prof. Rao, I have attached the current thesis draft, including the revised related-work chapter. I would be grateful for your comments before Friday's review.\n\nWant it more formal, or shall I add the chapter list?";
  let sent = "";
  for (const word of text.split(/(?<=\s)/)) {
    if (stopped) break;
    sent += word;
    emit({ type: "delta", id, chunk: word });
    await wait(28);
  }
  const assistant: Message = { id, role: "assistant", content: sent, created: new Date().toISOString(), status: stopped ? "interrupted" : "complete", attachments: [], elapsed_ms: 2600 };
  details.set(id, { elapsed_ms: 2600, activity: [{ tool: "recall", label: "Searched memory for “Prof. Rao”", ok: true }], memories: [{ source: 279, text: "Still pending: email Prof. Rao the thesis draft by Friday.", replaced: false }], usage: { provider: "groq", model: "openai/gpt-oss-120b", prompt_tokens: 2810, completion_tokens: 71, estimated_cost: 0, thought_ms: 1800, thought: "Memory #279: the thesis draft is due to Prof. Rao by Friday. Keep it short and polite, mention the revised related-work chapter, and ask before Friday's review." } });
  messages.push({ ...user, status: "complete" }, assistant);
  emit({ type: "complete", user: { ...user, status: "complete" }, assistant });
  return assistant;
}

const handlers: { [A in keyof Actions]?: (arg: Actions[A][0]) => Promise<Actions[A][1]> | Actions[A][1] } = {
  status: () => ({ configured: scene !== "nokey", model: settings.model, busy: false, learningDelayed: false, backgroundReady: true, memories: memories.filter((m) => m.state === "active").length }),
  settings: () => settings,
  setSettings: (patch) => (settings = { ...settings, ...patch }),
  history: () => messages.filter((m) => m.role === "user" || m.content),
  responseDetails: (id) => details.get(id) ?? null,
  turnTrace: () => null,
  alternative: () => ({ model: "groq::llama-3.3-70b-versatile", name: "Llama 3.3 70B" }),
  tasks: () => tasks,
  draft: () => "",
  saveDraft: () => null,
  draftAttachments: () => [],
  saveDraftAttachments: () => null,
  componentState: () => ({ "0": true }),
  saveComponentState: () => null,
  cloudModels: () => models,
  autoFree: () => {
    const free = models.filter((m) => m.verified && m.enabled && m.input_price === 0);
    const pick = free[0] ? { id: free[0].id, name: free[0].name, provider: free[0].provider } : null;
    return { pick, reason: pick ? "Groq comes first for free models" : "No free model has answered a check on your keys yet.", next: [], resting: [] };
  },
  cloudProviders: () => providers,
  cancel: () => ((stopped = true), null),
  memories: (q) => {
    const state = q?.state ?? "active";
    const term = (q?.search ?? "").toLowerCase();
    return memories.filter((m) => m.state === state && (!term || m.text.toLowerCase().includes(term))).sort((a, b) => b.id - a.id);
  },
  edit: (e) => {
    const old = memories.find((m) => m.id === e.id);
    if (old && e.text) {
      old.state = "superseded";
      memories.push({ ...old, id: memoryId++, text: e.text, quote: e.text, state: "active", replaces: old.id, updated: new Date().toISOString() });
      emit({ type: "memory" });
    }
    return null;
  },
  forget: (id) => {
    const m = memories.find((x) => x.id === id);
    if (m) m.state = "forgotten";
    emit({ type: "memory" });
    return null;
  },
  clear: () => {
    tasks.forEach((t) => (t.state = "cleared"));
    return null;
  },
  credentialAction: (c) => {
    for (const p of providers) for (const k of p.credentials) {
      if (c.id !== k.id && !(c.id === "environment" && k.source === "env")) continue;
      if (c.enabled !== undefined) k.enabled = c.enabled ? 1 : 0;
      if (c.free_account !== undefined) k.free_account = c.free_account;
      if (c.remove) p.credentials = p.credentials.filter((x) => x !== k);
    }
    return null;
  },
  saveCredential: (f) => {
    const p = providers.find((x) => x.id === f.provider)!;
    const id = `${f.provider}-saved-${p.credentials.length}`;
    p.credentials.push({ id, nickname: f.nickname || `${p.name} key`, source: "saved", enabled: 1, cooldown_until: 0, last_success: null, last_error: null, duplicate: 0, free_account: true, last_check: null, last_check_status: null });
    return { id };
  },
  setNeverBills: (b) => {
    providers.find((p) => p.id === b.provider)!.bills_free_accounts = !b.on;
    return null;
  },
  toggleModels: (t) => {
    const hit = models.filter((m) => (!t.provider || m.provider === t.provider) && (m.kind ?? "chat") === "chat");
    hit.forEach((m) => (m.enabled = t.enabled));
    return hit.length;
  },
  setRelayWaterfalls: (r) => {
    providers.find((p) => p.id === r.provider)!.in_waterfalls = r.on;
    return null;
  },
  setThinking: (t) => {
    const m = models.find((x) => x.id === t.id)!;
    m.thinking = t.thinking.mode === "auto" ? null : t.thinking;
    m.reasoning = t.thinking.mode === "none" ? [] : t.thinking.mode === "offon" ? ["off", "on"] : t.thinking.mode === "lmh" ? ["low", "medium", "high"] : t.thinking.levels.length ? t.thinking.levels : m.reasoning;
    m.levels_source = m.thinking ? "hand" : m.levels_source;
    return m;
  },
  toggleModel: (t) => {
    const m = models.find((x) => x.id === t.id);
    if (m) m.enabled = t.enabled;
    return null;
  },
  discoverModels: (d) => ({ models: models.filter((m) => m.provider === d.provider).length }),
  checkModels: async (run) => {
    // As the core: switched-on free chat models; one asked for by name even when off; nothing
    // to check is said.
    const scope = models.filter((x) => (!run?.provider || x.provider === run.provider) && (!run?.model || x.id === run.model) && (x.kind ?? "chat") === "chat");
    const ids = [...new Set(scope.map((m) => m.provider))];
    const stopped = ids.filter((id) => !scope.some((m) => m.provider === id && (m.enabled || run?.model) && m.free_here)).map((id) => {
      const name = providers.find((p) => p.id === id)?.name ?? id;
      const on = scope.some((m) => m.provider === id && (m.enabled || run?.model));
      return `${name}: ${run?.model ? "it may cost money on this key, so it isn't checked" : on ? "no switched-on model is free on this key" : "every model is switched off; switch some on to check them"}`;
    });
    const some = scope.filter((m) => (m.enabled || run?.model) && m.free_here).slice(0, 4);
    for (const [i, m] of some.entries()) {
      emit({ type: "checking", message: `Checking ${m.name}`, provider: m.provider, done: i, total: some.length });
      await wait(500);
    }
    emit({ type: "checking", message: "", done: 0, total: 0 });
    some.forEach((m) => ((m.verified = true), (m.checks = [{ probe: "chat" as const, status: "works", detail: "", checked: Math.floor(Date.now() / 1000) }])));
    return { keys: [], models: some.map((m) => ({ model: m.id, chat: "works" })), skipped_fresh: 0, stopped };
  },
  clearChat: () => ({ boundary: nextId }),
  branch: () => ({ setAside: 0 }),
  restoreSuperseded: () => ({ restored: 0 }),
  exportMarkdown: () => "# OSCAR conversation\n",
  artifactsOf: () => [],
  made: () => [],
  projects: () => view(),
  archivedProjects: () => mockProjects.filter((p) => p.archived),
  createProject: (name) => {
    mockProjects.unshift({ id: mockProjects.length + 1, name, color: (mockProjects.length % 6) + 1, folder: "", archived: false, chats: 1, last: null, unread: false });
    return mockNewChat(mockProjects[0]!.id);
  },
  renameProject: (a) => (Object.assign(mockProjects.find((p) => p.id === a.id) ?? {}, { name: a.name }), view()),
  archiveProject: (a) => (Object.assign(mockProjects.find((p) => p.id === a.id) ?? {}, { archived: a.archived ?? true }), view()),
  chats: (project) => mockChats.filter((c) => c.project === project && !c.archived),
  openChat: (id) => ((chatOpen = id), view()),
  newChat: (project) => mockNewChat(project),
  renameChat: (a) => (Object.assign(mockChats.find((c) => c.id === a.id) ?? {}, { title: a.name }), view()),
  archiveChat: (a) => (Object.assign(mockChats.find((c) => c.id === a.id) ?? {}, { archived: a.archived ?? true }), (chatOpen = 0), view()),
  moveChat: (a) => (Object.assign(mockChats.find((c) => c.id === a.chat) ?? {}, { project: a.project }), view()),
  moveHomeTail: (a) => mockNewChat(a.project),
  useFolder: (folder) => {
    const name = folder.split(/[\\/]/).pop() || folder;
    const project = mockChats.find((c) => c.id === chatOpen)?.project;
    if (project == null) {
      mockProjects.unshift({ id: mockProjects.length + 1, name, color: (mockProjects.length % 6) + 1, folder, archived: false, chats: 1, last: null, unread: false });
      return mockNewChat(mockProjects[0]!.id);
    }
    Object.assign(mockProjects.find((p) => p.id === project) ?? {}, { folder });
    return view();
  },
  workFiles: (path) =>
    path ? [{ name: "main.ts", path: `${path}/main.ts`, dir: false, size: 412 }] : [
      { name: "src", path: "src", dir: true, size: 0 },
      { name: "README.md", path: "README.md", dir: false, size: 820 },
      { name: "package.json", path: "package.json", dir: false, size: 301 },
    ],
  workRead: (path) => `// ${path}, in the preview
`,
  workChanges: () => [],
  workTouched: () => [],
  workRuns: () => [],
  workRun: (command) => ({ exit: 0, output: `ran ${command} in the preview
`, place: "box", changed: [], timed_out: false }),
  renameArtifact: (a) => { throw new Error(`No made thing ${a.artifact} in the preview`); },
  canvasOpen: (a) => ({ id: 1, reply: a.reply, title: a.title, lang: a.lang, versions: [{ id: 1, content: a.content, note: "From the reply", at: new Date().toISOString() }] }),
  canvasSave: (a) => ({ id: a.canvas, reply: 0, title: "draft", lang: "", versions: [{ id: 2, content: a.content, note: a.note, at: new Date().toISOString() }] }),
  source: (id) => messages.find((m) => m.id === id) ?? null,
  send: async (arg) => {
    if (scene === "limited") throw new Error("GroqCloud rate limit: tokens per day (TPD) on qwen/qwen3-32b is used up. It resets in 7 min; retry after 423 seconds.");
    if (arg.automation) {
      const origin = `automation:${arg.automation}:reply`;
      const user: Message = { id: nextId++, role: "user", content: arg.text, created: new Date().toISOString(), status: "complete", attachments: [], origin };
      const assistant: Message = { id: nextId++, role: "assistant", content: "Noted. The preview doesn't change automations; the app shows a card to confirm.", created: new Date(Date.now() + 1000).toISOString(), status: "complete", attachments: [], origin };
      replies.push(user, assistant);
      return { user, assistant };
    }
    const user: Message = { id: nextId++, role: "user", content: arg.text, created: new Date().toISOString(), status: "pending", attachments: [] };
    const assistant = await reply(user);
    return { user, assistant };
  },
  // Tools, for layout only: the desktop tests and screenshots use the real core.
  mcpServers: () => mcp,
  connectors: () => ({ connectors: [
    { id: "filesystem", name: "Files", summary: "Read and change files in one folder you choose.", runtime: "node", command: "npx", args: [], needs_folder: true, license: "MIT" },
  ], shelf: [], runtimes: { node: true, python: false }, githubReady: false }),
  searchRegistry: () => ({ results: [], hidden: 0 }),
  googleApps: () => ({ ready: googleClient, apps: [], accounts: [] }),
  setToolRule: (r) => ((mcp.rules = [...mcp.rules.filter((x) => x.scope !== r.scope), ...(r.rule ? [{ scope: r.scope, rule: r.rule as "allow" }] : [])]), mcp),
  toolCalls: () => [],
  skills: () => [],
  plugins: () => [],
  usage: () => [],
  searchUsage: () => ({
    engine: scene === "nokey" ? (settings.oscar_sources ? "oscar" : null) : settings.search_provider || "tavily",
    // Timings and counts from a real OSCAR Search run on 2026-11-30.
    oscar: {
      available: !!settings.oscar_sources, searxng_url: settings.searxng_url, searched: 14,
      sources: ["duckduckgo", "brave", "wikipedia", "marginalia", "searxng", "hn", "arxiv"].map((id) => {
        const on = settings.oscar_sources.split(",").includes(id) && (id !== "searxng" || !!settings.searxng_url);
        const last: Record<string, [boolean, number, number, string]> = { duckduckgo: [true, 8, 1102, ""], brave: [false, 0, 479, "busy (HTTP 429)"], wikipedia: [true, 2, 739, ""], marginalia: [false, 0, 1274, "busy (HTTP 429)"], hn: [true, 1, 614, ""], arxiv: [true, 4, 1037, ""], searxng: [false, 0, 0, ""] };
        const [ok, count, ms, note] = last[id]!;
        return { id, on, ok: on && ok, count: on ? count : 0, ms, at: on && ms ? Math.floor(Date.now() / 1000) - 40 : null, note: on ? note : "", resting: on && note.startsWith("busy") };
      }),
    },
    keys: scene === "nokey" ? [] : [
      { provider: "tavily", id: "tavily-0", nickname: "Tavily 1", enabled: true, used: 412, limit: 1000, planUsed: 412, planLimit: 1000, counted: "by the provider" },
      { provider: "tavily", id: "tavily-1", nickname: "Tavily 2", enabled: true, used: 88, limit: 1000, planUsed: 88, planLimit: 1000, counted: "by the provider" },
      { provider: "tavily", id: "tavily-2", nickname: "Tavily 3", enabled: true, used: 0, limit: 1000, planUsed: 0, planLimit: 1000, counted: "by the provider" },
      { provider: "brave", id: "brave-0", nickname: "Brave Search 1", enabled: true, used: 37, limit: 1000, counted: "by OSCAR" },
    ],
  }),
  // This PC on 2026-11-30: Docker installed, Docker Desktop not running.
  searxngStatus: () => ({ docker: "stopped", container: "unknown", url: null }),
  searxngSetup: () => { throw new Error("Docker isn't running. Start Docker Desktop, then try again."); },
  searxngRemove: () => ({ docker: "stopped", container: "unknown", url: null }),
  // The merged top of a real OSCAR Search run on 2026-11-30 ("rust async runtime research paper").
  tryOscarSearch: async () => (await new Promise((r) => setTimeout(r, 1400)), {
    results: [
      { url: "https://arxiv.org/abs/2610.09198v1", title: "arXiv 2610.09198", content: "", score: 1, via: ["duckduckgo", "arxiv"] },
      { url: "https://www.researchgate.net/publication/363947992_An_Experimental_Integration_of_io_uring_and_Tokio_An_Asynchronous_Runtime_for_Rust", title: "An Experimental Integration of io_uring and Tokio", content: "", score: 0.35, via: ["duckduckgo"] },
      { url: "https://ieeexplore.ieee.org/document/10820574", title: "IEEE Xplore document 10820574", content: "", score: 0.32, via: ["duckduckgo"] },
      { url: "https://en.wikipedia.org/wiki/WebAssembly", title: "WebAssembly — Wikipedia", content: "", score: 0.32, via: ["wikipedia"] },
    ],
    skipped: [{ source: "marginalia", why: "busy (HTTP 429)" }],
  }),
  ...automationHandlers,
  ...slice06,
  ...companion,
  answerApproval: () => null,
  importAttachment: (f) => ({ id: crypto.randomUUID(), name: f.name, mime: "application/octet-stream", bytes: Math.round(f.data.length * 0.75), chunks: 1 }),
};

export function mock(): Bridge {
  if (scene === "connect") {
    // A turn that needs Google first: the Connect card, then the answer.
    setTimeout(() => emit({ type: "connect-offer", turn: 1, account: "google", label: "Google", reason: "to read your inbox for this.", ready: googleClient }), 400);
  }
  if (scene === "streaming") {
    // Start a reply as soon as the page has drawn, to show the live state.
    setTimeout(() => {
      const user: Message = { id: nextId++, role: "user", content: "Draft the email to Prof. Rao.", created: new Date().toISOString(), status: "pending", attachments: [] };
      void reply(user);
    }, 300);
  }
  return {
    async call(action, arg) {
      const handler = handlers[action] as ((a: unknown) => unknown) | undefined;
      if (!handler) throw new Error(`The preview does not do “${action}”.`);
      return (await handler(arg)) as never;
    },
    listen(callback) {
      listeners.add(callback);
      return () => listeners.delete(callback);
    },
    openLink(url) {
      window.open(url, "_blank", "noopener");
    },
    async autostart(enabled) {
      if (enabled !== undefined) launchAtLogin = enabled;
      return launchAtLogin;
    },
    async download(name) {
      return `Downloads/${name}`;
    },
    async pickFolder() {
      return "C:/Users/you/Notes";
    },
    async artifactFile(_a, _v, file) {
      return `Creations/${file}`;
    },
    async openPlace() {},
    browser: null,
    // No second window in a browser preview.
    floatOrb: async () => false,
    sendLook() {},
    onQuick() {},
    showWindow: async () => {},
    quit: async () => {},
  };
}
