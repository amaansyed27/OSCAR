# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-12-03 (after the Slice 08 rework) · **Where:** Slice 08 (Sidebar, Projects, Work mode, PC access), on `feat/slice-08`, not merged or pushed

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
| **08** | **Shelves sidebar, Projects, Work mode (a folder per project, box or native), the side panel for every chat, PC-wide file access by mode** | **Done on `feat/slice-08`; merge after owner review** |
| 09 + 10 | OSCAR Companion & personality; bring your memories from other assistants (read each assistant's own export where one exists, starting with Claude's memory zip, each format checked live at build time, or plain files; for assistants with no export, a deep prompt the owner runs there and pastes back). Each imported fact becomes a source-linked, correctable, forgettable memory he reviews before it's kept; Growth: Orbit's third ring | |
| 11a + 11b + 12 | Moons (Workers) and Harnesses; computer use and a Chrome extension; Hardening: the dynamic Auto Free engine; the Decision Model acts on what the owner named | |
| 13 + 14b | Voice; Meet & calls | |
| 14a | Chief of Staff | |
| 15 + 16 + 17a | Cloud Core on Oracle Always Free; OSCAR Mobile (Android); Android powers | |
| 17b | First release (versioning, installer, updater, setup) | |
| 18 | ZeroBook home server + local models | Last |

## Slice 08: what's in it

**Sidebar: back to A, Shelves** (rework, `1339c26`). The owner tried B (Orb home with project moons) in use and it failed: chats were hard to find. B is gone; A is back, polished.
- The Orb and OSCAR at the top are home.
- **Talk:** home, then each project with its chats listed under it (newest first, 5 then "more", the open chat marked, "New chat" on hover), then New project.
- **Things / Help / Reach** with live readings (Made, Memories, Moons, Automations, Orbit, Usage).
- A reply landing in another project shows "working…", then "new reply", and its dot pulses (still under reduced motion). Leaving a chat mid-reply keeps that reply "new" when it lands.
- Ctrl+K quick switch stays. The header shows project › chat and a ⋯ menu (rename, move, archive); the same menu on right-click of any sidebar row. Home talk still moves into a project from a message.

**Projects core** (`f284423`)
- A project is a group of chats sharing the one memory. Clear and Reset are per chat; unread per chat.
- Made is filed by project; automations remember their project; `revise_artifact` defaults to the open or newest thing in this chat.

**The side panel, for every chat** (rework)
- A toggle at the top right of every chat, and **Ctrl+\\**. Changes, Files, Terminal, Browser and the trace card, with or without a folder.
- **Without a folder, Files shows what the chat touched** (files read, folders listed, files written, each with how and when), what you sent it (Received) and what it made (Made), plus "Add a folder to work in".
- The folder chip in the header opens Files.

**PC-wide file access, by permission mode** (rework). Tools: `read_file`, `list_dir`, `find`, `write_file`, offered in every chat.

| | Inside the chat's folder | Outside it | A secret, anywhere |
|---|---|---|---|
| **Full access** | reads and writes | reads and writes | asks every time |
| **Ask for changes** | reads; writes ask | reads ask once per folder: Allow once, or **Allow this folder for this chat** (until OSCAR restarts) | asks every time |
| **Ask every time** | every read and write asks | every read and write asks | asks every time |

- **Secrets never cache.** A secret is a `.env*` file, SSH/GPG keys (`id_rsa`…, `.pem`, `.key`, `.p12`, `.pfx`, `.ppk`, `.kdbx`, `.gpg`…), credential files (`.npmrc`, `.pypirc`, `.netrc`, `.git-credentials`, `secrets.json`, `token.json`…), home folders like `.ssh`, `.gnupg`, `.aws`, `.azure`, `.kube`, `.oscar`, and browser profiles, password managers and Windows credential stores. Its card says so in terracotta.
- Card paths read `~/…` for the owner's home.
- **`OSCAR_TEST_HOME`** points "home" at a stand-in folder for tests only, so the owner's real file names never reach a model.

**"Open X in your browser"** (rework): a new `open_page` tool opens the page in the panel's Browser tab. http(s) only (a bare name gets https, localhost gets http); `javascript:`, `data:`, `file:` and other schemes are refused. If the address came from something OSCAR read, it asks first.

**Work mode** (`9ffb033`, unchanged by the rework)
- **Add folder** under the composer's +. At home it starts a project named after the folder; in a project it sets the project's folder; in a loose chat, the chat's.
- **Work tools** (`list_files`, `read_file`, `write_file`, `run_command`) when the chat has a folder; writes ask with the diff on the card; commands run in the **OSCAR Box** on a copy, or in the folder itself under Full access.
- `.oscar/rules.md` and `.oscar/skills/` in the folder are untrusted evidence, so the turn starts tainted.
- Changes (coloured diffs, who and when), Files, Terminal (`box` or `here`), Browser (look only), the trace card. A narrow conversation compacts by its own width.

## Verified vs not

