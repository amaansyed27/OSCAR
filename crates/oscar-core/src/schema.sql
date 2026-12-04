PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;

-- The archive. Original turns are never rewritten.
CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY, role TEXT NOT NULL, content TEXT NOT NULL, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')), status TEXT NOT NULL DEFAULT 'complete');
CREATE INDEX IF NOT EXISTS message_status ON messages(status,id);
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS turns(id INTEGER PRIMARY KEY, user INTEGER REFERENCES messages(id), assistant INTEGER REFERENCES messages(id), input_bytes INTEGER, prompt_tokens INTEGER, model TEXT, retrieved TEXT, created TEXT DEFAULT CURRENT_TIMESTAMP);
CREATE INDEX IF NOT EXISTS turn_user ON turns(user);
CREATE TABLE IF NOT EXISTS metrics(id INTEGER PRIMARY KEY, user INTEGER, retrieval_ms REAL, packing_ms REAL, estimated_tokens INTEGER, prompt_tokens INTEGER, first_token_ms REAL, total_ms REAL, foreground_requests INTEGER, revision INTEGER);

-- Personal memory. At most one active version per key.
CREATE TABLE IF NOT EXISTS memories(id INTEGER PRIMARY KEY, key TEXT NOT NULL, text TEXT NOT NULL, source INTEGER NOT NULL REFERENCES messages(id), quote TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'active', replaces INTEGER REFERENCES memories(id), created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
CREATE UNIQUE INDEX IF NOT EXISTS active_key ON memories(key) WHERE state='active';
CREATE INDEX IF NOT EXISTS memory_state ON memories(state,id);

-- The exact words that state a memory, or that repeat it in a reply. Byte offsets.
-- part: 'quote' for the whole statement, 'value' for the words a correction replaces.
CREATE TABLE IF NOT EXISTS spans(message INTEGER NOT NULL REFERENCES messages(id), first INTEGER NOT NULL, last INTEGER NOT NULL, memory INTEGER NOT NULL REFERENCES memories(id), part TEXT NOT NULL DEFAULT 'quote', PRIMARY KEY(message,first,last,memory));
CREATE INDEX IF NOT EXISTS span_memory ON spans(memory);
-- Memories a reply could see. Attributed means its spans are known exactly.
CREATE TABLE IF NOT EXISTS reply_memories(message INTEGER NOT NULL REFERENCES messages(id), memory INTEGER NOT NULL REFERENCES memories(id), attributed INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(message,memory));
CREATE INDEX IF NOT EXISTS reply_memory ON reply_memories(memory);

-- Unfinished work, and summaries of older conversation.
CREATE TABLE IF NOT EXISTS tasks(id INTEGER PRIMARY KEY, text TEXT NOT NULL, source INTEGER NOT NULL REFERENCES messages(id), state TEXT NOT NULL DEFAULT 'open', resolved_source INTEGER REFERENCES messages(id));
CREATE TABLE IF NOT EXISTS episodes(id INTEGER PRIMARY KEY, first INTEGER NOT NULL, last INTEGER NOT NULL, summarised INTEGER NOT NULL DEFAULT 0, attempts INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS episode_items(id INTEGER PRIMARY KEY, episode INTEGER NOT NULL REFERENCES episodes(id) ON DELETE CASCADE, kind TEXT NOT NULL, text TEXT NOT NULL, sources TEXT NOT NULL, terms TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS episode_item ON episode_items(episode);

-- Turns waiting to be learned from.
CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY, source INTEGER UNIQUE, revision INTEGER, state TEXT DEFAULT 'pending', attempts INTEGER DEFAULT 0, error TEXT);
CREATE INDEX IF NOT EXISTS job_state ON jobs(state,id);

-- MCP servers the owner added. Secret values are sealed with the user's Windows key.
CREATE TABLE IF NOT EXISTS mcp_servers(name TEXT PRIMARY KEY, config TEXT NOT NULL, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS mcp_secrets(server TEXT NOT NULL, name TEXT NOT NULL, sealed TEXT NOT NULL, PRIMARY KEY(server,name));
-- Connections: a sign-in (OAuth) and the servers it opens. Tokens are sealed with Windows DPAPI.
CREATE TABLE IF NOT EXISTS accounts(id TEXT PRIMARY KEY, kind TEXT NOT NULL, label TEXT NOT NULL, who TEXT NOT NULL DEFAULT '', scopes TEXT NOT NULL DEFAULT '[]', servers TEXT NOT NULL DEFAULT '[]', connected TEXT NOT NULL, expires TEXT, state TEXT NOT NULL DEFAULT 'connected', sealed TEXT);
-- The owner's standing choices: scope is 'server:<name>' or a tool's full name; rule is allow, ask or block.
CREATE TABLE IF NOT EXISTS tool_rules(scope TEXT PRIMARY KEY, rule TEXT NOT NULL);
-- Every tool call, with arguments and results already redacted.
CREATE TABLE IF NOT EXISTS tool_calls(id INTEGER PRIMARY KEY, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, origin TEXT NOT NULL, turn INTEGER, server TEXT NOT NULL DEFAULT '', tool TEXT NOT NULL, arguments TEXT NOT NULL, result TEXT NOT NULL, ok INTEGER NOT NULL, ms INTEGER NOT NULL, risk TEXT NOT NULL, decision TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS tool_call_time ON tool_calls(created);
-- Automations: what the owner confirmed (draft JSON), plus bookkeeping. Times are UTC RFC 3339.
CREATE TABLE IF NOT EXISTS automations(id INTEGER PRIMARY KEY, draft TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'active', reason TEXT NOT NULL DEFAULT '', failures INTEGER NOT NULL DEFAULT 0, next_run TEXT, digest TEXT NOT NULL DEFAULT '', created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')));
-- Every run, kept when the chat is cleared. Removed only with its automation.
CREATE TABLE IF NOT EXISTS automation_runs(id INTEGER PRIMARY KEY, automation INTEGER NOT NULL REFERENCES automations(id) ON DELETE CASCADE, started TEXT NOT NULL, finished TEXT, status TEXT NOT NULL, cause TEXT NOT NULL, output TEXT NOT NULL DEFAULT '', error TEXT NOT NULL DEFAULT '', ms INTEGER NOT NULL DEFAULT 0, tokens INTEGER NOT NULL DEFAULT 0, requests INTEGER NOT NULL DEFAULT 0, cost REAL NOT NULL DEFAULT 0, model TEXT NOT NULL DEFAULT '', message INTEGER);
CREATE INDEX IF NOT EXISTS automation_run_time ON automation_runs(automation, started);
-- What the model proposed in chat. Nothing runs until the owner confirms the card.
CREATE TABLE IF NOT EXISTS automation_proposals(id INTEGER PRIMARY KEY, message INTEGER NOT NULL, draft TEXT NOT NULL, tainted INTEGER NOT NULL DEFAULT 0, state TEXT NOT NULL DEFAULT 'open', automation INTEGER, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')));
CREATE INDEX IF NOT EXISTS automation_proposal_message ON automation_proposals(message);

-- Turns set aside by an edit, a regeneration or a branch. The messages stay; only context and the
-- window skip them, and removing the row brings them back.
CREATE TABLE IF NOT EXISTS superseded(message INTEGER PRIMARY KEY REFERENCES messages(id), replaced_by INTEGER NOT NULL, at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, kind TEXT NOT NULL DEFAULT 'edit');

-- The canvas: a piece of a reply opened to edit. Saves add versions; nothing is overwritten.
CREATE TABLE IF NOT EXISTS canvases(id INTEGER PRIMARY KEY, reply INTEGER NOT NULL, title TEXT NOT NULL, lang TEXT NOT NULL DEFAULT '', UNIQUE(reply,title));
CREATE TABLE IF NOT EXISTS canvas_versions(id INTEGER PRIMARY KEY, canvas INTEGER NOT NULL REFERENCES canvases(id), content TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);

-- Artifacts: files OSCAR made (a document, a deck, what code produced). Every change is a new
-- version kept in its own folder; the newest is copied to the OSCAR folder's Creations.
CREATE TABLE IF NOT EXISTS artifacts(id INTEGER PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL, turn INTEGER, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS artifact_versions(id INTEGER PRIMARY KEY, artifact INTEGER NOT NULL REFERENCES artifacts(id), n INTEGER NOT NULL, spec TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '', folder TEXT NOT NULL, files TEXT NOT NULL DEFAULT '[]', problems TEXT NOT NULL DEFAULT '[]', pages INTEGER NOT NULL DEFAULT 0, written TEXT NOT NULL DEFAULT '{}', at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, UNIQUE(artifact,n));
-- Slice 08: projects are focused groups of chats; chat 0 is the home chat and has no row.
CREATE TABLE IF NOT EXISTS projects(id INTEGER PRIMARY KEY, name TEXT NOT NULL, color INTEGER NOT NULL DEFAULT 1, folder TEXT NOT NULL DEFAULT '', archived INTEGER NOT NULL DEFAULT 0, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
CREATE TABLE IF NOT EXISTS chats(id INTEGER PRIMARY KEY, project INTEGER REFERENCES projects(id), title TEXT NOT NULL DEFAULT '', folder TEXT NOT NULL DEFAULT '', archived INTEGER NOT NULL DEFAULT 0, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
-- Slice 08 Work mode: what changed in a work folder (with what was there before, for the diff)
-- and the commands run there, by OSCAR or the owner.
CREATE TABLE IF NOT EXISTS work_changes(id INTEGER PRIMARY KEY, chat INTEGER NOT NULL, path TEXT NOT NULL, before TEXT, after TEXT, by TEXT NOT NULL DEFAULT 'oscar', turn INTEGER, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
CREATE INDEX IF NOT EXISTS work_change_chat ON work_changes(chat, id);
CREATE TABLE IF NOT EXISTS work_runs(id INTEGER PRIMARY KEY, chat INTEGER NOT NULL, command TEXT NOT NULL, by TEXT NOT NULL DEFAULT 'oscar', place TEXT NOT NULL, exit INTEGER, output TEXT NOT NULL DEFAULT '', turn INTEGER, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
CREATE INDEX IF NOT EXISTS work_run_chat ON work_runs(chat, id);
-- Slice 08 rework: files a chat read outside the box, for the side panel's Files.
CREATE TABLE IF NOT EXISTS work_touched(id INTEGER PRIMARY KEY, chat INTEGER NOT NULL, path TEXT NOT NULL, how TEXT NOT NULL, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
CREATE INDEX IF NOT EXISTS work_touched_chat ON work_touched(chat, id);

-- One trace per turn for triage (crate::trace): no message text, no keys. Capped by age and size.
CREATE TABLE IF NOT EXISTS turn_traces(id INTEGER PRIMARY KEY, user INTEGER NOT NULL, reply INTEGER, at INTEGER NOT NULL, data TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS turn_trace_user ON turn_traces(user);
CREATE INDEX IF NOT EXISTS turn_trace_reply ON turn_traces(reply);

-- Slice 09: what OSCAR said on its own (each key once), and the kinds the owner hushed.
CREATE TABLE IF NOT EXISTS initiatives(id INTEGER PRIMARY KEY, kind TEXT NOT NULL, key TEXT NOT NULL UNIQUE, reason TEXT NOT NULL, text TEXT NOT NULL, source INTEGER, memory INTEGER, message INTEGER, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
CREATE TABLE IF NOT EXISTS hushes(kind TEXT PRIMARY KEY, until TEXT);
-- Slice 09: memories brought from other assistants, reviewed before any is kept.
CREATE TABLE IF NOT EXISTS imports(id INTEGER PRIMARY KEY, source TEXT NOT NULL, name TEXT NOT NULL, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
CREATE TABLE IF NOT EXISTS import_items(id INTEGER PRIMARY KEY, import INTEGER NOT NULL REFERENCES imports(id), path TEXT NOT NULL, category TEXT NOT NULL DEFAULT '', title TEXT NOT NULL DEFAULT '', text TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'pending', memory INTEGER);
-- Slice 10: rhythms learned from when the owner talks. Evidence is message ids.
CREATE TABLE IF NOT EXISTS patterns(key TEXT PRIMARY KEY, learned TEXT NOT NULL DEFAULT '', correction TEXT NOT NULL DEFAULT '', evidence TEXT NOT NULL DEFAULT '[]', count INTEGER NOT NULL DEFAULT 0, state TEXT NOT NULL DEFAULT 'learned', updated TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')));
