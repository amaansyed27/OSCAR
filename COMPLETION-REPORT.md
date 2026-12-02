# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-12-03 (model and provider fixes, on `claude/models-009cb0`) · **Where:** Slice 07 merged; Slice 08 in progress elsewhere

Labels: **VERIFIED-IN-APP** (seen in the running desktop app, the real OSCAR Box, or the owner's real data and accounts), **FIXTURE-TESTED** (real app or core against a local fixture), **NOT VERIFIED**.

## Slices

| # | Slice | Status |
|---|---|---|
| 01–02 | Desktop conversation + LRA; cloud intelligence (Codex era) | Superseded by Slice 03 |
| 03 / 03b | Correction & redesign; recall at scale | Merged to main |
| 04 | Plugins, MCP, connectors, skills, permission modes, Activity, Usage v1 | Merged to main |
| 05 / 05b | Automations + Usage v2; rich replies v2 + personalisation | Merged to main |
| 06 | Connections & Automations, finished as Orbit (Reach + Tricks) | Merged to main |
| **07** | **Files & artifacts: OSCAR's homes (`~/.oscar` + the OSCAR folder), the OSCAR Box sandbox (WSL2) and runner, files in, the artifact panel, Doc Wizard and Deck Wizard, Storage in Settings, the Made library** | **Done on `feat/slice-07`; merge after owner review** |
| 08 | Sidebar redesign (2–3 clickable directions on real data first; grouped Talk / Things / Help / Reach with live readings) and Projects (focused chat groups sharing the one memory, tying chats, Made, work folder, Moons and automations together); Work mode; folders mounted into the box, or native under Full; a `.oscar` folder per work folder; a side canvas with a trace card that fades when idle, Files (open a file in the canvas), Changes, Terminal and Browser (no side chat) | |
| 09 | OSCAR Companion & personality | |
| 10 | Growth: Orbit's third ring | |
| 11a / 11b | 11a Moons (Workers), orchestrated from the main chat, which starts them and relays messages to their chats: each in its own space inside the one box, plus Harnesses in Orbit (drive the owner's installed Claude Code, Codex, Antigravity, OpenCode… through ACP, headless CLIs as fallback, their asks become OSCAR approval cards; every run is a real session in that tool's own history, watchable and usable live in OSCAR, and the owner takes it over in the tool when back); 11b computer use, plus a browser extension for Chrome | |
| 12 | Hardening: the dynamic Auto Free engine; the Decision Model acts on what the owner named | |
| 13 | Voice | |
| 14a / 14b | Chief of Staff; Meet & calls | |
| 15 | Cloud Core on Oracle Always Free; runs the same box image | |
| 16 | OSCAR Mobile (Android) | |
| 17a / 17b | Android powers; first release (versioning, installer, updater, setup); 17b: setup installs WSL and the box | |
| 18 | ZeroBook home server + local models | Last |

## Model and provider fixes (branch `claude/models-009cb0`, not merged or pushed)

Live runs used the owner's real `~/.oscar` (backed up first to `~/.oscar/backups/before-model-fixes-20261203-000903`), key 1 only, throttled, free calls only. Evidence: `.oscar/evidence/model-fixes/`.

| Fix | Label | What shows it |
|---|---|---|
| 1. Key 1 only in testing, no fallthrough, a clear error | VERIFIED-IN-APP (live: only `*_1` keys used) + FIXTURE-TESTED | The pin is `OSCAR_KEY_ONE_ONLY` in the loader's env: on by default in debug/dev builds and the examples, `0`/`false` switches it off; release builds default off |
| 2. The check uses the real chat path (`private: false`); the private path is recorded apart | VERIFIED-IN-APP (chat path) · FIXTURE-TESTED (private record) | `live-check.json` |
| 3. Honest error labels | VERIFIED-IN-APP for OpenRouter (policy-blocked, gone, provider down, tool-only) and Cloudflare (paid plan only, not open to the account) · FIXTURE-TESTED for Z.ai 1113/1311/1308/1310/1302 (no live Z.ai run) | `after-openrouter-free.txt`, `live-check-cloudflare-2.log` |
| 4. A refresh drops models the provider no longer lists, keeps enable choices | VERIFIED-IN-APP | OpenRouter 473 → 433 |
| 5. Honest counts, "X of Y checked" | VERIFIED-IN-APP | `models-*.png` ("41 of 65 checked answer") |
| 6. Auto Free ranked by real chat outcomes, NIM last, two fails rest a model for the day, Groq → Cloudflare → OpenRouter, with its reason | VERIFIED-IN-APP (pick and reason) · FIXTURE-TESTED (resting) | `auto-free-*.png`: "GPT OSS 20B · Groq comes first for free models · answered 3 of 3 this week" |
| 7. Usage → Limits: per-model RPM/RPD/TPM/TPD from headers, measured use or dated docs, else "not published"; Cloudflare in neurons | VERIFIED-IN-APP (docs and measured) · FIXTURE-TESTED (header-sourced limits) | `usage-limits-*.png` |
| 8. Cloudflare account from the environment through the loader, never stored, sent or printed | VERIFIED-IN-APP | Cloudflare lists 52 models; discovery evidence masks the account |

- **OpenRouter `:free`, before → after:** 15 models (13 lumped as "unsupported", 2 working) → 10 (5 dead dropped): 7 working, 2 provider down, 1 tool-only.
- **Cloudflare:** 13 of 25 chat models answer. The rest say why: paid plan only (3), a model agreement or not open to the account (2), or a non-chat input shape (7).
- **Changed on the owner's data:** Cloudflare key 1 marked as a free account (all the owner's keys are free accounts); its 30-day rest from the old 403 bug cleared.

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
- A big total, then each drive drawn to scale. A small OSCAR part is a readable sliver (3 px a piece, about 11 px for 2.6 GB on a 551 GB drive) with its size as a label, never a blob that over-claims. A bracket ties its three places below it: OSCAR's own files, OSCAR Box, and OSCAR folder. The nav reads the total live.
- **Box:** Move… and Reset. **OSCAR folder:** Move… and Open.
- **A move asks first,** showing the size, the destination, and the free space on that drive. Move is disabled if there isn't room (256 MB is kept spare).
- **Progress:** a bar fed by `moving` events.
- **Never half-moved:**
  - The OSCAR folder is renamed on the same drive. Across drives, it is copied, every file is checked (path and size), and only then is the old copy removed. On a failure, the new copy is cleared and the old one stays.
  - The box: `wsl --manage --move`, then the box must answer. The clean snapshot is copied, checked, then removed.
