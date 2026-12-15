use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
use winreg::RegKey;

use crate::error::{MurupError, Result};
use crate::i18n::Language;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "Murup";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BackdropMode {
    #[default]
    Acrylic,
    #[serde(alias = "mica")]
    MicaAlt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BroadcastMedium {
    #[default]
    WiFi,
    Bluetooth,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub timeout_secs: u64,
    pub backdrop: BackdropMode,
    pub theme: ThemeMode,
    pub language: Language,
    pub auto_start: bool,
    pub preferred_adapter: Option<String>,
    pub broadcast_medium: BroadcastMedium,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            timeout_secs: 180,
            backdrop: BackdropMode::Acrylic,
            theme: ThemeMode::Dark,
            language: Language::En,
            auto_start: true,
            preferred_adapter: None,
            broadcast_medium: BroadcastMedium::WiFi,
        }
    }
}

impl AppConfig {
    /// Returns the configuration file path under `%APPDATA%\Murup\config.toml`.
    pub fn config_path() -> Result<PathBuf> {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| MurupError::Config("APPDATA environment variable not set".into()))?;
        Ok(base.join("Murup").join("config.toml"))
    }

    /// Loads config from disk, or returns defaults if not yet created.
    pub fn load() -> Result<Self> {
        let path = Self::config_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(&path)?;
        toml::from_str(&raw).map_err(|e| MurupError::Config(format!("invalid TOML: {e}")))
    }

    /// Persists the configuration to `%APPDATA%\Murup\config.toml`.
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = toml::to_string_pretty(self)
            .map_err(|e| MurupError::Config(format!("failed to serialize config: {e}")))?;
        fs::write(&path, serialized)?;
        Ok(())
    }
}

/// Formats the `HKCU\...\Run` command line so Windows sign-in autostart stays in the tray.
fn format_autostart_command(exe: &std::path::Path) -> String {
    format!("\"{}\" --tray", exe.display())
}

/// Enables or disables standard-user startup via `HKCU\...\Run` (zero UAC).
pub fn set_windows_autostart(enabled: bool) -> Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run_key, _) = hkcu
        .create_subkey(RUN_SUBKEY)
        .map_err(|e| MurupError::Config(format!("failed opening Run key: {e}")))?;
    if enabled {
        let exe = std::env::current_exe()?;
        let cmd = format_autostart_command(&exe);
        run_key
            .set_value(RUN_VALUE_NAME, &cmd)
            .map_err(|e| MurupError::Config(format!("failed writing Run value: {e}")))?;
    } else {
        let key_w = hkcu.open_subkey_with_flags(RUN_SUBKEY, KEY_SET_VALUE);
        if let Ok(k) = key_w {
            let _ = k.delete_value(RUN_VALUE_NAME);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_roundtrip() {
        let cfg = AppConfig::default();
        let encoded = toml::to_string_pretty(&cfg).ok();
        assert!(encoded.is_some());
        if let Some(text) = encoded {
            let decoded: std::result::Result<AppConfig, _> = toml::from_str(&text);
            assert!(decoded.is_ok());
            if let Ok(d) = decoded {
                assert_eq!(d.timeout_secs, 180);
                assert_eq!(d.backdrop, BackdropMode::Acrylic);
                assert_eq!(d.theme, ThemeMode::Dark);
                assert_eq!(d.language, Language::En);
            }
        }
    }

    #[test]
    fn autostart_command_includes_tray_flag() {
        let cmd = format_autostart_command(std::path::Path::new(r"C:\Program Files\Murup\murup.exe"));
        assert_eq!(cmd, "\"C:\\Program Files\\Murup\\murup.exe\" --tray");
        assert!(cmd.contains("--tray"));
    }
}

