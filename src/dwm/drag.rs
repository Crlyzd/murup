use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{FillRect, GetStockObject, BLACK_BRUSH, HBRUSH, HDC};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    IsWindowEnabled, ReleaseCapture, SetActiveWindow,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetClientRect, GetWindowLongPtrW, LoadImageW, PostMessageW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, GWL_STYLE, HTCAPTION,
    ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, STYLESTRUCT, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WM_ERASEBKGND, WM_LBUTTONUP,
    WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCLBUTTONDOWN, WM_NCPAINT, WM_SETICON,
    WM_STYLECHANGING, WS_CAPTION, WS_EX_NOACTIVATE,
    WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
};

use crate::error::{MurupError, Result};

const CHROME_STYLE_MASK: u32 = WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
const CAPTION_SUBCLASS_ID: usize = 1;

/// Ensures the flyout `HWND` is interactive (no click-through/no-activate flags) and focused.
pub fn ensure_interactive_window(hwnd: HWND) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "ensure_interactive_window",
            detail: "HWND is null".into(),
        });
    }

    // SAFETY: `hwnd` is non-null; querying and clearing extended window styles and
    // requesting foreground focus are standard Win32 operations on an owned window.
    unsafe {
        if !IsWindowEnabled(hwnd).as_bool() {
            #[cfg(debug_assertions)]
            eprintln!("[murup] warning: flyout HWND is disabled");
        }

        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let blocked = (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) as isize;
        if (ex_style & blocked) != 0 {
            let cleaned = ex_style & !blocked;
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, cleaned);
        }

        let _ = BringWindowToTop(hwnd);
        // Ignore FALSE if Windows denies foreground stealing while another app is active.
        let _ = SetForegroundWindow(hwnd);
        let _ = SetActiveWindow(hwnd);
    }

    Ok(())
}

/// Initiates native Win32 caption dragging from a borderless Slint titlebar.
pub fn begin_window_drag(hwnd: HWND) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "begin_window_drag",
            detail: "HWND is null".into(),
        });
    }

    // SAFETY: `hwnd` is non-null; ReleaseCapture drops any Slint mouse capture so
    // the subsequent synchronous WM_NCLBUTTONDOWN(HTCAPTION) enters Windows' modal drag loop.
    // Because the drag loop consumes the hardware mouse-up event, posting a synthetic
    // WM_LBUTTONUP after SendMessageW returns ensures winit/Slint receives the release
    // and clears the titlebar TouchArea's pointer grab.
    unsafe {
        let _ = ReleaseCapture();
        SendMessageW(
            hwnd,
            WM_NCLBUTTONDOWN,
            WPARAM(HTCAPTION as usize),
            LPARAM(0),
        );
        let _ = PostMessageW(hwnd, WM_LBUTTONUP, WPARAM(0), LPARAM(0));
    }

    Ok(())
}

// SAFETY: Invoked by ComCtl32 subclass dispatch on the UI thread with a valid `hwnd`.
// On `WM_NCCALCSIZE` with `wparam != 0`, returning `0` keeps the entire window rect as client area
// without dereferencing `lparam` (`NCCALCSIZE_PARAMS`).
// On `WM_NCACTIVATE`, forwarding with `LPARAM(-1)` lets `DefWindowProcW` update DWM's
// active/inactive backdrop state (so Acrylic/Mica stays active) without repainting `WP_CAPTION`.
// On `WM_NCPAINT`, returning `0` suppresses non-client painting (e.g. `RDW_FRAME` redraws).
// On `WM_ERASEBKGND`, `wparam` carries the Win32 `HDC` and `GetStockObject(BLACK_BRUSH)` returns a
// system stock brush that must not be deleted, clearing the GDI redirection bitmap to `(0,0,0,0)`.
// When `msg == WM_STYLECHANGING` and `wparam` selects `GWL_STYLE`, `lparam` points to a valid
// Win32-provided `STYLESTRUCT` whose `styleNew` field is masked to keep native caption chrome off.
// On `WM_NCDESTROY`, the subclass removes itself before forwarding to `DefSubclassProc`.
unsafe extern "system" fn caption_guard_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if msg == WM_NCCALCSIZE && wparam.0 != 0 {
        return LRESULT(0);
    } else if msg == WM_NCACTIVATE {
        return DefSubclassProc(hwnd, msg, wparam, LPARAM(-1));
    } else if msg == WM_NCPAINT {
        return LRESULT(0);
    } else if msg == WM_ERASEBKGND {
        let hdc = HDC(wparam.0 as *mut std::ffi::c_void);
        if !hdc.0.is_null() {
            let mut rect = RECT::default();
            if GetClientRect(hwnd, &mut rect).is_ok() {
                let _ = FillRect(hdc, &rect, HBRUSH(GetStockObject(BLACK_BRUSH).0));
            }
        }
        return LRESULT(1);
    } else if msg == WM_STYLECHANGING && wparam.0 == GWL_STYLE.0 as usize {
        let ss = lparam.0 as *mut STYLESTRUCT;
        if !ss.is_null() {
            (*ss).styleNew &= !CHROME_STYLE_MASK;
        }
    } else if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(caption_guard_proc), uid_subclass);
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// Strips native caption and min/max/close styles and guards against `winit` re-applying them.
pub fn strip_caption_buttons(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }

    // SAFETY: `hwnd` is non-null; `SetWindowSubclass` installs `caption_guard_proc` under our
    // unique `CAPTION_SUBCLASS_ID` (distinct from winit's `uid = 0`), and clearing frame styles
    // followed by `SetWindowPos(SWP_FRAMECHANGED)` updates DWM non-client chrome on the owned HWND.
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(caption_guard_proc), CAPTION_SUBCLASS_ID, 0);
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let chrome_mask = CHROME_STYLE_MASK as isize;
        if (style & chrome_mask) != 0 {
            let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style & !chrome_mask);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

/// Binds the embedded executable icon resource (ID 1) to the window's small and big icons.
pub fn apply_window_icons(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }

    // SAFETY: `hwnd` is non-null; `GetModuleHandleW(None)` returns the current exe module and
    // `LR_SHARED` ensures Windows caches and owns the loaded icon handles without leaking.
    unsafe {
        let Ok(hmod) = GetModuleHandleW(None) else {
            return;
        };
        let hinst: HINSTANCE = hmod.into();
        let flags = LR_DEFAULTCOLOR | LR_SHARED;
        let icon_res = PCWSTR(std::ptr::without_provenance::<u16>(1));
        if let Ok(small) = LoadImageW(Some(&hinst), icon_res, IMAGE_ICON, 16, 16, flags) {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_SMALL as usize),
                LPARAM(small.0 as isize),
            );
        }
        if let Ok(big) = LoadImageW(Some(&hinst), icon_res, IMAGE_ICON, 32, 32, flags) {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(big.0 as isize),
            );
        }
    }
}
