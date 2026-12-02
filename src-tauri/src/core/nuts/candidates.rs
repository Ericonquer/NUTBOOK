use std::{collections::HashSet, path::Path};

use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{board, open, Result};

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS nuts_candidates (
 id TEXT PRIMARY KEY, board_id TEXT NOT NULL, batch_id TEXT NOT NULL,
 item_key TEXT NOT NULL, payload TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'pending',
 card_id TEXT, UNIQUE(board_id, batch_id, item_key)
 );
CREATE TABLE IF NOT EXISTS nuts_candidate_batches (
 id TEXT PRIMARY KEY, board_id TEXT NOT NULL, batch_id TEXT NOT NULL,
 title TEXT NOT NULL, summary TEXT NOT NULL, request TEXT,
 UNIQUE(board_id,batch_id)
);
INSERT OR IGNORE INTO nuts_candidate_batches (id,board_id,batch_id,title,summary)
 SELECT MIN(id),board_id,batch_id,batch_id,'' FROM nuts_candidates GROUP BY board_id,batch_id;";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    batch_id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    summary: String,
    items: Vec<Item>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    key: String,
    title: String,
    markdown: String,
    #[serde(default)]
    url: Option<String>,
    reason: String,
}

#[derive(Serialize)]
pub struct Candidate {
    id: String,
    batch_id: String,
    item: Item,
    state: String,
    card_id: Option<String>,
    issue_id: Option<String>,
}

