-- How much of what the whole account may do in a day somebody has used (`key`: a person or an Organisation; `day`: days since the epoch, UTC).
CREATE TABLE quota (
  key TEXT NOT NULL,
  day INTEGER NOT NULL,
  used INTEGER NOT NULL,
  PRIMARY KEY (key, day)
) WITHOUT ROWID;
