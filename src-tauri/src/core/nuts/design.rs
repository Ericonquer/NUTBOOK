//! Create independent issues. Read the original once, before the transaction.
//! A design never owns the source file or another issue's cards and review state.
use super::{board, html, open, read_markdown, settings::OutputFormat, Result};
use rusqlite::{params, Transaction, TransactionBehavior};
use std::path::Path;
use uuid::Uuid;

pub enum Source<'a> {
    Document(&'a Path, &'a str),
    Materials(&'a str),
    Draft(&'a str, i64),
}

fn err(e: rusqlite::Error) -> String {
    e.to_string()
}

fn card(
    tx: &Transaction<'_>,
    board: &str,
    title: &str,
    text: &str,
    kind: &str,
    x: i64,
) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO board_cards(id,title,markdown,kind,x,y) VALUES(?1,?2,?3,?4,?5,52)",
        params![id, title, text, kind, x],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT INTO nuts_card_boards VALUES(?1,?2)",
        params![id, board],
    )
    .map_err(err)?;
    Ok(id)
}

pub fn create(
    dir: &Path,
    board_id: &str,
    title: &str,
    goal: &str,
    source: Source<'_>,
    format: OutputFormat,
) -> Result<String> {
    let document = match source {
        Source::Document(path, hash) => {
            let text = read_markdown(path)?;
            if crate::core::document::content_hash(&text) != hash {
                return Err("NUTS_SOURCE_CHANGED".into());
            }
            Some((
                path.file_name()
                    .and_then(|n| n.to_str())
                    .ok_or("Invalid file name")?,
                text,
            ))
        }
        _ => None,
    };
    let mut db = open(dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    board::ensure_board(&tx, board_id)?;
    let mut x: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(x)+700,30) FROM board_cards c
        LEFT JOIN nuts_card_boards b ON c.id=b.card_id WHERE COALESCE(b.board_id,'default')=?1",
            [board_id],
            |r| r.get(0),
        )
        .map_err(err)?;
    let mut cards = Vec::new();
    if let Some((name, text)) = document {
        cards.push(card(&tx, board_id, name, &text, "markdown", x)?);
    } else if let Source::Materials(parent) | Source::Draft(parent, _) = source {
        let name: String = tx
            .query_row(
                "SELECT title FROM issues i LEFT JOIN nuts_issue_boards b ON i.id=b.issue_id
            WHERE i.id=?1 AND COALESCE(b.board_id,'default')=?2 AND NOT EXISTS
            (SELECT 1 FROM nuts_document_revisions WHERE issue_id=i.id)",
                params![parent, board_id],
                |r| r.get(0),
            )
            .map_err(|_| "Source issue is no longer available")?;
        if let Source::Draft(_, version) = source {
            let text: String = tx
                .query_row(
                    "SELECT markdown FROM drafts WHERE issue_id=?1 AND version=?2",
                    params![parent, version],
                    |r| r.get(0),
                )
                .map_err(err)?;
            let text = if html::enabled(&tx, parent)? {
                let body = crate::core::html_text::extract_indexable_html_text(&text);
                if body.is_empty() {
                    return Err("NUTS_EMPTY_HTML_TEXT".into());
                }
                body
            } else {
                text
            };
            cards.push(card(
                &tx,
                board_id,
                &format!("{name} · V{version}"),
                &text,
                "markdown",
                x,
            )?);
        } else {
            let mut q = tx.prepare("SELECT id,title,markdown,kind FROM board_cards WHERE issue_id=?1 AND kind!='library' ORDER BY rowid").map_err(err)?;
            let rows = q
                .query_map([parent], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })
                .map_err(err)?;
            for row in rows {
                let (old, title, text, kind) = row.map_err(err)?;
                let new = card(&tx, board_id, &title, &text, &kind, x)?;
                // Attachment files are immutable local copies. Usage and scale are per card.
                tx.execute("INSERT INTO nuts_image_usage SELECT ?1,roles,note FROM nuts_image_usage WHERE card_id=?2",params![new,old]).map_err(err)?;
                tx.execute("INSERT INTO nuts_image_scales SELECT ?1,percent FROM nuts_image_scales WHERE card_id=?2",params![new,old]).map_err(err)?;
                tx.execute("INSERT INTO nuts_link_details(card_id,custom_title,note) SELECT ?1,custom_title,note FROM nuts_link_details WHERE card_id=?2", params![new,old]).map_err(err)?;
                cards.push(new);
                x += 480;
            }
            if cards.is_empty() {
                let text: String = tx
                    .query_row("SELECT source FROM issues WHERE id=?1", [parent], |r| {
                        r.get(0)
                    })
                    .map_err(err)?;
                if !text.trim().is_empty() {
                    cards.push(card(&tx, board_id, &name, &text, "markdown", x)?);
                }
            }
        }
    }
    if cards.is_empty() {
        let Source::Materials(parent) = source else {
            return Err("Missing source".into());
        };
        if super::references::library_items(&tx, parent)?.is_empty() {
            return Err("NUTS_EMPTY_MATERIALS".into());
        }
    }
    let id = board::group_issue_cards(&tx, board_id, title, &cards, None, goal)?;
    html::set_format(&tx, &id, format)?;
    if let Source::Materials(parent) = source {
        tx.execute("INSERT INTO nuts_library_refs SELECT ?1,path,title,format FROM nuts_library_refs WHERE issue_id=?2",params![id,parent]).map_err(err)?;
        super::references::sync_library_cards(&tx, board_id)?;
    }
    tx.commit().map_err(err)?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{document::content_hash, nuts};

    #[test]
    fn design_snapshots_are_atomic_and_versions_are_independent() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let path = dir.join("article.md");
        let text = "# Test\n\nKeep *every* paragraph.\n\n第二段。";
        std::fs::write(&path, text).unwrap();
        let hash = content_hash(text);
        let design = |name, expected| {
            create(
                dir,
                "default",
                name,
                "Preserve wording",
                Source::Document(&path, expected),
                OutputFormat::Html,
            )
        };
        assert_eq!(
            design("Changed", "stale").unwrap_err(),
            "NUTS_SOURCE_CHANGED"
        );
        assert!(design("", &hash).is_err());
        assert!(board::list(dir, "default").unwrap().is_empty());
        let first = design("Demo", &hash).unwrap();
        let second = design("Demo", &hash).unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        std::fs::write(&path, "Changed later").unwrap();
        for id in [&first, &second] {
            board::open_issue(dir, id).unwrap();
            let claim = nuts::claim(dir, id, None).unwrap();
            assert!(claim.source.contains(text));
            assert_eq!(claim.task.output_format, OutputFormat::Html);
            assert!(claim.previous.is_none());
            let draft = dir.join("demo.html");
            std::fs::write(
                &draft,
                format!("<!doctype html><html><body>{id}</body></html>"),
            )
            .unwrap();
            nuts::submit_file(dir, id, &claim.token, &draft).unwrap();
        }
        for format in [OutputFormat::Markdown, OutputFormat::Html] {
            let derived = create(
                dir,
                "default",
                "From HTML",
                "",
                Source::Draft(&first, 1),
                format,
            )
            .unwrap();
            board::open_issue(dir, &derived).unwrap();
            let claim = nuts::claim(dir, &derived, None).unwrap();
            assert_eq!(claim.task.output_format, format);
            assert!(claim.source.contains(&first));
            assert!(!claim.source.contains("<body>"));
            assert!(claim.previous.is_none());
        }
        let results: Vec<_> = [&first, &second]
            .into_iter()
            .map(|id| nuts::save_result(dir, id, 1, None, |p| Ok(p.to_owned())).unwrap())
            .collect();
        assert_ne!(results[0], results[1]);
        assert!(std::fs::read_to_string(&results[0])
            .unwrap()
            .contains(&first));
        assert!(std::fs::read_to_string(&results[1])
            .unwrap()
            .contains(&second));
    }

    #[test]
    fn library_only_and_image_cards_survive_independent_edits() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let original = board::add(dir, "default", "Original", "Seed", "note", 20, 30).unwrap();
        let parent =
            board::create_issue(dir, "default", "Source", &[original.clone()], None, "").unwrap();
        board::remove(dir, "default", &[original], Some(&parent)).unwrap();
        let derive = || {
            create(
                dir,
                "default",
                "Copy",
                "Use these materials",
                Source::Materials(&parent),
                OutputFormat::Html,
            )
        };
        assert_eq!(derive().unwrap_err(), "NUTS_EMPTY_MATERIALS");
        let article = dir.join("fixture.md");
        std::fs::write(&article, "Article").unwrap();
        open(dir)
            .unwrap()
            .execute(
                "INSERT INTO nuts_library_refs VALUES(?1,?2,'Article','markdown')",
                params![parent, article.to_str().unwrap()],
            )
            .unwrap();
        let library = derive().unwrap();
        let image = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures/nuts/html-report/assets/mark.png");
        let old = nuts::materials::import_for_issue(dir, "default", &parent, &image).unwrap();
        nuts::materials::image_usage(
            dir,
            &old,
            "default",
            Some(&parent),
            Some((4, "Visual only".into())),
            Some(70),
        )
        .unwrap();
        let mixed = derive().unwrap();
        nuts::delete_issue(dir, &parent, true).unwrap();
        for id in [&library, &mixed] {
            board::open_issue(dir, id).unwrap();
            let claim = nuts::claim(dir, id, None).unwrap();
            assert_eq!(claim.library_references.len(), 1);
            if id == &mixed {
                let new = &claim.images[0].id;
                assert_ne!(new, &old);
                assert_eq!(
                    nuts::materials::image_usage(dir, new, "default", Some(id), None, None)
                        .unwrap(),
                    (4, "Visual only".into(), 70)
                );
                assert!(nuts::materials::system_path(dir, "default", new, Some(id))
                    .unwrap()
                    .is_file());
            } else {
                assert!(claim.images.is_empty());
            }
        }
    }

    #[test]
    fn deriving_uses_selected_version_or_independent_materials() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let original = board::add(
            dir,
            "default",
            "Original",
            "Original material",
            "note",
            20,
            30,
        )
        .unwrap();
        let parent = board::create_issue(dir, "default", "Source", &[original], None, "").unwrap();
        board::open_issue(dir, &parent).unwrap();
        let first = nuts::claim(dir, &parent, None).unwrap();
        nuts::submit(dir, &parent, &first.token, "First version").unwrap();
        let next = nuts::claim(dir, &parent, Some("Revise".into())).unwrap();
        nuts::submit(dir, &parent, &next.token, "Second version").unwrap();
        let design = |source| {
            create(
                dir,
                "default",
                "New work",
                "Use a timeline",
                source,
                OutputFormat::Html,
            )
        };
        assert!(design(Source::Draft(&parent, 3)).is_err());
        let sibling = create(
            dir,
            "default",
            "Sibling",
            "",
            Source::Materials(&parent),
            OutputFormat::Markdown,
        )
        .unwrap();
        board::open_issue(dir, &sibling).unwrap();
        assert_eq!(
            nuts::claim(dir, &sibling, None).unwrap().task.output_format,
            OutputFormat::Markdown
        );
        let older = design(Source::Draft(&parent, 1)).unwrap();
        let materials = design(Source::Materials(&parent)).unwrap();
        nuts::delete_issue(dir, &parent, true).unwrap();
        for (id, text) in [(older, "First version"), (materials, "Original material")] {
            board::open_issue(dir, &id).unwrap();
            let claim = nuts::claim(dir, &id, None).unwrap();
            assert!(claim.source.contains(text));
            assert!(!claim.source.contains("Second version"));
            assert!(claim.previous.is_none());
        }
    }
}
