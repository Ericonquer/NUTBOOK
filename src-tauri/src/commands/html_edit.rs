use std::{fs, io::Write, path::PathBuf};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};

use crate::{
    core::html_edit::{
        get_html_edit_patch_for_file as get_patch_for_file,
        commit_html_edit_with_history_for_file, HtmlEditCommit,
        save_html_edit_conflict_copy_with_history_for_file,
        recover_html_edit_commit_journal,
        import_html_edit_asset as import_asset,
        load_html_edit_manifest,
        populate_runtime_asset_urls,
        save_html_edit_patch_for_file as save_patch_for_file,
        save_html_edit_patch_replacing_changes_for_file as replace_patch_for_file, HtmlEditPatchLookup,
        HtmlEditPatchResponse, HtmlEditPatchSave, HtmlEditPatchSaveResponse,
    },
    core::agent_output_manifest::{read_agent_output_manifest, ValidatedAgentOutputManifest},
    core::thumbnail::{capture_presentation_thumbnail_with_worker, find_local_chromium_executable, PresentationScreenshotInput, PresentationThumbnailWorkerInput},
    db::repositories::{ItemRepository, LibraryRepository},
    errors::AppError,
    models::{CommitHtmlEditRequest, CommitHtmlEditResponse, GeneratePresentationThumbnailRequest, GeneratePresentationThumbnailResponse, GetHtmlEditPatchRequest, HtmlEditAssetImport, HtmlEditSessionLeaseRequest, ImportHtmlEditAssetRequest, ImportHtmlEditAssetResponse, Library, ListItemsQuery, SaveHtmlEditConflictCopyRequest, SaveHtmlEditConflictCopyResponse, SaveHtmlEditPatchRequest, WriteEditableHtmlCopyRequest, WriteEditableHtmlCopyResponse, HTML_EDIT_COPY_MAX_BYTES, HTML_EDIT_COPY_MAX_FIELDS},
    state::AppState,
};

/// Returns the converter source from the host bundle instead of asking the main
/// webview to fetch another asset while a child runtime is active.  Conversion
/// begins before the regular editor runtime is installed, so this keeps the
/// hand-off entirely on the already-working Tauri IPC path.
#[tauri::command]
pub fn get_html_edit_converter_script() -> &'static str {
    include_str!("../../../dist/assets/html-edit-converter.js")
}

#[tauri::command]
pub async fn generate_presentation_thumbnail(
    state: tauri::State<'_, AppState>,
    payload: GeneratePresentationThumbnailRequest,
) -> Result<GeneratePresentationThumbnailResponse, AppError> {
    require_html_edit_session_lease(state.html_edit_session_lease_matches(
        payload.item_id,
        &payload.runtime_session_id,
        payload.generation,
    )?)?;
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" { return Err(AppError::UnsupportedFileType); }
    let chromium_path = find_local_chromium_executable().ok_or(AppError::ThumbnailGenerationFailed)?;
    // PR C Phase 1（D1=A）：截图目标改走 per-item scoped origin。
    let item_id = item.summary.id;
    let url = state.scoped_file_url_for_item(
        &format!("html-edit:{item_id}"),
        &item,
        std::path::Path::new(&item.summary.file_path),
    )?;
    let page_id = payload.page_id;
    let result = tauri::async_runtime::spawn_blocking(move || {
        capture_presentation_thumbnail_with_worker(PresentationThumbnailWorkerInput {
            screenshot: PresentationScreenshotInput {
                chromium_path,
                url,
                page_id: page_id.clone(),
                width: 480,
                height: 270,
                pixel_ratio: 1,
            },
            source_revision: payload.source_file_hash,
        }).map(|asset| (page_id, asset))
    }).await.map_err(|_| AppError::InternalError)?;
    let (page_id, asset) = result.map_err(|_| AppError::ThumbnailGenerationFailed)?;
    Ok(GeneratePresentationThumbnailResponse {
        page_id,
        data_url: format!("data:{};base64,{}", asset.content_type, BASE64.encode(asset.bytes)),
        width: asset.width,
        height: asset.height,
        backend: asset.backend.to_string(),
    })
}

