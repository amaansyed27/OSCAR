# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-12-04 (Slices 09 + 10: Companion, personality, Growth) · **Where:** `claude/feat-09-10-4d0b42` (not merged or pushed)

Labels: **VERIFIED-IN-APP** (seen in the running desktop app, the real OSCAR Box, or a real free model), **FIXTURE-TESTED** (real app or core against a local fixture), **NOT VERIFIED**.

## Slices

| # | Slice | Status |
|---|---|---|
| 01–02 | Desktop conversation + LRA; cloud intelligence (Codex era) | Superseded by Slice 03 |
| 03 / 03b | Correction & redesign; recall at scale | Merged to main |
| 04 | Plugins, MCP, connectors, skills, permission modes, Activity, Usage v1 | Merged to main |
| 05 / 05b | Automations + Usage v2; rich replies v2 + personalisation | Merged to main |
| 06 | Connections & Automations, finished as Orbit (Reach + Tricks) | Merged to main |
| 07 | Files & artifacts: homes, the OSCAR Box, files in, the artifact panel, Doc and Deck Wizards, Storage, the Made library | Merged to main |
| 08 | Quiet sidebar, Projects, Work mode, the side panel for every chat, PC-wide file access by mode, custom endpoints, a real browser with Ask OSCAR; the model fixes merged in** | Merged to main |
| 09 + 10 | OSCAR Companion & personality; bring your memories from other assistants; Growth | Built on `claude/feat-09-10-4d0b42`, awaiting review |
| 11a + 11b + 12 | Moons (Workers) and Harnesses; computer use and a Chrome extension; Hardening, including token efficiency (docs/LATER.md) | |
| 13 + 14b | Voice; Meet & calls | |
| 14a | Chief of Staff | |
| 15 + 16 + 17a | Cloud Core on Oracle Always Free; OSCAR Mobile (Android); Android powers | |
| 17b | First release (versioning, installer, updater, setup) | |
| 18 | ZeroBook home server + local models | Last |

## This run: Slices 09 + 10 (`claude/feat-09-10-4d0b42`)

Commits: `c3588a6` (core), `c468148` (UI), then the picks and this report.

**Picked by the planner, not the owner** (the owner handed the picks over on 2026-12-04 before sleeping). Each can be flipped on review; the losing variants were removed but are in `c468148`.
- **Spoke first: line.** A small nudge Orb, "Spoke first · time · why" above the message, hush below. Lost: a note under it, a card.
- **You view: portrait.** A 24-hour dial from the learned rhythm, people as name chips, three columns. Lost: four shelves.
- **Growth: stage.** The hologram fills the page. Lost: a side list of recent memories.
- **Motion: calm** (160/220 ms, no overshoot). It fits "calm and uncluttered"; the Orb keeps its own springs. Lost: springy, crisp, and the feel picker in Settings.

