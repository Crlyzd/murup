use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::{s, w, HRESULT};
use windows::Win32::Foundation::{BOOL, FALSE, HWND, RECT, TRUE};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, SystemParametersInfoW, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOZORDER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::config::BackdropMode;
use crate::error::{MurupError, Result};

const DWM_BACKDROP_MICA_ALT: i32 = 4;
const DWM_BACKDROP_ACRYLIC: i32 = 3;
const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

static SYSTEM_BACKDROP_SUPPORTED: AtomicBool = AtomicBool::new(true);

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

/// Applies initial DWM frame setup, rounded corners, and backdrop/theme styling.
pub fn apply_window_appearance(hwnd: HWND, backdrop: BackdropMode, dark: bool) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "apply_window_appearance",
            detail: "HWND is null".into(),
        });
    }

    crate::dwm::drag::strip_caption_buttons(hwnd);
    crate::dwm::drag::apply_window_icons(hwnd);
    let _ = extend_frame_into_client_area(hwnd);

    let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
    // SAFETY: `hwnd` is non-null and `corner` is a valid stack-allocated DWM_WINDOW_CORNER_PREFERENCE.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        )
    };

    update_window_appearance(hwnd, backdrop, dark)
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
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark_flag as *const BOOL).cast(),
                size_of::<BOOL>() as u32,
            )
        };
    }

    if backdrop_changed {
        let backdrop_val = match backdrop {
            BackdropMode::Acrylic => DWM_BACKDROP_ACRYLIC,
            BackdropMode::MicaAlt => DWM_BACKDROP_MICA_ALT,
        };
        // SAFETY: `hwnd` is non-null and `backdrop_val` is a valid stack-allocated i32.
        let backdrop_res = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&backdrop_val as *const i32).cast(),
                size_of::<i32>() as u32,
            )
        };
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

/// Positions the flyout window in the bottom-right corner above the taskbar work area.
pub fn position_bottom_right(hwnd: HWND, width_px: i32, height_px: i32) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "position_bottom_right",
            detail: "HWND is null".into(),
        });
    }

    let mut work_area = RECT::default();
    // SAFETY: `work_area` is a valid mutable RECT pointer for SPI_GETWORKAREA.
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut work_area as *mut RECT).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .map_err(|e| MurupError::Win32 {
        context: "SystemParametersInfoW(SPI_GETWORKAREA)",
        detail: e.to_string(),
    })?;

    const EDGE_MARGIN_PX: i32 = 12;
    let x = (work_area.right - width_px - EDGE_MARGIN_PX).max(work_area.left);
    let y = (work_area.bottom - height_px - EDGE_MARGIN_PX).max(work_area.top);

    // SAFETY: `hwnd` is valid; target coordinates come from the system work area rect.
    unsafe {
        SetWindowPos(
            hwnd,
            HWND::default(),
            x,
            y,
            width_px,
            height_px,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| MurupError::Win32 {
        context: "SetWindowPos",
        detail: e.to_string(),
    })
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
