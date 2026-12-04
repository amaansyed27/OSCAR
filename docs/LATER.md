# For later

Ideas and deferred work, parked on purpose. Not scheduled, not promised.

## Local chat models as a free fallback

Any OpenAI-compatible local endpoint (Ollama, LM Studio) as a chat model and a last-resort fallback when the free cloud pool is out. Slice 18 brings local models properly; this is the small early version.

## Re-run the hard recall test with hybrid retrieval

The 40-fact test under 300 unrelated memories got 11/24 with words only. It hasn't been repeated since hybrid recall was built. Run it before claiming recall at scale.

## Per-key API proxy

Route each provider key through its own proxy (key 1 → proxy 1, key 2 → proxy 2), so several keys for one provider can be used side by side.

- **The owner will build this themselves** once OSCAR is complete. The agent never builds, changes or removes that code.
- **Until then, rotation stays off.** OSCAR is tested with key rotation (`rotate_keys`) off, one key at a time.
- **Check each provider's terms first.** Groq's and OpenRouter's forbid pooling several accounts to get around limits.

## Generated UI (like ChatGPT's "intelligent UI")

Seen in ChatGPT on GPT-6 (Nov 2026):

- **The reply is not Markdown.** It is a JSX-like program the model writes, called DIL.
- **It has layout tags,** for example text, title, box and svg.
- **It uses registered components,** for example action buttons, citations and product or flight cards.
- **It can keep state and call tools.**
- **It is compiled into a sandboxed runtime.**

Older models don't produce it: it is trained into the model.

An OSCAR version, if we do it:

- **A small tag set that OSCAR owns,** with layout tags plus the existing widgets as components, and an action that runs a tool through the permission system.
- **Parsed into a tree, never executed,** and rendered with the theme tokens.
- **It starts as a block inside a Markdown reply,** not the whole reply.
- **First, a few throttled runs on the free models** to see how well they write it.

## Rune and an own Rust UI framework

