use std::{
    cmp::Ordering,
    ffi::CString,
    fs::File,
    io::{self, Read, Seek, Write},
    os::{
        fd::AsRawFd,
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use tauri::{AppHandle, Manager};
use tempfile::{NamedTempFile, TempDir};

use crate::{
    errors::AppError,
    models::{GitHubRelease, UpdateCandidate},
};

use super::update::{
    checked_asset, compare_release_versions, download_asset, fetch_github_release_by_tag,
    report_download_progress,
};

const BUNDLE_NAME: &str = "NUTBOOK.app";
const EXECUTABLE: &str = "Contents/MacOS/NUTBOOK";
const PUBLIC_KEY: Option<&str> = option_env!("NUTBOOK_UPDATE_PUBLIC_KEY");
const MAX_SIGNATURE_SIZE: u64 = 4096;

#[derive(Default)]
pub struct StagedUpdate(pub Mutex<Option<PreparedUpdate>>);

pub struct PreparedUpdate {
    pub candidate: UpdateCandidate,
    pub release_url: String,
    pub release_notes: String,
    directory: TempDir,
    installed: PathBuf,
    original: File,
}

fn failed(message: impl Into<String>) -> AppError {
    AppError::UpdateFailed(message.into())
}

fn architecture() -> (&'static str, &'static str) {
    if cfg!(target_arch = "aarch64") {
        ("aarch64", "arm64")
    } else {
        ("x64", "x86_64")
    }
}

pub fn asset_key() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "macos-aarch64-signed"
    } else {
        "macos-x86_64-signed"
    }
}

fn archive_name(tag: &str) -> String {
    format!(
        "NUTBOOK_{}_{}.app.tar.gz",
        tag.trim_start_matches('v'),
        architecture().0
    )
}

pub fn release_candidate(release: &GitHubRelease) -> Option<UpdateCandidate> {
    PUBLIC_KEY.filter(|key| !key.is_empty())?;
    let name = archive_name(&release.tag_name);
    let archive = checked_asset(release, &name).ok()?;
    let signature = checked_asset(release, &format!("{name}.sig")).ok()?;
    (signature.size <= MAX_SIGNATURE_SIZE).then(|| UpdateCandidate {
        tag: release.tag_name.clone(),
        asset_key: asset_key().into(),
        name,
        size: archive.size,
        restart_required: true,
    })
}

fn decode_tauri_signing_record(encoded: &str) -> Result<String, AppError> {
    STANDARD
        .decode(encoded.trim())
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| failed("invalid Tauri signing record"))
}

fn copy_verified(
    mut input: impl Read,
    mut output: impl Write,
    size: u64,
    key: &str,
    signature: &str,
    mut progress: impl FnMut(u64),
) -> Result<(), AppError> {
    let key = PublicKey::decode(&decode_tauri_signing_record(key)?)
        .map_err(|error| failed(format!("invalid embedded update public key: {error}")))?;
    let signature = Signature::decode(&decode_tauri_signing_record(signature)?)
        .map_err(|error| failed(format!("invalid update signature: {error}")))?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|error| failed(format!("invalid update signature: {error}")))?;
    let mut buffer = [0; 64 * 1024];
    let mut written = 0_u64;
    let mut last_progress = std::time::Instant::now();
    loop {
        let count = input
            .read(&mut buffer)
            .map_err(|error| failed(format!("update download interrupted: {error}")))?;
        if count == 0 {
            break;
        }
        written += count as u64;
        if written > size {
            return Err(failed("update exceeds its declared size"));
        }
        verifier.update(&buffer[..count]);
        output
            .write_all(&buffer[..count])
            .map_err(|_| AppError::IoError)?;
        if last_progress.elapsed().as_millis() >= 250 {
            progress(written);
            last_progress = std::time::Instant::now();
        }
    }
    if written != size {
        return Err(failed("update size differs from release metadata"));
    }
    verifier
        .finalize()
        .map_err(|error| failed(format!("update signature verification failed: {error}")))?;
    output.flush().map_err(|_| AppError::IoError)
}

