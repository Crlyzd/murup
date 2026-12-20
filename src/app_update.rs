use std::path::PathBuf;

use crate::app::AppState;
use crate::i18n::Translations;
use crate::ui::{UiAction, UiUpdateState};
use crate::updater::{UpdateCommand, UpdateEvent, UpdateInfo, UpdatePhase};

/// Coordinates self-updater state, modal phases, and pending relaunch path.
#[derive(Debug, Default)]
pub struct UpdateCoordinatorState {
    pub status: i32,
    pub available_info: Option<UpdateInfo>,
    pub modal_open: bool,
    pub phase: i32,
    pub progress: f32,
    pub progress_text: String,
    pub pending_relaunch: Option<PathBuf>,
    cancel_requested: bool,
}

impl UpdateCoordinatorState {
    pub fn has_pending_relaunch(&self) -> bool { self.pending_relaunch.is_some() }
    pub fn take_relaunch(&mut self) -> Option<PathBuf> { self.pending_relaunch.take() }
    fn reset_progress(&mut self) { self.phase = 0; self.progress = 0.0; self.progress_text.clear(); }

    /// Applies a worker `UpdateEvent` and returns `true` when ready to restart.
    pub fn apply_event(&mut self, ev: UpdateEvent) -> bool {
        match ev {
            UpdateEvent::Checking { .. } if self.available_info.is_none() => self.status = 1,
            UpdateEvent::Checking { .. } => {}
            UpdateEvent::UpToDate { .. } => {
                self.status = 0;
                self.available_info = None;
                self.modal_open = false;
                self.reset_progress();
            }
            UpdateEvent::Available { info, silent } => {
                self.status = 2;
                self.available_info = Some(info);
                self.reset_progress();
                if !silent { self.modal_open = true; }
            }
            UpdateEvent::CheckFailed { silent, .. } => self.status = if silent { 0 } else { 3 },
            UpdateEvent::Progress(p) if !self.cancel_requested => {
                self.phase = match p.phase { UpdatePhase::Downloading => 1, UpdatePhase::Verifying => 2, UpdatePhase::Applying => 3 };
                self.progress = (p.percentage / 100.0).clamp(0.0, 1.0);
                self.progress_text = p.message;
            }
            UpdateEvent::Progress(_) => {}
            UpdateEvent::Failed(_) if self.cancel_requested => {
                self.cancel_requested = false;
                self.modal_open = false;
                self.reset_progress();
            }
            UpdateEvent::Failed(msg) => { self.phase = 4; self.progress_text = msg; self.modal_open = true; }
            UpdateEvent::ReadyToRestart { exe_path } => { self.pending_relaunch = Some(exe_path); return true; }
        }
        false
    }

    /// Projects the coordinator state into localized Slint UI properties.
    pub fn to_ui_state(&self, t: Translations) -> UiUpdateState {
        let info = self.available_info.as_ref();
        let status_text = match self.status {
            1 => t.update_checking.into(),
            2 => info.map_or_else(String::new, |i| format!("{} v{}", t.update_available_prefix, i.latest_version)),
            3 => t.update_check_error.into(),
            _ => String::new(),
        };
        let (latest_version, size_text, notes, can_install) = info.map_or_else(
            || (String::new(), String::new(), String::new(), false),
            |i| {
                let sz = if i.asset_size > 0 { format!("{:.1} MB", i.asset_size as f64 / 1_048_576.0) } else { String::new() };
                (format!("v{} ({})", i.latest_version, i.arch), sz, i.release_notes.clone(), i.matching_asset_found && i.download_url.is_some())
            },
        );
        UiUpdateState {
            status: self.status, status_text, available: self.status == 2 && info.is_some(),
            modal_open: self.modal_open, latest_version, size_text, notes, can_install,
            phase: self.phase, progress: self.progress, progress_text: self.progress_text.clone(),
        }
    }
}

/// Pushes the localized `UiUpdateState` to `UiController`.
pub fn refresh_update_ui(st: &mut AppState) {
    let ui_state = st.update_state.to_ui_state(st.cfg.language.strings());
    st.ui.apply_update_state(&ui_state);
}

/// Processes a background `UpdateEvent`, updating UI or triggering restart shutdown.
pub fn handle_update_event(st: &mut AppState, ev: UpdateEvent) {
    if st.update_state.apply_event(ev) {
        st.tethering.shutdown();
        st.tray.remove_icon();
        st.updater.shutdown();
        let _ = slint::quit_event_loop();
        return;
    }
    refresh_update_ui(st);
}

