-- Single capabilities added to a role or taken from it for one person (names, separated by spaces). Also what an invitation hands on.
ALTER TABLE grants ADD COLUMN plus TEXT NOT NULL DEFAULT '';
ALTER TABLE grants ADD COLUMN minus TEXT NOT NULL DEFAULT '';
ALTER TABLE invites ADD COLUMN plus TEXT NOT NULL DEFAULT '';
ALTER TABLE invites ADD COLUMN minus TEXT NOT NULL DEFAULT '';
