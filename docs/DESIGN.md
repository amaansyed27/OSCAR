# OSCAR design brief

## Who and what for
One owner, a student, on a Windows laptop. OSCAR is open all day as a personal assistant: quick questions between classes, long working sessions at night, things to remember, files to read, the web to check. It is one continuing conversation, not a list of chats.

## Three feelings
1. **Known.** It remembers, and shows where its knowledge came from.
2. **Calm.** Reading is comfortable; nothing competes with the words.
3. **Alive.** The Orb and the interface respond to what OSCAR is actually doing.

## The Orb
The Orb is the personality, not a logo in the corner. Its states are real: idle, listening (owner typing), thinking, using a tool, writing, waiting on a limit, error. Only the face moves; the shell stays still. The canonical artwork in `assets/brand/oscar-orb.svg` is never redrawn or recoloured. Under reduced motion it holds a still, winking expression and states are shown in words.

## Never
Purple or decorative gradients, glassmorphism, giant rounded cards, a centred hero inside the app, icon-in-circle feature grids, emoji as icons, sparkle "AI" iconography, dashboard chrome, a settings wall of identical toggles, a centred column with empty gutters, hidden status behind hover only.

## Type
- AZONIX: the OSCAR wordmark only.
- Neuhade Regular/Light: all interface and reading text.
- DM Mono: identifiers, codes, numbers in tables, model names, quotas.

| Role | Size / line | Notes |
| --- | --- | --- |
| Reply body | 16 / 26 | Reading measure about 68 characters |
| Owner message | 16 / 24 | Same voice, set apart by position and tone, not bubbles |
| Section heading | 22 / 28 Light | |
| Label, navigation | 13 / 18 | No tracking added |
| Technical | 12.5 / 18 mono | Tabular figures |

## Colour tokens (CSS variables, one set per theme)
Light: `--paper #FCF8F5`, `--ink #191B1D`, `--ink-2` 62% ink, `--rule` 10% ink, `--raised #FFFFFF`, `--accent #A45A3A` (terracotta darkened to 4.6:1 for text), `--accent-fill #C47855`, `--sage #59715C`, `--blue #0E4490`.
Dark: `--paper #151617`, `--ink #ECE7E1`, `--ink-2` 64% ink, `--rule` 12% ink, `--raised #1D1F21`, `--accent #E0997A`, `--accent-fill #C47855`, `--sage #8FAA92`, `--blue #A8DAF9`.
One confident accent (terracotta) for action and focus; sage for success and verified; blue only for links and the Orb's world.

## Spacing and shape
4 px base: 4, 8, 12, 16, 24, 32, 48. Rules and alignment group things; a border appears only where it means grouping or interaction. Radius 8 for controls, 12 for the composer, never larger.

## Motion
150–220 ms, `cubic-bezier(.2,.8,.2,1)`. Motion explains state: the Orb's face, text arriving, a tool step opening and settling, a memory being saved. Nothing animates on entry for its own sake. Reduced motion stills everything and keeps every state in words.

## Hierarchy per screen
- **Conversation:** the words first; then what OSCAR is doing (Orb and activity); then the composer; navigation last.
- **Memories:** what OSCAR knows about the owner, grouped and searchable; each fact shows its source and can be corrected or forgotten in place; history search beside it.
- **Tools:** each server, skill and plugin as a compact row with its live state (running, stopped, held for a changed description); the permission mode and what it lets run come before any list.
- **Automations:** what will run next and when, then each routine with its trigger, last run and budget; the screen says plainly that routines run only while OSCAR runs.
- **Canvas:** the text first, versions as a quiet picker, the selection change as one line at the foot. A preview replaces the editor in place, on white, because it is the page's own surface.
- **Untrusted pages and approvals:** a page from a server sits in a captioned frame that says it is sandboxed; its approval card sits above it, never over or under it, and arms after a moment so a click meant for the page can't allow a call.
- **Settings:** a few clear areas: Models (what answers, what it costs, what is verified), Keys, Memory and privacy, Personalisation, Appearance. Each area shows its current state before any control.

## Model views
Models describe a view as `oscar-ui` JSON; OSCAR draws it with its own components in its own type and tokens. The visuals setting (more, default, less, off) decides how readily replies use one. Nothing the model writes is executed in the window.

## Chosen direction (2026-11-26)
The owner chose a mix of the three explorations in `design/explorations/`: A's reply column with a margin that annotates each reply (what OSCAR did, what it remembered, sources), B's Orb beside the composer narrating its real state, and C's open work and quota on the empty screen. The rail is flush to the window edge, floats open on hover and can be pinned. Built in `app/`; screenshots of every state come from `npm run ui:shots`.

Deviations from the rules above, kept on purpose: interactive views and provider cards use a 12–14 px radius so they read as objects inside the text; `--ink-2` is 74% and `--ink-3` 62% in light, so small text keeps 4.5:1 on paper.
