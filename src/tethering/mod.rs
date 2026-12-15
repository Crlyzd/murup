pub mod adapters;
pub mod clients;
pub mod identity;
pub mod manager;
pub mod power_save;

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::Networking::NetworkOperators::NetworkOperatorTetheringManager;

use crate::config::BroadcastMedium;
use crate::error::{MurupError, Result};

pub use adapters::{find_profile_by_name, list_source_adapters, SourceAdapter};
pub use clients::{read_client_roster, ClientRoster};
pub use identity::{read_identity, update_identity, NetworkIdentity, WifiBand};
pub use manager::{
    create_manager, operational_state, set_broadcast_medium, start_hotspot, stop_hotspot, ComGuard,
};
pub use power_save::{is_power_save_override_enabled, set_power_save_override};

const ACTIVE_POLL_INTERVAL: Duration = Duration::from_secs(3);
const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(10);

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
}

/// Commands accepted by the background WinRT tethering worker thread.
#[derive(Debug, Clone)]
pub enum TetheringCommand {
    Start,
    Stop,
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
                run_worker(rx, initial_adapter, initial_medium, auto_start_hotspot, on_snapshot);
            })?;
        Ok(Self { tx, handle: Some(handle) })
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

fn run_worker(
    rx: mpsc::Receiver<TetheringCommand>,
    initial_adapter: Option<String>,
    initial_medium: BroadcastMedium,
    auto_start_hotspot: bool,
    on_snapshot: Arc<dyn Fn(TetheringSnapshot) + Send + Sync>,
) {
    let mut snapshot = TetheringSnapshot {
        selected_adapter: initial_adapter,
        medium: initial_medium,
        ..TetheringSnapshot::default()
    };
    let mut last_emitted: Option<TetheringSnapshot> = None;

    let _com = match ComGuard::new() {
        Ok(guard) => guard,
        Err(err) => {
            snapshot.last_error = Some(err.to_string());
            emit_if_changed(&mut last_emitted, &snapshot, &on_snapshot);
            return;
        }
    };

    refresh_snapshot(&mut snapshot);
    if auto_start_hotspot && !snapshot.active {
        let res = start_for_selected(&snapshot);
        record_if_err(&mut snapshot, res);
        refresh_snapshot(&mut snapshot);
    }
    emit_if_changed(&mut last_emitted, &snapshot, &on_snapshot);

    loop {
        let wait = if snapshot.active { ACTIVE_POLL_INTERVAL } else { IDLE_POLL_INTERVAL };
        let keep_running = match rx.recv_timeout(wait) {
            Ok(cmd) => handle_command(cmd, &mut snapshot),
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => false,
        };
        if !keep_running {
            break;
        }
        refresh_snapshot(&mut snapshot);
        emit_if_changed(&mut last_emitted, &snapshot, &on_snapshot);
    }
}

fn emit_if_changed(
    last_emitted: &mut Option<TetheringSnapshot>,
    snapshot: &TetheringSnapshot,
    on_snapshot: &Arc<dyn Fn(TetheringSnapshot) + Send + Sync>,
) {
    if last_emitted.as_ref() != Some(snapshot) {
        on_snapshot(snapshot.clone());
        *last_emitted = Some(snapshot.clone());
    }
}

fn handle_command(cmd: TetheringCommand, snapshot: &mut TetheringSnapshot) -> bool {
    snapshot.last_error = None;
    match cmd {
        TetheringCommand::Shutdown => return false,
        TetheringCommand::Refresh => {}
        TetheringCommand::Start => record_if_err(snapshot, start_for_selected(snapshot)),
        TetheringCommand::Stop => {
            let res = find_profile_by_name(snapshot.selected_adapter.as_deref())
                .and_then(|profile| stop_hotspot(&profile));
            if let Ok(active) = res {
                snapshot.active = active;
            } else {
                record_if_err(snapshot, res);
            }
        }
        TetheringCommand::SelectAdapter(adapter) => snapshot.selected_adapter = adapter,
        TetheringCommand::SetMedium(medium) => {
            let res = with_selected_manager(snapshot, |mgr| set_broadcast_medium(&mgr, medium));
            if res.is_ok() {
                snapshot.medium = medium;
            }
            record_if_err(snapshot, res);
        }
        TetheringCommand::UpdateIdentity(id) => {
            let res = with_selected_manager(snapshot, |mgr| update_identity(&mgr, &id));
            record_if_err(snapshot, res);
        }
        TetheringCommand::SetPowerSaveOverride(enabled) => {
            record_if_err(snapshot, set_power_save_override(enabled));
        }
    }
    true
}

fn with_selected_manager<T, F>(snapshot: &TetheringSnapshot, f: F) -> Result<T>
where
    F: FnOnce(NetworkOperatorTetheringManager) -> Result<T>,
{
    let profile = find_profile_by_name(snapshot.selected_adapter.as_deref())?;
    f(create_manager(&profile)?)
}

fn start_for_selected(snapshot: &TetheringSnapshot) -> Result<bool> {
    let profile = find_profile_by_name(snapshot.selected_adapter.as_deref())?;
    let mgr = create_manager(&profile)?;
    if snapshot.medium != BroadcastMedium::WiFi {
        set_broadcast_medium(&mgr, snapshot.medium)?;
    }
    start_hotspot(&profile)
}

fn record_if_err<T>(snapshot: &mut TetheringSnapshot, res: Result<T>) {
    if let Err(err) = res {
        snapshot.last_error = Some(err.to_string());
    }
}

fn refresh_snapshot(snapshot: &mut TetheringSnapshot) {
    if let Ok(adapters) = list_source_adapters() {
        snapshot.adapters = adapters;
    }
    if let Ok(override_enabled) = is_power_save_override_enabled() {
        snapshot.power_save_override = override_enabled;
    }

    let resolved = find_profile_by_name(snapshot.selected_adapter.as_deref())
        .and_then(|profile| create_manager(&profile).map(|mgr| (profile, mgr)));
    let (profile, mgr) = match resolved {
        Ok(pair) => pair,
        Err(err) => {
            snapshot.active = false;
            snapshot.roster = ClientRoster::default();
            if snapshot.last_error.is_none() {
                snapshot.last_error = Some(err.to_string());
            }
            return;
        }
    };

    if let Ok(active) = operational_state(&profile) {
        snapshot.active = active;
    }
    if let Ok(id) = read_identity(&mgr) {
        snapshot.identity = id;
    }
    if snapshot.active {
        if let Ok(roster) = read_client_roster(&mgr) {
            snapshot.roster = roster;
        }
    } else {
        snapshot.roster = ClientRoster::default();
    }
}