| What | Label |
|---|---|
| **Voice:** one character (dry wit, warmth, care; nudges toward people, never possessive) first in every system prompt; Humour and Bluntness dials (0–4, default 2) in Settings → Companion with a live sample line; they shape the prompt only | FIXTURE-TESTED (core) · seen in browser preview |
| **Initiative engine:** looks every 60 s; at most one unprompted message a day; never while answering or within 10 min of the owner's last message; sources: done work (an automation paused not by the owner), follow-ups (a dated memory from the last 2 days not mentioned since), rhythm (unusually late, or quiet 3+ days); says why; hush a kind for a day, a week or for good; shows at home as a normal message, Orb in "nudge" until seen; no OS notifications. New sources plug in as more `Signal`s | FIXTURE-TESTED (6 integration tests) · seen in browser preview |
| **Orb faces:** 15 states ported from the prototype with spring motion; driven by real state (offline, approvals, limit, error, working, writing, thinking, pleased, nudge, concerned, listening, asleep, idle); still under reduced motion | Seen in browser preview; NOT VERIFIED in the desktop app |
| **Floating Orb:** second Tauri window, transparent, always on top, draggable, Settings → Companion; same face via an event; click brings OSCAR forward | VERIFIED-IN-APP 2026-12-04 on isolated data: opens transparent above the taskbar, real-mouse drag moves it, real-mouse click restores a minimized OSCAR, face and theme arrive on open. Fixed: it crashed the WebView (window built in a sync command; now async) and opened on "idle" until the next face change (now a hello handshake). `test:desktop` covers it |
| **You view** (Memories → You): people, rhythms, worries, follow-ups; each opens with its source message, Correct and Forget | FIXTURE-TESTED (core) · seen in browser preview, both themes |
| **Bring memories** (Memories → Bring memories): Claude export (ZIP of Markdown, Markdown, JSON or the "[date] - fact" text Claude's help article gives); ChatGPT, Gemini and others get a prompt to paste; every fact reviewed (tick, edit) before it's kept; stored source-linked | FIXTURE-TESTED (core) · seen in browser preview; real Claude export file NOT VERIFIED |
| **Accounts** (Orbit → Google → Accounts, where accounts already live; a Settings "Accounts" page was retired in Slice 06 and its test guards that): each account is OSCAR / Mine (one) / Other, with a label you can edit, kept across sign-ins | FIXTURE-TESTED (core, 15/15 with companion); UI NOT VERIFIED with a real Google sign-in |
| **Pattern learning:** your usual day, late nights, busiest weekdays, how often you talk; from your own messages over 60 days (needs 20 messages over 5 days); correct or forget; a corrected one is never overwritten | FIXTURE-TESTED |
| **Growth** (Orbit → Growth): B · Circuit on real data, one trace per memory (seeded by id, so old traces never move), one inner ring per pattern; drag to turn; hover a node to read the memory, click to open it; pulses while OSCAR works; dims asleep/offline; scrubber replays real dates; its own tokens per theme | Seen in browser preview, both themes; hover/click/scrubber checked by script |
| **Motion module** (`app/src/lib/motion.ts`): tokens, a spring, rise/slide/pop/fold, press; messages and pages rise in, switches and buttons press; 0 ms under reduced motion | Seen in browser preview |

| **Floating Orb controls (owner review rounds, 2026-12-04):** a 72 px Orb with a state dot (online, attention, error, offline). On hover, four controls rise onto a faint arc under it, like the sidebar's dock: Open OSCAR, Access, Mic and Quiet, each icon showing its state. The one under the pointer grows, its neighbours less, the far ones step back, and a small pill names it with its state. A click steps a control to its next state (Mic: wake → always → push → off; Access: ask every time → ask for changes → full; Quiet: an hour ↔ off). No menus on the controls. Right-click keeps Open OSCAR, Preferences (Settings → Companion) and Hide Orb. Click the Orb to open OSCAR, drag to move. The Archive companion's motion and handle timing are kept. Window 180×150 | VERIFIED-IN-APP 2026-12-04 on isolated data, light and dark: hover, a control hovered, and a click that steps the mic and keeps the controls open, driven through the WebView's own input (CDP) and screenshotted (`.oscar/evidence/09-10/cdp-*`). Real-mouse screenshots of hover and the hovered label: `orb-*-hover*.png`. A real OS-level click from my script didn't land reliably (WebView2 got stale positions after a cursor teleport), so a real-mouse click is NOT VERIFIED by me. `test:desktop` 10/10 clicks Mic and checks `mic_mode` and the label |
| **Mic mode** (wake word, always listening, push to talk, off): stored setting only; nothing opens a microphone; every place it is chosen says "Voice arrives with Voice. Nothing listens yet." | FIXTURE-TESTED (setting + validation through the desktop suite) |
| **Tray menu:** Open OSCAR, Floating Orb (ticked when up), Mic, Access, Quiet, Auto submenus with ticks and the current value in the title, Automations, Quit; choices go to the main window as the same acts as the Orb; the main window sends the ticks back (`tray_sync`) | FIXTURE-TESTED (`tray.rs` unit test maps every item to its act; `tray_sync` runs in `test:desktop`); clicking the real tray menu NOT VERIFIED |
| **Settings → Companion (owner picked the ring, 2026-12-04):** a big live Orb with its controls as a ring with readings, and one humour × bluntness pad (drag or arrow keys; the sample answer changes as you go, kept on release); speaking first as three chips; "Put it on your desktop" | Seen in browser preview, both themes; Companion section opens in `test:desktop` |
| **Orb motion from the Archive Orb** (owner allowed, 2026-12-04): body travel on the Archive's damped spring (ratio 0.84, ω 19, 45 ms start from rest, residual snapped after 700 ms), facial parts on smoothstep (gaze 95 ms, curves 170 ms, lids 210 ms), gaze limits ±14/±10 acquired in ~95 ms, 160 ms blink, and one eye outline that unfolds from the closed arc into the open eye. Its freshness/trusted-source plumbing and Sentry/access toolbar were left out | Seen in browser preview; NOT VERIFIED by eye in the desktop app |
| **Live-test model chain** (`tests/common` `live_model`, `tests/live-model.cjs`): live tests that don't test one provider run on Gemini `gemini-4-hydrogen`, then `gemini-3.5-flash-lite`, then OpenRouter's three best free models by quality, then Groq `gpt-oss-120b`; each is asked for one line first and a rate limit (or any failure) moves on; only models that cost nothing through these keys; key slot 1; prints the chain and the model used. `OSCAR_LIVE_MODEL` / `OSCAR_MODEL` pin one with no fallback. Used by `live_memory`, `desktop-files-live`, `desktop-made-live`; provider tests (`live_reasoning`, `live_usage`, `desktop-automations-live`) and the owner-data tests (`live_search`, `live_google`) keep their own models | FIXTURE-TESTED: Rust, a real 429 from the fixture provider hands over to the next model and isn't retried (2 tests); node `tests/live-model.test.cjs`, both Gemini limited → OpenRouter's best free, a paid one never tried, a pin gets no fallback. Live run NOT VERIFIED (no live calls spent; the Gemini model ids are the owner's, unchecked) |
| **Orbit header:** in the list view the Reach / Tricks / Growth switch was cut off under the detail column; the header now wraps, so the switch takes its own row when the column is narrow | Seen in browser preview at 1280×720 and 900×640, both themes |

Evidence: `.oscar/evidence/09-10/` (browser preview with the mock bridge, 1280×720, light and dark) and `.oscar/evidence/09-10/orb-*` and `cdp-*` (the real app).

## Earlier run: model picker, thinking levels, relays (merged to main)

| Commit | What | Label |
|---|---|---|
| 9bd70e6 | The picker fits beside the composer (up or down), Back and search always show | VERIFIED-IN-APP (screenshots) |
| 0c345dc | Check again per provider and per model; one check per provider at a time | FIXTURE-TESTED + screenshot |
| 4ef07c1 | Thinking levels never fail a turn; the picker shows the model's own levels; the trace names asked/used | FIXTURE-TESTED |
| e42c8f6 | Gemini thinking levels; a refused level is dropped and the turn asked again | VERIFIED-IN-APP (one free Gemini call) |
| 63f409d | Documented levels for Cloudflare, NVIDIA, Z.ai; OpenRouter's reasoning object; Ollama's show | FIXTURE-TESTED; one free NVIDIA call |
| 7f79eff | Generic layer for any provider: hand Thinking setting, listing fields, protocol guess confirmed by the check | FIXTURE-TESTED + screenshots |
| (next) | Four unofficial relays (Moonmath, Apinex, OrcaRouter, Infron), Relays shelf, in Auto by default (owner: they don't sell data), switch off per provider | FIXTURE-TESTED + screenshots; NOT VERIFIED live |

- **Order of truth for a model's levels:** the owner's Thinking setting → what the listing says → the provider's documented table → the protocol's usual field as a guess (OpenAI-compatible `reasoning_effort` low/medium/high, Anthropic `thinking` off/on, Gemini `thinkingLevel` low/medium/high).
- **A guess is settled by the model check's existing call** (the field rides at low, or on): thought or reasoning tokens → confirmed; a quiet 200 → unconfirmed (kept, "not confirmed yet" in the model's details only); a 400 naming the field → no levels, the check asks again without it. Recorded as the model's `thinking` check.
- **Thinking setting:** in the custom endpoint's fetched rows and "+ Add model by ID" row, and in Settings → Models (click a model's name). Automatic, None, Off·On, Low·Medium·High, Custom (names plus a field or dotted JSON path). It wins over every source and survives refusals.
- **Relays:** built-in listed providers with keys `<NAME>_API_KEY_1/_2`; label "Relay · doesn't sell data" (owner's word, 2026-12-04, no published policy checked); Auto Free/Efficient/Super use them unless "Use in Auto" is switched off. Owner-built waterfalls that name a relay model still use it (that's a hand pick).

## Slice 08 (merged)

**A. Sidebar feedback** (`83fd161`). The dock is untouched.
- **No lens.** The open row is marked by its text alone: full ink, normal weight; other rows ink-2. No fill, pill or bar.
- **No times** in the rail ("01:14", "Yesterday" gone). Readings show only "working…" / "new reply".
- **Projects folds as a whole:** a chevron on the header, remembered across restarts (`oscar.projects`), Enter/Space from the keyboard, hidden rows leave the arrow-key walk, no animation under reduced motion.

**The fixer branch merged** (`a36ee7f`): `claude/models-009cb0` into `feat/slice-08`, locally, owner-approved. Both sides kept. Its fixes are listed below.

**B. Custom endpoints** (`ee7aac7`), under Settings → Providers → **Your own endpoint → Add a custom endpoint**.
- Asks for a name, a base URL, the protocol (**OpenAI Chat Completions**, **Anthropic Messages**, or **Gemini**), an optional key ("Not needed on this computer" for localhost), and models: **Fetch available models** (GET `/models`, embeddings left out) gives a checklist; **+ Add model by ID** adds one; each has an optional context window (2048 minimum).
- Any number of endpoints, each with a generated `custom-…` id; **Edit** and **Delete** (asks first; takes its models, keys and checks with it).
- Keys go through the existing encrypted credential store and loader. Key rows and **Check models** stay.
- Its models join Models, the picker and the router. A server on this computer is priced at 0 ("On this computer · costs nothing"); Auto Free still doesn't pick it on its own.
- The old empty "Custom OpenAI" / "Custom Anthropic" templates are gone (and removed from old data when unused).
- **Safety:** loopback (localhost, 127.x, ::1, http allowed) only for an owner-made `custom-…` endpoint; never for a shipped provider; LAN, link-local/metadata, userinfo and query URLs stay blocked. Remote endpoints keep the public-IP pinning.

**C. The browser, fixed, and Ask OSCAR** (`61f6687`, Google default `f01747f`). Owner-approved.
- **Root cause:** the Browser tab was an `<iframe>`. Most sites send `X-Frame-Options: deny` / `frame-ancestors 'none'`, so they showed a blank error page (`ERR_BLOCKED_BY_RESPONSE`, github.com in the app). Typed words became `https://openai%20docs`, a DNS error. And a cross-origin frame can't be read, so asking about it was impossible.
- **Fix:** a native child webview laid over the panel (`src-tauri/src/browser.rs`, Tauri `unstable` feature). Every site opens. It has back, forward, reload/stop, a loading line, and "This page couldn't be reached" with Try again. Words typed in the bar search **Google** (owner's call). OSCAR's own web-search tool is unchanged. It follows the panel and steps aside for a dialog, menu or Ctrl+K over it; a reloaded window puts it away.
- **Ask OSCAR** (in the bar) reads the open page **now, once**: title, address (from the webview, not the page), main text (article/main, else body), up to 30,000 characters (~7.5k tokens). The page becomes a Markdown file attached to the next message: a globe chip with the page's title, removable before sending. It goes through the attachment path, so the turn counts it as untrusted. Pages never get read in the background.
- **Safety:** the page never gets OSCAR's bridge. It shows only http(s) and never OSCAR's own `*.localhost` origins. Tauri refuses app commands from remote origins, and every browser command and `oscar` itself now refuse any webview but the main one.
- **Two bugs found while testing, fixed:** the open command deadlocked (a sync command makes the child on the main thread); the address bar kept focus, so it stopped following the page.

**E. Dev-only key slots** (`f6b5ca6`). `OSCAR_KEY_SLOT` replaces `OSCAR_KEY_ONE_ONLY`.
- Tests, examples, live runs and the desktop driver set slot 1 themselves; a harness's value wins over `.env.local`.
- The owner's `npm start` (debug) uses key 2, falling back to key 1 when there's no key 2. Providers says so quietly: "Using key 1, no key 2".
- Release builds ignore the variable (`cfg!(debug_assertions)`). FIXTURE-TESTED: slot 1, slot 2, the fallback, release ignores it, "all".

**F. Home orbit row** (this commit, planner picked A). The main chat row has no orb now; it's labelled "Home", with a sun inside a thin ring and one moon per project in its colour (up to 8). An unread project's moon gets a ring. On hover the moons drift 14° (220 ms; still under reduced motion). Screen-reader name: "Home, N projects". VERIFIED-IN-APP in one dark shot `h01` (isolated data); light NOT VERIFIED.

**D. Memory markers, the limit card, turn traces** (`9632f73`). Owner-reported.
- **"[#31 + new memory]" in a reply.** Source: the prompt says to cite as `[#12]`, but change_memory's result (`{"saved": id, "words": …}`) gave nothing to cite, so the model invented a notation. The grounding only matched `[#\d+]`.
  - **Fixed at the source:** the prompt now says a citation is only one id in its own brackets, and never to cite the current message or a just-saved memory or to write memory bookkeeping. The change_memory result says "Saved. Say so in plain words; it needs no citation."
  - **Leftovers are tidied** (`text::tidy_markers`): `[#31 + new memory]` → `[#31]`, `[Memory #3, #40]` → `[#3][#40]`, `[new memory]` / `[memory saved]` dropped. This runs before saving and on old replies when they enter history, so the model never sees its own notation again. The chip renderer shows old saved text as a plain `#31` chip.
- **The 74 s turn** (read-only from the owner's ledger): gpt-oss-120b's Groq TPM is 8,000 (Groq's headers), the turn made 4 requests of 5–7k tokens, and it waited out two 429s (14 s + 55 s). It wasn't a hang, but it was invisible. Tools alone are ~1.1–2.5k tokens per request; that's Slice 12's token work.
- **Picked-model limit card.** A model the owner picked now waits out at most 15 s in total (shown on screen); a longer limit gets one card at once. Auto and waterfalls still wait out short limits as before.
  - The card names the limit (TPM/TPD/RPM/RPD) from Groq's 429 body or headers and when it resets ("…tokens per day (TPD) on qwen3.8-27b is used up. It resets in 7 min.").
  - **Answer with {model}** answers this message with a free model that isn't resting. Your chosen model stays.
  - Retry is enabled when the limit resets. Copy trace is on every error card.
  - No silent switch. Rotation is untouched (`rotate_keys` off, the proxy not touched).
- **Turn traces** (`crate::trace`, table `turn_traces`). Every turn, answered or failed, keeps:
  - each model call: provider, model, the key slot's **label** (e.g. `groq:GROQ_API_KEY_1`, never the key), send/end ms, status, all `x-ratelimit-*` and `retry-after` headers, the provider's token usage (incl. cached/reasoning), and the redacted error body;
  - waits, tools with ms, recalled memory ids;
  - estimated prompt parts: system / tools / memories / history / other evidence / input.
  - Keys, bearer tokens and `org_…` ids are redacted. No message text is stored.
  - Kept 30 days and 20 MB, and dropped with deleted messages. Format `version: 1`.
  - Shown under the reply's eye (**Trace**): the calls, a parts bar, **Copy trace** and **Export** (JSON to Downloads). Nothing leaves the PC.

## Model and provider fixes (from `claude/models-009cb0`)

Live runs used the owner's real `~/.oscar` (backed up first), key 1 only, throttled, free calls only. Evidence: `.oscar/evidence/model-fixes/`.

| Fix | Label |
|---|---|
| 1. Key 1 only in testing (`OSCAR_KEY_ONE_ONLY`, on in debug builds), no fallthrough, a clear error | VERIFIED-IN-APP + FIXTURE-TESTED |
| 2. The check uses the real chat path; the private path recorded apart | VERIFIED-IN-APP (chat) · FIXTURE-TESTED (private) |
| 3. Honest error labels (OpenRouter, Cloudflare; Z.ai codes) | VERIFIED-IN-APP (OpenRouter, Cloudflare) · FIXTURE-TESTED (Z.ai) |
| 4. A refresh drops unlisted models, keeps choices (OpenRouter 473 → 433) | VERIFIED-IN-APP |
| 5. "X of Y checked" counts | VERIFIED-IN-APP |
| 6. Auto Free ranked by real chat outcomes, with its reason | VERIFIED-IN-APP (pick) · FIXTURE-TESTED (resting) |
| 7. Usage → Limits per model | VERIFIED-IN-APP (docs, measured) · FIXTURE-TESTED (headers) |
| 8. Cloudflare account through the loader, never stored | VERIFIED-IN-APP |

## Slice 08 (earlier in the slice)

- **Quiet sidebar:** the Orb and OSCAR, Find (Ctrl+K), New chat; Projects with colour moons that fill when open and chats on a thread; the watch-style dock for Made, Memories, Automations, Orbit; Usage and Settings in the foot.
- **Projects core:** chats sharing the one memory; Made and automations filed by project.
- **The side panel for every chat** (Ctrl+\\): Changes, Files (what the chat touched, received, made), Terminal, Browser, trace card.
- **PC-wide file access by mode:** Full reads/writes anywhere; Ask for changes asks once per outside folder; Ask every time always asks; secrets always ask and never cache.
- **Work mode:** Add folder; work tools; commands in the OSCAR Box, or natively under Full access. `open_page` for "open X in your browser".

## Verified vs not

**VERIFIED-IN-APP** (desktop app, isolated data folder, 1280×720)
- **Sidebar shots** (`tests/desktop-sidebar-shots.cjs`, **10/10**): no times, text-only marking, moons filled only when open, the Projects fold by keyboard, remembered after reload, still under reduced motion. Light and dark, `q01`–`q05`, read.
- **Projects in use** (`tests/desktop-projects.cjs`, **15/15**). `npm run test:desktop` passes.
- Earlier in the slice (unchanged by this run): reach 9/9, work 10/10 on Shelves, tools-ui 17/17, automations-ui 10/10, made-library 4/4.

- **Ask OSCAR, live** (one free reply, `groq::openai/gpt-oss-120b`, key 1, scratch script): a fixture page that refuses framing → Ask OSCAR → "The code word … is Marigold‑58", taken from the page. Shot `b10`.

- **A real trace, live** (one free turn, gpt-oss-120b, key 1, `.oscar/live-trace.cjs`): one call, `groq:GROQ_API_KEY_1`, 200, 939 ms, 1,789 in / 40 out, Groq's TPM 8,000 / 5,826 left, parts (tools 1,137, system 734). Shot `t05`.

**FIXTURE-TESTED**
- **Part D, desktop** (`tests/desktop-trace.cjs`, **5/5**, a mock model on 127.0.0.1):
  - a reply with `[#1 + new memory] [new memory]` shows and saves only a `#1` chip;
  - the eye's trace (1,840 in · 21 out · 1,024 cached, parts);
  - a picked model's Groq-style TPD 429 gives the card in under 10 s ("Back in 7 min"), with no other model called;
  - the failed turn's trace has the 429, `retry-after` 423, and no `org_` id;
  - **Answer with** answers via the free fixture model, and the chosen model stays.
  - Shots `t01`–`t04`, light and dark, read.
- **Part D, core:** the marker tidy (5 cases), redaction, a turn's trace (calls, usage, parts), and a picked model's TPD limit (no wait, the message, the trace).
- **Browser and Ask OSCAR** (`tests/desktop-browser.cjs`, **11/11**). Run against fixture pages and a mock model on 127.0.0.1, in the real window at 1280×720 captured with the native page (`tests/win-window.ps1`). It covers:
  - a framing-refusing page opens;
  - link, back, forward and reload;
  - words search Google;
  - an unreachable page;
  - `tauri.localhost` refused;
  - **no page text in model requests without Ask, or after removing the chip**, and the text present only in the asked message;
  - the page steps aside for Ctrl+K;
  - a reload puts it away.
  - Shots `b01`–`b09`, light and dark, all read.
- `oscar-desktop` unit test for the URL guard, 1/1. `desktop-work.cjs` now reads the native page (**not run**: live Groq turns).
- **Custom endpoints, core** (`crates/oscar-core/tests/it/custom_endpoints.rs`, 2): a mock server on 127.0.0.1. Add with no key, list (embeddings dropped), pick with contexts, check (2 answer), chat setting, refresh keeps picks, rename and drop a model, a key sent as Bearer, delete; LAN/userinfo/query blocked, shipped providers can't take loopback or be deleted.
- **Custom endpoints, desktop** (`tests/desktop-custom-endpoint.cjs`, **7/7**): add, Fetch (3 listed), tick one, add one by ID with 8192, Check models (2 answered), **a chat reply from the mock through the router** ("Hello from the desk GPU."), edit, delete with confirm. Light and dark, `c01`–`c07`, read.
- **Core:** the full `cargo test -p oscar-core` passes, 0 failed (after D).
- Type check: 0 errors. Rerun after D: `test:desktop`, browser 11/11.

**NOT VERIFIED**
- **Groq's real 429 body.** Groq's docs list the headers but show no body, so the "(TPD)" parsing is from the known message shape and fixtures. A real TPD limit wasn't hit live (no point burning the free quota). When the body doesn't name the limit, the headers fall back to TPM/RPD.
- Export trace writes to the real Downloads folder, so it wasn't clicked in tests (Copy was).
- **Big real sites in the panel** (logins, heavy pages, downloads, pop-ups opened as the same page): only fixture pages and the live fixture. The test checks the Google address, not Google's page.
- The browser on a second monitor with a different scale.
- **Gemini protocol** for custom endpoints: no fixture, no live run.
- **A remote custom endpoint, live.** Its models are unpriced, so Check models runs only if its key is marked as a free account; a spending ceiling may block it.
- **A real local server** (LM Studio, Ollama, llama.cpp): only the mock.
- Carried: the owner's real home paths; `find` on a big tree; the rest of `desktop-work` on Quiet (hit the free Groq limit).

## Run after merge (NOT VERIFIED, per "test only what changed")
- **09 + 10 desktop suites ran 2026-12-04 (owner's OSCAR closed, isolated data):** `npm run test:desktop` **10/10** after the floating Orb fix (opens Settings → Companion, the floating Orb, and Orbit → Growth in the real app); `tests/desktop-tools-ui.cjs` **17/17**, after one fix (first run failed "no retired sections": the new Settings → Accounts page; moved into Orbit). Still not run: the full `cargo test -p oscar-core`.
- **09 + 10 in the real app, by hand:** the Orb faces (the floating Orb's face is checked on open, not through every change), an initiative on real data, Accounts with a real Google sign-in, a real Claude memory export.
- 09 + 10 ran: the 6 companion tests, 12 unit tests, and continuity, memory_truth, accounts, actions and projects (82/82). No live provider calls this run.
- This run: ran `thinking_generic`, `relays`, `reasoning_levels`, `custom_endpoints`, `platform`, `model_checks`, `model_fixes`, `memory_truth`, `fallback`, `actions`, `continuity` and the core lib tests (all pass). Not run: the full core suite, `npm run test:desktop`, `desktop-custom-endpoint.cjs`.
- Relays live with the owner's keys: not run (no keys used by the builder).

- Full `cargo test -p oscar-core`; `npm run test:desktop`; `desktop-browser.cjs`; `desktop-trace.cjs`; `desktop-sidebar-shots.cjs` (light Home row); `desktop-projects.cjs`; `desktop-custom-endpoint.cjs`; `desktop-work.cjs`.
- The owner's app on key 2, live: not run (no live calls).

## Decisions (and why)
- **Owner allowed Archive Orb code, 2026-12-04.** Its motion values, eye geometry and floating smoothness were ported into `app/src/lib/orb.ts` and `FloatOrb.svelte`; nothing else from the Archive.
- **The Orb's window and the tray never change settings themselves.** They send one act to the main window (`app.quick`), which owns the state and sends it back, so the Orb, the tray and Settings can't disagree.
- **Quiet is the existing hush, for every kind at once,** with two new spans (an hour, till 7 tomorrow morning).
- **Initiative is rule-based and worded by OSCAR's code, not a model:** free, predictable, and it can always say exactly why. A model-phrased version is in docs/LATER.md.
- **An initiative message counts as chat context,** so the owner's reply to it makes sense to the model.
- **Imported facts get a hidden source message** (chat -1, origin `import:…`) saying where they came from, so they're source-linked like any memory and never show in a chat.
- **Account role and label live in their own columns,** so signing in again never overwrites them.
- **Claude's export format isn't officially documented** (checked live 2026-12-04: the help article only shows copying memory out; a Markdown ZIP export is reported as coming), so the importer accepts every shape seen.
- **Keep `[#12]` chips, tidy the rest:** inline citations are a designed, clickable feature (and tested). Only invented notation goes. Recalled memories stay in "Recalled … ›".
- **15 s, not zero, for a picked model:** the default model is itself a pick, so "never wait" would turn every brief TPM blip into a card.
- **A trace per turn in SQLite, not a log file:** it sits beside the reply it explains, is easy to cap, and goes with Delete history.

- **Text-only active row:** the owner found the lens loud; weight and ink are enough.
- **Loopback is allowed per endpoint, not globally:** the allowance is registered only when an owner-made `custom-…` provider is read. Shipped providers can't be pointed at the PC.
- **Local models cost 0 but aren't "free" for Auto Free:** a local server may be off or slow; picking it is the owner's choice.
- **A native webview, not a better iframe:** no header trick can make sites frame, and only a real webview can be read on request. Text comes back through `eval_with_callback`, so the page never gets IPC.
- **The page rides as an attachment:** the attachment path already gives a removable chip, the untrusted taint, passage search for long pages, and a record in the chat of what was sent.
- **Fetch saves a draft endpoint** so the list goes through the same loader and credential path; Cancel deletes the draft.
- Carried: `rotate_keys` off; the per-key proxy stays the owner's.

## Known issues and risks
- **The first `npm start` on real data may speak first** if a follow-up or rhythm signal is due. That's the feature, but it's the first time it meets real data.
- **Follow-ups rely on memories having a date** (`occurred`); undated plans never trigger one.
- **The You view sorts people by key prefixes and relation words,** so some people land in "On your mind" or nowhere.
- **The hologram is sparse with few memories;** a faint globe edge keeps it readable.
- **The floating Orb's position isn't remembered** between runs (bottom-right each time).
- **The floating Orb's window is 180×150** (room for the arc of controls on hover). Its transparent parts still catch clicks.
- **Access is one click from Full access** (ask for changes → full). The owner asked for click-to-step with no menus; a confirm on Full may be wanted.
- **A guessed thinking field costs nothing extra but can be wrong** until a check runs: a model may show Low/Medium/High it doesn't take. The first chat that sends it learns from a refusal; a server that silently ignores it stays "not confirmed yet".
- **Relays are unofficial resellers** with unknown data handling; they're kept out of Auto by default, but anything picked by hand goes to them.
- **Routing may check cooldowns by the short model id** while they're recorded under the full id (seen while testing resting keys; not changed).
- **Custom-endpoint models are never "free"** (unpriced), so "Answer with" never offers one, and a limit on a custom model offers Switch model instead.
- **Traces are local but detailed:** model names, timings and error bodies (redacted). Delete history removes them on the next turn.
- **The browser keeps its own cookies** in OSCAR's WebView profile; there's no "clear site data" yet. Native page corners are square. The trace card hides on the Browser tab, because the page would cover it.
- **An asked page is saved** in Received (it's what was sent, like any attachment).
- **The Full-access native command gap:** native commands aren't covered by the reach rules.
- **Disk:** `target` once hit 299 GB. Now 17 GB (see the changelog).
- The rate-limit card squeezes with the side panel open; box deletions don't come back; no undo of a change.
- **Cloudflare's 403 is read from its body;** a wording change would weaken the key rest.
- **OpenRouter's 50 free requests a day are shared** by every free model.
- Carried: one flaky MCP test; spending is an estimate; `tests/desktop-mcp.cjs` drives retired pages; `LNK4098` on debug builds.

## Try first

- **Orbit → Google:** mark each account OSCAR, Mine or Other, and name it.
- **Settings → Companion:** move Humour and Bluntness and watch the sample; switch on the floating Orb, drag it, click it.
- **Memories → You:** click a person, a rhythm, then Correct or Forget it.
- **Memories → Bring memories:** pick ChatGPT, copy the prompt, paste its answer, untick one, Keep.
- **Orbit → Growth:** drag the globe, hover a dot, click it; send a message and watch the pulses.
- Leave OSCAR open for a day: at most one "Spoke first" message, with why and Hush.

- **Thinking:** Settings → Providers → + → Your own endpoint → Add, Fetch, give one model Custom levels (e.g. `fast, deep` with `reasoning_effort`), Add endpoint; pick it in a chat and look at the levels under the picker. Then Settings → Models → click a model's name to see where its levels came from.
- **Relays:** paste a relay key into `.env.local` (`APINEX_API_KEY_1=` etc.), restart, check its models, then try "Use in Auto" in its provider page.

0. Ask anything, click the reply's **eye** → **Trace**: the calls, key label, tokens and parts; **Copy trace** to share it.
1. **Ctrl+\\ → Browser**: open a big site, type a few words (Google), then **Ask OSCAR** and ask about the page. Remove the chip once to see it stay out.
2. Click **Projects** to fold the section; restart; it stays folded.
3. Run a local server (e.g. LM Studio on `http://localhost:1234/v1`), then **Settings → Providers → + → Your own endpoint → Add a custom endpoint**, Fetch, tick a model, Add endpoint, **Check models**, and pick it in a chat.
4. Edit it, then Delete it.

## Commands

Run the app (dev):
```powershell
npm start
```
Core tests (all, then one file):
```powershell
cargo test -p oscar-core -j 3
```
```powershell
cargo test -p oscar-core -j 3 --test it model_fixes
```
Build the desktop app once for the desktop scripts:
```powershell
npm run build:dev
```
Type check:
```powershell
npm run ui:check
```
Desktop suites, one at a time (close OSCAR first; after `npm run build:dev`, none of these rebuild):
```powershell
node tests/desktop-trace.cjs
```
```powershell
node tests/desktop-browser.cjs
```
```powershell
node tests/desktop-custom-endpoint.cjs
```
```powershell
node tests/desktop-sidebar-shots.cjs
```
```powershell
node tests/desktop-projects.cjs
```
```powershell
npm run test:desktop
```
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