[anomalyco/rune](https://github.com/anomalyco/rune) cut the OpenCode app from about 600 MB of RAM to 50 MB. OSCAR today measures 18 MB for the core and 188 MB for WebView2. Revisit after v1, and possibly as a side project for a Dawnlight Rust UI framework.

## Open owner decisions carried over

- **Toast clicks:** a toast clicked after Windows moved it to Action Center may not open OSCAR. Accepted for now.

## Search engines and usage purposes

- **Flaky MCP test:** `a_server_whose_tool_descriptions_change_is_held_until_trusted_again` fails about 1 run in 3 (timing).
- **OSCAR Search, next:** Stack Exchange (needs reqwest's gzip feature); Brave rests often, so pace it further or drop it if it stays walled; Marginalia with a personal key; keep source health across restarts; more open sources (Mojeek has no free API; Wikipedia in the owner's language).
- **Serper:** its API wasn't checked against live docs, so it isn't added.
- **A purpose column in the usage ledger** (conversation, automation, memory tidying, title, check), so "Where it went" on Usage can split more than conversation vs automations.
- **Auto Efficient and Auto Super routing (parked 2026-11-30, owner: focus on Auto Free first).** Plan when picked up: Settings → Models gets a bring-your-own Artificial Analysis key field with the credit line; OSCAR fetches the free model list once a day and matches it to models by name; Super ranks on the intelligence index (falling back to the name-based estimate), Efficient uses AA prices and speed where a provider lists none. Details:
  - Artificial Analysis free API (`/api/v2/language/models/free`, `x-api-key`, 100 requests per 24 h, attribution required; terms forbid sharing credentials, so each user brings their own key, no bundling). Free tier matches models by name/slug only. Owner is getting a key; build on their go.
- **OSCAR grows with you: a sidebar tab of its own (owner idea, 2026-11-30; scheduled in Slice 10 Growth, 2026-12-01, where its data is the lessons and skills OSCAR learns).** Not the Memories page: a place that shows how OSCAR has grown with the owner over time, tied to the companion slice. Look explored: an Obsidian-style 3D graph (`3d-force-graph`, MIT, on three.js) with bloom and particles flowing along links; nodes for memories and topics, links for shared conversations, use in the same reply and corrections; ask-box that lights up the cluster being talked about. Owner preferred the woven-sphere WebGL look over flat canvas. Decide its data with the companion slice.
- **Auto Free engine (proposed 2026-11-30; scheduled in Slice 12).** Today Auto Free orders its checked free models alphabetically (all cost $0; `latency_ms` is never filled), so every message goes to the first Gemini model. Plan: (1) match model to message: light → fastest capable, complex/code/maths → strongest free (size, reasoning, tools); (2) learn time-to-first-token and tokens/s from real turns; (3) back off busy or failing models and use `record_quota`'s requests-left; (4) interleave providers in the fallback chain so one provider's limit costs one attempt; (5) tool-capable models first when tools are offered.
- **A personal waterfall for the owner (2026-11-30).** OSCAR is mostly for the owner's own use: a hand-tuned free waterfall built from the owner's own providers and checked models (Groq, NVIDIA, OpenRouter, Gemini), saved as a `waterfall:{id}` profile, as the default instead of generic Auto Free.
- **First full check run is long** (~25 min with Gemini rate limits): consider spreading checks or capping Gemini per run.
- **ACP agents as providers (owner, 2026-11-30).** Let the router pick an ACP agent (Claude Code, Codex, Gemini CLI, OpenCode…) like a model: OSCAR as an Agent Client Protocol client, JSON-RPC over the agent's stdio, with `session/request_permission` mapped onto Ask/Secure/Full. Files the agent writes into the workspace `outputs/` become artifacts (Slice 07 contract). Verify the current ACP spec and T3 Code's client before building.
- **From Slice 06 (2026-12-01):**
  - **Leaked tool calls:** some free models (NVIDIA mistral-large) write a `propose_automation` call as a JSON code block. Recognise that shape in a finished reply and turn it into the same card, which still needs confirmation.
  - **Run time limit:** the default 120 s stopped a run on one slow free NVIDIA request. Consider a longer default, or falling to a faster model when a run's first request is slow.
  - **Account-event triggers:** "When something changes" covers folders, pages and searches. New mail, a calendar change and a Drive change are not triggers yet.
  - **Google beyond read:** sending mail and creating events (write scopes) wait for an approval design; Drive as a save target lands with Slice 07.
  - **Plugin marketplaces from git:** parked; skills.sh covers skills for now.
- **Connections woven into the product (owner, 2026-12-01), built in Slice 06.** A connection is OSCAR's reach, not a feature page: one Connection object (OAuth identity + MCP servers + scopes + trust) that chat, Files (06), Memory, OSCAR Search, Automations and Chief of Staff all read. In chat, a request OSCAR can't reach yet offers one inline Connect, then answers; `@name` pins it for the turn. Google Drive is a place artifacts can be saved to; memories can be sourced from an email or doc; Search covers Drive and Gmail; Automations trigger on account events. The only page is a quiet Accounts list in Settings (what's connected, what it can do in plain words, revoke). Skills marketplace: skills.sh. Google: the owner's own OAuth client (desktop type, owner as test user), `drive.file` scope; verify whether testing-mode refresh tokens expire (~7 days reported) and design a smooth re-connect.
- **Telegram as OSCAR's second door (owner, 2026-12-01).** Two ways to talk to OSCAR: the app and Telegram (WhatsApp is out: since 15 Jan 2026 Meta bans general-purpose AI assistants on the Business API, and unofficial libraries risk the owner's number). A Telegram bot via long polling works from the PC without a public server; it moves to Cloud Core (15) for always-on. Answers only allow-listed chat IDs. Bot chats are not end-to-end encrypted, so say so. Scheduled in Slice 14a; moves to Cloud Core in 15.
- **Jarvis vision, platform limits (2026-12-01).** Meet notes: listen locally on the owner's device (Granola-style), not a bot (Google is shutting down the Meet Media API). OSCAR speaking in a Meet (headless bot + virtual mic) or in phone calls (own VoIP number): parked. Android: default assistant role + open wake word + foreground service (17). Mac build for Sairaj after all slices.
- **One OSCAR per person (owner, 2026-12-01).** Option A: everyone runs their own OSCAR with private memory; a shared Dawnlight space (meeting notes, projects, decisions) both founders' OSCARs can read and write comes later. The Oracle Cloud Core is the owner's alone for now; Sairaj gets his own only if he wants it after seeing it (his is a Mac).
- **Calls on an assigned SIM (owner, 2026-12-01).** The owner's phone has two numbers. In the app he assigns one SIM to OSCAR and can switch it to the other at any time, and still use that SIM himself. Shape: conditional call forwarding (no answer / busy / unreachable) on the assigned SIM to a SIP/VoIP number that OSCAR answers on Cloud Core (or the PC), so the owner picks up first and OSCAR answers what he misses; switching SIM = the app turns forwarding off on one SIM and on on the other (carrier MMI codes per SIM). Android blocks third-party call audio, which is why forwarding, not an in-phone answer. OSCAR announces itself on every call. Call summaries of the owner's own calls: speakerphone + mic, transcribed locally. Verify Indian carrier forwarding support and charges, SIP number options and per-SIM MMI from an app before building. Checked 2026-12-01 (third-party sources): Jio and Airtel forwarding is free to switch on, and a forwarded call counts as an outgoing call, covered by the owner's unlimited plans only when the destination is a normal Indian number (international, premium and toll numbers are charged; Jio reportedly can't forward to BSNL or to the same Jio number). So OSCAR's answering number must be an Indian virtual/SIP number, which is paid and needs KYC: the one real cost. Scheduled in Slice 17a.
- **Meet: two ways (owner, 2026-12-01).** Main: OSCAR listens locally on the laptop (no bot). Backup when the laptop is off: a headless-browser guest bot on the Oracle VM (fragile: needs admitting, Google may block automation); speaking in Meet comes later.
- **OSCAR's own mail (owner, 2026-12-01).** A dedicated Gmail for OSCAR through the same Google connector: CC OSCAR to track a thread, forward it receipts and newsletters, it signs up for things in its own name. Later a domain address via free routing. Sending to anyone but the owner asks first.
- **Immersive setup = self-hosting (owner, 2026-12-01).** When OSCAR is open-sourced much later, Slice 17's ~15-minute guided setup walks each person through their own phone, Oracle, Google client, mail, Meet and Telegram. Everything is bring-your-own; nothing runs on Dawnlight servers.
- **Classroom help through a second Google account (owner, 2026-12-01).** Sign the owner's college account into OSCAR beside his own, and let OSCAR help with Classroom (coursework, deadlines into briefings). Catches: Google's Classroom MCP server is Developer Preview (needs program membership), and a university Workspace for Education admin may block an unverified outside app (peers' apps sign in with college accounts, so basic sign-in is likely allowed; data scopes are untested: try connecting the college account once Orbit exists). Several Google accounts in one OSCAR are already needed for OSCAR's own mail (14a); Classroom itself is unscheduled. Blocked for now: the Developer Preview needs a Google Workspace email, and Dawnlight's mail is on Zoho (checked 2026-12-01). The college account still connects as a second Google account for its Gmail and Calendar, since college mail matters too (owner); whether its admin allows those scopes is the open test.
- **OSCAR manages the phone's notifications (owner, 2026-12-01).** On Android, OSCAR reads incoming notifications (with the owner's permission), sorts and summarises them, silences noise, surfaces what matters, and can act on them (reply, dismiss). Android supports this through a notification listener the user turns on in settings; iOS does not allow it. Natural home: Slice 17a (Android powers), but unscheduled until the owner reopens the roadmap.
- **Orbit leftovers (Slice 06, 2026-12-01).**
  - **Connect card for every connector:** picking an unconnected sign-in connector (Notion, GitHub, Figma, Canva, Linear) in chat shows the card; an address-only one (Hugging Face, Context7) or a local program (Obsidian, arXiv) is not offered from chat yet and is added in Orbit.
  - **A local server's tools before its first start:** an idle program is one line from its catalog summary; its tools (and the approved-tools check) arrive on the first pick. Caching the last tool list would let `@name` load them without a start.
  - **`tests/desktop-mcp.cjs`** is the old live suite (Knowledge graph, Settings → Accounts). Rewrite it for Orbit, or retire it.
  - **Context7 and Canva marks:** Simple Icons has neither; Context7 shows Upstash's mark, Canva a monogram.
  - **Orbit's third ring (Growth)** stays Slice 10.

