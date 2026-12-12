//! In-app updates from GitHub Releases (see `UPDATE_SPEC.md`).
//!
//! Network and disk work runs on background threads and reports back to the
//! UI through an [`Event`] channel; the UI side lives in `update_dialog.rs`.
//!
//! Install strategy: Windows refuses to overwrite a running executable but
//! allows renaming it, so the running exe is renamed to `<exe>.old`, the new
//! one is moved into place, and the next launch deletes the `.old` file. The
//! swap therefore happens while the editor is open; restarting it is what
//! switches to the new version. If the folder needs administrator rights, the
//! swap is done by an elevated copy of this exe (`--apply-update`).

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Cursor, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const RELEASES_PAGE: &str = "https://github.com/alePani-70/atramentum-editor/releases/latest";
const API_URL: &str = "https://api.github.com/repos/alePani-70/atramentum-editor/releases/latest";
const ZIP_ASSET: &str = "atramentum-windows.zip";
const SHA_ASSET: &str = "atramentum-windows.zip.sha256";
/// Name of the executable inside the release zip.
const EXE_IN_ZIP: &str = "atramentum.exe";
/// Generic client name; GitHub rejects API requests without a User-Agent.
const USER_AGENT: &str = "atramentum-updater";
/// Minimum time between automatic checks.
pub const AUTO_CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;
/// Command-line flag the freshly installed exe is started with.
pub const POST_UPDATE_FLAG: &str = "--post-update=";
/// First argument of the elevated helper process, see [`run_apply_update`].
const APPLY_UPDATE_FLAG: &str = "--apply-update";
const CHECKSUM_MISMATCH: &str = "checksum mismatch: the download is corrupted or was tampered with";

/// A downloadable release asset.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub url: String,
    pub size: u64,
}

/// A GitHub release newer than the running version.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: semver::Version,
    /// Release notes (Markdown).
    pub notes: String,
    /// Release page in the browser.
    pub html_url: String,
    /// The packaged zip; `None` if the release has no installable asset.
    pub zip: Option<Asset>,
    /// URL of the `.sha256` checksum asset.
    pub sha_url: Option<String>,
}

impl Release {
    /// True if this release can be installed in-app (zip + checksum present).
    pub fn installable(&self) -> bool {
        self.zip.is_some() && self.sha_url.is_some()
    }
}

/// An update downloaded and verified, ready to be installed.
#[derive(Debug, Clone)]
pub struct Staged {
    pub release: Release,
    zip: PathBuf,
    /// Lowercase hex digest the package must have.
    sha256: String,
}

/// Messages from the worker threads to the UI.
pub enum Event {
    Checked {
        manual: bool,
        result: Result<Option<Release>, String>,
    },
    Progress {
        done: u64,
        total: u64,
    },
    Downloaded(Result<Staged, String>),
    Installed {
        staged: Staged,
        result: Result<(), String>,
    },
}

// --- Pure logic (unit tested) ---------------------------------------------

/// The running version.
pub fn current_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("crate version is valid semver")
}

