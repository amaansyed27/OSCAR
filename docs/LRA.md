# OSCAR LRA

LRA is how OSCAR keeps one continuing conversation: it never loses what the owner said, remembers what matters about them in their own words, and brings the right part back for each question within a small context. (The expansion of "LRA" is not confirmed.) Ideas and credits: [RESEARCH.md](RESEARCH.md). Code: `crates/oscar-core/src/` (`store/`, `context.rs`, `learn.rs`, `compact.rs`, `background.rs`).

## The record

Everything lives in one SQLite file, `%APPDATA%\oscar\oscar.sqlite` (or `OSCAR_DATA_DIR`), with WAL and FTS5. Schema: [schema.sql](../crates/oscar-core/src/schema.sql). Upgrades are in [migrate.rs](../crates/oscar-core/src/store/migrate.rs) (version 5); each one first copies the file to `oscar.before-v5.sqlite` beside it.

| Table | Holds |
| --- | --- |
| `messages`, `history_fts` | Every turn, never rewritten. |
| `memories`, `memory_search` | One fact about the owner per row: the exact `quote`, the shortest `value` in it, a self-contained `statement`, `when` it happens, search `aliases`, and `replaces` for corrections. At most one active version per key. |
| `spans` | Byte ranges of the words that state a memory, in the owner's message and in any reply that repeated it. `part` is `quote` or `value`. |
| `reply_memories` | Which memories each reply could see, and whether its repeating sentences are known. |
| `tasks` | Unfinished work, opened and closed by the learner. |
| `episodes`, `episode_items` | Older conversation compacted into source-linked points. |
| `jobs` | Turns waiting to be learned from. |

## Answering

`context.rs` builds the evidence for each message, inside the owner's context size (8K, 16K or 32K tokens; 16K by default):

- **Memory**, up to a third of the budget. Matching memories first, then the most recent; personal memory is small, so most questions see nearly all of it. Questions about the past ("before", "used to", a year) also see replaced versions, marked as replaced.
- **Open work**, up to a tenth.
- **Earlier conversation**, up to a sixth: compacted points matching the question, then the newest.
- **Recent turns**, up to half, newest first.
- **Matching history**: messages found by full-text search, each with two neighbours.

A message that says "it", "that" or "this" also searches with the previous message's words. Every message passes through its hidden spans first, so forgotten or corrected words never reach a model. Models with tool calling can ask for more through `recall` (search the whole archive) and change memory through `change_memory`; see [ARCHITECTURE.md](ARCHITECTURE.md).

## Learning

After each reply the turn is queued. Background work (`background.rs`) waits until the conversation settles, then sends turns in batches of up to 10 turns or 2,400 tokens to a learning model. The model must return one entry per turn: memories to keep, tasks to open or close, and which numbered sentences of OSCAR's reply restated a memory.

Nothing it proposes is trusted:

- A memory's quote must appear exactly in that turn's message; a quote that is itself a question is refused.
- Its value must sit inside the quote; its date must parse.
- Its statement may reword the owner but not introduce a number or code they never gave. A correction may carry over details from the version it replaces.
- A correction must point at a memory the learner was shown, and an older message can't replace a newer fact.
- Words already hidden by a correction or forget can't be learned again.

Background work uses only free models on providers the owner approved (GroqCloud and Ollama Cloud by default; OpenRouter asks for hosts that keep no data). It stops at a daily token cap (60,000 by default), pauses 30 seconds between requests, and backs off quietly on rate limits. If no model is available, learning waits; replies are never blocked by it. When the owner asks to remember, correct or forget something mid-conversation and the model has tools, `change_memory` does it at once.

## Correcting and forgetting

- **Correct.** The new version replaces the old. When the old version recorded a narrower value, only those words are hidden, so the rest of the old statement (a seat number, say) still counts. The replaced version stays visible under Memories → Replaced.
- **Forget.** A focused model check first finds every sentence in earlier replies that told or implied the fact, even in other words. Then all versions are blanked, all their spans hidden, tasks naming them dropped, and affected episodes rebuilt. A test checks every derived table for the forgotten value.
- **Start fresh** (Settings): earlier conversation stops being read as recent context and open work is closed. Memories stay.
- **Clear view** (Conversation): hides messages from the window only.

Forgetting is a recall rule, not secure erasure. The owner's original messages stay readable in the conversation archive, and backups or provider logs may hold copies.

## Compaction

When conversation since the last compaction passes three quarters of the owner's context size, after two hours idle, or once 30 messages are waiting, older messages (all but the newest 8) move into an episode of up to 2,500 tokens. The owner's own words are kept first as extracts. A model then summarises the episode into decisions, tasks, facts, questions and references. Every item must cite real messages, dropped identifiers are restored verbatim, and owner messages the summary didn't cite are kept as they were. A failed summary leaves the extracts in place and never delays a reply.

## Measured recall, 2026-11-26

### 300-turn history, v0.3 against v0.4