- **Found live and fixed:** WSL releases a stopped box's disk only when its VM idles out, about a minute later, not on `--terminate`. A box move now waits up to 2 minutes for that. If another WSL distro or Docker keeps the VM up, it stops with a plain message, and nothing has moved. OSCAR never stops the owner's other distros.

**The Made library** (`0484af4`, then the final commit)
- **Human names from the content:** a deck or doc is named from its title. A name already taken on that shelf gets a distinguishing word, never a number: the subtitle ("Sleep Better During Exam Season — Practical Tips for Restful Nights"), then the day ("…, 2 Dec"), then the time. A run is named after what it wrote. Files carry the name, cleaned for Windows (`filing.rs`).
- **Creations by kind, versions together:** `Creations/<Decks|Documents|From code>/<Name>/` holds the newest files as `<Name>.<ext>` and the older ones in `Earlier versions/v<k>/`. A file the owner edited is never overwritten: the new version lands beside it as "<Name> v3.pdf".
- **Migration:** opening Made files the old `Creations/<title>/` layout once. It removes only old copies whose bytes match a kept version and moves owner-edited ones. It is idempotent. An empty `project` field waits for Slice 08 Projects.
- **Rename** from the sheet (click the name): it renames the kept files, the Creations folder, its files and the earlier versions, and keeps the versions linked. A name taken on that shelf is refused in plain words.
- **The page (option A, the contact sheet)** is a Rail item with a live reading ("3 new", else the count). Shelves by kind, newest first, with real covers: a document's first page, a deck's first slide. A thing with no page preview shows its own first lines on paper (an old LaTeX note) or the image it made. A version stack shows leaves behind the cover and its v-count. Dates say the day: "Today 04:50", "Yesterday 21:10", "2 Dec", in the sheet too. Find folds away (`/` opens it). A click opens the sheet with Open, Show in folder and Save as.

**Files in** (`00de4e6`)
- A file given to OSCAR is saved in `Received/` byte for byte, then parsed in a separate, limited process.

## Verified vs not