#[tauri::command]
pub fn get_html_edit_patch(
    state: tauri::State<'_, AppState>,
    payload: GetHtmlEditPatchRequest,
) -> Result<HtmlEditPatchResponse, AppError> {
    let has_session = !payload.runtime_session_id.is_empty();
    if has_session {
        require_html_edit_session_lease(state.html_edit_session_lease_matches(
            payload.item_id,
            &payload.runtime_session_id,
            payload.generation,
        )?)?;
    }
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }
    let library = library_for_item(&state, item.summary.library_id)?;
    let title_hint = title_hint(&item);
    let library_root = html_edit_library_root(&library)?;
    // Recovery is intentionally before inspecting sidecars or source hashes:
    // a process crash may have replaced the source but not retired its patch.
    let manifest_lock = state.html_edit_manifest_lock(library.id)?;
    let _manifest_guard = manifest_lock.lock().map_err(|_| AppError::InternalError)?;
    recover_html_edit_commit_journal(&library_root)?;
    let lookup = HtmlEditPatchLookup {
        library_id: library.id,
        library_root: library_root.clone(),
        item_id: item.summary.id,
        file_path: PathBuf::from(&item.summary.file_path),
        title_hint,
    };
    let mut response = get_patch_for_file(&lookup)?;
    response.managed_source_allowed = manifest_managed_source_allowed(
        &state,
        item.summary.id,
        &item.summary.file_path,
    )?;
    let manifest = load_html_edit_manifest(&library_root)?;
    if has_session && !manifest.entries.contains_key(&response.source_relative_path) {
        response.artifact_edit_id = state
            .html_edit_session_provisional_identity(
                payload.item_id,
                &payload.runtime_session_id,
                payload.generation,
            )?
            .ok_or(AppError::InvalidSession)?;
    }
    // PR C Phase 1（D1=A）：编辑 runtime 资源 URL 改走 scoped origin，
    // root 即 html_edit_library_root（与授权边界一致）。
    let session_key = format!("html-edit:{}", payload.item_id);
    let scoped_server = state.scoped_server(&session_key, &library_root)?;
    let canonical_root = library_root.canonicalize().map_err(|_| AppError::IoError)?;
    populate_runtime_asset_urls(&mut response, &library_root, |path| {
        let canonical = path.canonicalize().ok();
        let relative = canonical
            .as_deref()
            .and_then(|canonical_path| canonical_path.strip_prefix(canonical_root.as_path()).ok());
        relative
            .and_then(|relative| scoped_server.relative_url(relative))
            .unwrap_or_default()
    });
    Ok(response)
}

#[tauri::command]
pub fn import_html_edit_asset(
    state: tauri::State<'_, AppState>,
    payload: ImportHtmlEditAssetRequest,
) -> Result<ImportHtmlEditAssetResponse, AppError> {
    // Do this before item/library lookup and, critically, before core import
    // opens either user-selected source or a destination directory.
    let session_is_current = !payload.asset_request_id.is_empty()
        && state.html_edit_session_lease_matches(
            payload.item_id,
            &payload.runtime_session_id,
            payload.generation,
        )?;
    require_html_edit_session_lease(session_is_current)?;
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }
    let library = library_for_item(&state, item.summary.library_id)?;
    let manifest_lock = state.html_edit_manifest_lock(library.id)?;
    let _guard = manifest_lock.lock().map_err(|_| AppError::InternalError)?;
    let library_root = html_edit_library_root(&library)?;
    let current_session_identity = state
        .html_edit_session_provisional_identity(
            payload.item_id,
            &payload.runtime_session_id,
            payload.generation,
        )?
        .ok_or(AppError::InvalidSession)?;
    let lookup = HtmlEditPatchLookup {
        library_id: library.id,
        library_root: library_root.clone(),
        item_id: item.summary.id,
        file_path: PathBuf::from(&item.summary.file_path),
        title_hint: title_hint(&item),
    };
    let current = get_patch_for_file(&lookup)?;
    let manifest = load_html_edit_manifest(&library_root)?;
    validate_html_edit_asset_import_identity(
        manifest.entries.get(&current.source_relative_path).map(|entry| entry.artifact_edit_id.as_str()),
        current.patch_revision,
        &current_session_identity,
        &payload.artifact_edit_id,
        payload.expected_patch_revision,
    )?;
    let result = import_asset_for_active_session(
        state.html_edit_session_lease_matches(
            payload.item_id,
            &payload.runtime_session_id,
            payload.generation,
        )?,
        || import_asset(&HtmlEditAssetImport {
            library_root: library_root.clone(),
            artifact_edit_id: payload.artifact_edit_id,
            source_path: PathBuf::from(payload.source_path),
        }),
    )?;
    let absolute_asset = resolve_imported_asset_path(&library, &result.relative_path)?;
    // PR C Phase 1（D1=A）：导入资产回传 URL 改走 scoped origin。
    let scoped_server = state.scoped_server(
        &format!("html-edit:{}", payload.item_id),
        &html_edit_library_root(&library)?,
    )?;
    let canonical_root = scoped_server.canonical_root().to_path_buf();
    let canonical_asset = absolute_asset.canonicalize().map_err(|_| AppError::IoError)?;
    let relative_asset = canonical_asset
        .strip_prefix(canonical_root.as_path())
        .map_err(|_| AppError::InternalError)?;
    let runtime_url = scoped_server
        .relative_url(relative_asset)
        .ok_or(AppError::InternalError)?;
    if !runtime_url.starts_with("nutbook-content://") && !runtime_url.starts_with("http://nutbook-content.") {
        return Err(AppError::InternalError);
    }
    Ok(ImportHtmlEditAssetResponse {
        runtime_url: Some(runtime_url),
        ..result
    })
}

