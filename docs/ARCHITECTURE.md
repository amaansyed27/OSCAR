# Architecture

OSCAR v0.4 is two parts: a Rust core that knows nothing about windows, and a thin desktop shell around a Svelte app.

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

`app/src/lib/bridge.ts` picks the desktop bridge inside the window. In a development browser it uses `mock.ts`, a stand-in that can be put into any state with `?scene=` (`chat`, `empty`, `streaming`, `long`, `error`, `limited`, `nokey`) for design work and screenshots. Release builds contain only the desktop bridge.

## A turn

`crates/oscar-core/src/turn/` runs each message through fixed stages:

1. **Intake.** Store the owner's message as pending; a retry reuses the same message.
2. **Decide.** Choose models (`providers/routing.rs`), whether to search, and the reasoning level.
3. **Gather.** Documents, images (through a vision helper when the chat model can't see), and web research.
4. **Assemble** (`prompt.rs`). A short identity prompt with the local date, the owner's personalization, and evidence packed by `context.rs` into the owner's context budget.
5. **Generate** (`generate.rs`, `harness.rs`). Stream from the model. Models with tool calling get a bounded loop: at most 4 steps and 8 calls, each result capped at 1,800 tokens. The tools are `recall`, `change_memory`, `search_web`, `read_document` and `look_at`. Models without tools get the same evidence up front.
6. **Persist** (`persist.rs`). Save the reply, its details (activity, sources, usage) and which memories it saw. Queue the turn for learning.

## Memory

See [LRA.md](LRA.md). In short: original messages are never rewritten; memories point at the exact words that state them; forgetting hides those words everywhere OSCAR reads; background learning and compaction run on approved free providers only.

## Providers

`providers/` holds 36 provider definitions (`providers.json`), discovery that reads each listing's real fields (`catalog.rs`), keys from `.env.local` or saved with Windows DPAPI (`credentials.rs`, `secure.rs`), a live check of which models answer (`checks.rs`), and routing (`routing.rs`).

- **Billing.** Groq, Google AI Studio, NVIDIA and Ollama Cloud can't bill a free account, so a free key makes every model free there. OpenRouter and Z.ai can bill a key with credit, so only a known price of zero counts as free; an unknown or variable price does not.
- **Auto modes** (Free, Efficient, Super) choose only among models that passed the live check.
- **Limits.** A rate limit rests that model on that account; other accounts' keys are used only if the owner turns on rotation. A refused key is set aside for 30 days. Remaining quota is read from rate-limit headers where providers send them.
- **Privacy.** Each provider shows what its terms say about prompts. Background memory work uses only providers the owner approved (GroqCloud and Ollama Cloud by default).

## The interface

`app/src/lib/state.svelte.ts` keeps everything the window knows in one place. The Orb's state is derived from real events, never set by hand. `components/` holds the Conversation (rail, turns with a margin of what OSCAR did and remembered, composer, model picker), Memories, and Settings. Replies render Markdown and interactive views from fenced `oscar-ui` JSON (`lib/markdown.ts`, `components/rich/`), with code highlighting, KaTeX and Mermaid loaded only when needed (`lib/enhance.ts`). Design rules are in [DESIGN.md](DESIGN.md).

## Data

Everything lives in `%APPDATA%\oscar\oscar.sqlite` (or `OSCAR_DATA_DIR`). The schema is `crates/oscar-core/src/schema.sql`, upgraded by `store/migrate.rs` (schema version 5), which backs up the file before each upgrade. The core runs database work on the blocking pool; remote calls never hold the database lock.

## Tests

- `npm test`: the core, with fixture models (`cargo test -p oscar-core`).
- `npm run test:desktop`: the desktop app against a local fixture model.
- `npm run test:live`: a real conversation on the owner's free keys, including a model switch.
- `cargo test -p oscar-core --test live_memory -- --ignored --test-threads=1`: memory proofs that need a real model.
- `npm run ui:shots`: screenshots of every designed state in both themes (needs `npm run ui:dev`).

Run desktop tests one at a time; OSCAR is single-instance.
