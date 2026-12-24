-- How much of what the whole account may do in a day somebody has used (`key`: a person or an Organisation; `day`: days since the epoch, UTC).
CREATE TABLE quota (
  key TEXT NOT NULL,
  day INTEGER NOT NULL,
  used INTEGER NOT NULL,
  PRIMARY KEY (key, day)
) WITHOUT ROWID;

-- What strangers can make the server write, at one row each instead of two (a text key of its own counts as a second row). Both tables hold
-- only what is forgotten within minutes, so they are made anew instead of copied.
DROP TABLE throttle;
CREATE TABLE throttle (
  key TEXT PRIMARY KEY,
  failures INTEGER NOT NULL,
  window_start INTEGER NOT NULL,
  locked_until INTEGER
) WITHOUT ROWID;

DROP TABLE challenges;
CREATE TABLE challenges (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('passkey-register', 'passkey-sign-in')),
  person_id TEXT,
  challenge TEXT NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
