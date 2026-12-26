use std::{
    io::Read,
    path::Path,
    time::{Duration, Instant},
};

use html5ever::{parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use rusqlite::{params, OptionalExtension};
use url::Url;

use super::{open, Result};
use crate::core::image_import::{fetch_raster, public_web_request};

#[derive(Default)]
struct Metadata {
    title: Option<String>,
    social_title: Option<String>,
    image: Option<String>,
    description: Option<String>,
    heading: Option<String>,
    paragraph: Option<String>,
    article_image: Option<String>,
}

fn clean(value: &str, max: usize) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

fn text(node: &Handle, depth: usize, out: &mut String) {
    if depth > 12 || out.len() > 2048 {
        return;
    }
    match &node.data {
        NodeData::Text { contents } => out.extend(contents.borrow().chars().take(1024)),
        NodeData::Element { name, .. }
            if matches!(name.local.as_ref(), "script" | "style" | "noscript") =>
        {
            ()
        }
        _ => {
            for child in node.children.borrow().iter() {
                text(child, depth + 1, out);
            }
        }
    }
}

fn metadata(node: &Handle, result: &mut Metadata) {
    visit(node, result, 0, false)
}

fn visit(node: &Handle, result: &mut Metadata, depth: usize, mut article: bool) {
    if depth > 64 {
        return;
    }
    if let NodeData::Element { name, attrs, .. } = &node.data {
        match name.local.as_ref() {
            "title" if result.title.is_none() => {
                result.title = node
                    .children
                    .borrow()
                    .iter()
                    .find_map(|child| match &child.data {
                        NodeData::Text { contents } => Some(contents.borrow().to_string()),
                        _ => None,
                    });
            }
            "meta" => {
                let attrs = attrs.borrow();
                let attr = |key: &str| {
                    attrs
                        .iter()
                        .find(|a| a.name.local.as_ref() == key)
                        .map(|a| a.value.as_ref())
                };
                let key = attr("property").or_else(|| attr("name"));
                if let Some(content) = attr("content").map(str::trim).filter(|s| !s.is_empty()) {
                    match key.map(str::to_ascii_lowercase).as_deref() {
                        Some("og:description") => result.description = Some(clean(content, 360)),
                        Some("description" | "twitter:description")
                            if result.description.is_none() =>
                        {
                            result.description = Some(clean(content, 360))
                        }
                        Some("og:title") => result.social_title = Some(content.into()),
                        Some("twitter:title") if result.social_title.is_none() => {
                            result.social_title = Some(content.into())
                        }
                        Some("og:image") if result.image.is_none() => {
                            result.image = Some(content.into())
                        }
                        Some("twitter:image") if result.image.is_none() => {
                            result.image = Some(content.into())
                        }
                        _ => {}
                    }
                }
            }
            "script" | "style" | "template" | "nav" | "aside" | "footer" | "noscript" => return,
            "article" | "main" => article = true,
            "h1" | "p" if result.heading.is_none() || result.paragraph.is_none() => {
                let mut value = String::new();
                text(node, 0, &mut value);
                let value = clean(&value, 360);
                if name.local.as_ref() == "h1" {
                    if !value.is_empty() {
                        result.heading.get_or_insert(value);
                    }
                } else if value.chars().count() >= 24 {
                    result.paragraph.get_or_insert(value);
                }
            }
            "img" if article && result.article_image.is_none() => {
                result.article_image = attrs
                    .borrow()
                    .iter()
                    .find(|a| a.name.local.as_ref() == "src" && !a.value.trim().is_empty())
                    .map(|a| a.value.to_string());
            }
            _ => {}
        }
    }
    for child in node.children.borrow().iter() {
        visit(child, result, depth + 1, article);
    }
}

fn fetch_page(mut url: Url) -> Result<(Metadata, Url)> {
    let deadline = Instant::now() + Duration::from_secs(8);
    for _ in 0..4 {
        let response = public_web_request(&url, deadline, "text/html,application/xhtml+xml")?;
        if (300..400).contains(&response.status()) {
            let next = response
                .header("Location")
                .ok_or("Missing redirect address")?;
            let next = url.join(next).map_err(|e| e.to_string())?;
            if url.scheme() == "https" && next.scheme() != "https" {
                return Err("Insecure redirect blocked".into());
            }
            url = next;
            continue;
        }
        if !response.header("Content-Type").is_some_and(|value| {
            value.starts_with("text/html") || value.starts_with("application/xhtml+xml")
        }) {
            return Err("Link did not return an HTML page".into());
        }
        return Ok((read_metadata(response.into_reader())?, url));
    }
    Err("Too many redirects".into())
}

fn parse_metadata(bytes: &[u8]) -> Metadata {
    let source = String::from_utf8_lossy(bytes);
    let dom = parse_document(RcDom::default(), Default::default()).one(source.as_ref());
    let mut result = Metadata::default();
    metadata(&dom.document, &mut result);
    result
}

// A slow article body must not discard a complete set of sharing tags.
fn read_metadata(reader: impl Read) -> Result<Metadata> {
    let mut reader = reader.take(512 * 1024);
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut found_head = false;
    loop {
        let n = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) if found_head => break,
            Err(e) => return Err(e.to_string()),
        };
        let start = bytes.len().saturating_sub(6);
        bytes.extend_from_slice(&chunk[..n]);
        if !found_head
            && bytes[start..]
                .windows(7)
                .any(|w| w.eq_ignore_ascii_case(b"</head>"))
        {
            found_head = true;
            let meta = parse_metadata(&bytes);
            if (meta.social_title.is_some() || meta.title.is_some())
                && meta.description.is_some()
                && meta.image.is_some()
            {
                return Ok(meta);
            }
        }
    }
    Ok(parse_metadata(&bytes))
}

