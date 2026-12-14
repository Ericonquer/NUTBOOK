use crate::core::desktop_notifications::{self, Task};
use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use chrono::{Local, TimeZone};
use serde_json::Value;
use tauri::path::BaseDirectory;
use tauri::Manager;

use crate::{
    core::{
        document::{
            content_hash, file_modified_at_string, load_document_payload, load_item_content_revision,
            load_markdown_inspector_snapshot, markdown_summary, render_markdown_as_html_for_file,
            MarkdownResourceContext,
        },
        document_title::DocumentTitle,
        markdown_export::{
            default_markdown_html_file_name, fallback_presentation_dark_template, fallback_presentation_light_template,
            fallback_reading_dark_template, fallback_reading_light_template,
            render_paginated_presentation, render_reading_html, MarkdownHtmlExportInput, MarkdownHtmlExportOutput,
            MarkdownHtmlExportPreferences, PresentationDensity, PresentationHtmlExportPreferences, ReadingWidth,
            PRESENTATION_DARK_TEMPLATE, PRESENTATION_LIGHT_TEMPLATE, PRESENTATION_OUTPUT_DYNAMIC,
            PRESENTATION_OUTPUT_STATIC, READING_DARK_TEMPLATE, READING_LIGHT_TEMPLATE, READING_TEMPLATE,
        },
        html_runtime::{
            attach_controls_overlay, attach_external_html_runtime_host,
            attach_html_edit_leave_confirm_overlay, attach_html_edit_toolbar_overlay,
            attach_html_presentation_preview, attach_html_runtime_controls_overlay, attach_html_find_overlay, attach_html_runtime_host, attach_settings_overlay,
            attach_inspector_more_overlay, close_inspector_more_overlay,
            close_html_edit_leave_confirm_overlay, close_html_edit_toolbar_overlay,
            close_html_presentation_preview, close_html_runtime_window,
            dispatch_html_runtime_shortcut, eval_html_runtime_script, focus_html_runtime_host,
            external_view_state_capture_script, log_html_edit_debug,
            focus_main_webview, open_html_runtime_window,
            set_external_html_runtime_host_visibility,
            set_html_edit_toolbar_overlay_visibility,
            set_html_presentation_preview_visibility, set_html_presentation_preview_active,
            set_html_runtime_controls_overlay_bounds,
            set_html_runtime_controls_overlay_visibility, set_html_find_overlay_bounds,
            set_html_find_overlay_visibility,
            set_html_runtime_host_visibility, update_html_find_overlay,
            update_html_runtime_controls_overlay,
            forward_html_runtime_view_state,
            HtmlRuntimeSession,
        },
        thumbnail::{
            export_long_image_with_chromium, export_pdf_with_chromium, find_export_chromium_executable,
            ChromiumLongImageInput, ChromiumPdfInput,
        },
    },
    db::repositories::ItemRepository,
    errors::AppError,
    models::{
        AttachHtmlEditLeaveConfirmOverlayRequest, AttachHtmlEditToolbarOverlayRequest, AttachHtmlPresentationPreviewRequest, AttachHtmlRuntimeControlsOverlayRequest, AttachHtmlFindOverlayRequest,
        AttachHtmlRuntimeHostRequest, AttachInspectorMoreOverlayRequest, AttachSettingsOverlayRequest, CloseHtmlWindowRequest,
        AttachExternalHtmlRuntimeHostRequest, CaptureExternalHtmlViewStateRequest,
        AttachExternalHtmlFindOverlayRequest, ExternalHtmlFindActionRequest,
        CloseExternalHtmlRuntimeRequest,
        ExternalHtmlRuntimeSessionPayload, SetExternalHtmlRuntimeHostVisibilityRequest,
        SetExternalHtmlFindOverlayBoundsRequest, SetExternalHtmlFindOverlayVisibilityRequest,
        UpdateExternalHtmlFindOverlayRequest,
        CopyMarkdownCoverAssetRequest, CopyMarkdownCoverAssetResponse,
        CopyMarkdownImageAssetRequest, CopyMarkdownImageAssetResponse,
        DeleteMarkdownImageAssetRequest, DispatchHtmlRuntimeShortcutRequest,
        EvalHtmlRuntimeScriptRequest, ExportMarkdownHtmlPreferences, ExportMarkdownHtmlRequest, ExportMarkdownHtmlResponse, ExportMarkdownRequest, FocusHtmlRuntimeHostRequest,
        GetItemPreviewRequest, HtmlRuntimeSessionPayload, ItemContentRevision, ItemDetail, OpenHtmlWindowRequest, PreviewPayload,
        MarkdownInspectorSnapshot,
        ReleaseMarkdownCoverLeaseRequest, ReleaseMarkdownCoverLeaseResponse,
        ExportMarkdownLongImagePreflightResponse,
        ExportMarkdownLongImageRequest, ExportMarkdownLongImageResponse, ExportMarkdownPdfRequest, ExportMarkdownPdfResponse,
        ExportMarkdownLongImageToPathRequest, SelectMarkdownLongImageExportPathRequest, SelectMarkdownLongImageExportPathResponse,
        SaveMarkdownContentRequest, SaveMarkdownContentResponse,
        SetHtmlEditToolbarOverlayVisibilityRequest,
        SetHtmlRuntimeControlsOverlayBoundsRequest, SetHtmlRuntimeControlsOverlayVisibilityRequest,
        SetHtmlFindOverlayBoundsRequest, SetHtmlFindOverlayVisibilityRequest,
        UpdateHtmlFindOverlayRequest, UpdateHtmlRuntimeControlsOverlayRequest,
        HtmlPresentationPreviewControlRequest, SetHtmlPresentationPreviewActiveRequest,
        SetHtmlRuntimeHostVisibilityRequest, ValidateMarkdownCoverAssetRequest,
        ValidateMarkdownCoverAssetResponse,
    },
    state::AppState,
};

const PDF_DOCUMENT_TEMPLATE: &str = "document";
const PDF_REPORT_TEMPLATE: &str = "report";
const LONG_IMAGE_LIGHT_TEMPLATE: &str = "light";
const LONG_IMAGE_DARK_TEMPLATE: &str = "dark";
const LONG_IMAGE_STABLE_MAX_HEIGHT: i32 = 15000;
#[cfg(test)]
const LONG_IMAGE_SPLIT_MAX_PARTS: i32 = 8;
const LONG_IMAGE_SPLIT_CAPTURE_MAX_HEIGHT: i32 = 60000;

#[tauri::command]
pub fn get_item_preview(
    state: tauri::State<'_, AppState>,
    payload: GetItemPreviewRequest,
) -> Result<PreviewPayload, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    // PR C Phase 1（D1=A）：资源 URL 改走 per-item scoped origin。
    // HTML 的 preview_url 与 Markdown 图片共用 session key `preview:{item_id}`。
    let item_id = item.summary.id;
    let url = |path: &std::path::Path| -> String {
        state
            .scoped_file_url_for_item(&format!("preview:{item_id}"), &item, path)
            .unwrap_or_default()
    };
    let resource_key = format!("preview:{item_id}:{}", uuid::Uuid::new_v4());
    let markdown_resource = markdown_resource_context_for_item(&state, &item, &resource_key)?;
    let origin = markdown_resource.origin.clone();
    let result = load_document_payload(&item, url, markdown_resource);
    if result.is_err() { let _ = state.release_document_resource(&origin); }
    result
}

#[tauri::command]
pub fn release_document_resource(state: tauri::State<'_, AppState>, origin: String) -> Result<bool, AppError> {
    state.release_document_resource(&origin)
}

/// Build the complete context that the Markdown host needs to turn a local
/// image reference into an item-scoped URL.  A partial/empty context is the
/// source of the old broken-image `?` symptom, so setup failures are explicit
/// and safe instead of becoming an empty URL or a legacy `/fs` fallback.
fn markdown_resource_context_for_item(
    state: &AppState,
    item: &ItemDetail,
    resource_key: &str,
) -> Result<MarkdownResourceContext, AppError> {
    if item.summary.file_type != "markdown" {
        return Ok(MarkdownResourceContext::default());
    }

    let root = state
        .authorization_root_for_item(item)
        .map_err(|error| match error {
            AppError::LibraryNotFound => AppError::MarkdownResourceUnavailable(
                "MISSING_PREVIEW_CONTEXT: the Markdown source library is no longer available; reopen the library and retry"
                    .to_string(),
            ),
            other => other,
        })?;
    let canonical_root = root.canonicalize().map_err(|_| {
        AppError::MarkdownResourceUnavailable(
            "MISSING_PREVIEW_CONTEXT: the Markdown source root is unavailable; repair the library path and retry"
                .to_string(),
        )
    })?;
    if !canonical_root.is_dir() {
        return Err(AppError::MarkdownResourceUnavailable(
            "MISSING_PREVIEW_CONTEXT: the Markdown source root is not a directory; repair the library path and retry"
                .to_string(),
        ));
    }

    let canonical_item = std::path::Path::new(&item.summary.file_path)
        .canonicalize()
        .map_err(|_| {
            AppError::MarkdownResourceUnavailable(
                "MISSING_PREVIEW_CONTEXT: the Markdown source file is unavailable; reopen the item and retry"
                    .to_string(),
            )
        })?;
    if !canonical_item.starts_with(&canonical_root) {
        return Err(AppError::MarkdownResourceUnavailable(
            "REJECTED_RESOURCE_REQUEST: the Markdown source is outside its authorized library root"
                .to_string(),
        ));
    }
    let canonical_base = canonical_item.parent().ok_or_else(|| {
        AppError::MarkdownResourceUnavailable(
            "MISSING_PREVIEW_CONTEXT: the Markdown source has no usable parent directory; reopen the item and retry"
                .to_string(),
        )
    })?;

    let server = state
        .scoped_server(resource_key, &canonical_root)
        .map_err(|error| match error {
            // Preserve the existing actionable registry diagnosis and fail
            // closed.  It never grants another root or falls back to `/fs`.
            AppError::ScopedRegistryFailed(detail) => AppError::MarkdownResourceUnavailable(
                format!("SCOPED_SERVER_STARTUP_FAILED: scoped resource registry is unavailable ({detail})"),
            ),
            AppError::IoError | AppError::InvalidParams => AppError::MarkdownResourceUnavailable(
                "SCOPED_SERVER_STARTUP_FAILED: the item-scoped resource server could not start; retry after the library path is available"
                    .to_string(),
            ),
            other => other,
        })?;
    let origin = server.resource_base();
    if !crate::core::content_resource::is_resource_url(&origin) {
        return Err(AppError::MarkdownResourceUnavailable(
            "SCOPED_SERVER_STARTUP_FAILED: the item-scoped resource origin is invalid; reopen the item and retry"
                .to_string(),
        ));
    }

    Ok(MarkdownResourceContext {
        origin,
        root: canonical_root.to_string_lossy().to_string(),
        base_dir: canonical_base.to_string_lossy().to_string(),
    })
}

/// 检查视图 Markdown snapshot（raw + revision key）。只读预览的数据源；
/// 前端在挂载、图片就绪和显示前都要复核 revision，外部替换不得显示旧正文。
#[tauri::command]
pub fn get_item_inspector_snapshot(
    state: tauri::State<'_, AppState>,
    payload: GetItemPreviewRequest,
) -> Result<MarkdownInspectorSnapshot, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    let key = format!("inspector:{}:{}", item.summary.id, uuid::Uuid::new_v4());
    let markdown_resource = markdown_resource_context_for_item(&state, &item, &key)?;
    let origin = markdown_resource.origin.clone();
    let result = load_markdown_inspector_snapshot(&item, markdown_resource);
    if result.is_err() { let _ = state.release_document_resource(&origin); }
    result
}

/// 廉价 revision 复核：只返回当前内容 hash，供检查视图丢弃晚到/过期实例。
#[tauri::command]
pub fn get_item_content_revision(
    state: tauri::State<'_, AppState>,
    payload: GetItemPreviewRequest,
) -> Result<ItemContentRevision, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    load_item_content_revision(&item)
}

#[tauri::command]
pub async fn attach_inspector_more_overlay_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    payload: AttachInspectorMoreOverlayRequest,
) -> Result<bool, AppError> {
    attach_inspector_more_overlay(
        &app,
        &window,
        payload.item_id,
        payload.selection_token,
        payload.bounds,
        payload.expanded,
        payload.label,
    )
}

#[tauri::command]
pub fn close_inspector_more_overlay_command(
    app: tauri::AppHandle,
    payload: CloseHtmlWindowRequest,
) -> Result<bool, AppError> {
    close_inspector_more_overlay(&app, payload.item_id)
}

#[tauri::command]
pub async fn attach_settings_overlay_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    payload: AttachSettingsOverlayRequest,
) -> Result<bool, AppError> {
    attach_settings_overlay(&app, &window, payload.bounds, payload.tab, payload.mode, payload.history_item_id)
}

#[tauri::command]
pub fn close_html_presentation_preview_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: HtmlPresentationPreviewControlRequest,
) -> Result<bool, AppError> {
    if !state.html_edit_session_lease_matches(
        payload.item_id,
        &payload.runtime_session_id,
        payload.generation,
    )? {
        return Err(AppError::InvalidSession);
    }
    close_html_presentation_preview(&app, payload.item_id, &payload.preview_instance_id)
}

/// PR C Phase 1：缩略图缓存资源的 scoped origin 与 canonical root。
/// 只供 main 可信面拼接缩略图 URL；root 只含缩略图缓存文件。
/// （旧 get_local_server_origin 命令已随共享 /fs 服务器一并移除。）
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheResourceInfo {
    pub origin: String,
    pub root: String,
}

#[tauri::command]
pub fn get_cache_resource_info(
    state: tauri::State<'_, AppState>,
) -> Result<CacheResourceInfo, AppError> {
    let (origin, root) = state.cache_resource_info();
    Ok(CacheResourceInfo { origin, root })
}

/// PR C Phase 1（D1=A，R11 修订）：HTML runtime 会话的 scoped runtime URL。
/// 每个 surface（host / player / presentation）独立 scoped origin —— 同一
/// item 的不同内容面不再共享 origin，各 webview 的会话登记绑定各自 origin。
fn scoped_runtime_url_for_surface(
    state: &AppState,
    item: &ItemDetail,
    surface: &str,
) -> Result<String, AppError> {
    let item_id = item.summary.id;
    state.scoped_file_url_for_item(
        &format!("html-runtime:{item_id}:{surface}"),
        item,
        std::path::Path::new(&item.summary.file_path),
    )
}

/// 主 tab 与 controls overlay 使用的 host surface URL。
fn scoped_runtime_url(state: &AppState, item: &ItemDetail) -> Result<String, AppError> {
    scoped_runtime_url_for_surface(state, item, "host")
}

#[tauri::command]
pub fn open_image_file_dialog(app: tauri::AppHandle, language: Option<String>) -> Option<String> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(if language.as_deref() == Some("en-US") { "Choose Image" } else { "选择图片" })
        .add_filter(if language.as_deref() == Some("en-US") { "Images" } else { "图片" }, &["png", "jpg", "jpeg", "gif", "webp", "svg"]);
    if let Some(window) = app.get_webview_window("main") { dialog = dialog.set_parent(&window); }
    dialog.pick_file()
        .map(|path| path.to_string_lossy().to_string())
}

/// HTML edit imports intentionally exclude SVG. The Markdown image picker
/// continues to accept it, so this must remain a separate command.
#[tauri::command]
pub fn open_html_edit_image_file_dialog(app: tauri::AppHandle, language: Option<String>) -> Option<String> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(if language.as_deref() == Some("en-US") { "Choose Image" } else { "选择图片" })
        .add_filter(if language.as_deref() == Some("en-US") { "Images" } else { "图片" }, &["png", "jpg", "jpeg", "gif", "webp"]);
    if let Some(window) = app.get_webview_window("main") { dialog = dialog.set_parent(&window); }
    dialog.pick_file()
        .map(|path| path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn open_html_window(
    state: tauri::State<'_, AppState>,
    payload: OpenHtmlWindowRequest,
) -> Result<HtmlRuntimeSessionPayload, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }

    let runtime_url = scoped_runtime_url(&state, &item)?;
    let session = HtmlRuntimeSession::from_item(&item, runtime_url)?;
    session.to_payload(false)
}

#[tauri::command]
pub async fn open_html_detached_window(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: OpenHtmlWindowRequest,
) -> Result<HtmlRuntimeSessionPayload, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }

    let runtime_url = scoped_runtime_url_for_surface(&state, &item, "player")?;
    let session = HtmlRuntimeSession::from_item(&item, runtime_url)?;
    open_html_runtime_window(&app, &session)?;
    session.to_payload(true)
}

fn html_host_session(state: &AppState, id: i64) -> Result<(HtmlRuntimeSession, String), AppError> {
    if id < 0 {
        let path = crate::core::nuts::html::preview(&state.app_data_dir, id)
            .map_err(|_| AppError::InvalidSession)?;
        return Ok((HtmlRuntimeSession {
            key: crate::core::content_session::RuntimeKey::Item(id),
            label: crate::core::html_runtime::html_runtime_window_label(id),
            title: "NUTS HTML".into(),
            runtime_url: state.scoped_file_url_for_external(&format!("html-runtime:{id}:host"), &path)?,
            generation: 0,
        }, "NUTS HTML".into()));
    }
    let item = state.get_item_detail(id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }
    let runtime_url = scoped_runtime_url(state, &item)?;
    Ok((HtmlRuntimeSession::from_item(&item, runtime_url)?, item.summary.file_name.clone()))
}

#[tauri::command]
pub async fn attach_html_runtime_host_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachHtmlRuntimeHostRequest,
) -> Result<HtmlRuntimeSessionPayload, AppError> {
    let (session, _) = html_host_session(&state, payload.item_id)?;
    attach_html_runtime_host(
        &app,
        &window,
        &session,
        payload.bounds,
        payload.view_state_surface_token,
        payload.view_state,
    )?;
    session.to_payload(false)
}

/// P2（Codex revision 32「有界 A」）：解析外部临时 HTML 会话。
///
/// 身份与授权 root **全部**由后端有效会话解析，前端自报的路径 / itemId 一概
/// 不参与判定：
/// - `session_id` 必须命中 external 会话登记；
/// - 会话未关闭且 `generation` 一致（代次漂移 = 旧回调，必须拒绝）；
/// - 文件类型必须为 `html`；
/// - 授权 root = 登记 `raw_path` 的直接父目录（计划 §6.3，与单文件 item 同规则）。
fn external_html_runtime_session(
    state: &AppState,
    session_id: &str,
    generation: u64,
) -> Result<HtmlRuntimeSession, AppError> {
    let session = state
        .external_sessions
        .get(session_id)
        .ok_or(AppError::InvalidSession)?;
    if session.closed || session.generation != generation {
        return Err(AppError::InvalidSession);
    }
    if session.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }
    let path = std::path::PathBuf::from(&session.raw_path);
    let title = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("index.html")
        .to_string();
    let runtime_url = state.scoped_file_url_for_external(
        &crate::core::html_runtime::external_runtime_scoped_key(session_id),
        &path,
    )?;
    Ok(HtmlRuntimeSession::from_external(
        session_id,
        generation,
        title,
        runtime_url,
    ))
}

fn external_html_runtime_payload(
    session: &HtmlRuntimeSession,
) -> Result<ExternalHtmlRuntimeSessionPayload, AppError> {
    Ok(ExternalHtmlRuntimeSessionPayload {
        session_id: session
            .key
            .external_session_id()
            .ok_or(AppError::InvalidParams)?
            .to_string(),
        generation: session.generation,
        label: session.label.clone(),
        title: session.title.clone(),
        runtime_url: session.runtime_url.clone(),
    })
}

/// P2：挂载 / 复用外部临时 HTML 的内嵌 host（与正式 item host 同一承载层）。
///
/// P2-R92a：`viewState` 仅在**新建** child 时回放（surface 隐藏即被 close，
/// 再次激活必然重建）。已存在的 surface 走 bounds-only 早退，忽略该参数。
#[tauri::command]
pub async fn attach_external_html_runtime_host_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachExternalHtmlRuntimeHostRequest,
) -> Result<ExternalHtmlRuntimeSessionPayload, AppError> {
    let session = external_html_runtime_session(&state, &payload.session_id, payload.generation)?;
    attach_external_html_runtime_host(&app, &window, &session, payload.bounds, payload.view_state)?;
    external_html_runtime_payload(&session)
}

/// P2：外部临时 HTML host 的显示 / 隐藏（切 tab 用；隐藏即销毁 surface，
/// 不撤销 capability）。
#[tauri::command]
pub fn set_external_html_runtime_host_visibility_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: SetExternalHtmlRuntimeHostVisibilityRequest,
) -> Result<bool, AppError> {
    // 仍要求会话有效且代次一致：旧回调不得驱动新会话的 surface。
    external_html_runtime_session(&state, &payload.session_id, payload.generation)?;
    set_external_html_runtime_host_visibility(&app, &payload.session_id, payload.visible)
}

/// P2：关闭外部临时 HTML 会话 —— 销毁 host 并撤销其全部 scoped 内容能力
/// （计划 §6.3：关闭标签 / 取消请求 / 来源失效时撤销）。幂等：登记已消失或
/// surface 不存在时返回 false，不报错。
#[tauri::command]
pub fn close_external_html_runtime_command(
    app: tauri::AppHandle,
    payload: CloseExternalHtmlRuntimeRequest,
) -> Result<bool, AppError> {
    crate::core::html_runtime::close_external_html_runtime_host(&app, &payload.session_id)
}

/// P2 / 计划 §6.2：promotion 专用的一次性 view-state 回报裁决。
///
/// 与 item 阅读面的 `view_state_surface_matches` 刻意不同：外部阅读面**没有**
/// 注入常驻 view-state 脚本（surface token 恒 0），因此不能要求非零 token，
/// 否则拒掉一切合法回报。身份改由三件事实共同确定，缺一不可：
/// - 发送方登记角色必须是 `ExternalHost` —— 编辑面角色（RuntimeHost /
///   DetachedPlayer / PresentationPreview / RuntimePopup）即便 key 形状巧合也
///   不得使用这条通道；
/// - 登记 key 必须是 `External(..)`，且 payload 自报 sessionId 与之一致
///   （自报 itemId 一律不参与判定）；
/// - payload 自报 generation 必须等于登记代次且非零 —— 旧 surface 的晚到
///   回报被拒。
///
/// 该通道**只**授予「回传一次滚动 / URL hash 快照」的语义，不新增任何编辑、
/// 写入或 lease 能力；promotion 拆完旧 child 后登记即注销。
pub(crate) fn external_view_state_payload_authorized(
    record: &crate::core::content_session::ContentSessionRecord,
    payload: &Value,
) -> Result<(), AppError> {
    use crate::core::content_session::{ContentSurfaceRole, RuntimeKey};
    if record.role != ContentSurfaceRole::ExternalHost {
        return Err(AppError::InvalidSession);
    }
    let RuntimeKey::External(registered) = &record.key else {
        return Err(AppError::InvalidSession);
    };
    let claimed = payload
        .get("sessionId")
        .and_then(Value::as_str)
        .unwrap_or("");
    let generation = payload
        .get("generation")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if claimed.is_empty() || claimed != registered || generation == 0 || generation != record.generation
    {
        return Err(AppError::InvalidSession);
    }
    Ok(())
}

/// P2 / 计划 §6.2：在拆除临时 child **之前**采集一次 view state。宿主只下发
/// 固定脚本（不接受前端任意脚本），采集内容仅滚动位置与 URL hash。
#[tauri::command]
pub fn capture_external_html_view_state_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: CaptureExternalHtmlViewStateRequest,
) -> Result<bool, AppError> {
    let session = external_html_runtime_session(&state, &payload.session_id, payload.generation)?;
    let label = crate::core::html_runtime::html_runtime_host_label_for(&session.key);
    let Some(webview) = app.get_webview(&label) else {
        // child 已被拆除（或从未挂载）：没有可采集的状态，不算错误。
        return Ok(false);
    };
    webview
        .eval(&external_view_state_capture_script(
            &payload.session_id,
            payload.generation,
            &payload.request_id,
        ))
        .map_err(|_| AppError::InternalError)?;
    Ok(true)
}

/// P2 / 计划 §6.2：外部 host 的 view-state 回报入口。必须来自已登记的内容面
/// （不存在「可信面无记录放行」的例外），再由专用裁决核对角色 / 会话 / 代次。
#[tauri::command]
pub fn external_html_view_state_report_command(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    payload: Value,
) -> Result<bool, AppError> {
    let record = content_session_record(&state, &webview)?.ok_or(AppError::InvalidSession)?;
    external_view_state_payload_authorized(&record, &payload)?;
    let main_webview = app.get_webview("main").ok_or(AppError::InternalError)?;
    let payload_json = serde_json::to_string(&payload).map_err(|_| AppError::InternalError)?;
    main_webview
        .eval(&format!(
            "window.__NUTBOOK_HANDLE_EXTERNAL_RUNTIME_VIEW_STATE__?.({payload_json});"
        ))
        .map_err(|_| AppError::InternalError)?;
    Ok(true)
}