/// Parse a release tag such as `v0.4.0` or `0.4.0`.
pub fn parse_tag(tag: &str) -> Option<semver::Version> {
    let t = tag.trim();
    semver::Version::parse(t.strip_prefix(['v', 'V']).unwrap_or(t)).ok()
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Decide from a `releases/latest` response whether an update is on offer.
///
/// `skipped` is the version the user chose to skip (ignored by passing `None`,
/// as a manual check does). Unparseable tags, drafts and pre-releases are
/// never offered.
pub fn evaluate_release(
    json: &str,
    current: &semver::Version,
    skipped: Option<&str>,
) -> Result<Option<Release>, String> {
    let gh: GhRelease =
        serde_json::from_str(json).map_err(|e| format!("Unexpected response from GitHub: {e}"))?;
    if gh.draft || gh.prerelease {
        return Ok(None);
    }
    let Some(version) = parse_tag(&gh.tag_name) else {
        tracing::warn!("Ignoring release with unparseable tag {:?}", gh.tag_name);
        return Ok(None);
    };
    if version <= *current {
        return Ok(None);
    }
    if skipped.and_then(parse_tag).is_some_and(|s| s == version) {
        return Ok(None);
    }
    let find = |name: &str| gh.assets.iter().find(|a| a.name.eq_ignore_ascii_case(name));
    Ok(Some(Release {
        version,
        notes: gh.body.unwrap_or_default(),
        html_url: if gh.html_url.is_empty() {
            RELEASES_PAGE.to_string()
        } else {
            gh.html_url
        },
        zip: find(ZIP_ASSET).map(|a| Asset {
            url: a.browser_download_url.clone(),
            size: a.size,
        }),
        sha_url: find(SHA_ASSET).map(|a| a.browser_download_url.clone()),
    }))
}

/// Extract the hex digest from a `.sha256` file. Accepts a bare digest or the
/// `sha256sum` format (`<digest>  <file>`); returns it lowercased.
pub fn parse_sha256_file(text: &str) -> Option<String> {
    let token = text
        .trim_start_matches('\u{feff}')
        .split_whitespace()
        .next()?;
    (token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| token.to_ascii_lowercase())
}

/// Seconds since the Unix epoch.
pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether an update downloaded in an earlier session is still waiting to be
/// installed, in which case it's offered again without waiting a day.
pub fn is_pending(pending: Option<&str>, current: &semver::Version) -> bool {
    pending.and_then(parse_tag).is_some_and(|v| v > *current)
}

/// Whether an automatic check is due.
pub fn auto_check_due(last_check_unix: u64, now: u64) -> bool {
    now.saturating_sub(last_check_unix) >= AUTO_CHECK_INTERVAL_SECS || last_check_unix > now
}

// --- Workers ---------------------------------------------------------------

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent(USER_AGENT)
        .build()
}

fn http_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, _) => format!("server returned HTTP {code}"),
        ureq::Error::Transport(t) => format!("network error: {t}"),
    }
}

/// Query GitHub on a background thread and report an [`Event::Checked`].
pub fn spawn_check(manual: bool, skipped: Option<String>, tx: Sender<Event>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("update-check".into())
        .spawn(move || {
            let result = check(skipped.as_deref());
            if let Err(e) = &result {
                tracing::info!("Update check failed: {e}");
            }
            let _ = tx.send(Event::Checked { manual, result });
            ctx.request_repaint();
        })
        .ok();
}

fn check(skipped: Option<&str>) -> Result<Option<Release>, String> {
    let resp = agent()
        .get(API_URL)
        .set("Accept", "application/vnd.github+json")
        .call();
    let body = match resp {
        Ok(r) => r.into_string().map_err(|e| e.to_string())?,
        // No published release yet.
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(e) => return Err(http_error(e)),
    };
    evaluate_release(&body, &current_version(), skipped)
}

/// Download and verify `release` on a background thread, reporting
/// [`Event::Progress`] and finally [`Event::Downloaded`].
pub fn spawn_download(
    release: Release,
    cancel: Arc<AtomicBool>,
    tx: Sender<Event>,
    ctx: egui::Context,
) {
    std::thread::Builder::new()
        .name("update-download".into())
        .spawn(move || {
            let result = download_and_stage(&release, &cancel, &tx, &ctx);
            if let Err(e) = &result {
                tracing::warn!("Update download failed: {e}");
            }
            let _ = tx.send(Event::Downloaded(result));
            ctx.request_repaint();
        })
        .ok();
}

/// Message used when the user cancels a download or the permission prompt.
pub const CANCELLED: &str = "cancelled";

fn download_and_stage(
    release: &Release,
    cancel: &AtomicBool,
    tx: &Sender<Event>,
    ctx: &egui::Context,
) -> Result<Staged, String> {
    let (Some(zip), Some(sha_url)) = (&release.zip, &release.sha_url) else {
        return Err("this release has no installable package".into());
    };
    let _lock = lock_updates()?;
    let agent = agent();

    // Expected checksum first: it's tiny and lets us fail fast.
    let sha_text = agent
        .get(sha_url)
        .call()
        .map_err(http_error)?
        .into_string()
        .map_err(|e| e.to_string())?;
    let expected = parse_sha256_file(&sha_text).ok_or("checksum file is malformed")?;

    let work = staging_dir().join(release.version.to_string());
    let zip_path = work.join(ZIP_ASSET);
    let staged = Staged {
        release: release.clone(),
        zip: zip_path.clone(),
        sha256: expected.clone(),
    };
    // Already downloaded in an earlier session but not installed yet?
    if std::fs::read(&zip_path).is_ok_and(|data| hex(&Sha256::digest(&data)) == expected) {
        return Ok(staged);
    }
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("cannot create {}: {e}", work.display()))?;

    // Stream the zip to disk, hashing as we go.
    let mut reader = agent
        .get(&zip.url)
        .call()
        .map_err(http_error)?
        .into_reader();
    let mut out = File::create(&zip_path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    let mut last_report = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
        done += n as u64;
        if last_report.elapsed() >= Duration::from_millis(100) {
            last_report = Instant::now();
            let _ = tx.send(Event::Progress {
                done,
                total: zip.size,
            });
            ctx.request_repaint();
        }
    }
    out.flush().map_err(|e| e.to_string())?;
    drop(out);

    if zip.size != 0 && done != zip.size {
        return Err(format!(
            "download size mismatch ({done} of {} bytes)",
            zip.size
        ));
    }
    if hex(&hasher.finalize()) != expected {
        return Err(CHECKSUM_MISMATCH.into());
    }
    Ok(staged)
}

