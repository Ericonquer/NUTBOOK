//! Resolve only declared resources. Never scan the submitting workspace or copy
//! arbitrary siblings. Text resources share the existing per-version asset store.
use super::{draft_assets, enabled, Result};
use cssparser::{Parser, ParserInput, Token};
use html5ever::tendril::TendrilSink;
use markup5ever_rcdom::{NodeData, RcDom};
use rusqlite::{params, Connection};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};

pub(crate) type Files = BTreeMap<String, String>;
type Images = BTreeSet<(String, String)>;
const MAX_CODE: usize = 2 * 1024 * 1024;

pub(crate) fn code_path(key: &str) -> Option<(&str, &str)> {
    let (dir, name) = key.split_once('/')?;
    if dir != "assets"
        || name.starts_with('.')
        || name.trim() != name
        || name.contains(['/', '\\', ':', '?', '#', '%', '*', '"', '<', '>', '|'])
        || name.chars().any(char::is_control)
        || !(name.ends_with(".js") || name.ends_with(".css"))
    {
        return None;
    }
    Some((dir, name))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Response {
    html: String,
    files: Files,
}

// Both built-in agents have a single authorized output. Expand their optional
// text bundle in memory, without granting new filesystem permissions.
pub(crate) fn agent_response(text: String) -> Result<(String, Files)> {
    if !text.trim_start().starts_with('{') {
        return Ok((text, Files::new()));
    }
    let reply: Response =
        serde_json::from_str(&text).map_err(|e| format!("Invalid HTML project: {e}"))?;
    Ok((reply.html, reply.files))
}

pub(crate) fn previous_files(db: &Connection, id: &str, version: i64) -> Result<Files> {
    let mut stmt = db
        .prepare(
            "SELECT name,bytes FROM nuts_draft_images WHERE issue_id=?1 AND version=?2
         AND (name GLOB '*.css' OR name GLOB '*.js')",
        )
        .map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(params![id, version])
        .map_err(|e| e.to_string())?;
    let mut files = Files::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let name: String = row.get(0).map_err(|e| e.to_string())?;
        let bytes: Vec<u8> = row.get(1).map_err(|e| e.to_string())?;
        files.insert(name, String::from_utf8(bytes).map_err(|e| e.to_string())?);
    }
    Ok(files)
}

fn image(url: &str, external_sheet: bool, images: &mut Images) -> Result<()> {
    if url.starts_with("data:image/") || url.starts_with('#') {
        return Ok(());
    }
    let local = if external_sheet {
        format!("assets/{}", url.strip_prefix("./").unwrap_or(url))
    } else {
        url.to_owned()
    };
    let (dir, name) = draft_assets::asset_path(&local)
        .filter(|(dir, name)| *dir == "assets" && !name.contains(['%', '#', '?']))
        .ok_or_else(|| format!("Invalid offline image reference: {url}"))?;
    images.insert((dir.into(), name.into()));
    Ok(())
}

fn css(text: &str, external: bool, images: &mut Images) -> Result<()> {
    fn scan<'i>(
        p: &mut Parser<'i, '_>,
        external: bool,
        images: &mut Images,
        depth: u8,
    ) -> std::result::Result<(), cssparser::ParseError<'i, String>> {
        if depth > 64 {
            return Err(p.new_custom_error("CSS nesting limit".to_string()));
        }
        while !p.is_exhausted() {
            let url = match p.next()?.clone() {
                Token::UnquotedUrl(value) => value,
                Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                    p.parse_nested_block(|args| Ok(args.expect_string_cloned()?))?
                }
                Token::AtKeyword(name) if name.eq_ignore_ascii_case("import") => {
                    return Err(p.new_custom_error("Use link instead of CSS @import".to_string()))
                }
                Token::Function(name) if name.to_ascii_lowercase().ends_with("image-set") => {
                    return Err(p.new_custom_error("Use CSS url() for local images".to_string()))
                }
                Token::BadUrl(_) | Token::BadString(_) => {
                    return Err(p.new_custom_error("Invalid CSS URL".to_string()))
                }
                Token::Function(_)
                | Token::CurlyBracketBlock
                | Token::SquareBracketBlock
                | Token::ParenthesisBlock => {
                    p.parse_nested_block(|inner| scan(inner, external, images, depth + 1))?;
                    continue;
                }
                _ => continue,
            };
            if url.starts_with("data:font/") {
                continue;
            }
            image(&url, external, images).map_err(|e| p.new_custom_error(e))?;
        }
        Ok(())
    }
    let mut input = ParserInput::new(text);
    scan(&mut Parser::new(&mut input), external, images, 0)
        .map_err(|e| format!("Offline stylesheet: {e}"))
}

