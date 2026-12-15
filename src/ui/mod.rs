mod callbacks;
pub mod links;
pub mod qr;
mod snapshot;
pub mod types;

pub use types::{to_ui_strings, UiAction, UiClientRow, UiSnapshot};

use std::rc::Rc;

use slint::{ComponentHandle, PhysicalPosition};

use crate::config::BackdropMode;
use crate::dwm::{
    apply_window_appearance, compute_bottom_right_coords, ensure_interactive_window,
    hwnd_from_slint_window, position_bottom_right, trim_working_set,
    update_window_appearance_delta,
};
use crate::error::{MurupError, Result};
use crate::i18n::Language;
use crate::MainWindow;

const DEFAULT_WIDTH_PX: i32 = 460;
const DEFAULT_HEIGHT_PX: i32 = 520;

/// Lazily owns the Slint `MainWindow` and bridges snapshots/actions without tethering coupling.
pub struct UiController {
    window: Option<MainWindow>,
    on_action: Option<Rc<dyn Fn(UiAction)>>,
    pending_lang: Language,
    positioned: bool,
    visible: bool,
    last_qr_creds: Option<(String, String)>,
    last_snapshot: Option<UiSnapshot>,
    last_dwm_appearance: Option<(BackdropMode, bool)>,
}

impl UiController {
    /// Creates an idle controller without instantiating `MainWindow` or OpenGL until opened.
    pub fn new() -> Result<Self> {
        Ok(Self {
            window: None,
            on_action: None,
            pending_lang: Language::En,
            positioned: false,
            visible: false,
            last_qr_creds: None,
            last_snapshot: None,
            last_dwm_appearance: None,
        })
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Stores the active language and updates localized UI labels if the window exists.
    pub fn apply_strings(&mut self, lang: Language) {
        self.pending_lang = lang;
        if let Some(window) = &self.window {
            window.set_strings(to_ui_strings(lang.strings()));
        }
    }

    fn apply_dwm_delta(
        &mut self,
        hwnd: windows::Win32::Foundation::HWND,
        backdrop: BackdropMode,
        dark: bool,
    ) -> Result<()> {
        let (bc, dc) = match self.last_dwm_appearance {
            Some((pb, pd)) => (pb != backdrop, pd != dark),
            None => (true, true),
        };
        if bc || dc {
            update_window_appearance_delta(hwnd, backdrop, dark, bc, dc)?;
            self.last_dwm_appearance = Some((backdrop, dark));
        }
        Ok(())
    }

    /// Applies the current DWM backdrop and Slint theme palette when the window exists.
    pub fn refresh_appearance(&mut self, backdrop: BackdropMode, dark: bool) -> Result<()> {
        let Some(window) = &self.window else {
            return Ok(());
        };
        snapshot::sync_theme_to_window(window, backdrop, dark);
        window.window().request_redraw();
        if self.last_dwm_appearance == Some((backdrop, dark)) {
            return Ok(());
        }
        let hwnd = hwnd_from_slint_window(window.window())?;
        self.apply_dwm_delta(hwnd, backdrop, dark)
    }

    /// Completes deferred DWM styling, positioning, and focus once the native `HWND` exists.
    pub fn ensure_window_configured(&mut self, backdrop: BackdropMode, dark: bool) -> Result<()> {
        if !self.visible || self.positioned {
            return Ok(());
        }
        let Some(window) = &self.window else {
            return Ok(());
        };
        let hwnd = match hwnd_from_slint_window(window.window()) {
            Ok(hwnd) => hwnd,
            // Native HWND is not materialized until winit processes the first event-loop tick.
            Err(MurupError::Ui(msg)) if msg.contains("unavailable") => return Ok(()),
            Err(e) => return Err(e),
        };
        apply_window_appearance(hwnd, backdrop, dark)?;
        self.last_dwm_appearance = Some((backdrop, dark));
        let size = window.window().size();
        let w = if size.width > 0 { size.width as i32 } else { DEFAULT_WIDTH_PX };
        let h = if size.height > 0 { size.height as i32 } else { DEFAULT_HEIGHT_PX };
        position_bottom_right(hwnd, w, h)?;
        self.positioned = true;
        ensure_interactive_window(hwnd)
    }

    fn ensure_window_created(&mut self) -> Result<()> {
        if self.window.is_some() {
            return Ok(());
        }
        let window =
            MainWindow::new().map_err(|e| MurupError::Ui(format!("Slint init failed: {e}")))?;
        window.set_strings(to_ui_strings(self.pending_lang.strings()));
        if let Some(cb) = &self.on_action {
            callbacks::bind_window_callbacks(&window, cb);
        }
        self.window = Some(window);
        Ok(())
    }

    /// Lazily creates, pre-positions, and displays the frosted flyout window in the bottom-right.
    pub fn show_flyout(
        &mut self,
        backdrop: BackdropMode,
        dark: bool,
        initial_snap: Option<&UiSnapshot>,
    ) -> Result<()> {
        self.ensure_window_created()?;
        if let Some(window) = &self.window {
            snapshot::sync_theme_to_window(window, backdrop, dark);
            if let Some(snap) = initial_snap {
                snapshot::apply_snapshot_to_window(
                    window,
                    snap,
                    &mut self.last_snapshot,
                    &mut self.last_qr_creds,
                )?;
            }
            if !self.positioned {
                let scale = window.window().scale_factor().max(1.0);
                let w = (DEFAULT_WIDTH_PX as f32 * scale).round() as i32;
                let h = (DEFAULT_HEIGHT_PX as f32 * scale).round() as i32;
                if let Ok((x, y)) = compute_bottom_right_coords(w, h) {
                    window.window().set_position(PhysicalPosition::new(x, y));
                }
            }
            window
                .show()
                .map_err(|e| MurupError::Ui(format!("failed showing window: {e}")))?;
        }
        self.visible = true;

        if !self.positioned {
            self.ensure_window_configured(backdrop, dark)
        } else {
            let Some(window) = &self.window else {
                return Ok(());
            };
            let hwnd = hwnd_from_slint_window(window.window())?;
            self.apply_dwm_delta(hwnd, backdrop, dark)?;
            ensure_interactive_window(hwnd)
        }
    }

    /// Hides the flyout window back to the system tray and trims cold physical working-set pages.
    pub fn hide_flyout(&mut self) -> Result<()> {
        if let Some(window) = &self.window {
            window
                .hide()
                .map_err(|e| MurupError::Ui(format!("failed hiding window: {e}")))?;
        }
        self.visible = false;
        trim_working_set();
        Ok(())
    }

    /// Synchronizes state snapshot properties and regenerates the QR code when credentials change.
    pub fn apply_snapshot(&mut self, snap: &UiSnapshot) -> Result<()> {
        let Some(window) = &self.window else {
            return Ok(());
        };
        snapshot::apply_snapshot_to_window(
            window,
            snap,
            &mut self.last_snapshot,
            &mut self.last_qr_creds,
        )
    }

    /// Updates only the countdown text when the flyout is visible without rebuilding `UiSnapshot`.
    pub fn update_countdown(&mut self, countdown: &str) {
        if !self.visible {
            return;
        }
        if let Some(window) = &self.window {
            snapshot::apply_countdown_to_window(window, countdown);
        }
        if let Some(snap) = &mut self.last_snapshot {
            snap.status_countdown = countdown.to_string();
        }
    }

    /// Stores the `UiAction` handler and binds callbacks immediately if the window already exists.
    pub fn wire_callbacks(&mut self, on_action: impl Fn(UiAction) + Clone + 'static) {
        let cb: Rc<dyn Fn(UiAction)> = Rc::new(on_action);
        if let Some(window) = &self.window {
            callbacks::bind_window_callbacks(window, &cb);
        }
        self.on_action = Some(cb);
    }
}
