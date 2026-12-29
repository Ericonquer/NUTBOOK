use crate::{core::nuts, state::{AppState, NutsDropTarget}};

#[tauri::command]
pub fn nuts_review_timeline(state: tauri::State<'_, AppState>, issue_id: String) -> Result<Vec<(i64, Vec<nuts::review::Comment>)>, String> {
    nuts::review::timeline(&state.app_data_dir, &issue_id)
}

#[tauri::command]
pub fn nuts_update_issue(state: tauri::State<'_, AppState>, id: String, expected_title: String,
    expected_goal: String, title: String, goal: String) -> Result<(), String> {
    nuts::settings::update_issue(&state.app_data_dir, &id, &expected_title, &expected_goal, &title, &goal)
}

#[tauri::command]
pub async fn nuts_generate_summary(state: tauri::State<'_, AppState>, provider: String, key: String,
    platform: String, title: String, article: String) -> Result<String, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move ||
        nuts::agent::layout::summary(&dir, &provider, &key, &platform, &title, &article)
    ).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn nuts_send_file(app: tauri::AppHandle, board_id: String, item_id: i64,
    x: i64, y: i64) -> Result<String, String> {
    use crate::db::repositories::ItemRepository;
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let item = state.database.get_item_detail(item_id).map_err(|e| e.to_string())?;
        nuts::materials::send_file(&state.app_data_dir, &board_id, std::path::Path::new(&item.summary.file_path), x, y)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn nuts_agent_models(state: tauri::State<'_, AppState>, provider: String) -> Result<Vec<nuts::agent::ModelOption>, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || nuts::agent::models(&dir, &provider))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_agent_model(state: tauri::State<'_, AppState>, provider: String) -> Result<String, String> {
    nuts::agent::model(&state.app_data_dir, &provider)
}

#[tauri::command]
pub fn nuts_save_agent_model(state: tauri::State<'_, AppState>, provider: String, model: String) -> Result<String, String> {
    nuts::agent::save_model(&state.app_data_dir, &provider, &model)
}

#[tauri::command]
pub fn nuts_codex_reasoning(state: tauri::State<'_, AppState>, model: String, effort: Option<String>) -> Result<String, String> {
    nuts::agent::codex_reasoning(&state.app_data_dir, &model, effort.as_deref())
}

#[tauri::command]
pub fn nuts_agent_status(state: tauri::State<'_, AppState>, provider: Option<String>) -> Result<nuts::agent::Status, String> {
    nuts::agent::status_for(&state.app_data_dir,provider.as_deref().unwrap_or("workbuddy"))
}

#[tauri::command]
pub fn nuts_agent_disconnect(state: tauri::State<'_, AppState>, provider: Option<String>) -> Result<(), String> {
    nuts::agent::disconnect_from(&state.app_data_dir,provider.as_deref().unwrap_or("workbuddy"))
}

#[tauri::command]
pub async fn nuts_agent_connect(app: tauri::AppHandle, provider: Option<String>) -> Result<(), String> {
    use tauri::{Emitter, Manager};
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app.state::<AppState>().app_data_dir.clone();
        nuts::agent::connect_to(&dir, provider.as_deref().unwrap_or("workbuddy"), |value| { let _ = app.emit("nuts-agent-progress", serde_json::json!({"issue_id":"connect","provider":provider.as_deref().unwrap_or("workbuddy"),"event":value})); })
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub async fn nuts_agent_dispatch(app: tauri::AppHandle, issue_id: String, provider: Option<String>) -> Result<i64, String> {
    use tauri::{Emitter, Manager};
    crate::core::desktop_notifications::offer_for_task(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app.state::<AppState>().app_data_dir.clone();
        nuts::agent::dispatch_to(&dir, &issue_id, provider.as_deref().unwrap_or("workbuddy"), |value| { let _ = app.emit("nuts-agent-progress", serde_json::json!({"issue_id":issue_id,"event":value})); })
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub async fn nuts_local_schedule_status(
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<nuts::agent::scheduler::Status, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || nuts::agent::scheduler::status(&dir, &board_id))
        .await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn nuts_local_schedule_active(
    state: tauri::State<'_, AppState>,
) -> Result<Option<serde_json::Value>, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || nuts::agent::scheduler::active_event(&dir))
        .await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn nuts_set_local_schedule(
    state: tauri::State<'_, AppState>,
    board_id: String,
    provider: Option<String>,
    expected_count: Option<i64>,
) -> Result<(), String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || nuts::agent::scheduler::set(&dir, &board_id, provider.as_deref(), expected_count))
        .await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_agent_cancel(issue_id: String) -> Result<(), String> { nuts::agent::cancel(&issue_id) }

#[tauri::command]
pub async fn nuts_export_markdown(
    app: tauri::AppHandle,
    issue_id: String,
    version: i64,
    result: bool,
) -> Result<Option<std::path::PathBuf>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(destination) = rfd::FileDialog::new().pick_folder() else {
            return Ok(None);
        };
        let state = app.state::<AppState>();
        nuts::export::export(&state.app_data_dir, &issue_id, version, result, &destination).map(Some)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_search_cards(
    state: tauri::State<'_, AppState>,
    query: String,
) -> Result<Vec<nuts::board::SearchCard>, String> {
    nuts::board::search_cards(&state.app_data_dir, &query)
}

#[tauri::command]
pub fn nuts_delete_issue(state: tauri::State<'_, AppState>, id: String, delete_cards: Option<bool>) -> Result<(), String> {
    nuts::delete_issue(&state.app_data_dir, &id, delete_cards.unwrap_or(false))
}

#[tauri::command]
pub fn nuts_set_archived(state: tauri::State<'_, AppState>, id: String, archived: bool) -> Result<(), String> {
    nuts::set_archived(&state.app_data_dir, &id, archived)
}

#[tauri::command]
pub fn nuts_board_detach_card(state: tauri::State<'_, AppState>, board_id: String, issue_id: String, card_id: String, x: i64, y: i64) -> Result<(), String> {
    nuts::board::detach_card(&state.app_data_dir, &board_id, &issue_id, &card_id, x, y)
}

#[tauri::command]
pub fn nuts_claim_setup(state: tauri::State<'_, AppState>) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let directory = state.app_data_dir.clone();
    let deployed = directory.join("cli").join(if cfg!(windows) { "nutbook.exe" } else { "nutbook" });
    let cli = if cfg!(debug_assertions) {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let sibling = executable.with_file_name(if cfg!(windows) { "nutbook-cli-bin.exe" } else { "nutbook-cli-bin" });
        if sibling.is_file() { sibling } else { deployed }
    } else { deployed };
    if !cli.is_file() {
        return Err("NUTBOOK CLI is unavailable for this installation".into());
    }
    Ok((cli, directory))
}

#[tauri::command]
pub fn nuts_board_number(state: tauri::State<'_, AppState>, board_id: String) -> Result<String, String> {
    let (cli, directory) = nuts_claim_setup(state)?;
    nuts::handoff::board_number(&directory, &cli, &board_id)
}

#[tauri::command]
pub fn nuts_claim_number(state: tauri::State<'_, AppState>, issue_id: String) -> Result<String, String> {
    let (cli, directory) = nuts_claim_setup(state)?;
    nuts::handoff::publish(&directory, &cli, &issue_id)
}

#[tauri::command]
pub fn nuts_list(state: tauri::State<'_, AppState>) -> Result<Vec<nuts::Issue>, String> {
    nuts::agent::recover_interrupted(&state.app_data_dir)?;
    nuts::list(&state.app_data_dir)
}

#[tauri::command]
pub fn nuts_create(
    state: tauri::State<'_, AppState>,
    title: String,
    source_name: String,
    markdown: String,
) -> Result<String, String> {
    nuts::create(&state.app_data_dir, &title, &source_name, &markdown)
}

#[tauri::command]
pub fn nuts_draft_image(
    state: tauri::State<'_, AppState>,
    issue_id: String,
    version: i64,
    url: String,
) -> Result<Option<String>, String> {
    nuts::draft_assets::image_url(&state.app_data_dir, &issue_id, version, &url)
}

#[tauri::command]
pub fn nuts_drafts(
    state: tauri::State<'_, AppState>,
    issue_id: String,
) -> Result<Vec<nuts::Draft>, String> {
    nuts::drafts(&state.app_data_dir, &issue_id)
}

#[tauri::command]
pub fn nuts_reopen(state: tauri::State<'_, AppState>, issue_id: String) -> Result<(), String> {
    nuts::reopen(&state.app_data_dir, &issue_id)
}

#[tauri::command]
pub fn nuts_result_references(
    state: tauri::State<'_, AppState>,
    issue_id: String,
    version: i64,
) -> Result<Option<nuts::result_references::ReferenceSection>, String> {
    nuts::result_references::preview(&state.app_data_dir, &issue_id, version)
}

#[tauri::command]
pub async fn nuts_save_result(
    app: tauri::AppHandle,
    issue_id: String,
    version: i64,
    keep_references: Option<bool>,
) -> Result<crate::models::ItemSummary, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        nuts::save_result(&state.app_data_dir, &issue_id, version, keep_references, |path| {
            let path = path.to_str().ok_or("Invalid result path")?;
            let response = crate::core::cli::execute_with_app_state(
                &state,
                &crate::core::cli::CliRequest {
                    action: "add".into(),
                    path: path.into(),
                    caller_agent: None,
                    paths: None,
                },
            )
            .map_err(|error| error.message)?;
            crate::core::cli::active_item_for_path(&state.database, &response.path)
                .map_err(|error| error.message)?
                .ok_or_else(|| {
                    "The result file was saved but could not be found in the library".into()
                })
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_board_arrange(state: tauri::State<'_, AppState>, board_id: String, positions: Vec<nuts::board::BoardPlacement>) -> Result<(), String> {
    nuts::board::arrange(&state.app_data_dir, &board_id, &positions)
}

#[tauri::command]
pub async fn nuts_card_order(state: tauri::State<'_, AppState>, board_id: String, provider: String, geometry: Vec<nuts::agent::assist::CardGeometry>) -> Result<Vec<nuts::agent::assist::Topic>, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || nuts::agent::assist::card_order(&dir, &board_id, &provider, &geometry))
        .await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub async fn nuts_watch_periods(state: tauri::State<'_, AppState>, board_id: String,
    task: Option<String>, minutes: Option<i64>) -> Result<serde_json::Value, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || nuts::agent::scheduler::periods(&dir, &board_id, task.as_deref(), minutes))
        .await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub async fn nuts_board_research(state: tauri::State<'_, AppState>, board_id: String, action: String,
    generation: Option<String>, brief: Option<String>, hours: Option<i64>, provider: Option<String>) -> Result<serde_json::Value, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || nuts::agent::research::configure(&dir, &board_id, &action,
        generation.as_deref(), brief.as_deref(), hours, provider.as_deref())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn nuts_board_assist(state: tauri::State<'_, AppState>, board_id: String, action: String, generation: Option<String>) -> Result<serde_json::Value, String> {
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || nuts::agent::assist::command(&dir, &board_id, &action, generation.as_deref()))
        .await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn nuts_board_cards(
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<Vec<nuts::board::Card>, String> {
    nuts::board::list(&state.app_data_dir, &board_id)
}

#[tauri::command]
pub fn nuts_board_note(
    state: tauri::State<'_, AppState>,
    board_id: Option<String>,
    markdown: String,
    x: Option<i64>,
    y: Option<i64>,
) -> Result<String, String> {
    let title = nuts::board::note_title(&markdown);
    nuts::board::add_card(
        &state.app_data_dir,
        board_id.as_deref().unwrap_or(nuts::board::CAPTURE_INBOX),
        &title,
        &markdown,
        "note",
        board_id.as_ref().and(x.zip(y)),
        None,
        None,
    )
}

#[tauri::command]
pub fn nuts_update_note(
    state: tauri::State<'_, AppState>,
    board_id: Option<String>,
    id: String,
    expected: String,
    markdown: String,
) -> Result<(), String> {
    nuts::board::update_note(
        &state.app_data_dir,
        board_id.as_deref().unwrap_or(nuts::board::CAPTURE_INBOX),
        &id,
        &expected,
        &markdown,
    )
}

#[tauri::command]
pub fn nuts_capture_inbox(state: tauri::State<'_, AppState>) -> Result<Vec<nuts::board::Card>, String> {
    nuts::board::list(&state.app_data_dir, nuts::board::CAPTURE_INBOX)
}

#[tauri::command]
pub fn nuts_place_inbox_capture(state: tauri::State<'_, AppState>, id: String, board_id: String, x: Option<i64>, y: Option<i64>) -> Result<(), String> {
    nuts::board::place_capture(&state.app_data_dir, &id, &board_id, x.zip(y))
}

#[tauri::command]
pub async fn nuts_board_file(
    app: tauri::AppHandle,
    board_id: String,
    path: String,
    x: i64,
    y: i64,
) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        nuts::materials::import(
            &state.app_data_dir,
            &board_id,
            std::path::Path::new(&path),
            x,
            y,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn nuts_open_markdown_material(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    board_id: String,
    card_id: String,
    issue_id: Option<String>,
) -> Result<(), String> {
    let path = nuts::materials::markdown_path(&state.app_data_dir, &board_id, &card_id, issue_id.as_deref())?;
    let path = path.to_str().ok_or("Markdown material path is not valid UTF-8")?;
    super::external::external_open_enqueue(app, "nuts-material".into(), vec![path.into()])
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn nuts_open_system_material(
    app: tauri::AppHandle,
    board_id: String,
    card_id: String,
    issue_id: Option<String>,
) -> Result<(), String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let path = nuts::materials::system_path(&state.app_data_dir, &board_id, &card_id, issue_id.as_deref())?;
        crate::core::platform::open_path(&path).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_choose_materials(
    app: tauri::AppHandle,
    language: Option<String>,
) -> Option<Vec<String>> {
    use tauri::Manager;
    let text = if language.as_deref() == Some("en-US") {
        "Choose materials"
    } else {
        "选择白板素材"
    };
    let mut dialog = rfd::FileDialog::new()
        .set_title(text)
        .add_filter(text, nuts::materials::FORMATS);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.pick_files().map(|paths| {
        paths
            .into_iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect()
    })
}

#[tauri::command]
pub fn nuts_board_move(
    state: tauri::State<'_, AppState>,
    id: String,
    x: i64,
    y: i64,
) -> Result<(), String> {
    nuts::board::move_card(&state.app_data_dir, &id, x, y)
}

#[tauri::command]
pub fn nuts_board_issue(
    state: tauri::State<'_, AppState>,
    board_id: String,
    title: String,
    card_ids: Vec<String>,
    template: Option<String>,
    goal: String,
    output_format: Option<nuts::settings::OutputFormat>,
    positions: Option<Vec<nuts::board::IssueCardPosition>>,
) -> Result<String, String> {
    nuts::board::create_issue_on_board(
        &state.app_data_dir,
        &board_id,
        &title,
        &card_ids,
        template.as_deref(),
        &goal,
        positions.as_deref().unwrap_or_default(), output_format.unwrap_or_default(),
    )
}

#[tauri::command]
pub fn nuts_board_open_issue(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    nuts::board::open_issue(&state.app_data_dir, &id)
}

#[tauri::command]
pub fn nuts_board_drop_target(
    issue_id: Option<String>,
    state: tauri::State<'_, AppState>,
    webview: tauri::Webview,
    active: bool,
) -> Result<(), String> {
    if webview.label() != "main" {
        return Err("NUTS requires the main window".into());
    }
    let target = if active {
        issue_id.map_or(NutsDropTarget::Board, NutsDropTarget::Issue)
    } else {
        NutsDropTarget::Library
    };
    *state.nuts_board_drop_target.lock().map_err(|e| e.to_string())? = target;
    Ok(())
}

#[tauri::command]
pub fn nuts_references(
    state: tauri::State<'_, AppState>,
    issue_id: String,
) -> Result<Vec<nuts::references::Reference>, String> {
    nuts::references::list(&state.app_data_dir, &issue_id)
}

#[tauri::command]
pub fn nuts_adopt_reference(
    state: tauri::State<'_, AppState>,
    issue_id: String,
    id: String,
) -> Result<(), String> {
    nuts::references::adopt(&state.app_data_dir, &issue_id, &id)
}

#[tauri::command]
pub fn nuts_revoke_reference(
    state: tauri::State<'_, AppState>,
    issue_id: String,
    id: String,
) -> Result<(), String> {
    nuts::references::revoke(&state.app_data_dir, &issue_id, &id)
}

#[tauri::command]
pub fn nuts_boards(state: tauri::State<'_, AppState>, language: Option<String>) -> Result<Vec<nuts::board::Board>, String> {
    if let Some(language) = language.as_deref() {
        nuts::settings::remember_default_language(&state.app_data_dir, language)?;
    }
    nuts::board::boards(&state.app_data_dir)
}

#[tauri::command]
pub fn nuts_rename_board(state: tauri::State<'_, AppState>, board_id: String, name: String) -> Result<(), String> {
    nuts::board::rename_board(&state.app_data_dir, &board_id, &name)
}

#[tauri::command]
pub fn nuts_remove_empty_board(state: tauri::State<'_, AppState>, board_id: String, check_only: bool) -> Result<bool, String> {
    nuts::board::remove_empty_board(&state.app_data_dir, &board_id, check_only)
}

#[tauri::command]
pub fn nuts_create_board(
    state: tauri::State<'_, AppState>,
    name: String,
    scene: String,
    language: Option<String>,
    rules: Option<String>,
    skills: Option<Vec<nuts::board_files::BoardSkill>>,
) -> Result<String, String> {
    nuts::board::create_board_with_files(
        &state.app_data_dir,
        &name,
        &scene,
        language.as_deref().unwrap_or("zh-CN"),
        rules.as_deref(),
        skills.as_deref().unwrap_or_default(),
    )
}

#[tauri::command]
pub fn nuts_open_board_folder(state: tauri::State<'_, AppState>, board_id: String) -> Result<(), String> {
    let path = nuts::settings::open_folder_path(&state.app_data_dir, &board_id)?;
    crate::core::platform::open_path(&path).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn nuts_open_board_skill_folder(
    state: tauri::State<'_, AppState>,
    board_id: String,
    skill_id: String,
) -> Result<(), String> {
    let path = nuts::settings::open_skill_folder_path(&state.app_data_dir, &board_id, &skill_id)?;
    crate::core::platform::open_path(&path).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn nuts_render_skill_markdown(
    markdown: String,
    file_name: String,
    strip_first_heading: bool,
) -> Result<nuts::board_files::SkillDocumentPreview, String> {
    nuts::board_files::render_preview(&markdown, &file_name, strip_first_heading)
}

#[tauri::command]
pub async fn nuts_choose_board_skill() -> Result<Option<nuts::board_files::BoardSkill>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new().pick_folder()
            .map(|path| nuts::board_files::read_skill(&path))
            .transpose()
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_import_board_skill(
    state: tauri::State<'_, AppState>,
    board_id: String,
    skill: nuts::board_files::BoardSkill,
) -> Result<(), String> {
    nuts::settings::import_skill(&state.app_data_dir, &board_id, &skill)
}

#[tauri::command]
pub fn nuts_board_move_group(
    state: tauri::State<'_, AppState>,
    issue_id: String,
    dx: i64,
    dy: i64,
) -> Result<(), String> {
    nuts::board::move_group(&state.app_data_dir, &issue_id, dx, dy)
}

#[tauri::command]
pub fn nuts_scene_catalog(language: Option<String>) -> Result<serde_json::Value, String> {
    nuts::settings::catalog(language.as_deref().unwrap_or("zh-CN"))
}

#[tauri::command]
pub fn nuts_board_config(
    state: tauri::State<'_, AppState>,
    board_id: String,
) -> Result<serde_json::Value, String> {
    nuts::settings::config(&state.app_data_dir, &board_id)
}

#[tauri::command]
pub async fn nuts_import_rules() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown"])
            .pick_file()
            .map(|path| nuts::read_markdown(&path))
            .transpose()
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn nuts_export_rules(
    app: tauri::AppHandle,
    board_id: String,
) -> Result<Option<std::path::PathBuf>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let text = nuts::settings::export_rules(&state.app_data_dir, &board_id)?;
        let Some(path) = rfd::FileDialog::new().set_file_name("AGENTS.md")
            .add_filter("Markdown", &["md", "markdown"]).save_file() else {
            return Ok(None);
        };
        use std::io::Write;
        let parent = path.parent().ok_or("Choose an export directory")?;
        let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
        staged.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
        staged.persist(&path).map_err(|error| error.to_string())?;
        Ok(Some(path))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_save_rules(
    default_format: Option<nuts::settings::OutputFormat>,
    state: tauri::State<'_, AppState>,
    board_id: String,
    name: String,
    text: String,
    expected: i64,
) -> Result<nuts::settings::Rules, String> {
    nuts::settings::save_rules_with_format(&state.app_data_dir, &board_id, &name, &text, expected, default_format)
}

#[tauri::command]
pub fn nuts_issue_context(
    state: tauri::State<'_, AppState>,
    issue_id: String,
    language: Option<String>,
) -> Result<serde_json::Value, String> {
    nuts::settings::issue_context(
        &state.app_data_dir,
        &issue_id,
        language.as_deref().unwrap_or("zh-CN"),
    )
}

#[tauri::command]
pub fn nuts_board_link(
    issue_id: Option<String>,
    state: tauri::State<'_, AppState>,
    board_id: String,
    text: String,
    x: i64,
    y: i64,
) -> Result<String, String> {
    let url = url::Url::parse(text.trim()).map_err(|_| "Invalid web link")?;
    let host = url
        .host_str()
        .filter(|_| {
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none()
        })
        .ok_or("Enter an HTTP or HTTPS link without credentials")?;
    nuts::board::add_card(
        &state.app_data_dir,
        &board_id,
        host,
        url.as_str(),
        "link",
        Some((x, y)),
        issue_id.as_deref(),
        None,
    )
}

#[tauri::command]
pub fn nuts_board_attach_card(
    state: tauri::State<'_, AppState>,
    board_id: String,
    issue_id: String,
    card_id: String,
    x: i64,
    y: i64,
) -> Result<(), String> {
    nuts::board::attach_card(&state.app_data_dir, &board_id, &issue_id, &card_id, x, y)
}

#[tauri::command]
pub fn nuts_attach_library_item(
    state: tauri::State<'_, AppState>,
    issue_id: String,
    item_id: i64,
) -> Result<(), String> {
    use crate::db::repositories::ItemRepository;
    let item = state
        .database
        .get_item_detail(item_id)
        .map_err(|error| error.to_string())?;
    nuts::references::attach_library_item(&state.app_data_dir, &issue_id, &item.summary)
}

#[tauri::command]
pub fn nuts_remove_library_item(
    state: tauri::State<'_, AppState>,
    issue_id: String,
    path: String,
) -> Result<(), String> {
    nuts::references::remove_library_item(&state.app_data_dir, &issue_id, &path)
}

#[tauri::command]
pub fn nuts_withdraw(state: tauri::State<'_, AppState>, issue_id: String) -> Result<(), String> {
    nuts::withdraw(&state.app_data_dir, &issue_id)
}

#[tauri::command]
pub fn nuts_edit_link(state: tauri::State<'_, AppState>, board_id: String, card_id: String,
    issue_id: Option<String>, edit: nuts::link_preview::Edit) -> Result<(), String> {
    nuts::link_preview::save(&state.app_data_dir, &board_id, &card_id, issue_id.as_deref(), edit)
}

#[tauri::command]
pub async fn nuts_refresh_link_preview(app: tauri::AppHandle, card_id: String) -> Result<Option<serde_json::Value>, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if !nuts::link_preview::refresh(&state.app_data_dir, &card_id)? { return Ok(None); }
        nuts::link_preview::preview(&state.app_data_dir,&card_id).map(Some)
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_image_usage(state: tauri::State<'_, AppState>, card_id: String, board_id: String,
    issue_id: Option<String>, update: Option<(u8, String)>, scale: Option<u16>) -> Result<(u8, String, u16), String> {
    nuts::materials::image_usage(&state.app_data_dir, &card_id, &board_id, issue_id.as_deref(), update, scale)
}

#[tauri::command]
pub async fn nuts_paste_image(issue_id: Option<String>, app: tauri::AppHandle, board_id: String, data: String,
    x: i64, y: i64) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        nuts::materials::paste_image(&state.app_data_dir, &board_id, &data, x, y, issue_id.as_deref())
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn nuts_copy_material_image(
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    board_id: String,
    card_id: String,
    issue_id: Option<String>,
) -> Result<(), String> {
    if webview.label() != "main" {
        return Err("Invalid caller".into());
    }
    #[cfg(target_os = "windows")]
    let owner = webview.window().hwnd().map_err(|error| error.to_string())?.0 as usize;
    let dir = state.app_data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let image = nuts::materials::clipboard_image(&dir, &board_id, &card_id, issue_id.as_deref())?;
        let mut output = std::io::Cursor::new(Vec::new());
        image.write_to(&mut output, image::ImageFormat::Png).map_err(|error| error.to_string())?;
        #[cfg(target_os = "macos")]
        return super::formatting::write_native_image_clipboard(
            &objc2_app_kit::NSPasteboard::generalPasteboard(), output.get_ref(),
        );
        #[cfg(target_os = "windows")]
        return write_windows_material_clipboard(owner, output.get_ref(), &image);
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        Err("Native image clipboard is unavailable".into())
    }).await.map_err(|error| error.to_string())?
}

#[cfg(target_os = "windows")]
fn write_windows_material_clipboard(owner: usize, png: &[u8], image: &image::DynamicImage) -> Result<(), String> {
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        },
    };
    // CF_DIB: the 40-byte BITMAPINFOHEADER followed by bottom-up BGR
    // rows. Publish the registered PNG alongside it for alpha-aware clients.
    let width = image.width() as usize;
    let height = image.height() as usize;
    let stride = (width * 3).next_multiple_of(4);
    let mut dib = vec![0; 40 + stride * height];
    dib[..4].copy_from_slice(&40u32.to_le_bytes());
    dib[4..8].copy_from_slice(&image.width().to_le_bytes());
    dib[8..12].copy_from_slice(&image.height().to_le_bytes());
    dib[12..14].copy_from_slice(&1u16.to_le_bytes());
    dib[14..16].copy_from_slice(&24u16.to_le_bytes());
    for (source, destination) in image.to_rgb8().rows().rev().zip(dib[40..].chunks_exact_mut(stride)) {
        for (pixel, bgr) in source.zip(destination.chunks_exact_mut(3)) {
            bgr.copy_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
    }
    let write = |format: u32, data: &[u8]| -> bool {
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, data.len());
            if handle.is_null() { return false; }
            let target = GlobalLock(handle).cast::<u8>();
            if !target.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
                GlobalUnlock(handle);
                if !SetClipboardData(format, handle).is_null() { return true; }
            }
            GlobalFree(handle);
            false
        }
    };
    unsafe {
        if OpenClipboard(owner as _) == 0 { return Err("Image clipboard is busy".into()); }
        let written = if EmptyClipboard() != 0 {
            let png_format_name = [b'P' as u16, b'N' as u16, b'G' as u16, 0];
            let format = RegisterClipboardFormatW(png_format_name.as_ptr());
            let png_written = format != 0 && write(format, png);
            const CF_DIB: u32 = 8;
            write(CF_DIB, &dib) || png_written
        } else { false };
        CloseClipboard();
        written.then_some(()).ok_or_else(|| "Image clipboard write failed".into())
    }
}

#[tauri::command]
pub async fn nuts_image_thumbnail(app: tauri::AppHandle, card_id: String) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        nuts::materials::image_thumbnail(&state.app_data_dir, &card_id)
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_remove_board_cards(
    state: tauri::State<'_, AppState>,
    board_id: String,
    card_ids: Vec<String>,
    issue_id: Option<String>,
) -> Result<(), String> {
    nuts::board::remove(&state.app_data_dir, &board_id, &card_ids, issue_id.as_deref())
}


#[tauri::command]
pub async fn nuts_add_issue_file(
    app: tauri::AppHandle,
    issue_id: String,
    board_id: String,
    path: String,
) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        nuts::materials::import_for_issue(
            &state.app_data_dir, &board_id, &issue_id, std::path::Path::new(&path),
        )
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn nuts_review_history(
    state: tauri::State<'_, AppState>, issue_id: String, version: i64,
) -> Result<Vec<nuts::review::Comment>, String> {
    nuts::review::history(&state.app_data_dir, &issue_id, version)
}

#[tauri::command]
pub fn nuts_queue_review(
    state: tauri::State<'_, AppState>, issue_id: String, version: i64,
    comments: Vec<nuts::review::Comment>,
) -> Result<(), String> {
    nuts::review::queue(&state.app_data_dir, &issue_id, version, &comments)
}

#[tauri::command]
pub fn nuts_candidates(state: tauri::State<'_, AppState>, board_id: String) -> Result<Vec<nuts::candidates::Candidate>, String> {
    nuts::candidates::list(&state.app_data_dir, &board_id)
}

#[tauri::command]
pub fn nuts_candidate_decide(state: tauri::State<'_, AppState>, board_id: String, id: String, action: String) -> Result<(), String> {
    nuts::candidates::decide(&state.app_data_dir, &board_id, &id, &action)
}

#[tauri::command]
pub fn nuts_candidate_batches(state: tauri::State<'_, AppState>, board_id: String) -> Result<Vec<serde_json::Value>, String> {
    let mut rows = nuts::agent::assist::inbox(&state.app_data_dir, &board_id)?;
    for delivery in nuts::candidates::deliveries(&state.app_data_dir, &board_id)? {
        rows.push(serde_json::to_value(delivery).map_err(|e| e.to_string())?);
    }
    Ok(rows)
}

#[tauri::command]
pub fn nuts_decide_board_suggestion(state: tauri::State<'_, AppState>, board_id: String, id: String, accept: bool, positions: Vec<nuts::board::IssueCardPosition>) -> Result<Option<String>, String> {
    nuts::agent::assist::decide(&state.app_data_dir, &board_id, &id, accept, &positions)
}

#[tauri::command]
pub fn nuts_candidate_batch_decide(state: tauri::State<'_, AppState>, board_id: String, batch_id: String, candidate_ids: Vec<String>, action: String, expected_version: Option<i64>) -> Result<(), String> {
    nuts::candidates::decide_many(&state.app_data_dir, &board_id, &batch_id, &candidate_ids, &action, expected_version)
}

#[tauri::command]
pub fn nuts_candidate_restore(state: tauri::State<'_, AppState>, board_id: String, id: String, removed_card_id: String) -> Result<(), String> {
    nuts::candidates::restore_removed(&state.app_data_dir, &board_id, &id, &removed_card_id)
}

#[tauri::command]
pub fn nuts_candidate_create_issue(state: tauri::State<'_, AppState>, board_id: String, id: String, expected_card_id: Option<String>, expected_version: i64, title: String, template: Option<String>, goal: String, output_format: Option<nuts::settings::OutputFormat>) -> Result<String, String> {
    nuts::candidates::create_issue(&state.app_data_dir, &board_id, &id, expected_card_id.as_deref(), expected_version, &title, template.as_deref(), &goal, output_format.unwrap_or_default())
}

#[tauri::command]
pub fn nuts_candidate_request_revision(state: tauri::State<'_, AppState>, board_id: String, id: String, expected_version: i64, feedback: String) -> Result<(), String> {
    nuts::candidates::request_revision(&state.app_data_dir, &board_id, &id, expected_version, &feedback)
}

#[tauri::command]
pub fn nuts_candidate_withdraw_revision(state: tauri::State<'_, AppState>, board_id: String, id: String, version: i64) -> Result<(), String> {
    nuts::candidates::withdraw_revision(&state.app_data_dir, &board_id, &id, version)
}

#[tauri::command]
pub async fn nuts_create_design(
    app: tauri::AppHandle, webview: tauri::Webview,
    board_id: String, title: String, goal: String,
    item_id: Option<i64>, expected_file_hash: Option<String>,
    issue_id: Option<String>, version: Option<i64>,
    output_format: nuts::settings::OutputFormat,
) -> Result<String, String> {
    use crate::db::repositories::ItemRepository;
    use nuts::design::{create, Source};
    use tauri::Manager;
    if webview.label() != "main" { return Err("Invalid caller".into()); }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dir = &state.app_data_dir;
        match (item_id, expected_file_hash, issue_id, version) {
            (Some(id), Some(hash), None, None) => {
                let item = state.database.get_item_detail(id).map_err(|e| e.to_string())?.summary;
                if item.file_type != "markdown" { return Err("Choose a Markdown file".into()); }
                create(dir,&board_id,&title,&goal,Source::Document(std::path::Path::new(&item.file_path),&hash),nuts::settings::OutputFormat::Html)
            }
            (None,None,Some(id),None) => create(dir,&board_id,&title,&goal,Source::Materials(&id),output_format),
            (None,None,Some(id),Some(v)) => create(dir,&board_id,&title,&goal,Source::Draft(&id,v),output_format),
            _ => Err("Invalid design source".into()),
        }
    }).await.map_err(|e|e.to_string())?
}
