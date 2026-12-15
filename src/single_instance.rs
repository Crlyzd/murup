use std::ffi::c_void;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, FALSE, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{
    OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE,
};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

use crate::error::{MurupError, Result};

const MUTEX_NAME: PCWSTR = w!("Local\\Murup_SingleInstance_Mutex");
const WAKE_EVENT_NAME: PCWSTR = w!("Local\\Murup_WakeUI_Event");

mod ffi {
    use super::{c_void, BOOL, HANDLE, PCWSTR};

    #[link(name = "kernel32")]
    extern "system" {
        pub(super) fn CreateMutexW(
            lp_mutex_attributes: *const c_void,
            b_initial_owner: BOOL,
            lp_name: PCWSTR,
        ) -> HANDLE;

        pub(super) fn CreateEventW(
            lp_event_attributes: *const c_void,
            b_manual_reset: BOOL,
            b_initial_state: BOOL,
            lp_name: PCWSTR,
        ) -> HANDLE;
    }
}

/// Role determined at startup when checking the single-instance mutex.
pub enum InstanceRole {
    Primary(SingleInstanceGuard),
    SecondarySignaled,
}

/// Owns the named single-instance mutex and wake event for the primary Murup process.
pub struct SingleInstanceGuard {
    mutex_raw: usize,
    wake_event_raw: usize,
    shutdown: Arc<AtomicBool>,
    listener: Mutex<Option<JoinHandle<()>>>,
}

impl SingleInstanceGuard {
    /// Spawns a background listener thread that invokes `on_wake` whenever a secondary
    /// Murup launch signals `Local\Murup_WakeUI_Event`.
    pub fn spawn_wake_listener(&self, on_wake: impl Fn() + Send + 'static) -> Result<()> {
        let event_raw = self.wake_event_raw;
        let shutdown = Arc::clone(&self.shutdown);

        let handle = std::thread::Builder::new()
            .name("murup-wake-listener".into())
            .spawn(move || {
                let event = HANDLE(event_raw as *mut c_void);
                while !shutdown.load(Ordering::Acquire) {
                    // SAFETY: `event` remains open until `SingleInstanceGuard::drop` sets
                    // `shutdown`, signals the event, and joins this thread before closing it.
                    let wait = unsafe { WaitForSingleObject(event, INFINITE) };
                    if shutdown.load(Ordering::Acquire) {
                        break;
                    }
                    if wait == WAIT_OBJECT_0 {
                        on_wake();
                    } else {
                        break;
                    }
                }
            })?;

        if let Ok(mut slot) = self.listener.lock() {
            *slot = Some(handle);
        }
        Ok(())
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        let wake_event = HANDLE(self.wake_event_raw as *mut c_void);
        if !wake_event.is_invalid() {
            // SAFETY: `wake_event` is valid and owned by `self`; signaling unblocks WaitForSingleObject.
            let _ = unsafe { SetEvent(wake_event) };
        }
        if let Ok(mut slot) = self.listener.lock() {
            if let Some(handle) = slot.take() {
                let _ = handle.join();
            }
        }
        if !wake_event.is_invalid() {
            // SAFETY: Listener thread has been joined; `wake_event` is no longer accessed anywhere.
            let _ = unsafe { CloseHandle(wake_event) };
        }
        let mutex = HANDLE(self.mutex_raw as *mut c_void);
        if !mutex.is_invalid() {
            // SAFETY: `mutex` is a valid kernel handle owned exclusively by `self`.
            let _ = unsafe { CloseHandle(mutex) };
        }
    }
}

/// Acquires the primary single-instance lock, or signals the existing instance to wake its UI.
pub fn acquire_or_wake() -> Result<InstanceRole> {
    // SAFETY: Standard Win32 CreateMutexW with null security descriptor and static UTF-16 name.
    let mutex = unsafe { ffi::CreateMutexW(null(), FALSE, MUTEX_NAME) };
    if mutex.is_invalid() {
        return Err(MurupError::Win32 {
            context: "CreateMutexW",
            detail: "failed creating single-instance mutex".into(),
        });
    }

    // SAFETY: Called immediately after CreateMutexW on the same thread to detect ERROR_ALREADY_EXISTS.
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_exists {
        // SAFETY: `mutex` is a valid duplicate handle; we do not take primary ownership.
        let _ = unsafe { CloseHandle(mutex) };
        signal_existing_instance();
        return Ok(InstanceRole::SecondarySignaled);
    }

    // SAFETY: Standard Win32 CreateEventW (auto-reset, initially non-signaled) with static name.
    let wake_event = unsafe { ffi::CreateEventW(null(), FALSE, FALSE, WAKE_EVENT_NAME) };
    if wake_event.is_invalid() {
        // SAFETY: Clean up `mutex` before propagating the event creation failure.
        let _ = unsafe { CloseHandle(mutex) };
        return Err(MurupError::Win32 {
            context: "CreateEventW",
            detail: "failed creating wake UI event".into(),
        });
    }

    Ok(InstanceRole::Primary(SingleInstanceGuard {
        mutex_raw: mutex.0 as usize,
        wake_event_raw: wake_event.0 as usize,
        shutdown: Arc::new(AtomicBool::new(false)),
        listener: Mutex::new(None),
    }))
}

fn signal_existing_instance() {
    // SAFETY: `AllowSetForegroundWindow(ASFW_ANY)` grants foreground permission to the existing
    // primary instance before waking it; `OpenEventW` uses `EVENT_MODIFY_STATE` with a static
    // UTF-16 name and the handle is closed immediately after `SetEvent`.
    unsafe {
        if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, WAKE_EVENT_NAME) {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = SetEvent(event);
            let _ = CloseHandle(event);
        }
    }
}
