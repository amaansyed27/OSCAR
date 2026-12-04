# Changelog

Entries describe each stage at its date. Later entries supersede earlier behavior and limitations.

## 2026-12-01 — Slice 06: Connections & Automations

- One Connection object for accounts and MCP servers. Google signs in through the owner's own OAuth client (Drive files OSCAR makes, Gmail and Calendar read). MCP servers that sign in use rmcp OAuth. Tokens are sealed with DPAPI.
- In chat, a request that needs an account shows one Connect card, then the answer. `@name` pins a server's tools; `@skill` pins a skill. Skills install from skills.sh.
- The Tools page is retired into Settings: Accounts, Skills and plugins, Activity and Start at sign-in. Remove and Disconnect ask first.
- Automations: tell OSCAR in words (a tappable sentence, at most one question), a 24 h day ring, shelves by trigger, ideas from memories when empty, and a thread per automation with a reply box. Run output renders Markdown. Missed runs read "Missed, OSCAR was off". With none yet there is no list column: the day drawn as an arc with the Orb on the horizon and three moments to tap and draft. Once some exist, the list has a title that opens the overview and a +.
- A dropped stream, an empty reply or a 5xx moves on to the next route and retries only those routes.
- VERIFIED-IN-APP: a chat-created automation was created from its card and ran to `done` on a free Groq model. Not verified: the real Google sign-in, which needs the owner's client.

## 2026-11-30 — UI alignment pass

- Icons and small markers line up with their text across the app (picker tick, swatches, status dots, checklist boxes); icon sizes are honoured instead of forced to 18 px.
- Thinking is set only in the model picker; the chat bar's Thinking chip is removed.

## 2026-11-30 — Background refresh checked live

- Saving a key during a running refresh now refreshes that provider at once instead of being skipped.
- Checks and Auto skip models whose names show they can't chat (speech, image, embedding, guard).

## 2026-11-30 — Auto modes follow the providers you have

- Auto uses checked models first, and unchecked ones from providers with nothing checked yet, so a new provider works at once.
- Auto Super ranks on a capability estimate when no score is recorded, instead of failing.
- Model lists and checks refresh in the background at start, every 6 hours and when a key is saved.

## 2026-11-30 — Auto answers out of the box

- Auto uses the enabled free models until any model has passed a live check; a new install checks its models once in the background.
- Model checks price free-account models at $0, so a $0 spending limit no longer fails them; failed checks are retried on the next run.

## 2026-11-30 — OSCAR Search out of the box

- OSCAR Search needs nothing installed: Brave's results page and DuckDuckGo Lite join the built-in sources; captcha pages count as busy.
- Research falls back to OSCAR Search when a keyed engine fails.
- SearXNG is optional: with Docker on the PC, the Search page runs OSCAR's own SearXNG container in one click and can remove it; without Docker the row stays hidden.

## 2026-11-30 — OSCAR Search

- OSCAR Search, OSCAR's own search engine with no key: DuckDuckGo, Wikipedia and Marginalia every time; Hacker News for tech questions, arXiv for research ones, and the owner's own SearXNG once its address is set. Results are merged by reciprocal rank fusion, so pages several sources agree on rise. Busy sources rest; polite gaps between calls.
- Web search falls back to OSCAR Search when no key is set; it can also be chosen over a keyed engine. Off in test runs.
- Search page: sources as threads braiding into the Orb, with each source's last answer. Try OSCAR Search runs a real search and shows which sources found each page.

## 2026-11-30 — Usage by provider, Search page, splits

- Settings sidebar grouped (You, Thinking, Spending, App), with icons, live readings and a search box.
- Usage and limits: Today and History. Bars in provider colours (given by first use) unstack into per-provider rows on click; history shows 7 or 30 days stacked by provider, the most-used models and conversation vs automations. Core reports spending and history per provider.
- The rail's ring shows what's left per provider; clicking it opens a popover that grows from the ring.
- Search page: credits left as notches, when to search, which engine, per-key usage, paid credits. Brave and Exa added beside Tavily (OSCAR counts their searches).
- Providers and Models as splits: key dots that breathe when used, a refilling rest ring, Free tier / Paid / Your own endpoint shelves; models as one-line rows with a fold and a "Check again" sweep.
- Motion: fanned memory cards, Style's sample rewriting as dials move, a drop onto the chosen waterfall, miniatures that type on hover. Still under reduced motion.

## 2026-11-30 — Settings rework and limits

