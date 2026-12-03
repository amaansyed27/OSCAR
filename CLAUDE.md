# OSCAR: rules for every session

## Product
- **One intelligence.** OSCAR is one persistent personal intelligence, with one identity and one memory across devices. No login, no accounts. Each person runs their own OSCAR (owner, 2026-12-01); a shared space between OSCARs comes later.
- **Three separate things.** Workers, Automations and OSCAR itself are not the same.
- **Two separate choosers.** The Decision Model picks the kind of work. The Model Router picks the model. Neither grants permissions.

## LRA semantics
- **Compaction** is invisible and never clears the chat.
- **Clear Chat** is visual only.
- **Three separate actions:** Reset context, Forget memory and Delete history.
- **Memories** are source-linked, correctable and forgettable.
- **History** stays recoverable unless it is deleted.

## Keys and data
- **Never read, print, log or commit `.env.local` or key values.** Load credentials only through OSCAR's loader. Never write keys, key prefixes, tokens or personal data into notes.
- **The owner's testing uses free inference only,** because all of the owner's keys are free accounts. Throttle live tests and respect rate limits. OSCAR itself still supports paid models for other users.
- **Back up `%APPDATA%\oscar`** before anything that could change it.
- **`rotate_keys` stays off in tests.** Per-key proxy code is the owner's. Never build it, change it or delete it.

## Reuse
- **Reuse first.** Use well-known open-source repos and libraries: the MCP Rust SDK, the SKILL.md format, OpenCode, Codex, OpenClaw, Pi, T3 Code, etc.
- **Check licences.** Port ideas behind small interfaces.
- **Never reuse code from the owner's other Dawnlight projects.**

## Brand
- **The Orb is the personality.**
- **Type:** AZONIX for the OSCAR wordmark only, Neuhade for UI text, DM Mono for technical text.
- **Accent:** terracotta #C47855.
- **Feel:** calm and uncluttered. No generic AI-dashboard look, no large empty areas.
- **Show examples or options before big UI changes.**

## Honesty and process
- **Label everything** VERIFIED-IN-APP, FIXTURE-TESTED or NOT VERIFIED.
- **Work in small, testable increments.** No speculative infrastructure.
- **Test only what changed** (owner, 2026-12-03).
  - After each piece of work, run only the tests that cover the changed code.
  - Run the full suites once, before a merge.
  - Run live provider tests only when a fixture can't prove the change, for example a real provider's behaviour. Run them at most once per slice.
  - List skipped suites as NOT VERIFIED under "Run after merge".
- **Run desktop tests serially.** The single-instance lock means the owner's OSCAR must be closed first.
- **Watch the disk.** A 299 GB `target` once filled D: and crashed the owner's laptop (2026-12-03).
  - **Before a long build or test run:** check free space on the drive. Below 50 GB free, stop and clean first.
  - **At the end of every run:** report the size of each `target` you used, worktrees included. Over 40 GB, delete `target/debug/incremental`.
  - **Never** leave runaway background builds or test loops running.
  - **Build only inside the checkout you work in** (its own `target`). No `CARGO_TARGET_DIR` elsewhere, never on C:.
- **No version tags or bumps until Slice 17,** which adds versioning, the installer and the updater. OSCAR is a personal Dawnlight experiment, not a released product.
- **Commit at checkpoints.** Never push or merge without the owner's OK. No AI attribution in commits.

## Files (the only reporting files)
- **`COMPLETION-REPORT.md`** is rewritten, not appended, at the end of every run, and updated during long runs. It holds:
  - the state of each slice;
  - what is verified vs fixture-tested vs not;
  - decisions and why;
  - risks;
  - what to try first;
  - commands.
- **`CHANGELOG.md`** is the only history: one short entry per run, appended.
- **`docs/LATER.md`** is the parking lot for ideas and deferred work.
- **Nothing else.** No checklist, log, status or report files. Evidence (screenshots, test output) goes in `.oscar/evidence/` (gitignored), never committed.
