use crate::db::repositories::ItemRepository;
// Native contextual actions. Content webviews can request editing menus only;
// file actions are resolved by the trusted main page against its current item.
use std::sync::Mutex;
use tauri::{menu::{ContextMenu, Menu, MenuItem, PredefinedMenuItem}, Manager};

#[derive(Default)]
pub struct ContextState(pub Mutex<Option<PendingMenu>>, pub Mutex<String>);
pub struct PendingMenu {
    menu: Menu<tauri::Wry>,
    owner: String,
    token: String,
    actions: Vec<String>,
}

#[tauri::command]
pub async fn show_context_menu(app: tauri::AppHandle, webview: tauri::Webview, kind: String,
    token: String, language: Option<String>, selected: bool, favorite: Option<bool>) -> Result<(), String> {
    if token.len() > 80 || !token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return Err("Invalid menu token".into()); }
    let trusted = webview.label() == "main";
    let kind = if trusted { kind.as_str() } else if kind == "edit" { "edit" } else { "read" };
    let saved_language = app.state::<ContextState>().1.lock().map_err(|_| "Language unavailable")?.clone();
    let en = language.as_deref().unwrap_or(&saved_language) == "en-US";
    let label = |zh, english| if en { english } else { zh };
    let menu = Menu::new(&app).map_err(|e| e.to_string())?;
    let mut actions = Vec::new();
    let mut add = |action: &str, text: &str, enabled: bool| -> Result<(), String> {
        let id = format!("context:{token}:{action}");
        let item = MenuItem::with_id(&app, id, text, enabled, None::<&str>).map_err(|e| e.to_string())?;
        menu.append(&item).map_err(|e| e.to_string())?;
        actions.push(action.to_string()); Ok(())
    };
    if matches!(kind, "nuts-board-link-card" | "nuts-issue-link-card" | "nuts-link-material") {
        add("nuts-open-link", label("打开链接", "Open Link"), true)?;
        add("nuts-copy-link", label("复制链接", "Copy Link"), true)?;
        add("nuts-edit-link", label("编辑链接信息", "Edit Link"), true)?;
        add("nuts-refresh-link", label("刷新预览", "Refresh Preview"), true)?;
        if kind != "nuts-link-material" {
            add("nuts-link-layout", label("卡片布局…", "Card Layout…"), true)?;
        }
    }
    let kind = match kind {
        "nuts-board-link-card" => "nuts-board-card",
        "nuts-issue-link-card" => "nuts-issue-card",
        "nuts-link-material" => "nuts-issue-material-static",
        other => other,
    };
    match kind {
        "file" => {
            add("multi-select", label("多选", "Select Multiple"), true)?;
            add("open", label("打开", "Open"), true)?;
            add("favorite", if favorite.unwrap_or(false) { label("取消收藏", "Remove from Favorites") } else { label("收藏", "Add to Favorites") }, true)?;
            add("copy-path", label("复制路径", "Copy Path"), true)?;
            add("reveal", label("在文件管理器中显示", "Show in File Manager"), true)?;
        }
        "selected-files" => add("choose-board", label("发送到白板…", "Send to Board…"), true)?,
        "tab" => add("close-tab", label("关闭标签页", "Close Tab"), true)?,
        "nuts-board" | "nuts-board-card" | "nuts-board-image-card" | "nuts-board-note-card" => {
            if kind == "nuts-board-note-card" {
                add("nuts-edit-note", label("编辑灵感", "Edit Idea"), true)?;
            }
            if kind == "nuts-board-image-card" {
                add("nuts-copy-image", label("复制图片", "Copy Image"), true)?;
                add("nuts-open-image", label("打开图片", "Open Image"), true)?;
            }
            if kind != "nuts-board" {
                add("nuts-remove-card", label("移除卡片", "Remove Card"), true)?;
            }
            add("nuts-note", label("记一条 NUT", "Write a NUT"), true)?;
            add("nuts-material", label("添加素材", "Add Materials"), true)?;
            add("nuts-fit", label("适应内容", "Fit Content"), true)?;
        }
        "nuts-issue-card" | "nuts-issue-image-card" | "nuts-issue-note-card" | "nuts-library-card" | "nuts-issue-group" => {
            if kind == "nuts-issue-note-card" {
                add("nuts-edit-note", label("编辑灵感", "Edit Idea"), true)?;
            }
            if kind == "nuts-issue-image-card" {
                add("nuts-copy-image", label("复制图片", "Copy Image"), true)?;
                add("nuts-open-image", label("打开图片", "Open Image"), true)?;
            }
            add("nuts-open-issue", label("打开议题", "Open Issue"), true)?;
            if matches!(kind, "nuts-issue-card" | "nuts-issue-image-card" | "nuts-issue-note-card") {
                add("nuts-detach-card", label("移回白板", "Move to Board"), true)?;
            }
            if matches!(kind, "nuts-issue-card" | "nuts-issue-image-card" | "nuts-issue-note-card" | "nuts-library-card") {
                add("nuts-remove-card", label("移除卡片", "Remove Card"), true)?;
            }
            add("nuts-fit", label("适应内容", "Fit Content"), true)?;
            if kind == "nuts-issue-group" {
                add("nuts-arrange-issue", label("整理卡片", "Arrange Cards"), true)?;
                add("nuts-derive-issue", label("衍生议题", "Create a related issue"), true)?;
                add("nuts-delete-issue", label("删除议题", "Delete Issue"), true)?;
            }
        }
        "nuts-issue-list" | "nuts-issue-archive-list" => {
            add("nuts-search-issues", label("搜索议题", "Search Issues"), true)?;
            let archive_label = if kind == "nuts-issue-list" {
                label("查看已归档议题", "View Archived Issues")
            } else {
                label("返回看板", "Back to Board View")
            };
            add("nuts-toggle-issue-archive", archive_label, true)?;
        }
        "nuts-issue-list-card" => {
            add("nuts-open-issue", label("打开议题", "Open Issue"), true)?;
            add("nuts-derive-issue", label("衍生议题", "Create a related issue"), true)?;
            add("nuts-copy-issue-id", label("复制议题 ID", "Copy Issue ID"), true)?;
            add("nuts-delete-issue", label("删除议题", "Delete Issue"), true)?;
        }
        "nuts-issue-page" => {
            if selected {
                menu.append(&PredefinedMenuItem::copy(&app, Some(label("复制", "Copy"))).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            }
            add("nuts-add-issue-material", label("添加素材", "Add Materials"), true)?;
            add("nuts-derive-issue", label("衍生议题", "Create a related issue"), true)?;
            add("nuts-copy-issue-id", label("复制议题 ID", "Copy Issue ID"), true)?;
            add("nuts-delete-issue", label("删除议题", "Delete Issue"), true)?;
        }
        "nuts-issue-material" | "nuts-issue-material-static" | "nuts-issue-image-material" => {
            if kind == "nuts-issue-material" {
                add("nuts-open-issue-material", label("打开素材", "Open Material"), true)?;
            } else if kind == "nuts-issue-image-material" {
                add("nuts-copy-image", label("复制图片", "Copy Image"), true)?;
                add("nuts-open-issue-material", label("打开图片", "Open Image"), true)?;
            }
            add("nuts-remove-issue-material", label("移除素材", "Remove Material"), true)?;
        }
        "app" => {
            add("add-folder", label("添加文件夹", "Add Folder"), true)?;
            add("add-file", label("添加文件", "Add File"), true)?;
            menu.append(&PredefinedMenuItem::separator(&app).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            add("rescan-library", label("重新扫描资料库", "Rescan Library"), true)?;
        }
        _ => {
            if kind == "edit" {
                add("undo", label("撤销", "Undo"), true)?;
                add("redo", label("重做", "Redo"), true)?;
                menu.append(&PredefinedMenuItem::separator(&app).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                menu.append(&PredefinedMenuItem::cut(&app, Some(label("剪切", "Cut"))).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            }
            // Native responder actions preserve the focused editor and selection.
            if selected || kind == "edit" {
                menu.append(&PredefinedMenuItem::copy(&app, Some(label("复制", "Copy"))).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            }
            if kind == "edit" {
                menu.append(&PredefinedMenuItem::paste(&app, Some(label("粘贴", "Paste"))).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            }
            menu.append(&PredefinedMenuItem::select_all(&app, Some(label("全选", "Select All"))).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            add("find", label("正文搜索", "Find in Document"), true)?;
        }
    }
    if kind == "file" {
        let state = app.state::<crate::state::AppState>();
        let boards = crate::core::nuts::board::boards(&state.app_data_dir).unwrap_or_default();
        let submenu = tauri::menu::Submenu::new(&app, label("发送到白板", "Send to Board"), true)
            .map_err(|e| e.to_string())?;
        for (action, name) in boards.into_iter().map(|b| (format!("board-{}", b.id), b.name))
            .chain(std::iter::once(("board-new".into(), label("＋ 新建白板", "+ New Board").into()))) {
            let item = MenuItem::with_id(&app, format!("context:{token}:{action}"), name.replace('&', "&&"), true, None::<&str>)
                .map_err(|e| e.to_string())?;
            submenu.append(&item)
                .map_err(|e| e.to_string())?;
            actions.push(action);
        }
        menu.append(&submenu).map_err(|e| e.to_string())?;
    }
    *app.state::<ContextState>().0.lock().map_err(|_| "Menu state unavailable")? = Some(PendingMenu {
        menu: menu.clone(), owner: webview.label().into(), token, actions,
    });
    menu.popup(webview.window()).map_err(|e| e.to_string())
}

pub fn dispatch(app: &tauri::AppHandle, id: &str) -> bool {
    if !id.starts_with("context:") { return false; }
    let state = app.state::<ContextState>();
    let Ok(pending) = state.0.lock() else { return true; };
    let Some(entry) = pending.as_ref() else { return true; };
    let prefix = format!("context:{}:", entry.token);
    let Some(action) = id.strip_prefix(&prefix) else { return true; };
    if !entry.actions.iter().any(|a| a == action) { return true; }
    let script = format!("window.__NUTBOOK_CONTEXT_ACTION__?.({}, {});", serde_json::to_string(&entry.token).unwrap(), serde_json::to_string(action).unwrap());
    if let Some(owner) = app.get_webview(&entry.owner) { let _ = owner.eval(&script); }
    // Retain the native menu until the next request; its event can precede popup return.
    let _ = &entry.menu;
    true
}

#[tauri::command]
pub fn set_native_ui_language(app: tauri::AppHandle, webview: tauri::Webview, language: String) -> Result<(), String> {
    if webview.label() != "main" { return Err("Main page only".into()); }
    *app.state::<ContextState>().1.lock().map_err(|_| "Language unavailable")? = language;
    Ok(())
}

#[tauri::command]
pub fn context_find_in_document(app: tauri::AppHandle, webview: tauri::Webview) -> Result<(), String> {
    let state = app.state::<ContextState>();
    let pending = state.0.lock().map_err(|_| "Menu unavailable")?;
    if !pending.as_ref().is_some_and(|p| p.owner == webview.label() && p.actions.iter().any(|a| a == "find")) { return Err("No active context".into()); }
    if let Some(main) = app.get_webview("main") { main.eval("window.__NUTBOOK_CONTEXT_FIND__?.();").map_err(|e| e.to_string())?; }
    Ok(())
}

#[tauri::command]
pub fn reveal_context_item(state: tauri::State<'_, crate::state::AppState>, webview: tauri::Webview, item_id: i64) -> Result<(), String> {
    if webview.label() != "main" { return Err("Main page only".into()); }
    let item = state.get_item_detail(item_id).map_err(|e| e.to_string())?;
    let path = std::path::Path::new(&item.summary.file_path);
    crate::core::platform::reveal_file(path).map_err(|error| error.to_string())
}
