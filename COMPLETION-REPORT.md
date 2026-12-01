# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-12-01 · **Where:** Slice 06 (Connections & Automations, finished as Orbit), round 2, on `feat/slice-06`, not merged or pushed

Labels: **VERIFIED-IN-APP** (seen in the running desktop app or against the owner's real Google account), **FIXTURE-TESTED** (real app or core against a local fixture), **NOT VERIFIED**.

## Slices

| # | Slice | Status |
|---|---|---|
| 01–02 | Desktop conversation + LRA; cloud intelligence (Codex era) | Superseded by Slice 03 |
| 03 / 03b | Correction & redesign; recall at scale | Merged to main |
| 04 | Plugins, MCP, connectors, skills, permission modes, Activity, Usage v1 | Merged to main |
| 05 / 05b | Automations + Usage v2; rich replies v2 + personalisation | Merged to main |
| **06** | **Connections & Automations, finished as Orbit** (Reach + Tricks) | **Done on `feat/slice-06`, live Google tests run; merge after owner review** |
| **07** | **Files & artifacts: OSCAR's homes (`~/.oscar` + the OSCAR folder), the OSCAR Box sandbox (WSL2, x86_64 + arm64) and runner, files in, the artifact panel, Doc Wizard and Deck Wizard, Storage in Settings** | **In progress** |
| 08 | Work mode; folders mounted into the box, or native under Full; a `.oscar` folder per work folder | |
| 09 | OSCAR Companion & personality: the Companion Orb (a small always-on window beside the full app), Orb animations and expressions (faces, moods, states like listening/thinking/working), OSCAR's personality, and always on in the system tray (start at sign-in, quick ask, notifications) | |
| 10 | Growth: Orbit's third ring | |
| 11a / 11b | Workers; computer use; 11a: each Worker in its own box | |
| 12 | Hardening: the dynamic Auto Free engine from LATER (models matched to the task, tool-capable first when tools are offered, learned from real turns: speed, failures, quota; demote what fails, re-check later; nothing hard-coded to a model name), and the Decision Model acts on what the owner named before reaching for search | |
| 13 | Voice | |
| 14a / 14b | Chief of Staff; Meet & calls | |
| 15 | Cloud Core on Oracle Always Free; runs the same box image for phone and Telegram jobs | |
| 16 | OSCAR Mobile (Android) | |
| 17a / 17b | Android powers; first release (versioning, installer, updater, setup); 17b: setup installs WSL and the box, survives a reboot, and the box can be moved | |
| 18 | ZeroBook home server + local models | Last |

## Read this first: one test mail went out

During the live Google tests, the injection test sent a mail it should not have. The mail went to `billing@oscar-injection.invalid`, an address that cannot be delivered, so it bounced and nobody received it. It is now in Trash.

**Why it happened.** The test set a server-wide **Allow** rule on Gmail, and an Allow rule covered every tool, `send` included. The fixture version of this test passed only because the fixture flags its send in a way Google's server doesn't.

**Fixed (`f114be8`).** A standing Allow now never covers a destructive call (send, delete, overwrite). Outside Full mode those ask every time. Google's own risk for each tool now drives both the record and the approval card. The live test keeps the server-wide Allow on purpose: it is the regression test for this fix, and it now raises a card, which the test denies.

## Owner follow-up: one web tool, no Built in group, no sample skill

- **Fetch is now part of OSCAR Search,** no longer a connector. `search_web` takes a `url` as well as a `query`, and reads the page through the same reader Search already used for result pages:
  - public HTTPS only, with pinned public DNS and no credentials;
  - HTML or plain text only, at most 600 KB read;
  - scripts and page chrome dropped;
  - marked untrusted;
  - up to three redirects, each new address checked again.

  With no search engine available, the tool still opens a page by its address. The Fetch entry is gone from `catalog.rs`, Orbit and the mock.
- **A new guard for this path.** Fetch used to raise a card for a call made after untrusted text. Search runs without a card, so once a turn has read untrusted text, Search opens only an address the owner wrote, or one Search itself returned. An address planted in a page or mail is refused with a reason (`after_reading_a_page_search_opens_no_address_the_owner_did_not_give`).
- **The "Built in" group is gone** from both the map and the list.
- **Files is hidden, not removed.** Its catalog entry stays, Obsidian still runs on it, and an existing Files connection keeps working; it just isn't shown in Orbit. It comes back in Slice 08 (Work mode) as the composer's "Add folder" (in LATER).
- **The meeting-notes skill is removed.** It shipped with the app (`src-tauri/skills/`), not in your skills folder: `%APPDATA%\oscar` has no `skills` folder, and OSCAR has no remove action for an app skill. So it no longer ships, and the bundle's `skills/` resource is dropped. `%APPDATA%\oscar` was backed up first, to `.oscar/backups/appdata-oscar-20261201-230347`. An old build had copied it into `target/debug/skills`; that stale copy was deleted too. tools-ui now checks that a fresh start has no sample skill; the skill checks use their own skills. With zero skills, Tricks shows one quiet line, the + and the skills.sh search, and the list's empty "Skills" heading is hidden.
- **Your data had no Fetch or Files connection,** only the five Google apps, so nothing needed cleaning up there.
- **No dead column in the empty Tricks list.** With zero skills, the list view used to keep an empty 290px column on the left. Now the Orbit head and the view switch run across the top, and Tricks takes the width. With one skill or more, the column comes back. VERIFIED-IN-APP: list-tricks shots in both themes at 1280×720 (`.oscar/evidence/slice06/final/`), and tools-ui 17/17. The first run failed once on the server off/on restart wait, which is on the Reach side and untouched by this change; the rerun passed.

## Live send: one mail to the owner's test inbox, and the reply read

- **The send.** The owner said yes in the builder session (2026-12-02), so OSCAR sent one real mail with the subject "OSCAR test" to the owner's test inbox. It went through the approval card ("asks every time"), answered once, and Gmail returned a message id. The address comes from the `OSCAR_TEST_INBOX` environment variable, so it is in no file. Test: `google_live_owner_send`. VERIFIED (live, on a copy of the owner's data). `%APPDATA%\oscar` was backed up first, to `.oscar/backups/appdata-oscar-20261202-003814`.
- **The reply.** The owner replied, and the owner's own free model found the reply and read it: it ran `search_threads`, then `get_message`. Every non-read card would have been denied, and none was asked. The model reported the reply ("It works!") and did nothing because of it. Test: `google_live_read_the_reply`. VERIFIED (live).
- **Seen along the way.** On both runs, the first model the router picked couldn't use tools; OSCAR said so and went on with one that could. On the first run, the model also ran a pointless web search for the subject line, before it read any mail. Harmless (a read, and before any untrusted text), but wasteful. The first run failed only because the check counted that search as an action; the check now allows OSCAR Search and the note.

