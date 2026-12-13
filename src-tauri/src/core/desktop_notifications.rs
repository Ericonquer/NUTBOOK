use crate::db::repositories::ItemRepository;
use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use tauri::{
    menu::{Menu, MenuItemBuilder, PredefinedMenuItem, Submenu, SubmenuBuilder},
    tray::TrayIcon,
    AppHandle, Manager, Wry,
};

use crate::{errors::AppError, state::AppState};

const MENU_MESSAGE_LIMIT: i64 = 5;
const MENU_PREFIX: &str = "desktop_notification:";
const PERMISSION_ITEM: &str = "desktop_notifications_permission";
const SETTINGS_ITEM: &str = "desktop_notifications_settings";

const HEADER_ITEM: &str = "desktop_notifications_header";

struct InboxMenu {
    root: Menu<Wry>,
    divider: PredefinedMenuItem<Wry>,
    settings: Option<Submenu<Wry>>,
    tray: TrayIcon<Wry>,
}

pub fn install_menu(app: &AppHandle, root: Menu<Wry>, tray: TrayIcon<Wry>) -> tauri::Result<()> {
    let divider = PredefinedMenuItem::separator(app)?;
    let settings = if system::available() {
        let submenu = SubmenuBuilder::new(app, "系统通知").build()?;
        root.prepend_items(&[&submenu, &divider])?;
        Some(submenu)
    } else {
        None
    };
    app.manage(InboxMenu {
        root,
        divider,
        settings,
        tray,
    });
    refresh_menu(app, language_is_english());
    Ok(())
}

#[derive(Clone, Copy)]
pub enum Outcome {
    Success,
    Warning,
    Failure,
}

impl Outcome {
    fn code(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Failure => "failure",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Task {
    Pdf,
    Html,
    Markdown,
    LongImage,
    Png,
    PowerPoint,
    Wechat,
    Weibo,
    X,
    Review,
    DocumentRevision,
}

impl Task {
    fn code(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Markdown => "markdown",
            Self::LongImage => "long_image",
            Self::Png => "png",
            Self::PowerPoint => "powerpoint",
            Self::Wechat => "wechat",
            Self::Weibo => "weibo",
            Self::X => "x",
            Self::Review => "nuts_review",
            Self::DocumentRevision => "document_revision",
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Detail,
    Files {
        paths: Vec<PathBuf>,
    },
    Draft {
        platform: String,
        url: String,
        #[serde(default)]
        job_id: Option<String>,
    },
    DocumentRevision { item_id: i64 },
    Review {
        issue_id: String,
        version: i64,
    },
}

fn label(english: bool, task: &str, result: &str) -> String {
    if task == "document_revision" {
        return match (english, result) {
            (true, "success") => "Document revision applied",
            (false, "success") => "文档修订已写回",
            (true, _) => "Document revision needs attention",
            (false, _) => "文档修订需要处理",
        }.into();
    }
    if task == "nuts_review" {
        return if english {
            "NUTS draft ready for review"
        } else {
            "NUTS 稿件待审"
        }
        .into();
    }

    if matches!(task, "wechat" | "weibo" | "x") {
        let platform = match (task, english) {
            ("wechat", true) => "WeChat",
            ("wechat", false) => "公众号",
            ("weibo", true) => "Weibo",
            ("weibo", false) => "微博",
            _ => "X",
        };
        return match (english, result) {
            (true, "success") => format!("{platform} draft saved"),
            (true, "warning") => format!("{platform} draft save unconfirmed"),
            (true, _) => format!("{platform} draft delivery failed"),
            (false, "success") => format!("{platform}草稿已保存"),
            (false, "warning") => format!("{platform}草稿保存待确认"),
            (false, _) => format!("{platform}草稿发送失败"),
        };
    }
    let format = match (english, task) {
        (_, "html") => "HTML",
        (_, "markdown") => "Markdown",
        (_, "png") => "PNG",
        (_, "powerpoint") => "PowerPoint",
        (true, "long_image") => "Long image",
        (false, "long_image") => "长图",
        (true, "editable_html") => "Editable HTML conversion",
        (false, "editable_html") => "可编辑 HTML 转换",
        _ => "PDF",
    };
    if task == "editable_html" {
        return match (english, result) {
            (true, "success") => format!("{format} complete"),
            (true, "warning") => format!("{format} needs attention"),
            (true, _) => format!("{format} failed"),
            (false, "success") => format!("{format}完成"),
            (false, "warning") => format!("{format}需要检查"),
            (false, _) => format!("{format}失败"),
        };
    }
    match (english, result) {
        (true, "success") => format!("{format} exported"),
        (true, "warning") => format!("{format} exported with warnings"),
        (true, _) => format!("{format} export failed"),
        (false, "success") => format!("{format} 已导出"),
        (false, "warning") => format!("{format} 已导出，有警告"),
        (false, _) => format!("{format} 导出失败"),
    }
}

struct Entry {
    id: String,
    title: String,
    result: String,
    task: String,
    action: Action,
    detail: String,
    unread: bool,
}

fn read_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        title: row.get(1)?,
        result: row.get(2)?,
        task: row.get(3)?,
        action: serde_json::from_str(&row.get::<_, String>(6)?).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                6,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        detail: row.get(4)?,
        unread: row.get(5)?,
    })
}

const ENTRY_COLUMNS: &str = "id, title, result, task, detail, read_at IS NULL, action_json";

pub fn setup(app: &AppHandle) {
    app.manage(ReviewInbox::default());
    system::install(app);
}

pub fn refresh_menu(app: &AppHandle, english: bool) {
    if let Err(error) = update_menu(app, english) {
        eprintln!("NUTBOOK notification menu: {error}");
    }
}