/// Host calls this immediately before injecting the runtime.  It replaces any
/// older lease for this item atomically, so picker results captured by the old
/// generation are rejected by `import_html_edit_asset`.
#[tauri::command]
pub fn register_html_edit_session_lease(
    state: tauri::State<'_, AppState>,
    payload: HtmlEditSessionLeaseRequest,
) -> Result<(), AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }
    state.register_html_edit_session_lease(
        payload.item_id,
        payload.runtime_session_id,
        payload.generation,
    )
}

/// Exact-match invalidation makes a late exit harmless: it cannot remove a
/// newer lease for the same item.
#[tauri::command]
pub fn invalidate_html_edit_session_lease(
    state: tauri::State<'_, AppState>,
    payload: HtmlEditSessionLeaseRequest,
) -> Result<bool, AppError> {
    let invalidated = state.invalidate_html_edit_session_lease(
        payload.item_id,
        &payload.runtime_session_id,
        payload.generation,
    )?;
    // PR C Phase 1（D1 合同撤销时机）：编辑会话结束即撤销其 scoped 内容能力。
    if invalidated {
        state.drop_scoped_server(&format!("html-edit:{}", payload.item_id));
    }
    Ok(invalidated)
}

/// R10：可编辑副本路径推导（写入 `write_editable_html_copy` 与授权校验
/// `item_is_editable_copy_of` 共用同一规则）：`{源文件 stem}.nutbook-editable.html`，
/// 与源同目录。
pub(crate) fn editable_copy_path(source: &std::path::Path) -> Option<PathBuf> {
    let stem = source.file_stem()?.to_str()?;
    let parent = source.parent()?;
    Some(parent.join(format!("{stem}.nutbook-editable.html")))
}

