use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::{s, w, HRESULT};
use windows::Win32::Foundation::{BOOL, FALSE, HWND, TRUE};
use windows::Win32::Graphics::Dwm::{
    DwmFlush, DwmSetWindowAttribute, DWMSBT_NONE, DWMWCP_ROUND, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
    DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{RedrawWindow, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
};

use crate::config::BackdropMode;
use crate::error::{MurupError, Result};

const DWM_BACKDROP_MICA_ALT: i32 = 4;
const DWM_BACKDROP_ACRYLIC: i32 = 3;
const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

static SYSTEM_BACKDROP_SUPPORTED: AtomicBool = AtomicBool::new(true);
static DWM_ROUNDED_CORNERS_SUPPORTED: AtomicBool = AtomicBool::new(true);

/// Returns whether DWM accepted `DWMWCP_ROUND` native rounded corners on this OS build.
pub fn has_native_rounded_corners() -> bool {
    DWM_ROUNDED_CORNERS_SUPPORTED.load(Ordering::Relaxed)
}

#[repr(C)]
struct Margins {
    cx_left_width: i32,
    cx_right_width: i32,
    cy_top_height: i32,
    cy_bottom_height: i32,
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

type DwmExtendFn = unsafe extern "system" fn(HWND, *const Margins) -> HRESULT;
type SetWindowCompAttrFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

/// Extracts the Win32 `HWND` from a Slint window handle.
pub fn hwnd_from_slint_window(window: &slint::Window) -> Result<HWND> {
    let window_handle = window.window_handle();
    let handle = window_handle
        .window_handle()
        .map_err(|e| MurupError::Ui(format!("failed acquiring raw window handle: {e}")))?;

    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Ok(HWND(win32.hwnd.get() as *mut c_void)),
        other => Err(MurupError::Unsupported(format!(
            "expected Win32 window handle, got {other:?}"
        ))),
    }
}

// SAFETY: Caller must guarantee `hwnd` is a valid non-null `HWND` and `val` matches `attr`.
unsafe fn set_dwm_attr<T>(
    hwnd: HWND,
    attr: DWMWINDOWATTRIBUTE,
    val: &T,
) -> windows::core::Result<()> {
    // SAFETY: Caller guarantees `hwnd` is valid and `val` matches `attr`'s expected ABI size.
    unsafe { DwmSetWindowAttribute(hwnd, attr, (val as *const T).cast(), size_of::<T>() as u32) }
}

/// Strips native caption chrome, binds embedded icons, and enables native rounded corners.
pub fn prepare_window_chrome(hwnd: HWND) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "prepare_window_chrome",
            detail: "HWND is null".into(),
        });
    }

    crate::dwm::drag::strip_caption_buttons(hwnd);
    crate::dwm::drag::apply_window_icons(hwnd);

    let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
    // SAFETY: `hwnd` is non-null and `corner` is a valid stack-allocated `DWM_WINDOW_CORNER_PREFERENCE`.
    let corner_res = unsafe { set_dwm_attr(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner) };
    DWM_ROUNDED_CORNERS_SUPPORTED.store(corner_res.is_ok(), Ordering::Relaxed);
    Ok(())
}

/// Applies or restores extended DWM frame, Acrylic/Mica Alt backdrop, and composition flush.
pub fn restore_window_backdrop(hwnd: HWND, backdrop: BackdropMode, dark: bool) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "restore_window_backdrop",
            detail: "HWND is null".into(),
        });
    }
    commit_backdrop_and_frame(hwnd, backdrop, dark)
}

fn commit_backdrop_and_frame(hwnd: HWND, backdrop: BackdropMode, dark: bool) -> Result<()> {
    crate::dwm::drag::strip_caption_buttons(hwnd);
    let _ = extend_frame_into_client_area(hwnd);

    if backdrop == BackdropMode::Acrylic && SYSTEM_BACKDROP_SUPPORTED.load(Ordering::Relaxed) {
        let none_val: i32 = DWMSBT_NONE.0;
        // SAFETY: `hwnd` is non-null and `none_val` is a valid stack-allocated `i32` (`DWMSBT_NONE`).
        let _ = unsafe { set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &none_val) };
    }

    update_window_appearance(hwnd, backdrop, dark)?;

    // SAFETY: `hwnd` is non-null; `SWP_FRAMECHANGED` forces DWM to recompute the extended
    // frame and backdrop material without moving, resizing, or changing window z-order/focus.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            HWND::default(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
    erase_redirection_bitmap(hwnd);
    // SAFETY: `DwmFlush` synchronizes the DWM composition batch for the current desktop session.
    let _ = unsafe { DwmFlush() };
    Ok(())
}

