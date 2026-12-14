//! Import only images newly produced in this Codex session, or explicitly supplied inputs.
//! The CLI keeps generation outside its command sandbox; no model-supplied arbitrary path is read.
use super::super::draft_assets::{mime, ASSETS_DIR, MAX_IMAGE, MAX_TOTAL};
use super::*;
use pulldown_cmark::{Event, Parser, Tag};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Read;

pub(super) struct GeneratedImages {
    directory: PathBuf,
    before: HashSet<PathBuf>,
}
fn image_name(path: &Path) -> bool {
    path.extension().and_then(|v| v.to_str()).is_some_and(|v| {
        matches!(
            v.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "gif"
        )
    })
}
fn entries(directory: &Path) -> Result<HashSet<PathBuf>> {
    let canonical = match directory.canonicalize() {
        Ok(path) => path,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(HashSet::new()),
        Err(e) => return Err(e.to_string()),
    };
    if canonical != directory {
        return Err("Codex generated-image directory must not be a symlink".into());
    }
    let mut files = HashSet::new();
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if image_name(&path) {
            files.insert(path);
        }
        if files.len() > 2048 {
            return Err("Too many cached images in this Codex session".into());
        }
    }
    Ok(files)
}
impl GeneratedImages {
    pub(super) fn capture(home: &Path, session: &str, resumed: bool) -> Result<Self> {
        uuid::Uuid::parse_str(session).map_err(|_| "Invalid Codex image session")?;
        let directory = home
            .canonicalize()
            .map_err(|e| e.to_string())?
            .join("generated_images")
            .join(session);
        let before = if resumed {
            entries(&directory)?
        } else {
            HashSet::new()
        };
        Ok(Self { directory, before })
    }
    pub(super) fn created(&self) -> Result<Vec<PathBuf>> {
        let mut files: Vec<_> = entries(&self.directory)?
            .difference(&self.before)
            .cloned()
            .collect();
        files.sort();
        if files.len() > 8 {
            return Err("Too many generated images in one task".into());
        }
        for path in &files {
            let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
            if metadata.file_type().is_symlink()
                || !metadata.is_file()
                || path.canonicalize().map_err(|e| e.to_string())? != *path
            {
                return Err("Generated image is not a regular session file".into());
            }
        }
        Ok(files)
    }
}
pub(super) fn home() -> Result<PathBuf> {
    match std::env::var_os("CODEX_HOME") {
        Some(path) => Ok(PathBuf::from(path)),
        None => Ok(crate::core::cli::home_dir()
            .map_err(|e| e.message)?
            .join(".codex")),
    }
}
fn path_for_url(value: &str) -> Option<PathBuf> {
    if value.starts_with("file:") {
        return url::Url::parse(value).ok()?.to_file_path().ok();
    }
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return None;
    }
    Some(path)
}
fn bytes(path: &Path) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_IMAGE {
        return Err("Image is not a regular file or exceeds 10 MiB".into());
    }
    let mut data = Vec::new();
    std::io::Read::take(
        fs::File::open(path).map_err(|e| e.to_string())?,
        MAX_IMAGE + 1,
    )
    .read_to_end(&mut data)
    .map_err(|e| e.to_string())?;
    if data.len() > MAX_IMAGE as usize || mime(&data).is_none() {
        return Err("Unsupported generated image format or size".into());
    }
    Ok(data)
}
// Both built-in providers write a single final file. Materialize only the
// pictures designated as illustrations, with stable owned relative names.
pub(super) fn html_inputs(output: &Path, snapshot: &mut Value) -> Result<()> {
    let mut total = 0;
    for image in snapshot["images"].as_array_mut().into_iter().flatten() {
        if image["roles"].as_array().is_some_and(|roles| roles.iter().any(|r| r == "illustration")) {
            let source = image["path"].as_str().ok_or("Missing illustration path")?;
            image["html_src"] = Value::String(local_asset(output, Path::new(source), &mut total)?);
        }
    }
    Ok(())
}

