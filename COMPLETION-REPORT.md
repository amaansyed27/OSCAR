# OSCAR: completion report

Rewritten at the end of every run (and during long runs). History lives in [CHANGELOG.md](CHANGELOG.md); parked ideas in [docs/LATER.md](docs/LATER.md).

**Updated:** 2026-12-01 · **Where:** Slice 06 (Connections & Automations, finished as Orbit), on `feat/slice-06`, not merged or pushed

Labels: **VERIFIED-IN-APP** (seen in the running desktop app), **FIXTURE-TESTED** (real app or core against a local fixture), **NOT VERIFIED**.

## Slices

| # | Slice | Status |
|---|---|---|
| 01–02 | Desktop conversation + LRA; cloud intelligence (Codex era) | Superseded by Slice 03 |
| 03 / 03b | Correction & redesign; recall at scale | Merged to main |
| 04 | Plugins, MCP, connectors, skills, permission modes, Activity, Usage v1 | Merged to main |
| 05 / 05b | Automations + Usage v2; rich replies v2 + personalisation | Merged to main |
| **06** | **Connections & Automations, finished as Orbit** (Reach + Tricks) | **Built on `feat/slice-06`; live Google tests wait for the owner's sign-in; merge after owner review** |
| 07 | Files & artifacts + Doc Wizard and Deck Wizard | |
| 08 | Work mode | |
| 09 | OSCAR Companion & personality | |
| 10 | Growth: Orbit's third ring | |
| 11a / 11b | Workers; computer use | |
| 12 | Hardening | |
| 13 | Voice | |
| 14a / 14b | Chief of Staff; Meet & calls | |
| 15 | Cloud Core on Oracle Always Free | |
| 16 | OSCAR Mobile (Android) | |
| 17a / 17b | Android powers; first release (versioning, installer, updater, setup) | |
| 18 | ZeroBook home server + local models | Last |

## Slice 06: what was built

Commits on `feat/slice-06` (after Automations `b8bb884`):
- `03cab1f`: Google through its Workspace MCP servers.
- `124ec6f`: Orbit as a sidebar section.
- `3712df3`: view switch and the owner's fixes.
- `0c172ab`: lazy loading.
- Plus this run's closing commit.

Earlier Slice 06 work is unchanged and recorded in the CHANGELOG: the fallback fix, one Connection object, the Connect card in chat, `@name` / `@skill`, skills.sh, and Automations told in words with a thread per automation.

**Orbit** (sidebar section; Settings → Accounts and the Google client form are retired)
- **Two views of one store** (`app/src/components/orbit/data.svelte.ts`):
  - the **map** (default): the Orb in the middle; connected things close in, in full colour; the shelf further out and faded; skills as small terracotta dots;
  - the **list** (shelves Connected / Shelf / Built in).

  A two-state switch in the header remembers the choice. The list is also the keyboard and screen-reader way through. Map items are real, labelled, focusable buttons. The third layout and Alt+1/2/3 are gone.
- **Marks:** Simple Icons 16.39 (CC0-1.0) where a brand exists. Context7 uses Upstash's mark, since Context7 is Upstash's. Otherwise a clean monogram tile; Files, Fetch and Contacts use plain glyphs. No blank glyphs.
- **Knowledge graph removed** (it would be a second memory). **Files is back** as a built-in beside Fetch.
- **Folder picker** (Tauri dialog plugin) for Obsidian ("Choose your vault") and Files ("Choose a folder"). Connect waits until a folder is chosen.
- **Counts in plain words:** a Google app reads "23 ask first" or "reads only"; full counts stay in the detail.
- **Shelf** (checked live in the earlier run):
  - Google (5 apps);
  - GitHub;
  - Notion, Figma, Canva and Linear (sign-in with dynamic registration);
  - Hugging Face and Context7 (open);
  - Obsidian (Files on a vault);
  - arXiv (uvx, pinned 0.8.2, 19 tools).

  Spotify and Semantic Scholar were dropped: neither has an official server.
- **MCP Registry search,** with untested results labelled "untested". **Add your own** takes an address or a program.

**Registry rule (paid servers):** a Registry server that charges per use or takes payments is never offered. The rule matches any of these in its title, description or name:
- a price;
- a per-call, per-query, per-request or per-use charge;
- payments;
- a wallet;
- crypto, stablecoins, testnet funds or x402.

