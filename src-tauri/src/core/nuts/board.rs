use std::{collections::HashSet, path::Path};

use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{open, validate_markdown, Result};

pub const CAPTURE_INBOX: &str = "capture-inbox";

pub fn note_title(markdown: &str) -> String {
    markdown.trim().lines().next().unwrap_or("").trim().chars().take(100).collect()
}

pub fn update_note(data_dir: &Path, board_id: &str, id: &str, expected: &str, markdown: &str) -> Result<()> {
    validate_markdown(markdown)?;
    let title = note_title(markdown);
    let mut db = open(data_dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|error| error.to_string())?;
    let err = |error: rusqlite::Error| error.to_string();
    let (previous_title, previous, issue_id): (String, String, Option<String>) = tx.query_row(
        "SELECT title, markdown, issue_id FROM board_cards c WHERE id = ?1 AND kind = 'note'
           AND COALESCE((SELECT board_id FROM nuts_card_boards WHERE card_id = c.id), 'default') = ?2
           AND NOT EXISTS (SELECT 1 FROM nuts_archived_issues WHERE issue_id = c.issue_id)",
        params![id, board_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional().map_err(err)?.ok_or("NUT_NOTE_CHANGED")?;
    if previous == markdown { return Ok(()); }
    if previous != expected { return Err("NUT_NOTE_CHANGED".into()); }

    if let Some(issue_id) = issue_id {
        let (mut source, mut names): (String, String) = tx.query_row(
            "SELECT source, source_name FROM issues WHERE id = ?1", [&issue_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).map_err(err)?;
        // Replace the original material section in place. Board issues and imported
        // issues can both contain notes, and the latter may have a separate source.
        let section = format!("## {previous_title}\n\n{previous}\n");
        let mut matches = source.match_indices(&section)
            .filter(|(offset, _)| *offset == 0 || source[..*offset].ends_with("\n\n"));
        let (offset, _) = matches.next().ok_or("NUT_NOTE_ISSUE_SOURCE_CHANGED")?;
        if matches.next().is_some() { return Err("NUT_NOTE_ISSUE_SOURCE_CHANGED".into()); }
        source.replace_range(offset..offset + section.len(), &format!("## {title}\n\n{markdown}\n"));
        validate_markdown(&source)?;
        if title != previous_title {
            let start = names.rmatch_indices(&previous_title).find_map(|(start, _)| {
                let end = start + previous_title.len();
                ((start == 0 || names[..start].ends_with(" · "))
                    && (end == names.len() || names[end..].starts_with(" · "))).then_some(start)
            }).ok_or("NUT_NOTE_ISSUE_SOURCE_CHANGED")?;
            names.replace_range(start..start + previous_title.len(), &title);
        }
        tx.execute("UPDATE issues SET source = ?2, source_name = ?3 WHERE id = ?1",
            params![issue_id, source, names]).map_err(err)?;
    }
    tx.execute("UPDATE board_cards SET title = ?2, markdown = ?3 WHERE id = ?1",
        params![id, title, markdown]).map_err(err)?;
    tx.commit().map_err(err)
}

#[cfg(test)]
const DEFAULT: &str = "default";

#[derive(Serialize)]
pub struct Board {
    pub(crate) id: String,
    pub(crate) name: String,
}

pub fn boards(data_dir: &Path) -> Result<Vec<Board>> {
    let db = open(data_dir)?;
    let mut query = db
        .prepare("SELECT id, name FROM nuts_boards ORDER BY (id = 'default') DESC, rowid")
        .map_err(|e| e.to_string())?;
    let rows = query
        .query_map([], |row| {
            Ok(Board {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|error| error.to_string())
}

pub fn create_board(data_dir: &Path, name: &str, scene: &str, language: &str) -> Result<String> {
    create_board_with_files(data_dir, name, scene, language, None, &[])
}

pub fn create_board_with_files(
    data_dir: &Path,
    name: &str,
    scene: &str,
    language: &str,
    rules: Option<&str>,
    skills: &[super::board_files::BoardSkill],
) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 45 {
        return Err("Enter a board name of up to 45 characters".into());
    }
    let id = Uuid::new_v4().to_string();
    super::settings::scene(scene)?;
    let mut db = open(data_dir)?;
    let tx = db.transaction().map_err(|e| e.to_string())?;
    tx.execute("INSERT INTO nuts_boards VALUES (?1, ?2)", params![id, name])
        .map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO nuts_board_scenes VALUES (?1, ?2)",
        params![id, scene],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO nuts_board_locales VALUES (?1, ?2)",
        params![id, language],
    )
    .map_err(|e| e.to_string())?;
    super::settings::initialize_folder(data_dir, &tx, &id, rules, skills)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn rename_board(data_dir: &Path, board_id: &str, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 45 {
        return Err("Enter a board name of up to 45 characters".into());
    }
    let changed = open(data_dir)?
        .execute("UPDATE nuts_boards SET name = ?2 WHERE id = ?1", params![board_id, name])
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("This board cannot be renamed".into());
    }
    Ok(())
}

pub fn remove_empty_board(data_dir: &Path, board_id: &str, check_only: bool) -> Result<bool> {
    let mut db = open(data_dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    ensure_board(&tx, board_id)?;
    let count: i64 = tx.query_row("SELECT COUNT(*) FROM nuts_boards", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if count <= 1 {
        return Err("Keep at least one board".into());
    }
    let occupied: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM board_cards c LEFT JOIN nuts_card_boards b ON c.id = b.card_id WHERE COALESCE(b.board_id, 'default') = ?1)
             OR EXISTS(SELECT 1 FROM nuts_candidates WHERE board_id = ?1)
             OR EXISTS(SELECT 1 FROM issues i LEFT JOIN nuts_issue_boards b ON i.id = b.issue_id WHERE COALESCE(b.board_id, 'default') = ?1)",
        [board_id], |row| row.get(0),
    ).map_err(|error| error.to_string())?;
    if occupied {
        return Ok(false);
    }
    if !check_only {
        tx.execute("DELETE FROM nuts_html_defaults WHERE board_id = ?1", [board_id]).map_err(|error| error.to_string())?;
        tx.execute("DELETE FROM nuts_board_issue_templates WHERE board_id = ?1", [board_id]).map_err(|error| error.to_string())?;
        tx.execute("DELETE FROM nuts_board_rules WHERE board_id = ?1", [board_id]).map_err(|error| error.to_string())?;
        tx.execute("DELETE FROM nuts_board_locales WHERE board_id = ?1", [board_id]).map_err(|error| error.to_string())?;
        tx.execute("DELETE FROM nuts_board_scenes WHERE board_id = ?1", [board_id]).map_err(|error| error.to_string())?;
        tx.execute("DELETE FROM nuts_board_file_initialized WHERE board_id = ?1", [board_id]).map_err(|error| error.to_string())?;
        tx.execute("DELETE FROM nuts_watch_periods WHERE board_id = ?1", [board_id]).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM nuts_board_research WHERE board_id = ?1", [board_id]).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM nuts_board_suggestions WHERE board_id = ?1", [board_id]).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM nuts_board_assist WHERE board_id = ?1", [board_id]).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM nuts_agent_schedules WHERE board_id = ?1", [board_id]).map_err(|error| error.to_string())?;
        tx.execute("DELETE FROM nuts_boards WHERE id = ?1", [board_id]).map_err(|error| error.to_string())?;
    }
    tx.commit().map_err(|error| error.to_string())?;
    Ok(true)
}

pub(super) fn ensure_board(db: &rusqlite::Connection, board_id: &str) -> Result<()> {
    if !db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM nuts_boards WHERE id = ?1)",
                [board_id],
                |r| r.get::<_, bool>(0),
            )
            .map_err(|e| e.to_string())?
    {
        return Err("Board not found".into());
    }
    Ok(())
}

