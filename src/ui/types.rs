use crate::config::{BackdropMode, ThemeMode};
use crate::i18n::{Language, Translations};
use crate::UiStrings;

/// Single connected client row displayed in the Hotspot tab roster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiClientRow {
    pub hostname: String,
    pub ip: String,
    pub mac: String,
}

/// Complete UI-facing state snapshot pushed from `main.rs` into `UiController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSnapshot {
    pub hotspot_active: bool,
    pub status_countdown: String,
    pub ssid: String,
    pub password: String,
    pub band_index: i32,
    pub max_clients: i32,
    pub clients: Vec<UiClientRow>,
    pub adapters: Vec<String>,
    pub selected_adapter_index: i32,
    pub medium_index: i32,
    pub powersave_override: bool,
    pub auto_start: bool,
    pub timeout_index: i32,
    pub backdrop: BackdropMode,
    pub theme: ThemeMode,
    pub language: Language,
}

/// Decoupled user actions emitted from Slint controls to the application coordinator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    ToggleHotspot(bool),
    SaveIdentity {
        ssid: String,
        password: String,
        band_index: i32,
    },
    SelectAdapter(usize),
    SelectMedium(usize),
    TogglePowersaveOverride(bool),
    ToggleAutoStart(bool),
    SelectTimeout(usize),
    SelectBackdrop(BackdropMode),
    SelectTheme(ThemeMode),
    SelectLanguage(Language),
    MinimizeWindow,
    HideToTray,
}

/// Formats the runtime telemetry footer string for the About tab.
pub fn telemetry_text(backdrop: BackdropMode) -> String {
    let mode = match backdrop {
        BackdropMode::Acrylic => "DWM Acrylic",
        BackdropMode::Mica => "DWM Mica",
    };
    format!("Slint Native • Rust WinRT • {mode}")
}

/// Converts a static `Translations` bundle into the Slint `UiStrings` struct.
pub fn to_ui_strings(t: Translations) -> UiStrings {
    UiStrings {
        tab_hotspot: t.tab_hotspot.into(),
        tab_settings: t.tab_settings.into(),
        tab_about: t.tab_about.into(),
        status_active_prefix: t.status_active_prefix.into(),
        status_stopped: t.status_stopped.into(),
        hotspot_title: t.hotspot_title.into(),
        hotspot_sub: t.hotspot_sub.into(),
        identity_title: t.identity_title.into(),
        edit_label: t.edit_label.into(),
        save_label: t.save_label.into(),
        password_label: t.password_label.into(),
        band_label: t.band_label.into(),
        scan_qr_label: t.scan_qr_label.into(),
        clients_title: t.clients_title.into(),
        clients_of_word: t.clients_of_word.into(),
        col_hostname: t.col_hostname.into(),
        col_ip: t.col_ip.into(),
        col_mac: t.col_mac.into(),
        empty_clients: t.empty_clients.into(),
        adapter_label: t.adapter_label.into(),
        medium_label: t.medium_label.into(),
        powersave_title: t.powersave_title.into(),
        powersave_sub: t.powersave_sub.into(),
        autostart_title: t.autostart_title.into(),
        autostart_sub: t.autostart_sub.into(),
        timeout_label: t.timeout_label.into(),
        minute_1: t.minute_1.into(),
        minute_3: t.minute_3.into(),
        minute_5: t.minute_5.into(),
        backdrop_label: t.backdrop_label.into(),
        theme_label: t.theme_label.into(),
        theme_dark: t.theme_dark.into(),
        theme_light: t.theme_light.into(),
        language_label: t.language_label.into(),
        about_desc: t.about_desc.into(),
        made_with: t.made_with.into(),
        made_by: t.made_by.into(),
        btn_github: t.btn_github.into(),
        btn_docs: t.btn_docs.into(),
        support_dev: t.support_dev.into(),
        btn_report: t.btn_report.into(),
    }
}