**VERIFIED-IN-APP** (real desktop app, real free model `groq::openai/gpt-oss-120b`, key 1, isolated data folder, 1280×720)
- **First-timer walkthrough** (`tests/desktop-reach.cjs`, **9/9**, stand-in home): open the app; start "Errands" and see its chat listed under it; open the panel; "What's in my Downloads folder?" under **Ask for changes** shows a card ("outside this chat's folder") → Allow this folder for this chat → it lists the files, and Files shows `~/Downloads` as listed; **Ask every time** asks for Documents with Allow once only; **Full access** lists the Desktop with no card; **a `.env` asks even under Full access**, Deny keeps it shut and the reply has no names or values; the same in dark (Pictures card, panel). I read every screenshot and fixed what a first-timer would trip on: the panel title said "New chat" in a named chat, a project said "new reply" while its chat was open, readings went stale after a reply, listed folders weren't recorded as touched. Screenshots `r01-…` to `r10-…`.
  - One run of three lost the page mid-turn in the dark step ("Target page closed"); the rerun passed. Flaky, not reproduced.
- **Work mode** (`tests/desktop-work.cjs`, **10/10**): Add folder starts a project; Files; the Terminal in the real box; a live `write_file` with the diff card; trace auto/pinned/hidden; Browser; **a live "open … in your browser" opens the Browser tab**; Full access runs natively; dark; the header toggle and folder chip bring the panel back. Screenshots `w17-…` to `w26-…`.
- **Shelves sidebar** (`tests/desktop-projects.cjs`, **15/15**): first run, New project named in place, a reply in another project while home (working…, new reply, pulse), New chat on hover (newest first), moving home talk, many projects with Talk scrolling, arrow keys, right-click rename, Ctrl+K, archive from the header ⋯ and back through Ctrl+K, the panel toggle and `Ctrl+\` for any chat, dark, folded with names on hover, narrow window, reduced motion. Screenshots `01-…` to `18-…`.

**FIXTURE-TESTED**
- **Reach core** (`reach.rs` unit tests): the mode × inside × secret table above, secret detection, `~` paths.
- **Work core** (`crates/oscar-core/tests/work.rs`, 7): folders, writes and commands asking, escapes failing, Full access native, `open_page` showing a page and refusing other schemes.
- **Core:** see the final count in the changelog entry (log: `.oscar/evidence/slice08/core-final.log`).
- **Desktop suites, rerun after the rework, all passing:** `desktop`, `tools-ui` (17), `automations-ui` (10). Logs in `.oscar/evidence/slice08/`.
- **Type check:** 0 errors, 0 warnings.

**NOT VERIFIED**
- **The owner's real home** (`C:\Users\…`): tests use a stand-in. The `~` display for real paths is code-read only.
- **"Allow this folder for this chat" surviving a restart**: by design it doesn't; untried in the app.
- **`find` on a big tree** (whole drive, slow disk).
- **Folder skills used live; a long or noisy command in the box; a real large repo folder; the Browser on outside sites** (many refuse framing). Carried over.

## Decisions (and why)

- **Shelves over B:** B looked good in a screenshot but failed in use; chats must be findable in one glance.
- **The panel belongs to every chat,** not only folder chats: "what did OSCAR touch?" matters most when it reads the PC.
- **Reads by mode, secrets always ask and never cache.** A folder allowance is per chat and in memory only, so it can't leak into another chat or outlive the session.
- **`open_page` asks only when tainted:** an address the owner typed is his; one OSCAR read could be steered.
- Carried: the folder belongs to the project; box by default, native under Full access; folder rules are untrusted; CSP `frame-src` widened for the Browser (sandboxed, no bridge); diffs via `similar` (Apache-2.0).

Carried over: `rotate_keys` off; the per-key proxy stays the owner's; Search's untrusted-text guard; a standing Allow never covers a send or delete.

## Known issues and risks
- **The Full-access native command gap.** Under Full access, `run_command` runs in the folder itself with the owner's own rights. The reach rules (outside-folder asks, secrets always ask) cover OSCAR's **file tools only**; a native command can still `type ~/.ssh/id_rsa` or read any file without a card. The untrusted-content warning still applies to the call. Closing this needs either sandboxing native commands or parsing them, both bigger than this slice. Ask for changes keeps commands in the box, which can't see outside the folder.
- **Disk.** D: filled up mid-run (the `target` folder had grown to 299 GB) and an edit hit ENOSPC; `target/debug/incremental` (192 GB) was deleted. Builds use `-j 3`: full parallel linking ran out of memory.
- **Deletions in the box don't come back**; binary changes show no diff; no undo of a change; the Terminal is one command at a time.
- Home's composer waits while a project reply streams; folder skills show only while their chat is open; Creations keeps the old project name after a rename. All in LATER.
- Carried over: one flaky MCP test; spending is an estimate; a stale `OPENROUTER_API_KEY` user variable; `tests/desktop-mcp.cjs` drives retired pages; the `LNK4098` warning on debug builds.

## Try first

1. **New project** in the sidebar, name it, and talk. Its chats list under it; right-click one for rename, move, archive.
2. Press **Ctrl+\\** (or the panel button, top right). Ask "what's in my Downloads folder?" in **Ask for changes**, allow it for this chat, and look at **Files**.
3. Switch the mode to **Ask every time**, then **Full access**, and ask about another folder. Then ask it to read a `.env`: it always asks.
4. Say "open example.com in your browser".
5. **+ → Add folder** on a small project and ask OSCAR to change a file; read the diff, Allow once, look at **Changes**.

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
