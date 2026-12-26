-- The first setup: at most one row, written together with the first Organisation. While it is missing the app offers the setup; once it is there
-- the setup key opens nothing any more.
CREATE TABLE einrichtung (
  one INTEGER PRIMARY KEY CHECK (one = 1),
  org_id TEXT NOT NULL,
  at INTEGER NOT NULL
);

-- a deployment that has an Organisation already is set up
INSERT INTO einrichtung (one, org_id, at) SELECT 1, id, created_at FROM organisations ORDER BY created_at, id LIMIT 1;