pub fn prepare(app: &AppHandle, tag: &str) -> Result<PreparedUpdate, AppError> {
    let release = fetch_github_release_by_tag(tag).map_err(failed)?;
    let current = app.package_info().version.to_string();
    if release.tag_name != tag
        || release.draft
        || release.prerelease
        || compare_release_versions(&current, tag) != Some(Ordering::Greater)
    {
        return Err(failed(
            "the requested release is no longer an available update",
        ));
    }
    let key = PUBLIC_KEY.ok_or_else(|| failed("signed updates are unavailable"))?;
    let candidate =
        release_candidate(&release).ok_or_else(|| failed("signed update assets are missing"))?;
    let archive = checked_asset(&release, &candidate.name)?;
    let signature_asset = checked_asset(&release, &format!("{}.sig", candidate.name))?;
    let executable = tauri::process::current_binary(&app.env())
        .map_err(|error| failed(format!("cannot determine a safe relaunch path: {error}")))?;
    let installed = executable
        .ancestors()
        .nth(3)
        .filter(|path| {
            path.extension().is_some_and(|extension| extension == "app")
                && path.join(EXECUTABLE) == executable
        })
        .ok_or_else(|| failed("open NUTBOOK from an installed application bundle to update it"))?;
    let original = File::open(installed).map_err(|_| AppError::IoError)?;
    let parent = installed.parent().ok_or(AppError::IoError)?;
    let directory = tempfile::Builder::new()
        .prefix(".nutbook-update-")
        .tempdir_in(parent)
        .map_err(|error| {
            failed(format!(
                "cannot prepare an update in the application folder: {error}"
            ))
        })?;
    let mut signature = String::new();
    download_asset(signature_asset)?
        .take(MAX_SIGNATURE_SIZE + 1)
        .read_to_string(&mut signature)
        .map_err(|_| failed("cannot read update signature"))?;
    if signature.len() as u64 != signature_asset.size {
        return Err(failed(
            "update signature size differs from release metadata",
        ));
    }
    let mut downloaded = NamedTempFile::new_in(directory.path()).map_err(|_| AppError::IoError)?;
    report_download_progress(
        app,
        tag,
        asset_key(),
        "connecting",
        0,
        Some(archive.size),
        None,
    );
    copy_verified(
        download_asset(archive)?,
        downloaded.as_file_mut(),
        archive.size,
        key,
        &signature,
        |count| {
            report_download_progress(
                app,
                tag,
                asset_key(),
                "downloading",
                count,
                Some(archive.size),
                None,
            );
        },
    )?;
    report_download_progress(
        app,
        tag,
        asset_key(),
        "verifying",
        archive.size,
        Some(archive.size),
        None,
    );
    downloaded
        .as_file_mut()
        .rewind()
        .map_err(|_| AppError::IoError)?;
    unpack_and_validate(
        downloaded.as_file(),
        directory.path(),
        &app.config().identifier,
        tag,
    )?;
    Ok(PreparedUpdate {
        candidate,
        release_url: release.html_url,
        release_notes: release.body,
        directory,
        installed: installed.into(),
        original,
    })
}

fn unpack_and_validate(
    archive: &File,
    directory: &Path,
    identifier: &str,
    tag: &str,
) -> Result<(), AppError> {
    let archive = archive.try_clone().map_err(|_| AppError::IoError)?;
    // The file descriptor holds the exact bytes already accepted by minisign.
    let status = Command::new("/usr/bin/tar")
        .args(["-xzf", "-", "--no-same-owner", "-C"])
        .arg(directory)
        .stdin(archive)
        .status()
        .map_err(|error| failed(format!("cannot extract the signed update: {error}")))?;
    if !status.success() {
        return Err(failed("cannot extract the signed update"));
    }
    let bundle = directory.join(BUNDLE_NAME);
    let info: plist::Dictionary = plist::from_file(bundle.join("Contents/Info.plist"))
        .map_err(|_| failed("signed update has no valid application information"))?;
    let value = |key| info.get(key).and_then(plist::Value::as_string);
    if !bundle
        .symlink_metadata()
        .is_ok_and(|metadata| metadata.is_dir())
        || value("CFBundleIdentifier") != Some(identifier)
        || value("CFBundleShortVersionString") != tag.strip_prefix('v')
        || value("CFBundleExecutable") != Some("NUTBOOK")
    {
        return Err(failed(
            "signed update does not match this application or release version",
        ));
    }
    let architecture_ok = Command::new("/usr/bin/lipo")
        .arg(bundle.join(EXECUTABLE))
        .args(["-verify_arch", architecture().1])
        .status()
        .is_ok_and(|status| status.success());
    if !architecture_ok {
        return Err(failed("signed update has the wrong architecture"));
    }
    let signature_ok = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(&bundle)
        .status()
        .is_ok_and(|status| status.success());
    if !signature_ok {
        return Err(failed(
            "macOS could not verify the updated application bundle",
        ));
    }
    Ok(())
}

