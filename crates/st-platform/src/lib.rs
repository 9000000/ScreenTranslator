pub mod autostart;
pub mod capture;
pub mod clipboard;
pub mod hotkey;
pub mod instance;
pub mod memory;
pub mod tray;

pub use capture::{CapturedMonitor, ScreenSnapshot, capture_all_monitors};
pub use hotkey::{HotkeyAction, HotkeyManager};
pub use instance::{IpcCommand, SingleInstance};
pub use tray::{TrayAction, TrayIconState, TrayManager};

/// Non-blocking check for whether any tray, menu, or global hotkey event is queued.
/// Allows the background watcher thread to wake egui ONLY when real input arrives (0 idle repaints).
pub fn has_pending_platform_events() -> bool {
    !global_hotkey::GlobalHotKeyEvent::receiver().is_empty()
        || !muda::MenuEvent::receiver().is_empty()
        || !tray_icon::TrayIconEvent::receiver().is_empty()
}