fn erase_redirection_bitmap(hwnd: HWND) {
    // SAFETY: `hwnd` is non-null and `RDW_ERASE | RDW_INVALIDATE | RDW_FRAME` triggers
    // `WM_ERASEBKGND` so `i-slint-backend-winit`'s `erase_background` subclass clears any
    // pre-configuration or stale GDI artifacts from the redirection bitmap.
    let _ = unsafe { RedrawWindow(hwnd, None, None, RDW_ERASE | RDW_INVALIDATE | RDW_FRAME) };
}

/// Updates DWM backdrop mode and dark/light frame flag without resetting the extended frame.
pub fn update_window_appearance(hwnd: HWND, backdrop: BackdropMode, dark: bool) -> Result<()> {
    update_window_appearance_delta(hwnd, backdrop, dark, true, true)
}

/// Updates only the changed DWM appearance attributes (theme polarity and/or backdrop material).
pub fn update_window_appearance_delta(
    hwnd: HWND, backdrop: BackdropMode, dark: bool, backdrop_changed: bool, dark_changed: bool,
) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "update_window_appearance_delta", detail: "HWND is null".into(),
        });
    }

    if dark_changed {
        let dark_flag: BOOL = if dark { TRUE } else { FALSE };
        // SAFETY: `hwnd` is non-null and `dark_flag` is a valid stack-allocated BOOL.
        let _ = unsafe { set_dwm_attr(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark_flag) };
    }

    if backdrop_changed {
        let backdrop_val = match backdrop {
            BackdropMode::Acrylic => DWM_BACKDROP_ACRYLIC,
            BackdropMode::MicaAlt => DWM_BACKDROP_MICA_ALT,
        };
        // SAFETY: `hwnd` is non-null and `backdrop_val` is a valid stack-allocated i32.
        let backdrop_res = unsafe { set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop_val) };
        let supported = backdrop_res.is_ok();
        SYSTEM_BACKDROP_SUPPORTED.store(supported, Ordering::Relaxed);
        if !supported {
            apply_win10_acrylic_fallback(hwnd, dark);
        }
    } else if dark_changed && !SYSTEM_BACKDROP_SUPPORTED.load(Ordering::Relaxed) {
        apply_win10_acrylic_fallback(hwnd, dark);
    }

    Ok(())
}

fn extend_frame_into_client_area(hwnd: HWND) -> Result<()> {
    // SAFETY: `dwmapi.dll` is statically linked via DwmSetWindowAttribute; signature matches Win32 SDK.
    unsafe {
        let hmod = GetModuleHandleW(w!("dwmapi.dll")).map_err(|e| MurupError::Win32 {
            context: "GetModuleHandleW(dwmapi.dll)",
            detail: e.to_string(),
        })?;
        let proc_addr = GetProcAddress(hmod, s!("DwmExtendFrameIntoClientArea")).ok_or_else(|| {
            MurupError::Unsupported("DwmExtendFrameIntoClientArea not exported".into())
        })?;
        let func: DwmExtendFn = std::mem::transmute(proc_addr);
        let margins = Margins {
            cx_left_width: -1,
            cx_right_width: -1,
            cy_top_height: -1,
            cy_bottom_height: -1,
        };
        func(hwnd, &margins)
            .ok()
            .map_err(|e| MurupError::Win32 {
                context: "DwmExtendFrameIntoClientArea",
                detail: e.to_string(),
            })
    }
}

fn apply_win10_acrylic_fallback(hwnd: HWND, dark: bool) {
    // SAFETY: `user32.dll` is always loaded in GUI processes; SetWindowCompositionAttribute
    // is looked up dynamically and invoked only if present with matching C ABI structs.
    unsafe {
        let Ok(hmod) = GetModuleHandleW(w!("user32.dll")) else {
            return;
        };
        let Some(proc_addr) = GetProcAddress(hmod, s!("SetWindowCompositionAttribute")) else {
            return;
        };
        let func: SetWindowCompAttrFn = std::mem::transmute(proc_addr);
        let mut policy = AccentPolicy {
            accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
            accent_flags: 2,
            gradient_color: if dark { 0x4816_161C } else { 0x55F2_F2F7 },
            animation_id: 0,
        };
        let mut data = WindowCompositionAttribData {
            attrib: WCA_ACCENT_POLICY,
            pv_data: (&mut policy as *mut AccentPolicy).cast(),
            cb_data: size_of::<AccentPolicy>(),
        };
        let _ = func(hwnd, &mut data);
    }
}