impl PreparedUpdate {
    pub fn install(self) -> Result<PathBuf, AppError> {
        // Competing NUTBOOK processes can stage independently. Hold the old
        // directory lock through the rename and verify it still occupies this path.
        if unsafe { libc::flock(self.original.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(failed(
                "another NUTBOOK update is replacing the application",
            ));
        }
        let original = self.original.metadata().map_err(|_| AppError::IoError)?;
        let installed = self
            .installed
            .symlink_metadata()
            .map_err(|_| AppError::IoError)?;
        if !installed.is_dir()
            || (original.dev(), original.ino()) != (installed.dev(), installed.ino())
        {
            return Err(failed(
                "the installed application changed while the update was pending",
            ));
        }
        exchange(&self.installed, &self.directory.path().join(BUNDLE_NAME))
            .map_err(|error| failed(format!("cannot replace the application: {error}")))?;
        Ok(self.installed.join(EXECUTABLE))
    }
}

pub fn relaunch_command(executable: &Path) -> Command {
    let mut command = Command::new(executable);
    command.stdin(Stdio::null()).stdout(Stdio::null());

    // Keep explicit file redirection for diagnostics. A terminal or pipe can
    // disappear when the old process exits and make a startup diagnostic panic.
    let mut metadata = std::mem::MaybeUninit::<libc::stat>::uninit();
    let regular_stderr = unsafe {
        libc::fstat(libc::STDERR_FILENO, metadata.as_mut_ptr()) == 0
            && metadata.assume_init().st_mode & libc::S_IFMT == libc::S_IFREG
    };
    command.stderr(if regular_stderr {
        Stdio::inherit()
    } else {
        Stdio::null()
    });
    command
}

fn exchange(installed: &Path, replacement: &Path) -> io::Result<()> {
    let a = CString::new(installed.as_os_str().as_bytes())?;
    let b = CString::new(replacement.as_os_str().as_bytes())?;
    // RENAME_SWAP is all-or-nothing. Filesystems without it leave both paths intact.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::fd::FromRawFd;

    #[test]
    fn relaunch_survives_a_disconnected_terminal() {
        const CHILD_PROBE: &str = "NUTBOOK_TEST_RELAUNCH_DISCONNECTED_TERMINAL";
        if std::env::var_os(CHILD_PROBE).is_some() {
            assert!(io::stderr().write_all(b"old terminal\n").is_err());
            let status = relaunch_command(Path::new("/bin/sh"))
                .args(["-c", "printf 'startup diagnostic\\n' >&2"])
                .status()
                .unwrap();
            assert!(
                status.success(),
                "the new process must be able to write to stderr"
            );
            return;
        }

        let (mut master, mut slave) = (-1, -1);
        let status = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(status, 0);
        let (master, slave) = unsafe { (File::from_raw_fd(master), File::from_raw_fd(slave)) };
        drop(master);
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "core::macos_update::tests::relaunch_survives_a_disconnected_terminal",
                "--nocapture",
            ])
            .env(CHILD_PROBE, "1")
            .stderr(Stdio::from(slave))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    }

    fn bundle_version(bundle: &Path) -> String {
        let info: plist::Dictionary = plist::from_file(bundle.join("Contents/Info.plist")).unwrap();
        info.get("CFBundleShortVersionString")
            .unwrap()
            .as_string()
            .unwrap()
            .to_owned()
    }

    #[test]
    #[ignore = "requires two Tauri app bundles and a disposable signing key"]
    fn signed_packaged_update() {
        let fixtures = PathBuf::from(std::env::var_os("NUTBOOK_UPDATE_TEST_FIXTURES").unwrap());
        let old_version =
            std::env::var("NUTBOOK_UPDATE_TEST_OLD_VERSION").unwrap_or_else(|_| "1.5.4".into());
        let new_version =
            std::env::var("NUTBOOK_UPDATE_TEST_NEW_VERSION").unwrap_or_else(|_| "1.5.5".into());
        let identifier = std::env::var("NUTBOOK_UPDATE_TEST_IDENTIFIER")
            .unwrap_or_else(|_| "com.hayley.nutbook.updatetest".into());
        let tag = format!("v{new_version}");
        let archive_dir = fixtures.join(&new_version);
        let archive_path = archive_dir.join("NUTBOOK.app.tar.gz");
        let key = fs::read_to_string(fixtures.join("test.key.pub")).unwrap();
        let signature = fs::read_to_string(archive_dir.join("NUTBOOK.app.tar.gz.sig")).unwrap();
        let archived_bytes = fs::metadata(&archive_path).unwrap().len();
        let archive = || File::open(&archive_path).unwrap();
        assert!(copy_verified(
            archive(),
            io::sink(),
            archived_bytes - 1,
            &key,
            &signature,
            |_| {}
        )
        .is_err());
        let mut wrong = fs::read(&archive_path).unwrap();
        wrong[0] ^= 1;
        let error = copy_verified(
            &wrong[..],
            io::sink(),
            archived_bytes,
            &key,
            &signature,
            |_| {},
        )
        .unwrap_err();
        assert!(error.to_string().contains("signature verification failed"));
        drop(wrong);

        let installation = tempfile::tempdir_in(&fixtures).unwrap();
        let installed = installation.path().join(BUNDLE_NAME);
        assert!(Command::new("/usr/bin/ditto")
            .arg(fixtures.join(&old_version).join(BUNDLE_NAME))
            .arg(&installed)
            .status()
            .unwrap()
            .success());
        let make_stage = || PreparedUpdate {
            candidate: UpdateCandidate {
                tag: tag.clone(),
                asset_key: asset_key().into(),
                name: archive_name(&tag),
                size: archived_bytes,
                restart_required: true,
            },
            release_url: String::new(),
            release_notes: String::new(),
            directory: tempfile::tempdir_in(installation.path()).unwrap(),
            original: File::open(&installed).unwrap(),
            installed: installed.clone(),
        };
        assert!(
            make_stage().install().is_err(),
            "a failed atomic swap must leave the old app in place"
        );
        assert_eq!(bundle_version(&installed), old_version);

        let wrong_version = make_stage();
        assert!(unpack_and_validate(
            &archive(),
            wrong_version.directory.path(),
            &identifier,
            "v0.0.0"
        )
        .is_err());
        drop(wrong_version);
        assert_eq!(bundle_version(&installed), old_version);

        let prepared = make_stage();
        let database = installation.path().join("library.sqlite3");
        fs::write(&database, b"library outside the application bundle").unwrap();
        let mut file = NamedTempFile::new_in(prepared.directory.path()).unwrap();
        let input: Box<dyn Read> = if option_env!("NUTBOOK_UPDATE_TEST_ORIGIN").is_some() {
            let release = super::super::update::fetch_latest_github_release().unwrap();
            let candidate = release_candidate(&release).unwrap();
            assert_eq!(candidate.tag, tag);
            let metadata = fetch_github_release_by_tag(&candidate.tag).unwrap();
            let signed_asset =
                checked_asset(&metadata, &format!("{}.sig", candidate.name)).unwrap();
            let mut reported_signature = String::new();
            download_asset(signed_asset)
                .unwrap()
                .read_to_string(&mut reported_signature)
                .unwrap();
            assert_eq!(reported_signature, signature);
            let archive = checked_asset(&metadata, &candidate.name).unwrap();
            assert_eq!(archive.size, archived_bytes);
            Box::new(download_asset(archive).unwrap())
        } else {
            Box::new(archive())
        };
        copy_verified(
            input,
            file.as_file_mut(),
            archived_bytes,
            &key,
            &signature,
            |_| {},
        )
        .unwrap();
        file.as_file_mut().rewind().unwrap();
        unpack_and_validate(file.as_file(), prepared.directory.path(), &identifier, &tag).unwrap();
        drop(file);
        assert_eq!(
            bundle_version(&installed),
            old_version,
            "staging must leave the installed application intact"
        );
        assert_eq!(prepared.install().unwrap(), installed.join(EXECUTABLE));
        assert_eq!(bundle_version(&installed), new_version);
        assert_eq!(
            fs::read(&database).unwrap(),
            b"library outside the application bundle"
        );
        assert!(Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&installed)
            .status()
            .unwrap()
            .success());
    }
}
