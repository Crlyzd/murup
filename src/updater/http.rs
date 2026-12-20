use std::ffi::c_void;
use std::fs::{self, File};
use std::io::Write;
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows::core::{w, Error as WinError, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_FLAG_NUMBER64,
    WINHTTP_QUERY_STATUS_CODE,
};

use super::{select_release_assets, ReleaseAsset, UpdateInfo, UpdatePhase, UpdateProgress};
use crate::error::{MurupError, Result};

const CHUNK_SIZE: usize = 32 * 1024;
const PROGRESS_BYTE_STEP: u64 = 64 * 1024;
const PROGRESS_TIME_STEP: Duration = Duration::from_millis(80);
const MAX_TEXT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct GitHubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    assets: Vec<ReleaseAsset>,
}

struct HInternet(*mut c_void);

impl HInternet {
    fn new(handle: *mut c_void, ctx: &'static str) -> Result<Self> {
        (!handle.is_null()).then_some(Self(handle)).ok_or_else(|| MurupError::Update(format!("{ctx}: {}", WinError::from_win32())))
    }
}

impl Drop for HInternet {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is a valid non-null WinHTTP handle owned by this guard and closed once.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
            self.0 = std::ptr::null_mut();
        }
    }
}

/// Active WinHTTP response; declaration order drops `request` -> `_connect` -> `_session`.
struct HttpResponse { request: HInternet, _connect: HInternet, _session: HInternet, content_length: Option<u64> }

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn parse_https_url(url: &str) -> Result<(String, u16, String)> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| MurupError::Update(format!("only HTTPS URLs are supported: {url}")))?;
    let (authority, path) = rest.find('/').map_or((rest, "/"), |i| (&rest[..i], &rest[i..]));
    if authority.is_empty() || authority.contains('@') {
        return Err(MurupError::Update(format!("invalid URL authority: {url}")));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && !p.is_empty() => {
            let port = p.parse::<u16>().map_err(|_| MurupError::Update(format!("invalid port: {url}")))?;
            (h.to_string(), port)
        }
        _ => (authority.to_string(), 443),
    };
    Ok((host, port, path.to_string()))
}

fn open_get(url: &str, accept_json: bool) -> Result<HttpResponse> {
    let (host, port, path) = parse_https_url(url)?;
    let (host_w, path_w) = (to_wide_nul(&host), to_wide_nul(&path));
    // SAFETY: Static UTF-16 user-agent with automatic proxy settings.
    let session = HInternet::new(unsafe { WinHttpOpen(w!("Murup-Updater/1.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0) }, "WinHttpOpen")?;
    // SAFETY: `session.0` is a valid WinHTTP session handle.
    unsafe { WinHttpSetTimeouts(session.0, 10_000, 15_000, 15_000, 30_000) }.map_err(|e| MurupError::Update(format!("WinHttpSetTimeouts: {e}")))?;
    // SAFETY: `session.0` is valid and `host_w` is null-terminated UTF-16.
    let connect = HInternet::new(unsafe { WinHttpConnect(session.0, PCWSTR::from_raw(host_w.as_ptr()), port, 0) }, "WinHttpConnect")?;
    // SAFETY: `connect.0` is valid, `path_w` is null-terminated UTF-16, and `ppwszaccepttypes` is null.
    let request = HInternet::new(unsafe { WinHttpOpenRequest(connect.0, w!("GET"), PCWSTR::from_raw(path_w.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE) }, "WinHttpOpenRequest")?;
    let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_ne_bytes();
    // SAFETY: `request.0` is valid and `policy` is a 4-byte stack `u32` option value.
    unsafe { WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&policy)) }.map_err(|e| MurupError::Update(format!("WinHttpSetOption: {e}")))?;
    let headers: Option<Vec<u16>> = accept_json.then(|| "Accept: application/vnd.github+json\r\n".encode_utf16().collect());
    // SAFETY: `request.0` is valid and `headers`, when present, is valid UTF-16 slice memory.
    unsafe { WinHttpSendRequest(request.0, headers.as_deref(), None, 0, 0, 0) }.map_err(|e| MurupError::Update(format!("WinHttpSendRequest: {e}")))?;
    // SAFETY: `request.0` has a sent request awaiting response headers.
    unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }.map_err(|e| MurupError::Update(format!("WinHttpReceiveResponse: {e}")))?;

    let (mut status_code, mut status_len, mut idx) = (0u32, size_of::<u32>() as u32, 0u32);
    // SAFETY: `status_code` is a writable `u32` whose byte size is in `status_len`.
    unsafe { WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&mut status_code as *mut u32).cast()), &mut status_len, &mut idx) }
        .map_err(|e| MurupError::Update(format!("WinHttpQueryHeaders(STATUS_CODE): {e}")))?;
    if !(200..=299).contains(&status_code) {
        return Err(MurupError::Update(format!("HTTP {status_code} from {host}{path}")));
    }
    let (mut content_len, mut len_size, mut len_idx) = (0u64, size_of::<u64>() as u32, 0u32);
    // SAFETY: `content_len` is a writable `u64` whose byte size is in `len_size`.
    let content_length = unsafe { WinHttpQueryHeaders(request.0, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64, PCWSTR::null(), Some((&mut content_len as *mut u64).cast()), &mut len_size, &mut len_idx) }.ok().map(|_| content_len);
    Ok(HttpResponse { request, _connect: connect, _session: session, content_length })
}

