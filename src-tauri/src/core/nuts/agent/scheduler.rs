//! The application-owned board scheduler reuses the manual Agent dispatch path.
use std::{
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use serde_json::{json, Value};

use super::{open, Result};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS nuts_watch_periods (
    board_id TEXT PRIMARY KEY, advice_minutes INTEGER NOT NULL DEFAULT 1440
);
UPDATE nuts_watch_periods SET advice_minutes=1440
WHERE advice_minutes < 1440 OR advice_minutes % 1440 != 0;
CREATE TABLE IF NOT EXISTS nuts_board_research (
    board_id TEXT PRIMARY KEY, generation TEXT NOT NULL, brief TEXT NOT NULL, provider TEXT NOT NULL DEFAULT 'codex',
    hours INTEGER NOT NULL, due INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL DEFAULT 'queued'
);
CREATE TABLE IF NOT EXISTS nuts_board_suggestions (
    id TEXT PRIMARY KEY, board_id TEXT NOT NULL, proposal TEXT NOT NULL, materials TEXT NOT NULL,
    UNIQUE(board_id, proposal, materials)
);
CREATE TABLE IF NOT EXISTS nuts_board_assist (
    board_id TEXT PRIMARY KEY, provider TEXT NOT NULL, generation TEXT NOT NULL,
    due INTEGER NOT NULL DEFAULT 0, digest TEXT, suggestion TEXT, failed INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS nuts_agent_schedules (
    board_id TEXT PRIMARY KEY, provider TEXT NOT NULL, enabled INTEGER NOT NULL,
    running_issue TEXT, error TEXT
);";

#[derive(Serialize)]
pub struct Status {
    provider: Option<String>,
    enabled: bool,
    running_issue: Option<String>,
    error: Option<String>,
    open_count: i64,
}

pub(super) struct Candidate {
    pub(super) board: String,
    pub(super) issue: String,
    pub(super) provider: String,
}

const OPEN_ON_BOARD: &str = "
    SELECT i.id FROM issues i LEFT JOIN nuts_issue_boards b ON b.issue_id=i.id
    LEFT JOIN nuts_open_order o ON o.issue_id=i.id
    WHERE i.status='open' AND NOT EXISTS (SELECT 1 FROM nuts_archived_issues a WHERE a.issue_id=i.id)
      AND NOT EXISTS (SELECT 1 FROM nuts_document_revisions r WHERE r.issue_id=i.id)
      AND COALESCE(b.board_id,'default')=";

fn open_count(db: &Connection, board: &str) -> Result<i64> {
    db.query_row(
        &format!("SELECT COUNT(*) FROM ({OPEN_ON_BOARD}?1)"),
        [board],
        |row| row.get(0),
    )
    .map_err(|error| error.to_string())
}

pub fn status(dir: &Path, board: &str) -> Result<Status> {
    let db = open(dir)?;
    let (provider, enabled, running_issue, error) = db.query_row(
        "SELECT provider, enabled, running_issue, error FROM nuts_agent_schedules WHERE board_id=?1",
        [board], |row| Ok((Some(row.get(0)?), row.get(1)?, row.get(2)?, row.get(3)?)),
    ).optional().map_err(|error| error.to_string())?.unwrap_or_default();
    Ok(Status {
        provider,
        enabled,
        running_issue,
        error,
        open_count: open_count(&db, board)?,
    })
}

pub fn active_event(dir: &Path) -> Result<Option<Value>> {
    let id = super::active()
        .lock()
        .map_err(|error| error.to_string())?
        .as_ref()
        .map(|task| task.key.clone());
    let Some(id) = id else {
        return Ok(None);
    };
    let db =
        Connection::open_with_flags(dir.join("nuts.sqlite3"), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|error| error.to_string())?;
    db.busy_timeout(Duration::from_secs(1))
        .map_err(|error| error.to_string())?;
    db.query_row(
        "SELECT board_id,provider FROM nuts_agent_schedules WHERE running_issue=?1",
        [&id],
        |row| {
            Ok(
                json!({"type":"progress","board_id":row.get::<_, String>(0)?,"issue_id":id,
            "provider":row.get::<_, String>(1)?,"event":{"type":"stage","stage":"working"}}),
            )
        },
    )
    .optional()
    .map_err(|error| error.to_string())
}

// Timing is independent of enablement. A change here must never start an Agent.
pub fn periods(dir: &Path, board: &str, task: Option<&str>, minutes: Option<i64>) -> Result<Value> {
    let mut db = open(dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e| e.to_string())?;
    super::super::board::ensure_board(&tx, board)?;
    match (task, minutes) {
        (None, None) => (),
        (Some("advice"), Some(n @ 1440..=525600)) if n % 1440 == 0 => {
            tx.execute("INSERT INTO nuts_watch_periods(board_id,advice_minutes) VALUES(?1,?2)
                ON CONFLICT(board_id) DO UPDATE SET advice_minutes=?2",params![board,n]).map_err(|e|e.to_string())?;
            tx.execute("UPDATE nuts_board_assist SET due=unixepoch()+?2*60 WHERE board_id=?1",
                params![board,n]).map_err(|e|e.to_string())?;
        }
        _ => return Err("INVALID_PERIOD".into()),
    }
    let result = tx.query_row("SELECT advice_minutes FROM nuts_watch_periods WHERE board_id=?1",
        [board], |r| Ok(json!({"advice":r.get::<_,i64>(0)?})))
        .optional().map_err(|e|e.to_string())?.unwrap_or_else(|| json!({"advice":1440}));
    tx.commit().map_err(|e|e.to_string())?;
    Ok(result)
}

pub fn set(
    dir: &Path,
    board: &str,
    provider: Option<&str>,
    expected_count: Option<i64>,
) -> Result<()> {
    if let Some(provider) = provider {
        super::validate_provider(provider)?;
        if !super::available_and_connected(dir, provider) {
            return Err("NUTS_SCHEDULE_AGENT_UNAVAILABLE".into());
        }
    }
    let mut db = open(dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    super::super::board::ensure_board(&tx, board)?;
    if let Some(provider) = provider {
        if expected_count != Some(open_count(&tx, board)?) {
            return Err("NUTS_SCHEDULE_QUEUE_CHANGED".into());
        }
        let changed = tx
            .execute(
                "INSERT INTO nuts_agent_schedules (board_id,provider,enabled) VALUES (?1,?2,1)
             ON CONFLICT(board_id) DO UPDATE SET provider=?2,enabled=1,error=NULL
             WHERE running_issue IS NULL",
                params![board, provider],
            )
            .map_err(|error| error.to_string())?;
        if changed == 0 {
            return Err("NUTS_SCHEDULE_RUNNING".into());
        }
    } else {
        tx.execute(
            "UPDATE nuts_agent_schedules SET enabled=0,error=NULL WHERE board_id=?1",
            [board],
        )
        .map_err(|error| error.to_string())?;
    }
    tx.commit().map_err(|error| error.to_string())
}

fn candidates(dir: &Path) -> Result<Vec<Candidate>> {
    let path = dir.join("nuts.sqlite3");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| error.to_string())?;
    db.busy_timeout(Duration::from_secs(1))
        .map_err(|error| error.to_string())?;
    let mut statement = db.prepare(&format!(
        "SELECT s.board_id,
          ({OPEN_ON_BOARD}s.board_id ORDER BY o.seq IS NOT NULL,COALESCE(o.seq,i.rowid),i.rowid LIMIT 1), s.provider
         FROM nuts_agent_schedules s JOIN nuts_boards b ON b.id=s.board_id
         WHERE s.enabled=1 AND s.error IS NULL AND s.running_issue IS NULL ORDER BY s.board_id"
    )).map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            let Some(issue) = row.get::<_, Option<String>>(1)? else {
                return Ok(None);
            };
            Ok(Some(Candidate {
                board: row.get(0)?,
                issue,
                provider: row.get(2)?,
            }))
        })
        .map_err(|error| error.to_string())?;
    rows.filter_map(|row| row.transpose())
        .collect::<rusqlite::Result<_>>()
        .map_err(|error| error.to_string())
}

// Called inside the same write transaction that claims the issue.
pub(super) fn begin(db: &Connection, candidate: &Candidate) -> Result<bool> {
    let sql = format!(
        "UPDATE nuts_agent_schedules SET running_issue=?3
         WHERE board_id=?1 AND provider=?2 AND enabled=1 AND running_issue IS NULL AND error IS NULL
         AND EXISTS (SELECT 1 FROM ({OPEN_ON_BOARD}?1) WHERE id=?3)"
    );
    db.execute(
        &sql,
        params![candidate.board, candidate.provider, candidate.issue],
    )
    .map(|count| count == 1)
    .map_err(|error| error.to_string())
}

pub(super) fn finish(db: &Connection, candidate: &Candidate, error: Option<&str>) -> Result<()> {
    db.execute(
        "UPDATE nuts_agent_schedules SET running_issue=NULL,error=CASE WHEN enabled=1 THEN ?3 END
         WHERE board_id=?1 AND running_issue=?2",
        params![candidate.board, candidate.issue, error],
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}

// A failure before the claim commits also pauses the board if the same issue
// is still eligible. A concurrent disable or external claim takes precedence.
fn pause_unclaimed(dir: &Path, candidate: &Candidate, error: &str) -> Result<()> {
    let sql = format!(
        "UPDATE nuts_agent_schedules SET error=?4
         WHERE board_id=?1 AND provider=?2 AND enabled=1 AND running_issue IS NULL AND error IS NULL
         AND EXISTS (SELECT 1 FROM ({OPEN_ON_BOARD}?1) WHERE id=?3)"
    );
    open(dir)?
        .execute(
            &sql,
            params![candidate.board, candidate.provider, candidate.issue, error],
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn recover(dir: &Path) -> Result<()> {
    super::recover_interrupted(dir)?;
    open(dir)?.execute("UPDATE nuts_board_research SET status='failed' WHERE status='running'", [])
        .map_err(|e| e.to_string())?;
    open(dir)?.execute(
        "UPDATE nuts_agent_schedules SET running_issue=NULL,error=CASE WHEN enabled=1 THEN 'NUTS_SCHEDULE_INTERRUPTED' END
         WHERE running_issue IS NOT NULL", [],
    ).map(|_| ()).map_err(|error| error.to_string())
}

fn tick(dir: &Path, mut emit: impl FnMut(Value)) -> Result<()> {
    if super::busy() {
        return Ok(());
    }
    for candidate in candidates(dir)? {
        let result = super::dispatch_inner(
            dir,
            &candidate.issue,
            &candidate.provider,
            Some(&candidate),
            |event| {
                if event["type"] == "stage" {
                    emit(
                        json!({"type":"progress","board_id":candidate.board,"issue_id":candidate.issue,"provider":candidate.provider,"event":event}),
                    );
                }
            },
        );
        match result {
            Ok(None) => continue,
            Ok(Some(version)) => emit(
                json!({"type":"finished","board_id":candidate.board,"issue_id":candidate.issue,"provider":candidate.provider,"version":version}),
            ),
            Err(error) => {
                if let Err(pause_error) = pause_unclaimed(dir, &candidate, &error) {
                    eprintln!("NUTS local scheduler could not pause the board: {pause_error}");
                }
                emit(
                    json!({"type":"finished","board_id":candidate.board,"issue_id":candidate.issue,"provider":candidate.provider,"error":error}),
                );
            }
        }
        return Ok(());
    }
    if let Some(board) = super::research::tick(dir)? {
        emit(json!({"type":"research","board_id":board}));
        return Ok(());
    }
    super::assist::tick(dir)
}

pub fn start(dir: PathBuf, emit: impl Fn(Value) + Send + 'static) {
    if !cfg!(target_os = "macos") {
        return;
    }
    thread::spawn(move || {
        let mut recovered = false;
        while !super::stopping() {
            thread::sleep(Duration::from_secs(15));
            if super::stopping() {
                break;
            }
            if !recovered {
                if let Err(error) = recover(&dir) {
                    eprintln!("NUTS local scheduler recovery failed: {error}");
                    continue;
                }
                recovered = true;
            }
            if let Err(error) = tick(&dir, &emit) {
                eprintln!("NUTS local scheduler could not check the queue: {error}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enable_fixture(dir: &Path) -> Connection {
        let db = open(dir).unwrap();
        db.execute("INSERT INTO nuts_agent_schedules (board_id,provider,enabled) VALUES ('default','codex',1)", []).unwrap();
        db
    }

    fn issue(dir: &Path, title: &str) -> String {
        super::super::super::create(dir, title, "source.md", "Fictional queue fixture").unwrap()
    }

    #[test]
    fn advice_period_never_delays_dispatch() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let db = enable_fixture(dir);
        issue(dir, "A");
        db.execute("INSERT INTO nuts_board_assist(board_id,provider,generation) VALUES('default','codex','test')", []).unwrap();
        let config = periods(dir, "default", Some("advice"), Some(5760)).unwrap();
        assert_eq!(config, json!({"advice":5760}));
        let remaining:i64 = db.query_row("SELECT due-unixepoch() FROM nuts_board_assist", [], |row| row.get(0)).unwrap();
        assert!((345590..=345600).contains(&remaining));
        assert!(periods(dir, "default", Some("dispatch"), Some(30)).is_err());
        for invalid in [0, 60, 1441, 366 * 1440] {
            assert!(periods(dir, "default", Some("advice"), Some(invalid)).is_err());
        }
        assert_eq!(candidates(dir).unwrap().len(), 1);
    }

    #[test]
    fn queue_check_ignores_empty_archived_and_externally_claimed_issues() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let db = enable_fixture(dir);
        assert!(candidates(dir).unwrap().is_empty());
        let archived = issue(dir, "Archived");
        // Keep an archived legacy row marked open to exercise the defensive filter.
        db.execute(
            "INSERT INTO nuts_archived_issues VALUES (?1,'fixture')",
            [&archived],
        )
        .unwrap();
        let first = issue(dir, "First open");
        let second = issue(dir, "Next open");
        assert_eq!(status(dir, "default").unwrap().open_count, 2);
        let stale = candidates(dir).unwrap().remove(0);
        assert_eq!(stale.issue, first);
        let external = super::super::super::claim(dir, &first, None).unwrap();
        assert!(!begin(&db, &stale).unwrap());
        let next = candidates(dir).unwrap().remove(0);
        assert_eq!(next.issue, second);
        assert!(begin(&db, &next).unwrap());
        finish(&db, &next, Some("cancelled")).unwrap();
        assert!(candidates(dir).unwrap().is_empty());
        assert_eq!(
            status(dir, "default").unwrap().error.as_deref(),
            Some("cancelled")
        );
        super::super::super::submit(dir, &first, &external.token, "# External result").unwrap();
        set(dir, "default", None, None).unwrap();
        assert!(!status(dir, "default").unwrap().enabled);
    }

    #[test]
    fn restart_pauses_interrupted_schedule_and_keeps_the_issue_open() {
        let _test_slot = super::super::serialize_agent_test();
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let db = enable_fixture(dir);
        let id = issue(dir, "Interrupted fixture");
        let candidate = candidates(dir).unwrap().remove(0);
        assert!(begin(&db, &candidate).unwrap());
        let claim = super::super::super::claim(dir, &id, None).unwrap();
        db.execute(
            "INSERT INTO nuts_agent_runs (issue_id,token,state) VALUES (?1,?2,'running')",
            params![id, claim.token],
        )
        .unwrap();
        recover(dir).unwrap();
        let state = status(dir, "default").unwrap();
        assert_eq!(state.open_count, 1);
        assert_eq!(state.error.as_deref(), Some("NUTS_SCHEDULE_INTERRUPTED"));
        assert!(candidates(dir).unwrap().is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn live_local_scheduler() {
        let _test_slot = super::super::serialize_agent_test();
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let provider =
            std::env::var("NUTBOOK_SCHEDULER_TEST_PROVIDER").unwrap_or_else(|_| "codex".into());
        if provider == "workbuddy" {
            let profile = PathBuf::from(
                std::env::var_os("NUTBOOK_AGENT_TEST_PROFILE")
                    .expect("Set isolated WorkBuddy profile"),
            );
            let root = super::super::root(dir);
            super::super::private_dir(&root).unwrap();
            std::os::unix::fs::symlink(profile.join("login-home"), root.join("home")).unwrap();
            std::os::unix::fs::symlink(profile.join("login-profile"), root.join("profile"))
                .unwrap();
        }
        super::super::connect_to(dir, &provider, |_| {}).unwrap();
        set(dir, "default", Some(&provider), Some(0)).unwrap();
        let mut events = Vec::new();
        tick(dir, |event| events.push(event)).unwrap();
        assert!(events.is_empty());

        let id = super::super::super::create(dir, "Fictional scheduler acceptance", "source.md",
            "Return a short Markdown report about the fictional station identifier violet-loop-2089. Preserve that exact identifier.").unwrap();
        assert!(set(dir, "default", Some(&provider), Some(0)).is_err());
        tick(dir, |event| events.push(event)).unwrap();
        assert_eq!(events.last().unwrap()["version"], 1);
        assert!(super::super::super::drafts(dir, &id).unwrap()[0]
            .markdown
            .contains("violet-loop-2089"));

        let broken = issue(dir, "Broken attachment should pause");
        let path = dir.join("broken.pdf");
        std::fs::write(&path, b"not a PDF").unwrap();
        super::super::super::materials::import_for_issue(dir, "default", &broken, &path).unwrap();
        events.clear();
        tick(dir, |event| events.push(event)).unwrap();
        assert!(events.last().unwrap()["error"]
            .as_str()
            .unwrap()
            .starts_with("NUTS_ATTACHMENT:"));
        assert!(status(dir, "default").unwrap().error.is_some());
        events.clear();
        tick(dir, |event| events.push(event)).unwrap();
        assert!(events.is_empty());
    }
}