fn references(text: &str) -> Result<(BTreeSet<String>, Images)> {
    let text = text.trim_start_matches('\u{feff}').trim();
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
    let mut code = BTreeSet::new();
    let mut images = Images::new();
    while let Some(node) = stack.pop() {
        stack.extend(node.children.borrow().iter().cloned());
        let NodeData::Element {
            name,
            attrs,
            template_contents,
            ..
        } = &node.data
        else {
            continue;
        };
        if let Some(template) = template_contents.borrow().as_ref() {
            stack.push(template.clone());
        }
        let tag = name.local.as_ref();
        let attrs = attrs.borrow();
        let attr = |key: &str| {
            attrs
                .iter()
                .find(|a| a.name.local.as_ref() == key)
                .map(|a| a.value.trim())
        };
        if matches!(tag, "base" | "iframe" | "object" | "embed")
            || attr("srcset").is_some()
            || attr("poster").is_some()
            || tag == "meta"
                && attr("http-equiv").is_some_and(|v| v.eq_ignore_ascii_case("refresh"))
        {
            return Err(format!(
                "Unsupported offline HTML element or dependency: {tag}"
            ));
        }
        if let Some(style) = attr("style") {
            css(style, false, &mut images)?;
        }
        if tag == "style" {
            for child in node.children.borrow().iter() {
                if let NodeData::Text { contents } = &child.data {
                    css(&contents.borrow(), false, &mut images)?;
                }
            }
        }
        if tag == "script"
            && (attr("src").is_some()
                && attr("type").is_some_and(|v| v.eq_ignore_ascii_case("module"))
                || attr("href").is_some())
        {
            return Err("Use classic scripts for offline file access".into());
        }
        if matches!(tag, "image" | "use" | "feImage") {
            if let Some(url) = attr("href") {
                image(url, false, &mut images)?;
            }
        }
        if tag == "img" {
            if let Some(url) = attr("src") {
                image(url, false, &mut images)?;
            }
            continue;
        }
        let (url, ext) = match (tag, attr("src")) {
            ("link", None) if attr("rel").is_some_and(|r| r.eq_ignore_ascii_case("stylesheet")) => {
                (attr("href").ok_or("Missing stylesheet href")?, ".css")
            }
            ("script", Some(url)) => (url, ".js"),
            ("link", _) | (_, Some(_)) => {
                return Err(format!("Unsupported offline resource on {tag}"))
            }
            _ => continue,
        };
        let key = url.strip_prefix("./").unwrap_or(url);
        if code_path(key).is_none() || !key.ends_with(ext) {
            return Err(format!("Expected assets/name{ext}: {url}"));
        }
        code.insert(key.to_owned());
    }
    Ok((code, images))
}

fn read_code(root: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    let path = root.join(name);
    for part in [root.join("assets"), path.clone()] {
        match fs::symlink_metadata(&part) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(format!("Symlink in project: {name}"))
            }
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
        }
    }
    if !path.is_file() || path.canonicalize().as_ref().ok() != Some(&path) {
        return Err(format!("Expected regular file: {name}"));
    }
    let mut data = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_CODE as u64 + 1).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    Ok(Some(data))
}

