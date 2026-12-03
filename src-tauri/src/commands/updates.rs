use tauri::Emitter;
#[cfg(target_os = "macos")]
use tauri::Manager;
use crate::{
    commands::window::open_downloaded_installer,
    core::update::{
        build_update_response, download_and_verify_update, fetch_latest_github_release, report_download_progress,
    },
    errors::AppError,
    models::{
        CheckForUpdatesRequest, DownloadAndInstallUpdateRequest, SetAutoCheckUpdatesRequest,
        UpdateCheckResponse, UpdateSettings,
    },
    state::AppState,
};

#[tauri::command]
pub fn get_update_settings(
    state: tauri::State<'_, AppState>,
) -> Result<UpdateSettings, AppError> {
    state.update_settings()
}

#[tauri::command]
pub fn set_auto_check_updates_enabled(
    state: tauri::State<'_, AppState>,
    payload: SetAutoCheckUpdatesRequest,
) -> Result<UpdateSettings, AppError> {
    state.set_auto_check_updates_enabled(payload.enabled)
}

#[tauri::command]
pub async fn check_for_updates(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: Option<CheckForUpdatesRequest>,
) -> Result<UpdateCheckResponse, AppError> {
    let request = payload.unwrap_or(CheckForUpdatesRequest {
        force: false,
        checked_at: None,
    });
    let settings = state.update_settings()?;
    let current_version = app.package_info().version.to_string();
    let checked_at = request
        .checked_at
        .clone()
        .or_else(crate::core::update::current_timestamp_string);

    if !settings.auto_check_enabled && !request.force {
        return Ok(UpdateCheckResponse {
            current_version,
            latest_version: settings.last_known_latest_version,
            release_url: settings.last_known_release_url,
            release_notes: settings.last_known_release_notes,
            has_update: false,
            checked_at: settings.last_checked_at,
            status: "disabled".to_string(),
            error: None,
            candidate: None,
        });
    }

    let release = tauri::async_runtime::spawn_blocking(fetch_latest_github_release)
        .await
        .map_err(|_| AppError::InternalError)?;

    let mut next_settings = settings;
    next_settings.last_checked_at = checked_at.clone();

    match release {
        Ok(release) => {
            next_settings.last_known_latest_version = Some(release.tag_name.clone());
            next_settings.last_known_release_url = Some(release.html_url.clone());
            next_settings.last_known_release_notes = Some(release.body.clone());
            state.save_update_settings(&next_settings)?;
            let _ = app.emit("update-settings-changed", ());
            Ok(build_update_response(
                &current_version,
                Some(&release),
                checked_at,
                None,
            ))
        }
        Err(message) => {
            state.save_update_settings(&next_settings)?;
            let _ = app.emit("update-settings-changed", ());
            #[cfg(target_os = "macos")]
            if request.force {
                use crate::core::macos_update::StagedUpdate;
                let progress = state.update_download_progress()?;
                let staged = app.state::<StagedUpdate>();
                let staged = staged.0.lock().map_err(|_| AppError::InternalError)?;
                if let Some(update) = staged.as_ref().filter(|update| {
                    progress.phase == "ready" && progress.tag == update.candidate.tag
                }) {
                    return Ok(UpdateCheckResponse {
                        current_version,
                        latest_version: Some(update.candidate.tag.clone()),
                        release_url: Some(update.release_url.clone()),
                        release_notes: Some(update.release_notes.clone()),
                        has_update: true,
                        checked_at,
                        status: "available".to_string(),
                        error: None,
                        candidate: Some(update.candidate.clone()),
                    });
                }
            }
            Ok(UpdateCheckResponse {
                current_version,
                latest_version: next_settings.last_known_latest_version,
                release_url: next_settings.last_known_release_url,
                release_notes: next_settings.last_known_release_notes,
                has_update: false,
                checked_at,
                status: "error".to_string(),
                error: Some(message),
                candidate: None,
            })
        }
    }
}

#[tauri::command]
pub fn get_update_download_progress(state: tauri::State<'_, AppState>) -> Result<crate::models::UpdateDownloadProgress, AppError> {
    state.update_download_progress()
}

#[tauri::command]
pub async fn download_and_install_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    payload: DownloadAndInstallUpdateRequest,
) -> Result<bool, AppError> {
    state.begin_update_download()?;
    let current_version = app.package_info().version.to_string();
    let app_for_download = app.clone();
    let tag = payload.tag;
    let asset_key = payload.asset_key;
    report_download_progress(&app, &tag, &asset_key, "metadata", 0, None, None);
    let task_tag = tag.clone();
    let task_key = asset_key.clone();
    let task = tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        if task_key == crate::core::macos_update::asset_key() {
            use crate::core::macos_update::{prepare, StagedUpdate};
            let prepared = prepare(&app_for_download, &task_tag)?;
            let staged = app_for_download.state::<StagedUpdate>();
            *staged.0.lock().map_err(|_| AppError::InternalError)? = Some(prepared);
            return Ok("ready");
        }
        let (cache_dir, installer_path) =
            download_and_verify_update(&app_for_download, &current_version, &task_tag, &task_key)?;
        open_downloaded_installer(&cache_dir, &installer_path)?;
        Ok("opened")
    })
    .await;
    let result = task.map_err(|_| AppError::InternalError).and_then(|result| result);
    let snapshot = state.update_download_progress().unwrap_or_default();
    report_download_progress(&app, &tag, &asset_key, result.as_ref().copied().unwrap_or("error"), snapshot.downloaded_bytes, snapshot.total_bytes, result.as_ref().err().map(|error| error.to_string()));
    state.finish_update_download();
    result?;
    Ok(true)
}