A fictional owner's 300 turns over work, health logistics, travel, a hardware purchase and a project with open tasks ([persona.json](../tests/data/persona.json)). 24 questions, each kind asked twice, once in different words. A question passes when the needed words reach the model's context and forbidden ones do not (a forgotten fact must not come back; a corrected one must not appear as current). This measures retrieval, not the final answer. Both versions learned through their own code, live, on Groq `gpt-oss-120b`. Compaction ran through its real trigger, with the threshold lowered; it produced 3 episodes, all summarised by the model.

| Question kind | v0.3 before | v0.3 after | v0.4 before | v0.4 after | v0.4 after, 3,000 tokens |
| --- | --- | --- | --- | --- | --- |
| Exact identifier | 2/4 | 2/4 | 4/4 | 4/4 | 4/4 |
| Open task | 3/4 | 3/4 | 4/4 | 4/4 | 4/4 |
| Decision and its reason | 3/4 | 3/4 | 4/4 | 4/4 | 4/4 |
| Fact later corrected | 1/4 | 1/4 | 4/4 | 4/4 | 4/4 |
| Fact forgotten (must not return) | 0/2 | 0/2 | 2/2 | 2/2 | 2/2 |
| Health, travel, hardware | 4/6 | 4/6 | 4/6 | 4/6 | 4/6 |
| **Total** | **13/24** | **13/24** | **22/24** | **22/24** | **22/24** |

v0.3 queued learning for only 34 of 300 turns, because a keyword rule decided which turns to read, and kept 6 memories. v0.4 read every turn in 31 requests and kept 24 memories and 3 tasks, with no failed requests (105,043 background tokens).

v0.4's two misses were the flight seat. The learning model recorded a whole sentence as one fact; when the owner later corrected the date, hiding the old fact hid the seat with it. Two fixes followed, tested with fixtures and not yet re-measured live: a correction now hides only the words of the value it replaces when a narrower value was recorded, and a correction's restated fact may keep details from the memory it replaces (never new numbers or codes).

Run it with `cargo run -p oscar-core --example persona_new`. The v0.3 numbers came from the same runner against v0.3 at commit `022526d`.

### Forgetting paraphrases, live

`cargo test -p oscar-core --test live_memory -- --ignored --test-threads=1` (set `OSCAR_LIVE_MODEL` to use another free model). A reply that paraphrases a forgotten fact must lose that sentence; a reply of general knowledge that shares a word must not. With attribution at learning time alone, the paraphrase was missed in 1 of 3 runs. Adding a focused check when the owner forgets removed it in 4 of 4 runs; in those runs general knowledge about the same city was also hidden once in 4. The failure leans towards hiding too much, never too little.

### Requests are not facts, live

The 300-turn run's database showed the learner keeping requests ("Explain what a mutex is in two lines", "How many litres of water should I drink a day?") as facts about the owner. The learning prompt now says a request is not a fact, and a quote that is itself a question is refused. `a_live_learner_keeps_statements_and_skips_requests` sends three requests and three statements, then reads what was kept: no request kept and every statement kept, 3 of 3 runs on Groq `gpt-oss-20b`. The 300-turn table above predates this fix.

### Earlier 40-fact run

With 300 unrelated memories added, word matching found 11 of 24 and 7 of 16 facts. Large memory sets remain the open problem.

## What the research changed

[RESEARCH.md](RESEARCH.md) credits each source. Something was kept only if it improved the numbers above, or fixed a failure they exposed.

| Idea | Source | Decision | Why |
| --- | --- | --- | --- |
| Short contexts, compact by the owner's context size, the full record readable on demand | Belcak et al. 2026 | Adopted | Compaction now triggers at three quarters of the owner's context size, and the archive is reachable through the `recall` tool. Recall held at 22/24 at 3,000 tokens. |
| A running brief of current work instead of a summary | Belcak et al. 2026 | Rejected | Removing it changed nothing at either budget, and it cost a third of every learning request. |
| Index each turn by extracted facts and synonyms | LongMemEval | Rejected for turns, kept for memories | Extra per-turn search terms changed nothing; memory aliases are what carried the reworded questions. |
| Self-contained statements beside exact quotes | EMem, SimpleMem | Kept | No change to retrieval, but needed to carry unchanged details through a correction. |
| When something happens, separate from when it was said | Temporal Semantic Memory | Kept | Cheap, and shown with every fact; no question here tested it. |
| Purge every derived copy on forgetting, by provenance | Agentic Unlearning, Forgetting Residue, AfterDeleteBench | Adopted | A test checks every derived table for the forgotten value; the focused check closes paraphrases. |
| Dense embeddings | EMem, SimpleMem | Not yet | The owner approved a small local model. It waits for a memory set large enough to show the gap, which the 300-memory run above does. |

## Limits

- Recall is word-based (FTS5 plus memory aliases). With 300 unrelated memories, word matching found 11 of 24 and 7 of 16 facts; a small local embedding model is approved and not yet added.
- Learning depends on the model. Fixtures prove the checks; the live tests above prove the model-dependent parts, each over a handful of runs.
- The conversation database is not encrypted. The selected provider receives the evidence for each answer, and approved providers receive turns for learning.
