-- What people report from the app: a fault or an idea in their own words, with the technical log of their device if they let it go along. Nobody is
-- named here (the counts of the day in `quota` know it until they are swept). `written_at` is when it was written (without network it is sent later), `at` when it came in.
-- `log` stands last: reading the list does not touch its pages.
CREATE TABLE meldungen (
  id TEXT PRIMARY KEY,
  aktion_id TEXT NOT NULL,
  at INTEGER NOT NULL,
  written_at INTEGER NOT NULL,
  art TEXT NOT NULL CHECK (art IN ('fehler', 'idee')),
  text TEXT NOT NULL,
  version TEXT NOT NULL,
  geraet TEXT NOT NULL,
  done_at INTEGER,
  log TEXT
);
CREATE INDEX meldungen_of_aktion ON meldungen (aktion_id, at);
CREATE INDEX meldungen_at ON meldungen (at);
