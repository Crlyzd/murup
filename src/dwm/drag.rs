use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, HTCAPTION, WM_NCLBUTTONDOWN};

use crate::error::{MurupError, Result};

/// Initiates native Win32 caption dragging from a borderless Slint titlebar.
pub fn begin_window_drag(hwnd: HWND) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "begin_window_drag",
            detail: "HWND is null".into(),
        });
    }

    // SAFETY: `hwnd` is non-null; ReleaseCapture drops any Slint mouse capture so
    // the subsequent synchronous WM_NCLBUTTONDOWN(HTCAPTION) enters Windows drag loop.
    unsafe {
        let _ = ReleaseCapture();
        SendMessageW(
            hwnd,
            WM_NCLBUTTONDOWN,
            WPARAM(HTCAPTION as usize),
            LPARAM(0),
        );
    }

    Ok(())
}