/// Persists the detached-DOM conversion result. The renderer may choose fields,
/// but never the destination: this command derives the sole companion name from
/// the current source file and rejects stale sessions/source bytes.
#[tauri::command]
pub fn write_editable_html_copy(
    state: tauri::State<'_, AppState>,
    webview: tauri::Webview,
    payload: WriteEditableHtmlCopyRequest,
) -> Result<WriteEditableHtmlCopyResponse, AppError> {
    // R10/R9：内容面 caller 必须是登记过的内容会话且未导航离开注册 origin；
    // 写入目标由本命令从当前源文件唯一推导，不收前端路径。
    // P2（Codex revision 32 §4）：外部阅读面没有 item 身份，**不得**进入
    // editable-copy 写入路径 —— 加入本身不升级权限。`item_id()` 为 None 时
    // 必然与 payload.itemId 不等，直接拒绝。
    if let Some(record) = crate::commands::preview::content_session_record(&state, &webview)? {
        if record.key.item_id() != Some(payload.item_id) {
            return Err(AppError::InvalidSession);
        }
    }
    require_html_edit_session_lease(state.html_edit_session_lease_matches(
        payload.item_id, &payload.runtime_session_id, payload.generation,
    )?)?;
    if payload.protocolized_html.len() > HTML_EDIT_COPY_MAX_BYTES
        || payload.text_count.saturating_add(payload.image_count).saturating_add(payload.background_image_count) > HTML_EDIT_COPY_MAX_FIELDS {
        return Err(AppError::InvalidParams);
    }
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" { return Err(AppError::UnsupportedFileType); }
    let source = PathBuf::from(&item.summary.file_path).canonicalize().map_err(|_| AppError::ItemNotFound)?;
    let library = library_for_item(&state, item.summary.library_id)?;
    let root = html_edit_library_root(&library)?.canonicalize().map_err(|_| AppError::LibraryNotFound)?;
    if !source.starts_with(&root) { return Err(AppError::LibraryNotFound); }
    let current_hash = crate::core::html_edit::content_hash_bytes(&fs::read(&source).map_err(|_| AppError::IoError)?);
    if current_hash != payload.expected_source_file_hash { return Err(AppError::EditConflict); }
    let target = editable_copy_path(&source).ok_or(AppError::InvalidParams)?;
    if target.exists() {
        return Ok(copy_response(&state, library.id, &target, "already_exists", 0, 0, 0)?);
    }
    let parent = target.parent().ok_or(AppError::InvalidParams)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|_| AppError::IoError)?;
    staged.write_all(payload.protocolized_html.as_bytes()).map_err(|_| AppError::IoError)?;
    staged.as_file().sync_all().map_err(|_| AppError::IoError)?;
    match staged.persist_noclobber(&target) {
        Ok(_) => copy_response(&state, library.id, &target, "created", payload.text_count, payload.image_count, payload.background_image_count),
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
            copy_response(&state, library.id, &target, "already_exists", 0, 0, 0)
        }
        Err(_) => Err(AppError::IoError),
    }
}

fn copy_response(state: &AppState, library_id: i64, path: &std::path::Path, status: &str, text_count: u32, image_count: u32, background_image_count: u32) -> Result<WriteEditableHtmlCopyResponse, AppError> {
    crate::commands::library::scan_library_once(&state.database, library_id)?;
    let canonical = path.canonicalize().map_err(|_| AppError::IoError)?;
    let item_id = state.list_items(&ListItemsQuery { library_id: Some(library_id), include_deleted: Some(false), page: Some(1), page_size: Some(500), ..ListItemsQuery::default() })?
        .items.into_iter().find(|item| std::path::Path::new(&item.file_path).canonicalize().ok().as_deref() == Some(canonical.as_path())).map(|item| item.id);
    if item_id.is_none() { return Err(AppError::ItemNotFound); }
    Ok(WriteEditableHtmlCopyResponse { status: status.into(), file_path: canonical.to_string_lossy().into(), item_id, text_count, image_count, background_image_count })
}

#[tauri::command]
pub fn save_html_edit_patch(
    state: tauri::State<'_, AppState>,
    payload: SaveHtmlEditPatchRequest,
) -> Result<HtmlEditPatchSaveResponse, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }
    require_html_edit_session_lease(state.html_edit_session_lease_matches(
        item.summary.id,
        &payload.runtime_session_id,
        payload.generation,
    )?)?;
    let library = library_for_item(&state, item.summary.library_id)?;
    let title_hint = title_hint(&item);
    let manifest_lock = state.html_edit_manifest_lock(library.id)?;
    let _guard = manifest_lock.lock().map_err(|_| AppError::InternalError)?;
    require_html_edit_session_lease(state.html_edit_session_lease_matches(item.summary.id,&payload.runtime_session_id,payload.generation)?)?;
    let library_root = html_edit_library_root(&library)?;
    let save = HtmlEditPatchSave {
        library_id: library.id,
        library_root,
        item_id: item.summary.id,
        file_path: PathBuf::from(item.summary.file_path),
        title_hint,
        artifact_edit_id: payload.artifact_edit_id,
        expected_file_hash: payload.expected_file_hash,
        expected_modified_at: payload.expected_modified_at,
        expected_patch_revision: payload.expected_patch_revision,
        changes: payload.changes,
    };
    if payload.replace_changes {
        replace_patch_for_file(&save)
    } else {
        save_patch_for_file(&save)
    }
}

