# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-12-01 · **Where:** Slice 06 (Connections & Automations), on `feat/slice-06`, not merged or pushed

Labels: **VERIFIED-IN-APP** (seen in the running desktop app), **FIXTURE-TESTED** (real app or core against a local fixture model, or the dev preview with mock data), **NOT VERIFIED**.

## Slices

| # | Slice | Status |
|---|---|---|
| 01–02 | Desktop conversation + LRA; cloud intelligence (Codex era) | Superseded by Slice 03 |
| 03 / 03b | Correction & redesign; recall at scale | Merged to main |
| 04 | Plugins, MCP, connectors, skills, permission modes, Activity, Usage v1 | Merged to main |
| 05 / 05b | Automations + Usage v2; rich replies v2 + personalisation | Merged to main |
| **06** | **Connections & Automations, done right.** Automations done (owner's b8bb884). The connector experience is rebuilt as **Orbit** (Reach + Tricks) before merge | **Orbit next, on `feat/slice-06`; merge after Orbit** |
| 07 | Files & artifacts (one `outputs/` contract, viewers, versions; Drive as a place to save) + Doc Wizard and Deck Wizard | |
| 08 | Work mode | |
| 09 | OSCAR Companion & personality | |
| 10 | Growth: Orbit's third ring, the 3D grows-with-you view | |
| 11a / 11b | Workers; computer use | |
| 12 | Hardening | |
| 13 | Voice | |
| 14a | Chief of Staff: mail, calendar, commitments, briefings; OSCAR's own mail; Telegram as the second door (long polling from the laptop) | |
| 14b | Meet & calls: Meet notes taken locally on the laptop; summaries of the owner's own calls | |
| 15 | Cloud Core on Oracle Always Free (owner's own first; Sairaj's only if he wants it): the always-on brain, Telegram moves here, Meet bot backup | |
| 16 | OSCAR Mobile (Android) | |
| 17a | Android powers: default assistant, always-on mode, SIM assignment, OSCAR answers calls on its SIM | |
| 17b | First release: versioning, installer, updater; the immersive ~15-minute setup (phone, Oracle, Google client, mail, Meet, Telegram) so anyone can run their own OSCAR | |
| 18 | ZeroBook home server + local models | Last |

## Slice 06: what was built

Commits on `feat/slice-06`: `d166b3f` fallback, `49cd992` connections core, `b943f4d` chat + automations core, `a212ec0` UI + tests, and this run's closing commit (Markdown in the automation thread + reports).

**Part 1: audit and full test run (before any change)**
- Core tests, desktop, tools-ui 16/16, automations-ui 8/8 and rich-ui 10/10 all passed on the starting code (`.oscar/evidence/slice06/*-before.txt`).
- The old gap (a chat-created automation whose run never finished: the stream was cut, then a 502) was fixed in `d166b3f`: a dropped stream, an empty reply or a 5xx moves on to the next route, and only the routes that failed that way are retried twice after a short pause.

**Part 2: Connections**
- **One Connection object** (`crates/oscar-core/src/accounts/`): one row per account or server, with identity, scopes, the servers it brings and its state. Chat, Automations and Settings all read it.
- **Google through the owner's own OAuth client** (desktop type, entered once in the app): `drive.file`, `gmail.readonly` and `calendar.readonly`; tools `gmail_search`, `gmail_read`, `calendar_events` and `drive_list`. Loopback sign-in with PKCE. No Google Cloud project was created.
- **MCP servers that sign in** use rmcp's OAuth: discovery, dynamic registration, PKCE and a loopback redirect.
- **Tokens are sealed** with Windows DPAPI and never reach logs, notes or the UI.
- **Inline Connect in chat:** a request that needs an account OSCAR doesn't have shows one Connect card. After connecting (or declining), the same turn answers.
- **`@name`** pins a server's tools past the tool budget; **`@skill`** pins a skill's instructions as untrusted text.
- **skills.sh:** search and install, contained to the skills folder and size-capped.
- **The Tools page is retired.** Settings gains:
  - Accounts: one row per connection, Manage, and "Add your own", which folds the catalog, sign-in servers and the hand editor;
  - Skills and plugins;
  - Activity, per connection and in full;
  - Start at sign-in.

  The permission mode stays the composer chip. Remove and Disconnect ask first.

**Part 3: Automations**
- **"Tell OSCAR" box first;** the manual form sits behind "Make one by hand". OSCAR plays the draft back as a tappable sentence, asks at most one question, and keeps an Advanced fold. Nothing is saved until "Save it".
- **The overview** has a 24 h day ring (runs, due times, missed and skipped, and a hand for now) and compact rows on shelves: "On a schedule" and "When something changes".
- **Each automation's page is a thread** of runs and replies, with a reply box. A reply is a scoped turn: any edit it suggests comes as a card to confirm, and fields it doesn't name, permissions and limits stay as they were. Run output counts as untrusted. As of this run, run output and replies render Markdown there.
- **Missed runs** read "Missed, OSCAR was off".
- **Empty state:** ideas from real memories, with "Works best with Gmail · Connect".
- **Autostart** lives in Settings, and OSCAR asks for it at the first timed automation.

## Verified vs not (Slice 06)

**VERIFIED-IN-APP**
- **A chat-created automation, end to end** (isolated data folder, the owner's keys as free accounts, Groq `gpt-oss-120b`):
  - "Every weekday at 8 in the morning, tell me what's due this week." produced a card with cron `0 8 * * 1-5` and the next three runs listed;
  - Create saved it, "Open in Automations" opened its page, and Run now finished `done` in 5.7 s with 3 requests;
  - the answer showed in the thread.

  Took 3 tries (see Risks). Evidence: `.oscar/evidence/slice06/live/`.

**FIXTURE-TESTED**
- **Core suite:** all green after the slice, 0 failures (`core-tests-after.txt`). It includes the Google and MCP OAuth flows against fakes, the sealed tokens, skills.sh install and containment, DESCRIBE and SUGGEST, and the scoped reply turn.
- **Real desktop app with the fixture model:**
  - desktop: passed;
  - tools-ui: 16/16 (ported to Settings → Accounts);
  - automations-ui: 10/10, including the Tell flow and a reply staying out of the main chat;
  - rich-ui: 10/10.

  Evidence: `.oscar/evidence/slice06/app/` and `*.after.txt`.
- **Dev preview, mock data, 1280×720:**
  - Accounts and its catalog;
  - skills.sh search;
  - Start at sign-in;
  - the Connect card (client form, waiting, connected, declined) in light and dark;
  - Automations in dark;
  - the empty state with suggestions in light;
  - Markdown in the thread.

  Evidence: `.oscar/evidence/slice06/*.jpg`.

**NOT VERIFIED**
- **The real Google sign-in and tools.** This needs the owner's OAuth client. Google refresh tokens in Testing mode last 7 days, so a re-connect will be needed weekly until the app is published.
- **A real remote MCP server that signs in** (only the fake OAuth server was used).
- **The live suites** `desktop-mcp.cjs` and `desktop-tools.cjs`: ported to Settings, not run.
- **A real reply edit on an automation's page with a live model** (fixture only).
- **Suggestions from the owner's real memories** (mock and fixture only).
- **The owner's eye** on the new screens in the real app.

## Decisions (and why)

- **Mockups:** Accounts option A, Automations overview option A, automation page option C, as the owner chose.
- **"Missed, OSCAR was off", not "PC was off":** OSCAR can only know it wasn't running, not why.
- **The Tools page is folded into Settings** (Accounts, Skills and plugins, Activity). Nothing was dropped; every old action has a home. The tools-ui suite proves the same 16 behaviours.
- **Remove and Disconnect ask first:** both lose a sign-in or setup that takes effort to redo.
- **A Connect card raised by a reply on an automation's page shows on that page,** not in the main chat, because that is where the turn lives.
- **The thread renders run output with the chat's own `Reply` renderer** rather than a second Markdown path.
- **No Google Cloud project or account was created;** the owner brings the client.

Carried over: hybrid recall uses potion-base-8M; Workers will reuse the unattended run loop; computer use adopts MCP servers; `rotate_keys` stays off; the per-key proxy is the owner's; generated UI is parked.

## Known issues and risks

- **Some free models write a tool call as text.** On try 1, NVIDIA `mistral-large-4-1t-a52b` wrote the automation as a JSON code block instead of calling `propose_automation`, so no card appeared. Parked in LATER: recognising a leaked call and turning it into a card, which would still need confirmation.
- **Slow free models hit a run's time limit.** On try 2 the card and Create worked, but the run stopped at its 120 s limit on one slow NVIDIA request. Groq answered in 5.7 s. Consider a longer default limit, or a fallback to a faster model, for runs.
- **Google Testing-mode tokens expire after 7 days;** OSCAR shows "Connect again".
- **`LNK4098`** linker warning on the debug build is harmless.
- **An empty `D:\oscar-backups` folder** from an earlier run can be deleted by the owner. This run's backup is in `.oscar/backups/oscar-20261201-0423`.
- Carried over:
  - Groq rotation is waiting on the owner's call;
  - MCP Apps frames receive Tauri's globals;
  - OSCAR Search reads DuckDuckGo and Brave pages;
  - one MCP test is flaky (1 in 3);
  - spending is an estimate;
  - a stale `OPENROUTER_API_KEY` user variable should be removed.

## Try first

1. Settings → Accounts → Google → Connect. Paste your own desktop OAuth client (ID and secret) once, sign in, then ask in chat "what's on my calendar tomorrow?".
2. In chat, ask for something that needs Gmail before connecting, to see the one Connect card, then the answer.
3. Automations: type into Tell OSCAR (e.g. "every weekday at 8, tell me what's due this week"), answer its one question, Save it, then Run now and reply on its page ("make it 7:30").
4. Settings → Skills and plugins: search skills.sh and install one, then use `@its-name` in chat.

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
Desktop suites, one at a time (close OSCAR first, because of the single-instance lock):
```powershell
npm run test:desktop
```
```powershell
npm run test:tools-ui
```
```powershell
npm run test:automations-ui
```
```powershell
npm run test:rich-ui
```
Live chat-created automation (free model, isolated data, throttled):
```powershell
$env:OSCAR_MODEL='groq::openai/gpt-oss-120b'; $env:ONLY='chat'; node tests/desktop-automations-live.cjs
```
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
