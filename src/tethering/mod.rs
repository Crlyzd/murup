pub mod adapters;
pub mod clients;
pub mod identity;
pub mod manager;
pub mod power_save;
mod worker;

use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crate::config::BroadcastMedium;
use crate::error::{MurupError, Result};

pub use adapters::{find_profile_by_name, list_source_adapters, SourceAdapter};
pub use clients::{read_client_roster, ClientRoster};
pub use identity::{read_identity, update_identity, NetworkIdentity, WifiBand};
pub use manager::{
    create_manager, operational_state, set_broadcast_medium, start_hotspot, stop_hotspot, ComGuard,
};
pub use power_save::{is_power_save_override_enabled, set_power_save_override};

/// Immutable UI-facing state emitted by the background tethering worker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TetheringSnapshot {
    pub active: bool,
    pub adapters: Vec<SourceAdapter>,
    pub selected_adapter: Option<String>,
    pub medium: BroadcastMedium,
    pub power_save_override: bool,
    pub identity: NetworkIdentity,
    pub roster: ClientRoster,
    pub last_error: Option<String>,
    pub ack_toggle_seq: u64,
}

/// Commands accepted by the background WinRT tethering worker thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TetheringCommand {
    SetHotspot { active: bool, seq: u64 },
    Refresh,
    SelectAdapter(Option<String>),
    SetMedium(BroadcastMedium),
    UpdateIdentity(NetworkIdentity),
    SetPowerSaveOverride(bool),
    Shutdown,
}

/// Owns the MTA COM worker thread managing Windows Mobile Hotspot state.
pub struct TetheringService {
    tx: Sender<TetheringCommand>,
    handle: Option<JoinHandle<()>>,
}

impl TetheringService {
    /// Spawns the background MTA tethering worker and emits an initial snapshot.
    pub fn start(
        initial_adapter: Option<String>,
        initial_medium: BroadcastMedium,
        auto_start_hotspot: bool,
        on_snapshot: Arc<dyn Fn(TetheringSnapshot) + Send + Sync>,
    ) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("murup-tethering".to_string())
            .spawn(move || {
                worker::run_worker(
                    rx,
                    initial_adapter,
                    initial_medium,
                    auto_start_hotspot,
                    on_snapshot,
                );
            })?;
        Ok(Self {
            tx,
            handle: Some(handle),
        })
    }

    /// Dispatches a command to the background tethering worker.
    pub fn send(&self, cmd: TetheringCommand) -> Result<()> {
        self.tx.send(cmd).map_err(|_| MurupError::Win32 {
            context: "TetheringService::send",
            detail: "tethering worker channel closed".to_string(),
        })
    }

    /// Requests worker shutdown and waits for the background thread to exit.
    pub fn shutdown(&mut self) {
        let _ = self.tx.send(TetheringCommand::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for TetheringService {
    fn drop(&mut self) {
        self.shutdown();
    }
}