pub(crate) fn collect(
    db: &Connection,
    id: &str,
    path: &Path,
    body: &str,
    submission: Option<(&str, &Files)>,
) -> Result<Vec<draft_assets::Asset>> {
    let html = enabled(db, id)?;
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if html != matches!(ext.as_str(), "html" | "htm") {
        return Err("Draft file does not match the issue output format".into());
    }
    if !html {
        return draft_assets::collect(path, body);
    }
    let (code, mut images) = references(body)?;
    if submission.is_some_and(|(_, files)| files.keys().any(|key| !code.contains(key))) {
        return Err("Project contains an unreferenced or invalid file".into());
    }
    let draft = path.canonicalize().map_err(|e| e.to_string())?;
    let root = draft.parent().ok_or("Missing project root")?;
    let mut assets = Vec::new();
    let mut total = 0;
    let mut inherited = None;
    for name in code {
        let bytes = if let Some(text) = submission.and_then(|(_, files)| files.get(&name)) {
            text.as_bytes().to_vec()
        } else if let Some(data) = read_code(root, &name)? {
            data
        } else if let Some((token, _)) = submission {
            // Replays refer to their own immutable version. New claims follow
            // the exact same review base as image inheritance.
            if inherited.is_none() {
                let base: Option<i64> = db
                    .query_row(
                        "SELECT COALESCE(
                        (SELECT version FROM drafts WHERE issue_id=?1 AND token=?2),
                        (SELECT base_version FROM nuts_review_rounds WHERE issue_id=?1
                         AND next_version=(SELECT MAX(version)+1 FROM drafts WHERE issue_id=?1)),
                        (SELECT MAX(version) FROM drafts WHERE issue_id=?1))",
                        params![id, token],
                        |row| row.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                let version = base.ok_or_else(|| format!("Missing project file: {name}"))?;
                inherited = Some(previous_files(db, id, version)?);
            }
            inherited
                .as_mut()
                .and_then(|files| files.remove(&name))
                .ok_or_else(|| format!("Missing project file: {name}"))?
                .into_bytes()
        } else {
            return Err(format!("Missing project file: {name}"));
        };
        total += bytes.len();
        if total > MAX_CODE || bytes.contains(&0) {
            return Err("Use UTF-8 CSS and JS up to 2 MiB combined".into());
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| format!("Invalid UTF-8: {name}"))?;
        if name.ends_with(".css") {
            css(text, true, &mut images)?;
        }
        assets.push(draft_assets::Asset {
            name,
            bytes: Some(bytes),
        });
    }
    assets.extend(draft_assets::collect_names(path, images)?);
    let bytes: usize = assets
        .iter()
        .filter_map(|asset| asset.bytes.as_ref())
        .map(Vec::len)
        .sum();
    if bytes > draft_assets::MAX_TOTAL {
        return Err("HTML assets exceed 24 MiB".into());
    }
    let mut unique = BTreeSet::new();
    for asset in &assets {
        if !unique.insert(asset.name.to_lowercase()) {
            return Err(format!("Conflicting asset: {}", asset.name));
        }
    }
    Ok(assets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::nuts::{self, board, review, settings::OutputFormat};

    fn setup(dir: &Path) -> String {
        let card = board::add(dir, "default", "Project", "Source", "note", 0, 0).unwrap();
        let id = board::create_issue_on_board(
            dir,
            "default",
            "Lesson",
            &[card],
            None,
            "Offline experiment",
            &[],
            OutputFormat::Html,
        )
        .unwrap();
        board::open_issue(dir, &id).unwrap();
        id
    }

    #[test]
    fn offline_project_inherits_selected_base_and_exports_current_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let id = setup(dir);
        let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures/nuts/html-project/draft.html");
        let body = fs::read_to_string(&sample).unwrap();
        let initial = nuts::claim(dir, &id, None).unwrap();
        assert_eq!(
            nuts::submit_file(dir, &id, &initial.token, &sample).unwrap(),
            1
        );
        let revise = || {
            review::queue(
                dir,
                &id,
                1,
                &[review::Comment {
                    start: None,
                    end: None,
                    quote: None,
                    color: None,
                    text: "Revise the vote".into(),
                    target: Some(
                        serde_json::json!({"kind":"point","selector":"#vote","x":10,"y":40}),
                    ),
                }],
            )
            .unwrap();
            nuts::claim(dir, &id, None).unwrap()
        };
        let second = revise();
        assert_eq!(second.previous_files.len(), 2);
        let js = &second.previous_files["assets/vote.js"];
        let output = dir.join("draft.html");
        let response = serde_json::json!({"html":body,"files":{"assets/vote.js":js.replace("render(3);","render(5);")}});
        fs::write(&output, response.to_string()).unwrap();
        let submit = || nuts::submit_file_from_agent(dir, &id, &second.token, &output, "codex");
        assert_eq!(submit().unwrap(), 2);
        assert_eq!(submit().unwrap(), 2);
        fs::write(
            &output,
            response.to_string().replace("render(5);", "render(1);"),
        )
        .unwrap();
        assert!(submit().is_err());
        let third = revise();
        assert_eq!(third.previous_files, second.previous_files);
        fs::write(&output, &body).unwrap();
        assert_eq!(
            nuts::submit_file(dir, &id, &third.token, &output).unwrap(),
            3
        );
        // Check V1 through portable export. Its runtime ID is also used by
        // the concurrent single-page test in a different temporary database.
        let first = nuts::export::export(dir, &id, 1, false, dir).unwrap();
        assert_eq!(
            fs::read_to_string(first.join("assets/vote.js")).unwrap(),
            *js
        );
        for draft in nuts::drafts(dir, &id)
            .unwrap()
            .into_iter()
            .filter(|d| d.version > 1)
        {
            let key = draft.runtime_id.unwrap();
            let page = super::super::preview(dir, key).unwrap();
            let assets = page.parent().unwrap().join("assets");
            assert_eq!(
                fs::read_to_string(assets.join("vote.js"))
                    .unwrap()
                    .contains("render(5);"),
                draft.version == 2
            );
            assert!(assets.join("mark.png").is_file());
            assert_eq!(
                fs::read_to_string(assets.join("lesson.css")).unwrap(),
                third.previous_files["assets/lesson.css"]
            );
            super::super::close(key);
        }
        let saved = nuts::save_result(dir, &id, 3, None, |p| Ok(p.to_owned())).unwrap();
        let assets = saved.parent().unwrap().join("assets");
        fs::write(assets.join("vote.js"), "/* local edit */").unwrap();
        fs::write(assets.join("private.js"), "unreferenced").unwrap();
        let folder = nuts::export::export(dir, &id, 3, true, dir).unwrap();
        assert_eq!(
            fs::read_to_string(folder.join("assets/vote.js")).unwrap(),
            "/* local edit */"
        );
        assert!(!folder.join("assets/private.js").exists());
        fs::remove_file(assets.join("mark.png")).unwrap();
        assert!(nuts::export::export(dir, &id, 3, true, dir).is_err());
        let original = nuts::export::export(dir, &id, 3, false, dir).unwrap();
        assert_eq!(
            fs::read_to_string(original.join("assets/vote.js")).unwrap(),
            *js
        );
        assert!(original.join("assets/mark.png").is_file());
    }

    #[test]
    fn declared_dependencies_stay_local_and_do_not_expand_markdown_permissions() {
        for input in [
            "<script src='https://example.org/remote.js'></script>",
            "<script src='assets/../secret.js'></script>",
            "<script src='assets/%2e%2e%2fsecret.js'></script>",
            "<script type=module src='assets/app.js'></script>",
            "<link rel=stylesheet href='assets/wrong.js'>",
            "<link rel=preload href='assets/app.js'>",
            "<style>@import 'https://example.org/site.css';</style>",
            "<style>@media print{div{background:url(../outside.png)}}</style>",
            "<template><img src='file:///outside.jpg'></template>",
            "<svg><image href='https://example.org/logo.png'></image></svg>",
            "<div style='background:url(//example.org/remote.png)'></div>",
        ] {
            assert!(
                references(&format!("<html>{input}</html>")).is_err(),
                "{input}"
            );
        }
        assert!(draft_assets::asset_path("assets/code.js").is_none());
        let (_,images)=references(r#"<html><style>/* url(bad) */ @media print { span {background:url("assets/图标.png")} }</style><div style="background:url(assets/图标.png)"></div></html>"#).unwrap();
        assert_eq!(images.len(), 1);
    }

    #[test]
    fn bad_files_do_not_consume_claim_or_create_partial_versions() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let id = setup(dir);
        let first = nuts::claim(dir, &id, None).unwrap();
        let page = dir.join("draft.html");
        let assets = dir.join("assets");
        fs::create_dir(&assets).unwrap();
        let code = assets.join("app.js");
        let body = "<html><script src='assets/app.js'></script></html>";
        fs::write(&page, body).unwrap();
        let submit = || nuts::submit_file(dir, &id, &first.token, &page);
        assert!(submit().is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&page, &code).unwrap();
            assert!(submit().is_err());
            fs::remove_file(&code).unwrap();
        }
        for bad in [vec![0xff], vec![0u8], vec![b'x'; MAX_CODE + 1]] {
            fs::write(&code, bad).unwrap();
            assert!(submit().is_err());
        }
        let reply = serde_json::json!({"html":body,"files":{"assets/app.js":"ok","assets/other.js":"extra"}});
        fs::write(&page, reply.to_string()).unwrap();
        assert!(nuts::submit_file_from_agent(dir, &id, &first.token, &page, "workbuddy").is_err());
        assert!(nuts::drafts(dir, &id).unwrap().is_empty());
        let reply = serde_json::json!({"html":body,"files":{"assets/app.js":"console.log(1)"}});
        fs::write(&page, reply.to_string()).unwrap();
        assert_eq!(
            nuts::submit_file_from_agent(dir, &id, &first.token, &page, "workbuddy").unwrap(),
            1
        );
    }
}
