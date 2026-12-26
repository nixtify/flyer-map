-- Where a Meldung hurts, and whether it is serious. The open and serious ones come first, then the open ones, then the done ones: `rang`, worked out here
-- and nowhere else. The table is made anew, so that `log` still stands last (0005).
CREATE TABLE meldungen_neu (
  id TEXT PRIMARY KEY,
  aktion_id TEXT NOT NULL,
  at INTEGER NOT NULL,
  written_at INTEGER NOT NULL,
  art TEXT NOT NULL CHECK (art IN ('fehler', 'idee')),
  text TEXT NOT NULL,
  version TEXT NOT NULL,
  geraet TEXT NOT NULL,
  done_at INTEGER,
  bereich TEXT,
  schwer INTEGER NOT NULL DEFAULT 0,
  rang INTEGER GENERATED ALWAYS AS (CASE WHEN done_at IS NOT NULL THEN 2 WHEN schwer THEN 0 ELSE 1 END) VIRTUAL,
  log TEXT
);
INSERT INTO meldungen_neu (id, aktion_id, at, written_at, art, text, version, geraet, done_at, log)
  SELECT id, aktion_id, at, written_at, art, text, version, geraet, done_at, log FROM meldungen ORDER BY rowid;
DROP TABLE meldungen;
ALTER TABLE meldungen_neu RENAME TO meldungen;
CREATE INDEX meldungen_of_aktion ON meldungen (aktion_id, at);
CREATE INDEX meldungen_at ON meldungen (at);
CREATE INDEX meldungen_by_rang ON meldungen (aktion_id, rang, at DESC, id DESC);