## Slice 08: local folders as "Add folder"
- Files (the filesystem MCP server, `filesystem` in `catalog.rs`) stays as an engine but is hidden from Orbit since 2026-12-01. Obsidian still runs on it, and an automation or connection that already uses it keeps working.
- Work mode brings local folders back in the composer as "Add folder" (the pattern Claude, Cowork and Codex use): pick a folder for this work, not a connector in a list.

## Slice 07 leftovers (2026-12-02)
- **Making tools in automations:** `make_deck`, `make_document` and `run_code` are offered in chat only. An automation that makes a weekly report needs them, plus a rule for where its versions show.
- **A user per run inside the box:** every run uses the same unprivileged user. A fresh user per run would keep runs from seeing each other's leftovers by design rather than by cleanup.
- **The arm64 box on real hardware:** it builds (506 MB, about 36 min from cold under emulation) and its tools pass a smoke test under qemu. The WSL import and the app driving it on a Windows-on-ARM machine are still untried. Do that once one is at hand (Slice 17b's setup is the natural place).
- **`oscar-run`'s timeout exit code:** a timeout is read from the group kill today. A distinct exit code from `oscar-run` would be plainer.
- **A card under a revising reply:** "Change slide 2" makes v2, but the card only updates under the reply that first made the deck. A small "v2" card under the revising reply would show where the change happened.
- **Box move progress on a fast drive:** the bar can end a tick short (1.9 of 2.5 GB) when the snapshot copies faster than one 700 ms tick. A last tick at the end of the move would show it full before the result.
- **Maths in Typst PDFs:** a document with LaTeX maths renders it as LaTeX only when tex is asked for. Its Typst PDF shows the maths as plain text. Translate simple `$..$` maths to Typst's, or send maths-heavy docs through LaTeX.
- **Content checks for made things:** the wizards check layout, not what was asked. A "one-page" doc can be 2 pages, and an asked-for worked example can be missing. Report the page count against a stated length, and let the model see it as a problem to fix.
- **Waterfall during live making runs:** a free model's quota can run out mid-run. Auto Free could move to the next free tool-capable model instead of waiting (Slice 12's engine).

## Made library follow-ups (2026-12-02)
- **Topic folders in Made** wait for Slice 08 Projects: the `project` field on each made thing is there and empty.
- **Old LaTeX notes have no PDF** (early runs kept only the `.tex`). A one-off "render the missing PDF" in the box would give them real covers.
- **Runs that made no image or text** would show an empty page; give them a file-type cover if that ever happens.

## A small polish model for made things (owner, 2026-12-02)
- A small edge model (local or a cheap free one) whose only job is making decks, docs and sheets look better: it takes what the chat model wrote plus the rendered pages, and fixes layout, hierarchy, spacing, slide balance and wording density without changing the facts. The chat model decides *what*; the polish model decides *how it looks*.
- Fits the Runner: one more pass after the wizard renders, before the card shows. Checks against the rendered previews, not just the source. Pick the model from live sources when it's scheduled (vision-capable small models, run locally or free). Unscheduled.

## Slice 08 leftovers (2026-12-02)
- **Box runs don't carry deletions back:** a command in the OSCAR Box works on a copy; new and changed files come back, deleted ones don't. Natively (Full access) deletions are seen and recorded. Carrying them back needs a list of what went in.
- **Heavy folders stay out of the box copy** (`.git`, `node_modules`, `target`, `.venv`, `venv`, `__pycache__`). A command that needs them (a build that reads `node_modules`) works only under Full access for now. A cached per-project copy inside the box would fix it.
- **Binary changes have no diff:** Changes lists them with no lines. A size line, or an image before/after, would say more.
- **Undo a change:** Changes keeps each file's before, so "Put this back" is one write away. Not built; ask first, since it overwrites.
- **The Browser tab doesn't let OSCAR drive it** (11b). It reads a page only when the owner presses Ask OSCAR. Framing refusals are fixed (it's a native webview now). Still open: square corners on the page; the trace card hides on the Browser tab; the browser keeps its own cookies with no "clear site data" yet.
- **The folded rail clips its Usage reading** ("$0.00 today") at 1280×720 (seen in the Slice 08 browser shots).
- **Creations on project rename:** made things filed by project keep the old project name in their Creations path until they are made again.
- **Folded dots cap at 8,** like the ring; projects past 8 are reached through the list or Ctrl+K.
- **Home's composer waits while a project reply streams** (one turn at a time, as before). Parallel turns per chat belong with 11a.
- **Folder skills show on the Skills page only while their chat is open,** because they come with the open chat's work folder.

