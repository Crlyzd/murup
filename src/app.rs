use crate::app_update::{self, UpdateCoordinatorState};
use crate::config::{self, AppConfig, BroadcastMedium, ThemeMode};
use crate::tethering::{NetworkIdentity, TetheringCommand, TetheringService, TetheringSnapshot, WifiBand};
use crate::tray::{CountdownTimer, TrayAction, TrayManager};
use crate::ui::{UiAction, UiClientRow, UiController, UiSnapshot};
use crate::updater::UpdateService;

/// Coordinates in-flight hotspot toggle requests with monotonic sequence acks.
#[derive(Debug, Default)]
pub struct ToggleGate {
    next_seq: u64,
    pending_seq: Option<u64>,
}

impl ToggleGate {
    pub fn is_busy(&self) -> bool { self.pending_seq.is_some() }
    pub fn begin(&mut self) -> Option<u64> {
        if self.pending_seq.is_some() { return None; }
        self.next_seq += 1;
        self.pending_seq = Some(self.next_seq);
        self.pending_seq
    }
    pub fn ack(&mut self, ack_seq: u64) -> bool {
        if self.pending_seq.is_some_and(|p| ack_seq >= p) {
            self.pending_seq = None;
            true
        } else {
            false
        }
    }
}

pub struct AppState {
    pub cfg: AppConfig,
    pub latest_snap: TetheringSnapshot,
    pub toggle_gate: ToggleGate,
    pub countdown: CountdownTimer,
    pub tray: TrayManager,
    pub ui: UiController,
    pub tethering: TetheringService,
    pub updater: UpdateService,
    pub update_state: UpdateCoordinatorState,
}

fn request_hotspot_toggle(st: &mut AppState, on: bool) {
    let Some(seq) = st.toggle_gate.begin() else {
        return;
    };
    if let Err(err) = st.tethering.send(TetheringCommand::SetHotspot { active: on, seq }) {
        eprintln!("[murup] toggle dispatch failed: {err}");
        st.toggle_gate.ack(seq);
        return;
    }
    sync_ui_snapshot(st);
}

fn apply_appearance(st: &mut AppState) {
    if let Err(err) = st.ui.refresh_appearance(st.cfg.backdrop, st.cfg.theme == ThemeMode::Dark) {
        eprintln!("[murup] refresh_appearance failed: {err}");
    }
    sync_ui_snapshot(st);
    let _ = st.cfg.save();
}

pub fn open_flyout(st: &mut AppState) {
    let dark = st.cfg.theme == ThemeMode::Dark;
    let backdrop = st.cfg.backdrop;
    let ui_snap = build_ui_snapshot(st);
    if let Err(err) = st.ui.show_flyout(backdrop, dark, Some(&ui_snap)) {
        eprintln!("[murup] show_flyout failed: {err}");
    }
    st.countdown.pause();
    let _ = st.tethering.send(TetheringCommand::Refresh);
    update_tray_tooltip(st);
}

pub fn hide_flyout(st: &mut AppState) {
    if let Err(err) = st.ui.hide_flyout() {
        eprintln!("[murup] hide_flyout failed: {err}");
    }
    st.countdown.resume();
    sync_ui_snapshot(st);
    update_tray_tooltip(st);
}

pub fn handle_tray_action(st: &mut AppState, action: TrayAction) {
    match action {
        TrayAction::OpenFlyout => open_flyout(st),
        TrayAction::ToggleFlyout => {
            if st.ui.is_visible() {
                hide_flyout(st);
            } else {
                open_flyout(st);
            }
        }
        TrayAction::ToggleHotspot => request_hotspot_toggle(st, !st.latest_snap.active),
        TrayAction::Exit => {
            st.tethering.shutdown();
            st.tray.remove_icon();
            st.updater.shutdown();
            let _ = slint::quit_event_loop();
        }
    }
}