- Settings in eight sections with live readings, one shared look (a live hero per page, plain rows, one segmented chooser), and each section opening at its top. New Waterfalls page (the picker's "New waterfall" and pencil open it) and a Style page split from About you. Web search and key rotation move to Providers; the spending ceiling and paid search credits to Usage and limits.
- Usage and limits: today's free pool, spending and requests at a glance, then the owner's limits — spend a day and a month, requests a day, what automations leave for conversation, background learning tokens, and "use free models" or "stop" at a limit. Enforced before every turn; spending worked out from the ledger and listed prices.
- The rail's usage item is a ring that empties: the tightest spending limit once a key can spend, else the free pool.
- Fixed: "Nothing used yet" beside real usage.

## 2026-11-29 — Model picker, waterfalls and thinking

- Model picker: waterfalls first (Auto Free, Efficient, Super and the owner's own, created, edited and deleted in place), then a hand-picked model chosen provider first. A hand-picked model answers alone; the old fallback list becomes a "My fallbacks" waterfall.
- Thinking follows the API: waterfalls think Off, Auto or Deep, mapped to each model's own levels; a chosen model shows its own levels in the composer, or none. Groq Qwen 3.8 27B gets its five levels.
- Thinking trace: thinking streamed apart from the answer (Groq `delta.reasoning`, checked live; Anthropic, Gemini, Responses and Ollama fields too), saved with the reply and shown folded as "Thought for Ns".
- The Orb thinks: before the first word its sun takes laps round the orb with changing faces, beside a word from OSCAR's own list. Still under reduced motion.
- Screen-reader labels no longer make the page taller than the window.

## 2026-11-29 — Conversation UI and docs consolidation

- Conversation screen: centred column, sources lane, folded step line, permission chip in the composer.
- Docs: reporting moves to COMPLETION-REPORT.md (rewritten each run), this changelog, and docs/LATER.md. VISION-STATUS.md and the local orchestrator notes are folded in and removed; repo rules in CLAUDE.md.
- Fallbacks: a model with a tight context answers with a smaller reply budget instead of being refused; a skipped model no longer hides a rate limit, so OSCAR waits and retries instead of losing the turn.

## 2026-11-28 — Tools, automations and richer replies

- Semantic recall: memories and compacted points get vectors from a local Model2Vec model in sqlite-vec; recall falls back to words when the model is missing. Corrected and forgotten facts lose their vectors in the same write.
- MCP servers over stdio and HTTP on the official rmcp SDK, Agent Skills (`SKILL.md`) and Claude Code-style plugins (skills and MCP servers only; hooks, commands, agents and native code are refused). A changed tool description holds its server until trusted again. A tool budget sends only relevant servers above a token limit, with `more_tools` to load another.
- Permissions: Ask, Secure and Full modes decided by a pure check that the model, router and tool output can't influence. Approval cards with a time limit; every call in Activity.
- Automations: reminders, cron schedules, folder and page watches, created from a form or proposed in conversation and confirmed on a card. Unattended runs read freely and wait for approval to change anything; budgets, retries, pause after failures, missed-run policy, and a usage guard that defers or pauses before free capacity runs out. Tray, toast notifications and opt-in launch at login.
- Usage v2: every number labelled measured, counted or estimated; free capacity across the Auto pool.
- Richer replies: the canvas (edit, change a selection, versions and restore, download, sandboxed HTML preview); select-to-explain; edit and resend, branch, regenerate with another model, export; a visuals setting (more, default, less, off); MCP App pages in a sandboxed frame whose tool calls go through the same permissions.
- Personalisation in fixed layers (message, area instructions, global instructions, characteristics, base style), with a "why" view per reply.
- Prompt: an exact example of an `oscar-ui` block (models copied the old description's wording into the fence); every view must carry `"version":1` and plain JSON; "fewer headers" now asks for prose with no Markdown headers or bold lines in their place. On a 30-prompt eval gpt-oss-120b went from 25 to 30 of 30 checks.
- Schema version 6.

## 2026-11-26 — Rebuild

- Split OSCAR into a typed Rust core (`crates/oscar-core`) with no knowledge of windows, and a thin Tauri shell. One command carries typed actions; one event stream carries typed events.
- Rebuilt memory on exact records: memories point at the owner's exact words; corrections hide only what changed; forgetting hides every copy, including paraphrases in earlier replies, found by a focused model check. A model reads every turn to learn, within checks that refuse invented numbers, misplaced quotes and questions. Compaction summarises older conversation with a model and keeps the owner's words when a summary leaves them out. Measured on a 300-turn history: 22 of 24 recall questions against 13 of 24 for 0.3 ([docs/LRA.md](docs/LRA.md)).
- Added a tool loop: recall, memory changes, web search, documents and images as tools, bounded to 4 steps and 8 calls, with the same evidence given up front to models without tools.
- Rebuilt providers and routing: discovery reads each provider's real listing fields, a live check confirms which models answer on the owner's keys, Auto modes use only checked models, billing is judged per provider, rate limits rest one model on one account, refused keys are set aside, and remaining quota is read from provider headers. Background memory work runs only on approved free providers, with a daily cap.
- Replaced the interface with a Svelte 5 and TypeScript app: a reply column with a margin of what OSCAR did and remembered, the Orb narrating beside the composer, interactive views in replies, a model picker that shows price, live-check result, privacy note and quota, Memories with the owner's words and correction history, and Settings for keys, models, privacy, personalization and appearance. Every state is designed: empty, loading, streaming, error, offline, rate-limited, no key.
- The prompt carries the local date and time. Switching to a model that lacks the chosen reasoning level resets it instead of failing.
- Removed the 0.3 interface, its build scripts and its acceptance scripts. Desktop tests now drive the new app against a local fixture model, with a separate live run.

## 2026-11-11 — Conversation controls

- Redrew navigation and composer icons, tightened the composer layout, and replaced the model list box with compact selectable rows.
- Kept the model picker and send button inside narrow desktop windows.

## 2026-11-10 — Visual review and model controls

- Added a free vision helper for text-only chat models, scanned PDF previews, and embedded Office images.
- Added named model waterfalls, a free/paid model filter, and a reasoning slider that follows each model’s supported levels.
- Moved the attachment, model, search, and send controls into the composer.

## 2026-11-10 — Reply activity

- Moved model, timing, calls, and other recorded reply details into a collapsed section above the answer.

## 2026-11-10 — Output limit recovery

- If a model exhausts its output before showing a reply, OSCAR can retry once with the same evidence and a shorter answer request. Configured context and spending limits still apply.
- Preserved streamed text when it arrives in the same chunk as the output-limit signal.

## 2026-11-10 — Memory learning and model setup

- Fixed Groq GPT-OSS memory extraction requests. A live desktop test saved, corrected, and forgot a preference.
- Settings and the composer now share a model picker. The provider page separates API keys, model catalog, and connection tests.

## 2026-11-10 — Settings redesign

- Reorganized every Settings page with new icons, clearer groups, and layouts that fit narrow windows.
- Separated provider keys, models, and connection details. Model tests can target an individual enabled key.
- Added task-based model ratings, bounded classification for ambiguous questions, and Replicate prediction recovery/cancellation.
- Improved comparison searches and source deduplication. Checked all 21 configured credential slots, free-model routing and both custom API formats.
- Verified native layouts, retry recovery and the 100K-history probe. Unconfigured providers and installer acceptance retain the limits in the evaluation.

## 2026-11-07 — Slice 02

- Added cloud model selection, automatic routing, fallback, and protected credentials in Settings.
- Added document and image attachments, cited web research, interactive replies, and personalization.
- Clear Chat now hides older turns while keeping the archive and memory. Token and idle compaction retain original sources.
- Verified the Windows build, live free inference and search, and the 100K-record memory probe. Provider coverage and remaining owner checks are in the evaluation.

## 2026-11-07 — Hover sidebar

- The sidebar now opens on hover and closes when you leave, with keyboard access too.
- Moved the pin beside the OSCAR wordmark. Pinning keeps navigation open across restarts; unpinning restores automatic collapse.
- Verified hover, pin/unpin persistence, keyboard use, both themes, smaller windows and reduced motion in Tauri.

## 2026-11-07 — Repository and documentation audit

- Updated setup instructions and the environment template for the current Tauri/Rust app.
- Removed obsolete Android asset links and clarified current features, historical checks and pending owner approval.
- Checked tracked files and local documentation links; private data and generated builds remain outside Git.

## 2026-11-06 — Tauri migration

- Switched the desktop app to Tauri and Rust while keeping the same interface, themes and Orb.
- Preserved conversation and memory data, with a backup before the first Tauri opening.
- Kept real streamed replies, correction/forgetting, background learning, history search and retry recovery.
- Removed Electron and the retired JavaScript backend; added a Windows build and a local installer for testing.
- Verified Rust tests, live provider workflows and desktop layouts. The installer is unsigned and owner installation/visual approval remain pending. Recall and automatic learning still have their earlier limits.

## 2026-11-06 — Expressive Orb

- Removed the empty-state sparkles. The yellow face now moves gently within the blue shell, opens its wink and occasionally blinks.
- Preserved the original logo artwork. Verified movement and expression changes in Electron; reduced motion keeps the original static wink.

## 2026-11-06 — Empty conversation

- Centered the first-message greeting and composer, with a playful Orb and small spark accents.
- Kept the normal message layout after conversation begins. Checked both themes at desktop and smaller sizes; owner review is pending.

## 2026-11-06 — Navigation and motion

- Added an expandable icon sidebar with hover and keyboard-focus tooltips. Settings now sits at the bottom beside an inactive profile icon.
- Organized Settings into searchable Appearance, Model, Memory and Data & privacy sections.
- Added subtle page, message, composer and sidebar transitions that respect reduced motion.
- Verified light/dark layouts, smaller windows, rapid navigation and saved sidebar preferences in the running app. Owner review is pending.

## 2026-11-06 — Slice 01 revision

- Replaced the interface with Conversation, Memories and Settings, with matching light and dark themes.
- Added streamed replies, stopping, saved partial responses and retry recovery.
- Added full-history search, surrounding messages and direct jumps to earlier conversation.
- Moved ordinary memory learning behind replies and retained unfinished work through context compaction.
- Made corrections and forgetting more precise, with protection against stale background updates. Existing data is backed up before migration.
- Verified real-provider workflows and desktop layouts; owner approval is pending. Recall remains lexical, automatic memory can make mistakes, and storage is unencrypted.

## 2026-11-06 — Slice 01

- Added a Desktop conversation with saved messages, search and access to earlier history.
- Connected real Groq responses using the existing local keys.
- Added personal memory with original sources, corrections and forgetting controls.
- Kept working context small while retrieving matching older information. Resetting it keeps history and memory.
- Verified restart continuity, preference changes, forgetting and recall across 3,000 intervening messages in the actual app. Owner review is pending.
- Limits: keyword-based recall, fallible automatic memory, provider quota, local unencrypted storage and no installer or streamed replies. Forgetting keeps original chat history readable.

## 2026-12-01 — Slice 06, Orbit finished

- Orbit has two views of the same data: the map (default) and the shelves list, with a small switch that remembers the choice. The third layout and the Alt+1/2/3 keys are gone.
- Connected things sit close to the Orb in full colour, the shelf further out and faded, skills as small terracotta dots. The list shelves read Connected, Shelf and Built in.
- Real marks from Simple Icons (CC0), else a clean monogram. Knowledge graph is removed (one memory); Files is back beside Fetch.
- Registry servers that charge per use or take payments are left out, with a count.
- A folder picker replaces typed paths. Tool counts read "N ask first".
- GitHub signs in with one button through the owner's own OAuth app (loader only); without it, "Not set up on this machine".
- Connectors load lazily: one short line each, tools only when picked, named or picked in the last three turns; local programs start on first use; an unconnected sign-in connector shows the Connect card.
- Measured with 12 tools a connector: 0, 109 and 207 tokens at 0, 3 and 10 connectors, against 0, 4,152 and 13,838 sent whole.
- A Google prompt-injection fixture: a mail that orders a send still has to ask the owner, and nothing is sent.
- Live Google tests wait for the owner's first sign-in from Orbit.

## 2026-12-01 — Slice 06, round 2: live Google, Tricks in one place, a moving map
- Live Google tests against the owner's account, all cleaned up: Gmail search and read, a draft made and removed, the injection read, a calendar event and a task made and removed, a contact lookup, a Drive copy renamed and trashed.
- Found live: a server-wide Allow let an injected send go out (to an undeliverable .invalid address; now in Trash). Fixed: a standing Allow never covers a send or a delete; those ask every time outside Full mode.
- Google's servers speak MCP 2026-07-28 (per-request _meta, Mcp-Method and Mcp-Name headers, input_required answered in place); drafts are removed through Gmail's REST API.
- Tricks in one place: a Reach / Tricks switch in both views, and a "+" to write a skill, draft one from the conversation, or import a skill folder. Settings → Skills and plugins removed; Activity stays in Settings.
- The map turns slowly (CSS only), pauses for a pick, hover, a hidden window or reduced motion; skill dots ride the outer ring and open their skill; a new connection travels in.
- tools-ui rewritten for Orbit (17 checks); every desktop suite and 286 core tests pass; connected screenshots in both themes.

## 2026-12-01 — Slice 06, owner follow-up: one web tool, Built in gone, no sample skill
- Fetch is part of OSCAR Search: `search_web` opens one page by its address through Search's own page reader (public HTTPS, 600 KB, scripts dropped, untrusted, up to three checked redirects), even with no search engine. The Fetch connector is gone. Verified live: a chat read example.com through Search.
- After untrusted text, Search opens only an address the owner wrote or Search returned, so a planted address can't carry data out.
- Orbit's Built in group is gone; Files stays as an engine, hidden until Slice 08's "Add folder".
- The meeting-notes sample skill no longer ships (data backed up first); tests make their own skills.

## 2026-12-02: Slice 06, empty Tricks column
- With no skills, Orbit's list view drops its empty left column: the head runs across the top and Tricks takes the width.
- Live: with the owner's yes, one "OSCAR test" mail went to the owner's test inbox through the approval card. The owner's reply was then found and read, read only, with no action taken.

## 2026-12-02: Slice 07, files and artifacts
- OSCAR's homes: the insides moved to `~/.oscar` (backed up first); the OSCAR folder holds Creations and Received. Checked live: the moved data opens and Gmail still answers.
- The OSCAR Box: a sealed WSL2 Debian built from a pinned script; code runs as an unprivileged user with no network unless asked. `run_code`, Doc Wizard and Deck Wizard make files there. Everything made is kept as read-only versions.
- Artifact panel (option A): a card under the reply, and a sheet with the page at full width, a filmstrip, "Change slide N", versions, and Open, Show in folder, Save as.
- Storage (option A): drives to scale, with OSCAR's part readable. The box and the OSCAR folder move after a confirm showing the free space; a copy is checked before the old one goes. Found live: WSL holds a stopped box's disk until its VM idles out, so a box move now waits for it.
- Live: the box moved C: → D: → C:, a dropped PDF was read by a free model, and every suite passes (core 302).

## 2026-12-02: Slice 07, planner review gaps
- Live, in the app: free models choose Deck Wizard and Doc Wizard from plain words. A 5-slide deck, a doc as PDF and DOCX, a LaTeX note compiled to PDF, then "make slide 3 a quote" as a new version. All four passed on `gpt-oss-20b` (final build) and on `gpt-oss-120b` (earlier build; its free quota then ran out).
- What made them pick the tools: the newest made things in the evidence, with their numbers; revise guidance; the LaTeX hint on the formats field; "pick a theme yourself, never ask first". No model names are hard-coded.
- Fixed from the live runs:
  - LaTeX in the box: a missing font, escaped maths, a narrow no-break space, and no amsmath.
  - A LaTeX ask showed only one PDF.
  - A same-turn remake became a version.
  - Placeholder bylines and a doubly escaped `\n` are cleaned.
- Storage: OSCAR's part is a readable sliver, not an 84 px blob. Orbit's global `.seg` style no longer leaks into it. Shot on the owner's real data in both themes, where Move… and Reset reach their confirm and Cancel changes nothing.
- The artifact panel's Open, Show in folder and Save as are clicked in tests: PowerPoint and Explorer open on the made file. Core 303.

## 2026-12-02: Slice 07, honest replies about made things
- A made thing's reply is a line or two of facts (pages, files, problems), never the content again; the tool result tells the model the card shows it.
- Doc Wizard takes a page limit: the PDF is tightened to fit, or a problem says how many pages it is against the ask.
- Live on `gpt-oss-20b`, the "one-page doc as PDF and DOCX" ask: a 34-word reply, 1 page on the card, both formats. The real box tightened a 2-page doc onto 1.

## 2026-12-02: Slice 07, box move from the UI and the arm64 box
- Live on the owner's real data: the box moved from Settings → Storage to D: and back to C:, about 72 s each way. A real `run_code` answered from each new place. Screenshots of the confirm, progress and result in both themes.
- Fixed live: the move's progress bar now counts the whole new place, so it no longer stalls at the disk's 1.9 of 2.5 GB.
- The arm64 box built under Docker Desktop's qemu (506 MB, about 36 min from cold). Its tools pass `box/smoke.sh` emulated: python with pptx, docx and openpyxl; node; typst; pdflatex; and a soffice convert. A real Windows-on-ARM import is still untried.

## 2026-12-02: Slice 07, the Made library
- Made things get human names from their content; a clash gets the subtitle or the day, not a number. Files carry the name.
- Creations is filed by kind (Decks, Documents, From code), the newest files with earlier versions beside them. The old layout is migrated on first open, deleting only proven copies. Rename from the sheet moves everything and keeps versions linked.
- Made in the Rail (option A, the contact sheet): real covers on shelves by kind, version stacks with a v-count, dates that say the day, fold-away find. Old LaTeX notes with no PDF show their first lines. Desktop test 4/4 on things live runs really made, both themes.

## 2026-12-02: Slice 08, sidebar B, Projects and Work mode
- Sidebar B (the owner's pick): the Orb is home, projects are moons with a named list, Ctrl+K, a chat crumb with actions; A and C removed. Projects share the one memory; Made and automations know their project.
- Work mode: Add folder under the composer's + (at home it starts a project). OSCAR lists, reads, writes (asking first, with the diff on the card) and runs commands in the OSCAR Box on a copy, or in the folder under Full access. `.oscar/rules.md` and `.oscar/skills` count as untrusted.
- The side canvas: Changes as diffs, Files, a Terminal (box or here), a look-only Browser, and a trace card that fades, pins or hides.
- Live in the app with free `gpt-oss-120b` and the real box: the write asked first, then landed as a diff. Desktop tests 9/9 (work) and 12/12 (projects), both themes. CSP frame-src widened for the Browser tab.

## 2026-12-03: Slice 08 rework: Shelves, the side panel for every chat, PC-wide file access
- Sidebar B failed in use and is gone; Shelves is back: home, then each project with its chats listed under it, Things / Help / Reach with live readings, a ⋯ menu in the header and on right-click, Ctrl+K.
- The side panel works in every chat (top-right toggle, Ctrl+\). Without a folder, Files shows what the chat touched, received and made.
- File access across the PC by permission mode (read_file, list_dir, find, write_file): Full reads anywhere, Ask for changes asks once per outside folder (or for this chat), Ask every time always asks. Secrets (.env, keys, credential stores) always ask and are never cached. "Open X in your browser" opens the Browser tab.
- Fixes from a first-timer walkthrough: panel title, stale project readings, listed folders as touched, a chat left mid-reply keeps its reply new.
- Dev builds now carry line tables only, and dependencies no debug info. target/debug was wiped: 123.6 GB → 16.8 GB after a full rebuild and tests.
- Live in the app with free gpt-oss-120b: walkthrough 9/9 (one flaky run), work 10/10, projects 15/15; desktop, tools-ui and automations-ui pass; core 327 passed, 0 failed.

## 2026-12-03: Slice 08 Quiet sidebar
- The sidebar becomes "Quiet": projects fold, each with a colour moon that fills when open and its chats on a thread; a terracotta lens springs to the active row; no section labels or "none yet".
- Made, Memories, Automations and Orbit move to a watch-style dock on an arc: the hovered or focused place grows, its neighbours a little, the rest blur; its name and reading show; a dot marks something new. Still under reduced motion. Usage and Settings sit in the foot.
- Tests: sidebar shots 8/8 (both themes, read), projects 15/15, reach 9/9, desktop, chat, tools-ui 17/17, automations-ui 10/10, made-library 4/4. desktop-work stopped on the free Groq limit after its sidebar steps.

## 2026-12-03: model and provider fixes
- Testing uses key 1 only (`OSCAR_KEY_ONE_ONLY`, on in debug builds), with a clear error and no fallthrough. The check asks on the real chat path.
- Errors are named in their own words: OpenRouter privacy setting (links to its settings), gone, provider down, tool-only, Z.ai plan/quota/busy codes, Cloudflare paid-plan-only. A request id containing "403" no longer reads as a key failure.
- A refresh drops models the provider stopped listing (OpenRouter 473 → 433) and keeps the owner's choices. Counts say "X of Y checked".
- Auto Free is ranked by real chat outcomes (Groq, then Cloudflare, then OpenRouter; NIM last; two fails rest a model for the day) and says why it picked.
- Usage → Limits: per-model requests and tokens per minute and day from headers, measured use or dated docs, otherwise "not published". Cloudflare counts neurons.
- Cloudflare: account from the loader, models named as requests name them, free plan honoured. A refusal for one model no longer rests the key for 30 days. 13 of 25 chat models answer live.

## 2026-12-03: Slice 08 sidebar feedback, the model fixes merged, custom endpoints
- Sidebar: the lens is gone (the open row is marked by its text alone), no times in the rail, and the Projects section folds as a whole from its header, remembered and keyboard-friendly. The dock is unchanged.
- Merged `claude/models-009cb0` into `feat/slice-08` locally (owner-approved); both sides kept.
- Custom endpoints under "Your own endpoint": name, base URL, OpenAI / Anthropic / Gemini protocol, optional key, Fetch available models or add by ID with a context window; edit and delete. Keys use the encrypted store. A server on this computer (loopback, owner-made endpoints only) costs 0; LAN and metadata addresses stay blocked. The empty Custom OpenAI / Anthropic templates are gone.
- Tests: sidebar shots 10/10, projects 15/15, desktop passes (in app); custom endpoints 7/7 desktop and 2/2 core against a mock server on 127.0.0.1; core 345 passed, 0 failed. Gemini and remote endpoints not verified live. Report encoding fixed after the merge.

## 2026-12-03: Slice 08 browser fixed, and Ask OSCAR about the open page
- The Browser tab was an iframe, so most sites refused to frame and showed a blank error, and typed words became a broken address. It's now a native webview over the panel. Every site opens, with back, forward, reload/stop, loading, "couldn't be reached" with Try again; words typed in the bar search Google. It steps aside for dialogs and after a reload.
- Ask OSCAR reads the open page once, on request (title, address, main text, up to 30,000 characters) and attaches it to the next message as a removable globe chip. It's treated as untrusted like any attached file. Pages are never read in the background.
- The page never gets OSCAR's bridge: http(s) only, never OSCAR's own `*.localhost`; browser commands and `oscar` answer only the main window.
- Tests: browser 11/11 against fixtures and a mock model, real window at 1280×720 in both themes, proving the page goes out only when asked. One live free reply with gpt-oss-120b (key 1) answered from a page. test:desktop, custom endpoints 7/7 and sidebar shots 10/10 still pass. target 22 GB.

## 2026-12-03: Slice 08 Part D, memory markers, the limit card, turn traces
- Replies no longer show the model's own memory notation ("[#31 + new memory]"). The prompt and the change_memory result now say how to cite, and leftovers are tidied before saving and in history.
- A model the owner picked waits out at most 15 s of a limit. Past that, one card names the limit (TPM/TPD from Groq's 429) and its reset, and offers "Answer with {a free model}" for this message only. The owner's 74 s turn was two invisible Groq TPM waits (8,000 TPM, 4 requests of 5–7k tokens).
- Every turn keeps a local trace (calls with key labels, statuses, rate-limit headers, tokens; waits, tools, memory ids, prompt parts), redacted, capped at 30 days and 20 MB. It shows under the reply's eye with Copy trace and Export.
- Tests: desktop trace 5/5 in both themes; the core suite passes; one live free gpt-oss-120b turn traced (key 1). test:desktop and browser 11/11 still pass.

## 2026-12-03: Slice 08 Parts E and F, dev key slots, Home orbit row
- Dev-only key slots: tests and builder runs use key 1, the owner's debug app key 2 (key 1 when there is none, noted in Providers); release builds use every key.
- The sidebar's main chat row is "Home": a sun with its projects' moons on a thin ring, unread moons marked, a short drift on hover. The orb stays only in the header.
- Tested only what changed: key-slot fixtures and one dark shot; full suites listed under "Run after merge".

## 2026-12-03: Build speed
- The 27 oscar-core integration test files are one binary (`tests/it`), so a change links once: rebuilding all tests after touching a source file fell from 50 s to 15 s. Filters keep working (`--test it model_fixes`).
- `npm run build:dev` builds the UI and desktop app once; the `test:*` scripts use it, and `test:desktop:run` runs without rebuilding.
- rust-lld was tried and dropped (12–13 s vs 15 s, not clearly faster). Full core suite: 353 passed, 0 failed. No behaviour changes.

## 2026-12-03: Model picker, thinking levels, relays (`fix/model-picker`)
- The picker fits beside the composer; Check again per provider and per model.
- Thinking levels never fail a turn; per-provider levels from listings and docs (Gemini, Cloudflare, NVIDIA, Z.ai, OpenRouter, Ollama); for any other provider a protocol guess the model check confirms or drops; the owner's own Thinking setting per model wins.
- Four unofficial relays as built-in providers on a Relays shelf, out of Auto until switched on; their key names in `.env.example`.
- Relays are in Auto Free, Efficient and Super by default (owner, 2026-12-04: they don't sell data); "Use in Auto" switches one off.
- Models page: Find in every provider moved to the page header, the Answering/Free/All filter sits alone above the list, each provider gets its own Find, and model names get more room.
- Relays count as unable to bill a free key, so their unpriced models are free on a free key and get checked; a new loader key takes the owner's free-account answer for the others; the Models page scrolls once, with the provider list held in view.
- Per-provider 'Never bills my free key' switch (the owner's answer wins over the built-in list, custom endpoints included); switch every model on or off per provider and for all providers; Answering/Free/Every model reads as a filter.
- Models page fix: switch-all controls are the switch alone (their label text no longer toggles every model), ask inline 'Switch off N models? Keep as is' with Keep under the pointer, count chat models only, and show 'N of M on'; switching models no longer re-sorts the provider list or swaps the open provider; Check again never silently does nothing (one provider, every provider and one model say why), and a model checked by its own button is asked even when switched off; tests/desktop-models.cjs clicks the page on a copy of real data with no keys loaded.
- Relay keys no longer parked by a model's 403: a 403 naming a model or scope ('does not have access to model') marks that model (unsupported), one about credits or balance is billing for that model, and only a 401 or a 403 about the key (invalid, revoked, unknown) or a bare 403 sets the key aside; on a relay, an unpriced model counts as free only when its id or name marks it free (:free, -free, free/, '(Free)').

## 2026-12-04: Slices 09 + 10, Companion and Growth (`claude/feat-09-10-4d0b42`)
- OSCAR's character in every prompt, with Humour and Bluntness dials (Settings → Companion).
- OSCAR speaks first: at most once a day, never mid-task, always says why, hush per kind; follow-ups, rhythm check-ins, work that needs you.
- 15 Orb faces from real state, with spring motion; a floating desktop Orb window.
- Memories → You (people, rhythm, worries, what's coming up) and Bring memories (Claude export or a prompt for other assistants, reviewed before keeping).
- Learned patterns of your day; in Orbit → Google each account is OSCAR's, yours or another of yours, with a label you can edit.
- Orbit → Growth: the Circuit hologram on real memories (drag, hover, click, pulses, replay by date).
- One calm motion module for arrivals, panels, presses and switches. Picks (line, portrait, stage, calm) made by the planner for the owner.
- Desktop suites: test:desktop 9/9, tools-ui 17/17 (the Accounts section moved from Settings into Orbit → Google after tools-ui caught a retired section coming back).
- Floating Orb fixed after the owner's report that it didn't run: switching it on crashed the WebView (window built in a sync command, now async); it now gets the face and theme as soon as it opens. Checked with a real mouse drag and click; test:desktop 10/10 covers it.
- Quick controls (live picks: Orb ring or card; Companion pad or ring): mic mode (stored, no microphone), access, quiet, Auto, quick ask, open, hide; tray menu mirrors them; Orb motion ported from the Archive Orb (owner allowed); Orbit header wraps instead of cutting off the view switch. test:desktop 10/10.
- Orb controls trimmed after review: four on the ring (mic, access, quiet, ask), states on hover/focus, click only; Open OSCAR and Hide Orb on a right-click menu; Picks bar moved off the Orb's corner. test:desktop 10/10.
- Floating Orb redone after the Archive companion: a handle that grows into a four-icon toolbar on hover (mic, access, quiet, ask), native menus for each, ask in a bubble; ring, card and the Orb pick dropped; Orb motion kept. Real-mouse screenshots in both themes; test:desktop 10/10.
- Live-test model chain: Gemini Hydrogen → Flash-Lite → OpenRouter's best free → Groq, a one-line check each, a rate limit moves on, free only, pins skip it; fixture-tested in Rust and node; live_memory and the two live desktop suites use it.
- Floating Orb matched to the Archive companion exactly: state dot; five icons on hover (Open, Access, Mic as the Sentry eye, Voice disabled, ⋯); ⋯ and right-click share one menu (Open, Preferences, Quiet, Hide); menus open above the Orb; quick ask removed. Real-mouse screenshots both themes; test:desktop 10/10.
- Floating Orb uses OSCAR's own icons (state icons for access and mic) and is smaller (72 px Orb, 136×136 window). Settings → Companion keeps the ring (owner's pick); the pad layout and the Picks bar are gone. test:desktop 10/10; real-mouse screenshots both themes.
- Floating Orb controls as the sidebar's arc dock: four controls (Open, Access, Mic, Quiet) rise onto an arc under the Orb on hover, the hovered one grows with a name-and-state pill; a click steps to the next state; control menus removed, right-click keeps Open, Preferences, Hide. test:desktop 10/10; CDP-driven screenshots both themes.
