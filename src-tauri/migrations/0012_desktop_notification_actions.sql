ALTER TABLE desktop_notifications RENAME TO desktop_notifications_v11;
DROP INDEX desktop_notifications_inbox;

CREATE TABLE desktop_notifications (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    task TEXT NOT NULL,
    result TEXT NOT NULL CHECK (result IN ('success', 'warning', 'failure')),
    action_json TEXT NOT NULL,
    detail TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    read_at TEXT
);

INSERT INTO desktop_notifications (id, title, task, result, action_json, detail, created_at, read_at)
SELECT id, title, 'pdf', result,
       CASE WHEN target_path IS NULL THEN '{"kind":"detail"}'
            ELSE json_object('kind', 'files', 'paths', json_array(target_path)) END,
       detail, created_at, read_at
FROM desktop_notifications_v11 ORDER BY rowid;

DROP TABLE desktop_notifications_v11;
CREATE INDEX desktop_notifications_inbox ON desktop_notifications (read_at, created_at DESC);

CREATE TABLE desktop_notification_cursors (
    source TEXT PRIMARY KEY,
    sequence INTEGER NOT NULL
);
