-- Word-stem search over history, memory and episode items.
DROP TRIGGER IF EXISTS history_insert;
DROP TRIGGER IF EXISTS history_update;
DROP TABLE IF EXISTS history_fts;
CREATE VIRTUAL TABLE history_fts USING fts5(content, content='messages', content_rowid='id', tokenize='porter unicode61');
CREATE TRIGGER history_insert AFTER INSERT ON messages BEGIN
  INSERT INTO history_fts(rowid,content) VALUES(new.id,new.content); END;
CREATE TRIGGER history_update AFTER UPDATE OF content ON messages BEGIN
  INSERT INTO history_fts(history_fts,rowid,content) VALUES('delete',old.id,old.content);
  INSERT INTO history_fts(rowid,content) VALUES(new.id,new.content); END;
INSERT INTO history_fts(history_fts) VALUES('rebuild');

DROP TRIGGER IF EXISTS memory_insert;
DROP TABLE IF EXISTS memory_fts;
DROP TRIGGER IF EXISTS memory_search_insert;
DROP TRIGGER IF EXISTS memory_search_update;
DROP TABLE IF EXISTS memory_search;
CREATE VIRTUAL TABLE memory_search USING fts5(text, aliases, statement, tokenize='porter unicode61');
CREATE TRIGGER memory_search_insert AFTER INSERT ON memories BEGIN
  INSERT INTO memory_search(rowid,text,aliases,statement) VALUES(new.id,new.text,new.aliases,new.statement); END;
CREATE TRIGGER memory_search_update AFTER UPDATE OF text,aliases,statement ON memories BEGIN
  DELETE FROM memory_search WHERE rowid=old.id;
  INSERT INTO memory_search(rowid,text,aliases,statement) VALUES(new.id,new.text,new.aliases,new.statement); END;
INSERT INTO memory_search(rowid,text,aliases,statement) SELECT id,text,coalesce(aliases,key),statement FROM memories;

DROP TRIGGER IF EXISTS episode_search_insert;
DROP TRIGGER IF EXISTS episode_search_delete;
DROP TABLE IF EXISTS episode_search;
CREATE VIRTUAL TABLE episode_search USING fts5(text, terms, tokenize='porter unicode61');
CREATE TRIGGER episode_search_insert AFTER INSERT ON episode_items BEGIN
  INSERT INTO episode_search(rowid,text,terms) VALUES(new.id,new.text,new.terms); END;
CREATE TRIGGER episode_search_delete AFTER DELETE ON episode_items BEGIN
  DELETE FROM episode_search WHERE rowid=old.id; END;

DROP TRIGGER IF EXISTS round_search_insert;
DROP TRIGGER IF EXISTS round_search_delete;
DROP TABLE IF EXISTS round_search;
CREATE VIRTUAL TABLE round_search USING fts5(terms, tokenize='porter unicode61');
CREATE TRIGGER round_search_insert AFTER INSERT ON round_terms BEGIN
  DELETE FROM round_search WHERE rowid=new.message;
  INSERT INTO round_search(rowid,terms) VALUES(new.message,new.terms); END;
CREATE TRIGGER round_search_delete AFTER DELETE ON round_terms BEGIN
  DELETE FROM round_search WHERE rowid=old.message; END;