pub fn handle_ui_action(st: &mut AppState, action: UiAction) {
    match action {
        UiAction::ToggleHotspot(on) => request_hotspot_toggle(st, on),
        UiAction::SaveIdentity { ssid, password, band_index } => {
            let band = if band_index == 1 { WifiBand::Band5Ghz } else { WifiBand::Band24Ghz };
            let _ = st.tethering.send(TetheringCommand::UpdateIdentity(NetworkIdentity {
                ssid,
                passphrase: password,
                band,
            }));
        }
        UiAction::SelectAdapter(idx) => {
            let name = st.latest_snap.adapters.get(idx).map(|a| a.name.clone());
            st.cfg.preferred_adapter = name.clone();
            let _ = st.cfg.save();
            let _ = st.tethering.send(TetheringCommand::SelectAdapter(name));
        }
        UiAction::SelectMedium(idx) => {
            let medium = if idx == 1 { BroadcastMedium::Bluetooth } else { BroadcastMedium::WiFi };
            st.cfg.broadcast_medium = medium;
            let _ = st.cfg.save();
            let _ = st.tethering.send(TetheringCommand::SetMedium(medium));
        }
        UiAction::TogglePowersaveOverride(v) => {
            let _ = st.tethering.send(TetheringCommand::SetPowerSaveOverride(v));
        }
        UiAction::ToggleAutoStart(v) => {
            st.cfg.auto_start = v;
            let _ = st.cfg.save();
            let _ = config::set_windows_autostart(v);
        }
        UiAction::SelectTimeout(idx) => {
            let secs = match idx { 0 => 60, 2 => 300, _ => 180 };
            st.cfg.timeout_secs = secs;
            let _ = st.cfg.save();
            st.countdown.set_duration(secs);
            sync_ui_snapshot(st);
            update_tray_tooltip(st);
        }
        UiAction::SelectBackdrop(b) if st.cfg.backdrop != b => { st.cfg.backdrop = b; apply_appearance(st); }
        UiAction::SelectTheme(t) if st.cfg.theme != t => { st.cfg.theme = t; apply_appearance(st); }
        UiAction::SelectBackdrop(_) | UiAction::SelectTheme(_) => {}
        UiAction::SelectLanguage(lang) => {
            st.cfg.language = lang;
            let _ = st.cfg.save();
            st.ui.apply_strings(lang);
            let s = lang.strings();
            st.tray.set_labels(s.tray_open, s.tray_toggle, s.tray_exit);
            app_update::refresh_update_ui(st);
            sync_ui_snapshot(st);
            update_tray_tooltip(st);
        }
        UiAction::MinimizeWindow | UiAction::HideToTray => hide_flyout(st),
        UiAction::CheckUpdates
        | UiAction::OpenUpdateModal
        | UiAction::CloseUpdateModal
        | UiAction::StartUpdate
        | UiAction::CancelUpdate => app_update::handle_update_ui_action(st, action),
    }
}

pub fn update_tray_tooltip(st: &AppState) {
    let s = st.cfg.language.strings();
    let status = if st.latest_snap.active { s.status_active_prefix } else { s.status_stopped };
    let tip = format!("Murup • {status} • {}", st.countdown.format_mm_ss());
    let _ = st.tray.set_tooltip(&tip);
}

pub fn update_ui_countdown(st: &mut AppState) {
    if !st.ui.is_visible() {
        return;
    }
    st.ui.update_countdown(&st.countdown.format_mm_ss());
}

pub fn sync_ui_snapshot(st: &mut AppState) {
    if !st.ui.is_visible() {
        return;
    }
    let ui_snap = build_ui_snapshot(st);
    if let Err(err) = st.ui.apply_snapshot(&ui_snap) {
        eprintln!("[murup] apply_snapshot failed: {err}");
    }
}

fn build_ui_snapshot(st: &AppState) -> UiSnapshot {
    let snap = &st.latest_snap;
    let selected_adapter_index = snap.selected_adapter.as_ref()
        .and_then(|sel| snap.adapters.iter().position(|a| &a.name == sel))
        .unwrap_or(0) as i32;
    UiSnapshot {
        hotspot_active: snap.active,
        hotspot_busy: st.toggle_gate.is_busy(),
        status_countdown: st.countdown.format_mm_ss(),
        ssid: snap.identity.ssid.clone(),
        password: snap.identity.passphrase.clone(),
        band_index: if snap.identity.band == WifiBand::Band5Ghz { 1 } else { 0 },
        max_clients: snap.roster.max_count as i32,
        clients: snap.roster.clients.iter().map(|c| UiClientRow {
            hostname: c.hostname.clone(),
            ip: c.ip_address.clone(),
            mac: c.mac_address.clone(),
        }).collect(),
        adapters: snap.adapters.iter().map(|a| format!("{} ({})", a.name, a.kind)).collect(),
        selected_adapter_index,
        medium_index: if st.cfg.broadcast_medium == BroadcastMedium::Bluetooth { 1 } else { 0 },
        powersave_override: snap.power_save_override,
        auto_start: st.cfg.auto_start,
        timeout_index: match st.cfg.timeout_secs { 60 => 0, 300 => 2, _ => 1 },
        backdrop: st.cfg.backdrop,
        theme: st.cfg.theme,
        language: st.cfg.language,
    }
}

#[cfg(test)]
mod tests {
    use super::ToggleGate;

    #[test]
    fn toggle_gate_blocks_duplicates_and_ignores_stale_acks() {
        let mut gate = ToggleGate::default();
        assert!(!gate.is_busy() && !gate.ack(1));
        assert_eq!(gate.begin(), Some(1));
        assert!(gate.is_busy() && gate.begin().is_none() && !gate.ack(0));
        assert!(gate.ack(1) && !gate.is_busy());
        assert_eq!(gate.begin(), Some(2));
        assert!(!gate.ack(1) && gate.ack(3) && !gate.is_busy());
    }
}