#[derive(Serialize)]
pub struct SearchCard {
    id: String,
    title: String,
    board_id: String,
    kind: String,
}

fn is_han(character: char) -> bool {
    matches!(character, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
}

fn matches_with_extra_han(longer: &[char], shorter: &[char]) -> bool {
    // Keep both ends anchored so short queries cannot match across unrelated words.
    (1..shorter.len()).any(|gap| {
        is_han(longer[gap]) && longer[..gap] == shorter[..gap] && longer[gap + 1..] == shorter[gap..]
    })
}

pub fn search_cards(data_dir: &Path, query: &str) -> Result<Vec<SearchCard>> {
    let db = open(data_dir)?;
    let mut statement = db.prepare(
        "SELECT c.id, COALESCE(p.display_title, c.title), COALESCE(cb.board_id, 'default'),
                COALESCE((SELECT format FROM nuts_library_refs r
                    WHERE c.kind = 'library' AND r.issue_id = c.issue_id AND r.path = c.markdown), c.kind),
                CASE WHEN c.kind = 'note' THEN c.markdown WHEN c.kind='link' THEN COALESCE(p.note,'') || ' ' || c.markdown ELSE '' END
         FROM board_cards c
         LEFT JOIN nuts_link_info p ON p.card_id = c.id
         LEFT JOIN nuts_card_boards cb ON cb.card_id = c.id
         WHERE COALESCE(cb.board_id, 'default') <> ?1
           AND NOT EXISTS (SELECT 1 FROM nuts_archived_issues WHERE issue_id = c.issue_id)
         ORDER BY c.rowid DESC",
    ).map_err(|error| error.to_string())?;
    let rows = statement.query_map([CAPTURE_INBOX], |row| {
        Ok((SearchCard {
            id: row.get(0)?,
            title: row.get(1)?,
            board_id: row.get(2)?,
            kind: row.get(3)?,
        }, row.get::<_, String>(4)?))
    }).map_err(|error| error.to_string())?;
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let query_chars: Vec<_> = query.chars().collect();
    let allow_approximate = query_chars.len() >= 2 && query_chars.iter().copied().all(is_han);
    let matches_approximately = |text: &str| {
        let chars: Vec<_> = text.chars().collect();
        let length = query_chars.len();
        chars.windows(length + 1).any(|window| matches_with_extra_han(window, &query_chars))
            || (length >= 3 && chars.windows(length - 1).any(|window| matches_with_extra_han(&query_chars, window)))
    };
    let mut matches = Vec::new();
    let mut approximate = Vec::new();
    for row in rows {
        let (card, body) = row.map_err(|error| error.to_string())?;
        let title = card.title.to_lowercase();
        let body = body.to_lowercase();
        if title.contains(&query) || body.contains(&query) {
            matches.push(card);
        } else if allow_approximate && (matches_approximately(&title) || matches_approximately(&body)) {
            approximate.push(card);
        }
    }
    matches.extend(approximate);
    Ok(matches)
}

#[derive(Serialize)]
pub struct Card {
    pub(super) id: String,
    pub(super) title: String,
    excerpt: String,
    kind: String,
    x: i64,
    y: i64,
    issue_id: Option<String>,
    issue_title: Option<String>,
    url: Option<String>,
    preview_image: Option<String>,
    preview_ready: bool,
    custom_title: Option<String>,
    link_note: Option<String>,
    description: Option<String>,
    page_title: Option<String>,
    library_format: Option<String>,
    image_scale: Option<u16>,
}

impl Card {
    pub(super) fn layout_context(&self) -> (i64, i64, bool, &str) {
        (self.x, self.y, self.issue_id.is_some(), &self.kind)
    }

    pub(super) fn layout_excerpt(&self) -> String {
        // Other card kinds can store a path or a raw URL in markdown.
        let text = match self.kind.as_str() {
            "note" => self.excerpt.as_str(),
            "link" => self.link_note.as_deref().filter(|s| !s.trim().is_empty())
                .or(self.description.as_deref()).unwrap_or_default(),
            _ => "",
        };
        text.trim().chars().take(240).collect()
    }
}

pub fn list(data_dir: &Path, board_id: &str) -> Result<Vec<Card>> {
    let mut db = open(data_dir)?;
    super::references::backfill_board(&mut db, board_id)?;
    super::references::backfill_library_cards(&mut db, board_id)?;
    let mut query = db
        .prepare("SELECT board_cards.id, COALESCE(l.display_title, board_cards.title), CASE WHEN kind = 'note' THEN board_cards.markdown ELSE substr(board_cards.markdown, 1, 360) END, kind, x, y,
            board_cards.issue_id, issues.title, CASE WHEN kind = 'link' THEN board_cards.markdown END, l.image, COALESCE(l.ready,0), nuts_image_scales.percent,
            (SELECT format FROM nuts_library_refs r WHERE board_cards.kind = 'library'
             AND r.issue_id = board_cards.issue_id AND r.path = board_cards.markdown), l.custom_title,l.note,l.description,l.page_title
            FROM board_cards LEFT JOIN nuts_image_scales ON nuts_image_scales.card_id = board_cards.id LEFT JOIN nuts_link_info l ON l.card_id=board_cards.id LEFT JOIN issues ON issues.id = board_cards.issue_id  WHERE COALESCE((SELECT board_id FROM nuts_card_boards WHERE card_id = board_cards.id), 'default') = ?1 AND NOT EXISTS (SELECT 1 FROM nuts_archived_issues WHERE issue_id = board_cards.issue_id) ORDER BY board_cards.rowid")
        .map_err(|error| error.to_string())?;
    let rows = query
        .query_map([board_id], |row| {
            Ok(Card {
                id: row.get(0)?,
                title: row.get(1)?,
                excerpt: row.get(2)?,
                kind: row.get(3)?,
                x: row.get(4)?,
                y: row.get(5)?,
                issue_id: row.get(6)?,
                issue_title: row.get(7)?,
                url: row.get(8)?,
                preview_image: row.get(9)?,
                preview_ready: row.get(10)?,
                image_scale: row.get(11)?,
                library_format: row.get(12)?,
                custom_title: row.get(13)?, link_note: row.get(14)?,
                description: row.get(15)?, page_title: row.get(16)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|error| error.to_string())
}

pub fn remove(data_dir: &Path, board_id: &str, ids: &[String], issue_id: Option<&str>) -> Result<()> {
    let mut db = open(data_dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    ensure_board(&tx, board_id)?;
    for id in ids {
        if let Some(issue_id) = issue_id {
            let removed_library = tx.execute(
                "DELETE FROM nuts_library_refs WHERE issue_id = ?2 AND path = (
                    SELECT markdown FROM board_cards WHERE id = ?1 AND issue_id = ?2 AND kind = 'library'
                )", params![id, issue_id],
            ).map_err(|error| error.to_string())?;
            if removed_library == 0 && !super::references::unlink_card(&tx, id)? {
                remove_material(&tx, id, issue_id)?;
            }
        }
        let removed = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM board_cards WHERE id = ?1 AND issue_id IS ?3
             AND COALESCE((SELECT board_id FROM nuts_card_boards WHERE card_id = ?1), 'default') = ?2)",
            params![id, board_id, issue_id], |row| row.get::<_,bool>(0),
        ).map_err(|error| error.to_string())?;
        if !removed {
            return Err("Selection changed. Select the cards again.".into());
        }
        delete_card(&tx, id)?;
    }
    tx.commit().map_err(|error| error.to_string())
}

pub(super) fn delete_card(tx: &rusqlite::Transaction<'_>, id: &str) -> Result<()> {
    for table in ["nuts_card_boards", "nuts_image_scales", "nuts_image_usage", "nuts_link_previews"] {
        tx.execute(&format!("DELETE FROM {table} WHERE card_id = ?1"), [id])
            .map_err(|error| error.to_string())?;
    }
    tx.execute("DELETE FROM nuts_markdown_sources WHERE card_id = ?1", [id])
        .map_err(|error| error.to_string())?;
    tx.execute("DELETE FROM board_cards WHERE id = ?1", [id])
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub(super) fn remove_material(tx: &rusqlite::Transaction<'_>, id: &str, issue_id: &str) -> Result<()> {
    let (title, markdown): (String, String) = tx.query_row(
        "SELECT title, markdown FROM board_cards WHERE id = ?1 AND issue_id = ?2",
        params![id, issue_id], |row| Ok((row.get(0)?, row.get(1)?)),
    ).map_err(|error| error.to_string())?;
    let (mut source, mut names, from_board): (String, String, bool) = tx.query_row(
        "SELECT source, source_name, EXISTS(SELECT 1 FROM nuts_issue_boards WHERE issue_id = ?1)
         FROM issues WHERE id = ?1",
        [issue_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).map_err(|error| error.to_string())?;
    if from_board {
        let mut statement = tx.prepare(
            "SELECT title, markdown FROM board_cards WHERE issue_id = ?1 AND id <> ?2 AND kind <> 'library'
                AND NOT EXISTS (SELECT 1 FROM nuts_reference_cards WHERE card_id = board_cards.id)
                ORDER BY rowid",
        ).map_err(|error| error.to_string())?;
        let remaining = statement.query_map(params![issue_id, id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        }).map_err(|error| error.to_string())?;
        source.clear();
        let mut titles = Vec::new();
        for material in remaining {
            let (title, markdown) = material.map_err(|error| error.to_string())?;
            source.push_str(&format!("## {title}\n\n{markdown}\n\n"));
            titles.push(title);
        }
        names = titles.join(" · ");
    } else {
        let section = format!("\n\n## {title}\n\n{markdown}\n");
        let name = format!(" · {title}");
        let section_start = source.rfind(&section).ok_or("Issue material changed")?;
        let name_start = names.rfind(&name).ok_or("Issue material name changed")?;
        source.replace_range(section_start..section_start + section.len(), "");
        names.replace_range(name_start..name_start + name.len(), "");
    }
    tx.execute("UPDATE issues SET source = ?2, source_name = ?3 WHERE id = ?1",
        params![issue_id, source, names]).map_err(|error| error.to_string())?;
    Ok(())
}

pub fn detach_card(data_dir: &Path, board_id: &str, issue_id: &str, id: &str, x: i64, y: i64) -> Result<()> {
    let mut db = open(data_dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    let library_card = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM board_cards WHERE id = ?1 AND kind = 'library')",
        [id], |row| row.get::<_, bool>(0),
    ).map_err(|error| error.to_string())?;
    if library_card {
        return Err("Remove this library reference from the issue instead".into());
    }
    if !super::references::unlink_card(&tx, id)? {
        remove_material(&tx, id, issue_id)?;
    }
    let changed = tx.execute(
        "UPDATE board_cards SET issue_id = NULL, x = ?4, y = ?5 WHERE id = ?1 AND issue_id = ?3
         AND COALESCE((SELECT board_id FROM nuts_card_boards WHERE card_id = ?1), 'default') = ?2
         AND NOT EXISTS (SELECT 1 FROM nuts_archived_issues WHERE issue_id = ?3)",
        params![id, board_id, issue_id, x, y],
    ).map_err(|error| error.to_string())?;
    if changed != 1 {
        return Err("Selection changed. Select the card again.".into());
    }
    tx.commit().map_err(|error| error.to_string())
}

pub fn add(
    data_dir: &Path,
    board_id: &str,
    title: &str,
    markdown: &str,
    kind: &str,
    x: i64,
    y: i64,
) -> Result<String> {
    add_card(data_dir, board_id, title, markdown, kind, Some((x, y)), None, None)
}

fn next_card_x(db: &rusqlite::Connection, board_id: &str) -> Result<i64> {
    db.query_row(
        "SELECT COALESCE(MAX(x), -210) + 240
         FROM board_cards LEFT JOIN nuts_card_boards ON card_id = board_cards.id
         WHERE COALESCE(board_id, 'default') = ?1 AND y BETWEEN 20 AND 84",
        [board_id],
        |row| row.get(0),
    ).map_err(|error| error.to_string())
}

pub fn place_capture(data_dir: &Path, id: &str, board_id: &str, point: Option<(i64, i64)>) -> Result<()> {
    let mut db = open(data_dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    ensure_board(&tx, board_id)?;
    let changed = tx.execute(
        "UPDATE nuts_card_boards SET board_id=?2 WHERE card_id=?1 AND board_id=?3",
        params![id, board_id, CAPTURE_INBOX],
    ).map_err(|error| error.to_string())?;
    if changed != 1 {
        return Err("This NUT is no longer in the shared inbox".into());
    }
    let (x, y) = match point {
        Some(point) => point,
        None => (next_card_x(&tx, board_id)?, 52),
    };
    tx.execute("UPDATE board_cards SET x=?2, y=?3 WHERE id=?1", params![id, x, y])
        .map_err(|error| error.to_string())?;
    tx.commit().map_err(|error| error.to_string())
}

pub(crate) fn add_card(
    data_dir: &Path,
    board_id: &str,
    title: &str,
    markdown: &str,
    kind: &str,
    position: Option<(i64, i64)>,
    issue_id: Option<&str>,
    markdown_source: Option<&str>,
) -> Result<String> {
    add_sourced_card(data_dir, board_id, title, markdown, kind, position, issue_id, markdown_source, None)
}

pub(super) fn add_sourced_card(
    data_dir: &Path, board_id: &str, title: &str, markdown: &str, kind: &str,
    position: Option<(i64, i64)>, issue_id: Option<&str>, markdown_source: Option<&str>, file_source: Option<&str>,
) -> Result<String> {
    validate_markdown(markdown)?;
    let id = Uuid::new_v4().to_string();
    let mut db = open(data_dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    if board_id != CAPTURE_INBOX || kind != "note" || issue_id.is_some() || position.is_some() {
        ensure_board(&tx, board_id)?;
    }
    let (x, y) = match position {
        Some(point) => point,
        None if board_id == CAPTURE_INBOX => (0, 0),
        None => (next_card_x(&tx, board_id)?, 52),
    };
    tx.execute(
        "INSERT INTO board_cards (id, title, markdown, kind, x, y) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, title, markdown, kind, x, y],
    )
    .map_err(|error| error.to_string())?;
    tx.execute(
        "INSERT INTO nuts_card_boards VALUES (?1, ?2)",
        params![id, board_id],
    )
    .map_err(|e| e.to_string())?;
    if let Some(path) = file_source {
        let duplicate: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM board_cards c JOIN nuts_card_boards b ON b.card_id=c.id
             LEFT JOIN nuts_file_sources f ON f.card_id=c.id LEFT JOIN nuts_markdown_sources m ON m.card_id=c.id
             WHERE b.board_id=?1 AND (f.path=?2 OR m.path=?2 OR (c.kind='library' AND c.markdown=?2)))",
            params![board_id, path], |row| row.get(0),
        ).map_err(|e| e.to_string())?;
        if duplicate { return Err("ALREADY_ON_BOARD".into()); }
        tx.execute("INSERT INTO nuts_file_sources VALUES (?1, ?2)", params![id, path]).map_err(|e| e.to_string())?;
    }
    if let Some(path) = markdown_source {
        tx.execute("INSERT INTO nuts_markdown_sources VALUES (?1, ?2)", params![id, path])
            .map_err(|error| error.to_string())?;
    }
    if let Some(issue_id) = issue_id {
        let (x, y) = tx.query_row(
            "SELECT COALESCE(MAX(x) + 240, 30), COALESCE(MIN(y), 52)
             FROM board_cards WHERE issue_id = ?1",
            [issue_id], |row| Ok((row.get(0)?, row.get(1)?)),
        ).map_err(|e| e.to_string())?;
        attach_card_in_transaction(&tx, board_id, issue_id, &id, x, y)?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn move_card(data_dir: &Path, id: &str, x: i64, y: i64) -> Result<()> {
    let changed = open(data_dir)?
        .execute(
            "UPDATE board_cards SET x = ?2, y = ?3 WHERE id = ?1",
            params![id, x, y],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("Card is no longer on the board".into());
    }
    Ok(())
}

pub fn move_group(data_dir: &Path, issue_id: &str, dx: i64, dy: i64) -> Result<()> {
    let changed = open(data_dir)?
        .execute(
            "UPDATE board_cards SET x = x + ?2, y = y + ?3 WHERE issue_id = ?1",
            params![issue_id, dx, dy],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("Issue group is no longer on the board".into());
    }
    Ok(())
}

pub fn create_issue(
    data_dir: &Path,
    board_id: &str,
    title: &str,
    card_ids: &[String],
    template: Option<&str>,
    goal: &str,
) -> Result<String> {
    create_issue_on_board(data_dir, board_id, title, card_ids, template, goal, &[], Default::default())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueCardPosition {
    id: String,
    from_x: i64,
    from_y: i64,
    x: i64,
    y: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardPlacement {
    #[serde(flatten)]
    point: IssueCardPosition,
    issue_id: Option<String>,
}

// Check the entire visible snapshot, including stationary obstacles. A stale
// board must never commit only part of a layout or move a newly attached card.
pub fn arrange(dir: &Path, board: &str, positions: &[BoardPlacement]) -> Result<()> {
    let mut db = open(dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e| e.to_string())?;
    ensure_board(&tx, board)?;
    let mut expected = positions.iter().map(|p| (p.point.id.as_str(), p)).collect::<std::collections::HashMap<_, _>>();
    let changed = "NUTS_LAYOUT_CHANGED";
    if expected.len() != positions.len() { return Err(changed.into()); }
    {
        let mut query = tx.prepare("SELECT c.id,c.x,c.y,c.issue_id FROM board_cards c
            LEFT JOIN nuts_card_boards b ON b.card_id=c.id
            WHERE COALESCE(b.board_id,'default')=?1 AND NOT EXISTS
            (SELECT 1 FROM nuts_archived_issues a WHERE a.issue_id=c.issue_id)").map_err(|e| e.to_string())?;
        let rows = query.query_map([board], |row| Ok((row.get::<_,String>(0)?, row.get::<_,i64>(1)?,
            row.get::<_,i64>(2)?,row.get::<_,Option<String>>(3)?))).map_err(|e| e.to_string())?;
        for row in rows {
            let (id,x,y,issue) = row.map_err(|e| e.to_string())?;
            let p = expected.remove(id.as_str()).ok_or(changed)?;
            if (x,y) != (p.point.from_x,p.point.from_y) || issue != p.issue_id { return Err(changed.into()); }
        }
    }
    if !expected.is_empty() { return Err(changed.into()); }
    for p in positions.iter().map(|item| &item.point) {
        if (p.x,p.y) != (p.from_x,p.from_y) {
            tx.execute("UPDATE board_cards SET x=?1,y=?2 WHERE id=?3", params![p.x,p.y,p.id]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())
}

#[test]
fn topic_excerpts_bound_notes_and_exclude_paths_and_raw_urls() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    add(dir, "default", "Note", &"笔".repeat(300), "note", 0, 0).unwrap();
    let mut card = list(dir, "default").unwrap().remove(0);
    assert_eq!(card.layout_excerpt(), "笔".repeat(240));
    card.kind = "library".into();
    card.excerpt = "/private/document.md".into();
    assert!(card.layout_excerpt().is_empty());
    card.kind = "link".into();
    card.excerpt = "https://example.org/private".into();
    assert!(card.layout_excerpt().is_empty());
    card.description = Some("Summary".into());
    assert_eq!(card.layout_excerpt(), "Summary");
    card.link_note = Some("My note".into());
    assert_eq!(card.layout_excerpt(), "My note");
}

#[test]
fn board_layout_rejects_stale_moves_and_membership() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let first = add(dir,"default","A","first","note",0,0).unwrap();
    let last = add(dir,"default","B","second","note",1,1).unwrap();
    let mut rows: Vec<BoardPlacement> = serde_json::from_value(serde_json::json!([
        {"id":first,"fromX":0,"fromY":0,"x":32,"y":52},
        {"id":last,"fromX":1,"fromY":1,"x":276,"y":52}
    ])).unwrap();
    assert!(arrange(dir,"default",&rows[..1]).is_err());
    move_card(dir,&last,9,9).unwrap();
    assert!(arrange(dir,"default",&rows).is_err());
    assert_eq!(list(dir,"default").unwrap()[0].x,0);
    move_card(dir,&last,1,1).unwrap();
    let issue = create_issue_on_board(dir,"default","Test",&[last],None,"",&[],Default::default()).unwrap();
    assert!(arrange(dir,"default",&rows).is_err());
    rows[1].issue_id = Some(issue.clone());
    arrange(dir,"default",&rows).unwrap();
    let saved = list(dir,"default").unwrap();
    assert_eq!((saved[0].x,saved[1].x),(32,276));
    assert_eq!(saved[1].issue_id.as_ref(),Some(&issue));
    assert_eq!(saved[1].excerpt,"second");
}

pub fn create_issue_on_board(
    data_dir: &Path,
    board_id: &str,
    title: &str,
    card_ids: &[String],
    template: Option<&str>,
    goal: &str,
    positions: &[IssueCardPosition],
    format: super::settings::OutputFormat,
) -> Result<String> {
    let mut db = open(data_dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e| e.to_string())?;
    let id = create_issue_in(&tx, board_id, title, card_ids, template, goal)?;
    super::html::set_format(&tx,&id,format)?;
    position_issue(&tx, &id, card_ids, positions)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

pub(super) fn position_issue(tx: &rusqlite::Transaction<'_>, id: &str, card_ids: &[String], positions: &[IssueCardPosition]) -> Result<()> {
    if !positions.is_empty()
        && (positions.len() != card_ids.len()
            || positions.iter().map(|position| &position.id).collect::<HashSet<_>>().len() != positions.len())
    {
        return Err("The layout must include each selected card once".into());
    }
    for position in positions {
        let changed = tx.execute(
            "UPDATE board_cards SET x=?1, y=?2 WHERE id=?3 AND issue_id=?4 AND x=?5 AND y=?6",
            params![position.x, position.y, position.id, id, position.from_x, position.from_y],
        ).map_err(|error| error.to_string())?;
        if changed != 1 {
            return Err("A selected card moved or changed. Review the selection and try again.".into());
        }
    }
    Ok(())
}

pub(super) fn create_issue_in(
    tx: &rusqlite::Transaction<'_>, board_id: &str, title: &str,
    card_ids: &[String], template: Option<&str>, goal: &str,
) -> Result<String> {
    if card_ids.is_empty() || card_ids.len() > 64 {
        return Err("Select between 1 and 64 cards".into());
    }
    group_issue_cards(tx, board_id, title, card_ids, template, goal)
}

// A derivative can consist solely of library references, linked in the same transaction.
pub(super) fn group_issue_cards(
    tx: &rusqlite::Transaction<'_>, board_id: &str, title: &str,
    card_ids: &[String], template: Option<&str>, goal: &str,
) -> Result<String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 160 {
        return Err("Enter an issue title of up to 160 characters".into());
    }
    let err = |error: rusqlite::Error| error.to_string();
    ensure_board(tx, board_id)?;
    let issue_id = Uuid::new_v4().to_string();
    let mut source = String::new();
    let mut titles = Vec::with_capacity(card_ids.len());
    for card_id in card_ids {
        let (name, markdown): (String, String) = tx
            .query_row(
                "SELECT title, markdown FROM board_cards WHERE id = ?1 AND issue_id IS NULL AND COALESCE((SELECT board_id FROM nuts_card_boards WHERE card_id = board_cards.id), 'default') = ?2",
                params![card_id, board_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|_| "A selected card is missing or already belongs to an issue")?;
        source.push_str(&format!("## {name}\n\n{markdown}\n\n"));
        validate_markdown(&source)?;
        tx.execute(
            "UPDATE board_cards SET issue_id = ?2 WHERE id = ?1",
            params![card_id, issue_id],
        )
        .map_err(err)?;
        titles.push(name);
    }
    tx.execute(
        "INSERT INTO issues (id, title, source_name, source, status) VALUES (?1, ?2, ?3, ?4, 'draft')",
        params![issue_id, title, titles.join(" · "), source],
    ).map_err(err)?;
    tx.execute(
        "INSERT INTO nuts_issue_boards VALUES (?1, ?2)",
        params![issue_id, board_id],
    )
    .map_err(err)?;
    super::settings::save_task(tx, board_id, &issue_id, template, goal)?;
    Ok(issue_id)
}

pub fn attach_card(
    data_dir: &Path,
    board_id: &str,
    issue_id: &str,
    card_id: &str,
    x: i64,
    y: i64,
) -> Result<()> {
    let mut db = open(data_dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    attach_card_in_transaction(&tx, board_id, issue_id, card_id, x, y)?;
    tx.commit().map_err(|e| e.to_string())
}

fn attach_card_in_transaction(
    tx: &rusqlite::Transaction<'_>,
    board_id: &str,
    issue_id: &str,
    card_id: &str,
    x: i64,
    y: i64,
) -> Result<()> {
    let (mut source, mut names): (String,String) = tx.query_row(
        "SELECT source, source_name FROM issues WHERE id = ?1 AND
         COALESCE((SELECT board_id FROM nuts_issue_boards WHERE issue_id = issues.id), 'default') = ?2
         AND NOT EXISTS(SELECT 1 FROM nuts_archived_issues WHERE issue_id = issues.id)",
        params![issue_id, board_id], |r| Ok((r.get(0)?,r.get(1)?)),
    ).map_err(|_| "Issue does not belong to this board or is archived")?;
    let (title, markdown, kind): (String,String,String) = tx.query_row(
        "SELECT title, markdown, kind FROM board_cards WHERE id = ?1 AND issue_id IS NULL AND
         COALESCE((SELECT board_id FROM nuts_card_boards WHERE card_id = board_cards.id), 'default') = ?2",
        params![card_id, board_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)),
    ).map_err(|_| "Card is missing or already belongs to an issue")?;
    tx.execute(
        "UPDATE board_cards SET issue_id=?2, x=?3, y=?4 WHERE id=?1",
        params![card_id, issue_id, x, y],
    )
    .map_err(|e| e.to_string())?;
    if kind == "link" && super::references::attach_matching_card(tx, issue_id, card_id, &markdown)? {
        return Ok(());
    }
    source.push_str(&format!("\n\n## {title}\n\n{markdown}\n"));
    validate_markdown(&source)?;
    names.push_str(" · ");
    names.push_str(&title);
    tx.execute(
        "UPDATE issues SET source=?2, source_name=?3 WHERE id=?1",
        params![issue_id, source, names],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn open_issue(data_dir: &Path, id: &str) -> Result<()> {
    let mut db = open(data_dir)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let changed = tx
        .execute(
            "UPDATE issues SET status = 'open' WHERE id = ?1 AND status = 'draft'",
            [id],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("Issue is no longer waiting to be opened".into());
    }
    super::enqueue_open(&tx, id)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn note_revision_preserves_location_and_rejects_stale_edits() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path();
        let id = add(data, DEFAULT, "旧灵感", "旧灵感\n\n原文", "note", 75, -32).unwrap();
        let issue = super::super::create(data, "Imported issue", "source.md", "# Keep the imported source").unwrap();
        attach_card(data, DEFAULT, &issue, &id, 75, -32).unwrap();

        update_note(data, DEFAULT, &id, "旧灵感\n\n原文", "新标题\n\n### 修正").unwrap();
        assert_eq!(update_note(data, DEFAULT, &id, "旧灵感\n\n原文", "会覆盖的新稿").unwrap_err(), "NUT_NOTE_CHANGED");
        let card = list(data, DEFAULT).unwrap().into_iter().find(|card| card.id == id).unwrap();
        assert_eq!((card.title.as_str(), card.excerpt.as_str(), card.x, card.y), ("新标题", "新标题\n\n### 修正", 75, -32));
        assert_eq!(card.issue_id.as_deref(), Some(issue.as_str()));
        let claim = super::super::claim(data, &issue, None).unwrap();
        assert_eq!(claim.source, "# Keep the imported source\n\n## 新标题\n\n新标题\n\n### 修正\n");
        assert_eq!(claim.issue.source_name, "source.md · 新标题");

        let capture = add_card(data, CAPTURE_INBOX, "Inbox", "Inbox", "note", None, None, None).unwrap();
        update_note(data, CAPTURE_INBOX, &capture, "Inbox", "Revised inbox").unwrap();
        place_capture(data, &capture, DEFAULT, Some((100, 100))).unwrap();
        assert_eq!(update_note(data, CAPTURE_INBOX, &capture, "Revised inbox", "Late save").unwrap_err(), "NUT_NOTE_CHANGED");
    }
    #[test]
    fn quick_capture_stays_off_boards_until_placed_once() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let board = create_board(data, "课题", "custom", "zh-CN").unwrap();
        let id = add_card(
            data, CAPTURE_INBOX, "共用快记", "原始内容", "note", None, None, None,
        ).unwrap();
        assert!(list(data, DEFAULT).unwrap().is_empty());
        assert!(list(data, &board).unwrap().is_empty());
        assert_eq!(list(data, CAPTURE_INBOX).unwrap()[0].id, id);
        assert!(place_capture(data, &id, "absent", None).is_err());
        assert_eq!(list(data, CAPTURE_INBOX).unwrap()[0].excerpt, "原始内容");
        place_capture(data, &id, &board, None).unwrap();
        assert!(place_capture(data, &id, DEFAULT, None).is_err());
        assert!(list(data, CAPTURE_INBOX).unwrap().is_empty());
        let cards = list(data, &board).unwrap();
        assert_eq!((cards[0].x, cards[0].y), (30, 52));
        assert_eq!((cards[0].id.as_str(), cards[0].excerpt.as_str()), (id.as_str(), "原始内容"));
        let dragged = add_card(data, CAPTURE_INBOX, "Dragged", "Text", "note", None, None, None).unwrap();
        place_capture(data, &dragged, &board, Some((-91, 240))).unwrap();
        let reloaded = list(data, &board).unwrap();
        let card = reloaded.iter().find(|card| card.id == dragged).unwrap();
        assert_eq!((card.x, card.y), (-91, 240));
    }

    #[test]
    fn creating_issue_commits_layout_with_membership_and_rolls_back_stale_positions() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/nuts");
        let first = super::super::materials::import(
            data, DEFAULT, &fixtures.join("classroom-observation.md"), 24, 52,
        ).unwrap();
        let second = super::super::materials::import(
            data, DEFAULT, &fixtures.join("classroom-follow-up.md"), 46, 74,
        ).unwrap();
        let neighbor = add(data, DEFAULT, "Nearby note", "Stay put", "note", 500, 52).unwrap();
        let members = [first.clone(), second.clone()];
        let mut positions = [
            IssueCardPosition { id: first, from_x: 24, from_y: 52, x: 24, y: 52 },
            IssueCardPosition { id: second, from_x: 45, from_y: 74, x: 268, y: 52 },
        ];
        assert!(create_issue_on_board(data, DEFAULT, "Lesson", &members, None, "", &positions, Default::default()).is_err());
        let cards = list(data, DEFAULT).unwrap();
        assert_eq!((cards[1].x, cards[1].y), (46, 74));
        assert!(cards.iter().all(|card| card.issue_id.is_none()));
        assert!(crate::core::nuts::list(data).unwrap().is_empty());

        positions[1].from_x = 46;
        let issue = create_issue_on_board(data, DEFAULT, "Lesson", &members, None, "", &positions, Default::default()).unwrap();
        let cards = list(data, DEFAULT).unwrap();
        for position in positions {
            let saved = cards.iter().find(|card| card.id == position.id).unwrap();
            assert_eq!(saved.issue_id.as_deref(), Some(issue.as_str()));
            assert_eq!((saved.x, saved.y), (position.x, position.y));
        }
        let saved = cards.iter().find(|card| card.id == neighbor).unwrap();
        assert_eq!((saved.x, saved.y, saved.issue_id.as_deref()), (500, 52, None));
    }

    #[test]
    fn standalone_notes_take_separate_positions_on_the_selected_board() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let board = create_board(dir, "Classroom", "custom", "en-US").unwrap();
        add(dir, &board, "Sample", "Observation", "note", 30, 52).unwrap();

        for text in ["First capture", "Second capture"] {
            add_card(dir, &board, text, text, "note", None, None, None).unwrap();
        }

        let cards = list(dir, &board).unwrap();
        let positions: Vec<_> = cards.iter().map(|card| (card.x, card.y)).collect();
        assert_eq!(positions, [(30, 52), (270, 52), (510, 52)]);
        assert!(list(dir, DEFAULT).unwrap().is_empty());
    }

    #[test]
    fn renames_and_deletes_only_empty_boards() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let id = create_board(dir, "Original", "research", "en-US").unwrap();
        rename_board(dir, &id, " Renamed ").unwrap();
        assert_eq!(boards(dir).unwrap()[1].name, "Renamed");
        assert_eq!(super::super::settings::config(dir, &id).unwrap()["scene"], "research");
        rename_board(dir, DEFAULT, "Other").unwrap();
        assert_eq!(boards(dir).unwrap()[0].name, "Other");

        assert!(remove_empty_board(dir, &id, true).unwrap());
        let card = add(dir, &id, "Source", "Evidence", "note", 0, 0).unwrap();
        assert!(!remove_empty_board(dir, &id, false).unwrap());
        let issue = create_issue(dir, &id, "Issue", &[card.clone()], None, "").unwrap();
        remove(dir, &id, &[card], Some(&issue)).unwrap();
        assert!(!remove_empty_board(dir, &id, false).unwrap());

        let empty = create_board(dir, "Mistake", "article", "en-US").unwrap();
        assert!(remove_empty_board(dir, &empty, false).unwrap());
        assert!(!boards(dir).unwrap().iter().any(|board| board.id == empty));
        assert!(add(dir, &empty, "Late import", "Evidence", "note", 0, 0).is_err());
    }

    #[test]
    fn deleting_the_first_board_preserves_legacy_content_and_keeps_one_board() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path();
        assert!(remove_empty_board(data, DEFAULT, false).is_err());
        let custom = create_board(data, "自定义", "custom", "zh-CN").unwrap();
        let db = open(data).unwrap();
        db.execute("INSERT INTO board_cards VALUES ('legacy','Legacy','text','note',0,0,NULL)", []).unwrap();
        assert!(!remove_empty_board(data, DEFAULT, false).unwrap());
        db.execute("DELETE FROM board_cards WHERE id='legacy'", []).unwrap();
        assert!(remove_empty_board(data, DEFAULT, false).unwrap());
        assert_eq!(boards(data).unwrap().into_iter().map(|b| b.id).collect::<Vec<_>>(), [custom.clone()]);
        assert!(remove_empty_board(data, &custom, false).is_err());
        assert!(add(data, DEFAULT, "Late", "text", "note", 0, 0).is_err());
        let issue = super::super::create(data, "Imported", "source.md", "Source").unwrap();
        let claim = super::super::claim_next(data, Some(&custom)).unwrap().unwrap();
        assert_eq!(claim.issue.id, issue);
        assert_eq!(claim.issue.board_id, custom);
        assert!(claim.rules.text.is_empty());
        assert!(claim.rules.file_skills.unwrap().is_empty());
        assert!(claim.task.template.is_none());
    }

    #[test]
    fn search_finds_full_note_body_and_card_titles_across_boards() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let other = create_board(dir, "Other", "article", "en-US").unwrap();
        let body = format!("为什么AI 这么厉害，大多数人却没办法用AI 赚到钱？\n{}真正赚到钱", "还有很多人想知道怎么".repeat(50));
        let note = add(dir, &other, "Idea", &body, "note", 0, 0).unwrap();
        let file = add(dir, DEFAULT, "ÉTUDE.md", &body, "markdown", 0, 0).unwrap();

        assert_eq!(list(dir, &other).unwrap()[0].excerpt, body);
        for query in ["赚钱", "赚到钱", "真正赚钱", "到钱"] {
            let results = search_cards(dir, query).unwrap();
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].id, note);
            assert_eq!(results[0].board_id, other);
        }
        let short = add(dir, DEFAULT, "怎么赚钱", "正文", "note", 0, 0).unwrap();
        assert!(search_cards(dir, "怎么赚到钱").unwrap().iter().any(|card| card.id == short));
        assert!(search_cards(dir, "赚了很多钱").unwrap().is_empty());
        let results = search_cards(dir, "étude").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, file);
        assert_eq!(results[0].board_id, DEFAULT);
    }

    #[test]
    fn search_matches_one_extra_han_character_and_ranks_exact_first() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let exact = add(dir, DEFAULT, "一起复盘", "正文", "note", 0, 0).unwrap();
        let approximate = add(dir, DEFAULT, "周报", "明天复个盘", "note", 0, 0).unwrap();
        add(dir, DEFAULT, "计划", "安排复习，盘点资料", "note", 0, 0).unwrap();

        let ids = |query| {
            search_cards(dir, query).unwrap().into_iter().map(|card| card.id).collect::<Vec<_>>()
        };
        assert_eq!(ids("复盘"), [exact.clone(), approximate.clone()]);
        assert_eq!(ids("复个盘"), [approximate, exact]);
        assert!(ids(" ").is_empty());
    }

    #[test]
    fn batch_removal_rolls_back_if_selection_crosses_boards() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let other = create_board(dir, "Other", "article", "en-US").unwrap();
        let first = add(dir, DEFAULT, "First", "First", "note", 0, 0).unwrap();
        let second = add(dir, DEFAULT, "Second", "Second", "note", 0, 0).unwrap();
        let outside = add(dir, &other, "Outside", "Outside", "note", 0, 0).unwrap();
        assert!(remove(dir, DEFAULT, &[first.clone(), outside], None).is_err());
        assert_eq!(list(dir, DEFAULT).unwrap().len(), 2);
        remove(dir, DEFAULT, &[first, second], None).unwrap();
        assert!(list(dir, DEFAULT).unwrap().is_empty());
        assert_eq!(list(dir, &other).unwrap().len(), 1);
    }

    #[test]
    fn link_notes_survive_preview_changes_and_follow_the_next_claim() {
        use super::super::{link_preview, settings};
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let url = "https://example.com/test";
        let link = add(dir, DEFAULT, "example.com", url, "link", 0, 0).unwrap();
        let edit = |note: &str| link_preview::Edit {
            title: "我的标题".into(), note: note.into(), expected_title: String::new(), expected_note: String::new()
        };
        link_preview::save(dir, DEFAULT, &link, None, edit("参考第三节")).unwrap();
        assert!(link_preview::save(dir, DEFAULT, &link, None, edit("旧窗口")).is_err());
        let db = open(dir).unwrap();
        db.execute("INSERT INTO nuts_link_previews VALUES(?1,'web',NULL)", [&link]).unwrap();
        let card = list(dir, DEFAULT).unwrap().pop().unwrap();
        assert!(!card.preview_ready);
        assert_eq!(card.title, "我的标题");
        assert_eq!(card.url.as_deref(), Some(url));
        let issue = create_issue(dir, DEFAULT, "Issue", &[link.clone()], None, "").unwrap();
        let context = settings::issue_context(dir, &issue, "zh-CN").unwrap();
        assert_eq!(context["materials"][0]["link_note"], "参考第三节");
        open_issue(dir, &issue).unwrap();
        let claim = super::super::claim(dir, &issue, None).unwrap();
        assert_eq!(claim.links[0].note, "参考第三节");
        assert_eq!(claim.links[0].url, url);
    }

    #[test]
    fn grouped_link_removal_updates_the_next_claim() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let note = add(dir, DEFAULT, "Notes", "Keep this", "note", 0, 0).unwrap();
        let url = "https://example.com/unavailable";
        let link = add(dir, DEFAULT, "example.com", url, "link", 0, 0).unwrap();
        let issue = create_issue(dir, DEFAULT, "Issue", &[note, link.clone()], None, "").unwrap();
        assert!(remove(dir, DEFAULT, std::slice::from_ref(&link), None).is_err());
        remove(dir, DEFAULT, &[link], Some(&issue)).unwrap();
        assert_eq!(list(dir, DEFAULT).unwrap().len(), 1);
        open_issue(dir, &issue).unwrap();
        let claim = super::super::claim(dir, &issue, None).unwrap();
        assert!(claim.source.contains("Keep this"));
        assert!(!claim.source.contains(url));
        assert_eq!(claim.issue.source_name, "Notes");
    }

    #[test]
    fn saved_cards_become_one_claimable_issue() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let note = add(dir, DEFAULT, "想法", "比较提问", "note", 10, 20).unwrap();
        let sample = include_str!("../../../../tests/fixtures/nuts/classroom-observation.md");
        let file = add(dir, DEFAULT, "课堂.md", sample, "markdown", 240, 40).unwrap();
        let other = create_board(dir, "另一张板", "article", "en-US").unwrap();
        let other_card = add(dir, &other, "独立内容", "正文", "note", 32, 40).unwrap();
        assert_eq!(list(dir, &other).unwrap().len(), 1);
        assert!(create_issue(
            dir,
            DEFAULT,
            "跨板混合",
            &[note.clone(), other_card.clone()],
            None,
            ""
        )
        .is_err());
        let other_issue = create_issue(
            dir,
            &other,
            "另一张板的议题",
            &[other_card],
            Some("做提纲"),
            "比较课堂问题",
        )
        .unwrap();
        assert_eq!(crate::core::nuts::list(dir).unwrap()[0].board_id, other);
        assert_eq!(
            list(dir, &other).unwrap()[0].issue_id.as_deref(),
            Some(other_issue.as_str())
        );
        let config = super::super::settings::config(dir, &other).unwrap();
        let initial = config["rules"]["version"].as_i64().unwrap();
        let rules =
            super::super::settings::save_rules(dir, &other, "验证规则", "保留证据", initial).unwrap();
        assert_eq!(rules.version, initial + 1);
        assert!(super::super::settings::save_rules(dir, &other, "旧编辑", "冲突", initial).is_err());
        open_issue(dir, &other_issue).unwrap();
        let claim = crate::core::nuts::claim(dir, &other_issue, None).unwrap();
        assert_eq!(claim.task.template.as_deref(), Some("做提纲"));
        assert_eq!(claim.task.goal, "比较课堂问题");
        assert_eq!(claim.rules.text, "保留证据");
        super::super::settings::save_rules(dir, &other, "新规则", "另行规则", rules.version).unwrap();
        let from_issue = super::super::settings::issue_context(dir, &other_issue, "en-US").unwrap();
        assert_eq!(from_issue["rules"]["version"], rules.version);
        assert_eq!(from_issue["rules"]["text"], "保留证据");
        move_card(dir, &note, 65, 75).unwrap();
        assert_eq!(
            (
                list(dir, DEFAULT).unwrap()[0].x,
                list(dir, DEFAULT).unwrap()[0].y
            ),
            (65, 75)
        );
        assert!(create_issue(
            dir,
            DEFAULT,
            "课堂",
            &[note.clone(), note.clone()],
            None,
            ""
        )
        .is_err());
        assert_eq!(list(dir, DEFAULT).unwrap().len(), 2);
        let issue = create_issue(dir, DEFAULT, "课堂", &[note, file], None, "").unwrap();
        let cards = list(dir, DEFAULT).unwrap();
        assert_eq!(cards.len(), 2);
        assert_eq!((cards[0].x, cards[0].y), (65, 75));
        assert!(cards
            .iter()
            .all(|card| card.issue_id.as_deref() == Some(issue.as_str())
                && card.issue_title.as_deref() == Some("课堂")));
        move_card(dir, &cards[0].id, 90, 100).unwrap();
        assert_eq!(
            (
                list(dir, DEFAULT).unwrap()[0].x,
                list(dir, DEFAULT).unwrap()[0].y
            ),
            (90, 100)
        );
        assert!(create_issue(dir, DEFAULT, "重复成题", &[cards[0].id.clone()], None, "").is_err());
        let before = list(dir, DEFAULT).unwrap();
        move_group(dir, &issue, -1000, 5000).unwrap();
        let after = list(dir, DEFAULT).unwrap();
        assert_eq!(after[0].x, before[0].x - 1000);
        assert_eq!(after[1].x - after[0].x, before[1].x - before[0].x);
        assert!(before
            .iter()
            .zip(after.iter())
            .all(|(old, new)| new.y == old.y + 5000));
        assert!(crate::core::nuts::claim(dir, &issue, None).is_err());
        open_issue(dir, &issue).unwrap();
        let claim = crate::core::nuts::claim(dir, &issue, None).unwrap();
        assert!(claim.source.contains("比较提问") && claim.source.contains(sample));
        let link = add(
            dir,
            DEFAULT,
            "example.org",
            "https://example.org/study",
            "link",
            2010,
            -1250,
        )
        .unwrap();
        attach_card(dir, DEFAULT, &issue, &link, 2250, -1230).unwrap();
        let current_card = list(dir, DEFAULT)
            .unwrap()
            .into_iter()
            .find(|card| card.id == link)
            .unwrap();
        assert_eq!((current_card.x, current_card.y), (2250, -1230));
        assert_eq!(
            current_card.url.as_deref(),
            Some("https://example.org/study")
        );
        assert!(!claim.source.contains("example.org"));
        assert!(attach_card(dir, DEFAULT, &issue, &link, 3500, 2500).is_err());
        crate::core::nuts::reopen(dir, &issue).unwrap();
        let next = crate::core::nuts::claim(dir, &issue, None).unwrap();
        assert!(next.source.contains("https://example.org/study"));
        detach_card(dir, DEFAULT, &issue, &link, -500, 900).unwrap();
        let detached = list(dir, DEFAULT).unwrap().into_iter().find(|card| card.id == link).unwrap();
        assert_eq!((detached.x, detached.y, detached.issue_id), (-500, 900, None));
        let next_issue = crate::core::nuts::list(dir).unwrap().remove(0);
        assert!(!next_issue.source_name.contains("example.org"));
        crate::core::nuts::submit(dir, &issue, &next.token, "## Draft").unwrap();
        crate::core::nuts::save_result(dir, &issue, 1, None, |_| Ok(())).unwrap();
        crate::core::nuts::set_archived(dir, &issue, true).unwrap();
        assert_eq!(list(dir, DEFAULT).unwrap().len(), 1);
        assert!(crate::core::nuts::claim(dir, &issue, Some("supplement".into())).is_err());
        assert!(crate::core::nuts::reopen(dir, &issue).is_err());
        crate::core::nuts::set_archived(dir, &issue, false).unwrap();
        assert_eq!(list(dir, DEFAULT).unwrap().len(), 3);
        crate::core::nuts::reopen(dir, &issue).unwrap();
        let restored = crate::core::nuts::claim_next(dir, Some(DEFAULT)).unwrap().unwrap();
        assert!(!restored.source.contains("https://example.org/study"));
    }
}