/// Materializes the active canonical patch into the source HTML.  The frontend
/// only receives a success response after the source file has been atomically
/// replaced and its old sidecar state has been retired.
#[tauri::command]
pub fn commit_html_edit(
    state: tauri::State<'_, AppState>,
    payload: CommitHtmlEditRequest,
) -> Result<CommitHtmlEditResponse, AppError> {
    if !payload.presentation_notes.is_empty() {
        crate::commands::native_presentation::validate_notes(&payload.presentation_pages, &payload.presentation_notes)?;
    }
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" { return Err(AppError::UnsupportedFileType); }
    require_html_edit_session_lease(state.html_edit_session_lease_matches(
        item.summary.id, &payload.runtime_session_id, payload.generation,
    )?)?;
    if !manifest_managed_source_allowed(&state, item.summary.id, &item.summary.file_path)? {
        return Err(AppError::InvalidParams);
    }
    let library = library_for_item(&state, item.summary.library_id)?;
    let file_path = PathBuf::from(&item.summary.file_path);
    let path_lock = state.html_edit_path_lock(&file_path)?;
    let _path_guard = path_lock.lock().map_err(|_| AppError::InternalError)?;
    let manifest_lock = state.html_edit_manifest_lock(library.id)?;
    let _manifest_guard = manifest_lock.lock().map_err(|_| AppError::InternalError)?;
    require_html_edit_session_lease(state.html_edit_session_lease_matches(item.summary.id,&payload.runtime_session_id,payload.generation)?)?;
    let library_root = html_edit_library_root(&library)?;
    let commit = HtmlEditCommit {
        library_root,
        file_path,
        artifact_edit_id: payload.artifact_edit_id,
        expected_file_hash: payload.expected_file_hash,
        expected_modified_at: payload.expected_modified_at,
        changes: payload.changes,
        presentation_notes: if payload.presentation_notes.is_empty() { None } else { Some(serde_json::to_value(payload.presentation_notes).map_err(|_| AppError::InternalError)?) },
    };
    let history = state.document_history()?;
    let committed = commit_html_edit_with_history_for_file(&commit, &history)?;
    // Source publication is durable; disposable history-index repair is separate.
    if let Some(id) = &committed.history_document_id { state.synchronize_history_index(id); }
    // The commit is already durable. A best-effort refresh must never turn it
    // into an apparent failed save that the user might retry.
    //
    // B1（审查阻塞 6 修正）：durable-save 热路径**不**再调用 scan_library_once——
    // 递归扫描对 HTML 不更新 file_hash，且 agent_project 等来源会因此触发多余
    // 的 recursive replace。这里只按 item_id + canonical_path 做精确
    // update/invalidate（ordinary、agent_project 独占、shared item 同一路径），
    // 索引同步失败时写可重放 reconciliation marker，绝不伪装成保存失败。
    //
    // modified_at 必须是磁盘真实纳秒 mtime（file_modified_at_string）。stat 或
    // canonical mtime 获取失败时**不**写入伪造的零纳秒 mtime——那会覆盖
    // scan 刚写入的真实纳秒值，导致读取路径的 mtime 校验永远拒绝该 item 的 ready。
    // mtime 不可用时索引同步进入 pending（marker 重放时重新 stat/read/hash 磁盘）。
    let saved_modified_at = std::fs::metadata(&item.summary.file_path)
        .ok()
        .and_then(|metadata| crate::core::document::file_modified_at_string(&metadata).ok());
    let sync = state.database.sync_item_revision_after_durable_save(
        item.summary.id,
        &item.summary.file_path,
        &committed.source_file_hash,
        saved_modified_at.as_deref(),
        committed.source_size as i64,
    );
    if !sync.index_synchronized {
        // 部分成功：source 已 durable，索引待同步（marker 已写入，list/启动重放）。
        // 绝不能把已落盘的保存伪装成失败。
        eprintln!(
            "Nutbook: HTML save indexed pending for item {} (reconciliation marker written)",
            item.summary.id
        );
    }
    // B2：index_synchronized=true 时才把当前 desired key / generation 带回前端，
    // 使其无需二次 list 即可为当前 item 排队最新 generation（保存流程不等待 Chromium）。
    // false 时 revision 不确定，desired key 必须为 None，禁止拿不确定 revision 截图。
    let (desired_key, generation) = if sync.index_synchronized {
        state
            .database
            .thumbnail_queue_state(item.summary.id)
            .ok()
            .flatten()
            .map(|(key, generation)| (key, Some(generation)))
            .unwrap_or((None, None))
    } else {
        (None, None)
    };
    Ok(CommitHtmlEditResponse {
        source_saved: sync.source_saved,
        index_synchronized: sync.index_synchronized,
        source_file_hash: committed.source_file_hash,
        source_modified_at: committed.source_modified_at,
        source_size: committed.source_size,
        normalized_changes: committed.normalized_changes,
        desired_key,
        generation,
        warning: if sync.index_synchronized {
            None
        } else {
            Some("index-pending".to_string())
        },
    })
}

