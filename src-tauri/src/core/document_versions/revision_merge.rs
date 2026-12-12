//! Merge a submitted revision against the document from which it was dispatched.

use super::{digest, CommitResult, HistoryError, HistoryStore, Result};
use std::{collections::BTreeMap, fs, path::Path};

// Bound the diff matrix before allocating it. A round that exceeds this budget
// can still be applied when no concurrent edit was made.
const MAX_DIFF_CELLS: usize = 4_000_000;

#[derive(PartialEq, Eq)]
struct Edit<'a> {
    start: usize,
    end: usize,
    replacement: Vec<&'a str>,
}

fn edits<'a>(base: &[&str], changed: &[&'a str]) -> Result<Vec<Edit<'a>>> {
    let prefix = base.iter().zip(changed).take_while(|(a, b)| a == b).count();
    let base = &base[prefix..];
    let changed = &changed[prefix..];
    let suffix = base
        .iter()
        .rev()
        .zip(changed.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let base = &base[..base.len() - suffix];
    let changed = &changed[..changed.len() - suffix];
    let columns = changed.len() + 1;
    let size = (base.len() + 1)
        .checked_mul(columns)
        .filter(|&size| size <= MAX_DIFF_CELLS)
        .ok_or(HistoryError::Conflict)?;
    let mut lengths = vec![0u32; size];
    for i in (0..base.len()).rev() {
        for j in (0..changed.len()).rev() {
            lengths[i * columns + j] = if base[i] == changed[j] {
                1 + lengths[(i + 1) * columns + j + 1]
            } else {
                lengths[(i + 1) * columns + j].max(lengths[i * columns + j + 1])
            };
        }
    }

    let mut edits = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < base.len() || j < changed.len() {
        if i < base.len() && j < changed.len() && base[i] == changed[j] {
            i += 1;
            j += 1;
            continue;
        }
        let (start, replacement_start) = (i, j);
        while i < base.len() || j < changed.len() {
            if i < base.len() && j < changed.len() && base[i] == changed[j] {
                break;
            }
            if i < base.len()
                && (j == changed.len()
                    || lengths[(i + 1) * columns + j] >= lengths[i * columns + j + 1])
            {
                i += 1;
            } else {
                j += 1;
            }
        }
        edits.push(Edit {
            start: prefix + start,
            end: prefix + i,
            replacement: changed[replacement_start..j].to_vec(),
        });
    }
    Ok(edits)
}

pub(crate) fn merge(base: &str, current: &str, submitted: &str) -> Result<String> {
    if current == base || current == submitted {
        return Ok(submitted.to_owned());
    }
    if submitted == base {
        return Ok(current.to_owned());
    }

    let base: Vec<_> = base.split_inclusive('\n').collect();
    let current: Vec<_> = current.split_inclusive('\n').collect();
    let submitted: Vec<_> = submitted.split_inclusive('\n').collect();
    let mut edits = edits(&base, &current)?
        .into_iter()
        .chain(self::edits(&base, &submitted)?)
        .collect::<Vec<_>>();
    edits.sort_by_key(|edit| (edit.start, edit.end));
    edits.dedup();

    let mut merged = String::new();
    let mut cursor = 0;
    let mut insertion_at = None;
    for edit in edits {
        if edit.start < cursor || insertion_at == Some(edit.start) {
            return Err(HistoryError::Conflict);
        }
        for line in &base[cursor..edit.start] {
            merged.push_str(line);
        }
        for line in edit.replacement {
            merged.push_str(line);
        }
        cursor = edit.end;
        insertion_at = (edit.start == edit.end).then_some(edit.start);
    }
    for line in &base[cursor..] {
        merged.push_str(line);
    }
    Ok(merged)
}

impl HistoryStore {
    pub(crate) fn apply_markdown_revision_with_draft(
        &self,
        path: &Path,
        root: &Path,
        base: &str,
        candidate: &str,
        draft: &str,
        expected: &str,
    ) -> Result<CommitResult> {
        let merged = merge(base, draft, candidate)?;
        self.save_markdown_with_kind(path, root, expected, merged.as_bytes(), None, "revision")
    }

    /// Apply a candidate to an already authorized source path. The caller owns
    /// the dispatch snapshot, the candidate, and any live editor coordination.
    /// Save rechecks the same disk digest under its cross-process path lock.
    pub fn apply_document_revision(
        &self,
        path: &Path,
        root: &Path,
        base: &str,
        candidate: &str,
    ) -> Result<CommitResult> {
        let path = path.canonicalize()?;
        let root = root.canonicalize()?;
        if !path.starts_with(&root) {
            return Err(HistoryError::Invalid(
                "document revision is outside its authorized root".into(),
            ));
        }
        let current = fs::read_to_string(&path)?;
        let expected = digest(current.as_bytes());
        let merged = merge(base, &current, candidate)?;
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match extension.as_str() {
            "md" | "markdown" => {
                self.save_markdown_with_kind(&path, &root, &expected, merged.as_bytes(), None, "revision")
            }
            "html" | "htm" => self.save_html(&path, &root, &expected, merged.as_bytes(), None),
            _ => Err(HistoryError::Invalid(
                "unsupported document revision file type".into(),
            )),
        }
    }
}