/// Handles updater-specific `UiAction`s dispatched from Slint.
pub fn handle_update_ui_action(st: &mut AppState, action: UiAction) {
    match action {
        UiAction::CheckUpdates if st.update_state.status != 1 && st.update_state.phase == 0 => {
            st.update_state.status = 1;
            let _ = st.updater.send(UpdateCommand::Check { silent: false });
        }
        UiAction::OpenUpdateModal if st.update_state.available_info.is_some() => {
            if st.update_state.phase == 4 { st.update_state.reset_progress(); }
            st.update_state.modal_open = true;
        }
        UiAction::CloseUpdateModal if st.update_state.phase == 0 || st.update_state.phase == 4 => {
            st.update_state.modal_open = false;
            if st.update_state.phase == 4 { st.update_state.reset_progress(); }
        }
        UiAction::StartUpdate => {
            let Some(info) = st.update_state.available_info.clone() else { return; };
            let (Some(download_url), Some(asset_name)) = (info.download_url, info.asset_name) else { return; };
            st.update_state.cancel_requested = false;
            st.update_state.phase = 1;
            st.update_state.progress = 0.0;
            st.update_state.progress_text = "0%".into();
            st.update_state.modal_open = true;
            let cmd = UpdateCommand::DownloadAndApply { download_url, sha256_url: info.sha256_url, asset_name };
            if let Err(err) = st.updater.send(cmd) {
                st.update_state.phase = 4;
                st.update_state.progress_text = err.to_string();
            }
        }
        UiAction::CancelUpdate => {
            st.update_state.cancel_requested = true;
            st.updater.cancel();
            st.update_state.modal_open = false;
            st.update_state.reset_progress();
        }
        _ => return,
    }
    refresh_update_ui(st);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;
    use crate::updater::UpdateProgress;

    fn sample_info() -> UpdateInfo {
        UpdateInfo {
            current_version: "0.1.1".into(), latest_version: "0.2.0".into(), release_name: "v0.2.0".into(),
            release_notes: "Notes".into(), release_url: "https://github.com/Crlyzd/murup/releases/tag/v0.2.0".into(),
            download_url: Some("https://example.com/murup.exe".into()), sha256_url: None,
            asset_name: Some("murup-v0.2.0-x64.exe".into()), asset_size: 2_097_152, arch: "x64".into(), matching_asset_found: true,
        }
    }

    #[test]
    fn check_and_modal_transitions() {
        let (mut st, t) = (UpdateCoordinatorState::default(), Language::En.strings());
        st.apply_event(UpdateEvent::CheckFailed { error: "net".into(), silent: true });
        assert_eq!(st.status, 0);
        st.apply_event(UpdateEvent::CheckFailed { error: "net".into(), silent: false });
        assert_eq!(st.to_ui_state(t).status_text, t.update_check_error);
        st.apply_event(UpdateEvent::Available { info: sample_info(), silent: true });
        let ui = st.to_ui_state(t);
        assert!(ui.available && ui.can_install && !ui.modal_open);
        assert_eq!((ui.latest_version.as_str(), ui.size_text.as_str()), ("v0.2.0 (x64)", "2.0 MB"));
        st.apply_event(UpdateEvent::Available { info: sample_info(), silent: false });
        assert!(st.modal_open);
    }

    #[test]
    fn progress_failure_and_relaunch() {
        let mut st = UpdateCoordinatorState::default();
        st.apply_event(UpdateEvent::Progress(UpdateProgress {
            phase: UpdatePhase::Verifying, downloaded_bytes: 0, total_bytes: 0, percentage: 50.0, message: "SHA-256".into(),
        }));
        assert!((st.progress - 0.5).abs() < f32::EPSILON && st.phase == 2);
        st.apply_event(UpdateEvent::Failed("hash mismatch".into()));
        assert_eq!((st.phase, st.modal_open, st.progress_text.as_str()), (4, true, "hash mismatch"));
        assert!(st.apply_event(UpdateEvent::ReadyToRestart { exe_path: PathBuf::from("murup.exe") }));
        assert_eq!(st.take_relaunch(), Some(PathBuf::from("murup.exe")));
    }
}