fn read_chunk(resp: &HttpResponse, buf: &mut [u8]) -> Result<usize> {
    let mut read: u32 = 0;
    // SAFETY: `resp.request.0` is a valid response handle and `buf` provides `buf.len()` writable bytes.
    unsafe { WinHttpReadData(resp.request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read) }
        .map_err(|e| MurupError::Update(format!("WinHttpReadData: {e}")))?;
    Ok(read as usize)
}

fn read_text_body(resp: &HttpResponse) -> Result<String> {
    let (mut out, mut buf) = (Vec::with_capacity(resp.content_length.unwrap_or(8192).min(65536) as usize), vec![0u8; CHUNK_SIZE]);
    loop {
        let n = read_chunk(resp, &mut buf)?;
        if n == 0 { break; }
        if out.len() + n > MAX_TEXT_BYTES { return Err(MurupError::Update("response body exceeded size limit".into())); }
        out.extend_from_slice(&buf[..n]);
    }
    String::from_utf8(out).map_err(|e| MurupError::Update(format!("invalid UTF-8 response: {e}")))
}

/// Fetches latest GitHub release metadata for `repo` (`"owner/name"`).
pub fn fetch_latest_release(repo: &str, current_version: &str, arch: &str) -> Result<UpdateInfo> {
    let json = read_text_body(&open_get(&format!("https://api.github.com/repos/{repo}/releases/latest"), true)?)?;
    let rel: GitHubRelease = serde_json::from_str(&json)
        .map_err(|e| MurupError::Update(format!("failed parsing GitHub release JSON: {e}")))?;
    let latest_version = rel.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    let release_name = rel.name.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| rel.tag_name.clone());
    let release_url = rel.html_url.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("https://github.com/{repo}/releases/latest"));
    let (exe, sha) = select_release_assets(&rel.assets, arch);
    Ok(UpdateInfo {
        current_version: current_version.into(),
        latest_version,
        release_name,
        release_notes: rel.body.unwrap_or_default().trim().to_string(),
        release_url,
        download_url: exe.map(|a| a.browser_download_url.clone()),
        sha256_url: sha.map(|a| a.browser_download_url.clone()),
        asset_name: exe.map(|a| a.name.clone()),
        asset_size: exe.map_or(0, |a| a.size),
        arch: arch.into(),
        matching_asset_found: exe.is_some(),
    })
}

/// Downloads `SHA256SUMS.txt` and extracts the expected lowercase SHA-256 hex digest for `asset_name`.
pub fn fetch_sha256_for_asset(sha256_url: &str, asset_name: &str) -> Result<String> {
    let body = read_text_body(&open_get(sha256_url, false)?)?;
    parse_sha256_for_asset(&body, asset_name)
        .ok_or_else(|| MurupError::Update(format!("checksum for '{asset_name}' not found in SHA256SUMS.txt")))
}

/// Parses a `SHA256SUMS.txt` document and returns the lowercase 64-char hex digest for `asset_name`.
pub fn parse_sha256_for_asset(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut parts = line.splitn(2, char::is_whitespace);
        let hash = parts.next()?.trim();
        let file_part = parts.next()?.trim().trim_start_matches('*');
        let file_base = file_part.rsplit(['/', '\\']).next().unwrap_or(file_part);
        if file_base.eq_ignore_ascii_case(asset_name) && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Streams a release executable to `%APPDATA%\Murup\updates\murup_new_<pid>.exe`.
pub fn download_asset(download_url: &str, cancel_flag: &AtomicBool, on_progress: &dyn Fn(UpdateProgress)) -> Result<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| MurupError::Update("APPDATA environment variable not set".into()))?;
    let dir = base.join("Murup").join("updates");
    fs::create_dir_all(&dir)?;
    let dest = dir.join(format!("murup_new_{}.exe", std::process::id()));
    let resp = open_get(download_url, false)?;
    let total = resp.content_length.unwrap_or(0);
    let mut file = File::create(&dest)?;
    let result = stream_to_file(&resp, &mut file, total, cancel_flag, on_progress);
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(&dest);
    }
    result.map(|()| dest)
}

fn stream_to_file(resp: &HttpResponse, file: &mut File, total: u64, cancel_flag: &AtomicBool, on_progress: &dyn Fn(UpdateProgress)) -> Result<()> {
    let (mut buf, mut downloaded, mut last_reported, mut last_tick) = (vec![0u8; CHUNK_SIZE], 0u64, 0u64, Instant::now());
    loop {
        if cancel_flag.load(Ordering::SeqCst) { return Err(MurupError::Update("Update download cancelled".into())); }
        let n = read_chunk(resp, &mut buf)?;
        if n == 0 { break; }
        file.write_all(&buf[..n])?;
        downloaded += n as u64;
        if downloaded - last_reported >= PROGRESS_BYTE_STEP || last_tick.elapsed() >= PROGRESS_TIME_STEP {
            last_reported = downloaded;
            last_tick = Instant::now();
            emit_progress(downloaded, total, on_progress);
        }
    }
    file.flush()?;
    if downloaded == 0 { return Err(MurupError::Update("downloaded file is empty".into())); }
    if total > 0 && downloaded != total { return Err(MurupError::Update(format!("incomplete download: got {downloaded} of {total} bytes"))); }
    emit_progress(downloaded, total.max(downloaded), on_progress);
    Ok(())
}

fn emit_progress(downloaded: u64, total: u64, on_progress: &dyn Fn(UpdateProgress)) {
    let percentage = if total > 0 { ((downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32 } else { 0.0 };
    on_progress(UpdateProgress { phase: UpdatePhase::Downloading, downloaded_bytes: downloaded, total_bytes: total, percentage, message: format!("{percentage:.0}%") });
}