/// revision 71：外部 find surface 的面板身份（main 侧与 tab.id 等值比对）。
fn external_find_identity(session_id: &str) -> String {
    format!("external:{session_id}")
}

/// revision 71：外部临时 HTML 的正文查找 overlay。与正式 item 同一 child
/// 承载与 1x1 → hide → close 合同（`RuntimeKey::External` 派生独立 label），
/// 身份裁决 = sessionId + generation（与 host attach 同一函数）；外部会话
/// 不开放 HTML 编辑，`can_replace` 恒 false。
#[tauri::command]
pub async fn attach_external_html_find_overlay_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachExternalHtmlFindOverlayRequest,
) -> Result<bool, AppError> {
    let session = external_html_runtime_session(&state, &payload.session_id, payload.generation)?;
    attach_html_find_overlay(
        &app,
        &window,
        &session.key,
        serde_json::Value::String(external_find_identity(&payload.session_id)),
        payload.bounds,
        false,
        payload.replace_expanded,
        payload.query,
        payload.count,
        payload.case_sensitive,
        payload.labels,
        payload.history,
    )
}

/// 已创建的外部 find child 只更新内容状态，不改变原生几何、可见性或焦点。
#[tauri::command]
pub fn update_external_html_find_overlay_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: UpdateExternalHtmlFindOverlayRequest,
) -> Result<bool, AppError> {
    let session = external_html_runtime_session(&state, &payload.session_id, payload.generation)?;
    update_html_find_overlay(
        &app,
        &session.key,
        serde_json::Value::String(external_find_identity(&payload.session_id)),
        false,
        payload.replace_expanded,
        payload.query,
        payload.count,
        payload.case_sensitive,
        payload.labels,
        payload.history,
    )
}

/// resize 只更新已存在 find child 的原生几何（no-op 当 surface 已关闭）。
#[tauri::command]
pub fn set_external_html_find_overlay_bounds_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: SetExternalHtmlFindOverlayBoundsRequest,
) -> Result<bool, AppError> {
    let session = external_html_runtime_session(&state, &payload.session_id, payload.generation)?;
    set_html_find_overlay_bounds(&app, &session.key, payload.bounds)
}

#[tauri::command]
pub fn set_external_html_find_overlay_visibility_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: SetExternalHtmlFindOverlayVisibilityRequest,
) -> Result<bool, AppError> {
    let session = external_html_runtime_session(&state, &payload.session_id, payload.generation)?;
    set_html_find_overlay_visibility(&app, &session.key, payload.visible)
}

/// revision 74（P2-R71a）：对外部临时 host 的**结构化**查找动作下发。
/// 任意脚本文本入口已删除（hostile page 可包装 `__TAURI_INTERNALS__.invoke`
/// 截获自身会话标识后注入任意源码）：动作只允许 query / next / prev / close，
/// `replace` 一族在外部会话恒被拒绝；脚本源码由宿主固定模板构造
/// （见 `external_html_find_action_script`），页面参数仅以 JSON 字面量注入。
/// 会话 + 代次校验与其它 external 命令同一裁决，代次漂移或会话关闭一律
/// InvalidSession。
#[tauri::command]
pub fn external_html_find_action_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: ExternalHtmlFindActionRequest,
) -> Result<bool, AppError> {
    let session = external_html_runtime_session(&state, &payload.session_id, payload.generation)?;
    let session_id = session
        .key
        .external_session_id()
        .ok_or(AppError::InvalidParams)?
        .to_string();
    let script = crate::core::html_runtime::external_html_find_action_script(
        &session_id,
        &payload.action,
        &payload.query,
        payload.case_sensitive,
    )?;
    let label = crate::core::html_runtime::html_runtime_host_label_for(&session.key);
    let Some(webview) = app.get_webview(&label) else {
        // host 未挂载（未 attach 或已拆除）：没有执行面，不算错误。
        return Ok(false);
    };
    webview.eval(&script).map_err(|_| AppError::InternalError)?;
    Ok(true)
}

#[tauri::command]
pub async fn attach_html_presentation_preview_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachHtmlPresentationPreviewRequest,
) -> Result<bool, AppError> {
    if !state.html_edit_session_lease_matches(
        payload.item_id,
        &payload.runtime_session_id,
        payload.generation,
    )? {
        return Err(AppError::InvalidSession);
    }
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }
    let runtime_url = scoped_runtime_url_for_surface(&state, &item, "presentation")?;
    let session = HtmlRuntimeSession::from_item(&item, runtime_url)?;
    attach_html_presentation_preview(
        &app,
        &window,
        &session,
        payload.bounds,
        &payload.runtime_session_id,
        payload.generation,
        &payload.active_page_id, &payload.preview_instance_id,
    )
}

#[tauri::command]
pub fn set_html_presentation_preview_visibility_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: HtmlPresentationPreviewControlRequest,
) -> Result<bool, AppError> {
    if !state.html_edit_session_lease_matches(payload.item_id, &payload.runtime_session_id, payload.generation)? {
        return Err(AppError::InvalidSession);
    }
    set_html_presentation_preview_visibility(&app, payload.item_id, &payload.preview_instance_id, payload.visible)
}

#[tauri::command]
pub fn set_html_presentation_preview_active_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: SetHtmlPresentationPreviewActiveRequest,
) -> Result<bool, AppError> {
    if !state.html_edit_session_lease_matches(payload.item_id, &payload.runtime_session_id, payload.generation)? {
        return Err(AppError::InvalidSession);
    }
    set_html_presentation_preview_active(&app, payload.item_id, &payload.preview_instance_id, &payload.page_id, payload.follow, payload.focus)
}

#[tauri::command]
pub fn set_html_runtime_host_visibility_command(
    app: tauri::AppHandle,
    payload: SetHtmlRuntimeHostVisibilityRequest,
) -> Result<bool, AppError> {
    set_html_runtime_host_visibility(&app, payload.item_id, payload.visible)
}

#[tauri::command]
pub async fn attach_html_runtime_controls_overlay_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachHtmlRuntimeControlsOverlayRequest,
) -> Result<HtmlRuntimeSessionPayload, AppError> {
    let (session, file_name) = html_host_session(&state, payload.item_id)?;
    attach_html_runtime_controls_overlay(
        &app,
        &window,
        &session,
        payload.bounds,
        payload.is_favorite,
        payload.is_fullscreen,
        payload.is_editing,
        payload.is_primary_busy,
        payload.custom_tag,
        payload.available_tags,
        payload.skill_tag,
        payload.type_tag,
        payload.custom_tags,
        payload.source_badges,
        file_name,
        payload.language,
        payload.toolbar,
    )?;
    session.to_payload(false)
}

#[tauri::command]
pub fn set_html_runtime_controls_overlay_visibility_command(
    app: tauri::AppHandle,
    payload: SetHtmlRuntimeControlsOverlayVisibilityRequest,
) -> Result<bool, AppError> {
    set_html_runtime_controls_overlay_visibility(&app, payload.item_id, payload.visible)
}

#[tauri::command]
pub fn update_html_runtime_controls_overlay_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: UpdateHtmlRuntimeControlsOverlayRequest,
) -> Result<bool, AppError> {
    let file_name = if payload.item_id < 0 {
        "NUTS HTML".to_owned()
    } else {
        let item = state.get_item_detail(payload.item_id)?;
        if item.summary.file_type != "html" {
            return Err(AppError::UnsupportedFileType);
        }
        item.summary.file_name.clone()
    };
    update_html_runtime_controls_overlay(
        &app,
        payload.item_id,
        payload.is_favorite,
        payload.is_fullscreen,
        payload.is_editing,
        payload.is_primary_busy,
        payload.custom_tag,
        payload.available_tags,
        payload.skill_tag,
        payload.type_tag,
        payload.custom_tags,
        payload.source_badges,
        file_name,
        payload.language,
        payload.toolbar,
    )
}

#[tauri::command]
pub fn set_html_runtime_controls_overlay_bounds_command(
    app: tauri::AppHandle,
    payload: SetHtmlRuntimeControlsOverlayBoundsRequest,
) -> Result<bool, AppError> {
    set_html_runtime_controls_overlay_bounds(&app, payload.item_id, payload.bounds)
}

#[tauri::command]
pub async fn attach_html_find_overlay_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachHtmlFindOverlayRequest,
) -> Result<bool, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" { return Err(AppError::UnsupportedFileType); }
    let key = crate::core::content_session::RuntimeKey::Item(payload.item_id);
    attach_html_find_overlay(&app, &window, &key, serde_json::Value::from(payload.item_id), payload.bounds, payload.can_replace, payload.replace_expanded, payload.query, payload.count, payload.case_sensitive, payload.labels, payload.history)
}

#[tauri::command]
pub fn update_html_find_overlay_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: UpdateHtmlFindOverlayRequest,
) -> Result<bool, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" { return Err(AppError::UnsupportedFileType); }
    let key = crate::core::content_session::RuntimeKey::Item(payload.item_id);
    update_html_find_overlay(
        &app,
        &key,
        serde_json::Value::from(payload.item_id),
        payload.can_replace,
        payload.replace_expanded,
        payload.query,
        payload.count,
        payload.case_sensitive,
        payload.labels,
        payload.history,
    )
}

#[tauri::command]
pub fn set_html_find_overlay_bounds_command(
    app: tauri::AppHandle,
    payload: SetHtmlFindOverlayBoundsRequest,
) -> Result<bool, AppError> {
    set_html_find_overlay_bounds(&app, &crate::core::content_session::RuntimeKey::Item(payload.item_id), payload.bounds)
}

#[tauri::command]
pub fn set_html_find_overlay_visibility_command(
    app: tauri::AppHandle,
    payload: SetHtmlFindOverlayVisibilityRequest,
) -> Result<bool, AppError> {
    set_html_find_overlay_visibility(&app, &crate::core::content_session::RuntimeKey::Item(payload.item_id), payload.visible)
}

#[tauri::command]
pub async fn attach_html_edit_toolbar_overlay_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachHtmlEditToolbarOverlayRequest,
) -> Result<bool, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }

    attach_html_edit_toolbar_overlay(
        &app,
        &window,
        payload.item_id,
        payload.bounds,
        payload.runtime_session_id,
        payload.generation,
        payload.dirty,
        payload.selected_data_id,
        payload.format_state,
    )
}

#[tauri::command]
pub async fn attach_html_edit_leave_confirm_overlay_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachHtmlEditLeaveConfirmOverlayRequest,
) -> Result<bool, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" {
        return Err(AppError::UnsupportedFileType);
    }

    attach_html_edit_leave_confirm_overlay(
        &app,
        &window,
        payload.item_id,
        payload.bounds,
        payload.language.as_deref().unwrap_or("zh-CN"),
        payload.mode.as_deref().unwrap_or("leave"),
        payload.file_name.as_deref().unwrap_or(""),
        payload.request_id.as_deref().unwrap_or(""),
    )
}

#[tauri::command]
pub fn set_html_edit_toolbar_overlay_visibility_command(
    app: tauri::AppHandle,
    payload: SetHtmlEditToolbarOverlayVisibilityRequest,
) -> Result<bool, AppError> {
    set_html_edit_toolbar_overlay_visibility(&app, payload.item_id, payload.visible)
}

#[tauri::command]
pub fn close_html_edit_toolbar_overlay_command(
    app: tauri::AppHandle,
    payload: CloseHtmlWindowRequest,
) -> Result<bool, AppError> {
    close_html_edit_toolbar_overlay(&app, payload.item_id)
}

#[tauri::command]
pub fn close_html_edit_leave_confirm_overlay_command(
    app: tauri::AppHandle,
    payload: CloseHtmlWindowRequest,
) -> Result<bool, AppError> {
    close_html_edit_leave_confirm_overlay(&app, payload.item_id)
}

#[tauri::command]
pub fn eval_html_runtime_script_command(
    app: tauri::AppHandle,
    payload: EvalHtmlRuntimeScriptRequest,
) -> Result<bool, AppError> {
    let action = if payload.script.contains(".applyFormat(") {
        "format"
    } else if payload.script.contains(".reportState(") || payload.script.contains(".getSnapshot()") {
        "state-refresh"
    } else if payload.script.contains(".__NUTBOOK_HTML_EDIT__.exit(") {
        "leave"
    } else {
        "runtime-script"
    };
    if action != "runtime-script" {
        log_html_edit_debug(
            "eval-request",
            format!("item={} action={action}", payload.item_id),
        );
    }
    let result = eval_html_runtime_script(&app, payload.item_id, &payload.script);
    if action != "runtime-script" {
        match &result {
            Ok(applied) => log_html_edit_debug(
                "eval-result",
                format!("item={} action={action} result=ok applied={applied}", payload.item_id),
            ),
            Err(error) => log_html_edit_debug(
                "eval-result",
                format!("item={} action={action} result=error error={error:?}", payload.item_id),
            ),
        }
    }
    result
}

/// R9：内容面 caller 授权。可信面（main / detached / 宿主 overlay）返回
/// None —— gate 已把关；内容面 label 必须有会话登记且当前 origin 未漂移
/// （导航离开注册 origin 即失效）。返回登记记录供命令级会话校验。
pub(crate) fn content_session_record(
    state: &AppState,
    webview: &tauri::Webview,
) -> Result<Option<crate::core::content_session::ContentSessionRecord>, AppError> {
    let label = webview.label();
    if crate::core::content_session::ContentSurfaceRole::from_label(label).is_none() {
        return Ok(None);
    }
    let record = state
        .content_sessions
        .get(label)
        .ok_or(AppError::InvalidSession)?;
    // R9-a：URL 获取失败必须拒绝 —— 与标题桥同一规则，不得跳过 origin 检查。
    let url = webview
        .url()
        .map_err(|_| AppError::InvalidSession)?
        .to_string();
    if url != "about:blank" {
        let current = crate::core::content_session::origin_of_url(&url)
            .ok_or(AppError::InvalidSession)?;
        if current != record.origin {
            return Err(AppError::InvalidSession);
        }
    }
    Ok(Some(record))
}

/// R10（Codex 返修）：payload 内 item 身份校验 —— invoke 通道与标题桥共用。
/// - `sourceItemId`（发送方声明）：必须等于登记 item；
/// - `itemId`：默认也必须等于登记 item；唯一例外是
///   `html_edit_conversion_result` 的结果 item —— 前端把
///   `write_editable_html_copy` 的响应合入回报，此时 itemId 是新副本 item
///   而非源 item。副本归属不由前端自证：必须通过服务端校验
///   「该 item 确为登记 item 的 `.nutbook-editable.html` 副本」才放行，
///   不接受任意目的 item。
pub(crate) fn payload_items_authorized(
    state: &AppState,
    record: &crate::core::content_session::ContentSessionRecord,
    payload: &Value,
) -> Result<(), AppError> {
    use crate::core::content_session::RuntimeKey;
    let message_type = payload.get("type").and_then(Value::as_str).unwrap_or("");
    // P2（Codex revision 32 §3）：外部阅读面没有 item 身份，任何自报 item 都
    // 按伪造处理 —— 不允许「外部会话自称某个 itemId」骗过数据库路径，也不
    // 允许把加入前的临时内容挂到某个正式条目上。
    let RuntimeKey::Item(registered_item_id) = &record.key else {
        if payload.get("sourceItemId").and_then(Value::as_i64).is_some()
            || payload.get("itemId").and_then(Value::as_i64).is_some()
        {
            return Err(AppError::InvalidSession);
        }
        return Ok(());
    };
    if let Some(source) = payload.get("sourceItemId").and_then(Value::as_i64) {
        if source != *registered_item_id {
            return Err(AppError::InvalidSession);
        }
    }
    if let Some(item_id) = payload.get("itemId").and_then(Value::as_i64) {
        if item_id != *registered_item_id {
            let copy_ok = message_type == "html_edit_conversion_result"
                && item_is_editable_copy_of(state, *registered_item_id, item_id).unwrap_or(false);
            if !copy_ok {
                return Err(AppError::InvalidSession);
            }
        }
    }
    Ok(())
}

/// R10：服务端校验 `result_item_id` 是否为 `source_item_id` 的可编辑副本。
/// 目标推导与 `write_editable_html_copy` 保持同一规则：
/// `{源文件 stem}.nutbook-editable.html`，与源同目录、同 library。
pub(crate) fn item_is_editable_copy_of(
    state: &AppState,
    source_item_id: i64,
    result_item_id: i64,
) -> Result<bool, AppError> {
    let source = state.get_item_detail(source_item_id)?;
    if source.summary.file_type != "html" {
        return Ok(false);
    }
    let source_path = std::path::PathBuf::from(&source.summary.file_path);
    let expected = crate::commands::html_edit::editable_copy_path(&source_path)
        .ok_or(AppError::InvalidParams)?;
    let Ok(expected_canonical) = expected.canonicalize() else {
        // 预期副本路径不存在 → result 不可能是合法副本。
        return Ok(false);
    };
    let result = state.get_item_detail(result_item_id)?;
    if result.summary.file_type != "html" {
        return Ok(false);
    }
    let result_canonical = std::path::PathBuf::from(&result.summary.file_path)
        .canonicalize()
        .map_err(|_| AppError::ItemNotFound)?;
    Ok(result_canonical == expected_canonical)
}

/// R9-c（Codex 返修）：view-state 回报的完整入口裁决，invoke 通道与标题桥
/// 共用。两段缺一不可：
/// - item 归属（payload_items_authorized）：伪造他人 itemId 的回报拒绝；
/// - surface 身份（view_state_surface_matches）：payload.surfaceToken 必须
///   等于发送方登记的 surface token —— 旧 surface（换代后旧 token）、未注入
///   view-state 脚本的 surface 与伪造他人 token（token 为宿主顺序分配、可
///   被猜测，不构成凭证，必须与发送方身份绑定）全部拒绝。
pub(crate) fn view_state_payload_authorized(
    state: &AppState,
    record: &crate::core::content_session::ContentSessionRecord,
    payload: &Value,
) -> Result<(), AppError> {
    payload_items_authorized(state, record, payload)?;
    if !crate::core::content_session::view_state_surface_matches(record, payload) {
        return Err(AppError::InvalidSession);
    }
    Ok(())
}

#[tauri::command]
pub fn html_edit_runtime_message_command(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    payload: Value,
) -> Result<bool, AppError> {
    let message_type = payload.get("type").and_then(Value::as_str).unwrap_or("");
    let runtime_session_id = payload
        .get("runtimeSessionId")
        .and_then(Value::as_str)
        .unwrap_or("");
    let generation = payload
        .get("generation")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if !message_type.starts_with("html_edit_") || runtime_session_id.is_empty() {
        return Err(AppError::InvalidParams);
    }
    // R9：内容面按会话登记 + 角色类型分权裁决；可信面（record = None）放行。
    if let Some(record) = content_session_record(&state, &webview)? {
        use crate::core::content_session::RuntimeKey;
        payload_items_authorized(&state, &record, &payload)?;
        // P2（Codex revision 32 §4）：外部阅读面没有 item，也就没有 HTML 编辑
        // lease —— 加入本身不升级阅读权限。lease 只在 Item 身份下查询。
        let lease = match &record.key {
            RuntimeKey::Item(item_id) => state.html_edit_session_lease_matches(
                *item_id,
                runtime_session_id,
                generation,
            )?,
            RuntimeKey::External(_) => false,
        };
        crate::core::content_session::verify_bridge_message(
            Some(&record),
            None, // origin 已在 content_session_record 中复核
            record.key.item_id(),
            runtime_session_id,
            generation,
            message_type,
            if lease { Some((runtime_session_id, generation)) } else { None },
        )
        .map_err(|_| AppError::InvalidSession)?;
    }
    let main_webview = app.get_webview("main").ok_or(AppError::InternalError)?;
    let payload_json = serde_json::to_string(&payload).map_err(|_| AppError::InternalError)?;
    main_webview
        .eval(&format!(
            "window.__NUTBOOK_HANDLE_HTML_EDIT_RUNTIME_MESSAGE__?.({payload_json});"
        ))
        .map_err(|_| AppError::InternalError)?;
    log_html_edit_debug("runtime-ipc-forward", crate::core::html_runtime::html_edit_debug_payload_fields(&payload));
    Ok(true)
}

#[tauri::command]
pub fn html_runtime_view_state_command(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    payload: Value,
) -> Result<bool, AppError> {
    // R9：view-state 桥同样过会话登记 + origin 复核；R9-c：item 归属与
    // surface 身份与标题桥共用同一裁决。
    if let Some(record) = content_session_record(&state, &webview)? {
        view_state_payload_authorized(&state, &record, &payload)?;
    }
    forward_html_runtime_view_state(&app, &payload)
}

#[tauri::command]
pub async fn attach_markdown_controls_overlay_command(
    app: tauri::AppHandle,
    window: tauri::Window,
    state: tauri::State<'_, AppState>,
    payload: AttachHtmlRuntimeControlsOverlayRequest,
) -> Result<bool, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "html" && item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }
    attach_controls_overlay(
        &app,
        &window,
        payload.item_id,
        payload.bounds,
        payload.is_favorite,
        payload.is_fullscreen,
        payload.is_editing,
        payload.is_primary_busy,
        payload.custom_tag,
        payload.available_tags,
        payload.skill_tag,
        payload.type_tag,
        payload.custom_tags,
        payload.source_badges,
        item.summary.file_name.clone(),
        payload.language,
        payload.toolbar,
    )?;
    Ok(true)
}

#[tauri::command]
pub fn close_html_window(
    app: tauri::AppHandle,
    payload: CloseHtmlWindowRequest,
) -> Result<bool, AppError> {
    close_html_runtime_window(&app, payload.item_id)
}

#[tauri::command]
pub fn close_markdown_overlay_command(
    app: tauri::AppHandle,
    payload: CloseHtmlWindowRequest,
) -> Result<bool, AppError> {
    close_html_runtime_window(&app, payload.item_id)
}

#[tauri::command]
pub fn set_window_fullscreen_command(
    window: tauri::Window,
    fullscreen: bool,
) -> Result<bool, AppError> {
    crate::core::html_runtime::set_html_view_fullscreen(&window, fullscreen)?;
    Ok(true)
}

#[tauri::command]
pub fn is_window_minimized_command(window: tauri::Window) -> Result<bool, AppError> {
    window.is_minimized().map_err(|_| AppError::InternalError)
}

#[tauri::command]
pub fn dispatch_html_runtime_shortcut_command(
    app: tauri::AppHandle,
    payload: DispatchHtmlRuntimeShortcutRequest,
) -> Result<bool, AppError> {
    dispatch_html_runtime_shortcut(&app, payload.item_id, &payload.key)
}

#[tauri::command]
pub fn focus_html_runtime_host_command(
    app: tauri::AppHandle,
    payload: FocusHtmlRuntimeHostRequest,
) -> Result<bool, AppError> {
    focus_html_runtime_host(&app, payload.item_id, payload.host_fullscreen)
}

#[tauri::command]
pub fn focus_main_webview_command(
    app: tauri::AppHandle,
) -> Result<bool, AppError> {
    focus_main_webview(&app)
}

pub(crate) fn save_markdown_content_impl(
    state: &AppState,
    payload: SaveMarkdownContentRequest,
) -> Result<SaveMarkdownContentResponse, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }

    let current_raw = std::fs::read_to_string(&item.summary.file_path).map_err(|_| AppError::IoError)?;
    let current_hash = content_hash(&current_raw);
    if current_hash != payload.expected_file_hash {
        return Err(AppError::EditConflict);
    }

    if let Some(expected_modified_at) = payload.expected_modified_at.as_deref() {
        if expected_modified_at != item.summary.modified_at {
            return Err(AppError::EditConflict);
        }
    }

    let history=state.document_history()?;
    let root=state.authorization_root_for_item(&item)?;
    let commit=history.save_markdown(std::path::Path::new(&item.summary.file_path),&root,&payload.expected_file_hash,payload.content.as_bytes(),None)?;
    // The acknowledged bytes are durable; a later read/index failure must not
    // be misreported as an unsaved file.
    let written_raw = payload.content;
    let new_hash = content_hash(&written_raw);
    let rendered_html = render_markdown_as_html_for_file(&written_raw, &item.summary.file_name);
    let summary = markdown_summary(&written_raw);
    let modified_at = std::fs::metadata(&item.summary.file_path)
        .ok()
        .and_then(|metadata| file_modified_at_string(&metadata).ok())
        .unwrap_or_else(|| item.summary.modified_at.clone());

    let index_synchronized=state.update_markdown_item_content(
        payload.item_id,
        &summary,
        &modified_at,
        &new_hash,
        &written_raw,
        &written_raw,
        &rendered_html,
    ).is_ok();
    if !index_synchronized {
        // Missing mtime deliberately takes the existing reconciliation-marker
        // branch; it must replay actual body/index content on restart.
        state.database.sync_item_revision_after_durable_save(payload.item_id,&item.summary.file_path,&new_hash,None,written_raw.len() as i64);
    }
    let history_index_synchronized=state.synchronize_history_index(&commit.document_id);
    let version_incomplete=history.document(&commit.document_id).ok().and_then(|h|h.versions.last().cloned()).is_some_and(|v|v.snapshot.dependencies.values().any(|d|!matches!(d,crate::core::document_versions::Dependency::Captured{..})));
    Ok(SaveMarkdownContentResponse {
        item_id: payload.item_id,
        modified_at,
        file_hash: Some(new_hash),
        summary: Some(summary),
        rendered_html: Some(rendered_html),
        saved: true,
        index_synchronized:index_synchronized&&history_index_synchronized&&!commit.pending_finalize,
        version_incomplete,
    })
}