**VERIFIED-IN-APP**
- **A free model picks the wizards on its own, from plain words** (`tests/desktop-made-live.cjs`; real box, isolated data folder, 20 s between asks, no tool named in any ask):

  | Ask | `gpt-oss-20b`, final build (run 8) | `gpt-oss-120b` |
  |---|---|---|
  | "make me a 5-slide deck on how to sleep better during exam season" | ok: make_deck, PPTX + PDF, 0 problems | ok (runs 3 and 5) |
  | "write a one-page doc on starting a small balcony herb garden, as PDF and DOCX" | ok: make_document, PDF + DOCX in one call | ok (runs 3 and 5); in run 5 it fixed the page count itself with revise_artifact |
  | "write a short LaTeX note … compiled to PDF" | ok: make_document with tex, LaTeX's PDF, 0 problems | ok in run 3 (second try) and run 4 (first try, after the font fix) |
  | "make slide 3 a quote" | ok: revise_artifact, deck v2 → v3, "Changed slide 3" | ok (run 3) |

  Screenshots of the replies and the panel, light and dark: `made-live-run8-20b-pass/` (all four, final build before the reply fix) and `made-live-earlier/` (120b run 3). Each run's `run.txt` has the tools used and the start of each reply. I read the screenshots in both themes.
- **Replies report only the facts; the card shows the thing** (planner review, `made-live/`, 20b, the doc ask rerun on the final build): the reply is 34 words. It names the files, says "one-page" and "no problems", and the card says 1 page, so the claim is true. No content is pasted. The live test now fails a reply over 80 words, or one that claims a page count the card doesn't show. The draft itself is thin (two sections, half a page): that is the model's content, honestly reported.
  - **Why 20b for the final run:** Groq's free 120b quota ran out. Its later waits grew to 21 minutes each time, so I stopped spending requests on it. The final build's only change after run 8 is the `\n` cleanup, covered by the real-box test.
  - **On the build before run 8, 20b failed two asks.** It asked which theme instead of making the deck, and its LaTeX lacked amsmath. Both were fixed (see below) before run 8.
