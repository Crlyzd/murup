use std::io::ErrorKind;
use std::thread;
use std::time::Duration;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::RegKey;

use crate::error::{MurupError, Result};

const ICSSVC_SETTINGS_SUBKEY: &str = r"SYSTEM\CurrentControlSet\Services\icssvc\Settings";
const PEERLESS_TIMEOUT_VALUE: &str = "PeerlessTimeoutEnabled";
const ERROR_ACCESS_DENIED_CODE: i32 = 5;

/// Reads whether Windows Mobile Hotspot peerless idle-timeout override is active.
///
/// `PeerlessTimeoutEnabled = 0` disables Windows auto-shutoff (`true` = override enabled).
/// `PeerlessTimeoutEnabled = 1` or missing keeps Windows default auto-shutoff (`false`).
pub fn is_power_save_override_enabled() -> Result<bool> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let subkey = match hklm.open_subkey_with_flags(ICSSVC_SETTINGS_SUBKEY, KEY_READ) {
        Ok(key) => key,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(false),
        Err(err) if is_access_denied(&err) => {
            return Err(MurupError::PermissionDenied(format!(
                "cannot read icssvc power-saving settings: {err}"
            )));
        }
        Err(err) => return Err(MurupError::Io(err)),
    };

    match subkey.get_value::<u32, _>(PEERLESS_TIMEOUT_VALUE) {
        Ok(val) => Ok(val == 0),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(false),
        Err(err) if is_access_denied(&err) => Err(MurupError::PermissionDenied(format!(
            "cannot read {PEERLESS_TIMEOUT_VALUE}: {err}"
        ))),
        Err(err) => Err(MurupError::Io(err)),
    }
}

/// Sets `PeerlessTimeoutEnabled` (`0` when `enabled` is true, `1` otherwise).
///
/// Attempts a direct `winreg` write first; if access is denied, prompts once via
/// `ShellExecuteW` (`"runas"`) to execute `reg.exe add` elevated while keeping the
/// main daemon running as a standard user.
pub fn set_power_save_override(enabled: bool) -> Result<()> {
    let dword = dword_for_override(enabled);
    match write_registry_direct(dword) {
        Ok(()) => Ok(()),
        Err(err) if is_access_denied(&err) => {
            invoke_elevated_reg_add(dword)?;
            wait_for_registry_sync(enabled);
            Ok(())
        }
        Err(err) => Err(MurupError::Io(err)),
    }
}

fn dword_for_override(enabled: bool) -> u32 {
    if enabled {
        0
    } else {
        1
    }
}

fn write_registry_direct(dword: u32) -> std::io::Result<()> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let (key, _) = hklm.create_subkey_with_flags(ICSSVC_SETTINGS_SUBKEY, KEY_WRITE)?;
    key.set_value(PEERLESS_TIMEOUT_VALUE, &dword)
}

fn invoke_elevated_reg_add(dword: u32) -> Result<()> {
    let args = format!(
        r#"add "HKLM\{ICSSVC_SETTINGS_SUBKEY}" /v {PEERLESS_TIMEOUT_VALUE} /t REG_DWORD /d {dword} /f"#
    );
    let wide_args: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();

    // SAFETY: `w!("runas")` and `w!("reg.exe")` are static null-terminated UTF-16 literals,
    // `wide_args` is null-terminated and lives for the entire `ShellExecuteW` call, and
    // `HWND::default()` / `PCWSTR::null()` are valid null parameters for `ShellExecuteW`.
    let handle = unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("runas"),
            w!("reg.exe"),
            PCWSTR(wide_args.as_ptr()),
            PCWSTR::null(),
            SW_HIDE,
        )
    };

    let code = handle.0 as isize;
    if code <= 32 {
        if code == ERROR_ACCESS_DENIED_CODE as isize {
            return Err(MurupError::PermissionDenied(
                "Administrator elevation was cancelled or denied".to_string(),
            ));
        }
        return Err(MurupError::Win32 {
            context: "ShellExecuteW",
            detail: format!("elevated reg.exe launch failed with code {code}"),
        });
    }

    Ok(())
}

fn wait_for_registry_sync(expected: bool) {
    for _ in 0..15 {
        if let Ok(actual) = is_power_save_override_enabled() {
            if actual == expected {
                return;
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn is_access_denied(err: &std::io::Error) -> bool {
    err.kind() == ErrorKind::PermissionDenied
        || err.raw_os_error() == Some(ERROR_ACCESS_DENIED_CODE)
}

#[cfg(test)]
mod tests {
    use super::dword_for_override;

    #[test]
    fn maps_override_flag_to_expected_dword() {
        assert_eq!(dword_for_override(true), 0);
        assert_eq!(dword_for_override(false), 1);
    }
}
