-- Separate native preview database; never migrate the existing launcher DB.
CREATE TABLE native_preview_events (
 event_id TEXT NOT NULL PRIMARY KEY CHECK(length(event_id)=36),
 body_sha256 TEXT NOT NULL CHECK(length(body_sha256)=64),
 created_at INTEGER NOT NULL CHECK(created_at>=0),
 kind TEXT NOT NULL CHECK(kind IN ('streaming_preview_snapshot','streaming_plan_replay','feedback','crash')),
 body TEXT NOT NULL CHECK(length(CAST(body AS BLOB)) BETWEEN 1 AND 163840)
) WITHOUT ROWID;
CREATE INDEX native_preview_events_expiry ON native_preview_events(created_at);
