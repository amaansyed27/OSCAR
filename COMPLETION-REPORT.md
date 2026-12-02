# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-12-02 (after Work mode) · **Where:** Slice 08 (Sidebar, Projects, Work mode), on `feat/slice-08`, not merged or pushed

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
| **08** | **Sidebar B (Orb home), Projects, Work mode (a folder per project, box or native), the side canvas (trace, Files, Changes, Terminal, Browser)** | **Done on `feat/slice-08`; merge after owner review** |
| 09 | OSCAR Companion & personality | |
| 10 | Growth: Orbit's third ring | |
| 11a / 11b | Moons (Workers) and Harnesses; computer use and a Chrome extension | |
| 12 | Hardening: the dynamic Auto Free engine; the Decision Model acts on what the owner named | |
| 13 | Voice | |
| 14a / 14b | Chief of Staff; Meet & calls | |
| 15 | Cloud Core on Oracle Always Free | |
| 16 | OSCAR Mobile (Android) | |
| 17a / 17b | Android powers; first release (versioning, installer, updater, setup) | |
| 18 | ZeroBook home server + local models | Last |

## Slice 08: what's in it

**Sidebar options, then B** (`7deffc0`, `1b8f726`, `d22358c`, `6e51832`)
- Three directions on real data (A Shelves, B Orb home, C Four doors), switchable in the app with Ctrl+Alt+1/2/3 for the pick. The owner picked **B, with names**; A and C were removed cleanly.
- **B:** the Orb is home. Projects are moons spread evenly on a ring round it, plus a + moon; the open project keeps its place. Below it, a named list (5 rows, then All projects), Ctrl+K quick switch, arrow keys. A reply landing in another project shows "working…", then "new", and its moon pulses (still under reduced motion).
- The chat crumb holds the chat and project actions (archive among them). Home talk moves into a project from a message.
- The rail fits a 720 px window; it folds to the Orb and icons, with names on hover; below 560 px it folds on its own.

**Projects core** (`f284423`)
- A project is a group of chats sharing the one memory. Clear and Reset are per chat; unread per chat.
- Made is filed by project; automations remember their project; `revise_artifact` defaults to the open or newest thing in this chat.

**Work mode** (this run, uncommitted until the checkpoint below)
- **Add folder** under the composer's +. At home it starts a project named after the folder; in a project it sets the project's folder; in a loose chat, the chat's. "Change work folder" when one is set.
- **The work tools** (`list_files`, `read_file`, `write_file`, `run_command`) are offered only when the chat has a folder, with a bigger step budget (12 steps, 24 calls).
  - Every path is confined to the folder (relative only, no `..`, canonical prefix check). A bad path fails before any approval card.
  - `write_file` is gated as a write; its approval card shows the diff.
  - `run_command` runs in the **OSCAR Box** on a copy (`.git`, `node_modules`, `target`, venvs left out); changed files come back. Under **Full access** it runs in the folder itself (`cmd /D /S /C`, 120 s limit, before/after snapshots to see what changed).
  - Each change and run is recorded with who did it (OSCAR or you) and its diff.
- **`.oscar/` in the folder:** `rules.md` goes to the model as evidence (not instructions, up to 4000 chars); `.oscar/skills/` shows up as skills with source "folder".
- **The untrusted-content guard holds:** a folder with `.oscar` rules or skills starts the turn tainted, and `read_file`/`run_command` taint it, so writes after that carry the "untrusted content could be steering this call" warning.
- **The side canvas** (beside the conversation; hidden below 900 px):
  - **Changes** (the count as its reading): newest first, the newest opens itself, +/− counts, who and when, a coloured unified diff.
  - **Files:** crumbs, folders first, open a text file in place.
  - **Terminal** (its reading says `box` or `here`): every run, yours or OSCAR's, and a prompt to run your own.
  - **Browser:** an address bar and the page in a frame. Look only: OSCAR can't drive it.
  - **The trace card:** live steps while OSCAR works, then the last steps; fades after 4 s idle, can be pinned or hidden (the eye in the header cycles auto → pinned → hidden). It lifts above the Terminal's prompt.
  - No side chat.
- **A narrow conversation compacts itself:** the header and composer drop their words (icons stay) by the conversation's own width, so opening the panel at 1280 px no longer wraps or clips.

## Verified vs not

**VERIFIED-IN-APP**
- **Work mode, end to end** (`tests/desktop-work.cjs`, 9/9, real OSCAR Box, real free model `groq::openai/gpt-oss-120b`, one live turn per run, isolated data folder):
  1. Add folder at home made the project `tip-calculator` with one moon, and opened the panel.
  2. Files listed `.oscar`, `src`, `README.md` and opened `src/app.js`.
  3. The Terminal ran `ls src && printf … > NOTES.md` **in the real box**; `NOTES.md` came back into the folder and showed in Changes.
  4. **A live turn:** asked to add `tip()` to `src/app.js`, the model listed, read, then called `write_file`; OSCAR showed the approval card with the diff (and the untrusted-content warning, because the folder has rules); after Allow once, the file had `tip` and `split`, and Changes showed the diff. Reply: "Added the tip function and exported it alongside split as requested."
  5. The trace faded when idle, stayed when pinned, went when hidden.
  6. The Browser showed a page from a local server.
  7. Under Full access the Terminal ran natively and `here.txt` appeared in the folder, marked `here`.
  8. Dark theme at 1280×720; 9. closing the panel leaves the folder chip that brings it back.

  I read the screenshots in both themes and fixed what was off (the cramped header and composer, the trace covering the Terminal prompt, "Usage100% left" in the rail). Screenshots: `.oscar/evidence/slice08/17-…` to `26-…`.
