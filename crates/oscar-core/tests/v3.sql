CREATE TABLE messages(id INTEGER PRIMARY KEY, role TEXT NOT NULL, content TEXT NOT NULL, created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')), status TEXT NOT NULL DEFAULT 'complete');
CREATE VIRTUAL TABLE history_fts USING fts5(content, content='messages', content_rowid='id');
CREATE TRIGGER history_insert AFTER INSERT ON messages BEGIN INSERT INTO history_fts(rowid,content) VALUES(new.id,new.content); END;
CREATE TRIGGER history_update AFTER UPDATE OF content ON messages BEGIN INSERT INTO history_fts(history_fts,rowid,content) VALUES('delete',old.id,old.content); INSERT INTO history_fts(rowid,content) VALUES(new.id,new.content); END;
CREATE TABLE memories(id INTEGER PRIMARY KEY, key TEXT NOT NULL, text TEXT NOT NULL, source INTEGER NOT NULL REFERENCES messages(id), quote TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'active', replaces INTEGER REFERENCES memories(id), created TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')), value TEXT, aliases TEXT, updated TEXT);
CREATE UNIQUE INDEX active_key ON memories(key) WHERE state='active';
CREATE VIRTUAL TABLE memory_fts USING fts5(text, content='memories', content_rowid='id');
CREATE TRIGGER memory_insert AFTER INSERT ON memories BEGIN INSERT INTO memory_fts(rowid,text) VALUES(new.id,new.text); END;
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE derived_claims(message INTEGER, first_offset INTEGER, last_offset INTEGER, memory INTEGER);
CREATE TABLE exclusions(id INTEGER PRIMARY KEY, memory_key TEXT, phrase TEXT NOT NULL, source INTEGER, permanent INTEGER DEFAULT 0);
CREATE TABLE summaries(id INTEGER PRIMARY KEY, first_source INTEGER, last_source INTEGER, body TEXT, revision INTEGER, valid INTEGER DEFAULT 1);
CREATE TABLE working(source INTEGER PRIMARY KEY REFERENCES messages(id), quote TEXT NOT NULL, state TEXT DEFAULT 'open', resolved_source INTEGER);
INSERT INTO messages(id,role,content) VALUES
 (1,'user','I live in Pune. The flat has a balcony.'),
 (2,'user','The Pune meetup has forty people registered.'),
 (3,'user','My manager is Priya.'),
 (4,'assistant','🙂 Your manager is Priya. Noted.'),
 (5,'user','My manager is Dev.'),
 (6,'user','I need to call about the boiler.');
INSERT INTO memories(id,key,text,source,quote,state,replaces,value) VALUES
 (1,'home.city','',1,'','forgotten',NULL,'Pune'),
 (2,'work.manager','My manager is Priya.',3,'My manager is Priya.','superseded',NULL,'Priya'),
 (3,'work.manager','My manager is Dev.',5,'My manager is Dev.','active',2,'Dev');
INSERT INTO exclusions(memory_key,phrase,source,permanent) VALUES('home.city','Pune',1,1),('work.manager','Priya',3,0);
INSERT INTO derived_claims VALUES(4,3,26,2);
INSERT INTO working VALUES(6,'I need to call about the boiler.','open',NULL);
INSERT INTO summaries(first_source,last_source,body,revision) VALUES(1,6,'[]',0);
PRAGMA user_version=3;
