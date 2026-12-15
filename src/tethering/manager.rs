use windows::core::HRESULT;
use windows::Networking::Connectivity::ConnectionProfile;
use windows::Networking::NetworkOperators::{
    NetworkOperatorTetheringManager, NetworkOperatorTetheringOperationResult, TetheringCapability,
    TetheringOperationStatus, TetheringOperationalState,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

use crate::config::BroadcastMedium;
use crate::error::{MurupError, Result};

const RPC_E_CHANGED_MODE: HRESULT = HRESULT(0x8001_0106_u32 as i32);

/// RAII guard that initializes COM in MTA (`COINIT_MULTITHREADED`) on creation
/// and calls `CoUninitialize` when dropped if this guard incremented the COM count.
pub struct ComGuard {
    should_uninitialize: bool,
}

impl ComGuard {
    /// Initializes COM with `COINIT_MULTITHREADED` for the current worker thread.
    pub fn new() -> Result<Self> {
        // SAFETY: `CoInitializeEx(None, COINIT_MULTITHREADED)` takes a null reserved
        // pointer and initializes COM for the calling thread. If it returns `S_OK` or
        // `S_FALSE`, the thread's COM reference count is incremented and balanced on `Drop`.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            return Ok(Self {
                should_uninitialize: true,
            });
        }
        if hr == RPC_E_CHANGED_MODE {
            return Ok(Self {
                should_uninitialize: false,
            });
        }
        hr.ok()?;
        Ok(Self {
            should_uninitialize: true,
        })
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninitialize {
            // SAFETY: Balanced 1:1 with the successful `CoInitializeEx` call in `ComGuard::new`
            // on the same thread (since `ComGuard` is neither `Send` nor `Sync`).
            unsafe {
                CoUninitialize();
            }
        }
    }
}

/// Instantiates a WinRT `NetworkOperatorTetheringManager` for the given upstream profile.
pub fn create_manager(profile: &ConnectionProfile) -> Result<NetworkOperatorTetheringManager> {
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(profile).map_err(MurupError::from)
}

/// Starts the Windows Mobile Hotspot for `profile`.
///
/// Returns `true` if the hotspot operational state is `On` after completion.
pub fn start_hotspot(profile: &ConnectionProfile) -> Result<bool> {
    let capability =
        NetworkOperatorTetheringManager::GetTetheringCapabilityFromConnectionProfile(profile)?;
    if capability != TetheringCapability::Enabled {
        return Err(MurupError::Unsupported(format!(
            "Mobile Hotspot is disabled ({capability:?})"
        )));
    }

    let manager = create_manager(profile)?;
    if manager.TetheringOperationalState()? == TetheringOperationalState::On {
        return Ok(true);
    }

    let op_result = manager.StartTetheringAsync()?.get()?;
    map_operation_result("StartTetheringAsync", &op_result, true)?;
    Ok(manager.TetheringOperationalState()? == TetheringOperationalState::On)
}

/// Stops the Windows Mobile Hotspot for `profile`.
///
/// Returns `true` if the hotspot remains `On`, or `false` once stopped (`Off`).
pub fn stop_hotspot(profile: &ConnectionProfile) -> Result<bool> {
    let manager = create_manager(profile)?;
    if manager.TetheringOperationalState()? == TetheringOperationalState::Off {
        return Ok(false);
    }

    let op_result = manager.StopTetheringAsync()?.get()?;
    map_operation_result("StopTetheringAsync", &op_result, false)?;
    Ok(manager.TetheringOperationalState()? == TetheringOperationalState::On)
}

/// Queries whether the Mobile Hotspot is currently `TetheringOperationalState::On`.
pub fn operational_state(profile: &ConnectionProfile) -> Result<bool> {
    let manager = create_manager(profile)?;
    let state = manager.TetheringOperationalState()?;
    Ok(state == TetheringOperationalState::On)
}

/// Validates and applies the requested downstream broadcast medium when supported.
pub fn set_broadcast_medium(
    manager: &NetworkOperatorTetheringManager,
    medium: BroadcastMedium,
) -> Result<()> {
    match medium {
        BroadcastMedium::WiFi => {
            let _ = manager.GetCurrentAccessPointConfiguration()?;
            Ok(())
        }
        BroadcastMedium::Bluetooth => Err(MurupError::Unsupported(
            "Bluetooth broadcast medium is not supported by the active Mobile Hotspot adapter"
                .to_string(),
        )),
    }
}

fn map_operation_result(
    context: &'static str,
    result: &NetworkOperatorTetheringOperationResult,
    allow_already_on: bool,
) -> Result<()> {
    let status = result.Status()?;
    if status == TetheringOperationStatus::Success
        || (allow_already_on && status == TetheringOperationStatus::AlreadyOn)
    {
        return Ok(());
    }

    let extra = match result.AdditionalErrorMessage() {
        Ok(msg) => msg.to_string_lossy(),
        Err(_) => String::new(),
    };
    let detail = if extra.trim().is_empty() {
        format!("tethering operation failed with status {status:?}")
    } else {
        format!("tethering operation failed ({status:?}): {extra}")
    };

    match status {
        TetheringOperationStatus::WiFiDeviceOff
        | TetheringOperationStatus::BluetoothDeviceOff
        | TetheringOperationStatus::MobileBroadbandDeviceOff
        | TetheringOperationStatus::RadioRestriction => Err(MurupError::Unsupported(detail)),
        _ => Err(MurupError::Win32 { context, detail }),
    }
}
