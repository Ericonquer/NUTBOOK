//! Prepare explicitly attached documents before handing a task to either connector.
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

use roxmltree::{Document, Node};
use serde::Serialize;

use super::super::{materials, open, Claim, Result};

const FILE_LIMIT: u64 = 8 * 1024 * 1024;
const XML_LIMIT: usize = 2 * 1024 * 1024;
const TEXT_LIMIT: usize = 96 * 1024;
const PART_LIMIT: usize = 64;

#[derive(Serialize)]
pub(super) struct Attachment {
    name: String,
    text: String,
}

pub(super) fn prepare(dir: &Path, claim: &Claim) -> Result<Vec<Attachment>> {
    let cards = {
        let db = open(dir)?;
        let mut query = db
            .prepare(
                "SELECT id, title, kind FROM board_cards WHERE issue_id = ?1
             AND kind IN ('pdf', 'doc', 'docx', 'ppt', 'pptx', 'xls', 'xlsx') ORDER BY rowid",
            )
            .map_err(|error| error.to_string())?;
        let rows = query
            .query_map([&claim.issue.id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?
    };
    let mut remaining = TEXT_LIMIT;
    let mut attachments = Vec::new();
    for (id, name, kind) in cards {
        let result = materials::system_path(dir, &claim.issue.board_id, &id, Some(&claim.issue.id))
            .map_err(|error| match error.as_str() {
                "Material is no longer available" | "Attachment file is missing" => "missing",
                _ => "unreadable",
            })
            .and_then(|path| extract(&path, &kind, remaining));
        let text = result.map_err(|reason| format!("NUTS_ATTACHMENT:{reason}:{name}"))?;
        remaining -= text.len();
        attachments.push(Attachment { name, text });
    }
    Ok(attachments)
}

type Extract<T> = std::result::Result<T, &'static str>;

fn extract(path: &Path, kind: &str, limit: usize) -> Extract<String> {
    if !matches!(kind, "pdf" | "docx" | "pptx" | "xlsx") {
        return Err("format");
    }
    if path.metadata().map_err(|_| "missing")?.len() > FILE_LIMIT {
        return Err("limit");
    }
    let mut result = String::new();
    match kind {
        "pdf" => pdf_text(path, &mut result, limit)?,
        "docx" => {
            let body = xml_part(path, "word/document.xml")?;
            let doc = parse(&body)?;
            paragraphs(&doc, "p", "t", &mut result, limit)?;
        }
        "pptx" => {
            let parts = ordered_parts(path, "ppt", "presentation", "sldId", "slides/")?;
            for (index, (_, part)) in parts.iter().enumerate() {
                let xml = xml_part(path, part)?;
                let slide = parse(&xml)?;
                append(&mut result, &format!("Slide {}\n", index + 1), limit)?;
                paragraphs(&slide, "p", "t", &mut result, limit)?;
            }
            // Slide labels alone are not extracted content.
            if result
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count()
                == parts.len()
            {
                return Err("empty");
            }
        }
        "xlsx" => {
            let parts = ordered_parts(path, "xl", "workbook", "sheet", "worksheets/")?;
            let shared = package_entries(path)?.contains(&"xl/sharedStrings.xml".to_owned());
            let strings = if shared {
                xml_part(path, "xl/sharedStrings.xml")?
            } else {
                "<sst/>".into()
            };
            let doc = parse(&strings)?;
            let strings: Vec<_> = doc
                .root_element()
                .children()
                .filter(|node| node.has_tag_name("si"))
                .map(|node| text_runs(node, "t"))
                .collect();
            let mut has_values = false;
            for (name, part) in parts {
                let xml = xml_part(path, &part)?;
                let sheet = parse(&xml)?;
                append(&mut result, &format!("Sheet {name}\n"), limit)?;
                for cell in sheet.descendants().filter(|node| node.has_tag_name("c")) {
                    let value = cell
                        .children()
                        .find(|node| node.has_tag_name("v"))
                        .and_then(|node| node.text());
                    let text = match (cell.attribute("t"), value) {
                        (Some("s"), Some(value)) => strings
                            .get(value.parse::<usize>().map_err(|_| "unreadable")?)
                            .ok_or("unreadable")?
                            .clone(),
                        (Some("inlineStr"), _) => text_runs(cell, "t"),
                        (_, Some(value)) => value.to_owned(),
                        _ => continue,
                    };
                    if !text.trim().is_empty() {
                        has_values = true;
                        append(
                            &mut result,
                            &format!("{}\t{text}\n", cell.attribute("r").unwrap_or("")),
                            limit,
                        )?;
                    }
                }
            }
            if !has_values {
                return Err("empty");
            }
        }
        _ => unreachable!(),
    }
    if result.trim().is_empty() {
        Err("empty")
    } else {
        Ok(result)
    }
}

#[cfg(target_os = "macos")]
fn pdf_text(path: &Path, result: &mut String, limit: usize) -> Extract<()> {
    use objc2::{
        rc::{autoreleasepool, Allocated, Retained},
        runtime::{AnyObject, Bool},
    };
    use objc2_foundation::{NSString, NSURL};

    autoreleasepool(|_| {
        let url = NSURL::from_file_path(path).ok_or("unreadable")?;
        let allocated: Allocated<AnyObject> =
            unsafe { objc2::msg_send![objc2::class!(PDFDocument), alloc] };
        let document: Retained<AnyObject> = unsafe {
            let initialized: Option<Retained<AnyObject>> =
                objc2::msg_send![allocated, initWithURL: &*url];
            initialized.ok_or("unreadable")?
        };
        let encrypted: Bool = unsafe { objc2::msg_send![&*document, isEncrypted] };
        if encrypted.as_bool() {
            return Err("unreadable");
        }
        let pages: usize = unsafe { objc2::msg_send![&*document, pageCount] };
        if pages > PART_LIMIT {
            return Err("limit");
        }
        for index in 0..pages {
            autoreleasepool(|_| -> Extract<()> {
                let page: Option<Retained<AnyObject>> =
                    unsafe { objc2::msg_send![&*document, pageAtIndex: index] };
                let page = page.ok_or("unreadable")?;
                let text: Option<Retained<NSString>> = unsafe { objc2::msg_send![&*page, string] };
                if let Some(text) = text {
                    append(result, &text.to_string(), limit)?;
                    append(result, "\n", limit)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    })
}

#[cfg(not(target_os = "macos"))]
fn pdf_text(_: &Path, _: &mut String, _: usize) -> Extract<()> {
    Err("format")
}

fn append(result: &mut String, value: &str, limit: usize) -> Extract<()> {
    if result.len() + value.len() > limit {
        return Err("limit");
    }
    result.push_str(value);
    Ok(())
}

fn parse(xml: &str) -> Extract<Document<'_>> {
    Document::parse(xml).map_err(|_| "unreadable")
}

fn text_runs(node: Node<'_, '_>, tag: &str) -> String {
    node.descendants()
        .filter(|child| child.has_tag_name(tag))
        .filter_map(|child| child.text())
        .collect()
}

fn paragraphs(
    doc: &Document<'_>,
    paragraph: &str,
    text_tag: &str,
    result: &mut String,
    limit: usize,
) -> Extract<()> {
    for node in doc
        .descendants()
        .filter(|node| node.has_tag_name(paragraph))
    {
        let text = text_runs(node, text_tag);
        if !text.trim().is_empty() {
            append(result, &text, limit)?;
            append(result, "\n", limit)?;
        }
    }
    Ok(())
}

fn ordered_parts(
    path: &Path,
    base: &str,
    index: &str,
    element: &str,
    prefix: &str,
) -> Extract<Vec<(String, String)>> {
    let index_xml = xml_part(path, &format!("{base}/{index}.xml"))?;
    let rels_xml = xml_part(path, &format!("{base}/_rels/{index}.xml.rels"))?;
    let doc = parse(&index_xml)?;
    let rels = parse(&rels_xml)?;
    let mut parts = Vec::new();
    for item in doc.descendants().filter(|node| node.has_tag_name(element)) {
        if parts.len() == PART_LIMIT {
            return Err("limit");
        }
        let id = item
            .attributes()
            .find(|a| a.name() == "id" && a.namespace().is_some())
            .ok_or("unreadable")?
            .value();
        let relation = rels
            .root_element()
            .children()
            .find(|node| node.attribute("Id") == Some(id))
            .ok_or("unreadable")?;
        if relation.attribute("TargetMode") == Some("External") {
            return Err("unreadable");
        }
        let target = relation.attribute("Target").ok_or("unreadable")?;
        let absolute_base = format!("/{base}/");
        let target = target.strip_prefix(&absolute_base).unwrap_or(target);
        let filename = target.strip_prefix(prefix).ok_or("unreadable")?;
        if !filename.ends_with(".xml")
            || !filename
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        {
            return Err("unreadable");
        }
        parts.push((
            item.attribute("name").unwrap_or("").to_owned(),
            format!("{base}/{target}"),
        ));
    }
    Ok(parts)
}

fn package_entries(path: &Path) -> Extract<Vec<String>> {
    Ok(tar_output(path, None, XML_LIMIT)?
        .lines()
        .map(str::to_owned)
        .collect())
}

fn xml_part(path: &Path, name: &str) -> Extract<String> {
    tar_output(path, Some(name), XML_LIMIT)
}

// Both execution connectors run on macOS. Read package members to stdout with
// the built-in bsdtar. No archive files are expanded onto the filesystem.
fn tar_output(path: &Path, member: Option<&str>, limit: usize) -> Extract<String> {
    let mut command = Command::new("/usr/bin/tar");
    command
        .arg(if member.is_some() { "-xOf" } else { "-tf" })
        .arg(path);
    if let Some(member) = member {
        command.args(["--", member]);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "unreadable")?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .expect("piped stdout")
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() > limit {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|_| "unreadable")?;
    if bytes.len() > limit {
        return Err("limit");
    }
    read.map_err(|_| "unreadable")?;
    if !status.success() {
        return Err("unreadable");
    }
    String::from_utf8(bytes).map_err(|_| "unreadable")
}
