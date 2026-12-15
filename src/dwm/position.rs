use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, SystemParametersInfoW, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOZORDER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::error::{MurupError, Result};

const EDGE_MARGIN_PX: i32 = 12;

/// Computes bottom-right coordinates inside the primary taskbar work area.
pub fn compute_bottom_right_coords(width_px: i32, height_px: i32) -> Result<(i32, i32)> {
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

    let x = (work_area.right - width_px - EDGE_MARGIN_PX).max(work_area.left);
    let y = (work_area.bottom - height_px - EDGE_MARGIN_PX).max(work_area.top);
    Ok((x, y))
}

/// Positions the flyout window in the bottom-right corner above the taskbar work area.
pub fn position_bottom_right(hwnd: HWND, width_px: i32, height_px: i32) -> Result<()> {
    if hwnd.0.is_null() {
        return Err(MurupError::Win32 {
            context: "position_bottom_right",
            detail: "HWND is null".into(),
        });
    }

    let (x, y) = compute_bottom_right_coords(width_px, height_px)?;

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