- **Sidebar B** (`tests/desktop-projects.cjs`, 12/12, rerun after Work mode): first run, naming a project, a reply in another project while home (working…, new, pulse), moving home talk, past 8 projects, arrow keys, Ctrl+K, archive and back, dark, folded and hover, narrow window, reduced motion. Screenshots `01-…` to `16-…`.

**FIXTURE-TESTED**
- **Work core** (`crates/oscar-core/tests/work.rs`, 4, fake runner): adding a folder at home makes a project and offers the tools, with rules in the evidence; writes and commands ask first and come back as diffs, and an escape path fails without a card; a denied write changes nothing; Full access runs in the folder without asking, and the owner's own command is recorded as theirs. Unit tests for path confinement and native change detection.
- **Core: 320 passed, 0 failed** (29 ignored live tests).
- **Desktop suites, rerun after Work mode, all passing:** `desktop`, `tools-ui` (17), `automations-ui` (10). Output: `.oscar/evidence/slice08/regression-after-work.log`.
- **Type check:** 0 errors, 0 warnings.

**NOT VERIFIED**
- **Folder skills used live** (`.oscar/skills/…` in a real turn): only the listing path is covered.
- **A long or noisy command** in the box (heavy output, near the 120 s limit) from the UI.
- **The Browser on outside sites:** many refuse to be framed (`X-Frame-Options`); it is meant for local dev servers.
- **A real repo folder** (large tree, `.git`): the copy leaves heavy folders out, but speed on a big project is untried.

## Decisions (and why)

- **The folder belongs to the project** (a loose chat can have its own). Adding one at home starts a project, because work in a folder is project-shaped.
- **Box by default, native only under Full access.** The box works on a copy and only plain changed files come back, so a command can't touch anything outside the folder. Full access is already the owner's "trust it" switch.
- **Gate scopes:** writes are `oscar.write_file`, commands `oscar.run_command`, both in group `oscar.work`, at write risk, through the same gate as every tool; Full access skips the card, as elsewhere (FIXTURE-TESTED; only Allow once was clicked live).
- **Rules and skills from the folder are untrusted:** someone else's repo could carry them, so they start the turn tainted and go to the model as evidence.
- **CSP `frame-src` widened** to `http://localhost:* http://127.0.0.1:* https:` for the Browser tab. This is a security-relevant change: framed pages run sandboxed (`allow-scripts allow-same-origin allow-forms`), with no bridge to OSCAR.
- **Diffs use `similar`** (Apache-2.0), not hand-rolled.
- **Compacting by container width, not window width,** because the panel takes the room, not the window.
- **Sidebar B with names** is the owner's pick.

Carried over: `rotate_keys` off; the per-key proxy stays the owner's; Search's untrusted-text guard; a standing Allow never covers a send or delete.

## Known issues and risks
- **Deletions in the box don't come back** (only new and changed files). Parked in LATER.
- **Binary changes show no diff**, only that they changed.
- **No undo of a change** yet; Changes is a record.
- **The Terminal is one command at a time**, not an interactive shell.
- Home's composer waits while a project reply streams; folder skills show only while their chat is open; Creations keeps the old project name after a rename; folded dots cap at 8. All in LATER.
- Carried over: one flaky MCP test; spending is an estimate; a stale `OPENROUTER_API_KEY` user variable; `tests/desktop-mcp.cjs` drives retired pages; the `LNK4098` warning on debug builds.

## Try first

1. In the composer, **+ → Add folder** and pick a small project. A project appears with the folder's name and the panel opens.
2. Ask OSCAR to change a file. Read the diff on the approval card, Allow once, then look at **Changes**.
3. **Terminal:** run `ls` (it says `box`). Switch to Full access and run it again (it says `here`).
4. Start your dev server and open it in **Browser**.
5. Put a `.oscar/rules.md` in the folder ("two-space indent") and ask again.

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
Desktop suites, one at a time (close OSCAR first; build with `npm run ui:build` then `cargo build -p oscar-desktop`):
```powershell
node tests/desktop-work.cjs
```
```powershell
node tests/desktop-projects.cjs
```
```powershell
npm run test:desktop
```
```powershell
npm run test:tools-ui
```
```powershell
npm run test:automations-ui
```
Live box checks (needs the box built with `box/build.ps1`):
```powershell
cargo test -p oscar-core --test live_box -- --ignored --nocapture --test-threads=1 --skip the_box_moves_and_comes_back
```
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