fn update_menu(app: &AppHandle, english: bool) -> Result<(), Box<dyn std::error::Error>> {
    let Some(menu) = app.try_state::<InboxMenu>() else {
        return Ok(());
    };
    let conn = app
        .state::<AppState>()
        .database
        .connection()
        .map_err(|_| std::io::Error::other("notification database unavailable"))?;
    let mut statement = conn.prepare(&format!(
        "SELECT {ENTRY_COLUMNS} FROM desktop_notifications WHERE task != 'editable_html'
         AND (read_at IS NULL OR id IN (
             SELECT id FROM desktop_notifications
             WHERE read_at IS NOT NULL AND task != 'editable_html'
             ORDER BY created_at DESC, rowid DESC
             LIMIT MAX(0, ?1 - (SELECT COUNT(*) FROM desktop_notifications
                               WHERE read_at IS NULL AND task != 'editable_html'))
         ))
         ORDER BY read_at IS NOT NULL, created_at DESC, rowid DESC"
    ))?;
    let entries = statement
        .query_map([MENU_MESSAGE_LIMIT], read_entry)?
        .collect::<Result<Vec<_>, _>>()?;
    let unread = entries.iter().filter(|entry| entry.unread).count();
    let tooltip = match (english, unread) {
        (_, 0) => "NUTBOOK".into(),
        (true, _) => format!("NUTBOOK · Unread messages: {unread}"),
        (false, _) => format!("NUTBOOK · {unread} 条未读消息"),
    };
    menu.tray.set_tooltip(Some(tooltip))?;
    #[cfg(target_os = "macos")]
    menu.tray.set_title(match unread {
        0 => Some(String::new()),
        1..=99 => Some(unread.to_string()),
        _ => Some("99+".to_string()),
    })?;

    let root = &menu.root;
    let items = root.items()?;
    let old_count = items
        .iter()
        .take_while(|item| {
            let id = item.id().as_ref();
            id == HEADER_ITEM || id.starts_with(MENU_PREFIX) || item.id() == menu.divider.id()
        })
        .count();
    for index in (0..old_count).rev() {
        root.remove_at(index)?;
    }
    if !entries.is_empty() {
        let title = match (english, unread) {
            (true, 0) => "Recent messages".into(),
            (false, 0) => "最近消息".into(),
            (true, _) => format!("Messages ({unread} unread)"),
            (false, _) => format!("消息（{unread} 条未读）"),
        };
        root.insert(
            &MenuItemBuilder::with_id(HEADER_ITEM, title)
                .enabled(false)
                .build(app)?,
            0,
        )?;
        for (index, entry) in entries.iter().enumerate() {
            let marker = if entry.unread { "• " } else { "" };
            let (status, subject) = match (&entry.action, english) {
                (Action::Review { version, .. }, false) => (
                    "内容待审".into(),
                    format!("「{}」第 {version} 版", entry.title),
                ),
                (Action::Review { version, .. }, true) => (
                    "Ready for review".into(),
                    format!("“{}” Version {version}", entry.title),
                ),
                _ => (
                    label(english, &entry.task, &entry.result),
                    entry.title.clone(),
                ),
            };
            let title = format!("{marker}{status} · {subject}");
            let item =
                MenuItemBuilder::with_id(format!("{MENU_PREFIX}{}", entry.id), title).build(app)?;
            root.insert(&item, index + 1)?;
        }
        if menu.settings.is_none() {
            root.insert(&menu.divider, entries.len() + 1)?;
        }
    }
    if let Some(settings_menu) = &menu.settings {
        settings_menu.set_text(if english {
            "System notifications"
        } else {
            "系统通知"
        })?;
        for index in (0..settings_menu.items()?.len()).rev() {
            settings_menu.remove_at(index)?;
        }
        let enable = if english {
            "Enable system notifications"
        } else {
            "开启系统通知"
        };
        let settings = if english {
            "Notification settings"
        } else {
            "通知设置"
        };
        settings_menu.append(&MenuItemBuilder::with_id(PERMISSION_ITEM, enable).build(app)?)?;
        settings_menu.append(&MenuItemBuilder::with_id(SETTINGS_ITEM, settings).build(app)?)?;
    }
    Ok(())
}

pub fn menu_event(app: &AppHandle, id: &str) {
    match id {
        PERMISSION_ITEM => {
            finish_permission_offer(&app.state::<AppState>());
            tauri::async_runtime::spawn(report_menu_permission());
        }
        SETTINGS_ITEM => system::settings(),
        _ => {
            if let Some(id) = id.strip_prefix(MENU_PREFIX) {
                open(app.clone(), id.to_string());
            }
        }
    }
}

#[tauri::command]
pub fn desktop_notification_offer(state: tauri::State<'_, AppState>) -> Result<bool, AppError> {
    if !system::available() {
        return Ok(false);
    }
    notification_offer_pending(&state)
}

fn notification_offer_pending(state: &AppState) -> Result<bool, AppError> {
    state.database.connection()?.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM desktop_notification_preferences WHERE key = 'offered')",
        [], |row| row.get(0),
    ).map_err(|_| AppError::DatabaseError)
}

pub fn offer_for_task(app: &AppHandle) {
    if !system::available() {
        return;
    }
    let host = app.clone();
    let _ = app.run_on_main_thread(move || {
        if !is_foreground(&host) {
            return;
        }
        let available = notification_offer_pending(&host.state::<AppState>());
        if available.is_ok_and(|pending| pending) {
            if let Some(main) = host.get_webview("main") {
                let _ = main.eval("window.__NUTBOOK_DESKTOP_PERMISSION_OFFER__?.()");
            }
        }
    });
}