#[tauri::command]
pub fn save_markdown_content(
    state: tauri::State<'_, AppState>,
    payload: SaveMarkdownContentRequest,
) -> Result<SaveMarkdownContentResponse, AppError> {
    save_markdown_content_impl(&state, payload)
}

#[tauri::command]
pub fn export_markdown_file(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: ExportMarkdownRequest,
) -> Result<bool, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }

    // The UI has converged/saved its draft. Disk is authoritative; never
    // silently export stale cached source_text or an empty read fallback.
    let source = Path::new(&item.summary.file_path);
    let content = fs::read_to_string(source).map_err(|_| AppError::IoError)?;
    let default_name = markdown_export_default_file_name(
        &DocumentTitle::parse(&content, &item.summary.file_name).display_text,
        &item.summary.file_name,
    );
    let Some(target) = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("Markdown", &["md", "markdown"])
        .save_file() else { return Ok(false); };
    desktop_notifications::offer_for_task(&app);
    let result = (|| {
        let expected = match fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
                Some(crate::core::document_versions::digest(&fs::read(&target).map_err(|_| AppError::IoError)?))
            }
            Ok(_) => return Err(AppError::InvalidParams),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return Err(AppError::IoError),
        };
        // A picker may remain open while another process edits the source. In
        // particular selecting that same source must never overwrite newer bytes.
        if fs::read(source).map_err(|_| AppError::IoError)? != content.as_bytes() {
            return Err(AppError::EditConflict);
        }
        let commit=crate::core::markdown_save_as::publish(
            state.document_history()?.as_ref(), source, &content, &target, expected.as_deref(),
        )?;
        state.synchronize_history_index(&commit.document_id);
        Ok(true)
    })();
    desktop_notifications::record_export(
        &app, Task::Markdown, &uuid::Uuid::new_v4().to_string(), &item.summary.file_name, &result,
        |_| (vec![target], &[]),
    );
    result
}

fn markdown_export_default_file_name(title: &str, fallback_file_name: &str) -> String {
    let fallback_path = std::path::Path::new(fallback_file_name);
    let extension = fallback_path
        .extension()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("md");
    let mut stem: String = title
        .chars()
        .map(|value| match value {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            value if value.is_control() => '_',
            value => value,
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string();
    if stem.is_empty() {
        stem = fallback_path
            .file_stem()
            .and_then(|value| value.to_str())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("Markdown")
            .to_string();
    }
    format!("{stem}.{extension}")
}

// The Agent selects a bounded preset. It cannot supply CSS or alter the document.
fn apply_export_spacing(output: &mut MarkdownHtmlExportOutput, spacing: crate::models::ExportSpacing, pdf: bool) {
    use crate::models::ExportSpacing::*;
    let (leading, gap) = match (spacing, pdf) {
        (Original, _) => return,
        (Compact, true) => ("1.45", "0.55em"),
        (Relaxed, true) => ("1.85", "1.15em"),
        (Compact, false) => ("1.32", "0.45em"),
        (Relaxed, false) => ("1.62", "1.05em"),
    };
    let scope = if pdf { "main.page article" } else { ".deck .slide .slide-content" };
    let style = format!("<style data-export-spacing>{scope} :is(p,li) {{ line-height: {leading}; }} {scope} > :is(p,ul,ol,blockquote):not(:last-child) {{ margin-bottom: {gap}; }}</style>");
    output.html = inject_before_head_end(&output.html, &style);
}

fn render_export_deck(input: MarkdownHtmlExportInput, req: &ExportMarkdownHtmlRequest) -> Result<MarkdownHtmlExportOutput, AppError> {
    let mut output = render_paginated_presentation(input, presentation_preferences(req.preferences.as_ref())?, &req.page_breaks)?;
    apply_export_spacing(&mut output, req.spacing, false);
    Ok(output)
}

fn render_markdown_html(
    state: &AppState,
    payload: &ExportMarkdownHtmlRequest,
    template_html: String,
) -> Result<MarkdownHtmlExportOutput, AppError> {
    if !matches!(
        payload.template.as_str(),
        READING_TEMPLATE | READING_LIGHT_TEMPLATE | READING_DARK_TEMPLATE | PRESENTATION_LIGHT_TEMPLATE | PRESENTATION_DARK_TEMPLATE
    ) {
        return Err(AppError::InvalidParams);
    }
    let input = markdown_export_input(state, payload.item_id, &payload.expected_file_hash,
        payload.expected_modified_at.as_deref(), template_html, export_preferences(payload.preferences.as_ref()))?;
    if matches!(payload.template.as_str(), PRESENTATION_LIGHT_TEMPLATE | PRESENTATION_DARK_TEMPLATE) {
        render_export_deck(input, payload)
    } else {
        render_reading_html(input)
    }
}

fn render_markdown_pdf(
    state: &AppState,
    payload: &ExportMarkdownPdfRequest,
    template_html: String,
) -> Result<MarkdownHtmlExportOutput, AppError> {
    if !matches!(payload.template.as_str(), PDF_DOCUMENT_TEMPLATE | PDF_REPORT_TEMPLATE) {
        return Err(AppError::InvalidParams);
    }

    let input = markdown_export_input(
        state,
        payload.item_id,
        &payload.expected_file_hash,
        payload.expected_modified_at.as_deref(),
        template_html,
        pdf_markdown_preferences(payload),
    )?;
    let pdf_markdown = input.markdown.clone();
    let pdf_title = pdf_cover_title(&pdf_markdown, &input.title);
    let is_report = payload.template == PDF_REPORT_TEMPLATE;
    let rendered = render_reading_html(input)?;

    let mut html = decorate_pdf_html(&rendered.html, payload, is_report, &pdf_title, &pdf_markdown);
    if !payload.page_breaks.is_empty() {
        if payload.page_breaks.len() > 128 || payload.page_breaks.iter().any(|n| !(2..=2000).contains(n)) {
            return Err(AppError::InvalidParams);
        }
        let selectors = payload.page_breaks.iter().map(|id| format!("main.page article > :nth-child({id})")).collect::<Vec<_>>().join(",");
        html = inject_before_head_end(&html, &format!("<style>@media print {{ {selectors} {{ break-before: page; }} }}</style>"));
    }
    let mut output = MarkdownHtmlExportOutput { html, ..rendered };
    apply_export_spacing(&mut output, payload.spacing, true);
    Ok(output)
}

#[derive(serde::Deserialize)]
#[serde(tag = "format", content = "request", rename_all = "lowercase")]
pub enum MarkdownExportPreview {
    Html(ExportMarkdownHtmlRequest),
    Pdf(ExportMarkdownPdfRequest),
    Image(ExportMarkdownLongImageRequest),
}

#[tauri::command]
pub async fn paginate_markdown_export(
    state: tauri::State<'_, AppState>, provider: String, key: String, packet: Value,
) -> Result<crate::core::nuts::agent::layout::Advice, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move ||
        crate::core::nuts::agent::layout::paginate(&dir, &provider, &key, packet)
    ).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn preview_markdown_export(
    app: tauri::AppHandle, payload: MarkdownExportPreview,
) -> Result<Value, AppError> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut blocks = vec![];
        let template = |name: &str| markdown_export_template(&app, name);
        let html = match payload {
            MarkdownExportPreview::Html(req) => {
                if matches!(req.template.as_str(), PRESENTATION_LIGHT_TEMPLATE | PRESENTATION_DARK_TEMPLATE) {
                    let input = markdown_export_input(state.inner(), req.item_id, &req.expected_file_hash,
                        req.expected_modified_at.as_deref(), template(&req.template), export_preferences(req.preferences.as_ref()))?;
                    blocks = crate::core::markdown_export::slide_layout_blocks(&input.markdown, &input.title);
                    render_export_deck(input, &req)?.html
                } else {
                    render_markdown_html(&state, &req, template(&req.template))?.html
                }
            }
            MarkdownExportPreview::Pdf(req) =>
                render_markdown_pdf(&state, &req, template(READING_LIGHT_TEMPLATE))?.html,
            MarkdownExportPreview::Image(req) => {
                let theme = match req.template.as_str() {
                    LONG_IMAGE_LIGHT_TEMPLATE => READING_LIGHT_TEMPLATE,
                    LONG_IMAGE_DARK_TEMPLATE => READING_DARK_TEMPLATE,
                    _ => return Err(AppError::InvalidParams),
                };
                let input = markdown_export_input(state.inner(), req.item_id, &req.expected_file_hash,
                    req.expected_modified_at.as_deref(), template(theme), MarkdownHtmlExportPreferences {
                        embed_images: true, code_copy: false, outline: false, width: ReadingWidth::Wide,
                    })?;
                render_long_image_html(input, normalize_long_image_width(req.preferences.width))?.html
            }
        };
        Ok(serde_json::json!({"html":html,"blocks":blocks}))
    }).await.map_err(|_| AppError::IoError)?
}

fn render_long_image_html(mut input: MarkdownHtmlExportInput, width: i32) -> Result<MarkdownHtmlExportOutput, AppError> {
    input.title = pdf_cover_title(&input.markdown, &input.title);
    input.markdown = remove_first_markdown_h1(&input.markdown);
    let rendered = render_reading_html(input)?;
    let html = decorate_long_image_html(&rendered.html, width);
    Ok(MarkdownHtmlExportOutput { html, ..rendered })
}

fn export_markdown_html_to_path(
    state: &AppState,
    payload: ExportMarkdownHtmlRequest,
    target: &Path,
    template_html: String,
) -> Result<ExportMarkdownHtmlResponse, AppError> {
    let rendered = render_markdown_html(state, &payload, template_html)?;
    let MarkdownHtmlExportOutput { html, warnings, diagnostics, .. } = rendered;
    std::fs::write(target, html).map_err(|_| AppError::IoError)?;
    Ok(ExportMarkdownHtmlResponse {
        diagnostics,
        item_id: payload.item_id,
        target_path: target.to_string_lossy().to_string(),
        warnings,
        exported: true,
    })
}

fn export_markdown_pdf_to_path(
    state: &AppState,
    payload: ExportMarkdownPdfRequest,
    target: &Path,
    template_html: String,
    chromium_path: Option<PathBuf>,
) -> Result<ExportMarkdownPdfResponse, AppError> {
    let Some(chromium_path) = chromium_path else {
        return Err(AppError::ExportEngineUnavailable);
    };
    let rendered = render_markdown_pdf(state, &payload, template_html)?;
    let html = rendered.html;
    // Chromium may return before producing its output. Render into a new path
    // on the destination volume so an existing PDF cannot count as this result.
    let parent = target.parent().ok_or(AppError::InvalidParams)?;
    let staging = tempfile::Builder::new()
        .prefix(".nutbook-pdf-")
        .tempdir_in(parent)
        .map_err(|_| AppError::IoError)?;
    let staged_pdf = staging.path().join("output.pdf");
    let temp_html = write_temp_export_html(&html)?;
    let result = file_url(&temp_html).and_then(|url| {
        export_pdf_with_chromium(ChromiumPdfInput {
            chromium_path,
            url,
            output_path: staged_pdf.clone(),
            landscape: payload.template == PDF_REPORT_TEMPLATE,
        }).map_err(|_| AppError::ThumbnailGenerationFailed)
    });
    let _ = fs::remove_file(temp_html);
    result?;
    fs::rename(&staged_pdf, target).map_err(|_| AppError::IoError)?;

    Ok(ExportMarkdownPdfResponse {
        item_id: payload.item_id,
        target_path: target.to_string_lossy().to_string(),
        warnings: rendered.warnings,
        exported: true,
    })
}

fn export_markdown_long_image_to_path(
    repository: &impl ItemRepository,
    payload: ExportMarkdownLongImageRequest,
    target: &Path,
    template_html: String,
    chromium_path: Option<PathBuf>,
) -> Result<ExportMarkdownLongImageResponse, AppError> {
    if !matches!(payload.template.as_str(), LONG_IMAGE_LIGHT_TEMPLATE | LONG_IMAGE_DARK_TEMPLATE) {
        return Err(AppError::InvalidParams);
    }
    let width = normalize_long_image_width(payload.preferences.width);
    let input = markdown_export_input(
        repository,
        payload.item_id,
        &payload.expected_file_hash,
        payload.expected_modified_at.as_deref(),
        template_html,
        MarkdownHtmlExportPreferences {
            embed_images: true,
            code_copy: false,
            outline: false,
            width: ReadingWidth::Wide,
        },
    )?;
    let estimated_height = estimate_long_image_height(&input.markdown, width);
    if long_image_requires_split(estimated_height, payload.preferences.quality == "high") {
        return Err(AppError::ExportLongImageTooTall);
    }
    let Some(chromium_path) = chromium_path else {
        return Err(AppError::ExportEngineUnavailable);
    };

    let rendered = render_long_image_html(input, width)?;
    let html = rendered.html;
    let temp_html = write_temp_export_html(&html)?;
    let temp_png = temp_export_path("png");
    let result = export_long_image_with_chromium(ChromiumLongImageInput {
        chromium_path,
        url: file_url(&temp_html)?,
        output_path: temp_png.clone(),
        width,
        height: estimated_height,
        high_quality: payload.preferences.quality == "high",
    });
    let _ = fs::remove_file(temp_html);
    if result.is_err() {
        let _ = fs::remove_file(&temp_png);
        return Err(AppError::ThumbnailGenerationFailed);
    }
    if let Err(error) = reject_unstable_long_image_output(&temp_png) {
        let _ = fs::remove_file(&temp_png);
        return Err(error);
    }
    if trim_long_image_bottom_whitespace(&temp_png).is_err() {
        let _ = fs::remove_file(&temp_png);
        return Err(AppError::ThumbnailGenerationFailed);
    }
    if fs::copy(&temp_png, target).is_err() {
        let _ = fs::remove_file(&temp_png);
        return Err(AppError::IoError);
    }
    let _ = fs::remove_file(temp_png);

    Ok(ExportMarkdownLongImageResponse {
        item_id: payload.item_id,
        target_path: target.to_string_lossy().to_string(),
        warnings: rendered.warnings,
        exported: true,
        part_count: None,
        output_paths: vec![target.to_path_buf()],
    })
}

fn export_markdown_long_image_split_to_path(
    repository: &impl ItemRepository,
    payload: ExportMarkdownLongImageRequest,
    target: &Path,
    template_html: String,
    chromium_path: Option<PathBuf>,
) -> Result<ExportMarkdownLongImageResponse, AppError> {
    if !matches!(payload.template.as_str(), LONG_IMAGE_LIGHT_TEMPLATE | LONG_IMAGE_DARK_TEMPLATE) {
        return Err(AppError::InvalidParams);
    }
    let width = normalize_long_image_width(payload.preferences.width);
    let input = markdown_export_input(
        repository,
        payload.item_id,
        &payload.expected_file_hash,
        payload.expected_modified_at.as_deref(),
        template_html,
        MarkdownHtmlExportPreferences {
            embed_images: true,
            code_copy: false,
            outline: false,
            width: ReadingWidth::Wide,
        },
    )?;
    let Some(chromium_path) = chromium_path else {
        return Err(AppError::ExportEngineUnavailable);
    };

    let mut input = input;
    let long_image_title = pdf_cover_title(&input.markdown, &input.title);
    input.title = long_image_title;
    input.markdown = remove_first_markdown_h1(&input.markdown);
    let rendered = render_reading_html(input)?;
    let high_quality = payload.preferences.quality == "high";
    let segment_height = long_image_split_segment_height(high_quality);
    let html = decorate_long_image_html(&rendered.html, width);
    let temp_html = write_temp_export_html(&html)?;
    let capture_height = long_image_split_capture_height(high_quality);
    let temp_png = temp_export_path("png");
    let result = export_long_image_with_chromium(ChromiumLongImageInput {
        chromium_path,
        url: file_url(&temp_html)?,
        output_path: temp_png.clone(),
        width,
        height: capture_height,
        high_quality,
    });
    let _ = fs::remove_file(temp_html);
    result.map_err(|_| AppError::ThumbnailGenerationFailed)?;

    let exported_paths = crop_long_image_split_parts(&temp_png, target, (segment_height * if high_quality { 2 } else { 1 }) as u32)
        .map_err(|_| AppError::ThumbnailGenerationFailed)?;
    let _ = fs::remove_file(temp_png);
    let exported_paths = finalize_long_image_split_parts(target, exported_paths)
        .map_err(|_| AppError::ThumbnailGenerationFailed)?;
    let part_count = exported_paths.len().max(1) as u32;

    Ok(ExportMarkdownLongImageResponse {
        item_id: payload.item_id,
        target_path: exported_paths
            .first()
            .unwrap_or(&target.to_path_buf())
            .to_string_lossy()
            .to_string(),
        warnings: rendered.warnings,
        exported: true,
        part_count: Some(part_count),
        output_paths: exported_paths,
    })
}

fn preflight_markdown_long_image(
    repository: &impl ItemRepository,
    payload: &ExportMarkdownLongImageRequest,
) -> Result<ExportMarkdownLongImagePreflightResponse, AppError> {
    if !matches!(payload.template.as_str(), LONG_IMAGE_LIGHT_TEMPLATE | LONG_IMAGE_DARK_TEMPLATE) {
        return Err(AppError::InvalidParams);
    }
    let item = repository.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }
    let raw = fs::read_to_string(&item.summary.file_path).map_err(|_| AppError::IoError)?;
    if content_hash(&raw) != payload.expected_file_hash {
        return Err(AppError::EditConflict);
    }
    if let Some(expected_modified_at) = payload.expected_modified_at.as_deref() {
        if expected_modified_at != item.summary.modified_at {
            return Err(AppError::EditConflict);
        }
    }
    let width = normalize_long_image_width(payload.preferences.width);
    let estimated_height = estimate_long_image_height(&raw, width);
    let requires_split = long_image_requires_split(estimated_height, payload.preferences.quality == "high");
    Ok(ExportMarkdownLongImagePreflightResponse {
        item_id: payload.item_id,
        estimated_height,
        max_height: long_image_split_segment_height(payload.preferences.quality == "high"),
        ok: !requires_split,
        requires_split,
    })
}

fn long_image_request_from_target(payload: &ExportMarkdownLongImageToPathRequest) -> Result<ExportMarkdownLongImageRequest, AppError> {
    if payload.target_path.trim().is_empty() {
        return Err(AppError::InvalidParams);
    }
    Ok(ExportMarkdownLongImageRequest {
        item_id: payload.item_id,
        template: payload.template.clone(),
        preferences: payload.preferences.clone(),
        expected_file_hash: payload.expected_file_hash.clone(),
        expected_modified_at: payload.expected_modified_at.clone(),
    })
}

fn export_markdown_long_image_to_selected_path(
    repository: &impl ItemRepository,
    payload: ExportMarkdownLongImageToPathRequest,
    template_html: String,
    chromium_path: Option<PathBuf>,
) -> Result<ExportMarkdownLongImageResponse, AppError> {
    let request = long_image_request_from_target(&payload)?;
    let target = PathBuf::from(payload.target_path);
    if payload.split.unwrap_or(false) {
        return export_markdown_long_image_split_to_path(repository, request, &target, template_html, chromium_path);
    }
    export_markdown_long_image_to_path(repository, request, &target, template_html, chromium_path)
}

fn markdown_export_input(
    repository: &impl ItemRepository,
    item_id: i64,
    expected_file_hash: &str,
    expected_modified_at: Option<&str>,
    template_html: String,
    preferences: MarkdownHtmlExportPreferences,
) -> Result<MarkdownHtmlExportInput, AppError> {
    let item = repository.get_item_detail(item_id)?;
    if item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }

    let raw = fs::read_to_string(&item.summary.file_path).map_err(|_| AppError::IoError)?;
    if content_hash(&raw) != expected_file_hash {
        return Err(AppError::EditConflict);
    }
    if let Some(expected_modified_at) = expected_modified_at {
        if expected_modified_at != item.summary.modified_at {
            return Err(AppError::EditConflict);
        }
    }

    Ok(MarkdownHtmlExportInput {
        title: item
            .summary
            .title
            .clone()
            .unwrap_or_else(|| item.summary.file_name.clone()),
        source_file: item.summary.file_name.clone(),
        source_path: PathBuf::from(&item.summary.file_path),
        markdown: raw,
        generated_at: format_export_modified_at(&item.summary.modified_at),
        template_html,
        preferences,
    })
}

fn pdf_markdown_preferences(payload: &ExportMarkdownPdfRequest) -> MarkdownHtmlExportPreferences {
    let width = match payload.preferences.margin.as_str() {
        "compact" => ReadingWidth::Compact,
        "wide" => ReadingWidth::Wide,
        _ => ReadingWidth::Standard,
    };
    MarkdownHtmlExportPreferences {
        embed_images: true,
        code_copy: false,
        outline: false,
        width,
    }
}