fn is_verification_title(title: &str) -> bool {
    let title = title.trim().to_ascii_lowercase();
    matches!(
        title.as_str(),
        "百度安全验证"
            | "安全验证"
            | "just a moment..."
            | "access denied"
            | "attention required! | cloudflare"
    )
}

#[derive(serde::Deserialize)]
pub struct Edit {
    pub title: String,
    pub note: String,
    pub expected_title: String,
    pub expected_note: String,
}

pub fn save(dir: &Path, board: &str, id: &str, issue: Option<&str>, edit: Edit) -> Result<()> {
    let db = open(dir)?;
    if edit.title.chars().count() > 220 || edit.note.chars().count() > 1000 {
        return Err("Link title or note too long".into());
    }
    let changed=db.execute("INSERT INTO nuts_link_details(card_id,custom_title,note)
        SELECT c.id,NULLIF(?4,''),?5 FROM board_cards c LEFT JOIN nuts_link_details d ON d.card_id=c.id
        WHERE c.kind='link' AND c.id=?1 AND c.issue_id IS ?2
        AND NOT EXISTS(SELECT 1 FROM nuts_archived_issues WHERE issue_id=c.issue_id)
        AND COALESCE((SELECT board_id FROM nuts_card_boards WHERE card_id=c.id),'default')=?3
        AND COALESCE(d.custom_title,'')=?6 AND COALESCE(d.note,'')=?7
        ON CONFLICT(card_id) DO UPDATE SET custom_title=excluded.custom_title,note=excluded.note",
        params![id,issue,board,edit.title.trim(),edit.note.trim(),edit.expected_title,edit.expected_note]).map_err(|e|e.to_string())?;
    if changed == 0 {
        return Err("NUT_LINK_CHANGED".into());
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct ClaimLink {
    pub url: String,
    pub title: String,
    pub note: String,
}

pub fn claim_links(db: &rusqlite::Connection, id: &str) -> Result<Vec<ClaimLink>> {
    let mut q = db
        .prepare(
            "SELECT c.markdown,l.display_title,COALESCE(l.note,'') FROM board_cards c
        JOIN nuts_link_info l ON l.card_id=c.id WHERE c.issue_id=?1 ORDER BY c.rowid",
        )
        .map_err(|e| e.to_string())?;
    let rows = q
        .query_map([id], |r| {
            Ok(ClaimLink {
                url: r.get(0)?,
                title: r.get(1)?,
                note: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())
}

fn thumbnail(data: &str) -> Option<String> {
    use crate::core::image_import::{decode_raster_data, raster_data};
    let bytes = decode_raster_data(data).ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(96 * 1024 * 1024);
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(480, 320).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
        .encode_image(&img)
        .ok()?;
    raster_data(&out).ok()
}

fn store(
    db: &mut rusqlite::Connection,
    id: &str,
    raw: &str,
    generation: i64,
    title: Option<String>,
    description: Option<String>,
    image: Option<String>,
) -> Result<bool> {
    let tx = db.transaction().map_err(|e| e.to_string())?;
    let changed=tx.execute("UPDATE nuts_link_details SET description=COALESCE(?4,description),checked=unixepoch()
        WHERE card_id=?1 AND generation=?2 AND EXISTS(SELECT 1 FROM board_cards WHERE id=?1 AND kind='link' AND markdown=?3)",
        params![id,generation,raw,description]).map_err(|e|e.to_string())?;
    if changed == 0 {
        return Ok(false);
    }
    if title.is_some() || image.is_some() {
        tx.execute("INSERT INTO nuts_link_previews(card_id,title,image) VALUES (?1,?2,?3)
        ON CONFLICT(card_id) DO UPDATE SET title=COALESCE(excluded.title,title),image=COALESCE(excluded.image,image)",
        params![id,title,image]).map_err(|e|e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn refresh(data_dir: &Path, id: &str) -> Result<bool> {
    let mut db = open(data_dir)?;
    let raw: Option<String> = db
        .query_row(
            "SELECT markdown FROM board_cards WHERE id=?1 AND kind='link'",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(raw) = raw else { return Ok(false) };
    let generation=db.query_row("INSERT INTO nuts_link_details(card_id,generation) SELECT id,1 FROM board_cards WHERE id=?1 AND kind='link'
        ON CONFLICT(card_id) DO UPDATE SET generation=generation+1 RETURNING generation",[id],|r|r.get(0)).map_err(|e|e.to_string())?;
    let (meta, url) = fetch_page(Url::parse(&raw).map_err(|e| e.to_string())?)?;
    if [meta.title.as_deref(), meta.social_title.as_deref()]
        .into_iter()
        .flatten()
        .any(is_verification_title)
    {
        return Ok(false);
    }
    let title = [meta.social_title, meta.title, meta.heading]
        .into_iter()
        .flatten()
        .map(|s| clean(&s, 220))
        .find(|s| !s.is_empty());
    let description = meta.description.or(meta.paragraph);
    let image = [meta.image, meta.article_image]
        .into_iter()
        .flatten()
        .filter_map(|value| url.join(&value).ok())
        .filter(|u| url.scheme() != "https" || u.scheme() == "https")
        .find_map(|u| thumbnail(&fetch_raster(u.as_str()).ok()?));
    if title.is_none() && description.is_none() && image.is_none() {
        return Ok(false);
    }
    store(&mut db, id, &raw, generation, title, description, image)
}

pub fn preview(dir: &Path, id: &str) -> Result<serde_json::Value> {
    open(dir)?.query_row("SELECT page_title,description,image FROM nuts_link_info WHERE card_id=?1",[id],|r|Ok(serde_json::json!({
        "page_title":r.get::<_,Option<String>>(0)?, "description":r.get::<_,Option<String>>(1)?,
        "preview_image":r.get::<_,Option<String>>(2)?
    }))).map_err(|e|e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_verification_titles_without_matching_article_titles() {
        assert!(is_verification_title(" 百度安全验证 "));
        assert!(is_verification_title("Just a moment..."));
        assert!(!is_verification_title("百度安全验证功能使用指南"));
    }

    #[test]
    fn reads_social_metadata_and_decodes_title_entities() {
        let dom = parse_document(RcDom::default(), Default::default()).one(
            "<title>Fallback</title><meta property='og:title' content='课堂 &amp; 观察'>\
             <meta property='og:image' content='/cover.jpg'><body><title>Ignored</title>",
        );
        let mut result = Metadata::default();
        metadata(&dom.document, &mut result);
        assert_eq!(result.title.as_deref(), Some("Fallback"));
        assert_eq!(result.social_title.as_deref(), Some("课堂 & 观察"));
        assert_eq!(result.image.as_deref(), Some("/cover.jpg"));
    }

    #[test]
    fn only_current_preview_updates_live_card() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let url = "https://example.com/post";
        let id =
            super::super::board::add(dir, "default", "example.com", url, "link", 0, 0).unwrap();
        let mut db = open(dir).unwrap();
        db.execute(
            "INSERT INTO nuts_link_details(card_id,generation,note) VALUES (?1,2,'manual')",
            [&id],
        )
        .unwrap();
        assert!(store(
            &mut db,
            &id,
            url,
            2,
            Some("new".into()),
            Some("excerpt".into()),
            Some("cover".into())
        )
        .unwrap());
        assert!(!store(&mut db, &id, url, 1, Some("late".into()), None, None).unwrap());
        assert!(store(&mut db, &id, url, 2, Some("newer".into()), None, None).unwrap());
        let info = preview(dir, &id).unwrap();
        assert_eq!(info["page_title"], "newer");
        assert_eq!(info["description"], "excerpt");
        assert_eq!(info["preview_image"], "cover");
        db.execute("DELETE FROM board_cards WHERE id=?1", [&id])
            .unwrap();
        assert!(!store(&mut db, &id, url, 2, Some("deleted".into()), None, None).unwrap());
        assert!(preview(dir, &id).is_err());
    }

    #[test]
    #[ignore = "requires public web access"]
    fn public_link_preview_smoke() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let url = "https://github.com/rust-lang/rust";
        let id = super::super::board::add(dir, "default", "github.com", url, "link", 0, 0).unwrap();
        assert!(refresh(dir, &id).unwrap());
        let info = preview(dir, &id).unwrap();
        assert!(info["page_title"].as_str().unwrap().contains("rust"));
        assert!(info["description"].is_string());
        assert!(info["preview_image"]
            .as_str()
            .is_some_and(|s| s.starts_with("data:image/jpeg;base64,")));
    }

    #[test]
    fn complete_head_does_not_wait_for_body() {
        struct UnreadableBody;
        impl Read for UnreadableBody {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                panic!("unnecessary body read")
            }
        }
        let head = b"<title>Page</title><meta name='description' content='News'><meta property='og:image' content='cover.png'></head>";
        assert_eq!(
            read_metadata(head.as_slice().chain(UnreadableBody))
                .unwrap()
                .title
                .as_deref(),
            Some("Page")
        );
    }

    #[test]
    fn summaries_and_large_images() {
        let parse = |html: &str| {
            let dom = parse_document(RcDom::default(), Default::default()).one(html.to_owned());
            let mut meta = Metadata::default();
            metadata(&dom.document, &mut meta);
            meta
        };
        let meta=parse("<meta name='description' content='fallback'><meta property='OG:description' content='研究 &amp; 设计'><main><h1>标题</h1><img src='/article.jpg'></main>");
        assert_eq!(meta.description.as_deref(), Some("研究 & 设计"));
        assert_eq!(meta.heading.as_deref(), Some("标题"));
        assert_eq!(meta.article_image.as_deref(), Some("/article.jpg"));
        let meta=parse("<nav><p>Navigation text must never be used here</p></nav><article><p>A useful article <b>paragraph</b> goes here.</p></article>");
        assert_eq!(
            meta.paragraph.as_deref(),
            Some("A useful article paragraph goes here.")
        );
        let image = image::RgbImage::from_fn(1000, 700, |x, y| {
            let n = (x + y * 1000).wrapping_mul(2654435761);
            image::Rgb([n as u8, (n >> 12) as u8, (n >> 24) as u8])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let data = crate::core::image_import::raster_data(png.get_ref()).unwrap();
        assert!(data.len() > 512 * 1024);
        let small = thumbnail(&data).unwrap();
        assert!(small.len() < 512 * 1024);
    }
}
