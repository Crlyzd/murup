pub mod links;
pub mod qr;
pub mod types;

pub use types::{telemetry_text, to_ui_strings, UiAction, UiClientRow, UiSnapshot};

use std::rc::Rc;

use slint::{ComponentHandle, Global, ModelRc, SharedString, VecModel};

use crate::config::{BackdropMode, ThemeMode};
use crate::dwm::{apply_window_appearance, begin_window_drag, hwnd_from_slint_window, position_bottom_right};
use crate::error::{MurupError, Result};
use crate::i18n::Language;
use crate::{ClientRow, MainWindow, MurupTheme};

const DEFAULT_WIDTH_PX: i32 = 460;
const DEFAULT_HEIGHT_PX: i32 = 610;

/// Owns the Slint `MainWindow` and bridges snapshots/actions without tethering coupling.
pub struct UiController {
    window: MainWindow,
    positioned: bool,
    visible: bool,
    last_qr_creds: Option<(String, String)>,
}

impl UiController {
    /// Instantiates the Slint flyout window (initially hidden) with English defaults.
    pub fn new() -> Result<Self> {
        let window =
            MainWindow::new().map_err(|e| MurupError::Ui(format!("Slint init failed: {e}")))?;
        let controller = Self {
            window,
            positioned: false,
            visible: false,
            last_qr_creds: None,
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

    /// Applies the current DWM backdrop and Slint theme palette.
    pub fn refresh_appearance(&self, backdrop: BackdropMode, dark: bool) -> Result<()> {
        MurupTheme::get(&self.window).set_is_dark(dark);
        let hwnd = hwnd_from_slint_window(self.window.window())?;
        apply_window_appearance(hwnd, backdrop, dark)
    }

    /// Shows the frosted flyout window and positions it bottom-right on first display.
    pub fn show_flyout(&mut self, backdrop: BackdropMode, dark: bool) -> Result<()> {
        MurupTheme::get(&self.window).set_is_dark(dark);
        self.window
            .show()
            .map_err(|e| MurupError::Ui(format!("failed showing window: {e}")))?;

        let hwnd = hwnd_from_slint_window(self.window.window())?;
        apply_window_appearance(hwnd, backdrop, dark)?;

        if !self.positioned {
            let size = self.window.window().size();
            let w = if size.width > 0 { size.width as i32 } else { DEFAULT_WIDTH_PX };
            let h = if size.height > 0 { size.height as i32 } else { DEFAULT_HEIGHT_PX };
            position_bottom_right(hwnd, w, h)?;
            self.positioned = true;
        }
        self.visible = true;
        Ok(())
    }

    /// Hides the flyout window back to the system tray without terminating the process.
    pub fn hide_flyout(&mut self) -> Result<()> {
        self.window
            .hide()
            .map_err(|e| MurupError::Ui(format!("failed hiding window: {e}")))?;
        self.visible = false;
        Ok(())
    }

    /// Synchronizes state snapshot properties and regenerates the vector QR when credentials change.
    pub fn apply_snapshot(&mut self, snap: &UiSnapshot) -> Result<()> {
        self.window.set_hotspot_active(snap.hotspot_active);
        self.window.set_status_countdown(snap.status_countdown.clone().into());
        self.window.set_ssid(snap.ssid.clone().into());
        self.window.set_password(snap.password.clone().into());
        self.window.set_band_index(snap.band_index);
        self.window.set_max_clients(snap.max_clients);

        let rows: Vec<ClientRow> = snap
            .clients
            .iter()
            .map(|c| ClientRow {
                hostname: c.hostname.clone().into(),
                ip: c.ip.clone().into(),
                mac: c.mac.clone().into(),
            })
            .collect();
        self.window.set_clients(ModelRc::new(Rc::new(VecModel::from(rows))));

        let adapters: Vec<SharedString> = snap.adapters.iter().cloned().map(Into::into).collect();
        self.window.set_adapters(ModelRc::new(Rc::new(VecModel::from(adapters))));
        self.window.set_adapter_index(snap.selected_adapter_index);
        self.window.set_medium_index(snap.medium_index);
        self.window.set_powersave_override(snap.powersave_override);
        self.window.set_auto_start(snap.auto_start);
        self.window.set_timeout_index(snap.timeout_index);
        self.window.set_backdrop_index(match snap.backdrop {
            BackdropMode::Acrylic => 0,
            BackdropMode::Mica => 1,
        });
        self.window.set_language_index(snap.language.to_index() as i32);
        self.window.set_telemetry_label(telemetry_text(snap.backdrop).into());
        MurupTheme::get(&self.window).set_is_dark(snap.theme == ThemeMode::Dark);

        let creds = (snap.ssid.clone(), snap.password.clone());
        if self.last_qr_creds.as_ref() != Some(&creds) {
            let payload = qr::build_wifi_payload(&snap.ssid, &snap.password);
            let qr_img = qr::render_wifi_qr_svg(&payload)?;
            self.window.set_qr_image(qr_img);
            self.last_qr_creds = Some(creds);
        }

        Ok(())
    }

    /// Connects all Slint UI callbacks (drag, links, window controls, and `UiAction` dispatch).
    pub fn wire_callbacks(&self, on_action: impl Fn(UiAction) + Clone + 'static) {
        let weak_drag = self.window.as_weak();
        self.window.on_begin_drag(move || {
            if let Some(w) = weak_drag.upgrade() {
                if let Ok(hwnd) = hwnd_from_slint_window(w.window()) {
                    let _ = begin_window_drag(hwnd);
                }
            }
        });

        self.window.on_open_link(|key| {
            let _ = links::open_link_key(key.as_str());
        });

        let a = on_action.clone();
        self.window.on_minimize_window(move || a(UiAction::MinimizeWindow));

        let a = on_action.clone();
        self.window.on_close_to_tray(move || a(UiAction::HideToTray));

        let a = on_action.clone();
        self.window.on_toggle_hotspot(move |on| a(UiAction::ToggleHotspot(on)));

        let a = on_action.clone();
        self.window.on_save_identity(move |ssid, password, band_index| {
            a(UiAction::SaveIdentity {
                ssid: ssid.into(),
                password: password.into(),
                band_index,
            });
        });

        let a = on_action.clone();
        self.window.on_select_adapter(move |i| a(UiAction::SelectAdapter(i.max(0) as usize)));

        let a = on_action.clone();
        self.window.on_select_medium(move |i| a(UiAction::SelectMedium(i.max(0) as usize)));

        let a = on_action.clone();
        self.window.on_toggle_powersave(move |v| a(UiAction::TogglePowersaveOverride(v)));

        let a = on_action.clone();
        self.window.on_toggle_autostart(move |v| a(UiAction::ToggleAutoStart(v)));

        let a = on_action.clone();
        self.window.on_select_timeout(move |i| a(UiAction::SelectTimeout(i.max(0) as usize)));

        let a = on_action.clone();
        self.window.on_select_backdrop(move |i| {
            let mode = if i == 1 { BackdropMode::Mica } else { BackdropMode::Acrylic };
            a(UiAction::SelectBackdrop(mode));
        });

        let a = on_action.clone();
        self.window.on_select_theme(move |dark| {
            let mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
            a(UiAction::SelectTheme(mode));
        });

        self.window.on_select_language(move |i| {
            on_action(UiAction::SelectLanguage(Language::from_index(i.max(0) as usize)));
        });
    }
}
