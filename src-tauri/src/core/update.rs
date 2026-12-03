use std::{
    cmp::Ordering,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{
        GitHubRelease, GitHubReleaseAsset, UpdateCandidate, UpdateCheckResponse,
        UpdateDownloadProgress, UpdateSettings,
    },
};

const GITHUB_REPOSITORY: &str = "Ericonquer/NUTBOOK";
const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/Ericonquer/NUTBOOK/releases/latest";
const MAX_INSTALLER_SIZE: u64 = 2 * 1024 * 1024 * 1024;
const UPDATE_EVENT: &str = "update-download-progress";

fn release_api_base() -> &'static str {
    #[cfg(target_os = "macos")]
    if let Some(origin) = option_env!("NUTBOOK_UPDATE_TEST_ORIGIN") {
        let parsed = url::Url::parse(origin).expect("invalid update test origin");
        assert_eq!(parsed.host_str(), Some("127.0.0.1"));
        assert_eq!(parsed.scheme(), "http");
        return origin;
    }
    LATEST_RELEASE_URL.strip_suffix("/latest").unwrap()
}

#[derive(Debug, Clone, Copy)]
struct PlatformAssetSpec {
    key: &'static str,
    suffix: &'static str,
}

fn platform_asset_spec() -> Option<PlatformAssetSpec> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some(PlatformAssetSpec {
            key: "macos-aarch64-dmg",
            suffix: "_aarch64.dmg",
        }),
        ("macos", "x86_64") => Some(PlatformAssetSpec {
            key: "macos-x86_64-dmg",
            suffix: "_x64.dmg",
        }),
        ("windows", "x86_64") => Some(PlatformAssetSpec {
            key: "windows-x86_64-nsis",
            suffix: "_x64-setup.exe",
        }),
        _ => None,
    }
}

fn expected_asset_name(tag: &str, spec: PlatformAssetSpec) -> String {
    format!(
        "NUTBOOK_{}{}",
        tag.trim_start_matches(['v', 'V']),
        spec.suffix
    )
}

fn parse_version_parts(version: &str) -> Option<Vec<u64>> {
    let normalized = version.trim().trim_start_matches(['v', 'V']);
    if normalized.is_empty() {
        return None;
    }

    normalized
        .split(['.', '-'])
        .next()
        .and_then(|_| {
            normalized
                .split('.')
                .map(|part| {
                    let numeric = part
                        .chars()
                        .take_while(|character| character.is_ascii_digit())
                        .collect::<String>();
                    if numeric.is_empty() {
                        None
                    } else {
                        numeric.parse::<u64>().ok()
                    }
                })
                .collect::<Option<Vec<_>>>()
        })
        .filter(|parts| !parts.is_empty())
}

pub fn compare_release_versions(current: &str, latest: &str) -> Option<Ordering> {
    let mut current_parts = parse_version_parts(current)?;
    let mut latest_parts = parse_version_parts(latest)?;
    let len = current_parts.len().max(latest_parts.len());
    current_parts.resize(len, 0);
    latest_parts.resize(len, 0);
    Some(latest_parts.cmp(&current_parts))
}

pub fn load_update_settings(path: &Path) -> Result<UpdateSettings, AppError> {
    if !path.exists() {
        return Ok(UpdateSettings::default());
    }
    let raw = fs::read_to_string(path).map_err(|_| AppError::IoError)?;
    serde_json::from_str::<UpdateSettings>(&raw).map_err(|_| AppError::InvalidParams)
}

pub fn save_update_settings(path: &Path, settings: &UpdateSettings) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| AppError::IoError)?;
    }
    let raw = serde_json::to_string_pretty(settings).map_err(|_| AppError::InternalError)?;
    fs::write(path, raw).map_err(|_| AppError::IoError)
}

pub fn current_timestamp_string() -> Option<String> {
    Some(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_secs()
            .to_string(),
    )
}

fn github_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .build()
}

