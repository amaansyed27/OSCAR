// A stand-in for oscar-core in a plain browser. It answers like the core and can be put
// into any state with ?scene= so every state can be seen and screenshotted.
// The people, places and numbers are fictional fixtures, not the owner's data.
import type { Bridge } from "./bridge";
import type { Actions, CatalogModel, McpOverview, Memory, Message, OscarEvent, Provider, ReplyDetails, Settings, Task } from "./types";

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
    usage: { provider: "groq", model: "openai/gpt-oss-120b", prompt_tokens: 3102, completion_tokens: 96, estimated_cost: 0 },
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
    reasoning: [], input_price: null, output_price: null, kind: "chat", latency_ms: 420, enabled: true,
    free_here: true, verified: true, checks: [], quota: null, ...extra,
  };
};
const models: CatalogModel[] = [
  model("groq::openai/gpt-oss-120b", "GPT OSS 120B", { reasoning: ["low", "medium", "high"], input_price: 0.15, output_price: 0.6, quota: { requests_left: 941, requests_limit: 1000, tokens_left: 162_000, tokens_limit: 200_000, updated: Date.now() / 1000 } }),
  model("groq::openai/gpt-oss-20b", "GPT OSS 20B", { reasoning: ["low", "medium", "high"], input_price: 0.075, output_price: 0.3 }),
  model("groq::qwen/qwen3.8-27b", "Qwen 3.8 27B", { vision: true }),
  model("nvidia::nvidia/nemotron-3.5-super-vl-120b-a12b", "Nemotron 3.5 Super VL", { vision: true }),
  model("nvidia::mistralai/mistral-large-4-1t-a52b", "Mistral Large 4"),
  model("gemini::gemini-3.5-flash", "Gemini 3.5 Flash", { verified: false, context: 1_048_576, vision: true }),
  model("openrouter::nvidia/nemotron-3.5-super-vl:free", "Nemotron 3.5 Super VL (free)", { input_price: 0, output_price: 0 }),
  model("openrouter::anthropic/claude-fable-5.2", "Claude Fable 5.2", { input_price: 3, output_price: 15, free_here: false, verified: false }),
  model("zai::glm-5.3-flash", "GLM 5.3 Flash", { verified: false, context: null }),
];

const provider = (id: string, name: string, data_policy: string, keys: number, bills = false): Provider => ({
  id, name, base: "", protocol: "openai", auth: "bearer", kind: "inference", enabled: true, model_count: models.filter((m) => m.provider === id).length,
  data_policy, bills_free_accounts: bills,
  credentials: Array.from({ length: scene === "nokey" ? 0 : keys }, (_, i) => ({ id: `${id}-${i}`, nickname: `${name} ${i + 1}`, source: "env", enabled: 1, cooldown_until: 0, last_success: null, last_error: null, duplicate: 0, free_account: true, last_check: null, last_check_status: "works" })),
});
const providers: Provider[] = [
  provider("groq", "GroqCloud", "Agreement bars training on requests. Content is not kept by default.", 4),
  provider("nvidia", "NVIDIA NIM", "Trial terms are reported to allow using content to improve products.", 2),
  provider("gemini", "Google AI Studio", "Unpaid use: Google may use content to improve products, and people may review it.", 3),
  provider("openrouter", "OpenRouter", "Depends on the host. OSCAR asks for hosts that do not collect data.", 4, true),
  provider("zai", "Z.ai", "No policy checked.", 2, true),
  { ...provider("tavily", "Tavily", "Search queries are sent to Tavily.", 3), kind: "search" },
];

let settings: Settings = {
  model: "groq::openai/gpt-oss-120b", reasoning: "low", waterfall: [], waterfall_profiles: [], spending_ceiling: "",
  search_mode: "auto", search_paid_credits: "0", rich_ui: true, theme: "system", learn: true,
  background_models: true, background_providers: ["groq", "ollama"], rotate_keys: false, permission_mode: "secure", inputTokens: 16000,
  recall: { model: "potion-base-8M@bf8b056", folder: String.raw`%APPDATA%\oscar\models\potion-base-8M`, megabytes: 30.9, problem: "", memories_indexed: 24 },
  personalization: { name: "Amaan", background: "", projects: "", profile: "", instructions: "" },
};

