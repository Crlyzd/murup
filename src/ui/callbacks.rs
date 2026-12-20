use std::rc::Rc;

use slint::ComponentHandle;

use crate::config::{BackdropMode, ThemeMode};
use crate::dwm::{begin_window_drag, hwnd_from_slint_window};
use crate::i18n::Language;
use crate::ui::{links, UiAction};
use crate::MainWindow;

/// Connects all Slint UI callbacks (drag, links, window controls, and `UiAction` dispatch).
pub fn bind_window_callbacks(window: &MainWindow, on_action: &Rc<dyn Fn(UiAction)>) {
    let weak_drag = window.as_weak();
    window.on_begin_drag(move || {
        #[cfg(debug_assertions)]
        eprintln!("[murup] ui callback: begin_drag");
        if let Some(w) = weak_drag.upgrade() {
            if let Ok(hwnd) = hwnd_from_slint_window(w.window()) {
                let _ = begin_window_drag(hwnd);
            }
        }
    });

    window.on_open_link(|key| {
        let _ = links::open_link_key(key.as_str());
    });

    macro_rules! wire {
        ($reg:ident => $body:expr) => {{
            let a = Rc::clone(on_action);
            window.$reg(move || a($body));
        }};
        ($reg:ident, |$($arg:ident),*| $body:expr) => {{
            let a = Rc::clone(on_action);
            window.$reg(move |$($arg),*| a($body));
        }};
    }

    wire!(on_minimize_window => UiAction::MinimizeWindow);
    wire!(on_close_to_tray => UiAction::HideToTray);
    wire!(on_toggle_hotspot, |on| UiAction::ToggleHotspot(on));
    wire!(on_save_identity, |ssid, password, band_index| UiAction::SaveIdentity {
        ssid: ssid.into(),
        password: password.into(),
        band_index,
    });
    wire!(on_select_adapter, |i| UiAction::SelectAdapter(i.max(0) as usize));
    wire!(on_select_medium, |i| UiAction::SelectMedium(i.max(0) as usize));
    wire!(on_toggle_powersave, |v| UiAction::TogglePowersaveOverride(v));
    wire!(on_toggle_autostart, |v| UiAction::ToggleAutoStart(v));
    wire!(on_select_timeout, |i| UiAction::SelectTimeout(i.max(0) as usize));
    wire!(on_select_backdrop, |i| UiAction::SelectBackdrop(
        if i == 1 { BackdropMode::MicaAlt } else { BackdropMode::Acrylic }
    ));
    wire!(on_select_theme, |dark| UiAction::SelectTheme(
        if dark { ThemeMode::Dark } else { ThemeMode::Light }
    ));
    wire!(on_select_language, |i| UiAction::SelectLanguage(
        Language::from_index(i.max(0) as usize)
    ));
    wire!(on_check_updates => UiAction::CheckUpdates);
    wire!(on_open_update_modal => UiAction::OpenUpdateModal);
    wire!(on_close_update_modal => UiAction::CloseUpdateModal);
    wire!(on_start_update => UiAction::StartUpdate);
    wire!(on_cancel_update => UiAction::CancelUpdate);
}