// Installer bodies may take minutes on a healthy connection. Limit connection
// setup and each stalled read, rather than the lifetime of the whole transfer.
fn installer_agent(read_timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(read_timeout)
        .timeout_write(Duration::from_secs(30))
        .build()
}

fn copy_installer(
    mut reader: impl Read,
    mut writer: impl Write,
    expected_size: u64,
    checksum: &str,
    mut progress: impl FnMut(u64),
) -> Result<(), AppError> {
    let mut hasher = Sha256::new();
    let mut downloaded = 0_u64;
    let mut last_progress = None;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer).map_err(|error| {
            AppError::UpdateFailed(format!(
                "installer download was interrupted after {downloaded}/{expected_size} bytes ({:?}): {error}",
                error.kind()
            ))
        })?;
        if count == 0 { break; }
        downloaded = downloaded.checked_add(count as u64).ok_or_else(|| {
            AppError::UpdateFailed("installer is too large".to_string())
        })?;
        if downloaded > expected_size || downloaded > MAX_INSTALLER_SIZE {
            return Err(AppError::UpdateFailed("installer exceeds its declared size".to_string()));
        }
        writer.write_all(&buffer[..count]).map_err(|_| AppError::IoError)?;
        hasher.update(&buffer[..count]);
        let now = Instant::now();
        if downloaded == expected_size || last_progress.is_none_or(|last| now.duration_since(last) >= Duration::from_millis(250)) {
            progress(downloaded);
            last_progress = Some(now);
        }
    }
    writer.flush().map_err(|_| AppError::IoError)?;
    if downloaded != expected_size {
        return Err(AppError::UpdateFailed("installer download size did not match release metadata".to_string()));
    }
    if format!("{:x}", hasher.finalize()) != checksum {
        return Err(AppError::UpdateFailed("installer checksum did not match the release checksum".to_string()));
    }
    Ok(())
}

pub fn fetch_latest_github_release() -> Result<GitHubRelease, String> {
    github_agent()
        .get(&format!("{}/latest", release_api_base()))
        .set("User-Agent", "Nutbook Update Checker")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| error.to_string())?
        .into_json::<GitHubRelease>()
        .map_err(|error| error.to_string())
}

pub fn fetch_github_release_by_tag(tag: &str) -> Result<GitHubRelease, String> {
    if !tag.starts_with('v')
        || !tag[1..]
            .chars()
            .all(|character| character.is_ascii_digit() || character == '.')
    {
        return Err("invalid release tag".to_string());
    }
    let url = format!("{}/tags/{tag}", release_api_base());
    github_agent()
        .get(&url)
        .set("User-Agent", "Nutbook Update Installer")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| error.to_string())?
        .into_json::<GitHubRelease>()
        .map_err(|error| error.to_string())
}

fn release_candidate(release: &GitHubRelease) -> Option<UpdateCandidate> {
    #[cfg(target_os = "macos")]
    if let Some(candidate) = super::macos_update::release_candidate(release) {
        return Some(candidate);
    }
    let spec = platform_asset_spec()?;
    let expected_name = expected_asset_name(&release.tag_name, spec);
    let assets: Vec<&GitHubReleaseAsset> = release
        .assets
        .iter()
        .filter(|asset| {
            asset.name == expected_name && asset.size > 0 && asset.size <= MAX_INSTALLER_SIZE
        })
        .collect();
    (assets.len() == 1).then(|| UpdateCandidate {
        tag: release.tag_name.clone(),
        asset_key: spec.key.to_string(),
        name: expected_name,
        size: assets[0].size,
        restart_required: false,
    })
}

