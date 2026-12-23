pub mod autostart;
pub mod capture;
pub mod clipboard;
pub mod hotkey;
pub mod instance;
pub mod memory;
pub mod tray;
pub mod win32_input;
#[cfg(target_os = "windows")]
pub mod win32_overlay;
#[cfg(target_os = "windows")]
pub mod win32_tray;

pub use capture::{CapturedMonitor, ScreenSnapshot, capture_all_monitors};
pub use hotkey::{HotkeyAction, HotkeyManager};
pub use instance::{IpcCommand, SingleInstance};
pub use tray::{TrayAction, TrayIconState, TrayManager};

/// Non-blocking check for whether any tray, menu, global hotkey, or popup outside-click
/// event is queued. Allows the watcher thread to wake egui ONLY when real input arrives.
pub fn has_pending_platform_events() -> bool {
    #[cfg(target_os = "windows")]
    {
        !global_hotkey::GlobalHotKeyEvent::receiver().is_empty()
            || win32_tray::has_pending_events()
            || win32_input::has_new_mouse_click()
    }
    #[cfg(not(target_os = "windows"))]
    {
        !global_hotkey::GlobalHotKeyEvent::receiver().is_empty()
            || !muda::MenuEvent::receiver().is_empty()
            || !tray_icon::TrayIconEvent::receiver().is_empty()
            || win32_input::has_new_mouse_click()
    }
}
