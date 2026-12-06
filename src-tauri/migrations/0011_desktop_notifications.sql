CREATE TABLE desktop_notifications (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    result TEXT NOT NULL CHECK (result IN ('success', 'warning', 'failure')),
    target_path TEXT,
    detail TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    read_at TEXT,
    CHECK ((result = 'failure') = (target_path IS NULL))
);

CREATE INDEX desktop_notifications_inbox
    ON desktop_notifications (read_at, created_at DESC);

CREATE TABLE desktop_notification_preferences (
    key TEXT PRIMARY KEY
);
