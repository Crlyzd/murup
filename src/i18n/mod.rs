mod locales;
mod locales_jv;

use serde::{Deserialize, Serialize};

/// Five built-in UI languages matching Bukaake's localization set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    En,
    Id,
    JvNgoko,
    JvKrama,
    JvMalangan,
}

impl Language {
    pub const ALL: [Language; 5] = [
        Language::En,
        Language::Id,
        Language::JvNgoko,
        Language::JvKrama,
        Language::JvMalangan,
    ];

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Language::En)
    }

    pub fn to_index(self) -> usize {
        Self::ALL.iter().position(|&l| l == self).unwrap_or(0)
    }

    pub fn strings(self) -> Translations {
        locales::translations_for(self)
    }
}

/// Complete localized UI string bundle for all three tabs and tray tooltips.
#[derive(Debug, Clone, Copy)]
pub struct Translations {
    pub tab_hotspot: &'static str,
    pub tab_settings: &'static str,
    pub tab_about: &'static str,
    pub status_active_prefix: &'static str,
    pub status_stopped: &'static str,
    pub hotspot_title: &'static str,
    pub hotspot_sub: &'static str,
    pub identity_title: &'static str,
    pub edit_label: &'static str,
    pub save_label: &'static str,
    pub cancel_label: &'static str,
    pub password_label: &'static str,
    pub band_label: &'static str,
    pub scan_qr_label: &'static str,
    pub clients_title: &'static str,
    pub clients_of_word: &'static str,
    pub col_hostname: &'static str,
    pub col_ip: &'static str,
    pub col_mac: &'static str,
    pub empty_clients: &'static str,
    pub adapter_label: &'static str,
    pub medium_label: &'static str,
    pub powersave_title: &'static str,
    pub powersave_sub: &'static str,
    pub autostart_title: &'static str,
    pub autostart_sub: &'static str,
    pub timeout_label: &'static str,
    pub minute_1: &'static str,
    pub minute_3: &'static str,
    pub minute_5: &'static str,
    pub backdrop_label: &'static str,
    pub theme_label: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub language_label: &'static str,
    pub about_desc: &'static str,
    pub made_with: &'static str,
    pub made_by: &'static str,
    pub btn_github: &'static str,
    pub btn_docs: &'static str,
    pub support_dev: &'static str,
    pub btn_report: &'static str,
    pub tray_open: &'static str,
    pub tray_toggle: &'static str,
    pub tray_exit: &'static str,
    pub update_checking: &'static str,
    pub update_latest: &'static str,
    pub update_available_prefix: &'static str,
    pub update_check_error: &'static str,
    pub btn_check_update: &'static str,
    pub btn_view_update: &'static str,
    pub update_modal_title: &'static str,
    pub update_ready_sub: &'static str,
    pub btn_update_restart: &'static str,
    pub btn_view_github: &'static str,
    pub btn_later: &'static str,
    pub update_downloading: &'static str,
    pub update_verifying: &'static str,
    pub update_applying: &'static str,
    pub update_failed_title: &'static str,
    pub update_no_notes: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_have_populated_strings() {
        for lang in Language::ALL {
            let t = lang.strings();
            assert!(!t.tab_hotspot.is_empty());
            assert!(!t.tab_settings.is_empty());
            assert!(!t.tab_about.is_empty());
            assert!(!t.hotspot_title.is_empty());
            assert!(!t.cancel_label.is_empty());
            assert!(!t.about_desc.is_empty());
            assert!(!t.tray_exit.is_empty());
            assert!(!t.update_checking.is_empty());
            assert!(!t.update_latest.is_empty());
            assert!(!t.update_available_prefix.is_empty());
            assert!(!t.update_check_error.is_empty());
            assert!(!t.btn_check_update.is_empty());
            assert!(!t.btn_view_update.is_empty());
            assert!(!t.update_modal_title.is_empty());
            assert!(!t.update_ready_sub.is_empty());
            assert!(!t.btn_update_restart.is_empty());
            assert!(!t.btn_view_github.is_empty());
            assert!(!t.btn_later.is_empty());
            assert!(!t.update_downloading.is_empty());
            assert!(!t.update_verifying.is_empty());
            assert!(!t.update_applying.is_empty());
            assert!(!t.update_failed_title.is_empty());
            assert!(!t.update_no_notes.is_empty());
        }
    }
}