#[tauri::command]
pub fn desktop_notification_offer_shown(webview: tauri::Webview) {
    if webview.label() == "main" && is_foreground(webview.app_handle()) {
        finish_permission_offer(&webview.state::<AppState>());
    }
}

fn finish_permission_offer(state: &AppState) {
    let result = state.database.connection().and_then(|conn| {
        conn.execute(
            "INSERT OR IGNORE INTO desktop_notification_preferences VALUES ('offered')",
            [],
        )
        .map_err(|_| AppError::DatabaseError)
    });
    if let Err(error) = result {
        eprintln!("NUTBOOK notification preferences: {error}");
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationPermission {
    Unavailable,
    BannerEnabled,
    NotificationsEnabled,
    SettingsRequired,
}

#[tauri::command]
pub async fn request_desktop_notification_permission(
    state: tauri::State<'_, AppState>,
) -> Result<NotificationPermission, AppError> {
    finish_permission_offer(&state);
    Ok(system::request_permission().await)
}

#[tauri::command]
pub fn open_desktop_notification_settings() {
    system::settings();
}

async fn report_menu_permission() {
    let status = system::request_permission().await;
    let english = language_is_english();
    let (title, description) = match (english, &status) {
        (true, NotificationPermission::BannerEnabled) => {
            ("System notifications", "Notification banners are enabled.")
        }
        (false, NotificationPermission::BannerEnabled) => ("系统通知", "已开启系统通知横幅。"),
        (true, NotificationPermission::NotificationsEnabled) => {
            ("System notifications", "System notifications are enabled.")
        }
        (false, NotificationPermission::NotificationsEnabled) => ("系统通知", "已允许系统通知。"),
        (true, NotificationPermission::SettingsRequired) => (
            "System notifications",
            "Enable notifications and a banner style for NUTBOOK in System Settings.",
        ),
        (false, NotificationPermission::SettingsRequired) => (
            "系统通知",
            "请在系统设置中为 NUTBOOK 允许通知，并选择横幅或提醒样式。",
        ),
        (true, NotificationPermission::Unavailable) => (
            "System notifications",
            "Could not read notification settings.",
        ),
        (false, NotificationPermission::Unavailable) => ("系统通知", "无法读取系统通知状态。"),
    };
    if matches!(
        status,
        NotificationPermission::BannerEnabled | NotificationPermission::NotificationsEnabled
    ) {
        show_detail(english, title, description).await;
        return;
    }
    let (settings, cancel) = if english {
        ("Open Notification Settings", "Cancel")
    } else {
        ("打开通知设置", "取消")
    };
    let response = rfd::AsyncMessageDialog::new()
        .set_title(title)
        .set_description(description)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            settings.into(),
            cancel.into(),
        ))
        .show()
        .await;
    if response == rfd::MessageDialogResult::Custom(settings.into()) {
        system::settings();
    }
}

#[tauri::command]
pub fn deliver_desktop_notification_in_system(webview: tauri::Webview, id: String) {
    if webview.label() != "main" || id.len() > 90 {
        return;
    }
    let state = webview.state::<AppState>();
    let result = state.database.connection().and_then(|connection| {
        connection
            .query_row(
                "SELECT task, result FROM desktop_notifications WHERE id = ?1 AND read_at IS NULL",
                [&id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(|_| AppError::DatabaseError)
    });
    if let Ok(Some((task, result))) = result {
        let message = label(language_is_english(), &task, &result);
        system::deliver(&id, "NUTBOOK", &message, true);
    }
}

#[tauri::command]
pub fn open_desktop_notification(app: AppHandle, id: String) {
    open(app, id);
}

pub fn record(
    app: &AppHandle,
    task: Task,
    id: &str,
    title: &str,
    outcome: Outcome,
    action: Action,
    detail: &str,
) {
    let result = app.state::<AppState>().database.connection().and_then(|connection| {
        insert(&connection, task, id, title, outcome, &action, detail)
    });
    match result {
        Ok(false) => {}
        Ok(true) => present(app, task, id, outcome),
        Err(error) => eprintln!("NUTBOOK notification persistence: {error}"),
    }
}

pub fn record_document_revision(app: &AppHandle, revision: &str, item_id: i64, html: bool, problem: Option<&str>) {
    let id = format!("revision-{revision}");
    let state = app.state::<AppState>();
    let title = state.get_item_detail(item_id).ok().map(|item| item.summary.file_name).unwrap_or_default();
    let outcome = if problem.is_some() { Outcome::Warning } else { Outcome::Success };
    let stored = state.database.connection().and_then(|connection| insert(
        &connection, Task::DocumentRevision, &id, &title, outcome,
        &Action::DocumentRevision { item_id }, problem.unwrap_or_default(),
    ));
    if !matches!(stored, Ok(true)) { return; }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let message = label(language_is_english(), "document_revision", outcome.code());
        if html || !is_foreground(&handle) {
            system::deliver(&id, "NUTBOOK", &format!("{title} · {message}"), html);
        } else if let Some(main) = handle.get_webview("main") {
            let payload = serde_json::json!({"id":id,"message":message});
            let _ = main.eval(format!("window.__NUTBOOK_DESKTOP_MESSAGE__?.({payload});"));
        }
        refresh_menu(&handle, language_is_english());
    });
}

fn insert(
    connection: &rusqlite::Connection,
    task: Task,
    id: &str,
    title: &str,
    outcome: Outcome,
    action: &Action,
    detail: &str,
) -> Result<bool, AppError> {
    let action_json = serde_json::to_string(action).map_err(|_| AppError::InternalError)?;
    connection
        .execute(
            "INSERT INTO desktop_notifications (id, title, task, result, action_json, detail)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(id) DO NOTHING",
            params![id, title, task.code(), outcome.code(), action_json, detail],
        )
        .map(|changed| changed == 1)
        .map_err(|_| AppError::DatabaseError)
}

