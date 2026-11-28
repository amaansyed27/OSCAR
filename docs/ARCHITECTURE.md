# Architecture

OSCAR v0.5 is two parts: a Rust core that knows nothing about windows, and a thin desktop shell around a Svelte app.

```
crates/oscar-core     the core: conversation, memory, providers, routing, tools
src-tauri             the desktop shell: one window, one command, one event stream
app                   the interface: Svelte 5 and TypeScript, built by Vite into dist/
tests                 desktop tests (the core's own tests live in crates/oscar-core/tests)
```

## The contract

The window talks to the core through one Tauri command and one event stream.

- **Actions.** `invoke("oscar", { action, arg })`. `Action::decode` turns the pair into a typed `Action` (`crates/oscar-core/src/action.rs`) or refuses it. `app/src/lib/types.ts` mirrors every action with its argument and result type.
- **Events.** The core emits `oscar:event` with a tagged `Event` (`event.rs`): `submitted`, `stream-start`, `delta`, `revise`, `activity`, `complete`, `memory`, `maintenance-error`, `checking`.
- **Links.** `open_link` opens http(s) links in the system browser. Nothing else leaves the window.
- **Pages.** The `mcpapp` scheme (`http://mcpapp.localhost`) serves untrusted HTML to sandboxed frames: `/page` for an MCP App's page, `/preview` for a saved HTML canvas version. See [Untrusted pages](#untrusted-pages).

`app/src/lib/bridge.ts` picks the desktop bridge inside the window. In a development browser it uses `mock.ts`, a stand-in that can be put into any state with `?scene=` (`chat`, `empty`, `streaming`, `long`, `error`, `limited`, `nokey`) for design work and screenshots. Release builds contain only the desktop bridge.

## A turn

`crates/oscar-core/src/turn/` runs each message through fixed stages:

1. **Intake.** Store the owner's message as pending; a retry reuses the same message.
2. **Decide.** Choose models (`providers/routing.rs`), whether to search, and the reasoning level.
3. **Gather.** Documents, images (through a vision helper when the chat model can't see), and web research.
4. **Assemble** (`prompt.rs`). A short identity prompt with the local date, the owner's personalization, and evidence packed by `context.rs` into the owner's context budget.
5. **Generate** (`generate.rs`, `harness.rs`). Stream from the model. Models with tool calling get a bounded loop: at most 4 steps and 8 calls, each result capped at 1,800 tokens. Built-in tools are `recall`, `change_memory`, `search_web`, `read_document` and `look_at`; MCP tools and skills join them (`offer.rs` picks which go out within a token budget, with `more_tools` to load another server). Models without tools get the same evidence up front.
6. **Persist** (`persist.rs`). Save the reply, its details (activity, sources, usage) and which memories it saw. Queue the turn for learning.

The personalisation section (`personal.rs`) is composed in layers, highest first: the current message, per-area instructions, global instructions, characteristics (warmth, emoji, headers, length, reading level), base style, and the visuals setting (more, default, less, off). It shapes style only; it never changes tools, permissions or safety rules. The reply's "why" view lists the layers that applied.

## Memory

See [LRA.md](LRA.md). In short: original messages are never rewritten; memories point at the exact words that state them; forgetting hides those words everywhere OSCAR reads; background learning and compaction run on approved free providers only. Recall searches words and, where the local Model2Vec embedder (potion-base-8M) is present, vectors in sqlite-vec (`embed.rs`, `index.rs`, `store/vectors.rs`); without it, recall falls back to words.

## Tools, skills and permissions

- **MCP servers** (`mcp.rs`, on the official rmcp SDK) run over stdio or HTTP. A server's names, descriptions and hints are its own claims: a changed tool description holds the server until the owner trusts it again.
- **Skills** (`skills.rs`) are folders with a `SKILL.md`. The model sees names and descriptions; a body loads when picked; scripts run only through the gate. **Plugins** (`plugins.rs`) in the Claude Code shape contribute skills and MCP servers only; hooks, commands, agents and native code are refused.
- **Permissions** (`permission.rs`) are a pure decision over the owner's mode (Ask, Secure, Full) and rules. The model, the router and tool output have no input, so none of them can grant anything. Calls that need the owner wait on an approval card with a time limit; every call is logged in Activity (`connections.rs`, `store/tools.rs`).

## Automations

`automations/` runs routines while OSCAR runs on this PC: reminders, cron schedules (croner), folder watches and page watches. A run (`turn/unattended.rs`) uses the same bounded loop in its own context, reads freely, and needs a grant or an approval for any change; it never writes memory. Retries, pause after repeated failures, step, token and time limits, missed-run policy, and the usage guard (defer under 15% of free capacity, pause at 5%) are in `engine.rs`. The tray keeps OSCAR running with the window closed; launch at login is an opt-in Run-key value.

## Usage

`providers/usage.rs` labels every number by source: "measured" (provider headers or usage endpoints), "counted" (OSCAR's own ledger) or "estimated". `providers/pool.rs` adds the free capacity left across the Auto pool, counting only what providers reported.

## Untrusted pages

Model-authored views are declarative JSON (`oscar-ui` blocks) rendered by OSCAR's own components. Anything executable runs in an `<iframe sandbox="allow-scripts">`: an MCP App page (`McpApp.svelte`, MCP Apps protocol 2026-01-26) or an HTML canvas preview (`Canvas.svelte`).

- The frame has an opaque origin, so no access to the window's DOM or storage. Pages are served with a CSP that blocks all network (`connect-src 'none'`), and the window's own `frame-src` keeps a frame from navigating to the app, the IPC host or the web. An MCP App frame that loads a second document is stopped.
- An MCP App talks only through postMessage JSON-RPC checked against its own frame. Its tool calls go through the same permission check, wait on a card placed above the frame (the page can't resize while a card waits, and the buttons arm after 600 ms), and are logged with origin "app". Links need the owner's yes; messages land in the composer unsent; context offered for the model is dropped.
- **Residual risk.** Tauri injects its invoke globals into every frame, including sandboxed ones. Tested in the app: an invoke from a frame gets no answer and changes nothing, because WebView2 delivers frame messages to an interface wry does not listen to, and fetches to the IPC host are blocked by the page CSP. The first of those is an implementation detail of Tauri and WebView2 and should be re-tested after upgrading either (`npm run test:mcp-apps` does).

## Providers

`providers/` holds 36 provider definitions (`providers.json`), discovery that reads each listing's real fields (`catalog.rs`), keys from `.env.local` or saved with Windows DPAPI (`credentials.rs`, `secure.rs`), a live check of which models answer (`checks.rs`), and routing (`routing.rs`).

- **Billing.** Groq, Google AI Studio, NVIDIA and Ollama Cloud can't bill a free account, so a free key makes every model free there. OpenRouter and Z.ai can bill a key with credit, so only a known price of zero counts as free; an unknown or variable price does not.
- **Auto modes** (Free, Efficient, Super) choose only among models that passed the live check.
- **Limits.** A rate limit rests that model on that account; other accounts' keys are used only if the owner turns on rotation. A refused key is set aside for 30 days. Remaining quota is read from rate-limit headers where providers send them.
- **Privacy.** Each provider shows what its terms say about prompts. Background memory work uses only providers the owner approved (GroqCloud and Ollama Cloud by default).

## The interface

`app/src/lib/state.svelte.ts` keeps everything the window knows in one place. The Orb's state is derived from real events, never set by hand. `components/` holds the Conversation (rail, turns with a margin of what OSCAR did and remembered, composer, model picker), Memories, and Settings. Replies render Markdown and interactive views from fenced `oscar-ui` JSON (`lib/markdown.ts`, `components/rich/`), with code highlighting, KaTeX and Mermaid loaded only when needed (`lib/enhance.ts`). Design rules are in [DESIGN.md](DESIGN.md).

## Data

Everything lives in `%APPDATA%\oscar\oscar.sqlite` (or `OSCAR_DATA_DIR`). The schema is `crates/oscar-core/src/schema.sql`, upgraded by `store/migrate.rs` (schema version 6), which backs up the file before each upgrade. The core runs database work on the blocking pool; remote calls never hold the database lock.

## Tests

- `npm test`: the core, with fixture models (`cargo test -p oscar-core`).
- `npm run test:desktop`: the desktop app against a local fixture model.
- `npm run test:live`: a real conversation on the owner's free keys, including a model switch.
- `cargo test -p oscar-core --test live_memory -- --ignored --test-threads=1`: memory proofs that need a real model.
- `npm run test:tools-ui`, `test:automations-ui`, `test:rich-ui`: click-throughs of the Tools, Automations and rich-reply screens against the fixture model.
- `npm run test:mcp-apps`: a real MCP App server (`@modelcontextprotocol/server-basic-vanillajs`) in the app, with a sandbox probe.
- `cargo run -p oscar-core --example recall_eval` and `--example response_eval`: recall and response quality on free models.
- `npm run ui:shots`: screenshots of every designed state in both themes (needs `npm run ui:dev`).

Run desktop tests one at a time; OSCAR is single-instance.
