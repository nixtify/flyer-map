-- The link everybody collects with (the Abhol-Link) can be shown again: its code, sealed under the server key. Every other invitation shows its code once
-- and has none here.
ALTER TABLE invites ADD COLUMN code_sealed TEXT;
-- At most one per Aktion, so that two requests at once cannot both make one.
CREATE UNIQUE INDEX invites_abhollink ON invites(org_id, aktion_id) WHERE code_sealed IS NOT NULL;