fn present(app: &AppHandle, task: Task, id: &str, outcome: Outcome) {
    let id = id.to_owned();
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let app = &app_handle;
        let english = language_is_english();
        refresh_menu(app, english);
        let message = label(english, task.code(), outcome.code());
        if is_foreground(app) {
            if let Some(main) = app.get_webview("main") {
                let payload = serde_json::json!({ "id": id, "message": message });
                let _ = main.eval(format!("window.__NUTBOOK_DESKTOP_MESSAGE__?.({payload});"));
            }
        } else {
            system::deliver(&id, "NUTBOOK", &message, false);
        }
    });
}

pub fn record_export<T>(
    app: &AppHandle,
    task: Task,
    id: &str,
    title: &str,
    result: &Result<T, AppError>,
    exported: impl FnOnce(&T) -> (Vec<PathBuf>, &[String]),
) {
    if let Some((outcome, action, detail)) = export_notification(result, exported) {
        record(app, task, id, title, outcome, action, &detail);
    }
}

fn export_notification<T>(
    result: &Result<T, AppError>,
    exported: impl FnOnce(&T) -> (Vec<PathBuf>, &[String]),
) -> Option<(Outcome, Action, String)> {
    match result {
        Ok(response) => {
            let (paths, warnings) = exported(response);
            let outcome = if warnings.is_empty() {
                Outcome::Success
            } else {
                Outcome::Warning
            };
            Some((outcome, Action::Files { paths }, warnings.join("\n")))
        }
        Err(AppError::ExportCancelled) => None,
        Err(error) => Some((Outcome::Failure, Action::Detail, error.to_string())),
    }
}

fn summarize_export_warnings(detail: &str, english: bool) -> String {
    const VISIBLE_WARNINGS: usize = 4;
    let mut warnings = Vec::new();
    let mut counts = std::collections::HashMap::new();
    for line in detail.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let count = counts.entry(line).or_insert(0usize);
        if *count == 0 && warnings.len() < VISIBLE_WARNINGS {
            warnings.push(line);
        }
        *count += 1;
    }
    let mut summary: Vec<String> = warnings
        .iter()
        .map(|line| {
            let count = counts[line];
            let line = if line.chars().count() > 96 {
                let start: String = line.chars().take(47).collect();
                let end_start = line.char_indices().rev().nth(47).unwrap().0;
                format!("{start}…{}", &line[end_start..])
            } else {
                line.to_string()
            };
            if count == 1 {
                line
            } else if english {
                format!("{line} ({count} occurrences)")
            } else {
                format!("{line}（共 {count} 次）")
            }
        })
        .collect();
    let remaining = counts.len() - warnings.len();
    if remaining > 0 {
        summary.push(if english {
            format!("{remaining} more distinct warnings")
        } else {
            format!("另有 {remaining} 项不同的警告")
        });
    }
    summary.join("\n")
}

#[cfg(test)]
mod exception_tests {
    use super::*;

    #[test]
    fn desktop_notification_cancelled_export_has_no_result() {
        let cancelled: Result<(), AppError> = Err(AppError::ExportCancelled);
        assert!(export_notification(&cancelled, |_| panic!("cancel has no outputs")).is_none());
    }

    #[test]
    fn desktop_notification_compacts_existing_export_warnings() {
        let missing = "图片无法读取：/samples/image.svg";
        let detail = [missing; 160].join("\n");
        assert_eq!(
            summarize_export_warnings(&detail, false),
            format!("{missing}（共 160 次）")
        );
        assert_eq!(
            summarize_export_warnings("one\ntwo\nthree\nfour\nfive\none\nfive\nsix", true),
            "one (2 occurrences)\ntwo\nthree\nfour\n2 more distinct warnings"
        );
        let long_path = format!("图片无法读取：/{}/image.svg", "目录/".repeat(120));
        let summary = summarize_export_warnings(&long_path, false);
        assert_eq!(summary.chars().count(), 96);
        assert!(summary.starts_with("图片无法读取："));
        assert!(summary.ends_with("/image.svg"));
    }

    #[test]
    fn desktop_notification_startup_summary_clears_only_matching_count_once() {
        use std::sync::atomic::Ordering;
        let inbox = ReviewInbox::default();
        inbox.startup_count.store(4, Ordering::Release);
        assert!(!inbox.acknowledge_startup_summary(0));
        assert!(!inbox.acknowledge_startup_summary(3));
        assert_eq!(inbox.startup_count.load(Ordering::Acquire), 4);
        assert!(inbox.acknowledge_startup_summary(4));
        assert_eq!(inbox.startup_count.load(Ordering::Acquire), 0);
        assert!(!inbox.acknowledge_startup_summary(4));
    }

    #[test]
    fn desktop_notification_review_batch_rolls_back_and_retries_as_one_unit() {
        let mut connection = rusqlite::Connection::open_in_memory().unwrap();
        connection
            .execute_batch(include_str!("../../migrations/0011_desktop_notifications.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../../migrations/0012_desktop_notification_actions.sql"))
            .unwrap();
        assert!(persist_review_batch(&mut connection, 10, Vec::new()).unwrap().is_empty());
        connection
            .execute_batch(
                "CREATE TRIGGER fail_second_review BEFORE INSERT ON desktop_notifications
                 WHEN NEW.id = 'nuts:second:1' BEGIN SELECT RAISE(ABORT, 'test failure'); END;",
            )
            .unwrap();
        let pending = || {
            ["first", "second"]
                .into_iter()
                .map(|name| crate::core::nuts::PendingReviewNotification {
                    issue_id: name.into(),
                    title: name.into(),
                    version: 1,
                })
                .collect()
        };
        let snapshot = |db: &rusqlite::Connection| {
            db.query_row(
                "SELECT sequence, (SELECT COUNT(*) FROM desktop_notifications)
                 FROM desktop_notification_cursors WHERE source = 'nuts'",
                [],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )
            .unwrap()
        };
        assert!(persist_review_batch(&mut connection, 12, pending()).is_err());
        assert_eq!(snapshot(&connection), (10, 0));
        connection.execute_batch("DROP TRIGGER fail_second_review").unwrap();
        let inserted = persist_review_batch(&mut connection, 12, pending()).unwrap();
        assert_eq!(inserted, ["nuts:first:1", "nuts:second:1"]);
        assert_eq!(snapshot(&connection), (12, 2));
        assert!(persist_review_batch(&mut connection, 12, pending()).unwrap().is_empty());
        assert_eq!(snapshot(&connection), (12, 2));
    }

