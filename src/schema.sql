PRAGMA journal_mode = WAL;
CREATE TABLE IF NOT EXISTS snippets (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    language TEXT NOT NULL,
    tags TEXT NOT NULL,
    body TEXT NOT NULL,
    favorite INTEGER NOT NULL
);
CREATE VIRTUAL TABLE IF NOT EXISTS snippets_fts USING fts5(
    title, tags, language, body, content='snippets', content_rowid='id'
);
CREATE TRIGGER IF NOT EXISTS snippets_insert AFTER INSERT ON snippets BEGIN
    INSERT INTO snippets_fts(rowid,title,tags,language,body)
    VALUES (new.id,new.title,new.tags,new.language,new.body);
END;
CREATE TRIGGER IF NOT EXISTS snippets_delete AFTER DELETE ON snippets BEGIN
    INSERT INTO snippets_fts(snippets_fts,rowid,title,tags,language,body)
    VALUES ('delete',old.id,old.title,old.tags,old.language,old.body);
END;
CREATE TRIGGER IF NOT EXISTS snippets_update AFTER UPDATE OF title,tags,language,body ON snippets BEGIN
    INSERT INTO snippets_fts(snippets_fts,rowid,title,tags,language,body)
    VALUES ('delete',old.id,old.title,old.tags,old.language,old.body);
    INSERT INTO snippets_fts(rowid,title,tags,language,body)
    VALUES (new.id,new.title,new.tags,new.language,new.body);
END;
