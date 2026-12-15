use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

use windows::Networking::NetworkOperators::NetworkOperatorTetheringManager;

use crate::config::BroadcastMedium;
use crate::error::Result;

use super::*;

pub(super) fn run_worker(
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
        let wait = Duration::from_secs(if snapshot.active { 3 } else { 10 });
        match rx.recv_timeout(wait) {
            Ok(first_cmd) => {
                let Some(commands) = coalesce_commands(first_cmd, &rx) else {
                    return;
                };
                snapshot.last_error = None;
                for cmd in commands {
                    if !handle_command(cmd, &mut snapshot) {
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        refresh_snapshot(&mut snapshot);
        emit_if_changed(&mut last_emitted, &snapshot, &on_snapshot);
    }
}

/// Drains queued commands, exits on `Shutdown`, collapses `SetHotspot`, and deduplicates `Refresh`.
fn coalesce_commands(
    first: TetheringCommand,
    rx: &mpsc::Receiver<TetheringCommand>,
) -> Option<Vec<TetheringCommand>> {
    let mut raw = Vec::new();
    let mut last_hotspot: Option<(usize, bool, u64)> = None;
    for cmd in std::iter::once(first).chain(std::iter::from_fn(|| rx.try_recv().ok())) {
        if matches!(cmd, TetheringCommand::Shutdown) {
            return None;
        }
        if let TetheringCommand::SetHotspot { active, seq } = cmd {
            let max_seq = last_hotspot.map_or(seq, |(_, _, prev)| prev.max(seq));
            last_hotspot = Some((raw.len(), active, max_seq));
        }
        raw.push(cmd);
    }

    let mut seen_refresh = false;
    let out = raw
        .into_iter()
        .enumerate()
        .filter_map(|(idx, cmd)| match cmd {
            TetheringCommand::SetHotspot { .. } => last_hotspot
                .filter(|(i, _, _)| *i == idx)
                .map(|(_, active, seq)| TetheringCommand::SetHotspot { active, seq }),
            TetheringCommand::Refresh => (!seen_refresh).then(|| {
                seen_refresh = true;
                TetheringCommand::Refresh
            }),
            other => Some(other),
        })
        .collect();
    Some(out)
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
    match cmd {
        TetheringCommand::Shutdown => return false,
        TetheringCommand::Refresh => {}
        TetheringCommand::SetHotspot { active, seq } => {
            let res = if active {
                start_for_selected(snapshot)
            } else {
                find_profile_by_name(snapshot.selected_adapter.as_deref())
                    .and_then(|p| stop_hotspot(&p))
            };
            match res {
                Ok(on) => snapshot.active = on,
                Err(err) => record_if_err::<()>(snapshot, Err(err)),
            }
            snapshot.ack_toggle_seq = snapshot.ack_toggle_seq.max(seq);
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

fn with_selected_manager<T, F: FnOnce(NetworkOperatorTetheringManager) -> Result<T>>(
    snapshot: &TetheringSnapshot,
    f: F,
) -> Result<T> {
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
        eprintln!("[murup] tethering error: {err}");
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
    if !snapshot.active {
        snapshot.roster = ClientRoster::default();
    } else if let Ok(roster) = read_client_roster(&mgr) {
        snapshot.roster = roster;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use TetheringCommand::*;

    fn assert_coalesced(
        first: TetheringCommand,
        rest: &[TetheringCommand],
        want: Option<&[TetheringCommand]>,
    ) {
        let (tx, rx) = mpsc::channel();
        for cmd in rest {
            assert!(tx.send(cmd.clone()).is_ok());
        }
        assert_eq!(coalesce_commands(first, &rx).as_deref(), want);
    }

    fn h(active: bool, seq: u64) -> TetheringCommand {
        SetHotspot { active, seq }
    }

    #[test]
    fn rapid_set_hotspot_collapses_to_last_active_and_max_seq() {
        let rest = [h(false, 9), h(true, 4), h(false, 7)];
        assert_coalesced(h(true, 1), &rest, Some(&[h(false, 9)]));
    }

    #[test]
    fn interleaved_select_adapter_precedes_final_set_hotspot() {
        let a = SelectAdapter(Some("Eth".to_string()));
        let rest = [a.clone(), h(false, 2), Refresh, h(true, 3), Refresh];
        assert_coalesced(h(true, 1), &rest, Some(&[a, Refresh, h(true, 3)]));
    }

    #[test]
    fn shutdown_anywhere_in_queue_returns_none() {
        assert_coalesced(Refresh, &[h(true, 2), Shutdown, Refresh], None);
        assert_coalesced(Shutdown, &[Refresh], None);
    }
}