pub fn build_update_response(
    current_version: &str,
    release: Option<&GitHubRelease>,
    checked_at: Option<String>,
    error: Option<String>,
) -> UpdateCheckResponse {
    if let Some(error) = error {
        return UpdateCheckResponse {
            current_version: current_version.to_string(),
            latest_version: None,
            release_url: None,
            release_notes: None,
            has_update: false,
            checked_at,
            status: "error".to_string(),
            error: Some(error),
            candidate: None,
        };
    }
    let Some(release) = release else {
        return UpdateCheckResponse {
            current_version: current_version.to_string(),
            latest_version: None,
            release_url: None,
            release_notes: None,
            has_update: false,
            checked_at,
            status: "unavailable".to_string(),
            error: None,
            candidate: None,
        };
    };
    if release.draft || release.prerelease {
        return UpdateCheckResponse {
            current_version: current_version.to_string(),
            latest_version: Some(release.tag_name.clone()),
            release_url: Some(release.html_url.clone()),
            release_notes: Some(release.body.clone()),
            has_update: false,
            checked_at,
            status: "unavailable".to_string(),
            error: Some("latest release is not published".to_string()),
            candidate: None,
        };
    }

    match compare_release_versions(current_version, &release.tag_name) {
        Some(Ordering::Greater) => {
            let candidate = release_candidate(release);
            let error = candidate
                .is_none()
                .then(|| "this release has no supported installer for this device".to_string());
            UpdateCheckResponse {
                current_version: current_version.to_string(),
                latest_version: Some(release.tag_name.clone()),
                release_url: Some(release.html_url.clone()),
                release_notes: Some(release.body.clone()),
                has_update: true,
                checked_at,
                status: "available".to_string(),
                error,
                candidate,
            }
        }
        Some(Ordering::Equal | Ordering::Less) => UpdateCheckResponse {
            current_version: current_version.to_string(),
            latest_version: Some(release.tag_name.clone()),
            release_url: Some(release.html_url.clone()),
            release_notes: Some(release.body.clone()),
            has_update: false,
            checked_at,
            status: "current".to_string(),
            error: None,
            candidate: None,
        },
        None => UpdateCheckResponse {
            current_version: current_version.to_string(),
            latest_version: Some(release.tag_name.clone()),
            release_url: Some(release.html_url.clone()),
            release_notes: Some(release.body.clone()),
            has_update: false,
            checked_at,
            status: "unavailable".to_string(),
            error: Some("release version is not comparable".to_string()),
            candidate: None,
        },
    }
}

pub fn update_cache_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    let path = app
        .path()
        .app_cache_dir()
        .map_err(|_| AppError::IoError)?
        .join("updates");
    fs::create_dir_all(&path).map_err(|_| AppError::IoError)?;
    Ok(path)
}

pub fn cleanup_update_cache(app: &AppHandle) -> Result<(), AppError> {
    let directory = update_cache_dir(app)?;
    for entry in fs::read_dir(directory).map_err(|_| AppError::IoError)? {
        let entry = entry.map_err(|_| AppError::IoError)?;
        if entry.file_type().map_err(|_| AppError::IoError)?.is_file()
            || entry
                .file_type()
                .map_err(|_| AppError::IoError)?
                .is_symlink()
        {
            fs::remove_file(entry.path()).map_err(|_| AppError::IoError)?;
        }
    }
    Ok(())
}

pub(super) fn checked_asset<'a>(
    release: &'a GitHubRelease,
    expected_name: &str,
) -> Result<&'a GitHubReleaseAsset, AppError> {
    let matches: Vec<&GitHubReleaseAsset> = release
        .assets
        .iter()
        .filter(|asset| asset.name == expected_name)
        .collect();
    if matches.len() != 1 || matches[0].size == 0 || matches[0].size > MAX_INSTALLER_SIZE {
        return Err(AppError::UpdateFailed(
            "release installer asset is missing, duplicated, or too large".to_string(),
        ));
    }
    Ok(matches[0])
}

