use std::cell::Cell;
use std::rc::Rc;

use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Global, ModelRc, SharedString, VecModel};

use crate::config::{BackdropMode, ThemeMode};
use crate::dwm::{
    ensure_interactive_window, hwnd_from_slint_window, position_bottom_right,
    prepare_window_chrome, restore_window_backdrop,
};
use crate::error::Result;
use crate::ui::qr;
use crate::ui::{UiSnapshot, UiUpdateState};
use crate::{ClientRow, MainWindow, MurupTheme};

/// Applies self-updater status, release metadata, and download progress to `MainWindow`.
pub fn apply_update_to_window(window: &MainWindow, u: &UiUpdateState) {
    window.set_update_status(u.status);
    window.set_update_status_text(u.status_text.clone().into());
    window.set_update_available(u.available);
    window.set_update_modal_open(u.modal_open);
    window.set_update_latest_version(u.latest_version.clone().into());
    window.set_update_size_text(u.size_text.clone().into());
    window.set_update_notes(u.notes.clone().into());
    window.set_update_can_install(u.can_install);
    window.set_update_phase(u.phase);
    window.set_update_progress(u.progress);
    window.set_update_progress_text(u.progress_text.clone().into());
}

/// Updates only the status countdown string on an active Slint window.
pub fn apply_countdown_to_window(window: &MainWindow, countdown: &str) {
    window.set_status_countdown(countdown.into());
}

/// Applies theme polarity and backdrop material flags to the `MurupTheme` Slint global.
pub fn sync_theme_to_window(window: &MainWindow, backdrop: BackdropMode, dark: bool) {
    let theme = MurupTheme::get(window);
    theme.set_is_dark(dark);
    theme.set_is_acrylic(backdrop == BackdropMode::Acrylic);
    theme.set_native_rounded_corners(crate::dwm::has_native_rounded_corners());
}

/// Applies DWM framing, bottom-right positioning, and interactivity on first `HWND` creation.
pub fn configure_native_window(
    slint_win: &slint::Window,
    hwnd: windows::Win32::Foundation::HWND,
    backdrop: BackdropMode,
    dark: bool,
    default_w: i32,
    default_h: i32,
) -> Result<()> {
    prepare_window_chrome(hwnd)?;
    let size = slint_win.size();
    let w = if size.width > 0 { size.width as i32 } else { default_w };
    let h = if size.height > 0 { size.height as i32 } else { default_h };
    position_bottom_right(hwnd, w, h)?;
    ensure_interactive_window(hwnd)?;
    restore_window_backdrop(hwnd, backdrop, dark)?;
    slint_win.request_redraw();
    Ok(())
}

/// Registers a winit event hook so DWM framing & caption stripping run the instant `HWND` exists.
pub fn attach_window_event_hook(
    window: &MainWindow,
    configured: Rc<Cell<bool>>,
    pending: Rc<Cell<(BackdropMode, bool)>>,
    last_dwm: Rc<Cell<Option<(BackdropMode, bool)>>>,
    default_w: i32,
    default_h: i32,
) {
    let weak = window.as_weak();
    window.window().on_winit_window_event(move |slint_win, _ev| {
        if !configured.get() {
            if let Ok(hwnd) = hwnd_from_slint_window(slint_win) {
                let (b, d) = pending.get();
                if configure_native_window(slint_win, hwnd, b, d, default_w, default_h).is_ok() {
                    configured.set(true);
                    last_dwm.set(Some((b, d)));
                    if let Some(mw) = weak.upgrade() {
                        sync_theme_to_window(&mw, b, d);
                    }
                    slint_win.request_redraw();
                }
            }
        }
        EventResult::Propagate
    });
}

/// Diff-applies `UiSnapshot` properties and regenerates the Wi-Fi QR image when credentials change.
pub fn apply_snapshot_to_window(
    window: &MainWindow,
    snap: &UiSnapshot,
    last_snapshot: &mut Option<UiSnapshot>,
    last_qr_creds: &mut Option<(String, String)>,
) -> Result<()> {
    if last_snapshot.as_ref() == Some(snap) {
        return Ok(());
    }
    let prev = last_snapshot.as_ref();
    macro_rules! set_if_changed {
        ($field:ident, $setter:ident, $val:expr) => {
            if prev.is_none_or(|p| p.$field != snap.$field) {
                window.$setter($val);
            }
        };
    }

    set_if_changed!(hotspot_active, set_hotspot_active, snap.hotspot_active);
    set_if_changed!(hotspot_busy, set_hotspot_busy, snap.hotspot_busy);
    set_if_changed!(status_countdown, set_status_countdown, snap.status_countdown.clone().into());
    set_if_changed!(ssid, set_ssid, snap.ssid.clone().into());
    set_if_changed!(password, set_password, snap.password.clone().into());
    set_if_changed!(band_index, set_band_index, snap.band_index);
    set_if_changed!(max_clients, set_max_clients, snap.max_clients);

    if prev.is_none_or(|p| p.clients != snap.clients) {
        let rows: Vec<ClientRow> = snap
            .clients
            .iter()
            .map(|c| ClientRow {
                hostname: c.hostname.clone().into(),
                ip: c.ip.clone().into(),
                mac: c.mac.clone().into(),
            })
            .collect();
        window.set_clients(ModelRc::new(Rc::new(VecModel::from(rows))));
    }

    if prev.is_none_or(|p| p.adapters != snap.adapters) {
        let adapters: Vec<SharedString> = snap.adapters.iter().cloned().map(Into::into).collect();
        window.set_adapters(ModelRc::new(Rc::new(VecModel::from(adapters))));
    }
    set_if_changed!(selected_adapter_index, set_adapter_index, snap.selected_adapter_index);
    set_if_changed!(medium_index, set_medium_index, snap.medium_index);
    set_if_changed!(powersave_override, set_powersave_override, snap.powersave_override);
    set_if_changed!(auto_start, set_auto_start, snap.auto_start);
    set_if_changed!(timeout_index, set_timeout_index, snap.timeout_index);
    if prev.is_none_or(|p| p.backdrop != snap.backdrop) {
        window.set_backdrop_index(if snap.backdrop == BackdropMode::MicaAlt { 1 } else { 0 });
    }
    set_if_changed!(language, set_language_index, snap.language.to_index() as i32);
    if prev.is_none_or(|p| p.backdrop != snap.backdrop || p.theme != snap.theme) {
        sync_theme_to_window(window, snap.backdrop, snap.theme == ThemeMode::Dark);
    }

    let creds = (snap.ssid.clone(), snap.password.clone());
    if last_qr_creds.as_ref() != Some(&creds) {
        let payload = qr::build_wifi_payload(&snap.ssid, &snap.password);
        let qr_img = qr::render_wifi_qr_image(&payload)?;
        window.set_qr_image(qr_img);
        *last_qr_creds = Some(creds);
    }

    *last_snapshot = Some(snap.clone());
    Ok(())
}