fn decorate_pdf_html(
    html: &str,
    payload: &ExportMarkdownPdfRequest,
    is_report: bool,
    title: &str,
    markdown: &str,
) -> String {
    let orientation = if is_report { "landscape" } else { "portrait" };
    let margin = match payload.preferences.margin.as_str() {
        "compact" => "10mm",
        "wide" => "24mm",
        _ => "16mm",
    };
    let page_number_style = if payload.preferences.page_numbers {
        r#"
    @page {
      @bottom-left {
        content: "by NUTBOOK";
        color: rgba(26,28,29,0.38);
        font: 10px Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
      }
      @bottom-right {
        content: counter(page);
        color: rgba(26,28,29,0.54);
        font: 10px Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
      }
    }
    @page pdf-cover {
      @bottom-left {
        content: "by NUTBOOK";
        color: rgba(26,28,29,0.38);
        font: 10px Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
      }
      @bottom-right { content: ""; }
    }"#
    } else {
        r#"
    @page {
      @bottom-left {
        content: "by NUTBOOK";
        color: rgba(26,28,29,0.38);
        font: 10px Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
      }
    }"#
    };
    let cover_class = if payload.preferences.cover_and_toc { " pdf-cover-toc" } else { " pdf-no-cover-toc" };
    let pdf_front_matter = if payload.preferences.cover_and_toc {
        format!("{}{}", render_pdf_cover(title), render_pdf_toc(markdown, is_report))
    } else {
        String::new()
    };
    let report_print_style = if is_report {
        r#"
      body.pdf-export { overflow: visible !important; }
      .deck-shell { width: 100% !important; height: auto !important; display: block !important; background: #fff !important; }
      .deck { width: 100% !important; height: auto !important; min-height: 0 !important; aspect-ratio: auto !important; overflow: visible !important; border: 0 !important; box-shadow: none !important; background: transparent !important; }
      .slide {
        position: relative !important;
        inset: auto !important;
        width: 100% !important;
        min-height: calc(100vh - 1px) !important;
        background: #fff !important;
        box-shadow: none !important;
        border: 0 !important;
        opacity: 1 !important;
        pointer-events: auto !important;
        transform: none !important;
        transition: none !important;
      }
      .slide.is-active { z-index: auto !important; }
      .presentation-controls { display: none !important; }
"#
    } else {
        ""
    };
    let css = format!(
        r#"<style>
    @page {{ size: A4 {orientation}; margin: {margin}; }}
    @media print {{
      html, body {{ background: #fff !important; }}
      body.pdf-export {{ color: #17191a; }}
      .page {{ margin: 0 !important; width: 100% !important; border: 0 !important; box-shadow: none !important; }}
      body.pdf-cover-toc main.page > header, main.page > footer, .deck-footer {{ display: none !important; }}
      .export-layout {{ display: block !important; }}
      .export-outline {{ display: none !important; }}
      table, pre, figure, img, blockquote, .table-frame, .code-frame, .figure-layout, .figure-media {{
        break-inside: avoid;
        page-break-inside: avoid;
      }}
      pre, pre code, .code-block, .code-block pre, .code-block code, .code-frame {{
        max-width: 100% !important;
        overflow: visible !important;
        white-space: pre-wrap !important;
        overflow-wrap: anywhere !important;
        word-break: break-word !important;
      }}
      tr, thead, tbody {{
        break-inside: avoid;
        page-break-inside: avoid;
      }}
      .deck {{ width: 100vw !important; height: 100vh !important; box-shadow: none !important; }}
      .slide {{ break-after: page; page-break-after: always; }}
      .slide:last-child {{ break-after: auto; page-break-after: auto; }}
      {report_print_style}
      .pdf-cover-page, .pdf-toc-page {{
        min-height: calc(100vh - 1px);
        break-after: page;
        page-break-after: always;
      }}
      .pdf-cover-page {{
        page: pdf-cover;
        display: flex;
        flex-direction: column;
        justify-content: center;
        align-items: center;
        text-align: center;
      }}
      .pdf-cover-page h1 {{
        max-width: 76%;
        margin: 0;
        color: #161819;
        font-size: 38px;
        line-height: 1.18;
        font-weight: 800;
      }}
      .pdf-toc-page {{
        padding-top: 18mm;
      }}
      .pdf-toc-page h2 {{
        margin: 0 0 14mm;
        color: #161819;
        font-size: 24px;
        line-height: 1.2;
      }}
      .pdf-toc-list {{
        display: grid;
        gap: 7px;
      }}
      .pdf-toc-entry {{
        display: grid;
        grid-template-columns: minmax(0, 1fr) 42px;
        gap: 12px;
        align-items: baseline;
        color: #1f2224;
        text-decoration: none;
        break-inside: avoid;
        page-break-inside: avoid;
      }}
      .pdf-toc-title {{
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
      }}
      .pdf-toc-page-number {{
        color: rgba(26,28,29,0.52);
        font-size: 10px;
        text-align: right;
      }}
      .pdf-toc-level-2 {{ padding-left: 10mm; }}
      .pdf-toc-level-3 {{ padding-left: 18mm; }}
      .pdf-toc-level-4, .pdf-toc-level-5, .pdf-toc-level-6 {{ padding-left: 26mm; }}
    }}
    body.pdf-export{cover_class} {{}}
    {page_number_style}
  </style>"#
    );
    let mut html = strip_pdf_template_chrome(html, !payload.preferences.cover_and_toc);
    if is_report && payload.preferences.cover_and_toc {
        html = remove_html_elements_by_class(&html, "slide cover");
    }
    let html = inject_before_head_end(&html, &css);
    let html = add_body_class(&html, &format!("pdf-export{}", cover_class));
    inject_after_body_start(&html, &pdf_front_matter)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PdfHeading {
    level: u8,
    title: String,
    id: String,
}

fn pdf_cover_title(markdown: &str, fallback: &str) -> String {
    pdf_headings(markdown)
        .into_iter()
        .find(|heading| heading.level == 1)
        .map(|heading| heading.title)
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| fallback.trim().to_string())
}

fn render_pdf_cover(title: &str) -> String {
    format!(
        r#"<section class="pdf-cover-page" aria-label="封面"><h1>{}</h1></section>"#,
        escape_pdf_html_text(title)
    )
}

fn render_pdf_toc(markdown: &str, is_report: bool) -> String {
    let headings = pdf_headings(markdown);
    let items = headings
        .into_iter()
        .enumerate()
        .map(|heading| {
            let (index, heading) = heading;
            let page_number = estimate_pdf_heading_page(markdown, &heading.title, index, is_report);
            format!(
                r##"<a class="pdf-toc-entry pdf-toc-level-{}" href="#{}"><span class="pdf-toc-title">{}</span><span class="pdf-toc-page-number">{}</span></a>"##,
                heading.level,
                escape_pdf_html_attr(&heading.id),
                escape_pdf_html_text(&heading.title),
                page_number
            )
        })
        .collect::<Vec<_>>();
    if items.is_empty() {
        return String::new();
    }
    format!(
        r#"<section class="pdf-toc-page" aria-label="目录"><h2>目录</h2><nav class="pdf-toc-list">{}</nav></section>"#,
        items.join("")
    )
}

fn estimate_pdf_heading_page(markdown: &str, heading_title: &str, heading_index: usize, is_report: bool) -> usize {
    let content_start_page = 3usize;
    let chars_per_page = if is_report { 900 } else { 1800 };
    let marker = format!("# {}", heading_title);
    let chars_before = markdown
        .find(&marker)
        .unwrap_or_else(|| {
            let line_count = markdown.lines().count().max(1);
            let rough_line = heading_index.saturating_mul(line_count / (heading_index + 2));
            markdown.lines().take(rough_line).map(|line| line.chars().count() + 1).sum()
        });
    content_start_page + (chars_before / chars_per_page)
}

fn pdf_headings(markdown: &str) -> Vec<PdfHeading> {
    let mut in_fence = false;
    markdown
        .lines()
        .filter_map(|line| {
            let trimmed_start = line.trim_start();
            if trimmed_start.starts_with("```") || trimmed_start.starts_with("~~~") {
                in_fence = !in_fence;
                return None;
            }
            if in_fence {
                return None;
            }
            markdown_heading_for_pdf(trimmed_start)
        })
        .map(|(level, title)| PdfHeading {
            level,
            id: pdf_heading_id(&title),
            title,
        })
        .collect()
}

fn markdown_heading_for_pdf(line: &str) -> Option<(u8, String)> {
    let hashes = line.chars().take_while(|ch| *ch == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = line.get(hashes..)?.trim_start();
    if rest.is_empty() || !line.chars().nth(hashes).is_some_and(char::is_whitespace) {
        return None;
    }
    let title = rest.trim_end_matches('#').trim();
    if title.is_empty() {
        return None;
    }
    Some((hashes as u8, strip_pdf_inline_markdown(title)))
}

fn strip_pdf_inline_markdown(value: &str) -> String {
    value
        .trim_matches(['*', '_', '`', '~'])
        .replace(['*', '_', '`', '~'], "")
        .trim()
        .to_string()
}

fn pdf_heading_id(title: &str) -> String {
    let mut id = String::new();
    let mut previous_dash = false;
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                id.push(lower);
            }
            previous_dash = false;
        } else if !previous_dash {
            id.push('-');
            previous_dash = true;
        }
    }
    let id = id.trim_matches('-');
    if id.is_empty() {
        "section".to_string()
    } else {
        id.to_string()
    }
}

fn remove_first_markdown_h1(markdown: &str) -> String {
    let mut removed = false;
    let mut in_fence = false;
    let mut lines = Vec::new();
    for line in markdown.lines() {
        let trimmed_start = line.trim_start();
        if trimmed_start.starts_with("```") || trimmed_start.starts_with("~~~") {
            in_fence = !in_fence;
            lines.push(line);
            continue;
        }
        if !removed && !in_fence && matches!(markdown_heading_for_pdf(trimmed_start), Some((1, _))) {
            removed = true;
            continue;
        }
        lines.push(line);
    }
    lines.join("\n")
}

fn add_body_class(html: &str, class_name: &str) -> String {
    let Some(body_start) = html.find("<body") else {
        return html.to_string();
    };
    let Some(body_tag_end_offset) = html[body_start..].find('>') else {
        return html.to_string();
    };
    let body_tag_end = body_start + body_tag_end_offset;
    let body_tag = &html[body_start..=body_tag_end];
    let updated_tag = if let Some(class_start_offset) = body_tag.find("class=\"") {
        let class_value_start = class_start_offset + "class=\"".len();
        if let Some(class_end_offset) = body_tag[class_value_start..].find('"') {
            let class_end = class_value_start + class_end_offset;
            let existing = &body_tag[class_value_start..class_end];
            format!(
                "{}{} {}{}",
                &body_tag[..class_value_start],
                existing,
                class_name.trim(),
                &body_tag[class_end..]
            )
        } else {
            body_tag.to_string()
        }
    } else {
        format!("{} class=\"{}\"{}", &body_tag[..body_tag.len() - 1], class_name.trim(), ">")
    };
    format!("{}{}{}", &html[..body_start], updated_tag, &html[body_tag_end + 1..])
}

fn strip_pdf_template_chrome(html: &str, keep_header: bool) -> String {
    let mut cleaned = if keep_header {
        html.to_string()
    } else {
        remove_html_element_once(html, "header")
    };
    cleaned = remove_html_element_once(&cleaned, "footer");
    cleaned = remove_html_elements_by_class(&cleaned, "deck-footer");
    remove_html_elements_by_class(&cleaned, "presentation-controls")
}

fn remove_html_element_once(html: &str, tag: &str) -> String {
    let start_marker = format!("<{tag}");
    let end_marker = format!("</{tag}>");
    let Some(start) = html.find(&start_marker) else {
        return html.to_string();
    };
    let Some(open_end_offset) = html[start..].find('>') else {
        return html.to_string();
    };
    let content_start = start + open_end_offset + 1;
    let Some(end_offset) = html[content_start..].find(&end_marker) else {
        return html.to_string();
    };
    let end = content_start + end_offset + end_marker.len();
    format!("{}{}", &html[..start], &html[end..])
}

fn remove_html_elements_by_class(html: &str, class_name: &str) -> String {
    let mut output = html.to_string();
    let class_marker = format!("class=\"{class_name}");
    loop {
        let Some(class_pos) = output.find(&class_marker) else {
            break;
        };
        let Some(tag_start_offset) = output[..class_pos].rfind('<') else {
            break;
        };
        let tag_name_start = tag_start_offset + 1;
        let tag_name_end = output[tag_name_start..]
            .find(|ch: char| ch.is_whitespace() || ch == '>')
            .map(|offset| tag_name_start + offset)
            .unwrap_or(tag_name_start);
        if tag_name_end <= tag_name_start {
            break;
        }
        let tag_name = output[tag_name_start..tag_name_end].to_string();
        let removed_tail = remove_html_element_once(&output[tag_start_offset..], &tag_name);
        output = format!("{}{}", &output[..tag_start_offset], removed_tail);
    }
    output
}

fn inject_after_body_start(html: &str, injection: &str) -> String {
    let Some(body_start) = html.find("<body") else {
        return format!("{injection}{html}");
    };
    let Some(body_tag_end_offset) = html[body_start..].find('>') else {
        return format!("{injection}{html}");
    };
    let body_tag_end = body_start + body_tag_end_offset + 1;
    format!("{}{}{}", &html[..body_tag_end], injection, &html[body_tag_end..])
}

fn escape_pdf_html_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_pdf_html_attr(value: &str) -> String {
    escape_pdf_html_text(value).replace('"', "&quot;")
}

fn decorate_long_image_html(html: &str, width: i32) -> String {
    // Keep the same reading size on a phone regardless of output resolution.
    // 90% content width / (width / 23) gives about 21 CJK characters per line.
    let font_size = width as f64 / 23.0;
    let css = format!(
        r#"<style>
    html, body {{ width: {width}px; min-width: {width}px; overflow-x: hidden; }}
    body {{ font-size: {font_size:.4}px; line-height: 1.75; }}
    .page {{ width: 100% !important; min-height: 0 !important; margin: 0 !important;
      padding: 1.4em 1.15em !important; border: 0; border-radius: 0; box-shadow: none; }}
    .export-layout {{ display: block; }}
    .export-outline {{ display: none; }}
    header {{ font-size: 0.72em; margin-bottom: 2em; }}
    header h1 {{ font-size: 2em; margin-bottom: 0.65em; }}
    h1 {{ font-size: 1.65em; margin: 1.3em 0 0.65em; }}
    h2 {{ font-size: 1.3em; margin: 1.5em 0 0.7em; }}
    h3 {{ font-size: 1.15em; margin: 1.4em 0 0.65em; }}
    h4, h5, h6 {{ font-size: 1em; margin: 1.3em 0 0.65em; }}
    p, ul, ol, blockquote, pre, table {{ margin: 0 0 1.25em; }}
    ul, ol {{ padding-left: 1.5em; }}
    blockquote {{ padding: 0.65em 0.85em; }}
    pre {{ padding: 0.8em; white-space: pre-wrap; overflow-wrap: anywhere; }}
    th, td {{ min-width: 0; padding: 0.4em; overflow-wrap: anywhere; }}
    table {{ table-layout: fixed; font-size: 0.85em; }}
    img {{ border-radius: 0.25em; }}
    footer {{ font-size: 0.65em; margin-top: 2em; padding-top: 1em; gap: 0.583333em; }}
    footer .footer-logo {{ width: 6.166667em; height: auto; border-radius: 0; }}
  </style>"#
    );
    inject_before_head_end(html, &css)
}

#[cfg(test)]
fn decorate_long_image_segment_html(html: &str, width: i32, offset: i32) -> String {
    let css = format!(
        r#"<style>
    html, body {{
      width: {width}px;
      min-width: {width}px;
      overflow: hidden;
    }}
    body {{ background: #f9f9fb; }}
    .page {{
      width: calc({width}px - 80px) !important;
      margin: 40px auto !important;
      transform: translateY(-{offset}px);
      transform-origin: top center;
    }}
  </style>"#
    );
    inject_before_head_end(html, &css)
}

fn long_image_part_path(target: &Path, part_index: u32, part_count: u32) -> PathBuf {
    let stem = target
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("long-image");
    let extension = target.extension().and_then(|value| value.to_str()).unwrap_or("png");
    let file_name = format!("{stem}-{part_index:02}-of-{part_count:02}.{extension}");
    target.with_file_name(file_name)
}

fn inject_before_head_end(html: &str, injection: &str) -> String {
    html.replacen("</head>", &format!("{injection}\n</head>"), 1)
}

fn normalize_long_image_width(value: i32) -> i32 {
    match value {
        800 | 1080 | 1440 => value,
        _ => 1080,
    }
}

fn estimate_long_image_height(markdown: &str, width: i32) -> i32 {
    let line_chars = 20; // Matches the mobile long-image layout, independent of width.
    let mut text_chars = 0i32;
    let mut headings = 0i32;
    let mut code_lines = 0i32;
    let mut table_rows = 0i32;
    let mut images = 0i32;
    let mut paragraphs = 0i32;
    let mut in_fence = false;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            code_lines += 1;
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("![") {
            images += 1;
            continue;
        }
        if trimmed.starts_with('#') {
            headings += 1;
            continue;
        }
        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            table_rows += 1;
            continue;
        }
        paragraphs += 1;
        text_chars += ((trimmed.chars().count() as i32 + line_chars - 1) / line_chars) * line_chars;
    }
    let text_lines = (text_chars / line_chars).max(1) + paragraphs / 2;
    let content_height = 360
        + headings * 150
        + text_lines * 61
        + paragraphs * 44
        + code_lines * 61
        + table_rows * 75
        + images * 800;
    // Estimate at an 800px canvas, then scale with the typography. Keep the
    // over-limit value so preflight can offer splitting instead of clipping.
    ((content_height as f64 * 1.35 + 180.0) * width as f64 / 800.0)
        .ceil().max(720.0).min(i32::MAX as f64) as i32
}

fn long_image_requires_split(height: i32, high_quality: bool) -> bool {
    height > long_image_split_segment_height(high_quality)
}

fn long_image_split_segment_height(high_quality: bool) -> i32 {
    let scale = if high_quality { 2 } else { 1 };
    ((LONG_IMAGE_STABLE_MAX_HEIGHT - 200) / scale).max(720)
}

fn long_image_split_capture_height(high_quality: bool) -> i32 {
    let scale = if high_quality { 2 } else { 1 };
    (LONG_IMAGE_SPLIT_CAPTURE_MAX_HEIGHT / scale).max(720)
}

#[cfg(test)]
fn long_image_split_probe_plan(segment_height: i32) -> Vec<(i32, i32)> {
    (0..LONG_IMAGE_SPLIT_MAX_PARTS)
        .map(|index| (index * segment_height, segment_height))
        .collect()
}

fn reject_unstable_long_image_output(path: &Path) -> Result<(), AppError> {
    let (_, height) = png_dimensions(path).map_err(|_| AppError::ThumbnailGenerationFailed)?;
    if long_image_output_height_is_unstable(height) {
        let _ = fs::remove_file(path);
        return Err(AppError::ExportLongImageTooTall);
    }
    Ok(())
}

fn long_image_output_height_is_unstable(height: u32) -> bool {
    height >= LONG_IMAGE_STABLE_MAX_HEIGHT as u32
}

fn png_dimensions(path: &Path) -> Result<(u32, u32), String> {
    let bytes = fs::read(path).map_err(|error| format!("failed to read png: {error}"))?;
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let reader = decoder.read_info().map_err(|error| format!("failed to decode png: {error}"))?;
    let info = reader.info();
    Ok((info.width, info.height))
}

fn trim_long_image_bottom_whitespace(path: &Path) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|error| format!("failed to read png: {error}"))?;
    let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
    let mut reader = decoder.read_info().map_err(|error| format!("failed to decode png: {error}"))?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).map_err(|error| format!("failed to read png frame: {error}"))?;
    let data = &buffer[..info.buffer_size()];
    let channels = png_channels(info.color_type).ok_or_else(|| "unsupported png color type".to_string())?;
    let width = info.width as usize;
    let height = info.height as usize;
    if width == 0 || height == 0 {
        return Ok(());
    }
    let row_len = width * channels;
    let keep_height = meaningful_png_height(data, row_len, channels, width, height);
    if height.saturating_sub(keep_height) < 120 {
        return Ok(());
    }

    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, info.width, keep_height as u32);
        encoder.set_color(info.color_type);
        encoder.set_depth(info.bit_depth);
        let mut writer = encoder.write_header().map_err(|error| format!("failed to write png header: {error}"))?;
        writer
            .write_image_data(&data[..keep_height * row_len])
            .map_err(|error| format!("failed to write png data: {error}"))?;
    }
    fs::write(path, output).map_err(|error| format!("failed to write trimmed png: {error}"))?;
    Ok(())
}

fn crop_long_image_split_parts(source: &Path, target: &Path, max_part_height: u32) -> Result<Vec<PathBuf>, String> {
    if max_part_height == 0 {
        return Err("invalid long image split height".to_string());
    }
    let bytes = fs::read(source).map_err(|error| format!("failed to read png: {error}"))?;
    let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
    let mut reader = decoder.read_info().map_err(|error| format!("failed to decode png: {error}"))?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).map_err(|error| format!("failed to read png frame: {error}"))?;
    let data = &buffer[..info.buffer_size()];
    let channels = png_channels(info.color_type).ok_or_else(|| "unsupported png color type".to_string())?;
    let width = info.width as usize;
    let height = info.height as usize;
    if width == 0 || height == 0 {
        return Err("empty long image screenshot".to_string());
    }
    let row_len = width * channels;
    // Physical pixels: preserve ~83px top / 52px bottom at a 414px phone width.
    // Reserve this space before planning cuts so even HiDPI parts stay in budget.
    let top_padding = width / 5;
    let bottom_padding = width / 8;
    let content_budget = (max_part_height as usize).checked_sub(top_padding + bottom_padding)
        .filter(|height| *height > 0).ok_or("split height too small for safe margins")?;
    let crop_height = meaningful_png_height(data, row_len, channels, width, height).max(1);
    let mut paths = Vec::new();
    let mut ranges = Vec::new();
    let mut y_start = 0usize;
    while y_start < crop_height {
        let remaining = crop_height - y_start;
        let part_height = if remaining <= content_budget {
            remaining
        } else {
            smart_long_image_split_end(data, row_len, channels, width, y_start, content_budget)
                .saturating_sub(y_start)
                .clamp(1, content_budget)
        };
        ranges.push((y_start, part_height));
        y_start += part_height;
    }
    let part_count = ranges.len().max(1) as u32;
    for (index, (y_start, part_height)) in ranges.into_iter().enumerate() {
        let path = if part_count == 1 {
            target.to_path_buf()
        } else {
            long_image_part_path(target, index as u32 + 1, part_count)
        };
        let output_height = top_padding + part_height + bottom_padding;
        let background = &data[y_start * row_len..y_start * row_len + channels];
        let background_row = background.repeat(width);
        let mut part_data = Vec::with_capacity(output_height * row_len);
        for _ in 0..top_padding { part_data.extend_from_slice(&background_row); }
        let start = y_start * row_len;
        let end = start + part_height * row_len;
        part_data.extend_from_slice(&data[start..end]);
        for _ in 0..bottom_padding { part_data.extend_from_slice(&background_row); }
        let mut output = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut output, info.width, output_height as u32);
            encoder.set_color(info.color_type);
            encoder.set_depth(info.bit_depth);
            let mut writer = encoder.write_header().map_err(|error| format!("failed to write png header: {error}"))?;
            writer
                .write_image_data(&part_data)
                .map_err(|error| format!("failed to write png data: {error}"))?;
        }
        let _ = fs::remove_file(&path);
        fs::write(&path, output).map_err(|error| format!("failed to write split long image: {error}"))?;
        paths.push(path);
    }
    Ok(paths)
}

fn meaningful_png_height(data: &[u8], row_len: usize, channels: usize, width: usize, height: usize) -> usize {
    for y in (0..height).rev() {
        if row_has_visual_detail(data, row_len, channels, width, y) {
            return (y + 96).min(height);
        }
    }
    height
}

fn smart_long_image_split_end(
    data: &[u8],
    row_len: usize,
    channels: usize,
    width: usize,
    y_start: usize,
    max_part_height: usize,
) -> usize {
    let hard_end = y_start + max_part_height;
    let search_offset = if max_part_height > 3600 {
        max_part_height - 2400
    } else {
        max_part_height * 2 / 3
    };
    let search_floor = y_start + search_offset.clamp(1, max_part_height.saturating_sub(1));
    let min_band = (width / 100).max(2);
    let mut blank_run = 0usize;
    for y in (search_floor..hard_end).rev() {
        if row_is_soft_split_space(data, row_len, channels, width, y) {
            blank_run += 1;
            if blank_run >= min_band {
                let min_end = y_start + 720.min(max_part_height / 2).max(1);
                return (y + min_band / 2).clamp(min_end, hard_end);
            }
        } else {
            blank_run = 0;
        }
    }
    hard_end
}

fn row_is_soft_split_space(data: &[u8], row_len: usize, channels: usize, width: usize, y: usize) -> bool {
    // Compare against the page margin, including dark themes. A small glyph
    // must not be mistaken for an empty row by the thumbnail-detail sampler.
    let background = pixel_at(data, row_len, channels, y, 0);
    (0..width).all(|x| {
        let pixel = pixel_at(data, row_len, channels, y, x);
        (0..3).all(|channel| pixel[channel].abs_diff(background[channel]) <= 8)
    })
}

fn row_has_visual_detail(data: &[u8], row_len: usize, channels: usize, width: usize, y: usize) -> bool {
    let step = (width / 160).max(1);
    let mut dark_or_colored = 0usize;
    let mut samples = 0usize;
    for x in (0..width).step_by(step) {
        let pixel = pixel_at(data, row_len, channels, y, x);
        let max_channel = pixel[0].max(pixel[1]).max(pixel[2]);
        let min_channel = pixel[0].min(pixel[1]).min(pixel[2]);
        let luma = (pixel[0] as u16 * 30 + pixel[1] as u16 * 59 + pixel[2] as u16 * 11) / 100;
        if luma < 210 || max_channel.abs_diff(min_channel) > 28 {
            dark_or_colored += 1;
        }
        samples += 1;
    }
    dark_or_colored > samples / 28
}

fn finalize_long_image_split_parts(target: &Path, paths: Vec<PathBuf>) -> Result<Vec<PathBuf>, String> {
    let mut kept_paths = paths;
    while kept_paths
        .last()
        .map(|path| !png_has_meaningful_content(path).unwrap_or(true))
        .unwrap_or(false)
    {
        if let Some(path) = kept_paths.pop() {
            let _ = fs::remove_file(path);
        }
    }
    if kept_paths.is_empty() {
        return Err("long image split produced no visible content".to_string());
    }

    // crop_long_image_split_parts already trims the capture before adding safe
    // margins. Trimming again here would remove the last part's bottom margin.

    let final_count = kept_paths.len() as u32;
    let mut final_paths = Vec::with_capacity(kept_paths.len());
    for (index, current_path) in kept_paths.into_iter().enumerate() {
        let destination = if final_count == 1 {
            target.to_path_buf()
        } else {
            long_image_part_path(target, (index + 1) as u32, final_count)
        };
        if current_path != destination {
            let _ = fs::remove_file(&destination);
            fs::rename(&current_path, &destination)
                .map_err(|error| format!("failed to rename split long image part: {error}"))?;
        }
        final_paths.push(destination);
    }
    Ok(final_paths)
}

fn png_has_meaningful_content(path: &Path) -> Result<bool, String> {
    let bytes = fs::read(path).map_err(|error| format!("failed to read png: {error}"))?;
    let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
    let mut reader = decoder.read_info().map_err(|error| format!("failed to decode png: {error}"))?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).map_err(|error| format!("failed to read png frame: {error}"))?;
    let data = &buffer[..info.buffer_size()];
    let channels = png_channels(info.color_type).ok_or_else(|| "unsupported png color type".to_string())?;
    let width = info.width as usize;
    let height = info.height as usize;
    if width == 0 || height == 0 {
        return Ok(false);
    }
    let row_len = width * channels;
    let row_step = (height / 240).max(1);
    Ok((0..height)
        .step_by(row_step)
        .any(|y| row_has_visual_detail(data, row_len, channels, width, y)))
}

fn png_channels(color_type: png::ColorType) -> Option<usize> {
    match color_type {
        png::ColorType::Rgb => Some(3),
        png::ColorType::Rgba => Some(4),
        png::ColorType::Grayscale => Some(1),
        png::ColorType::GrayscaleAlpha => Some(2),
        png::ColorType::Indexed => None,
    }
}

fn pixel_at(data: &[u8], row_len: usize, channels: usize, y: usize, x: usize) -> [u8; 4] {
    let offset = y * row_len + x * channels;
    let mut pixel = [0, 0, 0, 255];
    for index in 0..channels.min(4) {
        pixel[index] = data.get(offset + index).copied().unwrap_or(0);
    }
    pixel
}

fn write_temp_export_html(html: &str) -> Result<PathBuf, AppError> {
    let path = temp_export_path("html");
    fs::write(&path, html).map_err(|_| AppError::IoError)?;
    Ok(path)
}

