-- Isolated preview binding. Do not apply to the existing benchmark DB.
CREATE TABLE preview_events (
  event_id TEXT NOT NULL PRIMARY KEY CHECK(length(event_id)=36),
  body_sha256 TEXT NOT NULL CHECK(length(body_sha256)=64),
  created_at INTEGER NOT NULL CHECK(created_at>=0),
  kind TEXT NOT NULL CHECK(kind IN ('feedback','performance','crash')),
  body TEXT NOT NULL CHECK(length(CAST(body AS BLOB)) BETWEEN 1 AND 65536)
) WITHOUT ROWID;
CREATE INDEX preview_events_expiry ON preview_events(created_at);