## Slice 12 Hardening: token efficiency (owner, 2026-12-03)
Scheduled in **Slice 12 Hardening** (run 11a + 11b + 12). The owner's words: "find methods to prevent this stupid ass token consumption".

**Why.** Every turn re-sends the system prompt, the whole tool list, recalled memories and the conversation.

Measured on the owner's own tools (token counts only, 2026-12-03):
- **Codex chats with no project** (planning, drive clean-up): about 1.8M input per message, from about 8.5 model calls at about 210K context each, against about 4.6K output.
- **The DeepSeek harness:** about 82K of tool definitions on every request.
- **Overall:** output is under 1% of tokens. The waste is context sent over and over.
- **Groq's free tier:** 8K TPM and 200K TPD per model.

**Target for OSCAR as a PA:** about 15K context per call, 1–3 calls per message. That's about 70–90M input a month at about 60 messages a day, versus 1.8M per message today in a coding agent.

**Methods, roughly in order of payoff:**
1. **Measure first.** Log tokens per call, split into system / tools / memories / history / new input / output, plus the cached share. Show it in Usage per turn. Nothing else gets tuned without this.
2. **A stable, cacheable prefix.** Order the request so the fixed parts come first:
   - system prompt and tools first, byte-identical between calls;
   - then slow-changing data (date to the day, profile);
   - then recalled memories;
   - then history and the new message last.
   No timestamps, random IDs or reordered tools inside the prefix. Read each provider's cache report (Groq `prompt_tokens_details.cached_tokens`, Gemini `cached_content_token_count`, OpenRouter/Cloudflare session affinity) and show the hit rate.
3. **Lazy tools.** Send only a small core set, plus one `find_tool` (or tool groups chosen by the Decision Model). Full schemas load only when a tool is picked. Keep schemas short, with no essays in descriptions.
4. **Relevant memories only.** Top-k recall with a token budget, no dumping the profile, and summaries instead of raw notes.
5. **History compaction.** Keep the last few turns verbatim and roll older ones into a running summary. Compaction stays invisible (LRA). Tool outputs get trimmed after use: keep the result's gist, not the raw page or file.
6. **Model tiers.**
   - Background work (memory extraction, titles, mail triage, routing) on the smallest model, in one batched call after the turn.
   - Everyday chat on a mid model.
   - Hard work on a big one, only when the Decision Model asks for it.
7. **Fewer steps per message.** Plan once, then act. Stop agent loops that re-read the same context. Cap steps per message, with a visible "continue?".
8. **Budget guards.**
   - A per-message token ceiling and a daily budget per provider, read from the provider's real limits.
   - Warn before a call that would blow the TPM.
   - Pre-count tokens locally so a doomed request is never sent.
9. **Output thrift.** No restating the question and no reasoning echoed in the answer. Low reasoning effort by default, raised only for hard tasks.
10. **Local quantised models (Unsloth GGUFs).** Run small models locally through llama.cpp from Unsloth's GGUF quants (Dynamic Q4/Q3), behind the custom endpoint (loopback is allowed since Slice 08), as a free "Local" tier for background jobs and as a fallback when the free cloud pools run out.
   - **Candidates:**
     - small dense models;
     - well-scored distilled small models on Hugging Face (distilled from Qwen and others). Check the scores on OSCAR's own evals, not just model cards;
     - MoEs such as Inkling 2 Mini, whose few active parameters may run acceptably on 8 GB with expert offload to RAM, if an Unsloth GGUF exists. Measure it, don't assume.
   - **Measure** tokens/s, first-token time and VRAM on the owner's RTX 5060 8 GB.
11. **Later:** small local adapters take over the background jobs (next section).

**Also in Hardening (owner, 2026-12-03):** the root causes behind free-limit hits and slow turns (a 74 s reply on GPT OSS 120B for a one-line message; qwen3.8-27b TPM/TPD hit with a fixed model). Slice 08 part D adds the per-turn trace log and an honest limit card. Hardening uses those traces to fix the causes.
**Before scheduling the local-model work:** hear the owner's **ReVal**, a small-model solution he built with Codex.

**Done means:** a Usage view that shows tokens per message by part and the cache hit rate, and a typical PA message under about 20K input on a cold cache.

### Research findings (2026-12-04)
Desk research only: no code changed, no live calls. Claims are the sources' own unless marked. "Free OAI-compat" = usable on a free-tier OpenAI-compatible API.

**What OSCAR does today** (read from `oscar-core`):
- `turn/prompt.rs:52` puts `Now: … HH:MM` in the first system message, so the whole prefix changes every minute. `personal::compose(…, &message)` also varies per message. No cross-turn cache hit is possible.
- Messages are `[system, system(evidence JSON: memory + work + earlier + history), user]`. History is re-retrieved and re-packed every turn, not appended, so it can't be cached either.
- `context.rs` fills the budget (default 16K): memory gets 1/3, work 1/10, earlier 1/6 and history 1/2, from 120 memory candidates, 24 recent messages and 40 latest extracts. A "hi" pays close to the full budget (estimate, NOT VERIFIED).
- `harness::offered` builds the tool list by regex gates, then adds skills and the MCP offer, which depends on the ask. The order and set change per message.
- The tool loop (4 steps, 12 in a work folder) re-sends everything plus every raw tool result at each step.
- The providers send no cache hints (`prompt_cache_key`, `session_id`, `x-session-affinity`) and don't read `cached_tokens`.
- Good already: source-checked episode summaries (`compact.rs`), lazy MCP via `more_tools`, `trace::part` token split.

**State of the art, by payoff for OSCAR:**