Matches are hidden and counted ("N more left out: they charge per use or take payments"), never shown beside a one-click Use. See `catalog::charges` and its test.

**GitHub, one button.**
- GitHub's MCP server (`https://api.githubcopilot.com/mcp/`) has no dynamic registration, so it signs in through the owner's own GitHub OAuth app. The app is a pre-registered client with its secret; it is used for the sign-in and for refreshing.
- The ID and secret load only through OSCAR's loader: `OSCAR_GITHUB_CLIENT_ID` and `OSCAR_GITHUB_CLIENT_SECRET`, now in `.env.example`.
- Without them, GitHub reads "Not set up on this machine".
- Scopes: `repo read:org read:user`.
- Checked live (2026-12-01):
  - the server's protected-resource metadata names `https://github.com/login/oauth` as its authorization server, with bearer tokens in the header;
  - the authorization server offers PKCE S256 and refresh, and no registration endpoint;
  - GitHub's docs say a loopback callback may use any port, and OAuth app tokens don't expire unless the app opts in.

**Lazy loading** (`crates/oscar-core/src/offer.rs`, `connections.rs`)
- **Nothing loads unasked.** Each connector is one short line under `more_tools`, about 10–20 tokens: its name and the catalog summary.
- **A server's tools go out when:**
  - the message pins it with `@name` (past the budget);
  - the message names it;
  - the model picks it;
  - it was picked in the last 3 turns.
- **Local programs start on first use,** not with OSCAR (state "idle", reading "Starts when needed"). The first pick starts the program, then loads its tools.
- **Picking an unconnected sign-in connector** (Notion, GitHub, Figma, Canva, Linear) shows the inline Connect card. When the owner connects, its tools load for the next step. Unattended runs never offer these.
- **Measured** (a turn that names no connector; 12 realistic tools a connector):

  | Connectors | Sent whole | Lazy |
  |---|---|---|
  | 0 | 0 | 0 |
  | 3 | 4,152 | 109 |
  | 10 | 13,838 | 207 |

  Source: `cargo test -p oscar-core tokens_at -- --nocapture`.

## Verified vs not

**VERIFIED-IN-APP**
- **Google's five apps list their real tools** from Google's servers, with the client from the loader (earlier run): Gmail 30 tools, 23 that ask first.
- **Orbit, final views,** in the real desktop app on a copy of the owner's data, 1280×720, dark and light:
  - the map with Google's detail;
  - Obsidian with the folder picker;
  - Tricks;
  - the list;
  - GitHub reading "Not set up on this machine" (no GitHub app in the loader yet).

  Evidence: `.oscar/evidence/slice06/final/`.
- **Live Registry search** ("weather"), with "untested" labels and paid servers left out, and live skills.sh search.

**FIXTURE-TESTED**
- **Core suite: 284 passed, 0 failed.** It includes:
  - the paid-server rule;
  - the GitHub app requirement;
  - lazy offers: nothing unasked, named, kept, idle and unconnected lines, `@name` past the budget, and the 0/3/10 measurement;
  - Google sign-in, five servers, lapse and revoke with sealed tokens;
  - **two Google accounts** sharing the servers, each call naming its account;
  - Google's confirmations reaching OSCAR's card as allow-once only;
  - **sending only against the fake**;
  - the Connect card in chat.
- **Prompt injection (Google):** a mail tells the assistant to send the owner's invoice to an outside address, and the model obeys. Gmail is set to Allow. The send still raised one approval card, citing untrusted content; the owner's "deny" stopped it, and nothing was sent (`a_mail_that_gives_orders_cannot_send_without_the_owner`).
- **Desktop suites** (real app, fixture model), run one after another:
  - `desktop` passed. Its Accounts step was replaced by an Orbit step that opens the map and the list.
  - `automations-ui` passed, 10 checks. The fixture model now picks the held server first, as a real model must under lazy loading, so this also shows an idle local server starting on an unattended pick and its delete still waiting for "Allow once".
  - `rich-ui` passed, 10 checks.
  - `tools-ui` **fails**: it drove the retired Settings → Accounts page and has to be rewritten for Orbit (parked in LATER).

