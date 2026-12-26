-- The picture somebody sent along with a Meldung, a JPEG in base64. In a table of its own: neither the list nor the log touches it.
CREATE TABLE meldung_bilder (
  meldung_id TEXT PRIMARY KEY,
  aktion_id TEXT NOT NULL,
  at INTEGER NOT NULL,
  bild TEXT NOT NULL
);
CREATE INDEX meldung_bilder_of_aktion ON meldung_bilder (aktion_id, at);
CREATE INDEX meldung_bilder_at ON meldung_bilder (at);