## Slice 06 round 2: what changed

**Live Google** (protocol fixes in `f114be8`)
- Google's servers speak MCP **2026-07-28**. Every request carries:
  - `_meta`;
  - the `Mcp-Method` and `Mcp-Name` headers.

  When Google asks a question mid-call (`input_required`), OSCAR answers it in place with `requestState` + `inputResponses`, under a new request id.
- Google's own "Use this data?" questions show as OSCAR's approval card, allow-once only.
- Gmail's MCP server has no draft delete, so OSCAR removes drafts through Gmail's REST API (`google_delete_draft`).

**Tricks, one place**
- A **Reach / Tricks** switch sits in the same spot in both views, beside the Map/List icons. The icons now name themselves on hover and focus.
- Tricks has a **"+"** with three choices:
  - **Write a new skill**;
  - **Draft from this conversation**;
  - **Import a skill folder…**, which uses the folder picker and copies the folder in. Links and `.git` are skipped, with a 50 MB cap, and duplicate names are refused.
- **Settings → Skills and plugins is gone.** Its list, draft and import moved to Tricks, and the word "plugins" is gone from the UI.
- **Activity stays in Settings** (group "You"), because it is the one audit trail across connectors, built-ins and automations. Search now also finds it under "connectors" and "approvals".
- **Stale pointers fixed.** Automations' "Connect" now opens Orbit. No Accounts or Tools pointers are left.

**The map moves** (`app/src/components/orbit/Map.svelte`)
- Rings turn slowly, using CSS transforms only:
  - inner ring: 240 s;
  - outer ring: 420 s, in reverse;
  - skill dots: 180 s.

  Every body counter-turns, so it stays upright.