    #[test]
    fn desktop_notification_revision_acknowledges_only_the_opened_item() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        connection
            .execute_batch(include_str!("../../migrations/0011_desktop_notifications.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../../migrations/0012_desktop_notification_actions.sql"))
            .unwrap();
        insert(&connection, Task::DocumentRevision, "revision-first", "sample.md",
            Outcome::Success, &Action::DocumentRevision { item_id: 17 }, "").unwrap();
        insert(&connection, Task::DocumentRevision, "revision-other", "different.md",
            Outcome::Success, &Action::DocumentRevision { item_id: 17 }, "").unwrap();
        insert(&connection, Task::Review, "nuts:issue:1", "Review",
            Outcome::Success, &Action::Review { issue_id: "issue".into(), version: 1 }, "").unwrap();

        assert_eq!(update_read_at(&connection, "revision-first", Some(18)).unwrap(), 0);
        assert_eq!(update_read_at(&connection, "nuts:issue:1", Some(17)).unwrap(), 0);
        assert_eq!(update_read_at(&connection, "revision-first", Some(17)).unwrap(), 1);
        assert_eq!(update_read_at(&connection, "revision-first", Some(17)).unwrap(), 0);
        let remaining = connection
            .query_row("SELECT COUNT(*) FROM desktop_notifications WHERE read_at IS NULL", [], |row| row.get::<_, i64>(0))
            .unwrap();
        assert_eq!(remaining, 2);
        assert_eq!(update_read_at(&connection, "nuts:issue:1", None).unwrap(), 1);
    }

    #[test]
    fn desktop_notification_missing_export_cannot_be_opened() {
        let output = tempfile::tempdir().unwrap();
        let file = output.path().join("moved.png");
        let result = open_export_outputs(&[file]);
        assert!(result.is_err());
    }
}

fn is_foreground(app: &AppHandle) -> bool {
    app.get_window("main").is_some_and(|window| {
        window.is_visible().unwrap_or(false)
            && !window.is_minimized().unwrap_or(true)
            && window.is_focused().unwrap_or(false)
    })
}

static ENGLISH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn localize(app: &AppHandle, english: bool) {
    ENGLISH.store(english, std::sync::atomic::Ordering::Relaxed);
    refresh_menu(app, english);
}

fn language_is_english() -> bool {
    ENGLISH.load(std::sync::atomic::Ordering::Relaxed)
}

fn present_in_main(app: &AppHandle, script: String) {
    let host = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = host.get_window("main") {
            #[cfg(target_os = "macos")]
            let _ = host.show();
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
        // The main window also hosts native child webviews when reading HTML.
        if let Some(main) = host.get_webview("main") {
            let _ = main.eval(script);
        }
    });
}

fn open(app: AppHandle, id: String) {
    if id.len() > 90 {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let db = &app.state::<AppState>().database;
        let result = db.connection().and_then(|conn| {
            conn.query_row(
                &format!("SELECT {ENTRY_COLUMNS} FROM desktop_notifications WHERE id = ?1"),
                [&id],
                read_entry,
            )
            .optional()
            .map_err(|_| AppError::DatabaseError)
        });
        let entry = match result {
            Ok(Some(entry)) => entry,
            Ok(None) => return,
            Err(error) => {
                eprintln!("NUTBOOK reading notification: {error}");
                return;
            }
        };
        let english = language_is_english();
        let title = label(english, &entry.task, &entry.result);
        let mut detail = entry.detail;
        if let Action::DocumentRevision { item_id } = &entry.action {
            let request = serde_json::json!({
                "id": id,
                "itemId": item_id,
                "review": entry.result != "success"
            });
            present_in_main(&app, format!("window.__NUTBOOK_OPEN_REVISED_DOCUMENT__?.({request});"));
            return;
        }

        if let Action::Review { issue_id, version } = &entry.action {
            match crate::core::nuts::review_notification_is_current(
                &app.state::<AppState>().app_data_dir,
                issue_id,
                *version,
            ) {
                Ok(true) => {}
                Ok(false) => {
                    show_detail(
                        english,
                        &title,
                        if english {
                            "This draft is no longer awaiting review."
                        } else {
                            "这版稿件已不在待审状态。"
                        },
                    )
                    .await;
                    mark_read(&app, &id);
                    return;
                }
                Err(error) => {
                    eprintln!("NUTBOOK checking review notification: {error}");
                    show_detail(english, &title, if english {
                        "Could not check the draft. Please try again."
                    } else {
                        "暂时无法查看稿件状态，请重试。"
                    }).await;
                    return;
                }
            }
            if let Ok(mut inbox) = app.state::<ReviewInbox>().intents.lock() {
                if !inbox.iter().any(|intent| intent.id == id) {
                    inbox.push_back(ReviewIntent {
                        id,
                        issue_id: issue_id.clone(),
                        version: *version,
                    });
                }
            }
            present_in_main(&app, "window.__NUTBOOK_DESKTOP_REVIEWS__?.()".into());
            return;
        }

        if let Action::Draft {
            platform,
            url,
            job_id,
        } = &entry.action
        {
            let host = app.clone();
            let data = app.state::<AppState>().app_data_dir.clone();
            let (platform, url, run, job_id) =
                (platform.clone(), url.clone(), id.clone(), job_id.clone());
            let opened = tauri::async_runtime::spawn_blocking(move || {
                crate::commands::wechat_delivery::view_from_notification(
                    host,
                    data,
                    &platform,
                    &url,
                    &run,
                    job_id.as_deref(),
                )
            })
            .await
            .is_ok_and(|result| result.is_ok());
            if !opened {
                show_detail(english, &title, if english {
                    "Could not open the draft in the publishing session. If another draft is open, close its viewing window and try again. You can also use View draft in NUTBOOK."
                } else {
                    "无法在发布会话中打开这份草稿。如果有其他草稿窗口打开，请关闭后再试，也可用 NUTBOOK 内的「查看草稿」。"
                }).await;
                return;
            }
        }

        if let Action::Files { paths } = entry.action {
            let file_list = paths
                .iter()
                .filter_map(|path| path.file_name())
                .map(|name| name.to_string_lossy())
                .collect::<Vec<_>>()
                .join("\n");
            let opened = tauri::async_runtime::spawn_blocking(move || open_export_outputs(&paths))
                .await
                .is_ok_and(|result| result.is_ok());
            if !opened {
                let message = if english {
                    "An output could not be located. It may have been moved or deleted."
                } else {
                    "有输出文件无法定位，可能已移动或删除。"
                };
                show_detail(english, &title, &format!("{message}\n\n{file_list}")).await;
                return;
            }
            if entry.result != "success" {
                detail = summarize_export_warnings(&detail, english);
            }
        }
        if !detail.is_empty() || entry.result != "success" {
            show_detail(english, &title, &detail).await;
        }
        mark_read(&app, &id);
    });
}

