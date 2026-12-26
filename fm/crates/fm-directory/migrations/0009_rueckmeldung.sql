-- The list of the Meldungen of an Aktion begins with those that are open, however old they are. Without this index a page of it would sort all of them.
CREATE INDEX meldungen_open_first ON meldungen (aktion_id, (done_at IS NOT NULL), at DESC, id DESC);
