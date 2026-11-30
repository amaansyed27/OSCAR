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
- **Auto Free engine (proposed 2026-11-30).** Today Auto Free orders its checked free models alphabetically (all cost $0; `latency_ms` is never filled), so every message goes to the first Gemini model. Plan: (1) match model to message: light → fastest capable, complex/code/maths → strongest free (size, reasoning, tools); (2) learn time-to-first-token and tokens/s from real turns; (3) back off busy or failing models and use `record_quota`'s requests-left; (4) interleave providers in the fallback chain so one provider's limit costs one attempt; (5) tool-capable models first when tools are offered.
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