/// Extract a zip, refusing entries that would escape `dest`.
fn extract_zip(package: impl Read + Seek, dest: &Path) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(package).map_err(|e| format!("invalid package: {e}"))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        // `enclosed_name` rejects absolute paths and `..` components.
        let rel = entry
            .enclosed_name()
            .ok_or_else(|| format!("unsafe path in package: {}", entry.name()))?;
        let target = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(&target).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// --- Install & restart -----------------------------------------------------

fn old_exe_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    exe.with_file_name(name)
}

/// True if the folder holding the running exe is writable without elevation
/// (it isn't under `Program Files`).
pub fn can_write_install_dir() -> bool {
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    else {
        return false;
    };
    let probe = dir.join(format!(".nr-write-test-{}", std::process::id()));
    let ok = File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Install `staged` over the running exe from a background thread, asking
/// Windows for administrator rights if the folder needs them. Reports
/// [`Event::Installed`].
pub fn spawn_install(staged: Staged, tx: Sender<Event>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("update-install".into())
        .spawn(move || {
            let result = lock_updates().and_then(|_lock| {
                if can_write_install_dir() {
                    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                    install_package(&staged.zip, &staged.sha256, &exe)
                } else {
                    install_elevated(&staged)
                }
            });
            if let Err(e) = &result {
                tracing::warn!("Update install failed: {e}");
            }
            let _ = tx.send(Event::Installed { staged, result });
            ctx.request_repaint();
        })
        .ok();
}

/// Verify the package at `zip_path` and swap the exe inside it for `exe`,
/// which may be running. On failure the original exe is restored.
///
/// The package is read into memory once and both verified and extracted from
/// there: when elevated, the zip sits in a folder any process of the user can
/// write to, so it must not be read again after the check.
fn install_package(zip_path: &Path, sha256: &str, exe: &Path) -> Result<(), String> {
    let package = std::fs::read(zip_path).map_err(|e| format!("cannot read the update: {e}"))?;
    if hex(&Sha256::digest(&package)) != sha256 {
        return Err(CHECKSUM_MISMATCH.into());
    }
    let dir = exe.parent().ok_or("the program has no parent folder")?;
    // Extract below the install folder: the rename stays on one volume, and
    // the new files inherit that folder's permissions.
    let work = dir.join(".atramentum-update");
    let _ = std::fs::remove_dir_all(&work);
    let result = extract_zip(Cursor::new(package), &work).and_then(|()| swap(&work, exe, dir));
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// Move the extracted package in `work` into place.
fn swap(work: &Path, exe: &Path, dir: &Path) -> Result<(), String> {
    let new = work.join(EXE_IN_ZIP);
    if !new.is_file() {
        return Err(format!("{EXE_IN_ZIP} not found in the package"));
    }
    let old = old_exe_path(exe);
    if let Err(e) = std::fs::remove_file(&old) {
        if e.kind() != std::io::ErrorKind::NotFound {
            // Still running: another window was open before the last update.
            return Err(format!(
                "cannot replace {} ({e}). Close other Atramentum windows and try again",
                old.display()
            ));
        }
    }
    std::fs::rename(exe, &old).map_err(|e| format!("cannot replace the program: {e}"))?;
    if let Err(e) = std::fs::rename(&new, exe) {
        // Roll back so the user still has a working editor.
        let _ = std::fs::rename(&old, exe);
        return Err(format!("cannot replace the program: {e}"));
    }

    // Documentation is best effort.
    let doc = work.join("Doc");
    if doc.is_dir() {
        if let Err(e) = copy_dir(&doc, &dir.join("Doc")) {
            tracing::warn!("Could not update Doc folder: {e}");
        }
    }
    Ok(())
}

/// Entry point of the elevated helper (`--apply-update <sha256> <zip>`):
/// installs the package over this exe and returns the process exit code.
/// `None` if the arguments don't ask for it.
pub fn run_apply_update(args: &[std::ffi::OsString]) -> Option<i32> {
    if args.first()?.to_str()? != APPLY_UPDATE_FLAG {
        return None;
    }
    let (Some(sha), Some(zip)) = (args.get(1).and_then(|s| s.to_str()), args.get(2)) else {
        return Some(1);
    };
    let result = std::env::current_exe()
        .map_err(|e| e.to_string())
        .and_then(|exe| install_package(Path::new(zip), sha, &exe));
    Some(i32::from(result.is_err()))
}

/// Run this exe elevated to install `staged`. Shows the Windows (UAC) prompt
/// and blocks until the helper is done.
#[cfg(windows)]
fn install_elevated(staged: &Staged) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use winapi::shared::winerror::ERROR_CANCELLED;
    use winapi::um::combaseapi::{CoInitializeEx, CoUninitialize};
    use winapi::um::handleapi::CloseHandle;
    use winapi::um::objbase::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use winapi::um::processthreadsapi::GetExitCodeProcess;
    use winapi::um::shellapi::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use winapi::um::synchapi::WaitForSingleObject;
    use winapi::um::winbase::INFINITE;
    use winapi::um::winuser::SW_HIDE;

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Windows paths can't contain quotes, so quoting the path is enough.
    let mut params = std::ffi::OsString::from(format!("{APPLY_UPDATE_FLAG} {} \"", staged.sha256));
    params.push(&staged.zip);
    params.push("\"");

    let verb = wide("runas".as_ref());
    let file = wide(exe.as_os_str());
    let params = wide(&params);
    // SAFETY: the strings outlive the call, the struct is fully initialized,
    // and the process handle is closed exactly once.
    unsafe {
        let com = CoInitializeEx(
            std::ptr::null_mut(),
            COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
        );
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = SW_HIDE;
        let started = ShellExecuteExW(&mut info) != 0;
        let error = std::io::Error::last_os_error();
        if com >= 0 {
            CoUninitialize();
        }
        if !started {
            return Err(if error.raw_os_error() == Some(ERROR_CANCELLED as i32) {
                CANCELLED.into()
            } else {
                format!("cannot start the installer: {error}")
            });
        }
        if info.hProcess.is_null() {
            return Err("cannot track the installer".into());
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        if code == 0 {
            Ok(())
        } else {
            Err("the program folder could not be updated. \
                 Close other Atramentum windows and try again"
                .into())
        }
    }
}

#[cfg(not(windows))]
fn install_elevated(_staged: &Staged) -> Result<(), String> {
    Err("Atramentum can't write to its own folder".into())
}

/// Held while downloading or installing, so that two windows (with "Open
/// files in the existing window" off) don't work on the same files.
fn lock_updates() -> Result<File, String> {
    let dir = staging_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    options
        .open(dir.join("lock"))
        .map_err(|_| "another Atramentum window is already updating".to_string())
}

fn staging_dir() -> PathBuf {
    std::env::temp_dir().join("atramentum-update")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Start the freshly installed exe, telling it which version it replaced.
pub fn relaunch(exe: &Path, previous: &semver::Version) -> std::io::Result<()> {
    std::process::Command::new(exe)
        .arg(format!("{POST_UPDATE_FLAG}{previous}"))
        .spawn()
        .map(|_| ())
}

/// Delete the `.old` exe left by a previous update. Right after an update the
/// old process may still be exiting, so retry for a few seconds in the
/// background; otherwise the next launch tries again. (In a folder that needs
/// administrator rights it stays until the next update replaces it.)
pub fn cleanup_old_exe(post_update: bool) {
    if post_update {
        // The package isn't needed any more.
        let _ = std::fs::remove_dir_all(staging_dir());
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let old = old_exe_path(&exe);
    if !old.exists() || std::fs::remove_file(&old).is_ok() || !post_update {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(500));
            if std::fs::remove_file(&old).is_ok() || !old.exists() {
                break;
            }
        }
    });
}

/// The version passed via `--post-update=<old version>`, if any.
pub fn post_update_arg(args: &[std::ffi::OsString]) -> Option<String> {
    args.iter().find_map(|a| {
        a.to_str()?
            .strip_prefix(POST_UPDATE_FLAG)
            .map(str::to_string)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> semver::Version {
        semver::Version::parse(s).unwrap()
    }

    fn release_json(tag: &str, extra: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}","body":"notes","html_url":"https://example/r",{extra}
               "assets":[
                 {{"name":"atramentum-windows.zip","browser_download_url":"https://example/z","size":42}},
                 {{"name":"atramentum-windows.zip.sha256","browser_download_url":"https://example/s","size":64}}
               ]}}"#
        )
    }

    #[test]
    fn parses_tags() {
        assert_eq!(parse_tag("v0.4.0"), Some(v("0.4.0")));
        assert_eq!(parse_tag("0.10.1"), Some(v("0.10.1")));
        assert_eq!(parse_tag(" V1.2.3 "), Some(v("1.2.3")));
        assert_eq!(parse_tag("latest"), None);
        assert_eq!(parse_tag("v1.2"), None);
    }

    #[test]
    fn offers_only_newer_versions() {
        let cur = v("0.3.0");
        let r = evaluate_release(&release_json("v0.4.0", ""), &cur, None)
            .unwrap()
            .unwrap();
        assert_eq!(r.version, v("0.4.0"));
        assert_eq!(r.notes, "notes");
        assert_eq!(
            r.zip,
            Some(Asset {
                url: "https://example/z".into(),
                size: 42
            })
        );
        assert_eq!(r.sha_url.as_deref(), Some("https://example/s"));
        assert!(r.installable());

        // Numeric, not lexical, comparison.
        assert!(
            evaluate_release(&release_json("v0.10.0", ""), &v("0.9.0"), None)
                .unwrap()
                .is_some()
        );
        assert!(evaluate_release(&release_json("v0.3.0", ""), &cur, None)
            .unwrap()
            .is_none());
        assert!(evaluate_release(&release_json("v0.2.9", ""), &cur, None)
            .unwrap()
            .is_none());
    }

    #[test]
    fn respects_skipped_version_drafts_and_bad_tags() {
        let cur = v("0.3.0");
        let json = release_json("v0.4.0", "");
        assert!(evaluate_release(&json, &cur, Some("0.4.0"))
            .unwrap()
            .is_none());
        assert!(evaluate_release(&json, &cur, Some("v0.4.0"))
            .unwrap()
            .is_none());
        // Skipping an older version doesn't hide a newer one.
        assert!(evaluate_release(&json, &cur, Some("0.3.5"))
            .unwrap()
            .is_some());
        assert!(
            evaluate_release(&release_json("v0.4.0", r#""prerelease":true,"#), &cur, None)
                .unwrap()
                .is_none()
        );
        assert!(
            evaluate_release(&release_json("v0.4.0", r#""draft":true,"#), &cur, None)
                .unwrap()
                .is_none()
        );
        assert!(evaluate_release(&release_json("nightly", ""), &cur, None)
            .unwrap()
            .is_none());
        assert!(evaluate_release("not json", &cur, None).is_err());
    }

    #[test]
    fn release_without_checksum_is_not_installable() {
        let json = r#"{"tag_name":"v9.0.0","html_url":"","assets":[
            {"name":"atramentum-windows.zip","browser_download_url":"https://example/z","size":1}]}"#;
        let r = evaluate_release(json, &v("0.3.0"), None).unwrap().unwrap();
        assert!(!r.installable());
        assert_eq!(r.html_url, RELEASES_PAGE);
    }

    #[test]
    fn parses_checksum_files() {
        let d = "A".repeat(64);
        assert_eq!(parse_sha256_file(&d), Some("a".repeat(64)));
        assert_eq!(
            parse_sha256_file(&format!("\u{feff}{d}  atramentum-windows.zip\r\n")),
            Some("a".repeat(64))
        );
        assert_eq!(parse_sha256_file("abc"), None);
        assert_eq!(parse_sha256_file(&"g".repeat(64)), None);
        assert_eq!(parse_sha256_file(""), None);
    }

    #[test]
    fn auto_check_interval() {
        assert!(auto_check_due(0, 1_000_000));
        assert!(!auto_check_due(1_000_000, 1_000_000 + 60));
        assert!(auto_check_due(
            1_000_000,
            1_000_000 + AUTO_CHECK_INTERVAL_SECS
        ));
        // Clock moved backwards: check rather than wait forever.
        assert!(auto_check_due(2_000_000, 1_000_000));
    }

    #[test]
    fn post_update_flag() {
        let args: Vec<std::ffi::OsString> =
            vec!["a.txt".into(), format!("{POST_UPDATE_FLAG}0.3.0").into()];
        assert_eq!(post_update_arg(&args).as_deref(), Some("0.3.0"));
        assert_eq!(post_update_arg(&["a.txt".into()]), None);
    }

    #[test]
    fn extract_rejects_path_traversal() {
        let dir = std::env::temp_dir().join(format!("nr-upd-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("evil.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("../escape.txt", opts).unwrap();
            w.write_all(b"x").unwrap();
            w.finish().unwrap();
        }
        assert!(extract_zip(File::open(&zip_path).unwrap(), &dir.join("out")).is_err());
        assert!(!dir.join("escape.txt").exists());

        let ok_path = dir.join("ok.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&ok_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("atramentum.exe", opts).unwrap();
            w.write_all(b"MZ").unwrap();
            w.start_file("Doc/readme.md", opts).unwrap();
            w.write_all(b"# hi").unwrap();
            w.finish().unwrap();
        }
        extract_zip(File::open(&ok_path).unwrap(), &dir.join("ok")).unwrap();
        assert!(dir.join("ok").join("atramentum.exe").is_file());
        assert!(dir.join("ok").join("Doc").join("readme.md").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Write a release package to `path` and return its digest.
    fn make_package(path: &Path, exe_name: &str) -> String {
        let mut w = zip::ZipWriter::new(File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file(exe_name, opts).unwrap();
        w.write_all(b"new").unwrap();
        w.start_file("Doc/readme.md", opts).unwrap();
        w.write_all(b"new doc").unwrap();
        w.finish().unwrap();
        hex(&Sha256::digest(std::fs::read(path).unwrap()))
    }

    #[test]
    fn install_swaps_exe_and_docs() {
        let dir = std::env::temp_dir().join(format!("nr-upd-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("app");
        std::fs::create_dir_all(&app).unwrap();
        // The exe may have been renamed by the user.
        let exe = app.join("editor.exe");
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(app.join("editor.exe.old"), b"older").unwrap();
        let zip = dir.join("p.zip");
        let sha = make_package(&zip, EXE_IN_ZIP);

        install_package(&zip, &sha, &exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(app.join("editor.exe.old")).unwrap(), b"old");
        assert_eq!(
            std::fs::read(app.join("Doc").join("readme.md")).unwrap(),
            b"new doc"
        );
        assert!(!app.join(".atramentum-update").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_leaves_exe_alone_on_a_bad_package() {
        let dir = std::env::temp_dir().join(format!("nr-upd-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("atramentum.exe");
        std::fs::write(&exe, b"old").unwrap();
        let zip = dir.join("p.zip");

        make_package(&zip, EXE_IN_ZIP);
        assert!(install_package(&zip, &"0".repeat(64), &exe).is_err());
        let sha = make_package(&zip, "other.exe");
        assert!(install_package(&zip, &sha, &exe).is_err());

        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        assert!(!old_exe_path(&exe).exists());
        assert!(!dir.join(".atramentum-update").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_update_needs_its_arguments() {
        assert_eq!(run_apply_update(&[]), None);
        assert_eq!(run_apply_update(&["a.txt".into()]), None);
        assert_eq!(run_apply_update(&[APPLY_UPDATE_FLAG.into()]), Some(1));
    }

    #[test]
    fn pending_update() {
        let cur = v("0.6.0");
        assert!(is_pending(Some("0.7.0"), &cur));
        assert!(!is_pending(Some("0.6.0"), &cur));
        assert!(!is_pending(Some("junk"), &cur));
        assert!(!is_pending(None, &cur));
    }

    /// Hits the real GitHub API: `cargo test -p atramentum -- --ignored`.
    #[test]
    #[ignore]
    fn live_check_against_github() {
        let result = check(None);
        println!("live check: {result:?}");
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn old_exe_name() {
        assert_eq!(
            old_exe_path(Path::new(r"C:\apps\atramentum.exe")),
            PathBuf::from(r"C:\apps\atramentum.exe.old")
        );
    }
}