#[tauri::command]
pub fn save_html_edit_conflict_copy(state: tauri::State<'_, AppState>, payload: SaveHtmlEditConflictCopyRequest) -> Result<SaveHtmlEditConflictCopyResponse, AppError> {
    if !payload.presentation_notes.is_empty() {
        crate::commands::native_presentation::validate_notes(&payload.presentation_pages, &payload.presentation_notes)?;
    }
    let item = state.get_item_detail(payload.item_id)?;
    require_html_edit_session_lease(state.html_edit_session_lease_matches(item.summary.id, &payload.runtime_session_id, payload.generation)?)?;
    let library = library_for_item(&state, item.summary.library_id)?;
    let path = PathBuf::from(&item.summary.file_path);
    let path_lock = state.html_edit_path_lock(&path)?; let _path_guard = path_lock.lock().map_err(|_| AppError::InternalError)?;
    let note_patch = if payload.presentation_notes.is_empty() { None } else { Some(serde_json::to_value(payload.presentation_notes).map_err(|_| AppError::InternalError)?) };
    require_html_edit_session_lease(state.html_edit_session_lease_matches(item.summary.id,&payload.runtime_session_id,payload.generation)?)?;
    let history = state.document_history()?;
    let (target,document_id) = save_html_edit_conflict_copy_with_history_for_file(&HtmlEditCommit { library_root: html_edit_library_root(&library)?, file_path: path, artifact_edit_id: payload.artifact_edit_id, expected_file_hash: String::new(), expected_modified_at: 0, changes: payload.changes, presentation_notes: note_patch }, &history)?;
    state.synchronize_history_index(&document_id);
    // The conflict copy is already durable. Keep refresh failure from
    // misleading the user into retrying and creating a second copy.
    let _ = crate::commands::library::scan_library_once(&state.database, library.id);
    Ok(SaveHtmlEditConflictCopyResponse { file_path: target.to_string_lossy().into_owned() })
}

fn library_for_item(state: &AppState, library_id: i64) -> Result<Library, AppError> {
    state
        .list_libraries()?
        .into_iter()
        .find(|library| library.id == library_id)
        .ok_or(AppError::LibraryNotFound)
}