fn checked_https_url(value: &str) -> Result<(), AppError> {
    let parsed = url::Url::parse(value)
        .map_err(|_| AppError::UpdateFailed("release asset URL is invalid".to_string()))?;
    let allowed_host = matches!(
        parsed.host_str(),
        Some(
            "github.com" | "objects.githubusercontent.com" | "release-assets.githubusercontent.com"
        )
    );
    if parsed.scheme() != "https" || !allowed_host {
        return Err(AppError::UpdateFailed(
            "release asset URL is not an approved HTTPS GitHub host".to_string(),
        ));
    }
    Ok(())
}

fn asset_download_url(asset: &GitHubReleaseAsset) -> Result<String, AppError> {
    checked_https_url(&asset.browser_download_url)?;
    if asset.id == 0 {
        return Err(AppError::UpdateFailed("release asset is missing its GitHub ID".to_string()));
    }
    #[cfg(target_os = "macos")]
    if option_env!("NUTBOOK_UPDATE_TEST_ORIGIN").is_some() {
        return Ok(format!("{}/assets/{}", release_api_base(), asset.id));
    }
    Ok(format!("https://api.github.com/repos/{GITHUB_REPOSITORY}/releases/assets/{}", asset.id))
}

#[cfg(target_os = "macos")]
pub(super) fn download_asset(asset: &GitHubReleaseAsset) -> Result<impl Read, AppError> {
    let url = asset_download_url(asset)?;
    let response = asset_request(&installer_agent(Duration::from_secs(30)), &url)
        .call()
        .map_err(|error| AppError::UpdateFailed(format!("cannot download update asset: {error}")))?;
    if response.header("Content-Length").and_then(|size| size.parse::<u64>().ok())
        .is_some_and(|size| size != asset.size)
    {
        return Err(AppError::UpdateFailed("update asset size does not match release metadata".into()));
    }
    Ok(response.into_reader())
}

fn asset_request(agent: &ureq::Agent, url: &str) -> ureq::Request {
    agent.get(url)
        .set("Accept", "application/octet-stream")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .set("User-Agent", "Nutbook Update Downloader")
}

fn retry_transient_request<T>(mut request: impl FnMut() -> Result<T, ureq::Error>, mut on_retry: impl FnMut()) -> Result<T, ureq::Error> {
    let first = request();
    let retryable = match &first {
        Err(ureq::Error::Transport(error)) => matches!(error.kind(), ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed | ureq::ErrorKind::Io | ureq::ErrorKind::ProxyConnect),
        Err(ureq::Error::Status(status, _)) => matches!(*status, 408 | 500 | 502 | 503 | 504),
        _ => false,
    };
    if retryable {
        on_retry();
        request()
    } else {
        first
    }
}

fn read_checksum(asset: &GitHubReleaseAsset, on_retry: impl FnMut()) -> Result<String, AppError> {
    let url = asset_download_url(asset)?;
    // This file is tiny. Bound each complete attempt, including redirects, and
    // retry only a transient transport/server failure once. Invalid hashes and
    // permanent HTTP errors must never become successful update deliveries.
    let response = retry_transient_request(|| {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build();
        asset_request(&agent, &url).call()
    }, on_retry).map_err(|error| AppError::UpdateFailed(format!("cannot download checksum: {error}")))?;
    let mut raw = String::new();
    response
        .into_reader()
        .take(256)
        .read_to_string(&mut raw)
        .map_err(|_| AppError::UpdateFailed("cannot read checksum".to_string()))?;
    let digest = raw.trim();
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(AppError::UpdateFailed(
            "release checksum is not a lowercase SHA-256 digest".to_string(),
        ));
    }
    Ok(digest.to_string())
}

// The host owns the snapshot; events only notify live dialogs. Recreated dialogs
// recover the same state without restarting or losing the download.
pub fn report_download_progress(app: &AppHandle, tag: &str, asset_key: &str, phase: &str, downloaded_bytes: u64, total_bytes: Option<u64>, error: Option<String>) {
    let progress = UpdateDownloadProgress {
        revision: 0, tag: tag.to_string(), asset_key: asset_key.to_string(),
        phase: phase.to_string(), downloaded_bytes, total_bytes, error,
    };
    if let Ok(progress) = app.state::<crate::state::AppState>().record_update_download_progress(progress) {
        let _ = app.emit(UPDATE_EVENT, progress);
    }
}