impl HistoryStore {
    pub fn apply_html_revision_resources(
        &self,
        path: &Path,
        root: &Path,
        base: &str,
        candidate: &str,
        authorized: &serde_json::Value,
        replacements: &BTreeMap<String, String>,
    ) -> Result<CommitResult> {
        let current = fs::read_to_string(path)?;
        let expected = digest(current.as_bytes());
        let merged = merge(base, &current, candidate)?;
        let mut captured =
            super::capture_html(path, root, merged.as_bytes(), self.settings()?.limit_bytes)?;
        for (name, content) in replacements {
            let expected_content = authorized
                .get(name)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| HistoryError::Invalid("resource outside revision scope".into()))?;
            let Some(super::Dependency::Captured { object, bytes }) =
                captured.document.snapshot.dependencies.get_mut(name)
            else {
                return Err(HistoryError::Invalid(
                    "revised resource is not referenced".into(),
                ));
            };
            if *object != digest(expected_content.as_bytes()) {
                return Err(HistoryError::Conflict);
            }
            *object = digest(content.as_bytes());
            *bytes = content.len() as u64;
            captured
                .document
                .objects
                .insert(object.clone(), content.as_bytes().to_vec());
        }
        let parent = path
            .parent()
            .ok_or_else(|| HistoryError::Invalid("missing document parent".into()))?;
        let staging = tempfile::Builder::new()
            .prefix("nutbook-revision-")
            .tempdir_in(parent)?;
        let name = staging
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| HistoryError::Invalid("invalid revision resource directory".into()))?;
        let plan = super::html_restore::plan(
            &captured.document.snapshot,
            &captured.document.objects,
            name,
            true,
        )?;
        for (name, bytes) in plan.files {
            let target = staging.path().join(name);
            fs::create_dir_all(target.parent().expect("validated resource path"))?;
            let mut file = fs::File::create(target)?;
            std::io::Write::write_all(&mut file, &bytes)?;
            file.sync_all()?;
        }
        captured.recheck()?;
        let staged = staging.keep();
        let result = self.save_html(path, root, &expected, &plan.body, None);
        // An indeterminate commit can already reference the isolated files.
        // Keep them available to the existing recovery journal.
        if matches!(result, Err(HistoryError::Conflict)) {
            let _ = fs::remove_dir_all(staged);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_disjoint_changes_with_original_line_endings() {
        let result = merge(
            "第一行\r\n中间\r\n最后",
            "第一行\r\n中间\r\n手改",
            "改写\r\n中间\r\n最后",
        );
        assert_eq!(result.unwrap(), "改写\r\n中间\r\n手改");
    }

    #[test]
    fn preserves_identical_edits_and_refuses_overlapping_edits() {
        assert_eq!(
            merge("a\nkeep\nb\nc\n", "A\nkeep\nb\nC\n", "A\nkeep\nB\nc\n").unwrap(),
            "A\nkeep\nB\nC\n",
        );
        assert!(matches!(
            merge("a\nb\nc\n", "A\nb\nC\n", "A\nB\nc\n"),
            Err(HistoryError::Conflict)
        ));
        assert!(matches!(
            merge("a\nb\n", "a\nB\n", "a\nX\n"),
            Err(HistoryError::Conflict)
        ));
        assert!(matches!(
            merge("a\n", "b\na\n", "c\na\n"),
            Err(HistoryError::Conflict)
        ));
    }

    #[test]
    fn first_revision_preserves_the_disk_original_and_stores_the_merged_draft() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("classroom-observation.md");
        let base = include_str!("../../../../tests/fixtures/nuts/classroom-observation.md");
        let current = base.replace("短教研札记", "一页教研札记");
        let candidate = base.replace("在一次 40 分钟的研讨课中", "研讨课持续了 40 分钟。\n\n课上");
        fs::write(&path, base).unwrap();
        let history = HistoryStore::open(&dir.path().join("data")).unwrap();
        let result = history
            .apply_markdown_revision_with_draft(
                &path, dir.path(), base, &candidate, &current, &digest(base.as_bytes()),
            )
            .unwrap();
        let merged = fs::read_to_string(&path).unwrap();
        assert!(merged.contains("一页教研札记"));
        assert!(merged.contains("研讨课持续了 40 分钟。"));
        let head = history.document(&result.document_id).unwrap();
        assert_eq!(head.versions.len(), 2);
        assert_eq!(head.versions[0].kind, "initial");
        assert_eq!(history.object(&head.versions[0].snapshot.body).unwrap(), base.as_bytes());
        assert_eq!(head.versions[1].kind, "revision");
        assert_eq!(head.versions[1].snapshot.body, digest(merged.as_bytes()));

        let next = merged.replace("一页教研札记", "半页教研札记");
        history.apply_document_revision(&path, dir.path(), &merged, &next).unwrap();
        assert_eq!(history.document(&result.document_id).unwrap().versions.len(), 3);

        history.delete_versions(&result.document_id, None).unwrap();
        assert!(history.document(&result.document_id).unwrap().versions.is_empty());
        let newest = next.replace("半页教研札记", "简短教研札记");
        history.apply_document_revision(&path, dir.path(), &next, &newest).unwrap();
        let head = history.document(&result.document_id).unwrap();
        assert_eq!(head.versions.len(), 2);
        assert_eq!(head.versions[0].kind, "initial");
        assert_eq!(history.object(&head.versions[0].snapshot.body).unwrap(), next.as_bytes());
        assert_eq!(history.object(&head.versions[1].snapshot.body).unwrap(), newest.as_bytes());
    }

    #[test]
    fn markdown_restore_keeps_manual_saves_and_adds_only_the_restore_result() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("restore.md");
        let base = b"# Original";
        let manual = b"# Saved by the user";
        let external_edit = b"# Edited since the last save";
        fs::write(&path, base).unwrap();
        let history = HistoryStore::open(&dir.path().join("data")).unwrap();
        let saved = history.save_markdown(&path, dir.path(), &digest(base), manual, None).unwrap();
        let before = history.document(&saved.document_id).unwrap();
        fs::write(&path, external_edit).unwrap();
        let restored = history.restore_markdown(
            &saved.document_id, &before.versions[1].id, dir.path(), &digest(external_edit), false,
        ).unwrap();
        assert!(restored.changed);
        assert_eq!(fs::read(&path).unwrap(), manual);
        let after = history.document(&saved.document_id).unwrap();
        assert_eq!(after.versions.len(), before.versions.len() + 1);
        assert_eq!(after.versions[1].id, before.versions[1].id);
        assert_eq!(after.versions.last().unwrap().kind, "restore");
    }

    #[test]
    fn publishes_html_at_the_original_path_and_archives_its_resources() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = root.join("ordinary.html");
        let base = include_str!("../../../../tests/fixtures/document-save-versions/ordinary.html");
        let fixtures =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/document-save-versions");
        for folder in ["shared", "nested"] {
            fs::create_dir(root.join(folder)).unwrap();
            for entry in fs::read_dir(fixtures.join(folder)).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_file() {
                    fs::copy(entry.path(), root.join(folder).join(entry.file_name())).unwrap();
                }
            }
        }
        fs::write(&path, base).unwrap();
        let candidate = base.replace("HTML 版本验收 A", "HTML 版本验收 B");
        let history = HistoryStore::open(&root.join("data")).unwrap();
        history
            .apply_document_revision(&path, root, base, &candidate)
            .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), candidate);
        assert_eq!(
            history.object(&digest(base.as_bytes())).unwrap(),
            base.as_bytes()
        );
        let image = fs::read(root.join("shared/image.svg")).unwrap();
        assert_eq!(history.object(&digest(&image)).unwrap(), image);
    }

    #[test]
    fn revises_shared_svg_in_an_isolated_copy_and_restores_the_previous_graph() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = root.join("ordinary.html");
        let original_svg = "<svg xmlns='http://www.w3.org/2000/svg'><title>Old</title></svg>";
        let revised_svg = original_svg.replace("Old", "New");
        let body = "<!doctype html><h1>Original</h1><img src='shared/image.svg'>";
        fs::create_dir(root.join("shared")).unwrap();
        fs::write(root.join("shared/image.svg"), original_svg).unwrap();
        fs::write(
            root.join("shared-document.md"),
            "![shared](shared/image.svg)",
        )
        .unwrap();
        fs::write(&path, body).unwrap();
        let history = HistoryStore::open(&root.join("data")).unwrap();
        let result = history
            .apply_html_revision_resources(
                &path,
                root,
                body,
                &body.replace("Original", "Revised"),
                &serde_json::json!({"shared/image.svg": original_svg}),
                &BTreeMap::from([("shared/image.svg".to_owned(), revised_svg.clone())]),
            )
            .unwrap();
        let revised = fs::read_to_string(&path).unwrap();
        assert!(revised.contains("Revised"));
        assert!(revised.contains("./nutbook-revision-"));
        assert_eq!(
            fs::read_to_string(root.join("shared/image.svg")).unwrap(),
            original_svg
        );
        assert_eq!(
            fs::read_to_string(root.join("shared-document.md")).unwrap(),
            "![shared](shared/image.svg)"
        );
        let prior = history.document(&result.document_id).unwrap().versions[0]
            .id
            .clone();
        history
            .restore_html(
                &result.document_id,
                &prior,
                root,
                &digest(revised.as_bytes()),
                false,
            )
            .unwrap();
        let restored = fs::read_to_string(&path).unwrap();
        assert!(restored.contains("Original"));
        let restored_assets =
            super::super::capture_html(&path, root, restored.as_bytes(), 100_000).unwrap();
        assert!(restored_assets
            .document
            .objects
            .contains_key(&digest(original_svg.as_bytes())));
        assert!(!restored_assets
            .document
            .objects
            .contains_key(&digest(revised_svg.as_bytes())));
    }
}
