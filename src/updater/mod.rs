pub mod apply;
pub mod http;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};

use serde::Deserialize;

use crate::error::{MurupError, Result};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(target_arch = "aarch64")]
pub const CURRENT_ARCH: &str = "arm64";
#[cfg(not(target_arch = "aarch64"))]
pub const CURRENT_ARCH: &str = "x64";

pub const GITHUB_REPO: &str = "Crlyzd/murup";

#[cfg(test)]
pub use http::parse_sha256_for_asset;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReleaseAsset { pub name: String, pub size: u64, pub browser_download_url: String }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub release_notes: String,
    pub release_url: String,
    pub download_url: Option<String>,
    pub sha256_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: u64,
    pub arch: String,
    pub matching_asset_found: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdatePhase { Downloading, Verifying, Applying }

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateProgress { pub phase: UpdatePhase, pub downloaded_bytes: u64, pub total_bytes: u64, pub percentage: f32, pub message: String }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCommand {
    Check { silent: bool },
    DownloadAndApply { download_url: String, sha256_url: Option<String>, asset_name: String },
    Shutdown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateEvent {
    Checking { silent: bool },
    UpToDate { silent: bool },
    Available { info: UpdateInfo, silent: bool },
    CheckFailed { error: String, silent: bool },
    Progress(UpdateProgress),
    ReadyToRestart { exe_path: PathBuf },
    Failed(String),
}

/// Owns the background self-updater worker thread.
pub struct UpdateService {
    cmd_tx: mpsc::Sender<UpdateCommand>,
    cancel_flag: Arc<AtomicBool>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl UpdateService {
    pub fn start(on_event: Arc<dyn Fn(UpdateEvent) + Send + Sync>) -> Result<Self> {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel_flag);
        let handle = thread::Builder::new()
            .name("murup-updater".to_string())
            .spawn(move || run_worker(cmd_rx, worker_cancel, on_event))?;
        Ok(Self { cmd_tx, cancel_flag, handle: Mutex::new(Some(handle)) })
    }

    pub fn send(&self, cmd: UpdateCommand) -> Result<()> {
        self.cmd_tx.send(cmd).map_err(|_| MurupError::Update("updater worker channel closed".into()))
    }
    pub fn cancel(&self) { self.cancel_flag.store(true, Ordering::SeqCst); }
    pub fn shutdown(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        let _ = self.cmd_tx.send(UpdateCommand::Shutdown);
        if let Ok(mut guard) = self.handle.lock() { if let Some(h) = guard.take() { let _ = h.join(); } }
    }
}
impl Drop for UpdateService { fn drop(&mut self) { self.shutdown(); } }

fn run_worker(rx: mpsc::Receiver<UpdateCommand>, cancel_flag: Arc<AtomicBool>, on_event: Arc<dyn Fn(UpdateEvent) + Send + Sync>) {
    while let Ok(cmd) = rx.recv() {
        match cmd {
            UpdateCommand::Check { silent } => {
                on_event(UpdateEvent::Checking { silent });
                match http::fetch_latest_release(GITHUB_REPO, CURRENT_VERSION, CURRENT_ARCH) {
                    Ok(info) if is_version_newer(&info.latest_version, &info.current_version) => on_event(UpdateEvent::Available { info, silent }),
                    Ok(_) => on_event(UpdateEvent::UpToDate { silent }),
                    Err(e) => on_event(UpdateEvent::CheckFailed { error: e.to_string(), silent }),
                }
            }
            UpdateCommand::DownloadAndApply { download_url, sha256_url, asset_name } => {
                cancel_flag.store(false, Ordering::SeqCst);
                match run_download_and_apply(&download_url, sha256_url.as_deref(), &asset_name, &cancel_flag, &on_event) {
                    Ok(exe_path) => on_event(UpdateEvent::ReadyToRestart { exe_path }),
                    Err(e) => on_event(UpdateEvent::Failed(e.to_string())),
                }
            }
            UpdateCommand::Shutdown => break,
        }
    }
}

fn progress(phase: UpdatePhase, percentage: f32, message: &str) -> UpdateProgress {
    UpdateProgress { phase, downloaded_bytes: 0, total_bytes: 0, percentage, message: message.into() }
}

fn run_download_and_apply(
    download_url: &str,
    sha256_url: Option<&str>,
    asset_name: &str,
    cancel_flag: &AtomicBool,
    on_event: &Arc<dyn Fn(UpdateEvent) + Send + Sync>,
) -> Result<PathBuf> {
    let emit = |p: UpdateProgress| on_event(UpdateEvent::Progress(p));
    emit(progress(UpdatePhase::Downloading, 0.0, "0%"));
    let staged = http::download_asset(download_url, cancel_flag, &emit)?;
    let res = (|| -> Result<PathBuf> {
        if let Some(sums_url) = sha256_url {
            emit(progress(UpdatePhase::Verifying, 100.0, "SHA-256"));
            let expected = http::fetch_sha256_for_asset(sums_url, asset_name)?;
            apply::verify_sha256(&staged, &expected)?;
        }
        emit(progress(UpdatePhase::Applying, 100.0, ""));
        apply::apply_update(&staged)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&staged);
    }
    res
}

type SemVer<'a> = ((u64, u64, u64), Option<&'a str>);

