pub mod links;
pub mod qr;
pub mod types;

pub use types::{to_ui_strings, UiAction, UiClientRow, UiSnapshot};

use std::rc::Rc;

use slint::{ComponentHandle, Global, ModelRc, SharedString, VecModel};

use crate::config::{BackdropMode, ThemeMode};
use crate::dwm::{
    apply_window_appearance, begin_window_drag, ensure_interactive_window, hwnd_from_slint_window,
    position_bottom_right, update_window_appearance_delta,
};
use crate::error::{MurupError, Result};
use crate::i18n::Language;
use crate::{ClientRow, MainWindow, MurupTheme};

const DEFAULT_WIDTH_PX: i32 = 460;
const DEFAULT_HEIGHT_PX: i32 = 520;

/// Owns the Slint `MainWindow` and bridges snapshots/actions without tethering coupling.
pub struct UiController {
    window: MainWindow,
    positioned: bool,
    visible: bool,
    last_qr_creds: Option<(String, String)>,
    last_snapshot: Option<UiSnapshot>,
    last_dwm_appearance: Option<(BackdropMode, bool)>,
}

impl UiController {
    /// Instantiates the Slint flyout window (initially hidden) with English defaults.
    pub fn new() -> Result<Self> {
        let window = MainWindow::new().map_err(|e| MurupError::Ui(format!("Slint init failed: {e}")))?;
        let controller = Self {
            window, positioned: false, visible: false,
            last_qr_creds: None, last_snapshot: None, last_dwm_appearance: None,
        };
        controller.apply_strings(Language::En);
        Ok(controller)
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Updates all localized UI labels across all three tabs.
    pub fn apply_strings(&self, lang: Language) {
        self.window.set_strings(to_ui_strings(lang.strings()));
    }

    fn sync_theme(&self, backdrop: BackdropMode, dark: bool) {
        let theme = MurupTheme::get(&self.window);
        theme.set_is_dark(dark);
        theme.set_is_acrylic(backdrop == BackdropMode::Acrylic);
    }

    fn apply_dwm_delta(&mut self, hwnd: windows::Win32::Foundation::HWND, backdrop: BackdropMode, dark: bool) -> Result<()> {
        let (bc, dc) = match self.last_dwm_appearance {
            Some((pb, pd)) => (pb != backdrop, pd != dark),
            None => (true, true),
        };
        if bc || dc {
            update_window_appearance_delta(hwnd, backdrop, dark, bc, dc)?;
            self.last_dwm_appearance = Some((backdrop, dark));
        }
        Ok(())
    }

    /// Applies the current DWM backdrop and Slint theme palette.
    pub fn refresh_appearance(&mut self, backdrop: BackdropMode, dark: bool) -> Result<()> {
        self.sync_theme(backdrop, dark);
        self.window.window().request_redraw();
        if self.last_dwm_appearance == Some((backdrop, dark)) {
            return Ok(());
        }
        let hwnd = hwnd_from_slint_window(self.window.window())?;
        self.apply_dwm_delta(hwnd, backdrop, dark)
    }

    /// Completes deferred DWM styling, positioning, and focus once the native `HWND` exists.
    pub fn ensure_window_configured(&mut self, backdrop: BackdropMode, dark: bool) -> Result<()> {
        if !self.visible || self.positioned {
            return Ok(());
        }
        let hwnd = match hwnd_from_slint_window(self.window.window()) {
            Ok(hwnd) => hwnd,
            // Native HWND is not materialized until winit processes the first event-loop tick.
            Err(MurupError::Ui(msg)) if msg.contains("unavailable") => return Ok(()),
            Err(e) => return Err(e),
        };
        apply_window_appearance(hwnd, backdrop, dark)?;
        self.last_dwm_appearance = Some((backdrop, dark));
        let size = self.window.window().size();
        let w = if size.width > 0 { size.width as i32 } else { DEFAULT_WIDTH_PX };
        let h = if size.height > 0 { size.height as i32 } else { DEFAULT_HEIGHT_PX };
        position_bottom_right(hwnd, w, h)?;
        self.positioned = true;
        ensure_interactive_window(hwnd)
    }

    /// Shows the frosted flyout window and positions it bottom-right on first display.
    pub fn show_flyout(&mut self, backdrop: BackdropMode, dark: bool) -> Result<()> {
        self.sync_theme(backdrop, dark);
        self.window.show().map_err(|e| MurupError::Ui(format!("failed showing window: {e}")))?;
        self.visible = true;

        if !self.positioned {
            self.ensure_window_configured(backdrop, dark)
        } else {
            let hwnd = hwnd_from_slint_window(self.window.window())?;
            self.apply_dwm_delta(hwnd, backdrop, dark)?;
            ensure_interactive_window(hwnd)
        }
    }

    /// Hides the flyout window back to the system tray without terminating the process.
    pub fn hide_flyout(&mut self) -> Result<()> {
        self.window.hide().map_err(|e| MurupError::Ui(format!("failed hiding window: {e}")))?;
        self.visible = false;
        Ok(())
    }

    /// Synchronizes state snapshot properties and regenerates the vector QR when credentials change.
    pub fn apply_snapshot(&mut self, snap: &UiSnapshot) -> Result<()> {
        if self.last_snapshot.as_ref() == Some(snap) {
            return Ok(());
        }
        let prev = self.last_snapshot.as_ref();
        macro_rules! set_if_changed {
            ($field:ident, $setter:ident, $val:expr) => {
                if prev.is_none_or(|p| p.$field != snap.$field) {
                    self.window.$setter($val);
                }
            };
        }

        set_if_changed!(hotspot_active, set_hotspot_active, snap.hotspot_active);
        set_if_changed!(status_countdown, set_status_countdown, snap.status_countdown.clone().into());
        set_if_changed!(ssid, set_ssid, snap.ssid.clone().into());
        set_if_changed!(password, set_password, snap.password.clone().into());
        set_if_changed!(band_index, set_band_index, snap.band_index);
        set_if_changed!(max_clients, set_max_clients, snap.max_clients);

        if prev.is_none_or(|p| p.clients != snap.clients) {
            let rows: Vec<ClientRow> = snap.clients.iter().map(|c| ClientRow {
                hostname: c.hostname.clone().into(), ip: c.ip.clone().into(), mac: c.mac.clone().into(),
            }).collect();
            self.window.set_clients(ModelRc::new(Rc::new(VecModel::from(rows))));
        }

        if prev.is_none_or(|p| p.adapters != snap.adapters) {
            let adapters: Vec<SharedString> = snap.adapters.iter().cloned().map(Into::into).collect();
            self.window.set_adapters(ModelRc::new(Rc::new(VecModel::from(adapters))));
        }
        set_if_changed!(selected_adapter_index, set_adapter_index, snap.selected_adapter_index);
        set_if_changed!(medium_index, set_medium_index, snap.medium_index);
        set_if_changed!(powersave_override, set_powersave_override, snap.powersave_override);
        set_if_changed!(auto_start, set_auto_start, snap.auto_start);
        set_if_changed!(timeout_index, set_timeout_index, snap.timeout_index);
        if prev.is_none_or(|p| p.backdrop != snap.backdrop) {
            self.window.set_backdrop_index(if snap.backdrop == BackdropMode::MicaAlt { 1 } else { 0 });
        }
        set_if_changed!(language, set_language_index, snap.language.to_index() as i32);
        if prev.is_none_or(|p| p.backdrop != snap.backdrop || p.theme != snap.theme) {
            self.sync_theme(snap.backdrop, snap.theme == ThemeMode::Dark);
        }

        let creds = (snap.ssid.clone(), snap.password.clone());
        if self.last_qr_creds.as_ref() != Some(&creds) {
            let payload = qr::build_wifi_payload(&snap.ssid, &snap.password);
            let qr_img = qr::render_wifi_qr_svg(&payload)?;
            self.window.set_qr_image(qr_img);
            self.last_qr_creds = Some(creds);
        }

        self.last_snapshot = Some(snap.clone());
        Ok(())
    }

    /// Connects all Slint UI callbacks (drag, links, window controls, and `UiAction` dispatch).
    pub fn wire_callbacks(&self, on_action: impl Fn(UiAction) + Clone + 'static) {
        let weak_drag = self.window.as_weak();
        self.window.on_begin_drag(move || {
            #[cfg(debug_assertions)]
            eprintln!("[murup] ui callback: begin_drag");
            if let Some(w) = weak_drag.upgrade() {
                if let Ok(hwnd) = hwnd_from_slint_window(w.window()) {
                    let _ = begin_window_drag(hwnd);
                }
            }
        });

        self.window.on_open_link(|key| { let _ = links::open_link_key(key.as_str()); });

        let a = on_action.clone();
        self.window.on_minimize_window(move || {
            #[cfg(debug_assertions)]
            eprintln!("[murup] ui callback: minimize_window");
            a(UiAction::MinimizeWindow);
        });

        let a = on_action.clone();
        self.window.on_close_to_tray(move || {
            #[cfg(debug_assertions)]
            eprintln!("[murup] ui callback: close_to_tray");
            a(UiAction::HideToTray);
        });

        let a = on_action.clone();
        self.window.on_toggle_hotspot(move |on| {
            #[cfg(debug_assertions)]
            eprintln!("[murup] ui callback: toggle_hotspot({on})");
            a(UiAction::ToggleHotspot(on));
        });

        macro_rules! wire {
            ($reg:ident, |$($arg:ident),*| $body:expr) => {{
                let a = on_action.clone();
                self.window.$reg(move |$($arg),*| a($body));
            }};
        }

        wire!(on_save_identity, |ssid, password, band_index| UiAction::SaveIdentity {
            ssid: ssid.into(), password: password.into(), band_index,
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
        self.window.on_select_language(move |i| {
            on_action(UiAction::SelectLanguage(Language::from_index(i.max(0) as usize)));
        });
    }
}