fn temp_export_path(extension: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("nutbook-markdown-export-{nanos}.{extension}"))
}

fn file_url(path: &Path) -> Result<String, AppError> {
    url::Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|_| AppError::InvalidParams)
}

fn markdown_export_template(app: &tauri::AppHandle, template: &str) -> String {
    let file_name = match template {
        PRESENTATION_DARK_TEMPLATE => "markdown-presentation-dark.html",
        PRESENTATION_LIGHT_TEMPLATE => "markdown-presentation-light.html",
        READING_DARK_TEMPLATE => "markdown-reading-dark.html",
        READING_LIGHT_TEMPLATE | READING_TEMPLATE => "markdown-reading-light.html",
        _ => "markdown-reading-light.html",
    };
    let resource_path = format!("resources/export-templates/{file_name}");
    let dev_path = format!("src-tauri/resources/export-templates/{file_name}");
    app.path()
        .resolve(&resource_path, BaseDirectory::Resource)
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .or_else(|| std::fs::read_to_string(dev_path).ok())
        .unwrap_or_else(|| match template {
            PRESENTATION_DARK_TEMPLATE => fallback_presentation_dark_template().to_string(),
            PRESENTATION_LIGHT_TEMPLATE => fallback_presentation_light_template().to_string(),
            READING_DARK_TEMPLATE => fallback_reading_dark_template().to_string(),
            READING_LIGHT_TEMPLATE | READING_TEMPLATE => fallback_reading_light_template().to_string(),
            _ => fallback_reading_light_template().to_string(),
        })
}

fn presentation_preferences(preferences: Option<&ExportMarkdownHtmlPreferences>) -> Result<PresentationHtmlExportPreferences, AppError> {
    let aspect_ratio = preferences
        .and_then(|value| value.aspect_ratio.clone())
        .unwrap_or_else(|| "16-9".to_string());
    let aspect_ratio = if aspect_ratio == "4-3" {
        "4-3".to_string()
    } else {
        "16-9".to_string()
    };
    let output_kind = match preferences.and_then(|value| value.output_kind.as_deref()) {
        Some(PRESENTATION_OUTPUT_STATIC) | None => PRESENTATION_OUTPUT_STATIC.to_string(),
        Some(PRESENTATION_OUTPUT_DYNAMIC) => PRESENTATION_OUTPUT_DYNAMIC.to_string(),
        Some("motion-editable") => "motion-editable".to_string(),
        Some(_) => return Err(AppError::InvalidParams),
    };
    let density = match preferences
        .and_then(|value| value.density.as_deref())
        .unwrap_or("balanced")
    {
        "master" | "concise" => PresentationDensity::Master,
        "report" | "detailed" => PresentationDensity::Report,
        _ => PresentationDensity::Balanced,
    };
    Ok(PresentationHtmlExportPreferences {
        aspect_ratio,
        density,
        output_kind,
    })
}

fn export_preferences(preferences: Option<&ExportMarkdownHtmlPreferences>) -> MarkdownHtmlExportPreferences {
    let Some(preferences) = preferences else {
        return MarkdownHtmlExportPreferences::default();
    };
    MarkdownHtmlExportPreferences {
        embed_images: preferences.embed_images,
        code_copy: preferences.code_copy,
        outline: preferences.outline,
        width: match preferences.width.as_str() {
            "compact" => ReadingWidth::Compact,
            "wide" => ReadingWidth::Wide,
            _ => ReadingWidth::Standard,
        },
    }
}

fn format_export_modified_at(modified_at: &str) -> String {
    let trimmed = modified_at.trim();
    if trimmed.is_empty() {
        return "修改时间未知".to_string();
    }
    trimmed.split_once('.').map(|(seconds, _)| seconds).unwrap_or(trimmed)
        .parse::<i64>().ok().and_then(|seconds| Local.timestamp_opt(seconds, 0).single())
        .map(|time| format!("修改时间：{}", time.format("%Y-%m-%d %H:%M")))
        .unwrap_or_else(|| format!("修改时间：{trimmed}"))
}

#[tauri::command]
pub fn export_markdown_html(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: ExportMarkdownHtmlRequest,
) -> Result<ExportMarkdownHtmlResponse, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }
    let target = rfd::FileDialog::new()
        .set_file_name(&default_markdown_html_file_name(&item.summary.file_name))
        .add_filter("HTML", &["html", "htm"])
        .save_file()
        .ok_or(AppError::ExportCancelled)?;
    let template_html = markdown_export_template(&app, &payload.template);
    let result = export_markdown_html_to_path(&state, payload, &target, template_html);
    desktop_notifications::record_export(
        &app, Task::Html, &uuid::Uuid::new_v4().to_string(), &item.summary.file_name, &result,
        |response| (vec![target], &response.warnings),
    );
    result
}

#[tauri::command]
pub async fn export_markdown_pdf(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: ExportMarkdownPdfRequest,
) -> Result<ExportMarkdownPdfResponse, AppError> {
    use tauri::Manager;

    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }

    let default_name = default_markdown_export_file_name(&item.summary.file_name, "pdf");
    let target = rfd::AsyncFileDialog::new()
        .set_file_name(&default_name)
        .add_filter("PDF", &["pdf"])
        .save_file()
        .await
        .ok_or(AppError::ExportCancelled)?
        .path().to_path_buf();

    let template = markdown_export_template(&app, READING_LIGHT_TEMPLATE);
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let operation_id = uuid::Uuid::new_v4().to_string();
        let result = export_markdown_pdf_to_path(
            &state, payload, &target, template, find_export_chromium_executable(),
        );
        desktop_notifications::record_export(
            &app, Task::Pdf, &operation_id, &item.summary.file_name, &result,
            |response| (vec![target], &response.warnings),
        );
        result
    })
    .await
    .map_err(|_| AppError::IoError)?
}

#[tauri::command]
pub fn preflight_markdown_long_image_export(
    state: tauri::State<'_, AppState>,
    payload: ExportMarkdownLongImageRequest,
) -> Result<ExportMarkdownLongImagePreflightResponse, AppError> {
    preflight_markdown_long_image(state.inner(), &payload)
}

#[tauri::command]
pub fn select_markdown_long_image_export_path(
    state: tauri::State<'_, AppState>,
    payload: SelectMarkdownLongImageExportPathRequest,
) -> Result<SelectMarkdownLongImageExportPathResponse, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }

    let default_name = default_markdown_export_file_name(&item.summary.file_name, "png");
    let target_path = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("PNG", &["png"])
        .save_file()
        .map(|path| path.to_string_lossy().to_string());

    Ok(SelectMarkdownLongImageExportPathResponse { target_path })
}

#[tauri::command]
pub async fn export_markdown_long_image_to_path_command(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: ExportMarkdownLongImageToPathRequest,
) -> Result<ExportMarkdownLongImageResponse, AppError> {
    let template = if payload.template == LONG_IMAGE_DARK_TEMPLATE {
        markdown_export_template(&app, READING_DARK_TEMPLATE)
    } else {
        markdown_export_template(&app, READING_LIGHT_TEMPLATE)
    };
    let item = state.get_item_detail(payload.item_id)?;
    let database = state.database.clone();
    let chromium_path = find_export_chromium_executable();
    tauri::async_runtime::spawn_blocking(move || {
        let result = export_markdown_long_image_to_selected_path(&database, payload, template, chromium_path);
        desktop_notifications::record_export(
            &app, Task::LongImage, &uuid::Uuid::new_v4().to_string(), &item.summary.file_name, &result,
            |response| (response.output_paths.clone(), &response.warnings),
        );
        result
    })
    .await
    .map_err(|_| AppError::InternalError)?
}

#[tauri::command]
pub async fn export_markdown_long_image(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: ExportMarkdownLongImageRequest,
) -> Result<ExportMarkdownLongImageResponse, AppError> {
    let item = state.get_item_detail(payload.item_id)?;
    if item.summary.file_type != "markdown" {
        return Err(AppError::UnsupportedFileType);
    }

    let default_name = default_markdown_export_file_name(&item.summary.file_name, "png");
    let target = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("PNG", &["png"])
        .save_file()
        .ok_or(AppError::InvalidParams)?;

    let template = if payload.template == LONG_IMAGE_DARK_TEMPLATE {
        markdown_export_template(&app, READING_DARK_TEMPLATE)
    } else {
        markdown_export_template(&app, READING_LIGHT_TEMPLATE)
    };
    let database = state.database.clone();
    let chromium_path = find_export_chromium_executable();
    tauri::async_runtime::spawn_blocking(move || {
        let result = export_markdown_long_image_to_path(&database, payload, &target, template, chromium_path);
        desktop_notifications::record_export(
            &app, Task::LongImage, &uuid::Uuid::new_v4().to_string(), &item.summary.file_name, &result,
            |response| (response.output_paths.clone(), &response.warnings),
        );
        result
    })
    .await
    .map_err(|_| AppError::InternalError)?
}

fn default_markdown_export_file_name(file_name: &str, extension: &str) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(file_name);
    format!("{stem}.{extension}")
}

const MARKDOWN_IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg"];

fn is_supported_markdown_image(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            let normalized = extension.to_ascii_lowercase();
            MARKDOWN_IMAGE_EXTENSIONS.contains(&normalized.as_str())
        })
        .unwrap_or(false)
}

/// 写进正文的图片引用：URI reference，文件名段恰好编码一次（W02-R1）。
fn markdown_relative_asset_path(file_name: &str) -> String {
    format!(
        "./assets/{}",
        crate::core::markdown_ref::encode_ref_segment(file_name)
    )
}

// ------------------------------------------------------------------
// W02-R2：预览资源的身份裁决
//
// 同步字符串比较无法判断卷/目录的真实大小写语义：普通 NTFS 目录里
// `Docs\assets` 与引用 `docs\assets` 是同一文件，而目录级 case-sensitive
// 目录里可能是两个不同文件。只有 canonicalize 之后的文件系统事实能裁决，
// 所以按 root **批量**解析一次（每次预览一次 IPC，不是每张图一次），
// 前端同步消费缓存。
// ------------------------------------------------------------------

