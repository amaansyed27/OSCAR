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
| 06 | Workers & computer use: private container per Worker, taught routines, approval gates, audit trail | Next |
| 07 | Ship it: Windows 0.0.1 (installer, onboarding, signed builds, auto-update, export/delete, security pass) | |
| 08 | Voice: bake-off first (whisper.cpp, faster-whisper, sherpa-onnx, Groq Whisper, Piper, Kokoro, Silero), streaming + barge-in | |
| 09 | OSCAR Companion: floating Orb, expressions, proactive presence | |
| 10 | Chief of Staff: mail, calendar, commitments, briefings | |
| 11 | Cloud Core on Oracle Always Free: one-click setup OSCAR does itself, pairing, sync, backup | |
| 12–13 | OSCAR Mobile (Android) + Android features | |
| 14 | ZeroBook home server + local models | Last |
| — | Public launch (website, docs, demo, outreach) | Parked: OSCAR stays private for a while |
| — | LRA v2, hardware | Only on measured need / deferred |

## Current work (live fixes with the owner)

Order agreed: finish the UI revamp, bugs and feature fixes → **big audit and full test run of the app as it is** (including every NOT VERIFIED item below) → work mode (not designed yet) (folder chip and file tools; terminal; work trail) → Plugins/Tools page → computer use (Slice 06).

- **Settings rework and owner limits** (this run). FIXTURE-TESTED in the dev preview at 1280×720, both themes, free and paid scenes (`.oscar/evidence/settings2/`). Core tests, the desktop suite (8 Settings sections open) and the automations UI suite (8/8, pool pause shown on the new Usage page) pass against the fixture. NOT VERIFIED with the owner's real data.
  - Eight sections, each with a live reading: Providers and keys, Models, Waterfalls (new), Usage and limits, Memory and privacy, About you, Style (new, split from About you), Appearance.
  - One kit for every page: a hero showing live state, plain rows, one segmented chooser, switches only for on/off. Pages fill the pane; a section now opens at its top (the scroll used to carry over).
  - Moved: web search and key rotation → Providers; spending ceiling and paid search credits → Usage and limits; waterfalls → their own page. The model picker's "New waterfall" and pencil open that page.
  - **Owner limits (new, in the core):** spend a day, spend a month, requests a day, what automations leave for conversation (0/15/30/50%, was a fixed 15%), background learning tokens a day, and at a limit "use free models" or "stop". Spending is worked out from the usage ledger and listed prices; free keys on providers that can't bill them cost nothing. A turn that could pass the limit skips paid models. 4 new core tests.
  - The rail's usage item is now a ring labelled "Usage", always shown: what's left of the tightest spending limit once a key can spend, else of the free pool.
  - **Decision:** dollar limits stay visible for free-only owners (with "applies once a key has credit"), so they can be set before adding credit.
  - Not seen: a real paid key reaching a limit (the owner's keys are free). The "paid" mock scene stands in.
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
- **Spending is an estimate from listed prices,** not the provider's bill. A model with no listed price counts as unknown: under a dollar limit it is skipped, and the total is marked "at least".
- **A stale Windows `OPENROUTER_API_KEY` user variable** still exists. The owner should remove it.

## Try first

1. Settings: walk the eight sections; open the model picker and use the pencil on "My fallbacks" to land on the Waterfalls page. Set a requests-a-day limit of 1 and send two messages to see the refusal.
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
Local build and check (no release before Slice 07):
```powershell
npm run build; npm run test:release
```
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