const mcp: McpOverview = {
  servers: [{ name: "filesystem", transport: { kind: "stdio", command: "npx", args: ["-y", "@modelcontextprotocol/server-filesystem", "D:\notes"], env: {} }, enabled: true, secrets: [] }],
  status: [{ name: "filesystem", state: "ready", tools: ["read_text_file", "write_file", "list_directory"], reports: "secure-filesystem-server 0.2.0", problem: "", scopes: ["mcp__filesystem__read_text_file", "mcp__filesystem__write_file", "mcp__filesystem__list_directory"] }],
  rules: [],
  mode: "secure",
};

const listeners = new Set<(e: OscarEvent) => void>();
const emit = (e: OscarEvent) => listeners.forEach((l) => l(e));
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
let stopped = false;

async function reply(user: Message): Promise<Message> {
  stopped = false;
  emit({ type: "submitted", user });
  const id = nextId++;
  emit({ type: "stream-start", id, user: user.id });
  await wait(350);
  emit({ type: "activity", id, tool: "recall", label: null, ok: null });
  await wait(700);
  emit({ type: "activity", id, tool: "recall", label: "Searched memory for “Prof. Rao”", ok: true });
  const text = "Here's a short draft you can send.\n\n> Dear Prof. Rao, I have attached the current thesis draft, including the revised related-work chapter. I would be grateful for your comments before Friday's review.\n\nWant it more formal, or shall I add the chapter list?";
  let sent = "";
  for (const word of text.split(/(?<=\s)/)) {
    if (stopped) break;
    sent += word;
    emit({ type: "delta", id, chunk: word });
    await wait(28);
  }
  const assistant: Message = { id, role: "assistant", content: sent, created: new Date().toISOString(), status: stopped ? "interrupted" : "complete", attachments: [], elapsed_ms: 2600 };
  details.set(id, { elapsed_ms: 2600, activity: [{ tool: "recall", label: "Searched memory for “Prof. Rao”", ok: true }], memories: [{ source: 279, text: "Still pending: email Prof. Rao the thesis draft by Friday.", replaced: false }], usage: { provider: "groq", model: "openai/gpt-oss-120b", prompt_tokens: 2810, completion_tokens: 71, estimated_cost: 0 } });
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
  tasks: () => tasks,
  draft: () => "",
  saveDraft: () => null,
  draftAttachments: () => [],
  saveDraftAttachments: () => null,
  componentState: () => ({ "0": true }),
  saveComponentState: () => null,
  cloudModels: () => models,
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
  toggleModel: (t) => {
    const m = models.find((x) => x.id === t.id);
    if (m) m.enabled = t.enabled;
    return null;
  },
  discoverModels: (d) => ({ models: models.filter((m) => m.provider === d.provider).length }),
  checkModels: async (run) => {
    for (const m of models.filter((x) => !run?.provider || x.provider === run.provider).slice(0, 4)) {
      emit({ type: "checking", message: `Checking ${m.name}` });
      await wait(500);
    }
    emit({ type: "checking", message: "" });
    return { verified: models.filter((m) => m.verified).length };
  },
  clearChat: () => ({ boundary: nextId }),
  source: (id) => messages.find((m) => m.id === id) ?? null,
  send: async (arg) => {
    if (scene === "limited") throw new Error("GroqCloud is rate limited; retry after 42 seconds.");
    const user: Message = { id: nextId++, role: "user", content: arg.text, created: new Date().toISOString(), status: "pending", attachments: [] };
    const assistant = await reply(user);
    return { user, assistant };
  },
  // Tools, for layout only: the desktop tests and screenshots use the real core.
  mcpServers: () => mcp,
  connectors: () => ({ connectors: [
    { id: "filesystem", name: "Files", summary: "Read and change files in one folder you choose.", runtime: "node", command: "npx", args: [], needs_folder: true, license: "MIT" },
    { id: "memory", name: "Knowledge graph", summary: "A separate notebook of entities and relations.", runtime: "node", command: "npx", args: [], needs_folder: false, license: "MIT" },
    { id: "fetch", name: "Fetch", summary: "Read a web page as text.", runtime: "python", command: "uvx", args: [], needs_folder: false, license: "MIT" },
  ], runtimes: { node: true, python: false } }),
  setToolRule: (r) => ((mcp.rules = [...mcp.rules.filter((x) => x.scope !== r.scope), ...(r.rule ? [{ scope: r.scope, rule: r.rule as "allow" }] : [])]), mcp),
  toolCalls: () => [],
  skills: () => [],
  plugins: () => [],
  usage: () => [],
  answerApproval: () => null,
  importAttachment: (f) => ({ id: crypto.randomUUID(), name: f.name, mime: "application/octet-stream", bytes: Math.round(f.data.length * 0.75), chunks: 1 }),
};

export function mock(): Bridge {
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
  };
}