fn local_asset(draft: &Path, source: &Path, total: &mut usize) -> Result<String> {
    let data = bytes(source)?;
    *total += data.len();
    if *total > MAX_TOTAL {
        return Err("Draft images exceed 24 MiB".into());
    }
    let extension = match mime(&data) {
        Some("image/png") => "png",
        Some("image/jpeg") => "jpg",
        Some("image/webp") => "webp",
        Some("image/gif") => "gif",
        _ => return Err("Unsupported image".into()),
    };
    let name = format!("codex-{:x}.{extension}", Sha256::digest(&data));
    let root = draft
        .parent()
        .ok_or("Draft directory unavailable")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let assets = root.join(ASSETS_DIR);
    fs::create_dir_all(&assets).map_err(|e| e.to_string())?;
    if assets.canonicalize().map_err(|e| e.to_string())? != assets {
        return Err("Draft assets directory must not be a symlink".into());
    }
    let target = assets.join(&name);
    if target.exists() {
        if bytes(&target)? != data {
            return Err("Draft image name conflict".into());
        }
    } else {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|e| e.to_string())?;
        file.write_all(&data).map_err(|e| e.to_string())?;
    }
    Ok(format!("{ASSETS_DIR}/{name}"))
}
/// Rewrite generated/input image links to owned relative assets; keep the surrounding document.
/// A genuine generated image is appended if the model forgot its Markdown image reference.
pub(super) fn prepare(draft: &Path, generated: &[PathBuf], inputs: &[PathBuf]) -> Result<usize> {
    let markdown = super::super::read_markdown(draft)?;
    let mut allowed: HashMap<PathBuf, PathBuf> = HashMap::new();
    for path in generated.iter().chain(inputs) {
        let actual = path.canonicalize().map_err(|e| e.to_string())?;
        allowed.insert(path.clone(), actual.clone());
        allowed.insert(actual.clone(), actual);
    }
    let mut imported: HashMap<PathBuf, String> = HashMap::new();
    let mut used = BTreeSet::new();
    let mut edits = Vec::new();
    let mut total = 0;
    for (event, range) in Parser::new(&markdown).into_offset_iter() {
        let (destination, image) = match event {
            Event::Start(Tag::Image { dest_url, .. }) => (dest_url, true),
            Event::Start(Tag::Link { dest_url, .. }) => (dest_url, false),
            _ => continue,
        };
        let Some(path) = path_for_url(&destination) else {
            continue;
        };
        let Some(source) = allowed.get(&path) else {
            if image {
                return Err(
                    "Draft image is not a generated image from this run or an explicit issue input"
                        .into(),
                );
            }
            continue;
        };
        let relative = if let Some(value) = imported.get(source) {
            value.clone()
        } else {
            let value = local_asset(draft, source, &mut total)?;
            imported.insert(source.clone(), value.clone());
            value
        };
        if image {
            used.insert(source.clone());
        }
        let span = &markdown[range.clone()];
        if let Some(offset) = span.rfind(destination.as_ref()) {
            edits.push((
                range.start + offset..range.start + offset + destination.len(),
                relative,
            ));
        } else {
            let replacement = if image {
                format!("![配图]({relative})")
            } else {
                format!("[图片]({relative})")
            };
            edits.push((range, replacement));
        }
    }
    let mut result = markdown;
    edits.sort_by_key(|(range, _)| range.start);
    if edits.windows(2).any(|pair| pair[0].0.end > pair[1].0.start) {
        return Err(
            "Overlapping image links are unsupported; use inline Markdown image links".into(),
        );
    }
    for (range, replacement) in edits.into_iter().rev() {
        result.replace_range(range, &replacement);
    }
    for path in generated {
        let actual = path.canonicalize().map_err(|e| e.to_string())?;
        if used.contains(&actual) {
            continue;
        }
        let relative = if let Some(value) = imported.get(&actual) {
            value.clone()
        } else {
            let value = local_asset(draft, &actual, &mut total)?;
            imported.insert(actual.clone(), value.clone());
            value
        };
        result.push_str(&format!("\n\n![配图]({relative})\n"));
        used.insert(actual);
    }
    // Validate the result using the existing collector before touching the draft text.
    super::super::draft_assets::collect(draft, &result)?;
    if result != super::super::read_markdown(draft)? {
        fs::write(draft, result).map_err(|e| e.to_string())?;
    }
    Ok(generated.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png(path: &Path) {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([30, 40, 50, 255]))
            .save(path)
            .unwrap();
    }
    #[test]
    fn html_inputs_only_stage_illustrations() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("sample.png");
        png(&path);
        let mut claim = json!({"images":[{"path":path,"roles":["illustration"]},{"path":path,"roles":["extract_info"]}]});
        html_inputs(&root.path().join("draft.html"), &mut claim).unwrap();
        let src = claim["images"][0]["html_src"].as_str().unwrap();
        assert!(src.starts_with("assets/") && root.path().join(src).is_file());
        assert!(claim["images"][1]["html_src"].is_null());
    }

    #[test]
    fn session_collection_excludes_old_files_and_rejects_symlinks() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().canonicalize().unwrap();
        let sid = uuid::Uuid::new_v4().to_string();
        let dir = home.join("generated_images").join(&sid);
        fs::create_dir_all(&dir).unwrap();
        png(&dir.join("old.png"));
        let scan = GeneratedImages::capture(&home, &sid, true).unwrap();
        png(&dir.join("new.png"));
        assert_eq!(scan.created().unwrap(), vec![dir.join("new.png")]);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.join("old.png"), dir.join("fake.png")).unwrap();
            assert!(scan.created().is_err());
        }
    }
    #[test]
    fn generated_images_are_owned_relative_and_survive_database_reopen() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let source = dir.join("generated.png");
        png(&source);
        let output = dir.join("draft.md");
        let body = "# 原稿\n\n必须完整保留的中文正文。\n\n";
        fs::write(
            &output,
            format!("{body}![便签示意]({})\n", source.display()),
        )
        .unwrap();
        assert_eq!(prepare(&output, &[source.clone()], &[]).unwrap(), 1);
        let md = fs::read_to_string(&output).unwrap();
        assert!(md.starts_with(body));
        assert!(md.contains("![便签示意](assets/codex-"));
        assert!(!md.contains(source.to_str().unwrap()));
        let data = dir.join("data");
        let id = super::super::super::create(&data, "Sample", "source.md", "虚构来源").unwrap();
        let claim = super::super::super::claim(&data, &id, None).unwrap();
        let version = super::super::super::submit_file(&data, &id, &claim.token, &output).unwrap();
        let asset = Parser::new(&md)
            .find_map(|event| match event {
                Event::Start(Tag::Image { dest_url, .. }) => Some(dest_url.into_string()),
                _ => None,
            })
            .unwrap();
        fs::remove_file(&source).unwrap();
        fs::remove_dir_all(dir.join(ASSETS_DIR)).unwrap();
        assert!(
            super::super::super::draft_assets::image_url(&data, &id, version, &asset)
                .unwrap()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        let result = super::super::super::save_result(&data, &id, version, None, |path| {
            Ok(path.to_path_buf())
        })
        .unwrap();
        assert!(result.parent().unwrap().join(&asset).is_file());
    }
    #[test]
    fn unlinked_generated_image_is_appended_and_arbitrary_paths_are_rejected() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("image.png");
        png(&source);
        let draft = root.path().join("draft.md");
        fs::write(&draft, "# 正文\n\n保持原文。").unwrap();
        prepare(&draft, &[source.clone()], &[]).unwrap();
        assert!(fs::read_to_string(&draft)
            .unwrap()
            .starts_with("# 正文\n\n保持原文。"));
        let untrusted = format!("![private]({})", source.display());
        fs::write(&draft, &untrusted).unwrap();
        assert!(prepare(&draft, &[], &[]).is_err());
        assert_eq!(fs::read_to_string(&draft).unwrap(), untrusted);
        prepare(&draft, &[], &[source]).unwrap();
        assert!(fs::read_to_string(&draft)
            .unwrap()
            .contains("assets/codex-"));
    }
    #[test]
    fn fake_png_is_not_imported() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("fake.png");
        fs::write(&source, "<svg>not a raster image</svg>").unwrap();
        let draft = root.path().join("draft.md");
        fs::write(&draft, "# Body").unwrap();
        assert!(prepare(&draft, &[source], &[]).is_err());
        assert_eq!(fs::read_to_string(&draft).unwrap(), "# Body");
    }
}
