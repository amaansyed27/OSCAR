# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-11-30 · **Where:** Slice 05b (closing), on `main`

Labels: **VERIFIED-IN-APP** (seen in the running desktop app), **FIXTURE-TESTED** (real app or core against a local fixture model), **NOT VERIFIED**.

## Slices

| # | Slice | Status |
|---|---|---|
| 01 | Desktop conversation + LRA | Built (Codex era), superseded by Slice 03 |
| 02 | Cloud intelligence: BYOK, routing, files, vision, research | Built (Codex era), superseded by Slice 03 |
| 03 | Correction & redesign | Merged to main |
| 03b | Recall at scale (hybrid FTS + potion-base-8M, research in docs/LRA.md) | Built, merged to main |
| 04 | Plugins, MCP, connectors, skills, permission modes, Activity, Usage v1 | Built, merged to main |
| 05 | Automations + Usage v2 | Built, merged to main; chat-created run completion and unattended write approval not seen live |
| 05b | Rich replies v2 + personalisation | Built, merged to main; UI being reworked with the owner now |
| 06 | Connections & Automations, done right. Opens with the big audit + full test run of the app as it is (every NOT VERIFIED item). Connections woven into the product: one Connection object (OAuth identity + MCP servers + scopes + trust) read by chat, Files, Memory, Search, Automations; OAuth connect incl. Google via the owner's own client; inline Connect in chat; `@` mentions; skills.sh for skills; a quiet Accounts list in Settings; the Tools page retired. Automations: describe it to OSCAR first (form is the fallback), played back as a tappable sentence, one thread per automation (edit by talking), a day ring with next run and last result, suggestions from memory, "Works best with X · Connect", start-with-Windows asked at the first timed automation; chat-created runs verified live | Next |
| 07 | Files & artifacts: one contract — anything written to a workspace `outputs/` becomes an artifact, whoever made it (OSCAR's model via a sandboxed runner with Python + Node + ffmpeg, later ACP agents, MCP tools, Workers, media models). Viewers by file type (image, svg, audio, video, pdf, office, html, csv, code, 3D; unknown → file card), SKILL.md crafts for quality, versions + provenance (the code that made it); Google Drive as a place to save | |
| 08 | Work mode: folder chip + file tools; terminal; work trail | |
| 09 | OSCAR Companion & personality: floating Orb, expressions, proactive presence, an OSCAR personality and brand pass across the app | |
| 10 | Growth (learning like a human): background consolidation turns episodes into lessons (inferences with evidence, confidence, sources; visible, correctable, forgettable, decaying; never override the owner's own words); feedback (corrections, regenerations, edits) as evidence; skills offered from repeated tasks and refined after each use; automations offered from patterns; the "grows with you" sidebar tab, a 3D graph of lessons and skills forming over time | Directly after Companion |
| 11a | Workers: Agents tab, OSCAR delegates from chat and supervises, private sandbox per Worker, files + terminal + browser, approval gates, work trail | |
| 11b | Computer use: Windows UI control, teach-a-task routines, owner takeover for logins/2FA/CAPTCHAs | |
| 12 | Hardening: export/delete, security pass | |
| 13 | Voice: bake-off first (whisper.cpp, faster-whisper, sherpa-onnx, Groq Whisper, Piper, Kokoro, Silero), streaming + barge-in | |
| 14 | Chief of Staff: mail, calendar, commitments, briefings | |
| 15 | Cloud Core on Oracle Always Free: one-click setup OSCAR does itself, pairing, sync, backup | |
| 16 | OSCAR Mobile (Android) | |
| 17 | Android features + first release: versioning starts, signed installer, updater (checks and auto-updates, Codex-style), personalised immersive first-run onboarding | |
| 18 | ZeroBook home server + local models | Last |
| — | Public launch (website, docs, demo, outreach) | Parked: OSCAR is a personal Dawnlight experiment, not released |
| — | LRA v2, hardware | Only on measured need / deferred |

## Current work (live fixes with the owner)

Order agreed (restructured 2026-12-01): finish the UI revamp, bugs and feature fixes (done) → **Connections & Automations (Slice 06), opening with the big audit and full test run of the app as it is** (including every NOT VERIFIED item below) → files & artifacts (Slice 07) → work mode (Slice 08) → Companion & personality (Slice 09) → Growth (Slice 10) → Workers and computer use (Slice 11).

- **UI alignment pass and one Thinking control** (this run, owner: "that tick mark alignment, also this alignment issue is on many components throughout the app ... leave only the thinking in that switcher, remove the extra one which in the chatbar").
  - **Root causes:** icons were inline SVGs sitting on the text baseline, so wrappers that weren't flex (the picker tick, the Permission tick, the Settings "fold" buttons) drew them a few px high. The global `.icon` rule also forced 18px, so every `size=` in the app was ignored (13px chevrons drew at 18).
  - **Fixes:** icons are block-level and keep their requested size. Small markers (picker tick, provider swatches, key-health dots, OSCAR Search source dots, checklist boxes, memory task rings) sit on their title line rather than between title and subtitle, using explicit line heights instead of magic offsets. Large tiles (Search mode icons) still span their block, by design. The chat bar's "Thinking: …" chip is gone; thinking is set only in the model picker (Off/Auto/Deep for waterfalls, the model's own levels for one model).
  - **FIXTURE-TESTED (dev preview, mock data, 1280×720, both themes):** a measuring script compared each icon/marker centre with its neighbouring text across the chat scenes, model picker, Permission menu, Memories, Automations, Tools, Usage and every Settings section. Everything is within 1.5 px, except the three 34px Search mode tiles (intended). Picker tick centre = model-name centre exactly. `svelte-check` 0 errors; desktop suite passes. Evidence: `.oscar/evidence/align-*.png`, `align-desktop-test.txt`. NOT VERIFIED: the owner's eye in the real app, now that icons are at their intended (sometimes smaller) sizes.
- **Auto modes follow whatever providers have keys** (this run, owner: "auto free, efficient, super etc need to update automatically and be dynamic irrespective to added providers").
  - **Per provider, not all-or-nothing:** a provider with a checked model takes part with its checked models only, ranked first. A provider with nothing checked yet (just added, or its first check still running) takes part with its unchecked models, ranked after those. So adding a provider works at once, and one provider's checks no longer shut the others out. Free mode's zero-price rule and Efficient's known-price rule still apply to both groups.
  - **Super no longer needs hand-entered scores** (it used to fail with "no recorded quality evidence"): a recorded score still wins; otherwise it ranks on an estimate from the listing (size in the name such as 120b or 1t, ignoring an "a22b" active size; pro/large vs mini/flash/lite; reasoning; tools; 128k+ context). The picker hint now reads "The strongest model your keys can reach."
  - **Keeper:** about 20 s after start and every 6 hours, each enabled chat provider with a key has its model list refreshed if it is over a day old, then new or stale models are checked (free only, 2.5 s pacing, one run at a time). Saving a key starts this at once for that provider. This replaces the one-off first-run check.
  - **VERIFIED-IN-APP (isolated data folder, owner's keys as free accounts, $0 limits, nothing checked):** "hi" was answered on Auto Free and on Auto Super. With no button pressed, the background refresh had checked Groq models by about 60 s (`allam-2-7b`, `gpt-oss-120b`, `gpt-oss-20b`, `gpt-oss-safeguard-20b` by 73 s). Evidence: `.oscar/evidence/auto-dyn-*.png`. FIXTURE-TESTED: per-provider ordering and Super in the platform test; a unit test for the quality estimate; all core suites pass. Follow-up run, VERIFIED-IN-APP (isolated data, a made-up Mistral key so no real key was handled): saving the key started "Updating Mistral AI models" within 1 s, while the startup run was still to come; Auto Efficient answered "hi" at $0 limits; with `OSCAR_REFRESH_EVERY=30` (test-only override of the 6 hours) the second background run started 34 s after the first ended. Fixed on the way: a key saved while the full run was going was silently skipped; now each provider's run is guarded on its own. Models whose names show they can't chat (speech, image, embedding, prompt-guard, detector) are skipped by checks and by the unchecked fallback; provider lists label some of them "chat". FIXTURE-TESTED for that skip; NOT VERIFIED live: how much shorter the first full run is now (it was about 25 minutes with the owner's providers, mostly Gemini rate limits).
  - **Risk:** the quality estimate is a heuristic from names, not benchmarks. A trusted score source (Artificial Analysis' free API needs a key and attribution) is parked in LATER for the owner's decision.
- **Auto answers out of the box** (earlier this run, after the owner's "hi" got "No free model that passed a live check fits this request").
  - **Cause:** Auto (OSCAR's built-in waterfalls) drew only on models that passed a live check, and the owner's data had none: 40 enabled models, an empty `model_checks`. A check run then marked every Groq model failed, because the check sent the model's list price ($0.075 / $0.30) instead of the free-account price ($0), and the owner's $0 spending limit refused it.
  - **Fixes:** until any model has passed a check, Auto draws on the enabled models with a key, and free mode's zero-price rule still applies, so no paid inference is used. Once any model has passed, Auto uses only checked models, as before. A new install checks its models once in the background at startup (free only, the usual 2.5 s pacing). Checks price free-account models at $0. A `failed` check is no longer "fresh" for 7 days, so it is retried on the next run.
  - **VERIFIED-IN-APP (isolated data folder, the owner's keys as free accounts, $0 limits, Auto Free, no checks yet):** "hi" was answered ("Hi! How can I help you today?"). The startup check ran by itself, and all five Groq chat models passed (`gpt-oss-120b`, `gpt-oss-20b`, `qwen3.8-27b`, `allam-2-7b`, `gpt-oss-safeguard-20b`). The two prompt-guard models failed, as expected for non-chat models. FIXTURE-TESTED: the platform test now covers both states (none checked → free models; one checked → only that one); all 17 core suites pass. NOT VERIFIED on the owner's own data: it already has OpenRouter checks, so the startup check won't run there. Press Check models once to re-check the Groq models that failed wrongly.
- **OSCAR Search works out of the box; SearXNG in Docker is an optional extra** (earlier this run). Core and UI.
  - **No Docker, no Python, no key needed.** Everything OSCAR Search needs runs inside OSCAR. SearXNG can't ship inside OSCAR (it is a Python web app, Linux-first), so OSCAR Search covers the main part of what it adds with its own built-in sources instead.
  - **New built-in sources:** Brave's results page (read like a browser; results rebuilt from the data in the page, 2 s gap, rests 10 minutes when busy), and DuckDuckGo Lite, used when DuckDuckGo's main page is busy or empty. A 200 answer that is a captcha page now counts as busy, not as "no results". Tried and rejected live: Mojeek (block page), Bing (no results without scripts), Yahoo (500), Startpage and Qwant (403).
  - **AI fallback:** when a keyed engine (Tavily, Brave Search, Exa) fails to connect or a query fails, research falls back to OSCAR Search, so the model's `web` tool and pre-answer evidence still get results.
  - **SearXNG, optional (new `providers/searxng.rs`):** the Search page asks Docker how it stands. If Docker isn't installed, the SearXNG row is hidden, and a small link remains for an address elsewhere. If Docker is installed but not running, one line asks you to start Docker Desktop. If it is ready, "Run SearXNG" writes a settings file (JSON on, limiter off, its own secret) in OSCAR's data folder. It then starts the official image as `oscar-searxng` on a free loopback port from 8888 with `--restart unless-stopped`, waits for a JSON answer, and adds it as a source. Remove stops and deletes the container; the settings file stays.
- **OSCAR Search: OSCAR's own search engine, no key** (earlier this run). Core (`providers/oscar_search.rs`) and UI (Search page).
  - **How it works:** it asks open sources at once and merges their pages by reciprocal rank fusion (weight / (60 + rank), the way SearXNG ranks). Pages that several sources agree on rise. Duplicates merge by address, ignoring scheme, `www.`, trailing slashes and `utm_` parameters; an arXiv paper's abs, pdf and version links count as one. Each result says which sources found it. Ideas from SearXNG (AGPL) and ddgs (MIT); no code copied.
  - **Sources:** DuckDuckGo's HTML results page, Wikipedia's API and Marginalia's shared `public` key every time. Hacker News (Algolia) joins for tech questions and arXiv for research questions. The owner's own SearXNG joins once its address is set. Each source has polite gaps between calls (DuckDuckGo 1.5 s, arXiv 3 s) and an 8 s timeout. A busy source (202, 403, 429 or 503) rests for 2 minutes, or 10 for DuckDuckGo. If every source fails, the search fails and says why; nothing is invented.
  - **Choosing the engine:** the owner's pick, else the first engine with a key, else OSCAR Search. Tavily, Brave and Exa are unchanged. OSCAR Search has no limit and counts searches a month for display only. It is off in fixture (test) runs, so the suites stay offline.
  - **SearXNG exception:** the one loopback address OSCAR may reach is the SearXNG address the owner sets (localhost, 127.0.0.1 or [::1]), with its own client: no proxy, no redirects, an 8 s timeout. Anything else must be a public HTTPS address passing the usual cloud checks. SearXNG must have `json` in `search.formats`.
  - **Search page:** the hero reads "No key needed" when OSCAR Search is in use. An OSCAR Search section shows each source as a thread braiding into the Orb, with its last result count and time, busy sources in terracotta, and switched-off ones dashed. Clicking a source turns it on or off. "Try OSCAR Search" runs a real search with no model (new action `tryOscarSearch`): light runs down the live threads while it searches, then the merged results land with chips naming their sources. The keyed engines sit below as "Engines with a key". The rail popover says "OSCAR Search" when it is the engine.
  - **Live check (core test against the real sources, one throttled query, 2026-11-30; not in the app):** DuckDuckGo 8 results in 0.9 s, Wikipedia 2, Hacker News 1, arXiv 4. Marginalia's public key answered 429 and was skipped. The arXiv paper that DuckDuckGo also found merged to the top. FIXTURE-TESTED: 4 unit tests (merge, DuckDuckGo HTML, Wikipedia, HN and arXiv parsing, routing and the SearXNG guard), the dev preview at 1280×720 in both themes (`.oscar/evidence/oscar-search/`), and the desktop suites (8/8 and 8/8). NOT VERIFIED: a search from a real chat turn in the desktop app, the Try box against live sources in the desktop app, and SearXNG (none is running here).
  - **Live check, second run (core test, one throttled query, 2026-11-30; not in the app):** DuckDuckGo 8 in 1.1 s, Wikipedia 2, Hacker News 1, arXiv 4; Brave and Marginalia answered 429 and were skipped. Brave returned real results in an earlier probe that day, then a captcha page: **Brave is best-effort**, good for a few searches before it walls off. FIXTURE-TESTED: Brave and DuckDuckGo Lite parsing, a SearXNG settings file test (83 lib tests), `ui:check` 0 errors, the Search page in both themes at 1280×720 with Docker "installed but stopped" as on this PC (`.oscar/evidence/oscar-search-2/`), and the desktop suites (8/8 and 8/8). NOT VERIFIED: "Run SearXNG" end to end (Docker Desktop isn't running here, and the first run downloads the image), the keyed-engine fallback against a real failing key, and an installed release build.
- **Settings rework, round 2: usage by provider, Search, splits and motion** (previous run). Core and UI. FIXTURE-TESTED: the dev preview at 1280×720 in both themes, free and paid scenes (`.oscar/evidence/settings3/`); core tests (77 + suites); the desktop suite (all nine Settings sections open) and the automations UI suite (8/8, the low pool shown on the new Usage bars). NOT VERIFIED with the owner's real data or keys.
  - **Sidebar:** grouped (You · Thinking · Spending · App), an icon and a live reading per item, and a search box (Enter opens the first match). Opens on About you.
  - **Usage and limits:** Today / History. Today is a one-line status and at most three bars (free pool; spent today and this month once a key can spend) in provider colours. Click a bar and it unstacks: each provider drops into its own row and stretches to its own scale. Three main limits; the rest fold away (free owners see $0 and their spending limits folded). History: 7 or 30 days of stacked columns by provider that rise in, the most-used models, and where requests went (conversation vs automations).
  - **Provider colours** are given in order of first use (from the usage ledger) and stay fixed; six tokens per theme.
  - **The rail's usage ring** draws what's left per provider in those colours. Clicking it spins the ring and grows a popover from it: the pool bar unstacks by itself, then spent today (paid), search credits, and "Open Usage and limits →".
  - **Search (new page):** credits left this month as a row of notches (one drops out per search); when to search as three cards; which engine; per-key monthly usage; paid search credits (moved from Usage).
  - **Brave and Exa** join Tavily (core). Brave: `GET /res/v1/web/search`; Exa: `POST /search`, both read back as Tavily's shape. OSCAR counts their searches per month itself (Brave about 1,000 from its $5 credit, Exa about 800 from $10), so the counts are OSCAR's, not the provider's. NOT VERIFIED live: no Brave or Exa key was used.
  - **Providers and keys:** a split. Providers on the left with a dot per key (it breathes when the key answered in the last 3 minutes), "Add a provider" at the foot, with Free tier / Paid / Your own endpoint shelves. A resting key shows a ring that fills as its rest runs out. Search keys live on Search. Key rotation stays here, unchanged.
  - **Models:** a split. Providers with "N of M answering" and a bar; one-line model rows; Answering / Free / All; switched-off and failed models fold away; Find searches every provider. "Check again" sweeps a band of light down the rows while the check runs.
  - **Fun touches:** Memory fans the four newest memories as cards (hover spreads them). Style rewrites its sample answer word by word as the dials move (an illustration, not a model call). Waterfalls drops a water drop onto "Answering now" with a ripple. Appearance's miniatures type their lines and the Orb breathes on hover. Everything holds still under reduced motion.
  - **Decision:** "Where it went" shows only conversation vs automations, because the ledger has no purpose column (memory tidying counts as conversation). Parked in LATER.
  - Still from round 1: the owner limits in the core (spend a day/month, requests a day, keep for conversation, background tokens, at a limit). Not seen with a real paid key.
- **Conversation UI rework** (`6a87d70`): centred column, sources lane, folded step line, permission chip.
  - Desktop 8/8, rich-UI 10/10 and tools-UI 16/16 passed (FIXTURE-TESTED). The step line was checked in screenshots.
  - **Sources lane: NOT VERIFIED visually.** No fixture or copied data had sources.
  - Owner review pending.
- **Model picker, waterfalls and thinking** (`c2c7dd1` and the commit after it). FIXTURE-TESTED in the dev preview at 1280×720, both themes (`.oscar/evidence/picker/`, `.oscar/evidence/thinking/`); core tests pass. NOT VERIFIED in the desktop app (`tauri dev`); OSCAR is not installed until a later slice.
  - Picker: waterfalls first, with Off/Auto/Deep; then provider → model. The owner's waterfalls are created, edited (order, per-step thinking level) and deleted inside the picker.
  - **Decision:** a hand-picked model answers alone. Old fallbacks fold into a "My fallbacks" waterfall on start-up, so nothing set up is lost.
  - Thinking levels per model: waterfalls map Off/Auto/Deep onto each model's own levels; the composer chip shows the chosen model's levels, or hides when it has none. Qwen 3.8 27B's levels reach the owner's data after "Check models".
  - Thinking trace: Groq streams it in `delta.reasoning` (checked live 2026-11-29: `tests/live_reasoning.rs`, two free requests). Saved in the reply's usage and shown folded as "Thought for Ns". Other providers' fields are parsed but NOT VERIFIED live.
  - The Orb's thinking lap and OSCAR's word list (`app/src/lib/musings.ts`). The Kit says the sun shouldn't loop as a distraction, so it runs only before the first word and holds still under reduced motion.
- **Fallback context-size gap: fixed** (FIXTURE-TESTED, `tests/fallback.rs`, 3 tests; a mutation check confirms the rate-limit test catches the old code).
  - A fallback with a tight context now answers with a smaller reply budget (at least 1,024 tokens) instead of being refused. Evidence is never cut.
  - A skipped model no longer hides the real error. Before, a 429 followed by a too-small fallback lost the turn, because the wait-and-retry never ran. Now OSCAR waits and retries.
  - When nothing fits at all, the error says the conversation is too long and asks for a model that reads more.
  - Not seen live: a real provider drop is needed to trigger it.

## Verified vs not (Slices 03b–05b)

**VERIFIED-IN-APP**
- **Folder watch** finishes in 14 s.
- **Tray reminder** shows its toast.
- **Launch at login and start hidden:** both work.
- **Next schedule after a real kill** fires 43 s after restart.
- **MCP Apps and the HTML preview** load sandboxed.
- **Stdio MCP servers** connect, and a killed server restarts.
- **A hung MCP call** times out, and Stop ends a call waiting on approval.

**FIXTURE-TESTED**
- **Automations engine:** budgets, retries, missed-run policy, unattended permission.
- **Canvas.**
- **Message actions:** select-to-explain, edit, branch, regenerate, export.
- **Personalisation layers.**
- **Usage estimates for providers that report nothing.**
- **Approve/deny of an unattended write.**

**NOT VERIFIED**
- **MCP over streamable HTTP:** a tool call over HTTP was checked in the core only.
- **MCP first-start wait:** the 300 s wait was checked in the core only.
- **Auto routing:** skipping capped keys or models ahead of time was not seen in the app.
- **Tavily:** search with a spent budget was not run in the app.
- **Chat-created automation:** a live one never finished its run (stream cut, then a provider 502).
- **Unattended write:** approve/deny was not checked live.
- **Sleep/wake behaviour:** not allowed to sleep the machine.
- **Regenerate with a different model:** the fixture has one model.
- **Reply quality beyond gpt-oss-120b:**
  - gpt-oss-120b reached 30/30 on the 30-prompt eval;
  - mistral-large reached 22/30, and every miss was a provider drop or the fallback;
  - the judge rubric is sparse, because the judge was rate-limited.
- **Recall test:** the hard test (40 facts under 300 unrelated memories) has not been re-run with hybrid recall.

## Decisions (and why)

- **Hybrid recall uses potion-base-8M, not bge-small.**
  - At 1,000 memories, potion scores 22/24 and bge-small 23/24.
  - bge-small costs about 6.7× the RAM and 5× the latency.
- **Workers will reuse the unattended run loop.** A Worker is an automation without a trigger. It keeps the same budgets, permission decision, MCP tools, approvals and Activity log. Pages show in the MCP Apps sandbox.
- **Computer use: adopt MCP servers, don't write drivers.** Candidates, to be checked live first:
  - CursorTouch/Windows-MCP (MIT, UI Automation);
  - microsoft/playwright-mcp (Apache-2.0).
- **Key rotation (`rotate_keys`) stays off** on the owner's data and in tests.
- **The per-key proxy idea is the owner's** (see docs/LATER.md). Its code is never built, changed or removed by the agent.
- **Generated UI (DIL-style) is parked** in docs/LATER.md.
- **Audit B finding 5 is closed (owner, 2026-11-29).** MCP tool descriptions and earlier history don't taint the turn, as in normal AI chats.
  - The hold-on-change check guards descriptions: a server whose descriptions change waits until it is trusted again.
  - Tainting on descriptions would make Secure mode ask about almost everything.

## Known issues and risks

- **Groq multi-key rotation:** not a bug. With `rotate_keys` off (the agreed setting), a 429 holds every Groq key, because the limit is per account. With it on, the next request moves keys, but the turn that hit the limit falls back to another model instead of retrying on the next key. Pooling separate free accounts is against Groq's terms. Waiting on the owner's call.
- **Models with no published context size** still count as 8192 (the size the live check proves), so long conversations skip them. Measuring a larger proven size is possible later.
- **MCP Apps frames receive Tauri's globals.** Calls from the frame get no answer (tested), but that depends on WebView2 behaviour.
- **A toast clicked after it has moved to Action Center** may not open OSCAR.
- **The usage guard reads the whole Auto pool** (by design).
- **OSCAR Search reads DuckDuckGo's and Brave's results pages** with a browser User-Agent, which is scraping. Neither site's terms clearly allow it, and it may block or change the page at any time. OSCAR then skips it and rests it, and the other sources carry on. It can be switched off on the Search page.
- **Marginalia's shared key is often busy,** and its results are licensed CC-BY-NC-SA 4.0 (non-commercial). A free personal key by email would help.
- **Source health is in memory** and resets when OSCAR restarts.
- **One MCP test is flaky:** `a_server_whose_tool_descriptions_change_is_held_until_trusted_again` failed 1 run in 3 (timing). Untouched by this run; parked in LATER.
- **Brave and Exa credits are OSCAR's own count,** not the provider's. Searches made with the same key elsewhere aren't seen.
- **Spending is an estimate from listed prices,** not the provider's bill. A model with no listed price counts as unknown: under a dollar limit it is skipped, and the total is marked "at least".
- **A stale Windows `OPENROUTER_API_KEY` user variable** still exists. The owner should remove it.

## Try first

1. Start OSCAR, wait a minute (the Keeper re-checks the Groq models that failed wrongly), then say hi on Auto Free and on Auto Super.
2. Settings → Search: start Docker Desktop, press Check again, then Run SearXNG (the first run downloads the image). Then type a question into "Try OSCAR Search" and watch the threads. Then remove or switch off the Tavily keys and ask OSCAR something current in chat, to see OSCAR Search answer a real turn.
2. Settings: click the usage ring on the rail, then a bar on Usage and limits to unstack it; try History at 30 days. On Search, check the Tavily keys' monthly counts against Tavily's dashboard. On Models, press Check again.
2. The new conversation screen: ask something that triggers a web search, then look for the Sources lane on the right.
3. Decide on Groq rotation (see Known issues).

## Commands

Run the app (dev):
```powershell
npm start
```
Core tests:
```powershell
npm test
```
Type check:
```powershell
npm run ui:check
```
Desktop suites, run one at a time (close OSCAR first, because of the single-instance lock):
```powershell
npm run test:desktop
```
```powershell
npm run test:tools-ui
```
```powershell
npm run test:rich-ui
```
```powershell
npm run test:automations-ui
```
Local build and check (no release before Slice 17):
```powershell
npm run build; npm run test:release
```
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