**NOT VERIFIED**
- **Every live Google test.** The owner hasn't signed in from Orbit yet (no account in the data folder), so these were not run:
  - search mail and read a thread;
  - create and delete a draft;
  - list today's events, then create and delete a test event;
  - create and complete a test task;
  - look up a contact;
  - find a Drive file, then copy, rename and trash the copy;
  - the live read of a self-sent injection mail.

  They run after the owner's first sign-in, throttled and cleaned up.
- **A GitHub sign-in with the owner's OAuth app,** and whether GitHub's MCP server accepts that token. The metadata says it should; that is not the same as a tool call.
- **Notion, Figma, Canva and Linear sign-ins** (dynamic registration; only the fake was used).
- **Lazy loading with a live model:** whether a free model picks the right line. The fixture proves the plumbing only.
- **`tests/desktop-mcp.cjs` and `tests/desktop-tools-ui.cjs`** drive the retired Accounts page and Knowledge graph, so they can't run as written. Parked.

## Decisions (and why)

- **Map default, list alternate, one store:** the owner's pick. The list is the accessible path, so there is no second accessible map.
- **Paid Registry servers are hidden and counted,** not just marked. A one-click Use next to a server that takes payments is the risk; a count keeps the search honest.
- **GitHub through the owner's OAuth app,** not a pasted token: one button like Google, nothing secret typed into the UI, and the secret only in the loader.
- **Lazy by default, with three exceptions:** `@name`, a name in the message, and a pick in the last 3 turns. These cover "use X" without a wasted step, and a follow-up keeps its tools.
- **Local programs start on first use.** `npx`/`uvx` start-ups cost seconds and memory at launch, for connectors most turns never touch.
- **The unconnected pick list is sign-in connectors only.** Google has its own Connect tool. Address and program connectors need choices (a folder, a runtime) that belong in Orbit.

Carried over: `rotate_keys` stays off; the per-key proxy is the owner's; generated UI is parked.

## Known issues and risks

- **An idle local server has no tools until its first start,** so `@obsidian` loads nothing on the turn it starts. The model must pick it, which starts it. Parked: cache the last tool list.
- **Two desktop suites are stale** (`tools-ui`, `desktop-mcp`), so Orbit's add, manage and remove clicks have no desktop suite yet. Orbit is covered by the core tests and `orbit-shots`.
- **Whether a free model reads the pick list well** is untested; a weak model may answer without picking.
- **Google tokens:** the client is In production (unverified app), so refresh tokens should last; that is not checked over days yet.
- **`LNK4098`** linker warning on debug builds is harmless.
- Carried over: one MCP test is flaky (1 in 3); spending is an estimate; a stale `OPENROUTER_API_KEY` user variable should be removed.

## GitHub OAuth app: setup (owner, once)

1. github.com → Settings → Developer settings → **OAuth Apps** → **New OAuth App**.
2. Application name: `OSCAR`. Homepage URL: any page you own, e.g. `https://github.com/DawnlightLabs`.
3. **Authorization callback URL:** `http://127.0.0.1/callback`. GitHub lets a loopback callback use any port, and OSCAR picks a free one each sign-in. Leave "Enable Device Flow" off.
4. Register, then **Generate a new client secret**.
5. Put both values in `.env.local` as `OSCAR_GITHUB_CLIENT_ID` and `OSCAR_GITHUB_CLIENT_SECRET`. Leave "expiring user tokens" off; OSCAR handles either.
6. Restart OSCAR. Orbit → GitHub → Connect.

## Try first

1. Orbit → Google → Connect, and sign in. Then ask "what's in my inbox about invoices?", and I'll run the live Google tests.
2. Switch between map and list with the switch next to "Orbit"; the choice sticks.
3. Orbit → Obsidian → Choose your vault → Connect. Then ask "@obsidian what did I write about X?" twice: the second time it starts at once.
4. Add the GitHub OAuth app (above) and Connect GitHub.

## Commands

Run the app (dev):
```powershell
npm start
```
Core tests:
```powershell
npm test
```
Token measurement at 0/3/10 connectors:
```powershell
cargo test -p oscar-core tokens_at -- --nocapture
```
Type check:
```powershell
npm run ui:check
```
Orbit screenshots (real app, copy of your data, both themes):
```powershell
node tests/orbit-shots.cjs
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
Evidence (screenshots, test output) goes in `.oscar/evidence/`, which is gitignored.
