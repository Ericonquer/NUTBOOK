use std::{fs, path::Path, process::Command};

use nutbook_backend::core::nuts::{self, candidates};
use serde_json::{json, Value};

fn run(data: &Path, args: &[&str], success: bool) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_nutbook-cli-bin"))
        .env("NUTBOOK_APP_DATA_DIR", data)
        .arg("nuts")
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        success,
        "{:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(if success {
        &output.stdout
    } else {
        &output.stderr
    })
    .unwrap()
}

#[test]
fn feedback_round_trip_through_agent_cli_preserves_delivery_and_creates_from_latest() {
    let workspace = tempfile::tempdir().unwrap();
    let data = workspace.path();
    let batch = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tests/fixtures/nuts/weibo-candidate-feedback.json"
    );
    let revised = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tests/fixtures/nuts/weibo-candidate-revision.json"
    );
    let source = run(data, &["intake", "default", batch], true);
    let candidate = |receipt: &Value, key: &str| {
        receipt["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["item"]["key"] == key)
            .unwrap()
            .clone()
    };
    let original = candidate(&source, "commute-noise");
    let id = original["id"].as_str().unwrap();
    let sibling = candidate(&source, "book-swap");
    let sibling_id = sibling["id"].as_str().unwrap();
    candidates::decide(data, "default", sibling_id, "place").unwrap();
    assert!(candidates::request_revision(data, "default", sibling_id, 1, "补来源").is_err());
    let baseline = run(data, &["candidates", "default"], true);
    let sibling = candidate(&baseline[0], "book-swap");

    assert!(candidates::request_revision(data, "default", id, 1, "  ").is_err());
    candidates::request_revision(data, "default", id, 1, "核对来源，收窄结论").unwrap();
    assert!(candidates::request_revision(data, "default", id, 1, "重复").is_err());
    assert!(candidates::decide(data, "default", id, "place").is_err());
    let (first, second) = std::thread::scope(|scope| {
        let claim = || run(data, &["claim-candidate", "default", id], true);
        let first = scope.spawn(claim);
        let second = scope.spawn(claim);
        (first.join().unwrap(), second.join().unwrap())
    });
    assert_ne!(first.is_null(), second.is_null());
    let claim = if first.is_null() { second } else { first };
    assert_eq!(claim["feedback"], "核对来源，收窄结论");
    assert_eq!(claim["item"], original["item"]);
    assert_eq!(claim["version"], 2);
    let token = claim["token"].as_str().unwrap();
    let invalid = data.join("invalid.json");
    fs::write(&invalid, "{}").unwrap();
    run(
        data,
        &[
            "submit-candidate",
            "default",
            id,
            token,
            invalid.to_str().unwrap(),
        ],
        false,
    );
    candidates::withdraw_revision(data, "default", id, 2).unwrap();
    run(
        data,
        &["submit-candidate", "default", id, token, revised],
        false,
    );
    candidates::request_revision(data, "default", id, 1, "补来源并收窄结论").unwrap();
    assert!(candidates::withdraw_revision(data, "default", id, 2).is_err());

    let expired = run(data, &["claim-candidate", "default"], true);
    // Move the saved expiry into the past without waiting an hour.
    let db = rusqlite::Connection::open(data.join("nuts.sqlite3")).unwrap();
    db.execute(
        "UPDATE nuts_candidate_revisions SET expires_at=0 WHERE candidate_id=?1 AND version=3",
        [id],
    )
    .unwrap();
    drop(db);
    run(
        data,
        &[
            "submit-candidate",
            "default",
            id,
            expired["token"].as_str().unwrap(),
            revised,
        ],
        false,
    );
    let claim = run(data, &["claim-candidate", "default"], true);
    let token = claim["token"].as_str().unwrap();
    assert_ne!(claim["token"], expired["token"]);
    assert_eq!(claim["candidate_id"], id);
    assert_eq!(claim["version"], 3);
    let submit = ["submit-candidate", "default", id, token, revised];
    assert_eq!(run(data, &submit, true), json!({ "version": 3 }));
    assert_eq!(run(data, &submit, true), json!({ "version": 3 }));
    let conflict = data.join("conflict.json");
    let mut item: Value = serde_json::from_str(&fs::read_to_string(revised).unwrap()).unwrap();
    item["title"] = json!("冲突标题");
    fs::write(&conflict, item.to_string()).unwrap();
    run(
        data,
        &[
            "submit-candidate",
            "default",
            id,
            token,
            conflict.to_str().unwrap(),
        ],
        false,
    );

    let reloaded = run(data, &["candidates", "default"], true);
    let retry = run(data, &["intake", "default", batch], true);
    assert_eq!(reloaded, json!([retry]));
    assert_eq!(retry["id"], source["id"]);
    assert_eq!(candidate(&retry, "book-swap"), sibling);
    let latest = candidate(&retry, "commute-noise");
    assert_eq!(latest["original"], original["item"]);
    assert_eq!(latest["revisions"][0]["state"], "withdrawn");
    assert_eq!(latest["revisions"][1]["state"], "submitted");
    assert!(latest["revisions"][1].get("token").is_none());
    assert!(latest["card_id"].is_null());
    assert_eq!(run(data, &["claim-next"], true), Value::Null);
    assert!(candidates::create_issue(data, "default", id, None, 1, "旧标题", None, "", Default::default()).is_err());
    let issue = candidates::create_issue(
        data,
        "default",
        id,
        None,
        3,
        latest["item"]["title"].as_str().unwrap(),
        None,
        "写成观察提纲",
        Default::default(),
    )
    .unwrap();
    assert_eq!(run(data, &["claim-next"], true), Value::Null);
    nuts::board::open_issue(data, &issue).unwrap();
    let issue_claim = run(data, &["claim", &issue], true);
    assert!(issue_claim["source"].as_str().unwrap().contains("修订稿"));
    assert!(!issue_claim["source"].as_str().unwrap().contains("## 原稿"));
}
