use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::error::{MurupError, Result};

pub const GITHUB_REPO_URL: &str = "https://github.com/Crlyzd/murup";
pub const DOCS_URL: &str = "https://github.com/Crlyzd/murup#readme";
pub const REPORT_ISSUE_URL: &str = "https://github.com/Crlyzd/murup/issues/new";
pub const SAWERIA_URL: &str = "https://saweria.co/curlyzed";
pub const KOFI_URL: &str = "https://ko-fi.com/curlyzed";
pub const AUTHOR_SITE_URL: &str = "https://kaleksananbagus.com";
pub const RELEASES_URL: &str = "https://github.com/Crlyzd/murup/releases";

/// Opens an external HTTPS link in the user's default browser via `ShellExecuteW`.
pub fn open_url(url: &str) -> Result<()> {
    if !url.starts_with("https://") {
        return Err(MurupError::Ui(format!("refusing non-HTTPS URL: {url}")));
    }

    let op_wide: Vec<u16> = "open\0".encode_utf16().collect();
    let url_wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();

    // SAFETY: `op_wide` and `url_wide` are valid null-terminated UTF-16 buffers alive
    // for the duration of ShellExecuteW; HWND is null (no parent dialog).
    let res = unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR(op_wide.as_ptr()),
            PCWSTR(url_wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };

    if (res.0 as isize) <= 32 {
        return Err(MurupError::Win32 {
            context: "ShellExecuteW",
            detail: format!("failed opening URL (code {})", res.0 as isize),
        });
    }

    Ok(())
}

/// Resolves a UI link key emitted by `AboutTab` and opens the corresponding URL.
pub fn open_link_key(key: &str) -> Result<()> {
    let url = match key {
        "github" => GITHUB_REPO_URL,
        "docs" => DOCS_URL,
        "report" => REPORT_ISSUE_URL,
        "saweria" => SAWERIA_URL,
        "kofi" => KOFI_URL,
        "author" => AUTHOR_SITE_URL,
        "releases" => RELEASES_URL,
        other => return Err(MurupError::Ui(format!("unknown link key: {other}"))),
    };
    open_url(url)
}
