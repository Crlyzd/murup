pub mod countdown;
pub mod icon;

pub use countdown::CountdownTimer;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::error::{MurupError, Result};

const MENU_ID_OPEN: &str = "murup.open";
const MENU_ID_TOGGLE: &str = "murup.toggle";
const MENU_ID_EXIT: &str = "murup.exit";

/// Non-blocking actions emitted from tray icon clicks or context menu selections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleFlyout,
    OpenFlyout,
    ToggleHotspot,
    Exit,
}

/// Manages the Windows notification-area icon, live tooltip, and localized menu.
pub struct TrayManager {
    tray_icon: Option<TrayIcon>,
    item_open: MenuItem,
    item_toggle: MenuItem,
    item_exit: MenuItem,
}

impl TrayManager {
    /// Creates and registers the system tray icon with localized menu items.
    pub fn new(
        open_label: &str,
        toggle_label: &str,
        exit_label: &str,
        tooltip: &str,
    ) -> Result<Self> {
        let item_open = MenuItem::with_id(MENU_ID_OPEN, open_label, true, None);
        let item_toggle = MenuItem::with_id(MENU_ID_TOGGLE, toggle_label, true, None);
        let separator = PredefinedMenuItem::separator();
        let item_exit = MenuItem::with_id(MENU_ID_EXIT, exit_label, true, None);

        let menu = Menu::new();
        menu.append_items(&[&item_open, &item_toggle, &separator, &item_exit])
            .map_err(|e| MurupError::Tray(format!("failed building tray menu: {e}")))?;

        let icon = create_flame_icon()?;
        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(tooltip)
            .with_icon(icon)
            .build()
            .map_err(|e| MurupError::Tray(format!("failed creating tray icon: {e}")))?;

        Ok(Self {
            tray_icon: Some(tray_icon),
            item_open,
            item_toggle,
            item_exit,
        })
    }

    /// Removes the tray icon immediately before exit or self-update restart.
    pub fn remove_icon(&mut self) {
        self.tray_icon = None;
    }

    /// Updates the tray icon hover tooltip text (e.g., active status + countdown).
    pub fn set_tooltip(&self, tooltip: &str) -> Result<()> {
        let Some(icon) = &self.tray_icon else {
            return Ok(());
        };
        icon.set_tooltip(Some(tooltip))
            .map_err(|e| MurupError::Tray(format!("failed updating tray tooltip: {e}")))
    }

    /// Updates localized context menu item labels when the user switches languages.
    pub fn set_labels(&self, open: &str, toggle: &str, exit: &str) {
        self.item_open.set_text(open);
        self.item_toggle.set_text(toggle);
        self.item_exit.set_text(exit);
    }

    /// Drains pending tray icon clicks and menu events without blocking.
    pub fn poll_events(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();

        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => actions.push(TrayAction::ToggleFlyout),
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => actions.push(TrayAction::OpenFlyout),
                _ => {}
            }
        }

        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            let id = ev.id();
            if id == self.item_open.id() {
                actions.push(TrayAction::OpenFlyout);
            } else if id == self.item_toggle.id() {
                actions.push(TrayAction::ToggleHotspot);
            } else if id == self.item_exit.id() {
                actions.push(TrayAction::Exit);
            }
        }

        actions
    }
}

/// Generates a crisp 32x32 flame-orange badge RGBA icon using the shared titlebar icon rasterizer.
fn create_flame_icon() -> Result<Icon> {
    const SIZE: usize = 32;
    let rgba = icon::render_badge_rgba(SIZE);
    Icon::from_rgba(rgba, SIZE as u32, SIZE as u32)
        .map_err(|e| MurupError::Tray(format!("failed constructing tray RGBA icon: {e}")))
}