- **The migration** (a copy of the owner's data, after the move to `~/.oscar`): the data opens (17 history rows, 2 automations, 0 memories, the same as before). Gmail answered a real `search_threads` through OSCAR's turn and approval card. Evidence: `.oscar/evidence/slice07/read-after-move.txt`.
- **The real OSCAR Box:**
  - A deck (7 pages) and a document were made and checked, with no problems found. The deck was revised to v2.
  - Python and Node run.
  - The network is off unless asked, and works when asked.

  Evidence: `.oscar/evidence/slice07/live-box-run1.txt` and `live/`.
- **The box moved and came back:** C: → D: → C:, about 66 s each way, mostly spent waiting for WSL to release the disk. The box answered after each move. The version and the snapshot (543 MB) were unchanged. Evidence: `.oscar/evidence/slice07/box-move.txt`.
- **The box moved from the UI, on the owner's real data** (`tests/desktop-box-move-real.cjs`, twice round). In Settings → Storage: Move… on the box, D:\OSCAR-box-test picked, the confirm ("Move the OSCAR Box (2.5 GB) to D:\OSCAR-box-test? 78 GB free there…"), Move, the progress bar, then the result showing the box under its own D: drive. Then back to `C:\Users\Amaan\.oscar\box` the same way.
  - Each leg took 71–74 s.
  - After each leg, a real `run_code` answered from the box at its new place (`box answers x86_64 42`), and the registry's BasePath showed the new folder.
  - The version and the snapshot were unchanged, nothing was left behind, and D:\OSCAR-box-test is gone. `~/.oscar` was backed up first.
  - **Found live and fixed:** the bar watched only the disk, so it stalled at 1.9 of 2.5 GB while the snapshot copied. It now watches the whole new place, and the C: leg's last tick read 2.5 of 2.5 GB. On D: the snapshot copies faster than one 700 ms tick, so the last tick there still read 1.9 GB before the result showed.

  Screenshots (confirm, waiting, progress and result, in light and dark): `.oscar/evidence/slice07/box-move-ui/`, with the first pass in `first-pass/`. The `run_code` output is in `run-code-on-d.txt` and `run-code-back-on-c.txt`.
- **Artifact panel** (`tests/desktop-made.cjs`, 8/8, the real box with the fixture model):
  - a card;
  - the sheet at full width with 5 thumbnails;
  - a filmstrip click, the arrow keys, and Change slide N into the composer;
  - Save as wrote the PDF;
  - v2 with the trail, and v1 read-only;
  - a portrait doc page;
  - the dark theme.

  I read the screenshots at 1280×720 in both themes: `.oscar/evidence/slice07/made/`.
- **Open, Show in folder and Save as, clicked** (`tests/desktop-made.cjs`, 8/8): Open started PowerPoint on the deck, Show in folder opened Explorer at its file in Creations, Save as copied it where the picker said. The test closed both windows again. Screenshot: `made/open-clicked-light.png`.
- **Storage on the owner's real data** (`tests/desktop-storage-real.cjs`, both themes): insides 112 MB, box 2.5 GB, OSCAR folder empty, on C: (182 GB free of 551 GB). OSCAR's part is 11 px with "OSCAR 2.6 GB" below it. Move… and Reset on the real box and Move… on the OSCAR folder each reached their confirm, and Cancel left every path unchanged. Screenshots: `.oscar/evidence/slice07/storage-real/`.
- **Storage** (`tests/desktop-storage.cjs`, 4/4, on an isolated data folder):
  - the drive bars and the OSCAR sliver;
  - Reset asks first and does nothing on Cancel;
  - **a real move of the OSCAR folder from D: to C:**: the confirm showed the free space on C:, the files arrived intact, the old folder was gone, and the core reports the new path;
  - the dark theme.

  Screenshots: `.oscar/evidence/slice07/storage/`. The box's Move and Reset are never clicked in UI tests, because the box is the real one.
- **Files in, live:** `project.pdf` landed in `Received/` byte for byte. The owner's free `gpt-oss-120b` answered "Juniper launch is 18 December." with a citation to the file. Three free requests in all; the first two failed only on my test's matching (bold markdown, then a narrow no-break space). Evidence: `.oscar/evidence/slice07/files-in.txt`.

- **The Made library in the real window** (`tests/desktop-made-library.cjs`, 4/4, on things earlier live runs really made: 15 decks, documents and a run copied into a fresh data folder in the old layout):
  - the Rail reads "Made 15";
  - opening Made filed them: distinct human names per shelf, no slugs, no "(2)", no "Run <date>", every file on a shelf, earlier versions beside the newest;
  - a stacked deck opened in the sheet, and Show in folder opened Explorer at `Creations\Decks\Sleeping Better During Exam Season` (closed again by the test);
  - a rename to "Exam sleep plan" renamed the folder, the newest file and the earlier versions;
  - every date says its day.

  I read the screenshots at 1280×720 in both themes: `.oscar/evidence/slice07/made-library/final/` (`made-light.png`, `made-dark.png`, the `-end` shots of the lower shelves, `made-open-light.png`). The real data had 0 made things and no `~/OSCAR`, so nothing real was migrated; it was backed up first anyway (`.oscar/backup-made-library-20261202-1102`).

**FIXTURE-TESTED**
- **Made library core** (`tests/filing.rs`): the old layout filed by kind with human names; a rename moves the files and keeps versions linked; naming and collision unit tests in `filing.rs`.
- **Core: 310 passed, 0 failed** (after the Made library) (one MCP test flaked once in a full run under load and passed alone; it is the known flaky one). It includes the making tests (fake runner), `code_may_not_reach_the_network_after_reading_a_page`, and both storage move tests (`a_copied_move_checks_every_file_before_the_old_one_goes`).
- **Desktop suites,** one after another, all passing:
  - `desktop`;
  - `tools-ui` (17);
  - `automations-ui` (10);
  - `rich-ui` (10);
  - `made` (8, now clicking Open and Show in folder; rerun after the Made library);
  - `made-library` (4);
  - `storage` (4).

  tools-ui failed once on its fresh-start check, which expected "No skills yet". The app now ships Doc Wizard and Deck Wizard, so the check now expects exactly those two and no sample skill. It passed after that.
- **Type check:** 0 errors, 0 warnings.
- **The arm64 box, under emulation** (FIXTURE-TESTED, emulated). `box/build.ps1 -Arch arm64` built it through Docker Desktop's own qemu/binfmt (`docker buildx ls` lists linux/arm64), with nothing installed and no setting changed.
  - **The output:** `oscar-box-arm64.tar.gz`, 506 MB (530,735,622 B; amd64 is 543 MB).
  - **Build time from cold:** about 36 minutes. The apt step took 31 min of that: about 8 min to download 325 MB from the snapshot mirror, the rest installing 659 packages under qemu. The remaining steps took 228 s on a rerun from the cache: typst, `npm ci`, export and gzip.
    - The first run was cut off when the laptop slept.
    - Two reruns then failed on GitHub downloads inside the container while the network came back.
  - **Smoke test:** the tarball was imported as a linux/arm64 image and `smoke.sh` was run inside it with no network, 13 s in all. Results:
    - `uname -m` aarch64;
    - `/etc/oscar-box` reads `oscar-box arm64 typst=v0.15.1 snapshot=20261201T000000Z`;
    - python 3.13.5 imports pptx 1.0.2, docx and openpyxl 3.1.5;
    - node v20.19.2 arm64 loads pptxgenjs and docx;
    - typst 0.15.1 compiles a page;
    - pdflatex builds a PDF;
    - `soffice --headless --convert-to pdf` turns a .docx into a 1-page PDF ("LibreOffice 26.8.3.1 (AARCH64)").

  Evidence: `.oscar/evidence/slice07/arm64/` (`smoke.sh`, `smoke.txt`, the build logs). The test image was removed afterwards, and Docker was quit again.

**NOT VERIFIED**
- **The arm64 box on a real Windows-on-ARM machine** (the WSL import, the box's setup and the app driving it). It is built and smoke-tested only under emulation (see FIXTURE-TESTED).
- **Reset of the real box from the UI** (only the confirm and Cancel were checked, on the owner's real data).
- **The quality of what a free model writes.** The wizards check layout and a stated page limit, not content: on `gpt-oss-20b` (before the page limit) the "one-page" doc ran to 2 pages, the LaTeX note left out the worked example (the reply said so), and the slide-3 quote reused the old title. `gpt-oss-120b` fixed its page count itself through revise_artifact.

## Decisions (and why)

- **Made, option A (the contact sheet),** is the planner's pick; option B (the newest large, then rows) was dropped cleanly.
- **A clash gets a word, not a number,** because "Plan (2)" says nothing about which one it is. The subtitle is the best word; the day and time come next; a number only if all of those collide.
- **Migration deletes nothing it can't prove is a copy:** an old file is removed only when its bytes match a kept version.
- **Panel A and Storage A** are the planner's picks at the options stop. Each is its own commit (`823be67`, `ad7bca5`), so the owner can swap in B or C cleanly. The B and C screenshots are kept in `.oscar/evidence/slice07/options/`.
- **A deck's filmstrip is a contact sheet,** not a single row. A 16:9 slide at full width left an empty band below it; the grid uses that space and shows every slide at once. Documents keep a tall scrolling page with a single row.
- **The OSCAR part of the bar is a sliver, not a blob** (planner review). At true scale a small part is invisible, but 84 px over-claimed it. Each piece now keeps 3 px and the label carries the size. Orbit's global `.seg` style had been leaking into the bar and drawing equal pills; the pieces are now `.piece`.
- **What made free models pick the wizards** (planner review):
  - `made` in the evidence: the newest things OSCAR made, with artifact numbers and parts, sent when a request looks like making. Without it, "make slide 3 a quote" had no number to revise.
  - revise_artifact says to use it for any change to something made, never make it again, and that the newest is meant when none is named.
  - The LaTeX hint sits on the `formats` field itself ("include tex whenever the owner says LaTeX"). In the tool's main description alone, the model ignored it.
  - The theme field says to pick one and never ask first. Without it, `gpt-oss-20b` asked which theme instead of making the deck.
  - No model names are hard-coded anywhere.
- **Wait, don't fight WSL.** `wsl --shutdown` would free the disk at once, but it stops the owner's Ubuntu and Docker, which OSCAR must never touch.
- **The files-in check runs in the app, not in `cargo test`.** The document parser re-runs OSCAR's own program in a locked-down child process, which a test harness can't stand in for.
- **Box network is enforced inside the box.** Hyper-V firewall rules can't single out one WSL distro, so `unshare --net` is the real boundary.

Carried over: `rotate_keys` off; the per-key proxy stays the owner's; Search opens only owner-given or Search-returned addresses after untrusted text; a standing Allow never covers a send or delete.

**Found in the live runs and fixed** (each now in `live_box::makes_a_real_deck_and_doc` against the real box):
- LaTeX never compiled in the box: the paper theme asked for `tgpagella`, which the box's TeX lacks. It now uses `mathpazo`.
- Model maths was escaped as text, and a narrow no-break space (U+202F) broke pdflatex. Maths now passes through, and the special spaces map to TeX's.
- `\boxed` and `\text` failed: the preamble now loads `amsmath` and `amssymb`.
- A LaTeX ask also made a Typst PDF, so the panel showed "PDF TEX PDF". Now only LaTeX's own PDF is made.
- A doc made twice in one reply became two artifacts; a same-title remake in one turn is now a new version.
- A placeholder author ("Owner") printed as a byline, and a doubly escaped `\n` printed as text. Both are now cleaned before rendering.
- A doc reply pasted the whole document into chat and called a 2-page doc "one-page" (planner review). Two fixes:
  - Every made result now tells the model the owner sees a card, so the reply states only its facts (pages, files, problems), says plainly if it misses the ask, and never repeats the content.
  - make_document takes `pages`. The Typst PDF is tightened in up to three steps (type, margins, spacing) to fit. If it still doesn't fit, a problem says "it is N pages but the owner asked for M" and tells the model to shorten it. On the real box (`a_page_limit_tightens_or_says_so`), a doc that is 2 pages loose came out at 1, and a 3-page one reported the problem.

## Known issues and risks
- **Cloudflare's 403 is read from its body.** "Authentication error" rests the key. Any other 403 (paid plan only, model agreement) holds only that model for a day. If Cloudflare changes the wording, a dead token would only be held per model.
- **OpenRouter's 50 free requests a day are shared by every free model.** The Limits table shows each model against 50 and says so in its source line.
- **Old LaTeX notes have no PDF.** Early live runs kept only the `.tex`, so Made shows their first lines as the cover, not a rendered page. New LaTeX documents keep their PDF and get a real cover.
- **Made is one level of shelves.** Topic folders wait for Slice 08 Projects (the `project` field is there, empty).
- **A free provider's quota runs out in long live runs.** Groq's free `gpt-oss-120b` ran out after about three full runs (four asks each), and the wait grew from 21 to 29 minutes. Groq limits each model separately, so `gpt-oss-20b` stood in. The app's own Retry and the "Free quota comes back in N s" message worked as designed.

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
3. Open **Made** in the Rail: click a stack, then click its name in the sheet to rename it, and **Show in folder**.
4. Drop a PDF into the composer and ask about it. It's in `~/OSCAR/Received/`.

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
The arm64 box under emulation (Docker Desktop's qemu; about 36 min from cold), then its smoke test:
```powershell
powershell -File box/build.ps1 -Arch arm64
```
```powershell
docker import --platform linux/arm64 box/out/oscar-box-arm64.tar.gz oscar-box-arm64:smoke; docker run --rm --platform linux/arm64 --network none -v "${PWD}/box:/b:ro" oscar-box-arm64:smoke sh /b/smoke.sh
```
Build the box image (needs Docker), then set it up and run the live box checks:
```powershell
powershell -File box/build.ps1
```
```powershell
cargo test -p oscar-core --test live_box -- --ignored --nocapture --test-threads=1 --skip the_box_moves_and_comes_back
```
Live box move from the UI, on the owner's real data, one leg per run (back up `~/.oscar` first; leave other WSL distros and Docker stopped). Then check that the box answers where it is:
```powershell
$env:BOX_TO='D:\OSCAR-box-test'; $env:THEME='light'; node tests/desktop-box-move-real.cjs
```
```powershell
$env:BOX_TO="$HOME\.oscar\box"; $env:THEME='dark'; node tests/desktop-box-move-real.cjs
```
```powershell
cargo test -p oscar-core --test live_box run_code_answers_where_the_box_is -- --ignored --nocapture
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
The Made library on real made things (needs the `.oscar/made-*` data folders from earlier live runs):
```powershell
node tests/desktop-made-library.cjs
```
Live files-in (one free request):
```powershell
node tests/desktop-files-live.cjs
```
Live making, a free model picking the wizards (about 8 free requests; OSCAR_MODEL picks the model, ONLY=deck,doc,latex,revise narrows it):
```powershell
node tests/desktop-made-live.cjs
```
Storage on the owner's real data (reaches each confirm, cancels, moves nothing):
```powershell
node tests/desktop-storage-real.cjs
```
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