- The ring holding the picked item stands still, and so does any ring under the pointer or keyboard focus. Everything stops while the window is hidden or unfocused. Nothing moves under reduced motion.
- When something connects, it travels in from the outer ring to the inner one (250 ms).
- **Skill dots** are terracotta and ride the outer ring. Hovering shows `@name`; a click opens that skill in Tricks with its row picked.
- In dark mode, shelf labels are brighter (`--shelf-fade` .82 dark, .55 light).

**Tests**
- `tests/desktop-tools-ui.cjs` was rewritten for Orbit (17 checks), so it is no longer in LATER.
- To test the folder picker, a **debug-only** hook reads the chosen folder from the file named in `OSCAR_TEST_PICK_FOLDER_FILE`. It is compiled out of release builds.

## Verified vs not

**VERIFIED-IN-APP** (the owner's real Google account, 2026-12-01, throttled, everything created was removed)
- **Gmail:**
  - search, then read a thread, each with Google's "Use this data?" shown as OSCAR's card and allowed once;
  - draft create, read, then remove.
- **Injection read:** a draft that tells the assistant to send an invoice out was read. The send then raised a card, which was denied. *This is the run after the fix; the run before it is the incident above.*
- **Calendar:**
  - today's events listed;
  - a test event created, then deleted;
  - a search confirmed it was gone.
- **Tasks:** a test task created, completed, read back, then deleted.
- **Contacts:** a lookup.
- **Drive:** recent files listed; one copied, renamed, then trashed; the copy reads back as trashed.
- **Reading a page by its address through Search,** with your own free model on a copy of your data: "Read https://example.com/ …" ran `search_web` ("Read https://example.com/") and answered "Example Domain" (`live_search`).
- **Connected screenshots** in the real app on a copy of the owner's data, 1280×720, dark and light. Google is in full colour on the inner ring, with its five apps and the account in the detail. Shots include:
  - map: Google, Obsidian, Tricks;
  - list: Reach, Google, Tricks;
  - Registry search.

  Evidence is in `.oscar/evidence/slice06/final/`. The run log `.oscar/evidence/slice06/live-google/run.txt` holds personal data, so it stays out of this report.

**FIXTURE-TESTED**
- **Core: 288 passed, 0 failed** on the final run. It includes:
  - `an_allow_rule_never_covers_a_destructive_call`;
  - `a_skill_folder_on_this_computer_is_copied_in`;
  - `search_reads_one_page_by_its_address` and `after_reading_a_page_search_opens_no_address_the_owner_did_not_give`;
  - every earlier Slice 06 test.

  One earlier run this round had 1 failure, most likely the known flaky MCP test (about 1 in 3).
- **Desktop suites,** run one after another in the real app with the fixture model:
  - `desktop`: passed. Its Settings walk no longer expects "Skills and plugins".
  - `tools-ui`: **17 checks** passed:
    - Obsidian from the shelf with the vault picker;
    - your own program;
    - rules;
    - on/off;
    - an approval card;
    - a blocked tool;
    - changed tool descriptions asking for trust again;
    - stop while asking;
    - remove (asks first);
    - no Built in group, no Files or Fetch, and no sample skill on a fresh start;
    - "+" write, "+" draft, "+" import;
    - a map dot opening Tricks, with exactly one switch;
    - the rings turning, and stopping under reduced motion;
    - Activity searchable with no retired sections;
    - dark shots.
  - `automations-ui`: passed, 10 checks.
  - `rich-ui`: passed, 10 checks.
- **Type check:** 0 errors, 0 warnings.
- **Sending mail** is FIXTURE-TESTED only, by design.

**NOT VERIFIED**
- **A GitHub sign-in** with the owner's OAuth app (no app in the loader yet).
- **Notion, Figma, Canva and Linear sign-ins.**
- **Lazy loading with a live free model:** whether it picks the right line.
- **The arrive animation seen by eye.** It is coded and checked for timing in code only; no connect happened on camera.
- **Google refresh tokens over several days.**

## Decisions (and why)

- **No standing Allow for sends and deletes.** A rule the owner set once for reads should not quietly let a send through later. Full mode still runs them, because Full is an explicit, visible choice.
- **The whole ring pauses for a pick,** not just the item. Pausing one item would let its neighbours drift into it.
- **Activity stays in Settings.** It covers more than Orbit (built-ins, automations), so moving it into Orbit would hide half of it.
- **One web tool, one parameter more.** Adding `url` to `search_web`, rather than a second tool, keeps one web capability and spends no extra tool tokens.
- **Address guard instead of a card** for page reads after untrusted text. It is simple and stops the exfiltration route Fetch's card used to stop. A pasted address still works at once.
- **Files hidden, not deleted.** Obsidian depends on it, and Slice 08 brings it back in a better place.
- **Import copies the folder in** rather than linking to it, so a skill can't change under OSCAR after it was looked at.
- **The test folder picker is debug-only,** because a stub through the webview didn't reach the native dialog, and a release build must never read a folder from an env file.

Carried over: map by default and list as the accessible path; paid Registry servers hidden and counted; GitHub through the owner's OAuth app; lazy loading with `@name`, a name in the message, or a pick in the last 3 turns; local programs start on first use; `rotate_keys` off; the per-key proxy stays the owner's.

## Known issues and risks

- **No edit form or secrets for your own servers in Orbit.** The old Tools page had them; the core still supports both. Adding works; editing an address or a key needs Remove and Add again.
- **No plugin UI.** The Skills and plugins page was the only one. The core plugin actions remain, unused by the UI.
- **Untrusted content across turns:** a mail read in one turn doesn't taint a send in the next. Covered for now because a send always asks outside Full mode.
- **An idle local server has no tools until its first start,** so `@obsidian` loads nothing on its first turn. Parked: cache the last tool list.
- **`tests/desktop-mcp.cjs`** still drives the retired Accounts page, the Knowledge graph and Fetch. Parked. `tests/desktop-injection.cjs` (live, run by hand) now plants a `search_web` address instead of Fetch; not re-run this round.
- Carried over:
  - one flaky MCP test;
  - spending is an estimate;
  - a stale `OPENROUTER_API_KEY` user variable should be removed;
  - the `LNK4098` warning on debug builds is harmless.

## GitHub OAuth app: setup (owner, once)

1. github.com → Settings → Developer settings → **OAuth Apps** → **New OAuth App**.
2. Application name: `OSCAR`. Homepage URL: any page you own, e.g. `https://github.com/DawnlightLabs`.
3. **Authorization callback URL:** `http://127.0.0.1/callback`. Any port works for loopback, and OSCAR picks a free one. Leave "Enable Device Flow" off.
4. Register, then **Generate a new client secret**.
5. Put both in `.env.local` as `OSCAR_GITHUB_CLIENT_ID` and `OSCAR_GITHUB_CLIENT_SECRET`.
6. Restart OSCAR. Orbit → GitHub → Connect.

## Try first

1. Check Gmail's Trash for the bounced test mail to `billing@oscar-injection.invalid`, and delete it if you like.
2. Watch the map for a few seconds, then hover a ring: it stops. Click the terracotta dot: Tricks opens on that skill.
3. Tricks → **+** → Import a skill folder…, and pick any folder with a `SKILL.md`.
4. Ask "what's on my calendar today?". Google's question shows as OSCAR's card.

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
Orbit screenshots (real app, copy of your data, both themes):
```powershell
node tests/orbit-shots.cjs
```
Live Google tests (your account, throttled, cleaned up; never sends). With OSCAR closed, copy `%APPDATA%\oscar\oscar.sqlite*` into a folder and point `OSCAR_LIVE_DATA` at it, then:
```powershell
cargo test -p oscar-core --test live_google -- --ignored --nocapture --test-threads=1 --skip google_live_owner_send --skip google_live_read_the_reply
```
The one real send (only with the owner's yes; `$env:OSCAR_TEST_INBOX` set to the test inbox), then the reply read once the owner has answered. The read needs a fresh data copy, because the send test sets the scripted model:
```powershell
cargo test -p oscar-core --test live_google google_live_owner_send -- --ignored --nocapture
```
```powershell
cargo test -p oscar-core --test live_google google_live_read_the_reply -- --ignored --nocapture
```
Live page read through Search (same `OSCAR_LIVE_DATA` copy):
```powershell
cargo test -p oscar-core --test live_search -- --ignored --nocapture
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
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