| # | Method | Source (date) | Claimed saving / quality cost | Free OAI-compat? | Code licence |
|---|---|---|---|---|---|
| 1 | Provider prefix caching | [Groq](https://console.groq.com/docs/prompt-caching) (undated; [GPT-OSS post](https://groq.com/blog/gpt-oss-improvements-prompt-caching-and-lower-pricing)) | 50% off cached input. **Cached tokens don't count toward rate limits** (subtracted after processing). Only `gpt-oss-20b/120b/safeguard-20b`. Expires after 2 h unused. | Yes, automatic; plan tier not stated | n/a |
| | | [Gemini](https://ai.google.dev/gemini-api/docs/caching) (live 12-04) | Implicit, on by default for 2.5+. Minimum 2,048 tokens (2.5) or 4,096 (3/4). 90–95% off. **Cached tokens count 1:1 toward TPM.** | Yes; free-tier pricing snapshots conflict | n/a |
| | | [OpenAI](https://developers.openai.com/api/docs/guides/prompt-caching) | From 1,024 tokens; `prompt_cache_key` routes requests to the same machine | Pattern only | n/a |
| | | [OpenRouter](https://openrouter.ai/docs/guides/features/prompt-caching) | Sticky routing for 60 min via `session_id` (else `prompt_cache_key`). Off with a manual `provider.order`. | Yes | n/a |
| | | [Cloudflare Workers AI](https://developers.cloudflare.com/workers-ai/features/prompt-caching) ([2026-03-19](https://developers.cloudflare.com/changelog/post/2026-03-19-kimi-k2-5-workers-ai/)) | `x-session-affinity` header pins the instance; exact prefix match; discounted | Yes | n/a |
| 2 | Observation masking (drop old tool outputs, keep a stub) | [Complexity Trap, JetBrains](https://arxiv.org/abs/2508.21433) (2025-08, NeurIPS-W) | More than halves cost. Equal to or better than LLM summarisation; tool outputs were about 84% of tokens. A hybrid saves 7–11% more. | Yes, client-side | n/a (idea) |
| | | [Anthropic context editing](https://platform.claude.com/docs/en/build-with-claude/context-editing) ([2025-09](https://www.anthropic.com/news/context-management)) | `clear_tool_uses`: keep the last N tool results. +29% task score alone, +39% with the memory tool (Anthropic's eval). | The idea ports; the API is Claude-only | n/a |
| | | Claude Code microcompact ([3rd-party analysis](https://finisky.github.io/en/claude-code-context-compaction), not official) | Clears old file/shell/web results once the cache is cold (about 60 min idle), keeps the last few | Idea ports | n/a |
| 3 | Lazy tools / tool search | [Anthropic tool search](https://platform.claude.com/docs/en/agents-and-tools/tool-use/tool-search-tool), [eng. post](https://anthropic.com/engineering/advanced-tool-use) (2025-11) | About 134K to 5K tool tokens (−85%, internal). Keep 3–5 tools always loaded. Costs one extra search step. | Idea ports (OSCAR has `more_tools`) | n/a |
| | | [MCP client best practices, spec 2026-07-28](https://modelcontextprotocol.io/docs/2026-07-28/develop/clients/client-best-practices.md) | "Progressive discovery": fetch `tools/list` but defer adding it to context; a `search_tools` meta-tool | Yes | spec |
| | | [RAG-MCP](https://arxiv.org/abs/2505.03275) (2025-05) | Over 50% fewer prompt tokens; tool choice 13.6% to 43.1%. A reimplementation saw about 30%. | Yes (embedding retrieval) | paper |
| 4 | Selective memory instead of full history | [Mem0](https://arxiv.org/abs/2504.19413) (2025-04) | Over 90% tokens and 91% p95 latency vs full context. The baseline is generous: retrieval only, not extraction. | Yes | Apache-2.0 (mem0 repo) |
| | | [A-MEM](https://arxiv.org/abs/2502.12110) (2025-02, v9) | About 1.2–2.5K tokens per query vs about 16.9K (LoCoMo/MemGPT), self-reported | Yes | paper code |
| | | [Zep](https://arxiv.org/abs/2501.13956) (2025-01) | LongMemEval 71.2% vs 60.2% full context; −90% latency (vendor) | Yes | Graphiti Apache-2.0 |
| | | [Memory vs long context](https://arxiv.org/abs/2603.04814) (2026-03) | Long context recalls better. Memory gets cheaper after about 10 turns at 100K, even with caching. | — | — |
| | | [Letta sleep-time](https://arxiv.org/abs/2504.13171) (2025-04), [docs](https://docs.letta.com/guides/agents/architectures/sleeptime/index.md) | About 5× less test-time compute when memory is reorganised between turns. Running it every turn is expensive: every 5–10 turns. | Yes | Apache-2.0 |
| 5 | History compaction | [OpenCode](https://opencode.ai/docs/compaction.md) (v2 docs 2026) | Summary by the session model or a separate `compaction.model`, written ahead of time. v1 pruned tool outputs over a 40K protected window; v2 doesn't prune yet. | Yes | MIT |
| | | Codex ([compaction API](https://developers.openai.com/api/docs/guides/compaction); [3rd-party analysis](https://codex.danielvaughan.com/2026/04/14/context-compaction-deep-dive-codex-cli-claude-code-opencode/)) | Compacts at about 90% of the window. Encrypted `/responses/compact` on OpenAI, local summary otherwise. A late trigger is why it carries about 210K per call. | Local path only | Apache-2.0 |
| | | [ACON](https://arxiv.org/abs/2510.00615) (ICML 2026) | −26–54% peak tokens with better success. Compressor guidelines are optimised, then **distilled into small models.** | Yes | paper |
| 6 | Prompt compression | [LLMLingua-2](https://arxiv.org/abs/2403.12968) (2024-03) | 2–5× compression, 1.6–2.9× faster end to end. BERT-size token classifier. | Yes (runs locally) | **MIT** |
| | | [Selective Context](https://arxiv.org/abs/2304.12102) (2023) | About 50% with comparable quality (secondary source) | Yes | — |
| | | [Gist tokens](https://arxiv.org/abs/2304.08467) (NeurIPS 2023) | Up to 26×, but needs a model fine-tuned on gist masks | **No** (needs model internals) | — |
| 7 | Routing and cascades | [RouteLLM](https://arxiv.org/abs/2406.18665) (2024-06) | −85% cost on MT-Bench at 95% of GPT-4 quality; weaker when the query mix shifts | Yes | **Apache-2.0** |
| | | [FrugalGPT](https://arxiv.org/abs/2305.05176) (2023-05) | Cascade with a stop scorer: up to −98% (headline) | Yes | — |
| | | [Arch-Router 1.5B](https://huggingface.co/katanemo/Arch-Router-1.5B) (2025-06) | Local 1.5B router to domain-action labels; GGUF exists | Yes (local) | katanemo-research (check terms) |
| 8 | 2026 work to watch | Folding/forgetting: [Folio](https://arxiv.org/abs/2611.16627), [Agent-Controlled Forgetting](https://arxiv.org/abs/2610.10590), [CompAct-Bench](https://arxiv.org/abs/2611.25673), [when compaction hurts](https://arxiv.org/abs/2610.08722) | Claims NOT VERIFIED (titles only). The theme is *reversible* compaction: fold, keep a handle, re-expand. | — | — |

Speculative decoding and cascades run on the server side. A free API can't use them, so they're skipped.

**OSCAR-specific methods, ranked** (savings are estimates, NOT VERIFIED; each one is measured before it's kept):

1. **Cache-shaped request, with hints.**
   - **What:**
     - Move `Now: HH:MM` and the message-dependent style layers out of the system prompt into a short tail block before the user message. Only the date stays up front.
     - Sort tools into a fixed core first (`recall`, `change_memory`, `search_web`), then stable group order, then the per-turn extras.
     - Send `prompt_cache_key` / `session_id` = chat id on OpenRouter and OpenAI-style providers, and `x-session-affinity` on Cloudflare.
     - Read `cached_tokens` into Usage.
   - **Saves:** the system prompt and tools (about 3–5K) on steps 2–4 of every tool loop, and across turns within 2 h on Groq gpt-oss. On Groq these tokens also **stop eating the 8K TPM**, which matters more there than the 50% price.
   - **Risk:** a moved timestamp gives worse time answers. Test "what time is it" / "what day" fixtures.
   - **Measure:** cached share per call (live, once per slice), against today's baseline of 0.
2. **The Decision Model sets the budget and the tool groups.**
   - **What:** `routing::decide` returns `budget: tiny | normal | deep` (for example 3K / 8K / 16K) and `groups` (memory, web, files, making, automation, connectors).
   - **How:** the Packer stops at the tier instead of filling to `input_tokens`. Unpicked groups come in through one `find_tool` (`more_tools` generalised).
   - **Saves:** most on chit-chat and short asks, probably the majority of PA messages: around 16K down to 3–5K.
   - **Risk:** under-recall on a terse message that needed context. The fallback is the `recall` tool, which already exists.
   - **Measure:** run the hard recall test and a 30-message replay fixture. Compare tokens by `trace::part`, and check recall and tool choice don't regress.
3. **Memory gists by ID, with a relevance floor.**
   - **What:** send memories as one-line gists (`[#45] manager: Dev`), and admit only those above a score floor instead of filling a budget/3 share.
   - **What else:** cap `latest_extracts(40)`, which today is added regardless of the query. The full text and the source are one `recall(id)` away. That keeps the memory source-linked and correctable, as LRA requires.
   - **Saves:** about 30–60% of the memory and earlier parts.
   - **Risk:** a gist loses a qualifier ("no longer true", dates). Keep those flags in the gist format.
   - **Measure:** the memories + other_evidence parts, and the recall test pass rate.
4. **Append-only conversation tail.**
   - **What:** send the last K turns as real chat messages that only grow, and move retrieved older turns into the volatile evidence block placed after them. Today the whole history is a re-packed JSON blob.
   - **Roll the window only at episode boundaries,** when `summarise_oldest` runs, so the prefix stays byte-stable turn to turn.
   - **Saves:** with item 1, cross-turn cache hits on history in a live chat.
   - **Risk:** the cache only pays on Groq gpt-oss (TPM) and OpenRouter/Cloudflare (price). On Gemini the tokens still count toward TPM.
   - **Measure:** cached share on turn 2+ of a replayed chat.
5. **Mask tool observations in the loop.**
   - **What:** after the model has used a tool result, replace results older than the last two steps with a gist and a handle (`[read_file result #3: 412 lines, gist…; re-read to see]`). Per Complexity Trap and Anthropic's `clear_tool_uses`.
   - **Where it matters:** the 12-step work-folder loop.
   - **Saves:** about 50% on long tool loops (per the paper). Little on 1-step PA turns.
   - **Risk:** masking rewrites earlier messages, which breaks the cache from that point. So mask in blocks (every few steps), not every step. Re-reads cost a step.
   - **Measure:** tokens per work-folder task and task success on fixture folders.
6. **A local small model as the background worker and router.**
   - **What:** run `ask` jobs (episode summaries, memory extraction, titles) and an optional learned Decision on a llama.cpp GGUF behind the custom endpoint.
   - **Candidates:** Qwen-class 1.5–4B, or Arch-Router-1.5B for routing once its licence is checked.
   - **Reuse:** the `compact.rs` identifier check already catches dropped or invented ids. ACON shows compressors distilled into small models hold up.
   - **Saves:** all background calls off the cloud TPD (Groq's 200K/day).
   - **Risk:** VRAM contention on 8 GB, and summary quality. It ties into the adapters draft below and the owner's ReVal.
   - **Measure:** the share of cloud tokens that are background, and the summary check failure rate.
7. **Compress bulky evidence locally** (web pages, document passages).
   - **What:** use LLMLingua-2 (MIT, BERT-size, exportable to ONNX for Rust), with the `compact.rs` identifier restoration as a guard so numbers and ids survive.
   - **Saves:** 2–5× on the research and documents parts.
   - **Risk:** a Python/ONNX dependency, and paraphrase-free deletions that read badly. Lowest priority: do it only if items 1–5 leave research as the biggest part.

**Baseline to beat:** before any change, replay a fixed 30-message fixture set (chit-chat, recall, web, files, making) offline. Record `trace::part` per message, plus one live run for cached share. Every method reports a delta against that table and the recall and tool-choice fixtures.

**Owner idea: universal caching (2026-12-04), to discuss in 12.** OSCAR can't cache a provider's compute; only the provider's own prompt cache cuts billed tokens and rate limits. What OSCAR *can* make universal:
- **One cache-friendly request layout** for every provider. Any provider with automatic prefix caching then hits without per-provider work: OpenAI, DeepSeek, Gemini implicit, and Groq gpt-oss.
- **A local response cache:** exact, plus semantic with a strict threshold, for repeated background jobs (checks, classifications, summaries of unchanged items). Never for live chat answers.
- **Cached preparation:** gists, summaries and tool-group picks are computed once and stored, so they aren't rebuilt every call.
- **Real KV-cache reuse for local models:** llama.cpp prompt cache and slot save/restore for the per-mode prefixes.

## Slice 12 Hardening: provider and model management (owner, 2026-12-04)

The owner calls it "a bit of a mess". On the night of 12-03/04, fixes piled up one after another and each one broke the next thing. Rework it as one design instead of more patches:

- **One state model per model:** on/off (the owner's choice), free or paid here, checked, answering, failing (and why), resting. Every screen reads the same state, so a switch never contradicts the section it sits in.
- **Error classification:** what counts as key-level, model-level or billing-level, per provider. A model-scoped 403 once set a whole relay key aside for 30 days. Use a table of real error wordings, with fixtures.
- **Free vs paid:** one rule per provider: the listed price, the owner's "Never bills my free key", and name markers (`:free`, `free/`). Relays mix free and paid models.
- **Bulk actions:** switch-all, restore picks and undo. Record changes to `enabled` so a lost set of picks can be recovered (12-04: everything switched off, no log, picks partly restored from a 12-03 backup).
- **Checks:** what gets checked, when, and how it explains a skip. A reasoned per-provider schedule instead of "Check again" at three levels.
- **Large catalogs:** relays list 400+ models. Search, state filters and sorting that stay quick, and a sensible default set switched on.
- **Tests:** a realistic mock (hundreds of models, every check outcome) and a desktop test of the Models and Providers pages on a copy of real data, run before any merge that touches them.

**Done means:** the owner can add a relay key, see within one check which of its models work on his free key, switch a set on or off without surprises, and nothing parks a good key.

## Draft: OSCAR's own small model with task adapters (owner, 2026-12-03)
**Status: DRAFT for discussion. Nothing is decided.** The owner and the planner will write the spec sheet together first. Model facts below were checked on 2026-12-03 and must be checked again when this is scheduled.

**Idea.** One small open base model runs on the owner's laptop GPU (RTX 5060 Laptop, 8 GB VRAM), with several small LoRA adapters, one per OSCAR job. The base stays loaded, and an adapter is swapped in per call (milliseconds, a few MB each). It does the frequent, narrow work that now burns cloud tokens, and big cloud models are kept for real thinking.

### Jobs for adapters (candidates)
| Adapter | Job | Why local wins |
|---|---|---|
| `route` | Decision Model: kind of work, which tools, which tier | Runs every message; tiny output |
| `recall` | Pick relevant memories, rewrite the query | Runs every message |
| `remember` | Extract, merge and correct source-linked memories after a turn | Background; private data never leaves the PC |
| `compact` | Summarise old history and trim tool outputs | Background; big inputs, short outputs |
| `triage` | Mail and notification sorting, priority, draft-or-not (Slice 14a) | High volume, private |
| `title` | Chat titles, Made-thing names and filing | Trivial, frequent |
| `polish` | Layout fixes for decks and docs (see "A small polish model") | Needs a vision base; maybe later |
| `voice` | OSCAR's tone for short replies (Slice 09) | Personality without a big model |

### Base model: what fits in 8 GB
- **Training on 8 GB means a dense model of about 2–9B in 4-bit (QLoRA)** with short sequences (1–2K) and batch 1 plus gradient accumulation.
  - Unsloth officially supports RTX 50-series (Blackwell) cards.
  - A secondary guide puts 8B QLoRA at about the 8 GB edge. 3–4B is comfortable.
- **The big "small" MoEs don't fit for training here:**
  - Inkling 2 Mini is 26.4B total / 3.4B active, Apache-2.0, about 20 GB checkpoint.
  - Nemotron 3 Nano is about 31.6B total / 3.2–3.6B active, NVIDIA Open Model License; its LoRA recipes list 1–2 × 80 GB GPUs.
  - Both are fast at inference *because* few parameters are active, but all experts still have to be in memory. On 8 GB that means CPU offload, which is slow. Use them through a cloud API, or on ZeroBook (Slice 18) with more memory.
- **Candidates to check when scheduled:**
  - **Qwen3.5 small** (0.8B / 2B / 4B / 9B, with base versions). I found no official Qwen 3.8 small sizes; "Qwen3.8-4B" on Hugging Face is a community fine-tune.
  - **Gemma 4 small sizes**, if any (not checked).
  - **Nemotron dense small models**, if any (not checked).
  - **Inkling 2 Mini**, only if a smaller dense sibling appears.
- **Also consider:** high-scoring small distilled models on Hugging Face (distilled from Qwen and other big models) as the base. Check the licence, the base it came from and the eval scores on OSCAR's own tasks. Unsloth GGUFs are the serving format for inference.
- **Leaning:** a 4B dense base for training on the laptop, with a 9B tried at the edge. Pick by measured quality on OSCAR's own evals, not leaderboards.

### Data
- **Source:** OSCAR's own traffic, with consent. Big-model answers to real `route` / `remember` / `compact` jobs become training pairs (distillation). Plus hand-checked fixes from the owner (memory corrections are perfect labels).
- **Privacy:** data stays on the PC. Redact keys and tokens. Every example is source-linked so a Forget removes it from future training sets (LRA).
- **Size per adapter:** a few hundred to a few thousand examples. The narrow jobs need little.
- **A held-out eval per adapter**, built before training.

### Training
- Unsloth QLoRA (or PEFT) on Windows via WSL2 or the OSCAR Box with GPU passthrough. Check that CUDA in WSL works with the box before promising it.
- LoRA rank 8–32 on the attention and MLP projections; 1–3 epochs; save adapters only.
- Track VRAM, time per adapter and loss. Respect the disk rule: checkpoints go in a size-capped folder, and old ones get pruned.
- Optional later: a small RL / preference pass for `route` (reward = the big model agreed and the turn succeeded).

### Serving
- **llama.cpp or vLLM with multi-LoRA** (a check is needed for which runs well on Windows with 8 GB): the base in 4-bit (Q4_K_M or similar), adapters hot-swapped per request, behind OSCAR's existing OpenAI-compatible custom endpoint (Slice 08 already allows loopback for owner-made endpoints).
- **The router treats it as a provider tier,** "Local", with free cost and private data. It falls back to cloud when the GPU is busy (games, renders) or the adapter's confidence is low.
- **VRAM sharing:** unload after idle, using the Dawnroom-style VRAM timer idea, and never fight the owner's apps for the GPU.

### Success numbers (to agree in the spec sheet)
- **Quality:** each adapter ≥ 95% agreement with the big model on its eval (`route`, `title`, `triage`); `remember` precision ≥ 0.9 with zero invented facts.
- **Speed:** first token < 300 ms, `route` total < 500 ms.
- **Cost:** cloud tokens per message down ≥ 50% versus the Slice 12 baseline.
- **Footprint:** ≤ 6 GB VRAM while loaded, and zero after idle.

### Open questions for the spec sheet
1. Which jobs first? Planner's pick: `route` + `title` + `compact`, because they're the cheapest to label.
2. Laptop only, or also ZeroBook (bigger MoE bases become possible)?
3. Licence limits on the base (Apache-2.0 vs custom model licences) for a future release.
4. Is vision needed (`polish`), which changes the base choice?
5. Windows-native serving vs inside the OSCAR Box.
6. How often to retrain, and who approves an adapter update. Never silently: show the eval delta.
7. Which slice owns it: 18 (local models) or earlier, right after 12's measuring.

Sources checked 2026-12-03: Inkling 2 Mini (letsdatascience.com, openrouter.ai), Nemotron 3 Nano technical report and Megatron Bridge docs (research.nvidia.com, docs.nvidia.com), Unsloth Blackwell docs (unsloth.ai), Qwen3.5/3.8 releases (github.com/QwenLM, huggingface.co).

## Senses: supporters around the frontier model (owner's idea, 2026-12-03)
**Parked until OSCAR is finished.** It's an idea, not a plan.

**The idea.** Small, specialised local models that are *supporters*, not answerers. They never do the task. Each one emits a judgment (a score, a ranking or a choice) that decides what reaches the frontier model and whether it's needed at all. Code records what happened. Senses judge what matters. The frontier model (the brain) sees only what's left.

**Not a cascade or router.** Those hand the task to a smaller model. Senses never answer.

**Not new on their own, new together.** Single senses have cousins (RAG rerankers, guard classifiers, verifiers). What's new:
- one standard supporter layer in the harness;
- revalidation as a first-class sense;
- a common interface any harness can plug supporters into, as MCP did for tools. Name, if it goes public: **Sense Protocol**.

**Evidence so far.** The owner's ReVal-E (revalidation: reuse, check or abstain):
- Replacing a hosted routing call: 60.8% less input; about 27 ms local, against about 60 ms for a prompted router.
- In coding, the harness rules did most of the work, and E's extra gain was unproven.

**Senses for OSCAR (candidates):**
- personality: a small voice model answers light messages alone, and the big model gets a short prompt plus only the personal context it needs;
- routing (replace the hosted `decide` call in `turn/intake.rs`);
- tool choice;
- context and memory selection;
- memory revalidation (is it still true?);
- automations and briefings (did anything change? if not, skip the run);
- mail and notification triage;
- fresh-or-stale for cached pages;
- progress (looping?);
- quick intent for voice and Telegram.

**When.** After OSCAR is finished, as a comparison:
- the current, traditional OSCAR is the baseline;
- the same real PA tasks are run both ways;
- measured from the trace log: tokens per correctly finished task, calls per message, latency and limit hits.

Claim a new architecture only if Senses wins clearly.

## Slice 09 + 10 leftovers (2026-12-04)

- **Model-phrased initiatives:** let a free model word the unprompted message from the same signal, keeping the rule-based "why".
- **More initiative sources:** mail, calendar and connectors (14a), once those exist. The engine takes any `Signal`.
- **Fusion and Shell views of the hologram** (prototype A and C): Reach and Tricks as rings around the mind.
- **A motion-feel setting** (springy, crisp) if the owner wants a choice; the module already takes tokens.
- **Remember where the floating Orb was left.**
