# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-12-02 · **Where:** Slice 07 (Files & artifacts), on `feat/slice-07`, not merged or pushed

Labels: **VERIFIED-IN-APP** (seen in the running desktop app, the real OSCAR Box, or the owner's real data and accounts), **FIXTURE-TESTED** (real app or core against a local fixture), **NOT VERIFIED**.

## Slices

| # | Slice | Status |
|---|---|---|
| 01–02 | Desktop conversation + LRA; cloud intelligence (Codex era) | Superseded by Slice 03 |
| 03 / 03b | Correction & redesign; recall at scale | Merged to main |
| 04 | Plugins, MCP, connectors, skills, permission modes, Activity, Usage v1 | Merged to main |
| 05 / 05b | Automations + Usage v2; rich replies v2 + personalisation | Merged to main |
| 06 | Connections & Automations, finished as Orbit (Reach + Tricks) | Merged to main |
| **07** | **Files & artifacts: OSCAR's homes (`~/.oscar` + the OSCAR folder), the OSCAR Box sandbox (WSL2) and runner, files in, the artifact panel, Doc Wizard and Deck Wizard, Storage in Settings** | **Done on `feat/slice-07`; merge after owner review** |
| 08 | Work mode; folders mounted into the box, or native under Full; a `.oscar` folder per work folder | |
| 09 | OSCAR Companion & personality | |
| 10 | Growth: Orbit's third ring | |
| 11a / 11b | Workers; computer use; 11a: each Worker in its own box | |
| 12 | Hardening: the dynamic Auto Free engine; the Decision Model acts on what the owner named | |
| 13 | Voice | |
| 14a / 14b | Chief of Staff; Meet & calls | |
| 15 | Cloud Core on Oracle Always Free; runs the same box image | |
| 16 | OSCAR Mobile (Android) | |
| 17a / 17b | Android powers; first release (versioning, installer, updater, setup); 17b: setup installs WSL and the box | |
| 18 | ZeroBook home server + local models | Last |

## Slice 07: what's in it

**Homes** (`3f03853`, `1a510d5`, `0798262`)
- OSCAR's insides moved from `%APPDATA%\oscar` to `~/.oscar`, once, after a full backup (`.oscar/backups/appdata-oscar-20261202-020701`). The old folder is left in place.
- The OSCAR folder (`~/OSCAR`) holds what is the owner's: `Creations/` (what OSCAR made) and `Received/` (files given to OSCAR).
- Tests that set `OSCAR_DATA_DIR` get their own OSCAR folder inside it, so they never touch the real homes.

**OSCAR Box and the runner** (`5c9e9e5`, `20ec650`)
- The box is a sealed WSL2 Debian named `oscar-box`, built by `box/build.ps1` from a pinned Dockerfile. Docker is needed only to build the image; people using OSCAR never need it.
- `wsl.conf` turns off automount and interop, and keeps the Windows PATH out. Code runs as an unprivileged user, with no network unless the tool asks for it (`unshare --net` + `setpriv`).
- Files go in and out as a tar stream over `wsl.exe`, so there is no shared folder. Only plain files come back.
- Limits per run: 120 s and 2 GB for `run_code` by default; 300 s and 3 GB for a wizard run. A timeout is read from the group kill.
- `run_code`, `make_deck`, `make_document` and `revise_artifact` are the tools. No approval is needed inside the box; code may not use the network after the turn has read untrusted text (Search's guard).

**Artifacts, Doc Wizard and Deck Wizard** (`5c9e9e5`, `64b37d5`)
- Everything made is kept as numbered, read-only versions in the insides, and copied to `Creations/`.
- The engines are `box/wizards/deck.py` (python-pptx, then a PDF through LibreOffice) and `doc.py` (Typst for PDF, plus DOCX and Markdown). `check.py` renders every page and checks for overflow, overlap and empty pages.
- A change revises one part (for example "slide 2") and makes a new version.
- Doc Wizard and Deck Wizard are Tricks (`src-tauri/skills/`), written for OSCAR. No Anthropic skill was copied.

**The artifact panel, option A** (`823be67`)
- **A card under the reply:** cover thumbnail, title, "Deck · 5 slides", and vN.
- **The sheet beside the conversation:**
  - the page at the sheet's full width;
  - a filmstrip of every page (a deck's slides as a contact sheet), with arrow keys and Escape;
  - **"Change slide N…"** puts `In "title", change slide N: ` into the composer, on the newest version only;
  - the version trail (older versions are shown read-only);
  - Open, Show in folder, and Save as…, with a PPTX/PDF (or PDF/DOCX) pick.
- Opening the sheet closes the canvas, and the other way round.

**Storage in Settings, option A** (`ad7bca5`)
- A big total, then each drive drawn to scale. OSCAR's part keeps at least 84 px so it can be read; a bracket ties its three places below it: OSCAR's own files, OSCAR Box, and OSCAR folder. The nav reads the total live.
- **Box:** Move… and Reset. **OSCAR folder:** Move… and Open.
- **A move asks first,** showing the size, the destination, and the free space on that drive. Move is disabled if there isn't room (256 MB is kept spare).
- **Progress:** a bar fed by `moving` events.
- **Never half-moved:**
  - The OSCAR folder is renamed on the same drive. Across drives, it is copied, every file is checked (path and size), and only then is the old copy removed. On a failure, the new copy is cleared and the old one stays.
  - The box: `wsl --manage --move`, then the box must answer. The clean snapshot is copied, checked, then removed.
- **Found live and fixed:** WSL releases a stopped box's disk only when its VM idles out, about a minute later, not on `--terminate`. A box move now waits up to 2 minutes for that. If another WSL distro or Docker keeps the VM up, it stops with a plain message, and nothing has moved. OSCAR never stops the owner's other distros.

**Files in** (`00de4e6`)
- A file given to OSCAR is saved in `Received/` byte for byte, then parsed in a separate, limited process.

## Verified vs not

**VERIFIED-IN-APP**
- **The migration** (a copy of the owner's data, after the move to `~/.oscar`): the data opens (17 history rows, 2 automations, 0 memories, the same as before). Gmail answered a real `search_threads` through OSCAR's turn and approval card. Evidence: `.oscar/evidence/slice07/read-after-move.txt`.
- **The real OSCAR Box:**
  - A deck (7 pages) and a document were made and checked, with no problems found. The deck was revised to v2.
  - Python and Node run.
  - The network is off unless asked, and works when asked.

  Evidence: `.oscar/evidence/slice07/live-box-run1.txt` and `live/`.
- **The box moved and came back:** C: → D: → C:, about 66 s each way, mostly spent waiting for WSL to release the disk. The box answered after each move. The version and the snapshot (543 MB) were unchanged. Evidence: `.oscar/evidence/slice07/box-move.txt`.
- **Artifact panel** (`tests/desktop-made.cjs`, 7/7, the real box with the fixture model):
  - a card;
  - the sheet at full width with 5 thumbnails;
  - a filmstrip click, the arrow keys, and Change slide N into the composer;
  - Save as wrote the PDF;
  - v2 with the trail, and v1 read-only;
  - a portrait doc page;
  - the dark theme.

  I read the screenshots at 1280×720 in both themes: `.oscar/evidence/slice07/made/`.
- **Storage** (`tests/desktop-storage.cjs`, 4/4, on an isolated data folder):
  - the drive bars and the readable OSCAR part;
  - Reset asks first and does nothing on Cancel;
  - **a real move of the OSCAR folder from D: to C:**: the confirm showed the free space on C:, the files arrived intact, the old folder was gone, and the core reports the new path;
  - the dark theme.

  Screenshots: `.oscar/evidence/slice07/storage/`. The box's Move and Reset are never clicked in UI tests, because the box is the real one.
- **Files in, live:** `project.pdf` landed in `Received/` byte for byte. The owner's free `gpt-oss-120b` answered "Juniper launch is 18 December." with a citation to the file. Three free requests in all; the first two failed only on my test's matching (bold markdown, then a narrow no-break space). Evidence: `.oscar/evidence/slice07/files-in.txt`.

**FIXTURE-TESTED**
- **Core: 302 passed, 0 failed.** It includes the making tests (fake runner), `code_may_not_reach_the_network_after_reading_a_page`, and both storage move tests (`a_copied_move_checks_every_file_before_the_old_one_goes`).
- **Desktop suites,** one after another, all passing:
  - `desktop`;
  - `tools-ui` (17);
  - `automations-ui` (10);
  - `rich-ui` (10);
  - `made` (7);
  - `storage` (4).

  tools-ui failed once on its fresh-start check, which expected "No skills yet". The app now ships Doc Wizard and Deck Wizard, so the check now expects exactly those two and no sample skill. It passed after that.
- **Type check:** 0 errors, 0 warnings.

**NOT VERIFIED**
- **The arm64 box.** It builds from the same script (`-Arch arm64`), but it was never built or run.
- **Moving the box from the UI.** Only the core round-trip was run live; the UI path to it is the same action, with the progress bar seen only on a folder move.
- **Reset of the real box from the UI** (only the confirm and Cancel were checked).
- **Open and Show in folder** are not clicked in tests, because they start Windows apps on the owner's desktop.
- **A live free model calling `make_deck` / `make_document` on its own.** The tests script the tool calls.

## Decisions (and why)

- **Panel A and Storage A** are the planner's picks at the options stop. Each is its own commit (`823be67`, `ad7bca5`), so the owner can swap in B or C cleanly. The B and C screenshots are kept in `.oscar/evidence/slice07/options/`.
- **A deck's filmstrip is a contact sheet,** not a single row. A 16:9 slide at full width left an empty band below it; the grid uses that space and shows every slide at once. Documents keep a tall scrolling page with a single row.
- **The OSCAR part of the bar has a minimum width.** At true scale, 19 MB on a 473 GB drive is invisible; the rest of the bar stays to scale.
- **Wait, don't fight WSL.** `wsl --shutdown` would free the disk at once, but it stops the owner's Ubuntu and Docker, which OSCAR must never touch.
- **The files-in check runs in the app, not in `cargo test`.** The document parser re-runs OSCAR's own program in a locked-down child process, which a test harness can't stand in for.
- **Box network is enforced inside the box.** Hyper-V firewall rules can't single out one WSL distro, so `unshare --net` is the real boundary.

Carried over: `rotate_keys` off; the per-key proxy stays the owner's; Search opens only owner-given or Search-returned addresses after untrusted text; a standing Allow never covers a send or delete.

## Known issues and risks

- **In a test with its own data folder, Storage shows the box at that folder, as "empty".** The box is registered once per Windows user, so a test can't have its own. It is a test artifact; the owner's real data shows the real box.
- **A revising reply has no card under it;** the new version shows on the first reply's card (to LATER).
- **The box needs WSL2 and an image built with Docker.** Setup that installs both is Slice 17b.
- **The citation marker** (`[D:id:0]`) shows raw in the reply text where a renderer doesn't turn it into a chip. Not checked in this slice.
- Carried over:
  - one flaky MCP test;
  - spending is an estimate;
  - a stale `OPENROUTER_API_KEY` user variable should be removed;
  - `tests/desktop-mcp.cjs` drives retired pages;
  - the `LNK4098` warning on debug builds is harmless.

## Try first

1. Ask "Make me a deck about my week" (any tool-capable model). Click the card under the reply, then use the filmstrip and **Change slide 2…**.
2. Settings → **Storage**: see where OSCAR lives on each drive. Try **Move…** on the OSCAR folder to another drive and back.
3. Drop a PDF into the composer and ask about it. It's in `~/OSCAR/Received/`.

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
Build the box image (needs Docker), then set it up and run the live box checks:
```powershell
powershell -File box/build.ps1
```
```powershell
cargo test -p oscar-core --test live_box -- --ignored --nocapture --test-threads=1 --skip the_box_moves_and_comes_back
```
Live box move, C: → D: → C: (about 2 minutes; leave other WSL distros stopped):
```powershell
cargo test -p oscar-core --test live_box the_box_moves_and_comes_back -- --ignored --nocapture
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
```powershell
node tests/desktop-made.cjs
```
```powershell
node tests/desktop-storage.cjs
```
Live files-in (one free request):
```powershell
node tests/desktop-files-live.cjs
```
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
