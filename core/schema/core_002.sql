-- Each audit event carries a hash of itself and the one before it, so an event
-- that is edited, removed or moved breaks the chain from that point on.
-- Older events are hashed by the app right after this migration runs.
ALTER TABLE audit_event ADD COLUMN hash TEXT;
-- Still append-only: no field may change, and a hash may only be filled in once.
DROP TRIGGER IF EXISTS audit_no_update;
CREATE TRIGGER audit_no_update BEFORE UPDATE OF seq,event_id,device_id,lamport,at,command,payload_json,source ON audit_event
BEGIN SELECT RAISE(ABORT, 'audit is append-only'); END;
CREATE TRIGGER audit_hash_once BEFORE UPDATE OF hash ON audit_event WHEN OLD.hash IS NOT NULL
BEGIN SELECT RAISE(ABORT, 'audit is append-only'); END;
