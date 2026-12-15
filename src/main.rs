#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod dwm;
mod error;
mod i18n;
mod single_instance;
mod tethering;
mod tray;
mod ui;

slint::include_modules!();

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use slint::{Timer, TimerMode};

use app::{
    handle_tray_action, handle_ui_action, open_flyout, sync_ui_snapshot, update_tray_tooltip,
    update_ui_countdown, AppState, ToggleGate,
};
use config::AppConfig;
use error::Result;
use single_instance::InstanceRole;
use tethering::{TetheringService, TetheringSnapshot};
use tray::{CountdownTimer, TrayManager};
use ui::{UiAction, UiController};

fn main() -> Result<()> {
    let guard = match single_instance::acquire_or_wake()? {
        InstanceRole::Primary(g) => g,
        InstanceRole::SecondarySignaled => return Ok(()),
    };

    let cfg = AppConfig::load().unwrap_or_default();
    if cfg.auto_start {
        let _ = config::set_windows_autostart(true);
    }

    let strings = cfg.language.strings();
    let countdown = CountdownTimer::new(cfg.timeout_secs);
    let tray = TrayManager::new(
        strings.tray_open,
        strings.tray_toggle,
        strings.tray_exit,
        &format!("Murup • {}", countdown.format_mm_ss()),
    )?;

    let mut ui = UiController::new()?;
    ui.apply_strings(cfg.language);

    let (snap_tx, snap_rx) = mpsc::channel::<TetheringSnapshot>();
    let (action_tx, action_rx) = mpsc::channel::<UiAction>();
    let (wake_tx, wake_rx) = mpsc::channel::<()>();

    guard.spawn_wake_listener(move || {
        let _ = wake_tx.send(());
    })?;

    let tethering = TetheringService::start(
        cfg.preferred_adapter.clone(),
        cfg.broadcast_medium,
        true,
        Arc::new(move |snap| {
            let _ = snap_tx.send(snap);
        }),
    )?;

    let state = Rc::new(RefCell::new(AppState {
        cfg,
        latest_snap: TetheringSnapshot::default(),
        toggle_gate: ToggleGate::default(),
        countdown,
        tray,
        ui,
        tethering,
    }));

    let state_ui = Rc::clone(&state);
    let action_tx_ui = action_tx.clone();
    state.borrow_mut().ui.wire_callbacks(move |action| {
        if let Ok(mut st) = state_ui.try_borrow_mut() {
            handle_ui_action(&mut st, action);
        } else {
            let _ = action_tx_ui.send(action);
        }
    });

    if std::env::args().any(|a| a == "--ui") {
        let state_open = Rc::clone(&state);
        Timer::single_shot(Duration::from_millis(0), move || {
            open_flyout(&mut state_open.borrow_mut());
        });
    }

    let poll_timer = Timer::default();
    let state_poll = Rc::clone(&state);
    poll_timer.start(TimerMode::Repeated, Duration::from_millis(150), move || {
        let mut st = state_poll.borrow_mut();
        if st.ui.is_visible() {
            let backdrop = st.cfg.backdrop;
            let dark = st.cfg.theme == config::ThemeMode::Dark;
            if let Err(err) = st.ui.ensure_window_configured(backdrop, dark) {
                eprintln!("[murup] ensure_window_configured failed: {err}");
            }
        }
        while let Ok(snap) = snap_rx.try_recv() {
            st.toggle_gate.ack(snap.ack_toggle_seq);
            st.latest_snap = snap;
            sync_ui_snapshot(&mut st);
            update_tray_tooltip(&st);
        }
        while let Ok(action) = action_rx.try_recv() {
            handle_ui_action(&mut st, action);
        }
        while wake_rx.try_recv().is_ok() {
            open_flyout(&mut st);
        }
        let tray_events = st.tray.poll_events();
        for ev in tray_events {
            handle_tray_action(&mut st, ev);
        }
    });

    let tick_timer = Timer::default();
    let state_tick = Rc::clone(&state);
    tick_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let mut st = state_tick.borrow_mut();
        if st.countdown.tick() {
            st.tethering.shutdown();
            let _ = slint::quit_event_loop();
        } else {
            update_tray_tooltip(&st);
            update_ui_countdown(&mut st);
        }
    });

    slint::run_event_loop_until_quit()
        .map_err(|e| error::MurupError::Ui(format!("event loop error: {e}")))?;

    drop(guard);
    Ok(())
}