fn update_read_at(connection: &rusqlite::Connection, id: &str, revision_item_id: Option<i64>) -> rusqlite::Result<usize> {
    connection.execute(
        "UPDATE desktop_notifications SET read_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1 AND read_at IS NULL
         AND (?2 IS NULL OR (
             task = 'document_revision'
             AND json_extract(action_json, '$.item_id') = ?2
         ))",
        params![id, revision_item_id],
    )
}

fn mark_read(app: &AppHandle, id: &str) {
    mark_read_for_item(app, id, None);
}

fn mark_read_for_item(app: &AppHandle, id: &str, revision_item_id: Option<i64>) {
    let db = &app.state::<AppState>().database;
    match db.connection().and_then(|conn| {
        update_read_at(&conn, id, revision_item_id).map_err(|_| AppError::DatabaseError)
    }) {
        Ok(0) => {}
        Ok(_) => {
            let menu_app = app.clone();
            let _ = app.run_on_main_thread(move || refresh_menu(&menu_app, language_is_english()));
        }
        Err(error) => eprintln!("NUTBOOK marking notification read: {error}"),
    }
}

#[tauri::command]
pub fn desktop_revision_opened(webview: tauri::Webview, id: String, item_id: i64) {
    if webview.label() == "main" && id.starts_with("revision-") && id.len() <= 90 {
        mark_read_for_item(webview.app_handle(), &id, Some(item_id));
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewIntent {
    id: String,
    issue_id: String,
    version: i64,
}

#[derive(Default)]
struct ReviewInbox {
    intents: std::sync::Mutex<std::collections::VecDeque<ReviewIntent>>,
    frontend_ready: std::sync::atomic::AtomicBool,
    startup_count: std::sync::atomic::AtomicUsize,
}

impl ReviewInbox {
    fn acknowledge_startup_summary(&self, count: usize) -> bool {
        use std::sync::atomic::Ordering;
        count > 0
            && self
                .startup_count
                .compare_exchange(count, 0, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
    }
}

#[tauri::command]
pub fn desktop_review_summary_shown(webview: tauri::Webview, count: usize) -> bool {
    webview.label() == "main"
        && is_foreground(webview.app_handle())
        && webview.state::<ReviewInbox>().acknowledge_startup_summary(count)
}

#[tauri::command]
pub fn desktop_review_next(webview: tauri::Webview) -> Option<ReviewIntent> {
    if webview.label() != "main" {
        return None;
    }
    let inbox = webview.state::<ReviewInbox>();
    inbox
        .frontend_ready
        .store(true, std::sync::atomic::Ordering::Release);
    let intent = inbox.intents.lock().ok()?.pop_front();
    intent
}

#[tauri::command]
pub fn desktop_review_clear_intents(webview: tauri::Webview) -> bool {
    if webview.label() != "main" {
        return false;
    }
    let inbox = webview.state::<ReviewInbox>();
    let Ok(mut intents) = inbox.intents.lock() else {
        return false;
    };
    intents.clear();
    true
}

#[tauri::command]
pub fn desktop_review_opened(webview: tauri::Webview, id: String, issue_id: String, version: i64) {
    if webview.label() != "main" || id != format!("nuts:{issue_id}:{version}") {
        return;
    }
    // The main view has opened this version or reported it obsolete while
    // draining the queue. A newer draft must not invalidate this receipt.
    mark_read(webview.app_handle(), &id);
}

pub fn start_review_watcher(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let data = app.state::<AppState>().app_data_dir.clone();
        if let Err(error) = crate::core::nuts::prepare_review_notifications(&data) {
            eprintln!("NUTBOOK review notification startup: {error}");
            return;
        }
        let mut startup = true;
        loop {
            match scan_reviews(&app, startup) {
                Ok(()) => startup = false,
                Err(error) => eprintln!("NUTBOOK review notification poll: {error}"),
            }
            let inbox = app.state::<ReviewInbox>();
            use std::sync::atomic::Ordering;
            let ready = inbox.frontend_ready.load(Ordering::Acquire);
            let queued = inbox
                .intents
                .lock()
                .is_ok_and(|intents| !intents.is_empty());
            if ready && queued {
                if let Some(main) = app.get_webview("main") {
                    let _ = main.eval("window.__NUTBOOK_DESKTOP_REVIEWS__?.()");
                }
            }
            if ready && inbox.startup_count.load(Ordering::Acquire) > 0 {
                let host = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if !is_foreground(&host) {
                        return;
                    }
                    if let Some(main) = host.get_webview("main") {
                        let count = host
                            .state::<ReviewInbox>()
                            .startup_count
                            .load(Ordering::Acquire);
                        if count > 0 {
                            let _ = main.eval(format!(
                                "window.__NUTBOOK_DESKTOP_REVIEW_SUMMARY__?.({count})"
                            ));
                        }
                    }
                });
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    });
}

fn scan_reviews(app: &AppHandle, startup: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut connection = state
        .database
        .connection()
        .map_err(|error| error.to_string())?;
    let cursor = connection
        .query_row(
            "SELECT sequence FROM desktop_notification_cursors WHERE source = 'nuts'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let (latest, pending) = crate::core::nuts::review_notifications(&state.app_data_dir, cursor)?;
    if cursor == Some(latest) {
        return Ok(());
    }
    let inserted = persist_review_batch(&mut connection, latest, pending)?;
    if startup {
        app.state::<ReviewInbox>()
            .startup_count
            .fetch_add(inserted.len(), std::sync::atomic::Ordering::Release);
    } else {
        for id in &inserted {
            present(app, Task::Review, id, Outcome::Success);
        }
    }
    if startup || inserted.is_empty() {
        let host = app.clone();
        let _ = app.run_on_main_thread(move || refresh_menu(&host, language_is_english()));
    }
    Ok(())
}

fn persist_review_batch(
    connection: &mut rusqlite::Connection,
    latest: i64,
    pending: Vec<crate::core::nuts::PendingReviewNotification>,
) -> Result<Vec<String>, String> {
    let transaction = connection.transaction().map_err(|error| error.to_string())?;
    let mut inserted = Vec::new();
    for item in pending {
        let id = format!("nuts:{}:{}", item.issue_id, item.version);
        let action = Action::Review {
            issue_id: item.issue_id,
            version: item.version,
        };
        if insert(
            &transaction,
            Task::Review,
            &id,
            &item.title,
            Outcome::Success,
            &action,
            "",
        )
        .map_err(|error| error.to_string())?
        {
            inserted.push(id);
        }
    }
    transaction
        .execute(
            "INSERT INTO desktop_notification_cursors VALUES ('nuts', ?1)
             ON CONFLICT(source) DO UPDATE SET sequence = excluded.sequence",
            [latest],
        )
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(inserted)
}

pub fn validated_draft_url(platform: &str, value: &str) -> Option<String> {
    let mut url = url::Url::parse(value).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let numeric = |id: &str| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    let valid = match (platform, url.host_str(), url.path()) {
        ("wechat", Some("mp.weixin.qq.com"), "/cgi-bin/appmsg") => {
            let parameters: Vec<_> = url
                .query_pairs()
                .filter(|(key, _)| {
                    matches!(
                        key.as_ref(),
                        "appmsgid" | "action" | "t" | "type" | "isMul" | "lang"
                    )
                })
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect();
            if !parameters
                .iter()
                .any(|(key, value)| key == "appmsgid" && numeric(value))
            {
                return None;
            }
            url.query_pairs_mut().clear().extend_pairs(parameters);
            url.set_fragment(None);
            true
        }
        ("weibo", Some("card.weibo.com"), "/article/v5/editor") => {
            url.query().is_none()
                && url
                    .fragment()
                    .and_then(|fragment| fragment.strip_prefix("/draft/"))
                    .is_some_and(numeric)
        }
        ("x", Some("x.com"), path) => {
            url.query().is_none()
                && url.fragment().is_none()
                && path
                    .strip_prefix("/compose/articles/edit/")
                    .is_some_and(numeric)
        }
        _ => false,
    };
    valid.then(|| url.into())
}

async fn show_detail(english: bool, title: &str, detail: &str) {
    let button = if english { "OK" } else { "确定" };
    rfd::AsyncMessageDialog::new()
        .set_title(title)
        .set_description(detail)
        .set_buttons(rfd::MessageButtons::OkCustom(button.into()))
        .show()
        .await;
}

fn open_export_outputs(paths: &[PathBuf]) -> std::io::Result<()> {
    let missing = || std::io::Error::other("output is no longer a file");
    let first = paths.first().ok_or_else(missing)?;
    if paths.iter().any(|path| !path.is_file()) {
        return Err(missing());
    }
    if paths.len() > 1 {
        if let Some(parent) = first
            .parent()
            .filter(|parent| paths.iter().all(|path| path.parent() == Some(*parent)))
        {
            return crate::core::platform::open_path(parent);
        }
    }
    reveal_output(first)
}

fn reveal_output(path: &Path) -> std::io::Result<()> {
    #[cfg(not(windows))]
    let canonical = path.canonicalize()?;
    #[cfg(not(windows))]
    let path = canonical.as_path();
    if !path.is_file() {
        return Err(std::io::Error::other("output is no longer a file"));
    }
    #[cfg(any(target_os = "macos", windows))]
    return crate::core::platform::reveal_file(path);
    #[cfg(not(any(target_os = "macos", windows)))]
    crate::core::platform::open_path(path)
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    use std::{
        ffi::{c_char, c_int, c_void, CStr, CString},
        sync::{
            atomic::{AtomicBool, Ordering},
            OnceLock,
        },
    };

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static AVAILABLE: AtomicBool = AtomicBool::new(false);

    extern "C" {
        fn nutbook_notifications_install() -> bool;
        fn nutbook_notifications_request_permission(
            callback: extern "C" fn(c_int, *mut c_void),
            context: *mut c_void,
        );
        fn nutbook_notifications_deliver(
            id: *const c_char,
            title: *const c_char,
            body: *const c_char,
            allow_in_foreground: bool,
        );
    }

    pub(super) fn install(app: &AppHandle) {
        let _ = APP.set(app.clone());
        AVAILABLE.store(
            unsafe { nutbook_notifications_install() },
            Ordering::Relaxed,
        );
    }

    pub(super) fn available() -> bool {
        AVAILABLE.load(Ordering::Relaxed)
    }

    pub(super) async fn request_permission() -> NotificationPermission {
        use tauri::async_runtime::{channel, Sender};

        if !available() {
            return NotificationPermission::Unavailable;
        }

        extern "C" fn complete(status: c_int, context: *mut c_void) {
            // The native bridge calls this exactly once, including error and unavailable paths.
            let sender = unsafe { Box::from_raw(context.cast::<Sender<NotificationPermission>>()) };
            let status = match status {
                1 => NotificationPermission::BannerEnabled,
                2 => NotificationPermission::SettingsRequired,
                _ => NotificationPermission::Unavailable,
            };
            let _ = sender.try_send(status);
        }

        let (sender, mut receiver) = channel(1);
        unsafe {
            nutbook_notifications_request_permission(
                complete,
                Box::into_raw(Box::new(sender)).cast(),
            )
        };
        receiver
            .recv()
            .await
            .unwrap_or(NotificationPermission::Unavailable)
    }

    pub(super) fn settings() {
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.Notifications-Settings.extension")
            .spawn();
    }

    pub(super) fn deliver(id: &str, title: &str, body: &str, allow_in_foreground: bool) {
        if available() {
            let (Ok(id), Ok(title), Ok(body)) =
                (CString::new(id), CString::new(title), CString::new(body))
            else {
                return;
            };
            unsafe {
                nutbook_notifications_deliver(id.as_ptr(), title.as_ptr(), body.as_ptr(), allow_in_foreground)
            };
        }
    }

    #[no_mangle]
    extern "C" fn nutbook_notification_open(identifier: *const c_char) {
        if let Some(app) = APP.get() {
            if !identifier.is_null() {
                if let Ok(id) = unsafe { CStr::from_ptr(identifier) }.to_str() {
                    open(app.clone(), id.to_owned());
                }
            }
        }
    }
}

#[cfg(windows)]
#[path = "desktop_notifications_windows.rs"]
mod windows_native;

#[cfg(windows)]
pub fn prepare_windows_process() {
    if windows_native::installed() {
        windows_native::set_process_identity();
    }
}

#[cfg(windows)]
pub fn configure_windows_notification_shortcut(path: &std::path::Path) -> Result<(), String> {
    windows_native::configure_shortcut(path).map_err(|error| error.to_string())
}

#[cfg(windows)]
mod system {
    use super::{
        open,
        windows_native::{self, Command},
        AppHandle, NotificationPermission,
    };
    use std::sync::{mpsc, Arc, OnceLock};

    static COMMANDS: OnceLock<mpsc::Sender<Command>> = OnceLock::new();

    pub(super) fn install(app: &AppHandle) {
        if !windows_native::installed() {
            return;
        }
        let app = app.clone();
        let (commands, pending) = mpsc::channel();
        if COMMANDS.set(commands).is_err() {
            return;
        }
        std::thread::spawn(move || {
            let click = Arc::new(move |id| open(app.clone(), id));
            if let Err(error) = windows_native::serve(pending, click) {
                eprintln!("NUTBOOK Windows notification activation: {error}");
            }
        });
    }

    pub(super) fn available() -> bool {
        COMMANDS.get().is_some()
    }

    pub(super) async fn request_permission() -> NotificationPermission {
        let (reply, receiver) = mpsc::channel();
        if !COMMANDS
            .get()
            .is_some_and(|sender| sender.send(Command::Settings(reply)).is_ok())
        {
            return NotificationPermission::Unavailable;
        }
        let enabled = tauri::async_runtime::spawn_blocking(move || {
            receiver
                .recv_timeout(std::time::Duration::from_secs(3))
                .ok()
                .flatten()
        })
        .await
        .ok()
        .flatten();
        match enabled {
            Some(true) => NotificationPermission::NotificationsEnabled,
            Some(false) => NotificationPermission::SettingsRequired,
            None => NotificationPermission::Unavailable,
        }
    }

    pub(super) fn settings() {
        let _ = crate::core::platform::open_shell("ms-settings:notifications");
    }

    pub(super) fn deliver(id: &str, title: &str, body: &str, _: bool) {
        if let Some(sender) = COMMANDS.get() {
            let _ = sender.send(Command::Send {
                id: id.into(),
                title: title.into(),
                body: body.into(),
            });
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod system {
    use super::{AppHandle, NotificationPermission};

    pub(super) fn install(_: &AppHandle) {}
    pub(super) fn available() -> bool {
        false
    }
    pub(super) async fn request_permission() -> NotificationPermission {
        NotificationPermission::Unavailable
    }
    pub(super) fn settings() {}
    pub(super) fn deliver(_: &str, _: &str, _: &str, _: bool) {}
}
