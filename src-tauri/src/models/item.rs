use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{library::Library, skill::SkillBindingSummary, tag::Tag};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagedResult<T> {
    pub items: Vec<T>,
    pub page: u32,
    pub page_size: u32,
    pub total: u64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailInfo {
    pub status: String,
    pub path: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub last_generated_at: Option<String>,
    pub error_message: Option<String>,
    /// B1：当前期望的确定性 key（html:<hash>:html-card-vN / md-default:... / md-image:...）。
    /// 列表/详情只把 desired_key + generation + generated_from_key + render_kind
    /// 全部匹配的 ready 行当作有效成图返回。
    #[serde(default)]
    pub desired_key: Option<String>,
    /// B1：持久化递增代号；旧任务晚到提交会被 generation 不匹配拒绝。
    #[serde(default)]
    pub generation: Option<i64>,
    /// B1：html-screenshot | markdown-default-cover | markdown-image-cover |
    /// markdown-remote-image-cover | placeholder。
    #[serde(default)]
    pub render_kind: Option<String>,
    /// PR C / C2：在线封面只读投影（render_kind=markdown-remote-image-cover 时）。
    /// 源状态是 Markdown 中的 http/https URL；不下载、不写本地 ready、不进 CAS。
    #[serde(default)]
    pub remote_cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailBackendStatusPayload {
    pub screenshot_available: bool,
    pub chromium_path: Option<String>,
    pub system_chrome_available: bool,
    pub system_chrome_path: Option<String>,
    pub system_chrome_enabled: bool,
    pub fallback_backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummary {
    pub id: i64,
    pub library_id: i64,
    pub file_path: String,
    pub relative_path: String,
    pub file_name: String,
    pub file_ext: String,
    pub file_type: String,
    pub file_size: i64,
    pub modified_at: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub path_state: String,
    pub is_favorite: bool,
    pub last_opened_at: Option<String>,
    /// 兼容期保留旧字段；新来源 UI 只能读取 source_badges，
    /// 不能用 skill_binding 或 owner library fallback 补来源。
    pub skill_binding: Option<SkillBindingSummary>,
    pub source_badges: Vec<ItemSourceBadge>,
    pub tags: Vec<Tag>,
    pub thumbnail: Option<ThumbnailInfo>,
    #[serde(default)]
    pub snippets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSuggestion {
    pub kind: String,
    pub label: String,
    pub sublabel: Option<String>,
    pub item_id: Option<i64>,
}

/// 来源徽标的只读投影模型。kind 为 project | skill：
/// - project:<library_id>：只来自 item_sources → libraries(source_kind='agent_project')，
///   label 优先 libraries.name，name 为空才回退 root basename；
/// - skill:<normalized_name>：只来自 item 全部来源库关联的 library_skill_bindings，
///   label 使用 display_name，owner binding 优先，再按 normalized_name 稳定排序，
///   同一 sourceId 只返回一个 badge；不推断 item_provenance.skill_*。
/// relation 删除后 badge 消失；relation 仍在但来源 missing/inactive 时 available=false。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSourceBadge {
    pub kind: String,
    pub source_id: String,
    pub label: String,
    pub is_owner: bool,
    pub available: bool,
}

#[derive(Debug, Clone)]
pub struct IndexedItemRecord {
    pub library_id: i64,
    pub file_path: String,
    pub relative_path: String,
    pub file_name: String,
    pub file_ext: String,
    pub file_type: String,
    pub file_size: i64,
    pub modified_at: String,
    pub created_at: String,
    pub updated_at: String,
}

/// PR A（计划 4.4）：watcher / targeted upsert 的增量批次。
///
/// 语义合同：
/// - `upserts` / `removals` / `renames` 只描述受影响的路径；
///   `apply_scan_delta` 绝不触碰批次之外的 sibling item
///   （这正是它与权威完整快照 `replace_items_for_library` 的本质区别）。
/// - `renames` 仅用于同一有效 generation 内明确配对的实时改名：保留 item ID
///   并更新路径/元数据。离线或无法配对的改名由调用方按
///   「旧路径 removal + 新路径 upsert」表达，不引入 inode/file-id 身份。
#[derive(Debug, Clone, Default)]
pub struct ScanDelta {
    pub upserts: Vec<IndexedItemRecord>,
    /// 被移除文件的绝对路径（按来源扫描根下的真实路径）。
    pub removals: Vec<String>,
    pub renames: Vec<ScanDeltaRename>,
}

/// 一次实时改名配对：from 为旧路径，to 为新路径的新记录。
#[derive(Debug, Clone)]
pub struct ScanDeltaRename {
    pub from_path: String,
    pub to: IndexedItemRecord,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanDeltaReport {
    pub created: u64,
    pub updated: u64,
    pub deleted: u64,
    pub renamed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDetail {
    #[serde(flatten)]
    pub summary: ItemSummary,
    pub file_hash: Option<String>,
    pub extracted_title: Option<String>,
    pub source_text: Option<String>,
    pub raw_text: Option<String>,
    pub rendered_cache: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownPreviewPayload {
    pub item_id: i64,
    pub file_type: String,
    pub title: Option<String>,
    pub raw: String,
    pub html: String,
    pub base_dir: String,
    pub editable: bool,
    /// 检查视图 revision 合同：raw 的 sha256。前端在 Milkdown ready、本地图片
    /// 就绪和显示前都必须复核该 key，外部替换后旧 snapshot 不得显示为当前内容。
    #[serde(default)]
    pub revision: String,
    /// PR C Phase 1（D1=A）：该 item 的 scoped 内容 origin（每 session 独立
    /// loopback）。空字符串表示未启用，前端不得回退到旧 `/fs` 拼接。
    #[serde(default)]
    pub resource_origin: String,
    /// 授权 root（canonical 绝对路径）：前端把文档引用解析为 root 内相对段
    /// 后拼 `resource_origin`；前缀不匹配的引用一律不给 URL。
    #[serde(default)]
    pub resource_root: String,
    /// canonical 化的文档父目录：前端用它把相对引用拼成 canonical 绝对路径
    /// （与 resource_root 同一空间，规避 symlink 形态差异）。
    #[serde(default)]
    pub resource_base_dir: String,
}

/// 检查视图专用的 Markdown snapshot：raw + revision key，供主 WebView 挂载
/// 只读 Milkdown。与正式打开页共用同一解析边界，不生成第二份 HTML 投影。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownInspectorSnapshot {
    pub item_id: i64,
    pub file_type: String,
    pub title: Option<String>,
    pub raw: String,
    pub revision: String,
    pub base_dir: String,
    pub file_path: String,
    pub file_name: String,
    /// 与正式 Markdown 预览相同的 item-scoped 资源上下文。检查视图的只读
    /// Milkdown 也必须使用它解析相对图片，不能回退到全局文件 URL。
    #[serde(default)]
    pub resource_origin: String,
    #[serde(default)]
    pub resource_root: String,
    #[serde(default)]
    pub resource_base_dir: String,
}

/// 文件当前内容 revision（sha256）。检查视图在 ready / 显示前各复核一次，
/// 不一致即销毁旧实例并重读 snapshot。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemContentRevision {
    pub item_id: i64,
    pub revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlPreviewPayload {
    pub item_id: i64,
    pub file_type: String,
    pub title: Option<String>,
    pub file_path: String,
    pub preview_url: String,
    pub document_html: Option<String>,
    pub base_dir: String,
    pub sandbox: bool,
    pub allow_scripts: bool,
    pub allow_external_resources: bool,
    pub editable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "fileType", rename_all = "camelCase")]
pub enum PreviewPayload {
    Markdown(MarkdownPreviewPayload),
    Html(HtmlPreviewPayload),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SelectLibraryRequest {
    pub root_path: String,
    pub name: Option<String>,
    pub source_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanLibraryRequest {
    pub library_id: i64,
    pub mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteLibraryRequest {
    pub library_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenLibraryLocationRequest {
    pub library_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairLibraryRootRequest {
    pub library_id: i64,
    pub root_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanLibraryResponse {
    pub library_id: i64,
    pub mode: String,
    pub scanned_count: u64,
    pub created_count: u64,
    pub updated_count: u64,
    pub deleted_count: u64,
    pub started_at: String,
    pub finished_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListItemsQuery {
    pub library_id: Option<i64>,
    pub browse_mode: Option<String>,
    pub keyword: Option<String>,
    pub file_types: Option<Vec<String>>,
    pub tag_ids: Option<Vec<i64>>,
    pub untagged: Option<bool>,
    pub include_deleted: Option<bool>,
    pub sort_by: Option<String>,
    pub sort_order: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetItemDetailRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleFavoriteRequest {
    pub item_id: i64,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkItemOpenedRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveItemRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveItemToTrashRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IgnoredItemSummary {
    pub item_id: i64,
    pub library_id: i64,
    pub library_name: String,
    pub file_path: String,
    pub file_name: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreIgnoredItemRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFilesystemStateResponse {
    pub missing_items_marked_missing: u64,
    pub restored_items_marked_valid: u64,
    pub missing_ignored_items_purged: u64,
    pub missing_libraries_marked_missing: u64,
    pub restored_libraries_marked_valid: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportSpacing {
    #[default]
    Original,
    Compact,
    Relaxed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownHtmlRequest {
    #[serde(default)]
    pub page_breaks: Vec<usize>,
    #[serde(default)]
    pub spacing: ExportSpacing,
    pub item_id: i64,
    pub template: String,
    pub preferences: Option<ExportMarkdownHtmlPreferences>,
    pub expected_file_hash: String,
    pub expected_modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownHtmlPreferences {
    pub embed_images: bool,
    pub code_copy: bool,
    pub outline: bool,
    pub width: String,
    pub aspect_ratio: Option<String>,
    pub density: Option<String>,
    pub output_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownHtmlResponse {
    pub diagnostics: Vec<crate::core::markdown_export::PresentationDiagnostic>,
    pub item_id: i64,
    pub target_path: String,
    pub warnings: Vec<String>,
    pub exported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownPdfRequest {
    #[serde(default)]
    pub page_breaks: Vec<usize>,
    #[serde(default)]
    pub spacing: ExportSpacing,
    pub item_id: i64,
    pub template: String,
    pub preferences: ExportMarkdownPdfPreferences,
    pub expected_file_hash: String,
    pub expected_modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownPdfPreferences {
    pub margin: String,
    pub cover_and_toc: bool,
    pub page_numbers: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownPdfResponse {
    pub item_id: i64,
    pub target_path: String,
    pub warnings: Vec<String>,
    pub exported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownLongImageRequest {
    pub item_id: i64,
    pub template: String,
    pub preferences: ExportMarkdownLongImagePreferences,
    pub expected_file_hash: String,
    pub expected_modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownLongImagePreferences {
    pub width: i32,
    pub quality: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownLongImageResponse {
    pub item_id: i64,
    pub target_path: String,
    pub warnings: Vec<String>,
    pub exported: bool,
    pub part_count: Option<u32>,
    #[serde(skip)]
    pub output_paths: Vec<std::path::PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectMarkdownLongImageExportPathRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectMarkdownLongImageExportPathResponse {
    pub target_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownLongImagePreflightResponse {
    pub item_id: i64,
    pub estimated_height: i32,
    pub max_height: i32,
    pub ok: bool,
    pub requires_split: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportMarkdownLongImageToPathRequest {
    pub item_id: i64,
    pub template: String,
    pub preferences: ExportMarkdownLongImagePreferences,
    pub expected_file_hash: String,
    pub expected_modified_at: Option<String>,
    pub target_path: String,
    pub split: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyMarkdownImageAssetRequest {
    pub markdown_file_path: String,
    pub source_image_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyMarkdownImageAssetResponse {
    pub relative_path: String,
    pub asset_path: String,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteMarkdownImageAssetRequest {
    pub markdown_file_path: String,
    pub image_src: String,
}

// PR C / C2：Markdown 封面资源复制 / 校验 / staged lease 释放。

/// 「+ → 封面图」复制本地封面资源：校验通过才复制到 assets/ 并注册 staged lease。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyMarkdownCoverAssetRequest {
    pub markdown_file_path: String,
    pub source_image_path: String,
    pub item_id: i64,
    /// tab / editor instance 标识（同一文档多标签隔离）。
    pub tab_id: String,
    /// 会话操作代号：复制晚到 / 撤销 / 放弃 / 关闭时校验失效。
    pub operation_generation: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyMarkdownCoverAssetResponse {
    pub relative_path: String,
    pub staged_asset_id: String,
    pub file_name: String,
    /// EXIF orientation 校正后的自然尺寸（前端「默认大图不超固有尺寸」用）。
    pub natural_width: u32,
    pub natural_height: u32,
}

/// 已有正文本地图片设为封面：不重复 copy，只校验 canonical path / MIME / 尺寸 / 比例。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateMarkdownCoverAssetRequest {
    pub item_id: i64,
    pub markdown_file_path: String,
    /// Markdown 中的本地 src（相对/绝对路径）。
    pub src: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateMarkdownCoverAssetResponse {
    pub valid: bool,
    pub reason: Option<String>,
    pub natural_width: Option<u32>,
    pub natural_height: Option<u32>,
}

/// 放弃 / 关闭 / 复制晚到时的 staged lease 释放。只清理"本会话新建、磁盘 baseline
/// 未引用、当前 draft 未引用"的 staged 文件；被引用（刚提交的封面）只释放登记。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseMarkdownCoverLeaseRequest {
    pub item_id: i64,
    pub tab_id: String,
    pub operation_generation: u64,
    /// 当前 draft 中出现的图片相对 src（引用保护）。
    pub draft_image_srcs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseMarkdownCoverLeaseResponse {
    pub cleaned: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetItemPreviewRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenHtmlWindowRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseHtmlWindowRequest {
    pub item_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlRuntimeSessionPayload {
    pub item_id: i64,
    pub label: String,
    pub title: String,
    pub runtime_url: String,
    pub detached: bool,
}

/// P2（Codex revision 32「有界 A」）：外部临时 HTML 的承载载荷。
///
/// 与 `HtmlRuntimeSessionPayload` 的关键差别是**没有 itemId** —— 加入前不存在
/// item 身份，不用 `0` 哨兵冒充。`sessionId` 与 `generation` 都来自后端会话
/// 登记的回显，前端只用它继续调用后续命令（每次调用后端都会重新解析会话）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalHtmlRuntimeSessionPayload {
    pub session_id: String,
    pub generation: u64,
    pub label: String,
    pub title: String,
    pub runtime_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachExternalHtmlRuntimeHostRequest {
    pub session_id: String,
    pub generation: u64,
    pub bounds: RuntimeHostBounds,
    /// P2-R92a：切走前抓到的最后一次有效位置快照（滚动 / hash / 演示页）。
    /// 只在**建 child 时**生效——已存在的 surface 走 bounds-only 早退分支。
    /// 缺省为 None，保持与旧调用方兼容。
    #[serde(default)]
    pub view_state: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetExternalHtmlRuntimeHostVisibilityRequest {
    pub session_id: String,
    pub generation: u64,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseExternalHtmlRuntimeRequest {
    pub session_id: String,
}

/// P2 / 计划 §6.2：promotion 前一次性 view state 采集请求（宿主 → child）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureExternalHtmlViewStateRequest {
    pub session_id: String,
    pub generation: u64,
    pub request_id: String,
}

/// revision 71：外部临时 HTML 的正文查找承载（身份 = sessionId + generation，
/// 与 `attach_external_html_runtime_host_command` 同一裁决）。find overlay
/// child 是按需 attach/close 的独立 surface，`can_replace` 对外部恒为 false
///（外部会话不开放 HTML 编辑，§6.2）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachExternalHtmlFindOverlayRequest {
    pub session_id: String,
    pub generation: u64,
    pub bounds: RuntimeHostBounds,
    #[serde(default)]
    pub replace_expanded: bool,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub count: String,
    #[serde(default)]
    pub case_sensitive: bool,
    /// 文案由主界面按当前界面语言投影给独立 child webview，避免 overlay 固定中文。
    #[serde(default)]
    pub labels: std::collections::BTreeMap<String, String>,
    /// 与 Markdown 正文搜索共用的最近三条原始搜索词；不得经过 i18n 转换。
    #[serde(default)]
    pub history: Vec<String>,
}

/// 已创建的外部 find child 只更新内容状态，不改变原生 bounds、可见性或焦点。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateExternalHtmlFindOverlayRequest {
    pub session_id: String,
    pub generation: u64,
    #[serde(default)]
    pub replace_expanded: bool,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub count: String,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub labels: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub history: Vec<String>,
}

/// resize 只更新已存在 find child 的原生几何，不重放内容、show 或 focus。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetExternalHtmlFindOverlayBoundsRequest {
    pub session_id: String,
    pub generation: u64,
    pub bounds: RuntimeHostBounds,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetExternalHtmlFindOverlayVisibilityRequest {
    pub session_id: String,
    pub generation: u64,
    pub visible: bool,
}

/// revision 74（P2-R71a）：外部临时 host 的**结构化**查找动作。取代
/// revision 72 的任意脚本文本 eval（hostile page 包装 invoke 截获会话标识
/// 后可注入任意源码）。动作只允许 query / next / prev / close（后端
/// deny-by-default 校验）；`replace` 一族在外部会话恒被拒绝（§6.2）；
/// 脚本源码永远由宿主固定模板构造，请求里不存在脚本文本字段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalHtmlFindActionRequest {
    pub session_id: String,
    pub generation: u64,
    pub action: String,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub case_sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeHostBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlEditToolbarFormatState {
    pub can_format: bool,
    pub bold: bool,
    pub italic: bool,
    pub block: String,
    pub text_align: String,
    pub list: Option<String>,
    pub edit_role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachHtmlRuntimeHostRequest {
    pub item_id: i64,
    pub bounds: RuntimeHostBounds,
    /// Identifies one concrete child-WebView lifetime. Late messages from a
    /// host that was destroyed during a tab switch must not overwrite the
    /// replacement host's restored state.
    pub view_state_surface_token: u64,
    #[serde(default)]
    pub view_state: Option<Value>,
}

/// 检查视图「更多」控制的小型原生 overlay。它故意只承载按钮本身：正文仍在
/// 主 WebView 内滚动，避免 WKWebView 把滚动图层错误合成到圆钮像素上。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachInspectorMoreOverlayRequest {
    pub item_id: i64,
    pub selection_token: u64,
    pub bounds: RuntimeHostBounds,
    pub expanded: bool,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachHtmlPresentationPreviewRequest {
    pub item_id: i64,
    pub bounds: RuntimeHostBounds,
    pub runtime_session_id: String,
    pub generation: u64,
    pub active_page_id: String,
    pub preview_instance_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlPresentationPreviewControlRequest {
    pub item_id: i64,
    pub runtime_session_id: String,
    pub generation: u64,
    pub preview_instance_id: String,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHtmlPresentationPreviewActiveRequest {
    pub item_id: i64,
    pub runtime_session_id: String,
    pub generation: u64,
    pub preview_instance_id: String,
    pub page_id: String,
    #[serde(default)]
    pub follow: bool,
    #[serde(default)]
    pub focus: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachHtmlRuntimeControlsOverlayRequest {
    pub item_id: i64,
    pub bounds: RuntimeHostBounds,
    pub is_favorite: bool,
    pub is_fullscreen: bool,
    #[serde(default)]
    pub is_editing: bool,
    #[serde(default)]
    pub is_primary_busy: bool,
    pub custom_tag: Option<Tag>,
    pub available_tags: Vec<Tag>,
    pub skill_tag: Option<String>,
    pub type_tag: Option<String>,
    /// A1.3：已分配自定义标签全量（tooltip 列全名 / +N），与 Markdown 工具栏同一语义。
    #[serde(default)]
    pub custom_tags: Vec<Tag>,
    /// A1.3：来源徽标只读投影，与主页卡片 / Markdown 工具栏同一 sourceBadges 语义；
    /// 兼容期保留 skill_tag，但 overlay 新 UI 只渲染 source_badges。
    #[serde(default)]
    pub source_badges: Vec<ItemSourceBadge>,
    /// Controls is an independent child WebView, so locale must travel in its
    /// own update payload rather than waiting for a later user interaction.
    #[serde(default = "default_runtime_controls_language")]
    pub language: String,
    #[serde(default)]
    pub toolbar: serde_json::Value,
}

/// 已创建的 HTML controls child 只更新内容状态；不得在此路径变更原生 bounds、
/// 可见性或焦点，否则标签菜单的短暂布局状态会触发整条 overlay 生命周期。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHtmlRuntimeControlsOverlayRequest {
    pub item_id: i64,
    pub is_favorite: bool,
    pub is_fullscreen: bool,
    #[serde(default)]
    pub is_editing: bool,
    #[serde(default)]
    pub is_primary_busy: bool,
    pub custom_tag: Option<Tag>,
    pub available_tags: Vec<Tag>,
    pub skill_tag: Option<String>,
    pub type_tag: Option<String>,
    #[serde(default)]
    pub custom_tags: Vec<Tag>,
    #[serde(default)]
    pub source_badges: Vec<ItemSourceBadge>,
    #[serde(default = "default_runtime_controls_language")]
    pub language: String,
    #[serde(default)]
    pub toolbar: serde_json::Value,
}

fn default_runtime_controls_language() -> String {
    "zh-CN".to_string()
}

/// 已创建的 HTML controls child 的原生几何更新；不重放内容状态或 show。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHtmlRuntimeControlsOverlayBoundsRequest {
    pub item_id: i64,
    pub bounds: RuntimeHostBounds,
}

/// HTML 正文查找使用独立的宿主小岛，不与右上标签 controls overlay 复用。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachHtmlFindOverlayRequest {
    pub item_id: i64,
    pub bounds: RuntimeHostBounds,
    #[serde(default)]
    pub can_replace: bool,
    #[serde(default)]
    pub replace_expanded: bool,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub count: String,
    #[serde(default)]
    pub case_sensitive: bool,
    /// 文案由主界面按当前界面语言投影给独立 child webview，避免 overlay 固定中文。
    #[serde(default)]
    pub labels: std::collections::BTreeMap<String, String>,
    /// 与 Markdown 正文搜索共用的最近三条原始搜索词；不得经过 i18n 转换。
    #[serde(default)]
    pub history: Vec<String>,
}

/// 已创建的 HTML 正文查找 child 只更新内容状态，不改变原生 bounds、可见性或焦点。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHtmlFindOverlayRequest {
    pub item_id: i64,
    #[serde(default)]
    pub can_replace: bool,
    #[serde(default)]
    pub replace_expanded: bool,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub count: String,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub labels: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub history: Vec<String>,
}

/// resize 只更新已存在 find child 的原生几何，不重放内容、show 或 focus。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHtmlFindOverlayBoundsRequest {
    pub item_id: i64,
    pub bounds: RuntimeHostBounds,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachHtmlEditToolbarOverlayRequest {
    pub item_id: i64,
    pub bounds: RuntimeHostBounds,
    pub runtime_session_id: String,
    pub generation: u64,
    pub dirty: bool,
    pub selected_data_id: Option<String>,
    pub format_state: HtmlEditToolbarFormatState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachHtmlEditLeaveConfirmOverlayRequest {
    pub item_id: i64,
    pub bounds: RuntimeHostBounds,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub request_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachSettingsOverlayRequest {
    pub bounds: RuntimeHostBounds,
    pub tab: Option<String>,
    pub mode: Option<String>,
    #[serde(default)]
    pub history_item_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHtmlRuntimeHostVisibilityRequest {
    pub item_id: i64,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHtmlRuntimeControlsOverlayVisibilityRequest {
    pub item_id: i64,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHtmlFindOverlayVisibilityRequest {
    pub item_id: i64,
    pub visible: bool,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHtmlEditToolbarOverlayVisibilityRequest {
    pub item_id: i64,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalHtmlRuntimeScriptRequest {
    pub item_id: i64,
    pub script: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchHtmlRuntimeShortcutRequest {
    pub item_id: i64,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusHtmlRuntimeHostRequest {
    pub item_id: i64,
    pub host_fullscreen: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveMarkdownContentRequest {
    pub item_id: i64,
    pub content: String,
    pub expected_file_hash: String,
    pub expected_modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveMarkdownContentResponse {
    pub item_id: i64,
    pub modified_at: String,
    pub file_hash: Option<String>,
    pub summary: Option<String>,
    pub rendered_html: Option<String>,
    pub saved: bool,
    #[serde(default)]
    pub index_synchronized: bool,
    #[serde(default)]
    pub version_incomplete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateThumbnailResponse {
    pub item_id: i64,
    /// 生成任务开始时作为目标的 desired key。
    #[serde(default)]
    pub generated_from_key: Option<String>,
    /// 任务完成时当前的 desired key；与 generated_from_key 不一致 = 任务已被丢弃。
    #[serde(default)]
    pub expected_key: Option<String>,
    /// 任务快照的 generation；提交时与当前 generation 不一致会被拒绝。
    #[serde(default)]
    pub generation: i64,
    /// true = 生成期间 desired key / generation 已变化，结果被丢弃，旧响应不得写回前端。
    #[serde(default)]
    pub discarded: bool,
    #[serde(flatten)]
    pub thumbnail: ThumbnailInfo,
}

/// 源文件 durable 落盘后索引同步的部分成功语义：
/// source_saved 恒为 true；index_synchronized=false 时必须写入 reconciliation
/// marker，绝不能把已落盘的保存伪装成失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DurableSaveSyncReport {
    pub source_saved: bool,
    pub index_synchronized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchLibraryRequest {
    pub library_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchLibraryResponse {
    pub library_id: i64,
    pub watching: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLibraryWatchersResponse {
    pub started: u64,
    pub stopped: u64,
    pub already: u64,
}

#[allow(dead_code)]
fn _retain_import(_library: Library) {}
