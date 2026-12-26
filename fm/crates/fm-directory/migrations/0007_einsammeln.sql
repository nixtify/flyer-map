-- The link everybody collects with (the Abhol-Link) can be shown again: its code, sealed under the server key. Every other invitation shows its code once
-- and has none here.
ALTER TABLE invites ADD COLUMN code_sealed TEXT;