const MAX_PREVIEW_RESOURCE_REFERENCES: usize = 4096;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvePreviewResourcesRequest {
    pub item_id: Option<i64>,
    pub session_id: Option<String>,
    pub generation: Option<u64>,
    #[serde(default)] pub references: Vec<String>,
    pub markdown: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResourceResolution {
    pub reference: String,
    pub relative_path: Option<String>,
    pub state: String,
}

#[tauri::command]
pub async fn resolve_preview_resources(
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    payload: ResolvePreviewResourcesRequest,
) -> Result<Vec<PreviewResourceResolution>, AppError> {
    if webview.label() != "main" { return Err(AppError::InvalidSession); }
    // Identity only; renderer cannot grant itself an authorization root.
    let (path, root) = match (payload.item_id, payload.session_id.as_deref()) {
        (Some(id), None) => {
            let item = state.get_item_detail(id)?;
            if item.summary.file_type != "markdown" { return Err(AppError::InvalidParams); }
            (PathBuf::from(&item.summary.file_path), state.authorization_root_for_item(&item)?)
        },
        (None, Some(id)) => {
            let session = state.external_sessions.get(id).ok_or(AppError::InvalidSession)?;
            if session.closed || Some(session.generation) != payload.generation || session.file_type != "markdown" {
                return Err(AppError::InvalidSession);
            }
            let path = PathBuf::from(&session.raw_path);
            let root = path.parent().ok_or(AppError::InvalidParams)?.to_path_buf();
            (path, root)
        },
        _ => return Err(AppError::InvalidParams),
    };
    let canonical = path.canonicalize().map_err(|_| AppError::InvalidParams)?;
    let base = canonical.parent().ok_or(AppError::InvalidParams)?.to_path_buf();
    let root = root.canonicalize().map_err(|_| AppError::InvalidParams)?;
    if !canonical.starts_with(&root) { return Err(AppError::InvalidParams); }
    let mut references = payload.references;
    if let Some(markdown) = payload.markdown {
        if markdown.len() > 8 * 1024 * 1024 { return Err(AppError::InvalidParams); }
        references.extend(crate::core::document_versions::image_references(&markdown));
    }
    references.sort(); references.dedup();
    let result = tauri::async_runtime::spawn_blocking(move || resolve_preview_resources_impl(&root, &base, references))
        .await.map_err(|_| AppError::InternalError)?;
    if let Some(id) = payload.session_id {
        let session = state.external_sessions.get(&id).ok_or(AppError::InvalidSession)?;
        if session.closed || Some(session.generation) != payload.generation { return Err(AppError::InvalidSession); }
    }
    result
}

pub fn resolve_preview_resources_impl(
    root: &std::path::Path, base: &std::path::Path, references: Vec<String>,
) -> Result<Vec<PreviewResourceResolution>, AppError> {
    if references.len() > MAX_PREVIEW_RESOURCE_REFERENCES || references.iter().any(|r| r.len() > 16 * 1024) {
        return Err(AppError::InvalidParams);
    }
    let canonical_root = root.canonicalize().map_err(|_| AppError::InvalidParams)?;
    let started = std::time::Instant::now();
    let mut resolutions = Vec::with_capacity(references.len());
    for reference in references {
        if started.elapsed() > std::time::Duration::from_secs(3) { return Err(AppError::PreviewLoadFailed); }
        let (relative_path, state) = match crate::core::markdown_ref::resolve_ref_within(&reference, base, &canonical_root) {
            crate::core::markdown_ref::RefResolution::Resolved { path, .. } => {
                let relative = path.strip_prefix(&canonical_root).map_err(|_| AppError::InvalidParams)?;
                (Some(relative.to_string_lossy().replace('\\', "/")), "resolved")
            },
            crate::core::markdown_ref::RefResolution::Missing => (None, "missing"),
            crate::core::markdown_ref::RefResolution::Outside => (None, "outside"),
            crate::core::markdown_ref::RefResolution::Ambiguous { .. } => (None, "ambiguous"),
        };
        resolutions.push(PreviewResourceResolution { reference, relative_path, state: state.into() });
    }
    Ok(resolutions)
}

fn markdown_asset_path_from_src(markdown_path: &std::path::Path, image_src: &str) -> Result<std::path::PathBuf, AppError> {
    // 引用是 URI reference：先切 fragment/query，再每段解码恰好一次（W02-R1）。
    // 解码出分隔符的段由 decode_relative_ref 直接拒绝，不会重建目录穿越。
    let src = crate::core::markdown_ref::decode_relative_ref(image_src)
        .ok_or(AppError::InvalidParams)?;

    let relative = std::path::Path::new(&src);
    let mut components = relative.components();
    match components.next() {
        Some(Component::CurDir) => match components.next() {
            Some(Component::Normal(segment)) if segment == "assets" => {}
            _ => return Err(AppError::InvalidParams),
        },
        Some(Component::Normal(segment)) if segment == "assets" => {}
        _ => return Err(AppError::InvalidParams),
    }

    let mut asset_relative = std::path::PathBuf::new();
    for component in components {
        match component {
            Component::Normal(segment) => asset_relative.push(segment),
            _ => return Err(AppError::InvalidParams),
        }
    }
    if asset_relative.as_os_str().is_empty() {
        return Err(AppError::InvalidParams);
    }

    let markdown_dir = markdown_path.parent().ok_or(AppError::InvalidParams)?;
    let assets_dir = markdown_dir.join("assets");
    // W02-R1 兼容：磁盘事实优先。历史文档的 `assets/report%23.png` 指的是磁盘上
    // 字面就叫 `report%23.png` 的文件；解码优先会静默换到 `report#.png`。
    // 两个候选都是真实文件且内容不同 → 显式失败，不猜。
    let asset_path = match crate::core::markdown_ref::resolve_ref_on_disk(image_src, markdown_dir) {
        crate::core::markdown_ref::RefResolution::Resolved { path, .. } => path,
        // 保持既有语义：引用合法但文件不存在时返回候选路径，由调用方 exists 判断。
        crate::core::markdown_ref::RefResolution::Missing => assets_dir.join(asset_relative),
        crate::core::markdown_ref::RefResolution::Outside => return Err(AppError::InvalidParams),
        crate::core::markdown_ref::RefResolution::Ambiguous {
            decoded_relative,
            literal_relative,
        } => {
            return Err(AppError::AmbiguousImageReference(format!(
                "{literal_relative} and {decoded_relative} are different files"
            )))
        }
    };
    if !is_supported_markdown_image(&asset_path) {
        return Err(AppError::UnsupportedFileType);
    }
    Ok(asset_path)
}

fn next_available_asset_path(assets_dir: &std::path::Path, source_path: &std::path::Path) -> Result<std::path::PathBuf, AppError> {
    let file_name = source_path
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .filter(|file_name| !file_name.trim().is_empty())
        .ok_or(AppError::InvalidParams)?;
    let first_candidate = assets_dir.join(file_name);
    if !first_candidate.exists() {
        return Ok(first_candidate);
    }

    if let (Ok(source), Ok(existing)) = (source_path.canonicalize(), first_candidate.canonicalize()) {
        if source == existing {
            return Ok(first_candidate);
        }
    }

    let stem = source_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.trim().is_empty())
        .unwrap_or("image");
    let extension = source_path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| format!(".{extension}"))
        .unwrap_or_default();

    for index in 2..10_000 {
        let candidate = assets_dir.join(format!("{stem}-{index}{extension}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }

    Err(AppError::IoError)
}

pub fn copy_markdown_image_asset_impl(
    payload: CopyMarkdownImageAssetRequest,
) -> Result<CopyMarkdownImageAssetResponse, AppError> {
    let markdown_path = std::path::PathBuf::from(payload.markdown_file_path);
    let source_path = std::path::PathBuf::from(payload.source_image_path);
    if !source_path.is_file() {
        return Err(AppError::InvalidParams);
    }
    if !is_supported_markdown_image(&source_path) {
        return Err(AppError::UnsupportedFileType);
    }

    let markdown_dir = markdown_path.parent().ok_or(AppError::InvalidParams)?;
    let assets_dir = markdown_dir.join("assets");
    std::fs::create_dir_all(&assets_dir).map_err(|_| AppError::IoError)?;

    let target_path = next_available_asset_path(&assets_dir, &source_path)?;
    let same_file = match (source_path.canonicalize(), target_path.canonicalize()) {
        (Ok(source), Ok(target)) => source == target,
        _ => false,
    };
    if !same_file {
        std::fs::copy(&source_path, &target_path).map_err(|_| AppError::IoError)?;
    }

    let file_name = target_path
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .ok_or(AppError::InvalidParams)?
        .to_string();

    Ok(CopyMarkdownImageAssetResponse {
        relative_path: markdown_relative_asset_path(&file_name),
        asset_path: target_path.to_string_lossy().to_string(),
        file_name,
    })
}

#[tauri::command]
pub fn copy_markdown_image_asset(
    payload: CopyMarkdownImageAssetRequest,
) -> Result<CopyMarkdownImageAssetResponse, AppError> {
    copy_markdown_image_asset_impl(payload)
}

pub fn delete_markdown_image_asset_impl(
    payload: DeleteMarkdownImageAssetRequest,
) -> Result<bool, AppError> {
    let markdown_path = std::path::PathBuf::from(payload.markdown_file_path);
    let asset_path = markdown_asset_path_from_src(&markdown_path, &payload.image_src)?;
    if !asset_path.exists() {
        return Ok(false);
    }
    if !asset_path.is_file() {
        return Err(AppError::InvalidParams);
    }
    std::fs::remove_file(&asset_path).map_err(|_| AppError::IoError)?;
    Ok(true)
}

#[tauri::command]
pub fn delete_markdown_image_asset(
    payload: DeleteMarkdownImageAssetRequest,
) -> Result<bool, AppError> {
    delete_markdown_image_asset_impl(payload)
}

// ------------------------------------------------------------------
// PR C / C2：Markdown 封面资源命令
//
// - copy_markdown_cover_asset：复制前完整校验（magic MIME / 扩展 / 字节 /
//   像素 / 4:3..2:1 / EXIF / SVG 安全）→ 复制到 assets/ → 注册 staged lease；
//   校验失败不留下半成品文件。
// - validate_markdown_cover_asset：已有正文本地图片设为封面时不重复 copy，
//   只校验 canonical path / 边界 / MIME / 尺寸 / 比例。
// - release_markdown_cover_lease：放弃/关闭/复制晚到时释放 staged lease，
//   只清理"本会话新建、磁盘 baseline 未引用、当前 draft 未引用"的文件。
// ------------------------------------------------------------------

fn cover_asset_validation_error(error: &crate::core::markdown_cover_assets::CoverReject) -> AppError {
    AppError::CoverAssetRejected(format!("{}: {}", error.kind, error.message))
}

/// 校验 Markdown 中本地 src 的 canonical 解析（越界/符号链接逃逸返回 None）。
fn resolve_markdown_local_src(
    markdown_file_path: &str,
    src: &str,
) -> Option<std::path::PathBuf> {
    let markdown_dir = std::path::Path::new(markdown_file_path).parent()?;
    crate::core::thumbnail::resolve_cover_asset_path(src, markdown_dir)
}

pub fn copy_markdown_cover_asset_impl(
    state: &AppState,
    payload: CopyMarkdownCoverAssetRequest,
) -> Result<CopyMarkdownCoverAssetResponse, AppError> {
    let markdown_path = std::path::PathBuf::from(&payload.markdown_file_path);
    let source_path = std::path::PathBuf::from(&payload.source_image_path);
    if !source_path.is_file() {
        return Err(AppError::InvalidParams);
    }

    // IPC 参数必须绑定到当前 item 的真实磁盘路径，不能信任 renderer 任意传入的
    // markdown_file_path 后向旁路目录创建 assets/。canonical 比较同时收敛 macOS
    // `/var` → `/private/var` 等别名。
    let indexed_markdown_path = std::path::PathBuf::from(
        state.get_item_detail(payload.item_id)?.summary.file_path,
    );
    let requested_markdown = markdown_path
        .canonicalize()
        .map_err(|_| AppError::InvalidParams)?;
    let indexed_markdown = indexed_markdown_path
        .canonicalize()
        .map_err(|_| AppError::InvalidParams)?;
    if requested_markdown != indexed_markdown {
        return Err(AppError::InvalidParams);
    }

    // 复制前完整校验：失败不产生任何半成品（不复制、不注册 lease、不写 transaction）。
    let validated_source =
        crate::core::markdown_cover_assets::validate_local_cover_asset(&source_path)
            .map_err(|error| cover_asset_validation_error(&error))?;

    let markdown_dir = markdown_path.parent().ok_or(AppError::InvalidParams)?;
    let assets_dir = markdown_dir.join("assets");
    std::fs::create_dir_all(&assets_dir).map_err(|_| AppError::IoError)?;

    let target_path = next_available_asset_path(&assets_dir, &source_path)?;
    let same_file = match (source_path.canonicalize(), target_path.canonicalize()) {
        (Ok(source), Ok(target)) => source == target,
        _ => false,
    };
    let created_staged_file = !same_file;
    let validated = if created_staged_file {
        if std::fs::copy(&source_path, &target_path).is_err() {
            let _ = std::fs::remove_file(&target_path);
            return Err(AppError::IoError);
        }
        // 以真正落盘的 bytes 为最终状态源，避免源文件在校验与 copy 之间变化，
        // 或 copy 失败后留下未校验的半成品。
        match crate::core::markdown_cover_assets::validate_local_cover_asset(&target_path) {
            Ok(validated) => validated,
            Err(error) => {
                let _ = std::fs::remove_file(&target_path);
                return Err(cover_asset_validation_error(&error));
            }
        }
    } else {
        validated_source
    };

    let file_name = target_path
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .ok_or(AppError::InvalidParams)?
        .to_string();
    let relative_path = markdown_relative_asset_path(&file_name);
    // 只有本命令实际新建的文件才是 staged asset。若用户直接选择文档自身
    // assets/ 里的现有图片，返回同一相对路径但绝不登记 lease；否则放弃/关闭会
    // 把已提交或正文共享资源误当临时文件删除。
    let staged_asset_id = if created_staged_file {
        let staged_asset_id = uuid::Uuid::new_v4().to_string();
        let lease = crate::state::CoverAssetLease {
            item_id: payload.item_id,
            markdown_canonical_path: requested_markdown.to_string_lossy().to_string(),
            tab_id: payload.tab_id.clone(),
            operation_generation: payload.operation_generation,
            staged_asset_id: staged_asset_id.clone(),
            staged_path: target_path.clone(),
            relative_src: relative_path.clone(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        if state.register_cover_asset_lease(lease).is_err() {
            let _ = std::fs::remove_file(&target_path);
            return Err(AppError::InternalError);
        }
        staged_asset_id
    } else {
        String::new()
    };

    Ok(CopyMarkdownCoverAssetResponse {
        relative_path,
        staged_asset_id,
        file_name,
        natural_width: validated.natural_width,
        natural_height: validated.natural_height,
    })
}

#[tauri::command]
pub fn copy_markdown_cover_asset(
    state: tauri::State<'_, AppState>,
    payload: CopyMarkdownCoverAssetRequest,
) -> Result<CopyMarkdownCoverAssetResponse, AppError> {
    copy_markdown_cover_asset_impl(&state, payload)
}

pub fn validate_markdown_cover_asset_impl(
    state: &AppState,
    payload: ValidateMarkdownCoverAssetRequest,
) -> Result<ValidateMarkdownCoverAssetResponse, AppError> {
    // 与 copy 命令保持相同的 item/path 绑定。校验虽不写盘，但也不能让 renderer
    // 借任意 markdown_file_path 探测资料库外的本地文件。
    let requested_markdown = std::path::PathBuf::from(&payload.markdown_file_path)
        .canonicalize()
        .map_err(|_| AppError::InvalidParams)?;
    let indexed_markdown = std::path::PathBuf::from(
        state.get_item_detail(payload.item_id)?.summary.file_path,
    )
    .canonicalize()
    .map_err(|_| AppError::InvalidParams)?;
    if requested_markdown != indexed_markdown {
        return Err(AppError::InvalidParams);
    }
    validate_markdown_cover_asset_for_path(&payload.markdown_file_path, &payload.src)
}

pub(crate) fn validate_markdown_cover_asset_for_path(
    markdown_file_path: &str,
    src: &str,
) -> Result<ValidateMarkdownCoverAssetResponse, AppError> {
    let Some(resolved) = resolve_markdown_local_src(markdown_file_path, src)
    else {
        return Ok(ValidateMarkdownCoverAssetResponse {
            valid: false,
            reason: Some(format!("cover src `{}` escapes the document directory", src)),
            natural_width: None,
            natural_height: None,
        });
    };
    match crate::core::markdown_cover_assets::validate_local_cover_asset(&resolved) {
        Ok(asset) => Ok(ValidateMarkdownCoverAssetResponse {
            valid: true,
            reason: None,
            natural_width: Some(asset.natural_width),
            natural_height: Some(asset.natural_height),
        }),
        Err(error) => Ok(ValidateMarkdownCoverAssetResponse {
            valid: false,
            reason: Some(error.message),
            natural_width: None,
            natural_height: None,
        }),
    }
}

#[tauri::command]
pub fn validate_markdown_cover_asset(
    state: tauri::State<'_, AppState>,
    payload: ValidateMarkdownCoverAssetRequest,
) -> Result<ValidateMarkdownCoverAssetResponse, AppError> {
    validate_markdown_cover_asset_impl(&state, payload)
}

pub fn release_markdown_cover_lease_impl(
    state: &AppState,
    payload: ReleaseMarkdownCoverLeaseRequest,
) -> Result<ReleaseMarkdownCoverLeaseResponse, AppError> {
    // 磁盘 baseline 引用保护：读取当前磁盘 Markdown，收集其中出现的全部图片 src。
    let baseline_srcs = state
        .get_item_detail(payload.item_id)
        .ok()
        .and_then(|item| std::fs::read_to_string(item.summary.file_path).ok())
        .map(|raw| crate::core::markdown_cover::collect_document_image_srcs(&raw))
        .unwrap_or_default();
    let cleaned = state.release_cover_asset_leases(
        payload.item_id,
        &payload.tab_id,
        payload.operation_generation,
        &payload.draft_image_srcs,
        &baseline_srcs,
    )?;
    Ok(ReleaseMarkdownCoverLeaseResponse { cleaned })
}

#[tauri::command]
pub fn release_markdown_cover_lease(
    state: tauri::State<'_, AppState>,
    payload: ReleaseMarkdownCoverLeaseRequest,
) -> Result<ReleaseMarkdownCoverLeaseResponse, AppError> {
    release_markdown_cover_lease_impl(&state, payload)
}

#[cfg(test)]
mod tests {
    // W02-R1：Markdown 图片引用 = URI reference，每段恰好一次 percent-encoding；
    // OS 文件名 = 解码一次的结果。生产者必须编码，否则 `#` 会被当成 fragment。
    #[test]
    fn markdown_image_reference_encodes_the_os_file_name_once() {
        assert_eq!(super::markdown_relative_asset_path("normal.png"), "./assets/normal.png");
        assert_eq!(super::markdown_relative_asset_path("report#1.png"), "./assets/report%231.png");
        assert_eq!(super::markdown_relative_asset_path("report%23.png"), "./assets/report%2523.png");
        assert_eq!(super::markdown_relative_asset_path("report one.png"), "./assets/report%20one.png");
        assert_eq!(super::markdown_relative_asset_path("100%.png"), "./assets/100%25.png");
        assert_eq!(super::markdown_relative_asset_path("中文.png"), "./assets/%E4%B8%AD%E6%96%87.png");
    }

    #[test]
    fn markdown_asset_src_decodes_the_reference_exactly_once() {
        let markdown = std::env::temp_dir().join("nutbook-ref-contract").join("note.md");
        let assets_dir = markdown.parent().expect("parent").join("assets");
        for (src, file_name) in [
            ("./assets/report%231.png", "report#1.png"),
            ("./assets/report%2523.png", "report%23.png"),
            ("./assets/report%20one.png", "report one.png"),
            ("./assets/100%25.png", "100%.png"),
        ] {
            let resolved = super::markdown_asset_path_from_src(&markdown, src).expect(src);
            assert_eq!(resolved, assets_dir.join(file_name), "{src}");
        }
        // 解码后仍必须是单个安全段：编码的分隔符不能重建目录穿越。
        assert!(super::markdown_asset_path_from_src(&markdown, "./assets/%2E%2E%2Fescape.png").is_err());
        assert!(super::markdown_asset_path_from_src(&markdown, "./assets/a%5Cb.png").is_err());
    }

    // W02-R1 剩余部分：旧文档的字面 `%` 引用与新协议的编码引用必须都按
    // **磁盘事实**裁决，两种候选都真实存在且内容不同时显式失败。
    #[test]
    fn markdown_asset_src_follows_disk_facts_for_percent_names() {
        let root = temp_path("legacy-percent");
        let assets = root.join("assets");
        fs::create_dir_all(&assets).expect("assets dir");
        let markdown = root.join("note.md");
        fs::write(&markdown, "# note").expect("markdown");

        // 1) 只有字面文件：旧文档命中磁盘上真实存在的 `report%23.png`。
        fs::write(assets.join("report%23.png"), b"ORIGINAL").expect("literal file");
        assert_eq!(
            super::markdown_asset_path_from_src(&markdown, "./assets/report%23.png")
                .expect("literal hit"),
            assets.join("report%23.png").canonicalize().unwrap()
        );

        // 2) 再加一个内容不同的解码文件：显式歧义，不能静默换图。
        fs::write(assets.join("report#.png"), b"DIFFERENT").expect("decoded file");
        let error = super::markdown_asset_path_from_src(&markdown, "./assets/report%23.png")
            .expect_err("conflicting candidates must fail");
        assert!(
            matches!(error, AppError::AmbiguousImageReference(_)),
            "expected an explicit ambiguity, got {error:?}"
        );

        // Distinct paths remain ambiguous even if their bytes happen to match today.
        fs::write(assets.join("report#.png"), b"ORIGINAL").expect("same content");
        assert!(matches!(super::markdown_asset_path_from_src(&markdown, "./assets/report%23.png"), Err(AppError::AmbiguousImageReference(_))));

        // 4) 新协议生成的引用仍然只命中解码文件。
        fs::write(assets.join("report#1.png"), b"NEW").expect("new file");
        assert_eq!(
            super::markdown_asset_path_from_src(&markdown, "./assets/report%231.png")
                .expect("encoded hit"),
            assets.join("report#1.png").canonicalize().unwrap()
        );

        let _ = fs::remove_dir_all(&root);
    }

    // W02-R2：身份裁决必须来自文件系统事实（canonicalize），而不是字符串比较。
    #[test]
    fn preview_resource_resolution_uses_filesystem_identity() {
        let root = temp_path("resource-identity");
        let assets = root.join("assets");
        fs::create_dir_all(&assets).expect("assets");
        fs::write(assets.join("normal.png"), b"PNG").expect("image");
        let outside = temp_path("resource-outside");
        fs::create_dir_all(&outside).expect("outside");
        fs::write(outside.join("secret.png"), b"SECRET").expect("secret");

        let request = super::ResolvePreviewResourcesRequest {
            item_id: None, session_id: None, generation: None, markdown: None,
            references: vec![
                "./assets/normal.png".to_string(),
                format!(
                    "../{}/secret.png",
                    outside.file_name().unwrap().to_string_lossy()
                ),
                "./assets/missing.png".to_string(),
            ],
        };
        let resolutions = super::resolve_preview_resources_impl(&root, &root, request.references).expect("resolutions");
        assert_eq!(resolutions.len(), 3);
        assert_eq!(resolutions[0].reference, "./assets/normal.png");
        assert_eq!(resolutions[0].state, "resolved");
        assert_eq!(
            resolutions[0].relative_path.as_deref(),
            Some("assets/normal.png")
        );
        assert_eq!(resolutions[1].state, "outside");
        assert!(resolutions[1].relative_path.is_none());
        assert_eq!(resolutions[2].state, "missing");
        assert!(resolutions[2].relative_path.is_none());

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn preview_resource_resolution_reports_ambiguity_and_bounds_the_batch() {
        let root = temp_path("resource-ambiguous");
        let assets = root.join("assets");
        fs::create_dir_all(&assets).expect("assets");
        fs::write(assets.join("report%23.png"), b"ORIGINAL").expect("literal");
        fs::write(assets.join("report#.png"), b"DIFFERENT").expect("decoded");

        let request = super::ResolvePreviewResourcesRequest {
            item_id: None, session_id: None, generation: None, markdown: None,
            references: vec!["./assets/report%23.png".to_string()],
        };
        let resolutions = super::resolve_preview_resources_impl(&root, &root, request.references).expect("resolutions");
        assert_eq!(resolutions[0].state, "ambiguous");
        assert!(
            resolutions[0].relative_path.is_none(),
            "ambiguity must not pick a file"
        );

        let too_many = super::ResolvePreviewResourcesRequest {
            item_id: None, session_id: None, generation: None, markdown: None,
            references: (0..=super::MAX_PREVIEW_RESOURCE_REFERENCES)
                .map(|index| format!("assets/{index}.png"))
                .collect(),
        };
        assert!(matches!(
            super::resolve_preview_resources_impl(&root, &root, too_many.references),
            Err(AppError::InvalidParams)
        ));

        let _ = fs::remove_dir_all(&root);
    }

    use std::fs;

    use crate::{
        core::document::{content_hash, load_document_payload, MarkdownResourceContext},
        db::{repositories::{ItemRepository, LibraryRepository}, Database},
        models::{CopyMarkdownImageAssetRequest, DeleteMarkdownImageAssetRequest, IndexedItemRecord, Library, PreviewPayload, SaveMarkdownContentRequest},
        state::AppState,
    };

    use super::{
        copy_markdown_cover_asset_impl, copy_markdown_image_asset_impl, decorate_pdf_html,
        delete_markdown_image_asset_impl, export_markdown_html_to_path,
        export_markdown_long_image_to_path, export_markdown_pdf_to_path, markdown_export_default_file_name,
        release_markdown_cover_lease_impl, save_markdown_content_impl,
        validate_markdown_cover_asset_impl,
    };
    use crate::errors::AppError;
    use crate::models::{
        CopyMarkdownCoverAssetRequest, ReleaseMarkdownCoverLeaseRequest,
        ValidateMarkdownCoverAssetRequest,
    };

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("nutbook-preview-{name}-{}", uuid::Uuid::new_v4()))
    }

    fn external_session_record(
        session_id: &str,
        generation: u64,
    ) -> crate::core::content_session::ContentSessionRecord {
        crate::core::content_session::ContentSessionRecord {
            role: crate::core::content_session::ContentSurfaceRole::ExternalHost,
            key: crate::core::content_session::RuntimeKey::External(session_id.to_string()),
            origin: "http://127.0.0.1:1".to_string(),
            runtime_session_id: String::new(),
            generation,
            view_state_surface_token: 0,
        }
    }

    /// P2 / §6.2：promotion 采集回报的身份裁决 —— 外部阅读面没有常驻 view-state
    /// 脚本（token 恒 0），身份改由「角色 + External key + 自报会话/代次一致」
    /// 三件事实共同确定；编辑面角色与 Item 身份都不得走这条通道。
    #[test]
    fn external_view_state_report_requires_external_identity_and_current_generation() {
        use super::external_view_state_payload_authorized as authorize;
        use serde_json::json;

        let record = external_session_record("ext-1", 3);
        assert!(authorize(&record, &json!({ "sessionId": "ext-1", "generation": 3 })).is_ok());
        // 自报他人会话 / 旧代次 / 零代次 / 空会话：全部拒绝。
        assert!(authorize(&record, &json!({ "sessionId": "ext-2", "generation": 3 })).is_err());
        assert!(authorize(&record, &json!({ "sessionId": "ext-1", "generation": 2 })).is_err());
        assert!(authorize(&record, &json!({ "sessionId": "ext-1", "generation": 0 })).is_err());
        assert!(authorize(&record, &json!({ "sessionId": "", "generation": 3 })).is_err());
        // 只报 itemId（沿用 item 阅读面的形状）不构成合法回报。
        assert!(authorize(&record, &json!({ "itemId": 42, "generation": 3 })).is_err());

        // 编辑面角色即使 key 形状是 External 也不得使用这条通道。
        let mut forged_role = external_session_record("ext-1", 3);
        forged_role.role = crate::core::content_session::ContentSurfaceRole::RuntimeHost;
        assert!(authorize(&forged_role, &json!({ "sessionId": "ext-1", "generation": 3 })).is_err());

        // Item 身份的 host 同样不得使用。
        let mut item_identity = external_session_record("ext-1", 3);
        item_identity.key = crate::core::content_session::RuntimeKey::Item(7);
        assert!(authorize(&item_identity, &json!({ "sessionId": "ext-1", "generation": 3 })).is_err());
    }

    fn write_test_png(path: &std::path::Path, width: u32, height: u32, content_height: u32) -> Result<(), String> {
        let mut data = vec![249u8; (width * height * 3) as usize];
        for y in 0..content_height.min(height) {
            for x in 0..width {
                let offset = ((y * width + x) * 3) as usize;
                data[offset] = 40;
                data[offset + 1] = 42;
                data[offset + 2] = 44;
            }
        }
        let mut output = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut output, width, height);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
            writer.write_image_data(&data).map_err(|error| error.to_string())?;
        }
        fs::write(path, output).map_err(|error| error.to_string())
    }

    fn write_test_png_with_blank_band(path: &std::path::Path, width: u32, height: u32, blank_start: u32, blank_end: u32) -> Result<(), String> {
        let mut data = vec![249u8; (width * height * 3) as usize];
        for y in 0..height {
            if y >= blank_start && y < blank_end {
                continue;
            }
            for x in 6..width.saturating_sub(6) {
                let offset = ((y * width + x) * 3) as usize;
                data[offset] = 40;
                data[offset + 1] = 42;
                data[offset + 2] = 44;
            }
        }
        let mut output = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut output, width, height);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
            writer.write_image_data(&data).map_err(|error| error.to_string())?;
        }
        fs::write(path, output).map_err(|error| error.to_string())
    }

    fn png_dimensions_for_test(path: &std::path::Path) -> Result<(u32, u32), String> {
        let bytes = fs::read(path).map_err(|error| error.to_string())?;
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let reader = decoder.read_info().map_err(|error| error.to_string())?;
        let info = reader.info();
        Ok((info.width, info.height))
    }

    fn insert_markdown_item(
        state: &AppState,
        root: &std::path::Path,
        markdown_path: &std::path::Path,
        markdown: &str,
    ) {
        state
            .upsert_library(Library {
                id: 1,
                name: "Export".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "1".to_string(),
                updated_at: "1".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");

        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: markdown_path.to_string_lossy().to_string(),
                    relative_path: markdown_path
                        .strip_prefix(root)
                        .unwrap_or(markdown_path)
                        .to_string_lossy()
                        .to_string(),
                    file_name: markdown_path
                        .file_name()
                        .and_then(|value| value.to_str())
                        .unwrap_or("note.md")
                        .to_string(),
                    file_ext: "md".to_string(),
                    file_type: "markdown".to_string(),
                    file_size: markdown.len() as i64,
                    modified_at: "1".to_string(),
                    created_at: "1".to_string(),
                    updated_at: "1".to_string(),
                }],
            )
            .expect("item should be inserted");
    }

    #[test]
    fn preview_payload_loads_markdown_file_contents() {
        let root = temp_path("root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("note.md");
        fs::write(&markdown_path, "# Hello").expect("markdown file should be written");

        let db_path = temp_path("db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());

        state
            .upsert_library(Library {
                id: 1,
                name: "Preview".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "now".to_string(),
                updated_at: "now".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");

        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: markdown_path.to_string_lossy().to_string(),
                    relative_path: "note.md".to_string(),
                    file_name: "note.md".to_string(),
                    file_ext: "md".to_string(),
                    file_type: "markdown".to_string(),
                    file_size: 7,
                    modified_at: "1".to_string(),
                    created_at: "now".to_string(),
                    updated_at: "now".to_string(),
                }],
            )
            .expect("item should be inserted");

        let item = state.get_item_detail(1).expect("detail should load");
        let payload = load_document_payload(&item, |_| "http://127.0.0.1:4000/fs/note.md".to_string(), MarkdownResourceContext::default())
            .expect("payload should load");

        match payload {
            PreviewPayload::Markdown(markdown) => {
                assert_eq!(markdown.title.as_deref(), Some("Hello"));
                assert_eq!(markdown.raw, "# Hello");
                assert!(!markdown.html.contains("<h1>Hello</h1>"));
                assert_eq!(markdown.base_dir, root.to_string_lossy());
            }
            PreviewPayload::Html(_) => panic!("expected markdown payload"),
        }

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn markdown_preview_emits_complete_scoped_context_in_fresh_app_data_state() {
        let root = temp_path("scoped-context-root");
        let app_data = temp_path("scoped-context-app-data");
        fs::create_dir_all(&root).expect("root dir should be created");
        fs::create_dir_all(&app_data).expect("app data dir should be created");
        let markdown_path = root.join("note.md");
        fs::create_dir_all(root.join("assets")).expect("assets dir should be created");
        fs::write(&markdown_path, "# Hello\n\n![Hero](./assets/hero.png)")
            .expect("markdown file should be written");
        fs::write(root.join("assets").join("hero.png"), b"png")
            .expect("image file should be written");

        let database = Database::new(app_data.join("nutbook.sqlite3")).expect("db");
        let state = AppState::new(database, app_data.clone());
        state
            .upsert_library(Library {
                id: 1,
                name: "Scoped preview".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "now".to_string(),
                updated_at: "now".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");
        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: markdown_path.to_string_lossy().to_string(),
                    relative_path: "note.md".to_string(),
                    file_name: "note.md".to_string(),
                    file_ext: "md".to_string(),
                    file_type: "markdown".to_string(),
                    file_size: 34,
                    modified_at: "1".to_string(),
                    created_at: "now".to_string(),
                    updated_at: "now".to_string(),
                }],
            )
            .expect("item should be inserted");

        let item = state.get_item_detail(1).expect("detail should load");
        // Exercise the production native resource grant; it needs no loopback socket.
        let canonical_root = root.canonicalize().expect("canonical root");
        let context = super::markdown_resource_context_for_item(&state, &item, "test-preview")
            .expect("native scoped context");
        assert!(crate::core::content_resource::is_resource_url(&context.origin), "{}", context.origin);
        assert_eq!(
            context.root,
            canonical_root.to_string_lossy()
        );
        assert_eq!(
            context.base_dir,
            canonical_root.to_string_lossy()
        );
        let payload = load_document_payload(&item, |_| String::new(), context)
            .expect("payload should load with scoped context");
        match payload {
            PreviewPayload::Markdown(markdown) => {
                assert!(crate::core::content_resource::is_resource_url(&markdown.resource_origin));
                assert!(!markdown.resource_origin.contains("/fs"));
                assert_eq!(markdown.resource_root, canonical_root.to_string_lossy());
                assert_eq!(markdown.resource_base_dir, canonical_root.to_string_lossy());
            }
            PreviewPayload::Html(_) => panic!("expected markdown payload"),
        }

        drop(state);
        let _ = fs::remove_dir_all(app_data);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn save_markdown_content_writes_file_and_updates_db() {
        let root = temp_path("save-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("note.md");
        fs::write(&markdown_path, "# Hello").expect("markdown file should be written");

        let db_path = temp_path("save-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, db_path.with_extension("app-data"));

        state
            .upsert_library(Library {
                id: 1,
                name: "Preview".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "1".to_string(),
                updated_at: "1".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");

        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: markdown_path.to_string_lossy().to_string(),
                    relative_path: "note.md".to_string(),
                    file_name: "note.md".to_string(),
                    file_ext: "md".to_string(),
                    file_type: "markdown".to_string(),
                    file_size: 7,
                    modified_at: "1".to_string(),
                    created_at: "1".to_string(),
                    updated_at: "1".to_string(),
                }],
            )
            .expect("item should be inserted");

        let response = save_markdown_content_impl(
            &state,
            SaveMarkdownContentRequest {
                item_id: 1,
                content: "# Updated".to_string(),
                expected_file_hash: content_hash("# Hello"),
                expected_modified_at: Some("1".to_string()),
            },
        )
        .expect("save should succeed");

        assert_eq!(fs::read_to_string(&markdown_path).expect("file should read"), "# Updated");
        assert_eq!(response.summary.as_deref(), Some("Updated"));

        let detail = state.get_item_detail(1).expect("detail should load");
        assert_eq!(detail.source_text.as_deref(), Some("# Updated"));

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn save_markdown_content_keeps_list_detail_and_payload_in_sync() {
        let root = temp_path("consistency-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("my note.md");
        fs::write(&markdown_path, "# Original").expect("markdown file should be written");

        let db_path = temp_path("consistency-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, db_path.with_extension("app-data"));

        state
            .upsert_library(Library {
                id: 1,
                name: "Consistency".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "1".to_string(),
                updated_at: "1".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");

        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: markdown_path.to_string_lossy().to_string(),
                    relative_path: "my note.md".to_string(),
                    file_name: "my note.md".to_string(),
                    file_ext: "md".to_string(),
                    file_type: "markdown".to_string(),
                    file_size: 10,
                    modified_at: "1".to_string(),
                    created_at: "1".to_string(),
                    updated_at: "1".to_string(),
                }],
            )
            .expect("item should be inserted");

        save_markdown_content_impl(
            &state,
            SaveMarkdownContentRequest {
                item_id: 1,
                content: "# Updated Title\n\nbody".to_string(),
                expected_file_hash: content_hash("# Original"),
                expected_modified_at: Some("1".to_string()),
            },
        )
        .expect("save should succeed");

        let list = state
            .list_items(&crate::models::ListItemsQuery {
                library_id: Some(1),
                ..crate::models::ListItemsQuery::default()
            })
            .expect("list should load");
        assert_eq!(list.items[0].summary.as_deref(), Some("Updated Title"));

        let detail = state.get_item_detail(1).expect("detail should load");
        assert_eq!(detail.summary.summary.as_deref(), Some("Updated Title"));
        assert_eq!(detail.source_text.as_deref(), Some("# Updated Title\n\nbody"));

        let payload = load_document_payload(&detail, |_| "http://127.0.0.1:4000/fs/note.md".to_string(), MarkdownResourceContext::default())
            .expect("payload should load");
        match payload {
            PreviewPayload::Markdown(markdown) => {
                assert_eq!(markdown.title.as_deref(), Some("Updated Title"));
                assert_eq!(markdown.raw, "# Updated Title\n\nbody");
                assert!(!markdown.html.contains("Updated Title"));
                assert!(markdown.html.contains("<p>body</p>"));
            }
            PreviewPayload::Html(_) => panic!("expected markdown payload"),
        }

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn markdown_export_default_file_name_uses_sanitized_document_title() {
        assert_eq!(
            markdown_export_default_file_name("AI/Report: Draft?", "old-name.md"),
            "AI_Report_ Draft_.md"
        );
    }

    #[test]
    fn export_markdown_html_writes_reading_html_and_rejects_stale_hash() {
        let root = temp_path("export-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("note.md");
        fs::write(&markdown_path, "# Export\n\n![Hero](hero.png)").expect("markdown file should be written");
        fs::write(root.join("hero.png"), b"abc").expect("image should be written");

        let db_path = temp_path("export-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());

        state
            .upsert_library(Library {
                id: 1,
                name: "Export".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "1".to_string(),
                updated_at: "1".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");

        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: markdown_path.to_string_lossy().to_string(),
                    relative_path: "note.md".to_string(),
                    file_name: "note.md".to_string(),
                    file_ext: "md".to_string(),
                    file_type: "markdown".to_string(),
                    file_size: 29,
                    modified_at: "1".to_string(),
                    created_at: "1".to_string(),
                    updated_at: "1".to_string(),
                }],
            )
            .expect("item should be inserted");

        let target = root.join("note.html");
        let response = export_markdown_html_to_path(
            &state,
            crate::models::ExportMarkdownHtmlRequest {
                page_breaks: vec![],
                spacing: Default::default(),
                item_id: 1,
                template: "reading".to_string(),
                preferences: None,
                expected_file_hash: content_hash("# Export\n\n![Hero](hero.png)"),
                expected_modified_at: Some("1".to_string()),
            },
            &target,
            crate::core::markdown_export::fallback_reading_light_template().to_string(),
        )
        .expect("html export should succeed");

        let html = fs::read_to_string(&target).expect("target html should read");
        assert!(response.exported);
        assert!(response.warnings.is_empty());
        assert!(!html.contains(r#"<h1 id="export">Export</h1>"#));
        assert!(html.contains("<title>Export</title>"));
        assert!(html.contains("data:image/png;base64,YWJj"));

        let error = export_markdown_html_to_path(
            &state,
            crate::models::ExportMarkdownHtmlRequest {
                page_breaks: vec![],
                spacing: Default::default(),
                item_id: 1,
                template: "reading".to_string(),
                preferences: None,
                expected_file_hash: "stale".to_string(),
                expected_modified_at: Some("1".to_string()),
            },
            &target,
            crate::core::markdown_export::fallback_reading_light_template().to_string(),
        )
        .expect_err("stale hash should be rejected");
        assert_eq!(error.code(), "EDIT_CONFLICT");

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn export_markdown_html_accepts_presentation_template() {
        let root = temp_path("presentation-export-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("deck.md");
        let markdown = "# Deck\n\nIntro.\n\n## First\n\nContent.\n\n## Second\n\nMore.";
        fs::write(&markdown_path, markdown).expect("markdown file should be written");

        let db_path = temp_path("presentation-export-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());

        state
            .upsert_library(Library {
                id: 1,
                name: "Deck".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "1".to_string(),
                updated_at: "1".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");

        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: markdown_path.to_string_lossy().to_string(),
                    relative_path: "deck.md".to_string(),
                    file_name: "deck.md".to_string(),
                    file_ext: "md".to_string(),
                    file_type: "markdown".to_string(),
                    file_size: markdown.len() as i64,
                    modified_at: "1".to_string(),
                    created_at: "1".to_string(),
                    updated_at: "1".to_string(),
                }],
            )
            .expect("item should be inserted");

        let target = root.join("deck.html");
        let response = export_markdown_html_to_path(
            &state,
            crate::models::ExportMarkdownHtmlRequest {
                page_breaks: vec![],
                spacing: Default::default(),
                item_id: 1,
                template: "presentation-light".to_string(),
                preferences: Some(crate::models::ExportMarkdownHtmlPreferences {
                    embed_images: true,
                    code_copy: true,
                    outline: true,
                    width: "standard".to_string(),
                    aspect_ratio: Some("16-9".to_string()),
                    density: Some("balanced".to_string()),
                    output_kind: Some("static".to_string()),
                }),
                expected_file_hash: content_hash(markdown),
                expected_modified_at: Some("1".to_string()),
            },
            &target,
            crate::core::markdown_export::fallback_presentation_light_template().to_string(),
        )
        .expect("presentation html export should succeed");

        let html = fs::read_to_string(&target).expect("target html should read");
        assert!(response.exported);
        assert!(html.contains(r#"<main class="deck aspect-16-9""#));
        assert!(html.contains("data-presentation-controls"));
        assert!(html.contains("Deck"));

        let sample = "# Export\n\nFirst paragraph.\n\nSecond paragraph.\n\nThird paragraph.";
        fs::write(&markdown_path, sample).unwrap();
        let mut req = crate::models::ExportMarkdownHtmlRequest {
            item_id: 1, template: "presentation-light".into(), preferences: None,
            expected_file_hash: content_hash(sample), expected_modified_at: None,
            page_breaks: vec![2],
            spacing: crate::models::ExportSpacing::Compact,
        };
        let deck = || crate::core::markdown_export::fallback_presentation_light_template().to_string();
        let planned = super::render_markdown_html(&state, &req, deck()).unwrap();
        assert!(planned.html.contains("line-height: 1.32; } .deck .slide .slide-content"));
        assert_eq!(planned.coverage.len(), 3);
        assert_ne!(planned.coverage[0].pages, planned.coverage[1].pages);
        for invalid in [vec![1], vec![2,2], vec![3,2], vec![4]] {
            req.page_breaks = invalid;
            assert!(super::render_markdown_html(&state, &req, deck()).is_err());
        }
        let pdf = crate::models::ExportMarkdownPdfRequest {
            item_id: 1, template: "document".into(), page_breaks: vec![2],
            spacing: crate::models::ExportSpacing::Relaxed,
            preferences: crate::models::ExportMarkdownPdfPreferences {
                margin: "standard".into(), cover_and_toc: false, page_numbers: false,
            },
            expected_file_hash: content_hash(sample), expected_modified_at: None,
        };
        let light = crate::core::markdown_export::fallback_reading_light_template().to_string();
        let document = super::render_markdown_pdf(&state, &pdf, light).unwrap();
        assert!(document.html.contains("line-height: 1.85; } main.page article"));
        assert!(document.html.contains("article > :nth-child(2) { break-before: page; }"));
        assert_eq!(fs::read_to_string(&markdown_path).unwrap(), sample);

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn export_markdown_html_rejects_invalid_presentation_output_kind() {
        let root = temp_path("presentation-invalid-output-kind-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("deck.md");
        let markdown = "# Deck\n\n## First\n\nContent.";
        fs::write(&markdown_path, markdown).expect("markdown file should be written");

        let db_path = temp_path("presentation-invalid-output-kind-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());
        insert_markdown_item(&state, &root, &markdown_path, markdown);

        let target = root.join("deck.html");
        let error = export_markdown_html_to_path(
            &state,
            crate::models::ExportMarkdownHtmlRequest {
                page_breaks: vec![],
                spacing: Default::default(),
                item_id: 1,
                template: "presentation-light".to_string(),
                preferences: Some(crate::models::ExportMarkdownHtmlPreferences {
                    embed_images: true,
                    code_copy: true,
                    outline: true,
                    width: "standard".to_string(),
                    aspect_ratio: Some("16-9".to_string()),
                    density: Some("balanced".to_string()),
                    output_kind: Some("surprise".to_string()),
                }),
                expected_file_hash: content_hash(markdown),
                expected_modified_at: Some("1".to_string()),
            },
            &target,
            crate::core::markdown_export::fallback_presentation_light_template().to_string(),
        )
        .expect_err("invalid presentation output kind should be rejected");

        assert_eq!(error.code(), "INVALID_PARAMS");

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn export_markdown_html_normalizes_removed_portrait_presentation_to_landscape() {
        let root = temp_path("portrait-export-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("deck.md");
        let markdown = "# Deck\n\n## First\n\nContent.";
        fs::write(&markdown_path, markdown).expect("markdown file should be written");

        let db_path = temp_path("portrait-export-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());
        insert_markdown_item(&state, &root, &markdown_path, markdown);

        let target = root.join("deck.html");
        export_markdown_html_to_path(
            &state,
            crate::models::ExportMarkdownHtmlRequest {
                page_breaks: vec![],
                spacing: Default::default(),
                item_id: 1,
                template: "presentation-light".to_string(),
                preferences: Some(crate::models::ExportMarkdownHtmlPreferences {
                    embed_images: true,
                    code_copy: true,
                    outline: true,
                    width: "standard".to_string(),
                    aspect_ratio: Some("portrait".to_string()),
                    density: Some("balanced".to_string()),
                    output_kind: Some("static".to_string()),
                }),
                expected_file_hash: content_hash(markdown),
                expected_modified_at: Some("1".to_string()),
            },
            &target,
            crate::core::markdown_export::fallback_presentation_light_template().to_string(),
        )
        .expect("presentation html export should succeed");

        let html = fs::read_to_string(&target).expect("target html should read");
        assert!(html.contains(r#"<main class="deck aspect-16-9""#));
        assert!(!html.contains("aspect-portrait"));
        assert!(!html.contains("mobile-landscape-hint"));

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn export_markdown_pdf_requires_export_engine() {
        let root = temp_path("pdf-export-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("note.md");
        let markdown = "# PDF\n\nContent.";
        fs::write(&markdown_path, markdown).expect("markdown file should be written");

        let db_path = temp_path("pdf-export-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());
        insert_markdown_item(&state, &root, &markdown_path, markdown);

        let target = root.join("note.pdf");
        let error = export_markdown_pdf_to_path(
            &state,
            crate::models::ExportMarkdownPdfRequest {
                page_breaks: vec![],
                spacing: Default::default(),
                item_id: 1,
                template: "document".to_string(),
                preferences: crate::models::ExportMarkdownPdfPreferences {
                    margin: "standard".to_string(),
                    cover_and_toc: true,
                    page_numbers: true,
                },
                expected_file_hash: content_hash(markdown),
                expected_modified_at: Some("1".to_string()),
            },
            &target,
            crate::core::markdown_export::fallback_reading_light_template().to_string(),
            None,
        )
        .expect_err("missing export engine should be rejected");

        assert_eq!(error.code(), "EXPORT_ENGINE_UNAVAILABLE");
        assert!(!target.exists());

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn decorate_pdf_html_adds_cover_toc_and_print_footer() {
        let request = crate::models::ExportMarkdownPdfRequest {
            page_breaks: vec![],
            spacing: Default::default(),
            item_id: 1,
            template: "document".to_string(),
            preferences: crate::models::ExportMarkdownPdfPreferences {
                margin: "standard".to_string(),
                cover_and_toc: true,
                page_numbers: true,
            },
            expected_file_hash: "hash".to_string(),
            expected_modified_at: None,
        };
        let html = r#"<!doctype html><html><head></head><body class="outline-collapsed"><main class="page"><header><h1>Old</h1><div>note.md · 修改时间</div></header><article><h1 id="main-title">Main Title</h1><h2 id="section">Section</h2><h3 id="detail">Detail</h3></article><footer>by NUTBOOK · /tmp/note.md</footer></main></body></html>"#;

        let decorated = decorate_pdf_html(
            html,
            &request,
            false,
            "Main Title",
            "# Main Title\n\n## Section\n\n### Detail",
        );

        assert!(decorated.contains(r#"class="outline-collapsed pdf-export pdf-cover-toc""#));
        assert!(decorated.contains(r#"<section class="pdf-cover-page" aria-label="封面">"#));
        assert!(decorated.contains(r#"<h1>Main Title</h1>"#));
        assert!(!decorated.contains("pdf-cover-mark"));
        assert!(decorated.contains(r#"<section class="pdf-toc-page" aria-label="目录">"#));
        assert!(decorated.contains(r#"class="pdf-toc-entry pdf-toc-level-2""#));
        assert!(decorated.contains(r#"class="pdf-toc-entry pdf-toc-level-3""#));
        assert!(decorated.contains(r#"class="pdf-toc-page-number">3</span>"#));
        assert!(decorated.contains("main.page > header"));
        assert!(decorated.contains("main.page > footer"));
        assert!(!decorated.contains("<footer"));
        assert!(decorated.contains("@page { size: A4 portrait; margin: 16mm; }"));
        assert!(decorated.contains(".export-layout"));
        assert!(decorated.contains(".export-outline"));
        assert!(decorated.contains("table, pre, figure, img, blockquote, .table-frame, .code-frame, .figure-layout, .figure-media"));
        assert!(decorated.contains("break-inside: avoid"));
        assert!(decorated.contains("white-space: pre-wrap"));
        assert!(decorated.contains("overflow-wrap: anywhere"));
        assert!(!decorated.contains("note.md · 修改时间"));
        assert!(!decorated.contains("/tmp/note.md"));
        assert!(!decorated.contains("pdf-fixed-footer"));
        assert!(!decorated.contains("pdf-fixed-page-number"));
        assert!(decorated.contains("@bottom-left"));
        assert!(decorated.contains("by NUTBOOK"));
        assert!(decorated.contains("@bottom-right"));
        assert!(decorated.contains("@page pdf-cover"));
    }

    #[test]
    fn decorate_pdf_html_omits_cover_toc_when_disabled() {
        let request = crate::models::ExportMarkdownPdfRequest {
            page_breaks: vec![],
            spacing: Default::default(),
            item_id: 1,
            template: "document".to_string(),
            preferences: crate::models::ExportMarkdownPdfPreferences {
                margin: "compact".to_string(),
                cover_and_toc: false,
                page_numbers: false,
            },
            expected_file_hash: "hash".to_string(),
            expected_modified_at: None,
        };
        // Reading export moves the first Markdown H1 into the template header.
        let html = r#"<!doctype html><html><head></head><body><main class="page"><header><h1>Title</h1><div>修改时间：2026-09-23</div></header><article><p>Body</p></article><footer>by NUTBOOK</footer></main></body></html>"#;

        let decorated = decorate_pdf_html(html, &request, false, "Title", "# Title");

        assert!(decorated.contains(r#"class="pdf-export pdf-no-cover-toc""#));
        assert!(decorated.contains("<header><h1>Title</h1><div>修改时间：2026-09-23</div></header>"));
        assert!(!decorated.contains("<footer>"));
        assert!(!decorated.contains(r#"<section class="pdf-cover-page""#));
        assert!(!decorated.contains(r#"<section class="pdf-toc-page""#));
        assert!(!decorated.contains("pdf-fixed-page-number"));
        assert!(!decorated.contains("pdf-fixed-footer"));
        assert!(decorated.contains("@bottom-left"));
    }

    #[test]
    fn decorate_pdf_html_expands_report_slides_and_removes_controls() {
        let request = crate::models::ExportMarkdownPdfRequest {
            page_breaks: vec![],
            spacing: Default::default(),
            item_id: 1,
            template: "report".to_string(),
            preferences: crate::models::ExportMarkdownPdfPreferences {
                margin: "standard".to_string(),
                cover_and_toc: true,
                page_numbers: true,
            },
            expected_file_hash: "hash".to_string(),
            expected_modified_at: None,
        };
        let html = r#"<!doctype html><html><head></head><body><div class="deck-shell"><main class="deck aspect-16-9"><section class="slide is-active">One</section><section class="slide">Two</section><section class="slide">Three</section></main></div><div class="presentation-controls" data-presentation-controls><button>‹</button></div></body></html>"#;

        let decorated = decorate_pdf_html(html, &request, true, "Report", "# Report\n\n## One");

        assert!(decorated.contains("@page { size: A4 landscape; margin: 16mm; }"));
        assert!(!decorated.contains(r#"data-slide-kind="cover""#));
        assert!(!decorated.contains("data-presentation-controls"));
        assert!(decorated.contains("position: relative !important"));
        assert!(decorated.contains("opacity: 1 !important"));
        assert!(decorated.contains("background: #fff !important"));
        assert!(decorated.contains("aspect-ratio: auto !important"));
        assert!(decorated.contains(".presentation-controls { display: none !important; }"));
    }

    #[test]
    fn export_markdown_long_image_rejects_unstable_height_before_launching_engine() {
        let root = temp_path("long-image-export-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("long.md");
        let markdown = "# Long\n\n".to_string() + &"Paragraph.\n\n".repeat(2600);
        fs::write(&markdown_path, &markdown).expect("markdown file should be written");

        let db_path = temp_path("long-image-export-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());
        insert_markdown_item(&state, &root, &markdown_path, &markdown);

        let target = root.join("long.png");
        let error = export_markdown_long_image_to_path(
            &state,
            crate::models::ExportMarkdownLongImageRequest {
                item_id: 1,
                template: "light".to_string(),
                preferences: crate::models::ExportMarkdownLongImagePreferences {
                    width: 1440,
                    quality: "standard".to_string(),
                },
                expected_file_hash: content_hash(&markdown),
                expected_modified_at: Some("1".to_string()),
            },
            &target,
            crate::core::markdown_export::fallback_reading_light_template().to_string(),
            Some(std::path::PathBuf::from("/tmp/fake-chromium")),
        )
        .expect_err("overlong image should be rejected");

        assert_eq!(error.code(), "EXPORT_LONG_IMAGE_TOO_TALL");
        assert!(!target.exists());

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn preflight_markdown_long_image_marks_unstable_height_for_split_before_save_dialog() {
        let root = temp_path("long-image-preflight-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("long.md");
        let markdown = "# Long\n\n".to_string() + &"Paragraph.\n\n".repeat(1500);
        fs::write(&markdown_path, &markdown).expect("markdown file should be written");

        let db_path = temp_path("long-image-preflight-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());
        insert_markdown_item(&state, &root, &markdown_path, &markdown);

        let response = super::preflight_markdown_long_image(
            &state,
            &crate::models::ExportMarkdownLongImageRequest {
                item_id: 1,
                template: "light".to_string(),
                preferences: crate::models::ExportMarkdownLongImagePreferences {
                    width: 1080,
                    quality: "standard".to_string(),
                },
                expected_file_hash: content_hash(&markdown),
                expected_modified_at: Some("1".to_string()),
            },
        )
        .expect("overlong image should be marked for split before save dialog");

        assert!(!response.ok);
        assert!(response.requires_split);
        assert!(response.estimated_height > response.max_height);

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn export_modified_at_is_formatted_for_humans() {
        assert!(super::format_export_modified_at("1781149127").starts_with("修改时间："));
        assert!(!super::format_export_modified_at("1781149127").contains("1781149127"));
        assert!(!super::format_export_modified_at("1781149127.984249811").contains("1781149127"));
        assert_eq!(super::format_export_modified_at(""), "修改时间未知");
    }

    #[test]
    fn long_image_preflight_offers_split_only_for_high_quality_at_same_width() {
        let root = temp_path("long-image-hidpi-preflight");
        fs::create_dir_all(&root).unwrap();
        let path = root.join("sample.md");
        let markdown = "Paragraph.\n\n".repeat(40);
        fs::write(&path, &markdown).unwrap();
        let database = Database::new(&root.join("library.sqlite3")).unwrap();
        let state = AppState::new(database, std::env::temp_dir());
        insert_markdown_item(&state, &root, &path, &markdown);
        for quality in ["standard", "high"] {
            let request = crate::models::ExportMarkdownLongImageRequest {
                item_id: 1, template: "light".into(),
                preferences: crate::models::ExportMarkdownLongImagePreferences { width: 1080, quality: quality.into() },
                expected_file_hash: content_hash(&markdown), expected_modified_at: Some("1".into()),
            };
            let preflight = super::preflight_markdown_long_image(&state, &request).unwrap();
            assert_eq!(preflight.requires_split, quality == "high");
            assert_eq!(preflight.ok, quality != "high");
            if quality == "high" {
                let error = super::export_markdown_long_image_to_path(&state, request, &root.join("out.png"),
                    crate::core::markdown_export::fallback_reading_light_template().into(), None).unwrap_err();
                assert_eq!(error.code(), "EXPORT_LONG_IMAGE_TOO_TALL");
            }
        }
        assert_eq!(fs::read_to_string(path).unwrap(), markdown);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn long_image_high_quality_preflight_uses_physical_pixel_budget() {
        assert!(!super::long_image_requires_split(9000, false));
        assert!(super::long_image_requires_split(9000, true));
        for high in [false, true] {
            let limit = super::long_image_split_segment_height(high);
            assert!(!super::long_image_requires_split(limit, high));
            assert!(super::long_image_requires_split(limit + 1, high));
            assert!(!super::long_image_output_height_is_unstable((limit * if high { 2 } else { 1 }) as u32));
        }
        let paragraph = "手机阅读应该保持相同的字号和行宽。".repeat(100);
        let h800 = super::estimate_long_image_height(&paragraph, 800);
        let h1080 = super::estimate_long_image_height(&paragraph, 1080);
        assert!((h1080 as f64 / h800 as f64 - 1.35).abs() < 0.01);
    }

    // Runs the production renderer and Chromium PNG exporter, not a mock.
    // NUTBOOK_LONG_IMAGE_EVIDENCE points to an explicit output directory.
    #[test]
    #[ignore = "requires local Chromium and writes reviewable export artifacts"]
    fn long_image_mobile_export_evidence() {
        let root = std::path::PathBuf::from(std::env::var("NUTBOOK_LONG_IMAGE_EVIDENCE").expect("evidence directory"));
        fs::create_dir_all(&root).unwrap();
        let markdown = include_str!("../../../tests/fixtures/mobile-long-image/sample.md");
        let path = root.join("sample.md");
        fs::write(&path, markdown).unwrap();
        fs::copy(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/mobile-long-image/illustration.svg"), root.join("illustration.svg")).unwrap();
        let database = Database::new(&root.join("evidence.sqlite3")).unwrap();
        let state = AppState::new(database, std::env::temp_dir());
        insert_markdown_item(&state, &root, &path, markdown);
        let chrome = super::find_export_chromium_executable().expect("Chromium");
        for width in [800, 1080, 1440] {
            for quality in ["standard", "high"] {
                let request = crate::models::ExportMarkdownLongImageRequest {
                    item_id: 1, template: "light".into(),
                    preferences: crate::models::ExportMarkdownLongImagePreferences { width, quality: quality.into() },
                    expected_file_hash: content_hash(markdown), expected_modified_at: Some("1".into()),
                };
                let mut input = super::markdown_export_input(&state, 1, &content_hash(markdown), Some("1"),
                    crate::core::markdown_export::fallback_reading_light_template().into(),
                    crate::core::markdown_export::MarkdownHtmlExportPreferences { embed_images: true, code_copy: false, outline: false, width: crate::core::markdown_export::ReadingWidth::Wide }).unwrap();
                input.title = super::pdf_cover_title(&input.markdown, &input.title);
                input.markdown = super::remove_first_markdown_h1(&input.markdown);
                let rendered = crate::core::markdown_export::render_reading_html(input).unwrap();
                fs::write(root.join(format!("layout-{width}.html")), super::decorate_long_image_html(&rendered.html, width)).unwrap();
                let target = root.join(format!("mobile-{width}-{quality}.png"));
                let preflight = super::preflight_markdown_long_image(&state, &request).unwrap();
                let result = if preflight.requires_split {
                    super::export_markdown_long_image_split_to_path(&state, request, &target,
                        crate::core::markdown_export::fallback_reading_light_template().into(), Some(chrome.clone()))
                } else {
                    super::export_markdown_long_image_to_path(&state, request, &target,
                        crate::core::markdown_export::fallback_reading_light_template().into(), Some(chrome.clone()))
                };
                assert!(result.unwrap().exported);
            }
        }
    }

    #[test]
    fn long_image_height_estimate_keeps_short_documents_tight() {
        let height = super::estimate_long_image_height("# Short\n\nOne paragraph.", 1080);

        assert!(height >= 720 && height < 1600);
    }

    #[test]
    fn long_image_width_defaults_to_social_share_width() {
        assert_eq!(super::normalize_long_image_width(1080), 1080);
        assert_eq!(super::normalize_long_image_width(800), 800);
        assert_eq!(super::normalize_long_image_width(1440), 1440);
        assert_eq!(super::normalize_long_image_width(1920), 1080);
        assert_eq!(super::normalize_long_image_width(0), 1080);
    }

    #[test]
    fn long_image_to_path_request_requires_target_path() {
        let error = super::long_image_request_from_target(&crate::models::ExportMarkdownLongImageToPathRequest {
            item_id: 1,
            template: "light".to_string(),
            preferences: crate::models::ExportMarkdownLongImagePreferences {
                width: 1080,
                quality: "standard".to_string(),
            },
            expected_file_hash: "hash".to_string(),
            expected_modified_at: None,
            target_path: " ".to_string(),
            split: None,
        })
        .expect_err("empty target path should be rejected");

        assert_eq!(error.code(), "INVALID_PARAMS");
    }

    #[test]
    fn long_image_body_skips_first_h1() {
        let markdown = "# Title\n\nIntro\n\n## Section\n\nContent";

        let body = super::remove_first_markdown_h1(markdown);

        assert!(!body.contains("# Title"));
        assert!(body.contains("Intro"));
        assert!(body.contains("## Section"));
    }

    #[test]
    fn long_image_trims_large_bottom_whitespace() {
        let path = temp_path("long-image-trim").with_extension("png");
        write_test_png(&path, 40, 360, 80).expect("png should be written");

        super::trim_long_image_bottom_whitespace(&path).expect("png should trim");

        let (_, height) = png_dimensions_for_test(&path).expect("trimmed png should decode");
        assert!(height < 220);
        assert!(height >= 170);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn long_image_rejects_png_near_stable_capture_limit() {
        assert!(super::long_image_output_height_is_unstable(
            super::LONG_IMAGE_STABLE_MAX_HEIGHT as u32
        ));
        assert!(super::long_image_output_height_is_unstable(
            (super::LONG_IMAGE_STABLE_MAX_HEIGHT + 1) as u32
        ));
        assert!(!super::long_image_output_height_is_unstable(
            (super::LONG_IMAGE_STABLE_MAX_HEIGHT - 1) as u32
        ));
    }

    #[test]
    fn long_image_rejects_and_removes_truncated_output_file() {
        let path = temp_path("long-image-unstable-output").with_extension("png");
        write_test_png(&path, 40, super::LONG_IMAGE_STABLE_MAX_HEIGHT as u32, 40).expect("png should be written");

        let error = super::reject_unstable_long_image_output(&path).expect_err("unstable png should be rejected");

        assert_eq!(error.code(), "EXPORT_LONG_IMAGE_TOO_TALL");
        assert!(!path.exists());
    }

    #[test]
    fn long_image_split_finalization_removes_blank_tail_and_renames_single_part() {
        let target = temp_path("long-image-split").with_extension("png");
        let first = super::long_image_part_path(&target, 1, 2);
        let second = super::long_image_part_path(&target, 2, 2);
        write_test_png(&first, 40, 240, 180).expect("first png should be written");
        write_test_png(&second, 40, 720, 0).expect("blank tail png should be written");

        let finalized = super::finalize_long_image_split_parts(&target, vec![first.clone(), second.clone()])
            .expect("blank tail should be removed");

        assert_eq!(finalized, vec![target.clone()]);
        assert!(target.exists());
        assert!(!first.exists());
        assert!(!second.exists());

        let _ = fs::remove_file(target);
    }

    #[test]
    fn long_image_segment_html_uses_static_offset_instead_of_scroll() {
        let html = r#"<!doctype html><html><head></head><body><main class="page">Content</main></body></html>"#;

        let decorated = super::decorate_long_image_segment_html(html, 1080, 14800);

        assert!(decorated.contains("overflow: hidden"));
        assert!(decorated.contains("transform: translateY(-14800px)"));
        assert!(!decorated.contains("scrollTo"));
    }

    #[test]
    fn long_image_split_probe_keeps_full_segment_height_after_estimate_limit() {
        let segment_height = super::long_image_split_segment_height(false);
        let probes = super::long_image_split_probe_plan(segment_height);

        assert!(probes.len() >= 3);
        assert_eq!(probes[0], (0, segment_height));
        assert_eq!(probes[1], (segment_height, segment_height));
        assert_eq!(probes[2], (segment_height * 2, segment_height));
    }

    #[test]
    fn long_image_split_capture_uses_fixed_max_height_without_probe() {
        let height = super::long_image_split_capture_height(false);

        assert_eq!(height, super::LONG_IMAGE_SPLIT_CAPTURE_MAX_HEIGHT);
        assert_eq!(
            super::long_image_split_capture_height(true),
            super::LONG_IMAGE_SPLIT_CAPTURE_MAX_HEIGHT / 2
        );
    }

    #[test]
    fn long_image_split_keeps_safe_margins_and_all_source_rows_after_finalization() {
        let decode = |path: &std::path::Path| {
            let bytes = fs::read(path).unwrap();
            let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
            let mut buffer = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut buffer).unwrap();
            buffer.truncate(info.buffer_size());
            (info.width as usize, info.height as usize, buffer)
        };
        let source = temp_path("long-image-safe-source").with_extension("png");
        let target = temp_path("long-image-safe-target").with_extension("png");
        write_test_png_with_blank_band(&source, 80, 620, 360, 410).unwrap();
        let (width, _, original) = decode(&source);
        let top = width / 5;
        let bottom = width / 8;
        let row_len = width * 3;
        let paths = super::crop_long_image_split_parts(&source, &target, 260).unwrap();
        let paths = super::finalize_long_image_split_parts(&target, paths).unwrap();
        assert!(paths.len() > 1);
        let mut reconstructed = Vec::new();
        for path in paths {
            let (_, height, pixels) = decode(&path);
            assert!(height <= 260);
            assert!(pixels[..top * row_len].iter().all(|value| *value == 249));
            assert!(pixels[(height - bottom) * row_len..].iter().all(|value| *value == 249));
            reconstructed.extend_from_slice(&pixels[top * row_len..(height - bottom) * row_len]);
            fs::remove_file(path).unwrap();
        }
        assert_eq!(reconstructed, original, "padding must not drop or repeat source rows");
        fs::remove_file(source).unwrap();
    }

    #[test]
    fn long_image_split_crops_at_nearby_blank_band_before_hard_limit() {
        let source = temp_path("long-image-smart-source").with_extension("png");
        let target = temp_path("long-image-smart-target").with_extension("png");
        write_test_png_with_blank_band(&source, 80, 620, 360, 410).expect("source png should be written");

        let paths = super::crop_long_image_split_parts(&source, &target, 500).expect("source should crop");

        assert_eq!(paths.len(), 2);
        let (_, first_height) = png_dimensions_for_test(&paths[0]).expect("first crop should decode");
        assert!(first_height < 500);
        assert!(first_height >= 360);

        let _ = fs::remove_file(source);
        for path in paths {
            let _ = fs::remove_file(path);
        }
    }

    #[test]
    fn copy_markdown_image_asset_copies_to_sibling_assets() {
        let root = temp_path("asset-copy-root");
        let source_dir = temp_path("asset-copy-source");
        fs::create_dir_all(&root).expect("root dir should be created");
        fs::create_dir_all(&source_dir).expect("source dir should be created");
        let markdown_path = root.join("README.md");
        let image_path = source_dir.join("Hero Image.PNG");
        fs::write(&markdown_path, "# Readme").expect("markdown should be written");
        fs::write(&image_path, b"png bytes").expect("image should be written");

        let response = copy_markdown_image_asset_impl(CopyMarkdownImageAssetRequest {
            markdown_file_path: markdown_path.to_string_lossy().to_string(),
            source_image_path: image_path.to_string_lossy().to_string(),
        })
        .expect("copy should succeed");

        // W02-R1：写进正文的是 URI 引用，文件名段必须编码一次；磁盘文件名不变。
        assert_eq!(response.relative_path, "./assets/Hero%20Image.PNG");
        assert_eq!(response.file_name, "Hero Image.PNG");
        assert_eq!(
            fs::read(root.join("assets").join("Hero Image.PNG")).expect("copied image should read"),
            b"png bytes"
        );

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn copy_markdown_image_asset_adds_suffix_for_name_collision() {
        let root = temp_path("asset-collision-root");
        let source_dir = temp_path("asset-collision-source");
        fs::create_dir_all(root.join("assets")).expect("assets dir should be created");
        fs::create_dir_all(&source_dir).expect("source dir should be created");
        let markdown_path = root.join("note.md");
        let source_path = source_dir.join("photo.jpg");
        fs::write(&markdown_path, "# Note").expect("markdown should be written");
        fs::write(root.join("assets").join("photo.jpg"), b"old").expect("old image should be written");
        fs::write(&source_path, b"new").expect("new image should be written");

        let response = copy_markdown_image_asset_impl(CopyMarkdownImageAssetRequest {
            markdown_file_path: markdown_path.to_string_lossy().to_string(),
            source_image_path: source_path.to_string_lossy().to_string(),
        })
        .expect("copy should succeed");

        assert_eq!(response.relative_path, "./assets/photo-2.jpg");
        assert_eq!(
            fs::read(root.join("assets").join("photo-2.jpg")).expect("copied image should read"),
            b"new"
        );
        assert_eq!(
            fs::read(root.join("assets").join("photo.jpg")).expect("existing image should remain"),
            b"old"
        );

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn copy_markdown_image_asset_reuses_existing_asset_file() {
        let root = temp_path("asset-reuse-root");
        fs::create_dir_all(root.join("assets")).expect("assets dir should be created");
        let markdown_path = root.join("note.md");
        let image_path = root.join("assets").join("diagram.svg");
        fs::write(&markdown_path, "# Note").expect("markdown should be written");
        fs::write(&image_path, "<svg></svg>").expect("svg should be written");

        let response = copy_markdown_image_asset_impl(CopyMarkdownImageAssetRequest {
            markdown_file_path: markdown_path.to_string_lossy().to_string(),
            source_image_path: image_path.to_string_lossy().to_string(),
        })
        .expect("reuse should succeed");

        assert_eq!(response.relative_path, "./assets/diagram.svg");
        assert_eq!(response.asset_path, image_path.to_string_lossy());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn copy_markdown_image_asset_rejects_non_image_file() {
        let root = temp_path("asset-reject-root");
        let source_dir = temp_path("asset-reject-source");
        fs::create_dir_all(&root).expect("root dir should be created");
        fs::create_dir_all(&source_dir).expect("source dir should be created");
        let markdown_path = root.join("note.md");
        let source_path = source_dir.join("notes.txt");
        fs::write(&markdown_path, "# Note").expect("markdown should be written");
        fs::write(&source_path, "text").expect("source should be written");

        let error = copy_markdown_image_asset_impl(CopyMarkdownImageAssetRequest {
            markdown_file_path: markdown_path.to_string_lossy().to_string(),
            source_image_path: source_path.to_string_lossy().to_string(),
        })
        .expect_err("non-image should be rejected");

        assert_eq!(error.code(), "UNSUPPORTED_FILE_TYPE");
        assert!(!root.join("assets").exists());

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(source_dir);
    }

    #[test]
    fn delete_markdown_image_asset_removes_sibling_asset_file() {
        let root = temp_path("asset-delete-root");
        fs::create_dir_all(root.join("assets")).expect("assets dir should be created");
        let markdown_path = root.join("note.md");
        let image_path = root.join("assets").join("photo.png");
        fs::write(&markdown_path, "# Note").expect("markdown should be written");
        fs::write(&image_path, b"image").expect("image should be written");

        let deleted = delete_markdown_image_asset_impl(DeleteMarkdownImageAssetRequest {
            markdown_file_path: markdown_path.to_string_lossy().to_string(),
            image_src: "./assets/photo.png".to_string(),
        })
        .expect("delete should succeed");

        assert!(deleted);
        assert!(!image_path.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn delete_markdown_image_asset_rejects_path_outside_assets() {
        let root = temp_path("asset-delete-reject-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let markdown_path = root.join("note.md");
        fs::write(&markdown_path, "# Note").expect("markdown should be written");

        let error = delete_markdown_image_asset_impl(DeleteMarkdownImageAssetRequest {
            markdown_file_path: markdown_path.to_string_lossy().to_string(),
            image_src: "../photo.png".to_string(),
        })
        .expect_err("outside assets path should be rejected");

        assert_eq!(error.code(), "INVALID_PARAMS");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn preview_payload_loads_html_with_http_url_and_base_dir() {
        let root = temp_path("html-root");
        fs::create_dir_all(&root).expect("root dir should be created");
        let html_path = root.join("my page.html");
        fs::write(&html_path, "<h1>Hello</h1>").expect("html file should be written");

        let db_path = temp_path("html-db").with_extension("sqlite3");
        let database = Database::new(&db_path).expect("db should initialize");
        let state = AppState::new(database, std::env::temp_dir());

        state
            .upsert_library(Library {
                id: 1,
                name: "Html".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "1".to_string(),
                updated_at: "1".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");

        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: html_path.to_string_lossy().to_string(),
                    relative_path: "my page.html".to_string(),
                    file_name: "my page.html".to_string(),
                    file_ext: "html".to_string(),
                    file_type: "html".to_string(),
                    file_size: 14,
                    modified_at: "1".to_string(),
                    created_at: "1".to_string(),
                    updated_at: "1".to_string(),
                }],
            )
            .expect("item should be inserted");

        let item = state.get_item_detail(1).expect("detail should load");
        let payload = load_document_payload(
            &item,
            |path| format!("http://127.0.0.1:4000/fs{}", path.to_string_lossy().replace(' ', "%20")),
            MarkdownResourceContext::default(),
        )
        .expect("payload should load");

        match payload {
            PreviewPayload::Html(html) => {
                assert!(html.preview_url.starts_with("http://127.0.0.1:4000/"));
                assert!(html.preview_url.contains("my%20page.html"));
                assert_eq!(html.base_dir, root.to_string_lossy().to_string());
            }
            PreviewPayload::Markdown(_) => panic!("expected html payload"),
        }

        let _ = fs::remove_file(db_path);
        let _ = fs::remove_dir_all(root);
    }

    // ---- PR C / C2：封面资源复制 / 校验 / staged lease ----

    fn card_revision_asset(name: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/card-revisions/assets")
            .join(name)
    }

    fn cover_lease_state() -> (std::path::PathBuf, std::path::PathBuf, AppState) {
        let root = temp_path("cover-lease-root");
        fs::create_dir_all(&root).expect("root");
        let markdown_path = root.join("note.md");
        fs::write(&markdown_path, "# Note").expect("markdown");
        // DB 放在本测试唯一 root 内，避免并行测试在同一毫秒生成相同 temp 名称。
        let db_path = root.join("cover-lease.sqlite3");
        let database = Database::new(&db_path).expect("db");
        let state = AppState::new(database, std::env::temp_dir());
        state
            .upsert_library(Library {
                id: 1,
                name: "Cover".to_string(),
                root_path: root.to_string_lossy().to_string(),
                source_kind: "folder".to_string(),
                path_state: "valid".to_string(),
                is_active: true,
                created_at: "1".to_string(),
                updated_at: "1".to_string(),
                last_scanned_at: None,
                skill_binding: None,
            })
            .expect("library should be created");
        state
            .replace_items_for_library(
                1,
                &[IndexedItemRecord {
                    library_id: 1,
                    file_path: markdown_path.to_string_lossy().to_string(),
                    relative_path: "note.md".to_string(),
                    file_name: "note.md".to_string(),
                    file_ext: "md".to_string(),
                    file_type: "markdown".to_string(),
                    file_size: 6,
                    modified_at: "1".to_string(),
                    created_at: "1".to_string(),
                    updated_at: "1".to_string(),
                }],
            )
            .expect("item should be inserted");
        (root, markdown_path, state)
    }

    #[test]
    fn copy_cover_asset_validates_before_copy_and_registers_lease() {
        let (root, markdown_path, state) = cover_lease_state();
        let response = copy_markdown_cover_asset_impl(
            &state,
            CopyMarkdownCoverAssetRequest {
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                source_image_path: card_revision_asset("cover-landscape.png")
                    .to_string_lossy()
                    .to_string(),
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 3,
            },
        )
        .expect("legal landscape PNG must copy");
        assert!(response.relative_path.starts_with("./assets/"), "{:?}", response.relative_path);
        assert_eq!(response.natural_width, 640);
        assert_eq!(response.natural_height, 480);
        assert!(!response.staged_asset_id.is_empty());
        // staged 文件真实存在，且 lease 已登记（item + tab + generation 匹配）。
        let copied = root.join("assets").join(&response.file_name);
        assert!(copied.is_file(), "staged asset must exist on disk");
        assert!(
            state
                .cover_asset_lease_matches(1, "tab-1", 3, &response.staged_asset_id)
                .expect("lease query"),
            "lease must bind item/tab/generation"
        );
        assert!(
            !state
                .cover_asset_lease_matches(1, "tab-2", 3, &response.staged_asset_id)
                .expect("lease query"),
            "different tab must not match the lease"
        );
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_file(temp_path("cover-lease-db").with_extension("sqlite3"));
    }

    #[test]
    fn copy_cover_asset_does_not_lease_or_delete_an_existing_document_asset() {
        let (root, markdown_path, state) = cover_lease_state();
        let assets = root.join("assets");
        fs::create_dir_all(&assets).expect("assets");
        let existing = assets.join("cover-landscape.png");
        fs::copy(card_revision_asset("cover-landscape.png"), &existing).expect("existing asset");

        let response = copy_markdown_cover_asset_impl(
            &state,
            CopyMarkdownCoverAssetRequest {
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                source_image_path: existing.to_string_lossy().to_string(),
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 1,
            },
        )
        .expect("existing in-document asset remains a valid cover choice");

        assert_eq!(response.relative_path, "./assets/cover-landscape.png");
        assert!(response.staged_asset_id.is_empty(), "pre-existing assets are not staged");
        let cleaned = state
            .release_cover_asset_leases(1, "tab-1", 1, &[], &[])
            .expect("release");
        assert!(cleaned.is_empty());
        assert!(existing.is_file(), "release must never delete a pre-existing/shared asset");

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_file(temp_path("cover-lease-db").with_extension("sqlite3"));
    }

    #[test]
    fn copy_cover_asset_rejects_a_markdown_path_not_owned_by_the_item() {
        let (root, _markdown_path, state) = cover_lease_state();
        let other = root.join("other.md");
        fs::write(&other, "# Other").expect("other markdown");
        let error = copy_markdown_cover_asset_impl(
            &state,
            CopyMarkdownCoverAssetRequest {
                markdown_file_path: other.to_string_lossy().to_string(),
                source_image_path: card_revision_asset("cover-landscape.png")
                    .to_string_lossy()
                    .to_string(),
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 1,
            },
        )
        .expect_err("IPC path must match the indexed item path");
        assert!(matches!(error, AppError::InvalidParams));
        assert!(!other.parent().unwrap().join("assets").exists());

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_file(temp_path("cover-lease-db").with_extension("sqlite3"));
    }

    #[test]
    fn copy_cover_asset_rejects_every_negative_sample_without_side_effects() {
        let cases = [
            ("cover-fake-mime.png", "mime-mismatch"),
            ("cover-oversized-dimensions.png", "pixel-limit"),
            ("cover-unsafe.svg", "svg-unsafe-element"),
        ];
        for (name, expected_kind) in cases {
            let (root, markdown_path, state) = cover_lease_state();
            let error = copy_markdown_cover_asset_impl(
                &state,
                CopyMarkdownCoverAssetRequest {
                    markdown_file_path: markdown_path.to_string_lossy().to_string(),
                    source_image_path: card_revision_asset(name).to_string_lossy().to_string(),
                    item_id: 1,
                    tab_id: "tab-1".to_string(),
                    operation_generation: 1,
                },
            )
            .expect_err("negative sample must be rejected before copy");
            assert!(
                matches!(&error, AppError::CoverAssetRejected(message) if message.contains(expected_kind)),
                "{name}: unexpected error {error:?}"
            );
            // 失败不留下半成品：assets 目录不存在或为空、无 lease 登记。
            let assets = root.join("assets");
            assert!(
                !assets.exists() || fs::read_dir(&assets).map(|mut d| d.next().is_none()).unwrap_or(false),
                "{name}: failed copy must not leave staged files"
            );
            let _ = fs::remove_dir_all(root);
            let _ = fs::remove_file(temp_path("cover-lease-db").with_extension("sqlite3"));
        }
    }

    #[test]
    fn release_lease_keeps_draft_referenced_and_cleans_unreferenced_staged() {
        let (root, markdown_path, state) = cover_lease_state();
        let response = copy_markdown_cover_asset_impl(
            &state,
            CopyMarkdownCoverAssetRequest {
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                source_image_path: card_revision_asset("cover-landscape.png")
                    .to_string_lossy()
                    .to_string(),
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 2,
            },
        )
        .expect("copy");
        let copied = root.join("assets").join(&response.file_name);

        // draft 引用 staged src → release 保留文件（可能是刚保存的封面）。
        let cleaned = state
            .release_cover_asset_leases(1, "tab-1", 2, &[response.relative_path.clone()], &[])
            .expect("release");
        assert!(cleaned.is_empty(), "draft-referenced staged file must be kept: {cleaned:?}");
        assert!(copied.is_file(), "file must survive when the draft references it");
        assert!(
            !state
                .cover_asset_lease_matches(1, "tab-1", 2, &response.staged_asset_id)
                .expect("lease query"),
            "lease registration must be released even when the file is kept"
        );

        // 无引用 staged → 物理清理。
        let response2 = copy_markdown_cover_asset_impl(
            &state,
            CopyMarkdownCoverAssetRequest {
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                source_image_path: card_revision_asset("cover-landscape.png")
                    .to_string_lossy()
                    .to_string(),
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 2,
            },
        )
        .expect("copy again");
        let copied2 = root.join("assets").join(&response2.file_name);
        assert!(copied2.is_file());
        let cleaned = state
            .release_cover_asset_leases(1, "tab-1", 2, &[], &[])
            .expect("release");
        assert_eq!(cleaned, vec![response2.relative_path.clone()]);
        assert!(!copied2.exists(), "unreferenced staged asset must be cleaned");
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_file(temp_path("cover-lease-db").with_extension("sqlite3"));
    }

    #[test]
    fn release_latest_generation_closes_older_leases_and_normalizes_references() {
        let (root, markdown_path, state) = cover_lease_state();
        let first = copy_markdown_cover_asset_impl(
            &state,
            CopyMarkdownCoverAssetRequest {
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                source_image_path: card_revision_asset("cover-landscape.png")
                    .to_string_lossy()
                    .to_string(),
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 1,
            },
        )
        .expect("first copy");
        let second = copy_markdown_cover_asset_impl(
            &state,
            CopyMarkdownCoverAssetRequest {
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                source_image_path: card_revision_asset("cover-landscape.png")
                    .to_string_lossy()
                    .to_string(),
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 2,
            },
        )
        .expect("second copy");
        let first_path = root.join("assets").join(&first.file_name);
        let second_path = root.join("assets").join(&second.file_name);

        // 保存/关闭最新 generation 必须一并收口旧 generation；引用写法去掉 `./`
        // 后仍指向同一文件，因此第一张保留，第二张未引用则清理。
        let first_without_dot = first.relative_path.trim_start_matches("./").to_string();
        let cleaned = state
            .release_cover_asset_leases(1, "tab-1", 2, &[first_without_dot], &[])
            .expect("release through latest generation");
        assert_eq!(cleaned, vec![second.relative_path.clone()]);
        assert!(first_path.is_file(), "normalized draft reference protects the first asset");
        assert!(!second_path.exists(), "unreferenced latest asset is cleaned");
        assert!(!state
            .cover_asset_lease_matches(1, "tab-1", 1, &first.staged_asset_id)
            .expect("first lease query"));
        assert!(!state
            .cover_asset_lease_matches(1, "tab-1", 2, &second.staged_asset_id)
            .expect("second lease query"));

        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_file(temp_path("cover-lease-db").with_extension("sqlite3"));
    }

    #[test]
    fn release_lease_respects_disk_baseline_reference() {
        let (root, markdown_path, state) = cover_lease_state();
        let response = copy_markdown_cover_asset_impl(
            &state,
            CopyMarkdownCoverAssetRequest {
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                source_image_path: card_revision_asset("cover-landscape.png")
                    .to_string_lossy()
                    .to_string(),
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 4,
            },
        )
        .expect("copy");
        let copied = root.join("assets").join(&response.file_name);
        // 磁盘 baseline 已把 staged src 写入 Markdown（模拟保存后）→ 命令层读取
        // 磁盘 baseline 做引用保护，staged 文件不能清理。
        fs::write(
            &markdown_path,
            format!("# Note\n\n<!-- nutbook-cover -->\n\n![]({})\n", response.relative_path),
        )
        .expect("baseline write");
        let cleaned = release_markdown_cover_lease_impl(
            &state,
            ReleaseMarkdownCoverLeaseRequest {
                item_id: 1,
                tab_id: "tab-1".to_string(),
                operation_generation: 4,
                draft_image_srcs: vec![],
            },
        )
        .expect("release");
        assert!(cleaned.cleaned.is_empty(), "baseline-referenced staged file must be kept: {:?}", cleaned.cleaned);
        assert!(copied.is_file(), "committed cover must never be deleted");
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_file(temp_path("cover-lease-db").with_extension("sqlite3"));
    }

    #[test]
    fn validate_cover_asset_checks_existing_document_image_without_copy() {
        let (root, markdown_path, state) = cover_lease_state();
        let markdown_dir = root.join("assets");
        fs::create_dir_all(&markdown_dir).expect("assets");
        // 横图与竖图都可作为封面，校验不得复制或改写资源。
        fs::copy(
            card_revision_asset("cover-landscape.png"),
            markdown_dir.join("ok.png"),
        )
        .expect("copy");
        fs::copy(
            card_revision_asset("cover-portrait.jpg"),
            markdown_dir.join("bad.jpg"),
        )
        .expect("copy");
        let ok = validate_markdown_cover_asset_impl(
            &state,
            ValidateMarkdownCoverAssetRequest {
                item_id: 1,
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                src: "./assets/ok.png".to_string(),
            },
        )
        .expect("validate");
        assert!(ok.valid, "legal in-document landscape must validate");
        assert_eq!(ok.natural_width, Some(640));
        let bad = validate_markdown_cover_asset_impl(
            &state,
            ValidateMarkdownCoverAssetRequest {
                item_id: 1,
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                src: "./assets/bad.jpg".to_string(),
            },
        )
        .expect("validate");
        assert!(bad.valid, "legal in-document portrait must validate");
        assert!(bad.natural_height > bad.natural_width);
        // 越界 src → 拒绝。
        let escaped = validate_markdown_cover_asset_impl(
            &state,
            ValidateMarkdownCoverAssetRequest {
                item_id: 1,
                markdown_file_path: markdown_path.to_string_lossy().to_string(),
                src: "../../etc/passwd".to_string(),
            },
        )
        .expect("validate");
        assert!(!escaped.valid, "escaped src must be rejected");
        let other_markdown = root.join("other.md");
        fs::write(&other_markdown, "# Other").expect("other markdown");
        let mismatch = validate_markdown_cover_asset_impl(
            &state,
            ValidateMarkdownCoverAssetRequest {
                item_id: 1,
                markdown_file_path: other_markdown.to_string_lossy().to_string(),
                src: "./assets/ok.png".to_string(),
            },
        )
        .expect_err("validation path must match the indexed item path");
        assert!(matches!(mismatch, AppError::InvalidParams));
        // 校验不产生任何复制。
        assert!(!markdown_dir.join("ok-2.png").exists(), "validation must not copy");
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_file(temp_path("cover-lease-db").with_extension("sqlite3"));
    }
}
