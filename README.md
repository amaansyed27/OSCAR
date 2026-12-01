# OSCAR

**One intelligence. One continuing relationship. Many devices.**

OSCAR is Dawnlight Labs' personal AI: one conversation that continues across days and models, and remembers what matters about you in your own words. It is meant to help people, not replace their judgment or control. This repository is the Windows desktop app, version 0.5.

> **Name:** OSCAR is the established product name. Its acronym expansion has not been confirmed.

## What it does

- **One conversation.** Replies stream, can be stopped and retried, and show what OSCAR did and what it remembered in the margin beside them. Data in a reply becomes a table you can sort, a chart, a checklist you can tick or a small calculator. Code, math and diagrams render.
- **Memory you can see.** Memories lists every fact OSCAR keeps, with the words you said beside it, what each correction replaced, and Correct and Forget. How it works and how well: [docs/LRA.md](docs/LRA.md).
- **Your keys, free first.** Works with GroqCloud, Google AI Studio, NVIDIA, OpenRouter, Ollama Cloud, Z.ai and 30 other providers, using your own keys. A live check confirms which models answer on your keys; Auto modes use only those. Every model shows its price on your account, whether its provider may train on prompts, and how much quota is left where the provider reports it.
- **Files, images, web search.** Attach documents and images; search the web through Tavily within its free allowance.
- **Tools you add.** MCP servers (stdio or HTTP), Agent Skills folders and Claude Code-style plugins. Every call goes through one permission mode you choose (Ask, Secure or Full), waits for your yes when it has to, and is logged in Activity. Nothing the model or a tool says can grant itself permission.
- **Automations.** Reminders, schedules, folder watches and page watches that run while OSCAR runs on this PC (it can stay in the tray). Unattended runs read and look things up; changing anything needs your grant or approval. Each has a budget, and the usage guard pauses work before free capacity runs out.
- **Richer replies.** Open code or a draft in the canvas to edit it, change just a selection, keep versions and restore them, and preview an HTML page in a sealed frame. Select any reply text to ask about it. Edit and resend, branch, regenerate with another model, or export a conversation. MCP App pages render sandboxed beside the reply.
- **Personalisation you can read.** Name, instructions, per-area instructions and style settings are composed in a fixed order; each reply's "why" view shows what applied.

## Run it

Windows with Node.js 24+, Rust stable (MSVC), Visual Studio C++ Build Tools and Microsoft Edge WebView2:

```powershell
npm ci
npm start
```

Add a key in Settings → Providers and keys, or put numbered slots in `.env.local` (see [.env.example](.env.example)), for example `GROQ_API_KEY_1`. If your keys are on free accounts, say so with the switch at the top of that page: OSCAR then never picks a model that could cost money. Then press Check models.

`npm run build` makes `target/release/oscar-desktop.exe` and an unsigned NSIS installer under `target/release/bundle/nsis/`, for local testing only. OSCAR has no release yet; the first is planned with Slice 07.

Your conversation and memory live in `~\.oscar\oscar.sqlite` in your user folder (older versions used `%APPDATA%\oscar`; OSCAR moves out of it once), unencrypted, on this computer. Saved keys are encrypted with Windows DPAPI. The provider you chat with receives the evidence for each answer; providers you approve for background work receive turns to learn from. `OSCAR_DATA_DIR` points OSCAR at a separate folder for testing.

## Develop

```powershell
npm run ui:dev       # the interface in a browser, against a stand-in core (?scene=chat|empty|streaming|long|error|limited|nokey)
npm test             # the core with fixture models
npm run ui:check     # type-check the interface
npm run test:desktop # the desktop app against a local fixture model
npm run test:live    # a real conversation on your free keys, including a model switch
npm run test:rich-ui # canvas, previews, message actions and personalisation against the fixture model
npm run test:mcp-apps # a real MCP App server in the app, with a sandbox probe
```

Run desktop tests one at a time with OSCAR closed. How the pieces fit: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Design rules: [docs/DESIGN.md](docs/DESIGN.md). Where it's going: [VISION.md](VISION.md); current state: [COMPLETION-REPORT.md](COMPLETION-REPORT.md). Changes: [CHANGELOG.md](CHANGELOG.md).

Dawnlight Labs · India
