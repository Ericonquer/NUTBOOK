use crate::db::repositories::ItemRepository;
use crate::{
    core::{
        document_versions::{self, Dependency},
        nuts,
    },
    state::AppState,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use tauri::{Emitter, Manager};

fn target(state: &AppState, item_id: i64) -> Result<(PathBuf, PathBuf, bool), String> {
    let item = state
        .get_item_detail(item_id)
        .map_err(|error| error.to_string())?;
    let root = state
        .authorization_root_for_item(&item)
        .map_err(|error| error.to_string())?
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let path = fs::canonicalize(&item.summary.file_path).map_err(|error| error.to_string())?;
    let html = item.summary.file_type == "html";
    if !path.starts_with(&root) || (!html && item.summary.file_type != "markdown") {
        return Err("Document is outside its authorized library".into());
    }
    Ok((path, root, html))
}

fn trusted(webview: &tauri::Webview) -> Result<(), String> {
    if webview.label() == "main" {
        Ok(())
    } else {
        Err("Untrusted revision caller".into())
    }
}

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Annotation {
    pub target: Value,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarkdownDraft {
    content: String,
    expected_hash: String,
}

#[tauri::command]
pub async fn dispatch_document_revision(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    item_id: i64,
    provider: String,
    annotations: Vec<Annotation>,
    markdown_draft: Option<MarkdownDraft>,
) -> Result<String, String> {
    trusted(&webview)?;
    if !matches!(provider.as_str(), "codex" | "workbuddy")
        || annotations.is_empty()
        || annotations.len() > 80
        || annotations.iter().any(|note| {
            note.text.trim().is_empty()
                || note.text.len() > 8000
                || note.target.to_string().len() > 5000
        })
    {
        return Err("Invalid revision request".into());
    }
    crate::core::desktop_notifications::offer_for_task(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dir = &state.app_data_dir;
        let (path, root, html) = target(&state, item_id)?;
        if fs::metadata(&path)
            .map_err(|error| error.to_string())?
            .len()
            > 1_500_000
        {
            return Err("Document is too large for a revision round".into());
        }
        let disk = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let body = match markdown_draft {
            Some(draft) if !html && document_versions::digest(disk.as_bytes()) == draft.expected_hash
                && draft.content.len() <= 1_500_000 => draft.content,
            Some(_) => return Err("Markdown changed on disk or exceeds the revision size limit".into()),
            None => disk,
        };
        let resources = if html {
            text_resources(&path, &root, &body)?
        } else {
            BTreeMap::new()
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let id = nuts::revisions::start(
            dir,
            &path.to_string_lossy(),
            &name,
            &json!({
                "format": if html { "html" } else { "markdown" }, "body": body,
                "annotations": annotations, "resources": resources,
            }),
        )?;
        let result = if html {
            dispatch_html_revision(dir, &id, &provider, |event| {
                if let Some(stage) = event["stage"].as_str() {
                    let _ = app.emit_to("main", "document-revision-progress", json!({ "itemId": item_id, "stage": stage }));
                }
            })
        } else {
            nuts::agent::dispatch_to(dir, &id, &provider, |_| {})
        };
        if let Err(error) = result {
            let state = if nuts::agent::stopping() { "interrupted" } else { "failed" };
            nuts::revisions::finish(dir, &id, state)?;
            return Err(error);
        }
        nuts::revisions::finish(dir, &id, "ready")?;
        Ok(id)
    })
    .await
    .map_err(|error| error.to_string())?
}

// HTML revisions can include multiple resources. Bound an unresponsive
// provider while allowing the user to cancel sooner from the annotation pane.
fn dispatch_html_revision(
    dir: &Path,
    id: &str,
    provider: &str,
    progress: impl FnMut(Value),
) -> Result<i64, String> {
    let (completed, wait) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        let watchdog = scope.spawn(move || {
            matches!(
                wait.recv_timeout(std::time::Duration::from_secs(600)),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            ) && nuts::agent::cancel(id).is_ok()
        });
        let result = nuts::agent::dispatch_to(dir, id, provider, progress);
        let _ = completed.send(());
        if watchdog.join().unwrap_or(false) && result.is_err() {
            Err("HTML_REVISION_TIMED_OUT".into())
        } else {
            result
        }
    })
}

fn text_resources(
    path: &Path,
    root: &Path,
    body: &str,
) -> Result<BTreeMap<String, String>, String> {
    let captured = document_versions::capture_html(path, root, body.as_bytes(), 32_000_000)
        .map_err(|error| error.to_string())?;
    let mut remaining = 300_000usize;
    let mut result = BTreeMap::new();
    for (name, dependency) in captured.document.snapshot.dependencies {
        if !matches!(
            Path::new(&name).extension().and_then(|ext| ext.to_str()),
            Some("css" | "svg" | "js" | "mjs" | "json")
        ) {
            continue;
        }
        let Dependency::Captured { object, .. } = dependency else {
            continue;
        };
        let Some(bytes) = captured
            .document
            .objects
            .get(&object)
            .filter(|bytes| bytes.len() <= remaining)
        else {
            continue;
        };
        if let Ok(text) = std::str::from_utf8(bytes) {
            remaining -= bytes.len();
            result.insert(name, text.to_owned());
        }
    }
    Ok(result)
}

