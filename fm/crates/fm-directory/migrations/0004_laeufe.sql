-- A right, or an invitation, for the guests of one Lauf (scope_kind is 'aktion' then: the table allows no further kind, and a server that does not know
-- this column does not know the role 'guest' either, so it grants nothing).
ALTER TABLE grants ADD COLUMN lauf_id TEXT;
ALTER TABLE invites ADD COLUMN lauf_id TEXT;