pub fn download_and_verify_update(
    app: &AppHandle,
    current_version: &str,
    tag: &str,
    asset_key: &str,
) -> Result<(PathBuf, PathBuf), AppError> {
    let release = fetch_github_release_by_tag(tag).map_err(|message| {
        AppError::UpdateFailed(format!("cannot refresh release metadata: {message}"))
    })?;
    if release.tag_name != tag
        || release.draft
        || release.prerelease
        || compare_release_versions(current_version, &release.tag_name) != Some(Ordering::Greater)
    {
        return Err(AppError::UpdateFailed(
            "the requested release is no longer an available update".to_string(),
        ));
    }
    let spec = platform_asset_spec().ok_or_else(|| {
        AppError::UpdateFailed("this device is not supported for in-app installation".to_string())
    })?;
    if asset_key != spec.key {
        return Err(AppError::UpdateFailed(
            "update asset does not match this device".to_string(),
        ));
    }
    let expected_name = expected_asset_name(tag, spec);
    let installer = checked_asset(&release, &expected_name)?;
    let checksum_asset = checked_asset(&release, &format!("{expected_name}.sha256"))?;
    report_download_progress(app, tag, asset_key, "checksum", 0, Some(installer.size), None);
    let checksum = read_checksum(checksum_asset, || {
        report_download_progress(app, tag, asset_key, "checksum_retry", 0, Some(installer.size), None);
    })?;
    let installer_url = asset_download_url(installer)?;

    let cache_dir = update_cache_dir(app)?;
    cleanup_update_cache(app)?;
    let final_path = cache_dir.join(&expected_name);
    let temporary_path = cache_dir.join(format!(".{expected_name}.{}.part", Uuid::new_v4()));
    let result = (|| -> Result<(), AppError> {
        report_download_progress(app, tag, asset_key, "connecting", 0, Some(installer.size), None);
        let agent = installer_agent(Duration::from_secs(30));
        let response = asset_request(&agent, &installer_url)
            .call()
            .map_err(|error| {
                AppError::UpdateFailed(format!("cannot download installer: {error}"))
            })?;
        let content_length = response
            .header("Content-Length")
            .and_then(|value| value.parse::<u64>().ok());
        if content_length.is_some_and(|value| value > MAX_INSTALLER_SIZE || value != installer.size)
        {
            return Err(AppError::UpdateFailed(
                "installer size does not match release metadata".to_string(),
            ));
        }
        let reader = response.into_reader();
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
            .map_err(|_| AppError::IoError)?;
        let writer = std::io::BufWriter::new(file);
        copy_installer(reader, writer, installer.size, &checksum, |downloaded| {
            report_download_progress(app, tag, asset_key, "downloading", downloaded, Some(installer.size), None);
        })?;
        report_download_progress(app, tag, asset_key, "opening", installer.size, Some(installer.size), None);
        fs::rename(&temporary_path, &final_path).map_err(|_| AppError::IoError)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    result?;
    Ok((cache_dir, final_path))
}

#[cfg(test)]
mod tests {
    use sha2::Digest;
    use super::{
        build_update_response, compare_release_versions, load_update_settings, save_update_settings,
    };
    use crate::models::{GitHubRelease, GitHubReleaseAsset, UpdateSettings};
    use std::{cmp::Ordering, time::{SystemTime, UNIX_EPOCH}};

    #[test]
    fn update_asset_download_uses_fixed_official_api_endpoint() {
        let mut asset: GitHubReleaseAsset = serde_json::from_str(r#"{"id":647973625,"name":"checksum","size":65,"browser_download_url":"https://github.com/Ericonquer/NUTBOOK/releases/download/v1.4.0/checksum"}"#).unwrap();
        assert_eq!(super::asset_download_url(&asset).unwrap(), "https://api.github.com/repos/Ericonquer/NUTBOOK/releases/assets/647973625");
        asset.id = 0;
        assert!(super::asset_download_url(&asset).is_err());
        asset.id = 1;
        asset.browser_download_url = "https://example.com/untrusted".into();
        assert!(super::asset_download_url(&asset).is_err());
    }

    #[test]
    #[ignore = "explicit live GitHub download probe; requires network"]
    fn live_update_api_download_verifies_installer() {
        let release = super::fetch_github_release_by_tag("v1.4.0").unwrap();
        let spec = super::platform_asset_spec().unwrap();
        let name = super::expected_asset_name("v1.4.0", spec);
        let installer = super::checked_asset(&release, &name).unwrap();
        let checksum_asset = super::checked_asset(&release, &format!("{name}.sha256")).unwrap();
        let checksum = super::read_checksum(checksum_asset, || println!("checksum retry")).unwrap();
        let agent = super::installer_agent(std::time::Duration::from_secs(30));
        let response = super::asset_request(&agent, &super::asset_download_url(installer).unwrap()).call().unwrap();
        let file = tempfile::tempfile().unwrap();
        let mut events = Vec::new();
        super::copy_installer(response.into_reader(), file, installer.size, &checksum, |n| events.push(n)).unwrap();
        assert!(events.len() > 1);
        assert_eq!(events.last(), Some(&installer.size));
        println!("Live GitHub API installer verified: {name}, {} bytes, {} progress events, SHA-256 {checksum}", installer.size, events.len());
    }

    #[test]
    fn checksum_request_retries_transient_failure_once() {
        let mut calls = 0;
        let mut retries = 0;
        let result = super::retry_transient_request(|| {
            calls += 1;
            if calls == 1 { Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "connect timed out").into()) }
            else { Ok("checksum response") }
        }, || retries += 1);
        assert_eq!(result.unwrap(), "checksum response");
        assert_eq!((calls, retries), (2, 1));
        calls = 0;
        let result: Result<(), ureq::Error> = super::retry_transient_request(|| {
            calls += 1;
            Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "connect timed out").into())
        }, || {});
        assert!(result.is_err());
        assert_eq!(calls, 2, "persistent failures must stop");
        calls = 0;
        let result: Result<(), ureq::Error> = super::retry_transient_request(|| {
            calls += 1;
            Err(ureq::Response::new(404, "Not Found", "missing checksum").unwrap().into())
        }, || panic!("permanent error must not retry"));
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }

    #[test]
    fn installer_reports_small_download_and_rejects_corruption() {
        let body = b"small installer";
        let checksum = format!("{:x}", sha2::Sha256::digest(body));
        let mut events = Vec::new();
        super::copy_installer(&body[..], Vec::new(), body.len() as u64, &checksum, |n| events.push(n)).unwrap();
        assert_eq!(events, vec![body.len() as u64]);
        assert!(super::copy_installer(&body[..], Vec::new(), body.len() as u64, "wrong", |_| {}).is_err());
        assert!(super::copy_installer(&body[..], Vec::new(), body.len() as u64 + 1, &checksum, |_| {}).is_err());
        assert!(super::copy_installer(&body[..], Vec::new(), 1, &checksum, |_| {}).is_err());
    }

    #[test]
    fn installer_preserves_read_failure_details() {
        struct Stalled;
        impl std::io::Read for Stalled {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "test stalled connection"))
            }
        }
        let error = super::copy_installer(Stalled, Vec::new(), 42, "", |_| {}).unwrap_err();
        let crate::errors::AppError::UpdateFailed(message) = error else { panic!("wrong error") };
        assert!(message.contains("0/42 bytes"));
        assert!(message.contains("TimedOut"));
        assert!(message.contains("test stalled connection"));
    }

    #[test]
    fn installer_continues_past_old_thirty_second_deadline() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 2048];
            stream.read(&mut request).unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 32\r\nConnection: close\r\n\r\n").unwrap();
            for i in 0..32 {
                if i > 0 { std::thread::sleep(std::time::Duration::from_secs(1)); }
                if stream.write_all(b"x").is_err() { break; }
            }
        });
        let started = std::time::Instant::now();
        let response = super::installer_agent(std::time::Duration::from_secs(30))
            .get(&format!("http://{address}/installer")).call().unwrap();
        let body = [b'x'; 32];
        let checksum = format!("{:x}", sha2::Sha256::digest(body));
        let mut events = Vec::new();
        let result = super::copy_installer(response.into_reader(), Vec::new(), 32, &checksum, |n| events.push(n));
        server.join().unwrap();
        result.unwrap();
        assert!(started.elapsed() > std::time::Duration::from_secs(30));
        assert_eq!(events.first(), Some(&1));
        assert_eq!(events.last(), Some(&32));
    }

    #[test]
    fn installer_stalled_connection_times_out() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 2048]; stream.read(&mut request).unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 42\r\nConnection: close\r\n\r\n").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(500));
        });
        let response = super::installer_agent(std::time::Duration::from_millis(100))
            .get(&format!("http://{address}/installer")).call().unwrap();
        let result = super::copy_installer(response.into_reader(), Vec::new(), 42, "", |_| {});
        server.join().unwrap();
        let crate::errors::AppError::UpdateFailed(message) = result.unwrap_err() else { panic!("wrong error") };
        assert!(message.contains("TimedOut") || message.contains("WouldBlock"));
    }

    #[test]
    fn compare_versions_handles_v_prefix_and_numeric_parts() {
        assert_eq!(
            compare_release_versions("0.3.0", "v0.3.1"),
            Some(Ordering::Greater)
        );
        assert_eq!(
            compare_release_versions("0.3.1", "v0.3.1"),
            Some(Ordering::Equal)
        );
        assert_eq!(
            compare_release_versions("0.4.0", "v0.3.9"),
            Some(Ordering::Less)
        );
    }

    #[test]
    fn available_update_exposes_only_a_platform_candidate() {
        let release = GitHubRelease {
            tag_name: "v0.9.1".to_string(),
            html_url: "https://github.com/Ericonquer/NUTBOOK/releases/tag/v0.9.1".to_string(),
            body: "- Better update details\n- Safer installation".to_string(),
            draft: false,
            prerelease: false,
            assets: vec![GitHubReleaseAsset {
                id: 1,
                name: "NUTBOOK_0.9.1_x64.dmg".to_string(),
                size: 42,
                browser_download_url: "https://github.com/example".to_string(),
            }],
        };
        let response = build_update_response("0.9.0", Some(&release), None, None);
        assert!(response.has_update);
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        assert_eq!(
            response.candidate.expect("candidate").asset_key,
            "macos-x86_64-dmg"
        );
    }

    #[test]
    fn default_update_settings_enable_auto_check() {
        let settings = UpdateSettings::default();
        assert!(settings.auto_check_enabled);
        assert!(settings.last_checked_at.is_none());
    }

    #[test]
    fn update_settings_round_trip_persists_auto_check_preference() {
        let path = std::env::temp_dir().join(format!(
            "nutbook-update-settings-{}.json",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time should be valid")
                .as_nanos()
        ));
        let mut settings = UpdateSettings::default();
        settings.auto_check_enabled = false;
        settings.last_checked_at = Some("2026-05-24T00:00:00Z".to_string());
        save_update_settings(&path, &settings).expect("settings should save");
        let loaded = load_update_settings(&path).expect("settings should load");
        assert!(!loaded.auto_check_enabled);
        assert_eq!(
            loaded.last_checked_at.as_deref(),
            Some("2026-05-24T00:00:00Z")
        );
        let _ = std::fs::remove_file(path);
    }
}