#[tauri::command]
pub async fn apply_document_revision(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    item_id: i64,
    revision_id: String,
    markdown_draft: Option<MarkdownDraft>,
) -> Result<Value, String> {
    trusted(&webview)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dir = &state.app_data_dir;
        let (path, root, html) = target(&state, item_id)?;
        let (input, candidate) = nuts::revisions::read(dir, &path.to_string_lossy(), &revision_id)?;
        let base = input["body"]
            .as_str()
            .ok_or("Revision baseline is unavailable")?;
        let store = state
            .document_history()
            .map_err(|error| error.to_string())?;
        let write = || {
            if let Some(draft) = &markdown_draft {
                if html || !candidate.resources.is_empty() || draft.content.len() > 1_500_000 {
                    return Err(document_versions::HistoryError::Conflict);
                }
                store.apply_markdown_revision_with_draft(
                    &path, &root, base, &candidate.body, &draft.content, &draft.expected_hash,
                )
            } else if candidate.resources.is_empty() {
                store.apply_document_revision(&path, &root, base, &candidate.body)
            } else if html {
                store.apply_html_revision_resources(
                    &path,
                    &root,
                    base,
                    &candidate.body,
                    &input["resources"],
                    &candidate.resources,
                )
            } else {
                Err(document_versions::HistoryError::Invalid(
                    "Markdown resource write is outside this revision".into(),
                ))
            }
        };
        let result = if html {
            let lock = state
                .html_edit_path_lock(&path)
                .map_err(|error| error.to_string())?;
            let _guard = lock.lock().map_err(|error| error.to_string())?;
            state
                .with_no_html_edit_session(|| Ok(write()))
                .map_err(|error| error.to_string())?
        } else {
            write()
        }
        .map_err(|error| error.to_string())?;
        nuts::revisions::finish(dir, &revision_id, "applied")?;
        let body = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let hash = document_versions::digest(body.as_bytes());
        let modified = fs::metadata(&path)
            .ok()
            .and_then(|meta| crate::core::document::file_modified_at_string(&meta).ok())
            .unwrap_or_default();
        let _ = state.synchronize_history_index(&result.document_id);
        if html {
            let _ = state.database.sync_item_revision_after_durable_save(
                item_id,
                &path.to_string_lossy(),
                &hash,
                Some(&modified),
                body.len() as i64,
            );
            let _ = crate::core::html_runtime::eval_html_runtime_script(
                &app,
                item_id,
                "location.reload()",
            );
        } else {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let _ = state.update_markdown_item_content(
                item_id,
                &crate::core::document::markdown_summary(&body),
                &modified,
                &hash,
                &body,
                &body,
                &crate::core::document::render_markdown_as_html_for_file(&body, &name),
            );
        }
        crate::core::desktop_notifications::record_document_revision(
            &app,
            &revision_id,
            item_id,
            html,
            None,
        );
        Ok(json!({"body":body,"hash":hash}))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn document_revision_candidate(
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    item_id: i64,
    revision_id: String,
) -> Result<String, String> {
    trusted(&webview)?;
    let (path, _, _) = target(&state, item_id)?;
    nuts::revisions::read(&state.app_data_dir, &path.to_string_lossy(), &revision_id)
        .map(|(_, candidate)| candidate.body)
}

#[tauri::command]
pub fn document_revision_point(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    item_id: i64,
    nonce: String,
    point: Value,
) -> Result<(), String> {
    if webview.label() != crate::core::html_runtime::html_runtime_host_label(item_id)
        || nonce.len() != 36
        || point.to_string().len() > 4096
    {
        return Err("Invalid annotation point".into());
    }
    let state = app.state::<AppState>();
    let record = super::preview::content_session_record(&state, &webview)
        .map_err(|error| error.to_string())?
        .ok_or("Missing HTML runtime session")?;
    if record.key.item_id() != Some(item_id) {
        return Err("Invalid annotation source".into());
    }
    app.emit_to(
        "main",
        "document-revision-point",
        json!({"itemId":item_id,"nonce":nonce,"point":point}),
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn dismiss_document_revision(
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    item_id: i64,
    revision_id: String,
) -> Result<(), String> {
    trusted(&webview)?;
    let (path, _, _) = target(&state, item_id)?;
    nuts::revisions::dismiss(&state.app_data_dir, &path.to_string_lossy(), &revision_id)
}

#[tauri::command]
pub fn pending_document_revision(
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    item_id: i64,
) -> Result<nuts::revisions::PendingRevision, String> {
    trusted(&webview)?;
    let (path, _, _) = target(&state, item_id)?;
    nuts::revisions::panel_state(&state.app_data_dir, &path.to_string_lossy())
}

#[tauri::command]
pub fn cancel_html_document_revision(
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    item_id: i64,
) -> Result<(), String> {
    trusted(&webview)?;
    let (path, _, html) = target(&state, item_id)?;
    if !html { return Err("Only HTML revisions support this cancellation".into()); }
    nuts::revisions::cancel_running(&state.app_data_dir, &path.to_string_lossy())
}

#[tauri::command]
pub fn notify_document_revision_problem(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    item_id: i64,
    problem: String,
) -> Result<(), String> {
    trusted(&webview)?;
    let state = app.state::<AppState>();
    let (_, _, html) = target(&state, item_id)?;
    let detail: String = problem.chars().take(400).collect();
    crate::core::desktop_notifications::record_document_revision(
        &app,
        &uuid::Uuid::new_v4().to_string(),
        item_id,
        html,
        Some(&detail),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the installed Codex CLI and a signed-in account"]
    fn live_html_revision_returns_and_writes_back_shared_svg() {
        let sandbox = tempfile::tempdir().unwrap();
        let dir = sandbox.path();
        let root = dir.join("library");
        let folder = root.join("HTML");
        let path = folder.join("ordinary.html");
        let shared_key = "HTML/shared/icon.svg";
        let shared = root.join(shared_key);
        fs::create_dir_all(shared.parent().unwrap()).unwrap();
        let body = "<!doctype html><html><head><link rel='stylesheet' href='shared/style.css'></head><body><h1>Blue circle</h1><img src='shared/icon.svg'><div class='badge'></div></body></html>";
        let original = "<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'><circle cx='8' cy='8' r='5' fill='#0000ff'/></svg>";
        let sibling = "![Shared icon](shared/icon.svg)";
        fs::write(&path, body).unwrap();
        fs::write(&shared, original).unwrap();
        let sibling_path = folder.join("shared-document.md");
        fs::write(&sibling_path, sibling).unwrap();
        fs::write(folder.join("shared/style.css"), ".badge{background-image:url('icon.svg');width:16px;height:16px}").unwrap();

        let resources = text_resources(&path, &root, body).unwrap();
        assert_eq!(resources[shared_key], original);
        nuts::agent::connect_to(dir, "codex", |_| {}).unwrap();
        nuts::agent::save_model(dir, "codex", "gpt-6.2-sol").unwrap();
        let revision_id = nuts::revisions::start(
            dir, &path.to_string_lossy(), "Synthetic HTML revision",
            &json!({
                "format": "html",
                "body": body,
                "resources": resources,
                "annotations": [
                    { "target": {"kind":"point","quote":"Blue circle"}, "text":"Change the heading to Green circle." },
                    { "target": {"kind":"point","quote":"Shared icon"}, "text":"In the supplied SVG, set the circle fill to #008000. Keep its path in the HTML so the app can isolate the edited copy." }
                ]
            }),
        ).unwrap();
        let started = std::time::Instant::now();
        let version = dispatch_html_revision(dir, &revision_id, "codex", |event| {
            if let Some(stage) = event["stage"].as_str() {
                eprintln!("HTML revision stage: {stage}");
            }
        }).unwrap();
        assert_eq!(version, 1);
        nuts::revisions::finish(dir, &revision_id, "ready").unwrap();
        let (input, candidate) = nuts::revisions::read(dir, &path.to_string_lossy(), &revision_id).unwrap();
        assert!(candidate.body.contains("Green circle"));
        assert!(candidate.resources[shared_key].contains("#008000"));
        let history = document_versions::HistoryStore::open(&dir.join("history")).unwrap();
        let result = history.apply_html_revision_resources(
            &path, &root, input["body"].as_str().unwrap(), &candidate.body, &input["resources"], &candidate.resources,
        ).unwrap();
        nuts::revisions::finish(dir, &revision_id, "applied").unwrap();
        let revised = fs::read_to_string(&path).unwrap();
        assert!(revised.contains("Green circle"));
        assert!(revised.contains("./nutbook-revision-"));
        assert_eq!(fs::read_to_string(&shared).unwrap(), original);
        assert_eq!(fs::read_to_string(&sibling_path).unwrap(), sibling);

        let versions = history.document(&result.document_id).unwrap().versions;
        assert_eq!(versions.len(), 2);
        history.restore_html(
            &result.document_id, &versions[0].id, &root, &document_versions::digest(revised.as_bytes()), false,
        ).unwrap();
        let restored = fs::read_to_string(&path).unwrap();
        assert!(restored.contains("Blue circle"));
        let restored_resources = text_resources(&path, &root, &restored).unwrap();
        assert!(restored_resources.values().any(|resource| resource == original));
        assert!(!restored_resources.values().any(|resource| resource.contains("#008000")));
        eprintln!("Live HTML revision, isolated resource and restore verified in {:.1}s.", started.elapsed().as_secs_f64());
    }
}