fn list_in(db: &rusqlite::Connection, board_id: &str) -> Result<Vec<Candidate>> {
    let mut query = db
        .prepare(
            "SELECT c.id, c.batch_id, c.payload,
         CASE WHEN b.issue_id IS NOT NULL THEN 'issue'
              WHEN c.card_id IS NOT NULL AND b.id IS NULL THEN 'removed'
              ELSE c.state END, c.card_id, b.issue_id
         FROM nuts_candidates c LEFT JOIN board_cards b ON b.id=c.card_id
         WHERE c.board_id=?1 ORDER BY c.rowid DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = query
        .query_map([board_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    rows.map(|row| {
        let (id, batch_id, payload, state, card_id, issue_id) = row.map_err(|e| e.to_string())?;
        let item = serde_json::from_str(&payload).map_err(|e| e.to_string())?;
        Ok(Candidate {
            id,
            batch_id,
            item,
            state,
            card_id,
            issue_id,
        })
    })
    .collect()
}

pub fn list(data_dir: &Path, board_id: &str) -> Result<Vec<Candidate>> {
    let db = open(data_dir)?;
    board::ensure_board(&db, board_id)?;
    list_in(&db, board_id)
}

#[derive(Serialize)]
pub struct Delivery {
    pub id: String,
    pub batch_id: String,
    title: String,
    summary: String,
    items: Vec<Candidate>,
}

pub fn deliveries(data_dir: &Path, board_id: &str) -> Result<Vec<Delivery>> {
    let mut db = open(data_dir)?;
    let tx = db.transaction().map_err(|e| e.to_string())?;
    board::ensure_board(&tx, board_id)?;
    let mut items = list_in(&tx, board_id)?;
    let mut query = tx.prepare("SELECT id,batch_id,title,summary FROM nuts_candidate_batches WHERE board_id=?1 ORDER BY rowid DESC").map_err(|e| e.to_string())?;
    let rows = query
        .query_map([board_id], |row| {
            Ok(Delivery {
                id: row.get(0)?,
                batch_id: row.get(1)?,
                title: row.get(2)?,
                summary: row.get(3)?,
                items: vec![],
            })
        })
        .map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for row in rows {
        let mut delivery = row.map_err(|e| e.to_string())?;
        let mut remaining = Vec::new();
        for item in items {
            if item.batch_id == delivery.batch_id {
                delivery.items.push(item);
            } else {
                remaining.push(item);
            }
        }
        items = remaining;
        result.push(delivery);
    }
    Ok(result)
}

pub fn intake_delivery(data_dir: &Path, board_id: &str, batch: Batch) -> Result<Delivery> {
    let batch_id = batch.batch_id.clone();
    intake(data_dir, board_id, batch)?;
    deliveries(data_dir, board_id)?
        .into_iter()
        .find(|entry| entry.batch_id == batch_id)
        .ok_or_else(|| "Delivery is no longer available".into())
}

pub fn intake(data_dir: &Path, board_id: &str, mut batch: Batch) -> Result<Vec<Candidate>> {
    if batch.batch_id.trim().is_empty()
        || batch.batch_id.len() > 200
        || batch.title.chars().count() > 200
        || batch.summary.chars().count() > 4000
        || batch.items.is_empty()
        || batch.items.len() > 100
    {
        return Err("Provide a batch ID up to 200 bytes and 1 to 100 candidates".into());
    }
    let mut keys = HashSet::new();
    for item in &batch.items {
        if item.key.trim().is_empty()
            || item.key.len() > 200
            || !keys.insert(&item.key)
            || item.title.trim().is_empty()
            || item.title.chars().count() > 200
            || item.reason.trim().is_empty()
            || item.reason.chars().count() > 1000
        {
            return Err("Each candidate needs a unique key, title up to 200 characters and reason up to 1000 characters".into());
        }
        super::validate_markdown(&item.markdown)?;
        if let Some(link) = &item.url {
            let url = url::Url::parse(link).map_err(|_| "Invalid candidate URL")?;
            if link.len() > 4096
                || !matches!(url.scheme(), "http" | "https")
                || !url.has_host()
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err("Candidate URLs must use HTTP or HTTPS without credentials".into());
            }
        }
    }
    let mut db = open(data_dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    board::ensure_board(&tx, board_id)?;
    batch.items.sort_by(|a, b| a.key.cmp(&b.key));
    let request = serde_json::to_string(&batch).map_err(|e| e.to_string())?;
    let existing: Option<Option<String>> = tx
        .query_row(
            "SELECT request FROM nuts_candidate_batches WHERE board_id=?1 AND batch_id=?2",
            params![board_id, batch.batch_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(Some(previous)) = existing {
        if previous != request {
            return Err(
                "Delivery conflicts with this batch ID. Retry the original delivery.".into(),
            );
        }
    }
    let title = if batch.title.trim().is_empty() {
        &batch.batch_id
    } else {
        &batch.title
    };
    tx.execute("INSERT INTO nuts_candidate_batches (id,board_id,batch_id,title,summary,request) VALUES (?1,?2,?3,?4,?5,?6)
        ON CONFLICT(board_id,batch_id) DO UPDATE SET title=excluded.title,summary=excluded.summary,request=excluded.request",
        params![Uuid::new_v4().to_string(),board_id,batch.batch_id,title,batch.summary,request]).map_err(|e| e.to_string())?;
    for item in &batch.items {
        let payload = serde_json::to_string(item).map_err(|e| e.to_string())?;
        let existing: Option<String> = tx.query_row(
            "SELECT payload FROM nuts_candidates WHERE board_id=?1 AND batch_id=?2 AND item_key=?3",
            params![board_id, batch.batch_id, item.key], |row| row.get(0),
        ).optional().map_err(|e| e.to_string())?;
        if let Some(existing) = existing {
            if existing != payload {
                return Err(format!(
                    "Candidate content conflicts with existing key: {}",
                    item.key
                ));
            }
        } else {
            tx.execute("INSERT INTO nuts_candidates (id,board_id,batch_id,item_key,payload) VALUES (?1,?2,?3,?4,?5)",
                params![Uuid::new_v4().to_string(), board_id, batch.batch_id, item.key, payload]).map_err(|e| e.to_string())?;
        }
    }
    let result = list_in(&tx, board_id)?
        .into_iter()
        .filter(|c| c.batch_id == batch.batch_id)
        .collect();
    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}

pub fn decide(data_dir: &Path, board_id: &str, id: &str, action: &str) -> Result<()> {
    if !matches!(action, "hold" | "pending" | "place") {
        return Err("Unknown candidate action".into());
    }
    let mut db = open(data_dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    board::ensure_board(&tx, board_id)?;
    decide_in(&tx, board_id, id, action, None)?;
    tx.commit().map_err(|e| e.to_string())
}

pub fn decide_many(
    data_dir: &Path,
    board_id: &str,
    batch_id: &str,
    ids: &[String],
    action: &str,
) -> Result<()> {
    if ids.is_empty() || ids.len() > 100 || !matches!(action, "place" | "hold" | "pending") {
        return Err("Select 1 to 100 candidates and a valid action".into());
    }
    let mut db = open(data_dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    board::ensure_board(&tx, board_id)?;
    for id in ids {
        let belongs: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM nuts_candidates c JOIN nuts_candidate_batches b ON c.board_id=b.board_id AND c.batch_id=b.batch_id WHERE c.id=?1 AND b.id=?2 AND b.board_id=?3)",
            params![id,batch_id,board_id], |row| row.get(0)).map_err(|e| e.to_string())?;
        if !belongs {
            return Err("Selection no longer belongs to this delivery".into());
        }
        decide_in(&tx, board_id, id, action, None)?;
    }
    tx.commit().map_err(|e| e.to_string())
}

pub fn restore_removed(
    data_dir: &Path,
    board_id: &str,
    id: &str,
    removed_card_id: &str,
) -> Result<()> {
    let mut db = open(data_dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    board::ensure_board(&tx, board_id)?;
    decide_in(&tx, board_id, id, "place", Some(removed_card_id))?;
    tx.commit().map_err(|e| e.to_string())
}

pub fn create_issue(
    data_dir: &Path,
    board_id: &str,
    id: &str,
    expected_card_id: Option<&str>,
    title: &str,
    template: Option<&str>,
    goal: &str,
) -> Result<String> {
    let mut db = open(data_dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    board::ensure_board(&tx, board_id)?;
    let card: Option<String> = tx
        .query_row(
            "SELECT card_id FROM nuts_candidates WHERE board_id=?1 AND id=?2",
            params![board_id, id],
            |row| row.get(0),
        )
        .map_err(|_| "Candidate is no longer available")?;
    if let Some(card) = &card {
        let issue: Option<String> = tx
            .query_row(
                "SELECT issue_id FROM board_cards WHERE id=?1",
                [card],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        if let Some(issue) = issue {
            return Ok(issue);
        }
    }
    if card.as_deref() != expected_card_id {
        return Err("Candidate changed. Reopen the create issue dialog.".into());
    }
    decide_in(&tx, board_id, id, "place", card.as_deref())?;
    let placed: String = tx
        .query_row(
            "SELECT card_id FROM nuts_candidates WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let issue = board::create_issue_in(&tx, board_id, title, &[placed], template, goal)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(issue)
}

fn decide_in(
    tx: &rusqlite::Transaction<'_>,
    board_id: &str,
    id: &str,
    action: &str,
    removed_card_id: Option<&str>,
) -> Result<()> {
    let (payload, card): (String, Option<String>) = tx
        .query_row(
            "SELECT payload,card_id FROM nuts_candidates WHERE id=?1 AND board_id=?2",
            params![id, board_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| "Candidate is no longer available")?;
    if let Some(card) = card.as_deref() {
        // Only an explicit restore of this removed card can create a replacement.
        // Replayed older restore actions cannot resurrect a later removal.
        if removed_card_id != Some(card) {
            return Ok(());
        }
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM board_cards WHERE id=?1)",
                [card],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists {
            return Ok(());
        }
    } else if removed_card_id.is_some() {
        return Err("The removed card has changed. Refresh this delivery.".into());
    }
    let mut card_id = None;
    if action == "place" {
        let item: Item = serde_json::from_str(&payload).map_err(|e| e.to_string())?;
        let mut markdown = item.markdown;
        if let Some(url) = item.url {
            markdown.push_str(&format!("\n\n{url}"));
        }
        markdown.push_str(&format!("\n\n{}", item.reason));
        super::validate_markdown(&markdown)?;
        let x: i64 = tx.query_row("SELECT COALESCE(MAX(x),-210)+240 FROM board_cards b LEFT JOIN nuts_card_boards c ON c.card_id=b.id WHERE COALESCE(c.board_id,'default')=?1", [board_id], |r| r.get(0)).map_err(|e| e.to_string())?;
        let next = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO board_cards (id,title,markdown,kind,x,y) VALUES (?1,?2,?3,'note',?4,52)",
            params![next, item.title, markdown, x],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO nuts_card_boards VALUES (?1,?2)",
            params![next, board_id],
        )
        .map_err(|e| e.to_string())?;
        card_id = Some(next);
    }
    let state = if action == "place" { "placed" } else { action };
    tx.execute(
        "UPDATE nuts_candidates SET state=?2,card_id=?3 WHERE id=?1",
        params![id, state, card_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch() -> Batch {
        serde_json::from_value(serde_json::json!({"batch_id":"weekly-1", "items":[
            {"key":"a", "title":"课堂反馈选题", "markdown":"比较两种反馈方式", "reason":"整理访谈问题"},
            {"key":"b", "title":"资料筛选", "markdown":"核对研究样本", "reason":"检查适用条件"}
        ]})).unwrap()
    }

    #[test]
    fn retries_preserve_choices_and_claims_require_open_issues() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let rows = intake(data, "default", batch()).unwrap();
        decide(data, "default", &rows[0].id, "hold").unwrap();
        decide(data, "default", &rows[1].id, "place").unwrap();
        decide(data, "default", &rows[1].id, "place").unwrap();
        let rows = intake(data, "default", batch()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].state, "hold");
        assert_eq!(board::list(data, "default").unwrap().len(), 1);
        let card = rows[1].card_id.clone().unwrap();
        let issue = board::create_issue(
            data,
            "default",
            "比较反馈",
            &[card.clone()],
            None,
            "整理报告",
        )
        .unwrap();
        assert_eq!(intake(data, "default", batch()).unwrap()[1].state, "issue");
        assert!(super::super::claim_next(data, None).unwrap().is_none());
        board::open_issue(data, &issue).unwrap();
        assert_eq!(
            super::super::claim_next(data, None)
                .unwrap()
                .unwrap()
                .issue
                .id,
            issue
        );
        // Detaching and removing must not resurrect the candidate on a retry.
        board::detach_card(data, "default", &issue, &card, 30, 52).unwrap();
        board::remove(data, "default", &[card], None).unwrap();
        assert_eq!(
            intake(data, "default", batch()).unwrap()[1].state,
            "removed"
        );
        decide(data, "default", &rows[1].id, "place").unwrap();
        assert!(board::list(data, "default").unwrap().is_empty());
    }

    #[test]
    fn invalid_and_conflicting_batches_are_atomic_and_board_scoped() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        assert!(intake(data, "missing", batch()).is_err());
        let mut invalid = batch();
        invalid.items[1].key = "a".into();
        assert!(intake(data, "default", invalid).is_err());
        assert!(list(data, "default").unwrap().is_empty());
        intake(data, "default", batch()).unwrap();
        let mut conflict = batch();
        conflict.items[0].key = "new".into();
        conflict.items[1].title = "changed".into();
        assert!(intake(data, "default", conflict).is_err());
        assert_eq!(list(data, "default").unwrap().len(), 2);
        let other = board::create_board(data, "研究", "research", "zh-CN").unwrap();
        intake(data, &other, batch()).unwrap();
        assert_eq!(list(data, &other).unwrap().len(), 2);
        let id = list(data, "default").unwrap()[0].id.clone();
        assert!(decide(data, &other, &id, "place").is_err());
    }

    #[test]
    fn concurrent_retries_create_one_batch_and_one_card() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        open(data).unwrap();
        std::thread::scope(|scope| {
            let a = scope.spawn(|| intake(data, "default", batch()).unwrap());
            let b = scope.spawn(|| intake(data, "default", batch()).unwrap());
            assert_eq!(a.join().unwrap()[0].id, b.join().unwrap()[0].id);
        });
        let id = list(data, "default").unwrap()[0].id.clone();
        std::thread::scope(|scope| {
            let a = scope.spawn(|| decide(data, "default", &id, "place").unwrap());
            let b = scope.spawn(|| decide(data, "default", &id, "place").unwrap());
            a.join().unwrap();
            b.join().unwrap();
        });
        assert_eq!(board::list(data, "default").unwrap().len(), 1);
    }
    #[test]
    fn delivery_groups_legacy_rows_and_selection_is_atomic() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let mut input = batch();
        input.title = "本周教学选题".into();
        input.summary = "本次比较课堂反馈与资料筛选。".into();
        let delivery = intake_delivery(data, "default", input).unwrap();
        assert_eq!(deliveries(data, "default").unwrap().len(), 1);
        assert_eq!(delivery.items.len(), 2);
        let ids = delivery
            .items
            .iter()
            .map(|entry| entry.id.clone())
            .collect::<Vec<_>>();
        assert!(decide_many(
            data,
            "default",
            &delivery.id,
            &[ids[0].clone(), "missing".into()],
            "place"
        )
        .is_err());
        assert!(board::list(data, "default").unwrap().is_empty());
        decide_many(data, "default", &delivery.id, &ids, "place").unwrap();
        decide_many(data, "default", &delivery.id, &ids, "place").unwrap();
        assert_eq!(board::list(data, "default").unwrap().len(), 2);
        let mut retry = batch();
        retry.title = "本周教学选题".into();
        retry.summary = "本次比较课堂反馈与资料筛选。".into();
        let repeated = intake_delivery(data, "default", retry).unwrap();
        assert_eq!(repeated.id, delivery.id);
        assert!(repeated.items.iter().all(|entry| entry.card_id.is_some()));
        // Simulate the earlier preview database before delivery metadata existed.
        open(data)
            .unwrap()
            .execute("DELETE FROM nuts_candidate_batches", [])
            .unwrap();
        let migrated = deliveries(data, "default").unwrap();
        assert_eq!(migrated.len(), 1);
        assert_eq!(migrated[0].items.len(), 2);
        assert!(migrated[0]
            .items
            .iter()
            .all(|entry| entry.card_id.is_some()));
    }
    #[test]
    fn explicit_restore_is_idempotent_and_old_retries_preserve_later_removal() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let rows = intake(data, "default", batch()).unwrap();
        let id = &rows[0].id;
        decide(data, "default", id, "place").unwrap();
        let old_card = list(data, "default").unwrap()[0].card_id.clone().unwrap();
        board::remove(data, "default", &[old_card.clone()], None).unwrap();
        assert_eq!(
            intake(data, "default", batch()).unwrap()[0].state,
            "removed"
        );
        assert!(board::list(data, "default").unwrap().is_empty());
        restore_removed(data, "default", id, &old_card).unwrap();
        restore_removed(data, "default", id, &old_card).unwrap();
        assert_eq!(board::list(data, "default").unwrap().len(), 1);
        let new_card = list(data, "default").unwrap()[0].card_id.clone().unwrap();
        assert_ne!(new_card, old_card);
        board::remove(data, "default", &[new_card], None).unwrap();
        restore_removed(data, "default", id, &old_card).unwrap();
        assert!(board::list(data, "default").unwrap().is_empty());
    }
    #[test]
    fn direct_issue_creation_rolls_back_failures_and_reuses_materials() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let rows = intake(data, "default", batch()).unwrap();
        let id = &rows[0].id;
        assert!(create_issue(data, "default", id, None, "", None, "整理提纲").is_err());
        assert!(board::list(data, "default").unwrap().is_empty());
        assert_eq!(list(data, "default").unwrap()[0].state, "pending");
        let issue = create_issue(data, "default", id, None, "研究计划", None, "整理提纲").unwrap();
        assert_eq!(
            create_issue(data, "default", id, None, "研究计划", None, "整理提纲").unwrap(),
            issue
        );
        assert_eq!(board::list(data, "default").unwrap().len(), 1);
        assert_eq!(list(data, "default").unwrap()[0].state, "issue");
        assert!(super::super::claim_next(data, None).unwrap().is_none());
        board::open_issue(data, &issue).unwrap();
        let claim = super::super::claim_next(data, None).unwrap().unwrap();
        assert!(claim.source.contains(&rows[0].item.markdown));
        assert!(claim.source.contains(&rows[0].item.reason));
        assert_eq!(
            serde_json::to_value(claim).unwrap()["task"]["goal"],
            "整理提纲"
        );
        let second = &rows[1].id;
        decide(data, "default", second, "place").unwrap();
        let card = list(data, "default").unwrap()[1].card_id.clone().unwrap();
        create_issue(
            data,
            "default",
            second,
            Some(&card),
            "已有卡片成题",
            None,
            "",
        )
        .unwrap();
        assert_eq!(
            list(data, "default").unwrap()[1].card_id.as_deref(),
            Some(card.as_str())
        );
        assert_eq!(board::list(data, "default").unwrap().len(), 2);
    }
}