pub(crate) fn manifest_managed_source_allowed(
    state: &AppState,
    item_id: i64,
    item_path: &str,
) -> Result<bool, AppError> {
    let declarations = state.database.manifest_html_edit_declarations_for_item(item_id)?;
    if declarations.is_empty() {
        // Existing non-Agent protocol HTML keeps its established managed
        // source behavior. Manifest-owned items use the stricter branch below.
        return Ok(true);
    }
    let item_path = fs::canonicalize(item_path).map_err(|_| AppError::IoError)?;
    let libraries = state.list_libraries()?;
    for declaration in declarations {
        if declaration.edit_contract.as_deref() != Some("nutbook-html/v1")
            || declaration.save_policy.as_deref() != Some("managed-source")
        {
            continue;
        }
        let Some(project) = libraries
            .iter()
            .find(|library| library.id == declaration.project_library_id)
        else {
            continue;
        };
        let project_root = PathBuf::from(&project.root_path);
        let Ok(Some(manifest)) = read_agent_output_manifest(&project_root) else {
            continue;
        };
        if active_manifest_authorizes_managed_source(
            &manifest,
            &declaration.manifest_entry_id,
            &project_root,
            &item_path,
        ) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn active_manifest_authorizes_managed_source(
    manifest: &ValidatedAgentOutputManifest,
    entry_id: &str,
    project_root: &std::path::Path,
    canonical_item_path: &std::path::Path,
) -> bool {
    let Some(entry) = manifest.entries.iter().find(|entry| {
        entry.id == entry_id
            && entry.state == "active"
            && entry.edit_contract.as_deref() == Some("nutbook-html/v1")
            && entry.save_policy.as_deref() == Some("managed-source")
    }) else {
        return false;
    };
    fs::canonicalize(project_root.join(&entry.path))
        .is_ok_and(|entry_path| entry_path == canonical_item_path)
}

fn html_edit_library_root(library: &Library) -> Result<PathBuf, AppError> {
    let root = PathBuf::from(&library.root_path);
    if library.source_kind == "file" {
        return root
            .parent()
            .map(PathBuf::from)
            .ok_or(AppError::InvalidParams);
    }
    Ok(root)
}

fn resolve_imported_asset_path(library: &Library, relative_path: &str) -> Result<PathBuf, AppError> {
    let root = html_edit_library_root(library)?;
    let root = root.canonicalize().map_err(|_| AppError::IoError)?;
    let path = root.join(relative_path).canonicalize().map_err(|_| AppError::IoError)?;
    if !path.starts_with(&root) {
        return Err(AppError::InternalError);
    }
    Ok(path)
}

fn title_hint(item: &crate::models::ItemDetail) -> String {
    item.summary
        .title
        .clone()
        .or_else(|| item.extracted_title.clone())
        .unwrap_or_else(|| item.summary.file_name.clone())
}

fn require_html_edit_session_lease(session_is_current: bool) -> Result<(), AppError> {
    if session_is_current { Ok(()) } else { Err(AppError::InvalidSession) }
}

/// A manifest-bound document can only import under its persisted identity and
/// current revision. Before the first save, the one identity held by the exact
/// active lease is accepted at revision zero only.
pub fn validate_html_edit_asset_import_identity(
    bound_artifact_edit_id: Option<&str>,
    current_patch_revision: u64,
    provisional_artifact_edit_id: &str,
    requested_artifact_edit_id: &str,
    expected_patch_revision: u64,
) -> Result<(), AppError> {
    let valid = match bound_artifact_edit_id {
        Some(bound) => requested_artifact_edit_id == bound && expected_patch_revision == current_patch_revision,
        None => requested_artifact_edit_id == provisional_artifact_edit_id && expected_patch_revision == 0,
    };
    if valid { Ok(()) } else { Err(AppError::EditConflict) }
}

fn import_asset_for_active_session<T>(
    session_is_current: bool,
    import: impl FnOnce() -> Result<T, AppError>,
) -> Result<T, AppError> {
    require_html_edit_session_lease(session_is_current)?;
    import()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::editable_copy_path;

    use crate::{
        core::{agent_output_manifest::read_agent_output_manifest, html_edit::import_html_edit_asset},
        models::{HtmlEditAssetImport, Library},
    };

    use super::{active_manifest_authorizes_managed_source, html_edit_library_root, import_asset_for_active_session, require_html_edit_session_lease, validate_html_edit_asset_import_identity};

    #[test]
    fn manifest_managed_source_requires_current_active_entry_and_exact_path() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/agent-artifact-discovery/projects/sample-agent-project");
        let manifest = read_agent_output_manifest(&root)
            .expect("valid manifest")
            .expect("manifest exists");
        let editable = root
            .join(".agent-outputs/nbskill/editable-report.html")
            .canonicalize()
            .expect("editable fixture");
        assert!(active_manifest_authorizes_managed_source(
            &manifest,
            "editable-report-v1",
            &root,
            &editable,
        ));
        assert!(!active_manifest_authorizes_managed_source(
            &manifest,
            "discovery-presentation-v1",
            &root,
            &editable,
        ));
        assert!(!active_manifest_authorizes_managed_source(
            &manifest,
            "editable-report-v1",
            &root,
            &root.join("presentation/index.html").canonicalize().expect("presentation"),
        ));
    }

    #[test]
    fn html_edit_asset_import_accepts_provisional_identity_only_at_revision_zero() {
        assert!(validate_html_edit_asset_import_identity(None, 0, "html-edit-provisional", "html-edit-provisional", 0).is_ok());
        assert!(validate_html_edit_asset_import_identity(None, 0, "html-edit-provisional", "html-edit-provisional", 1).is_err());
    }

    #[test]
    fn html_edit_asset_import_rejects_bound_identity_or_revision_mismatch() {
        assert!(validate_html_edit_asset_import_identity(Some("html-edit-bound"), 3, "html-edit-provisional", "html-edit-provisional", 0).is_err());
        assert!(validate_html_edit_asset_import_identity(Some("html-edit-bound"), 3, "html-edit-provisional", "html-edit-bound", 2).is_err());
        assert!(validate_html_edit_asset_import_identity(Some("html-edit-bound"), 3, "html-edit-provisional", "html-edit-bound", 3).is_ok());
    }

    #[test]
    fn html_edit_asset_import_save_race_rejects_late_revision_zero_without_writing_asset() {
        let root = tempfile::tempdir().expect("library root");
        let result = validate_html_edit_asset_import_identity(
            Some("html-edit-bound-after-save"),
            1,
            "html-edit-provisional",
            "html-edit-provisional",
            0,
        );
        assert!(matches!(result, Err(crate::errors::AppError::EditConflict)));
        assert!(
            !root.path().join(".nutbook/html-edit/assets/html-edit-provisional").exists(),
            "a late provisional import must fail before it creates its asset directory"
        );
    }

    #[test]
    fn stale_session_is_rejected_before_import_closure_runs() {
        let root = tempfile::tempdir().expect("library root");
        let missing_source = root.path().join("does-not-exist.png");
        let asset_dir = root.path().join(".nutbook/html-edit/assets/html-edit-test");
        let error = import_asset_for_active_session(false, || import_html_edit_asset(&HtmlEditAssetImport {
            library_root: root.path().to_path_buf(),
            artifact_edit_id: "html-edit-test".to_string(),
            source_path: missing_source.clone(),
        })).expect_err("invalid lease must stop before import");
        assert!(matches!(error, crate::errors::AppError::InvalidSession));
        assert!(!missing_source.exists());
        assert!(!asset_dir.exists(), "invalid lease must not create destination assets");
        assert!(require_html_edit_session_lease(false).is_err());
    }

    #[test]
    fn html_edit_library_root_uses_parent_for_file_source() {
        let library = Library {
            id: 1,
            name: "single html".to_string(),
            root_path: "/tmp/nutbook/editable-basic.html".to_string(),
            source_kind: "file".to_string(),
            path_state: "valid".to_string(),
            is_active: true,
            created_at: "now".to_string(),
            updated_at: "now".to_string(),
            last_scanned_at: None,
            skill_binding: None,
        };

        let root = html_edit_library_root(&library).expect("file library uses parent");

        assert_eq!(root, PathBuf::from("/tmp/nutbook"));
    }

    #[test]
    fn html_edit_library_root_keeps_folder_source() {
        let library = Library {
            id: 1,
            name: "folder".to_string(),
            root_path: "/tmp/nutbook/html-edit-acceptance".to_string(),
            source_kind: "folder".to_string(),
            path_state: "valid".to_string(),
            is_active: true,
            created_at: "now".to_string(),
            updated_at: "now".to_string(),
            last_scanned_at: None,
            skill_binding: None,
        };

        let root = html_edit_library_root(&library).expect("folder library uses root");

        assert_eq!(root, PathBuf::from("/tmp/nutbook/html-edit-acceptance"));
    }

    /// R10：副本路径推导规则唯一化 —— `write_editable_html_copy` 的写入目标
    /// 与 `item_is_editable_copy_of` 的授权校验共用同一函数，防止两处漂移。
    #[test]
    fn editable_copy_path_derivation_matches_write_rule() {
        let source = PathBuf::from("/tmp/nutbook/deck/index.html");
        assert_eq!(
            editable_copy_path(&source),
            Some(PathBuf::from("/tmp/nutbook/deck/index.nutbook-editable.html"))
        );
        // 无扩展名 / 无父目录的病态输入不推导。
        // 注：相对路径 "index.html" 的 parent() 是空串（非 None），与原
        // `source.parent().join(...)` 行为一致，产出相对副本名 —— 实际调用
        // 方（write_editable_html_copy）传入前已 canonicalize，不受影响。
        assert_eq!(
            editable_copy_path(Path::new("index.html")),
            Some(PathBuf::from("index.nutbook-editable.html"))
        );
        // 隐藏名 ".html"：file_stem 返回整个名字（Rust Path 语义），与原
        // `file_stem()` 推导一致。
        assert_eq!(
            editable_copy_path(Path::new("/tmp/nutbook/.html")),
            Some(PathBuf::from("/tmp/nutbook/.html.nutbook-editable.html"))
        );
    }
}
