//! HTML issues keep immutable drafts in NUTS. A negative, never reused runtime
//! ID identifies a projection, never a library item or an Agent-supplied path.
use super::{draft_assets, settings::OutputFormat, Result};
use html5ever::tendril::TendrilSink;
use markup5ever_rcdom::{NodeData, RcDom};
use rusqlite::{params, Connection};
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
};

pub(super) fn set_format(db: &Connection, id: &str, format: OutputFormat) -> Result<()> {
    if format == OutputFormat::Html {
        db.execute("INSERT INTO nuts_html_issues VALUES(?1)", [id])
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn enabled(db: &Connection, id: &str) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM nuts_html_issues WHERE issue_id=?1)",
        [id],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

pub(super) fn collect(
    db: &Connection,
    id: &str,
    path: &Path,
    body: &str,
) -> Result<Vec<draft_assets::Asset>> {
    let html = enabled(db, id)?;
    let extension = path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if html != matches!(extension.as_str(), "html" | "htm") {
        return Err("Draft file does not match the issue output format".into());
    }
    if !html {
        return draft_assets::collect(path, body);
    }
    let text = body.trim_start_matches('\u{feff}').trim();
    let lower = text.to_ascii_lowercase();
    if !(lower.starts_with("<!doctype html>")
        || lower.starts_with("<html>")
        || lower.starts_with("<html "))
        || !lower.ends_with("</html>")
    {
        return Err("Return a complete HTML document without Markdown fences".into());
    }
    let dom = html5ever::parse_document(RcDom::default(), Default::default()).one(text);
    let mut stack = vec![dom.document.clone()];
    let mut names = BTreeSet::new();
    while let Some(node) = stack.pop() {
        stack.extend(node.children.borrow().iter().cloned());
        if let NodeData::Element { name, attrs, .. } = &node.data {
            let tag = name.local.as_ref();
            if matches!(tag, "base" | "iframe" | "object" | "embed" | "link") {
                return Err("Use a standalone HTML page with inline styles and scripts".into());
            }
            for attr in attrs.borrow().iter() {
                let key = attr.name.local.as_ref();
                if key == "srcset" || key == "poster" || (key == "src" && tag != "img") {
                    return Err("Use inline code and img src for local images".into());
                }
                if tag != "img" || key != "src" {
                    continue;
                }
                let url = attr.value.trim();
                if url.starts_with("data:image/") {
                    continue;
                }
                let (folder, file) = draft_assets::asset_path(url)
                    .filter(|(d, f)| *d == "assets" && !f.contains(['%', '#', '?']))
                    .ok_or("Use assets/filename.png for local images")?;
                names.insert((folder.to_string(), file.to_string()));
            }
        }
    }
    draft_assets::collect_names(path, names)
}

static PREVIEWS: LazyLock<Mutex<HashMap<i64, tempfile::TempDir>>> = LazyLock::new(Default::default);

pub fn preview(dir: &Path, key: i64) -> Result<PathBuf> {
    let runtime = key
        .checked_neg()
        .filter(|n| *n > 0)
        .ok_or("Invalid HTML review ID")?;
    // Only read the existing projection on resize. Schema initialization
    // takes a write lock and belongs to the NUTS workflow, not layout.
    let db = Connection::open_with_flags(
        dir.join("nuts.sqlite3"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| e.to_string())?;
    let (id, version): (String, i64) = db
        .query_row(
            "SELECT issue_id,version FROM nuts_html_versions WHERE runtime_id=?1",
            [runtime],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let mut previews = PREVIEWS.lock().map_err(|e| e.to_string())?;
    if let Some(folder) = previews.get(&key) {
        return Ok(folder.path().join("draft.html"));
    }
    let body: String = db
        .query_row(
            "SELECT markdown FROM drafts WHERE issue_id=?1 AND version=?2",
            params![id, version],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let folder = tempfile::Builder::new()
        .prefix("nutbook-review-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let path =
        draft_assets::restore_result_assets(&db, &id, version, folder.path().join("draft.html"))?;
    std::fs::write(&path, body).map_err(|e| e.to_string())?;
    previews.insert(key, folder);
    Ok(path)
}
pub fn close_all() {
    if let Ok(mut previews) = PREVIEWS.lock() {
        previews.clear();
    }
}
pub fn close(key: i64) {
    if let Ok(mut previews) = PREVIEWS.lock() {
        previews.remove(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::nuts::*;
    #[test]
    fn html_issue_round_trip() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let design = board_files::BoardSkill {
            id: "cover-design".into(),
            files: std::collections::BTreeMap::from([(
                "SKILL.md".into(),
                "# Cover design\nUse a title-only opening.".into(),
            )]),
        };
        settings::import_skill(dir, "default", &design).unwrap();
        let check_priorities = |claim: &Claim| {
            let snapshot = serde_json::to_value(claim).unwrap();
            let policy = snapshot["html_creation_skill"].as_str().unwrap();
            assert!(policy.contains("take precedence over the defaults"));
            assert!(policy.contains("previous.markdown"));
            let skills = snapshot["rules"]["file_skills"].as_array().unwrap();
            assert!(skills.contains(&serde_json::to_value(&design).unwrap()));
        };
        let card = board::add(dir, "default", "Lesson", "Observation", "note", 0, 0).unwrap();
        let id = board::create_issue_on_board(
            dir,
            "default",
            "Report",
            &[card],
            None,
            "Make slides",
            &[],
            OutputFormat::Html,
        )
        .unwrap();
        board::open_issue(dir, &id).unwrap();
        let first = claim_next(dir, None).unwrap().unwrap();
        assert_eq!(first.task.output_format, OutputFormat::Html);
        check_priorities(&first);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures/nuts/html-report/draft.html");
        let body = std::fs::read_to_string(&path).unwrap();
        let copy = dir.join("draft.html");
        for bad in [
            "# markdown".to_string(),
            body.replace("assets/mark.png", "../mark.png"),
            body.clone(),
        ] {
            std::fs::write(&copy, bad).unwrap();
            assert!(submit_file(dir, &id, &first.token, &copy).is_err());
        }
        assert_eq!(submit_file(dir, &id, &first.token, &path).unwrap(), 1);
        assert_eq!(submit_file(dir, &id, &first.token, &path).unwrap(), 1);
        let key = drafts(dir, &id).unwrap()[0].runtime_id.unwrap();
        let page = preview(dir, key).unwrap();
        assert_eq!(std::fs::read_to_string(&page).unwrap(), body);
        assert!(page.parent().unwrap().join("assets/mark.png").is_file());
        close(key);
        assert!(!page.exists());
        review::queue(
            dir,
            &id,
            1,
            &[review::Comment {
                target: Some(serde_json::json!({"kind":"point","selector":"#bar","x":50,"y":80})),
                start: None,
                end: None,
                quote: None,
                color: None,
                text: "Revise title".into(),
            }],
        )
        .unwrap();
        let second = claim(dir, &id, None).unwrap();
        check_priorities(&second);
        assert!(second.extra.as_deref().unwrap().contains("#bar"));
        assert_eq!(second.previous.unwrap().markdown, body);
        let changed = body.replace("课堂观察", "课堂报告");
        std::fs::write(&copy, &changed).unwrap();
        assert_eq!(
            submit_file_from_agent(dir, &id, &second.token, &copy, "codex").unwrap(),
            2
        );
        let saved = save_result(dir, &id, 2, None, |p| Ok(p.to_owned())).unwrap();
        assert_eq!(saved.extension().unwrap(), "html");
        assert_eq!(std::fs::read_to_string(&saved).unwrap(), changed);
        assert_eq!(
            std::fs::read(saved.parent().unwrap().join("assets/mark.png")).unwrap(),
            std::fs::read(path.parent().unwrap().join("assets/mark.png")).unwrap()
        );
        assert_eq!(drafts(dir, &id).unwrap()[1].markdown, body);
        for (version, result) in [(1, false), (2, true)] {
            let folder = export::export(dir, &id, version, result, dir).unwrap();
            assert!(folder.join("assets/mark.png").is_file());
            assert_eq!(
                std::fs::read_to_string(folder.join(result_file_name("Report", version, true)))
                    .unwrap(),
                if result {
                    changed.as_str()
                } else {
                    body.as_str()
                }
            );
        }
    }
}