fn parse_semver(raw: &str) -> Option<SemVer<'_>> {
    let no_build = raw.trim().trim_start_matches(['v', 'V']).split('+').next()?;
    let (core, pre) = no_build.split_once('-').filter(|(_, p)| !p.is_empty()).map_or((no_build, None), |(c, p)| (c, Some(p)));
    let mut nums = core.split('.');
    let (maj, min, pat) = (nums.next()?.parse().ok()?, nums.next().unwrap_or("0").parse().ok()?, nums.next().unwrap_or("0").parse().ok()?);
    nums.next().is_none().then_some(((maj, min, pat), pre))
}

fn is_prerelease_newer(latest: &str, current: &str) -> bool {
    let (mut l_it, mut c_it) = (latest.split('.'), current.split('.'));
    loop {
        match (l_it.next(), c_it.next()) {
            (Some(l), Some(c)) if l == c => continue,
            (Some(l), Some(c)) => return match (l.parse::<u64>(), c.parse::<u64>()) {
                (Ok(ln), Ok(cn)) => ln > cn,
                (Ok(_), Err(_)) => false,
                (Err(_), Ok(_)) => true,
                (Err(_), Err(_)) => l > c,
            },
            (Some(_), None) => return true,
            (None, _) => return false,
        }
    }
}

/// Returns `true` when `latest` is strictly newer than `current` (handles `v`/`V` and pre-releases).
pub fn is_version_newer(latest: &str, current: &str) -> bool {
    let (Some((lc, lp)), Some((cc, cp))) = (parse_semver(latest), parse_semver(current)) else { return false; };
    if lc != cc { return lc > cc; }
    match (lp, cp) {
        (None, Some(_)) => true,
        (Some(l), Some(c)) => is_prerelease_newer(l, c),
        _ => false,
    }
}

/// Selects the matching `.exe` asset for `arch` (`x64`/`arm64`) and optional `SHA256SUMS.txt`.
pub fn select_release_assets<'a>(assets: &'a [ReleaseAsset], arch: &str) -> (Option<&'a ReleaseAsset>, Option<&'a ReleaseAsset>) {
    let arch_lc = arch.to_ascii_lowercase();
    let suffix = format!("-{arch_lc}.exe");
    let exe = assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(&suffix))
        .or_else(|| assets.iter().find(|a| { let n = a.name.to_ascii_lowercase(); n.ends_with(".exe") && n.contains(&arch_lc) && !n.contains("fast") }))
        .or_else(|| assets.iter().find(|a| { let n = a.name.to_ascii_lowercase(); n.ends_with(".exe") && n.contains(&arch_lc) }));
    (exe, assets.iter().find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt")))
}

/// Best-effort startup cleanup deleting `*.exe.old` backups next to `current_exe()`.
pub fn cleanup_old_backup_executables() {
    let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) else { return; };
    let Ok(entries) = fs::read_dir(dir) else { return; };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".exe.old") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_handles_prefixes_and_prereleases() {
        assert!(is_version_newer("v0.2.0", "0.1.1"));
        assert!(is_version_newer("V0.1.2", "v0.1.1"));
        assert!(is_version_newer("0.1.1", "0.1.1-rc.1"));
        assert!(is_version_newer("0.1.1-beta.2", "0.1.1-beta.1"));
        assert!(!is_version_newer("0.1.1-rc.1", "0.1.1"));
        assert!(!is_version_newer("v0.1.1", "0.1.1"));
        assert!(!is_version_newer("0.1.0", "0.1.1"));
    }

    #[test]
    fn release_asset_selection_picks_arch_and_checksums() {
        let assets = vec![
            ReleaseAsset { name: "murup-v0.2.0-x64.exe".into(), size: 100, browser_download_url: "https://example.com/x64.exe".into() },
            ReleaseAsset { name: "murup-v0.2.0-arm64.exe".into(), size: 100, browser_download_url: "https://example.com/arm64.exe".into() },
            ReleaseAsset { name: "SHA256SUMS.txt".into(), size: 20, browser_download_url: "https://example.com/SHA256SUMS.txt".into() },
        ];
        let (x64, sha) = select_release_assets(&assets, "x64");
        assert_eq!(x64.map(|a| a.name.as_str()), Some("murup-v0.2.0-x64.exe"));
        assert_eq!(sha.map(|a| a.name.as_str()), Some("SHA256SUMS.txt"));
        let (arm, _) = select_release_assets(&assets, "arm64");
        assert_eq!(arm.map(|a| a.name.as_str()), Some("murup-v0.2.0-arm64.exe"));
    }

    #[test]
    fn sha256sums_parser_matches_asset_case_insensitively() {
        let digest = "a".repeat(64);
        let sums = format!("# comment\n{}  murup-v0.2.0-x64.exe\n{} *release/murup-v0.2.0-arm64.exe\n", digest.to_ascii_uppercase(), "b".repeat(64));
        assert_eq!(parse_sha256_for_asset(&sums, "murup-v0.2.0-x64.exe"), Some(digest));
        assert_eq!(parse_sha256_for_asset(&sums, "murup-v0.2.0-arm64.exe"), Some("b".repeat(64)));
        assert_eq!(parse_sha256_for_asset(&sums, "missing.exe"), None);
    }
}
