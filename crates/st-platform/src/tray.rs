use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayIconState {
    Idle,
    Busy,
    Success,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Capture,
    RepeatCapture,
    CaptureLocked,
    ShowLast,
    ToClipboard,
    Settings,
    Quit,
}

#[cfg(target_os = "windows")]
pub struct TrayManager {
    inner: crate::win32_tray::Win32Tray,
}

#[cfg(target_os = "windows")]
impl TrayManager {
    pub fn new(
        idle_png: &[u8],
        busy_png: &[u8],
        success_png: &[u8],
        error_png: &[u8],
    ) -> Self {
        Self {
            inner: crate::win32_tray::Win32Tray::new(idle_png, busy_png, success_png, error_png),
        }
    }

    pub fn set_wake_callback(&self, cb: Arc<dyn Fn() + Send + Sync>) {
        self.inner.set_wake_callback(cb);
    }

    pub fn destroy(&mut self) {
        self.inner.destroy();
    }

    pub fn set_state(&self, state: TrayIconState, tooltip: &str) {
        self.inner.set_state(state, tooltip);
    }

    pub fn set_enabled_states(
        &self,
        blocked: bool,
        can_repeat: bool,
        can_locked: bool,
        has_task: bool,
    ) {
        self.inner
            .set_enabled_states(blocked, can_repeat, can_locked, has_task);
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        self.inner.poll_actions()
    }
}

#[cfg(not(target_os = "windows"))]
mod unix {
    use super::*;
    use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
    use std::collections::HashMap;
    use tracing::warn;
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct TrayManager {
        tray: Option<TrayIcon>,
        id_map: HashMap<MenuId, TrayAction>,
        item_capture: MenuItem,
        item_repeat: MenuItem,
        item_locked: MenuItem,
        item_show_last: MenuItem,
        item_clipboard: MenuItem,
        item_settings: MenuItem,
        _item_quit: MenuItem,
        icons: HashMap<TrayIconState, Icon>,
    }

    impl TrayManager {
        pub fn new(
            idle_png: &[u8],
            busy_png: &[u8],
            success_png: &[u8],
            error_png: &[u8],
        ) -> Self {
            let mut icons = HashMap::new();
            for (state, bytes) in [
                (TrayIconState::Idle, idle_png),
                (TrayIconState::Busy, busy_png),
                (TrayIconState::Success, success_png),
                (TrayIconState::Error, error_png),
            ] {
                if let Some(icon) = decode_icon(bytes) {
                    icons.insert(state, icon);
                }
            }

            let menu = Menu::new();
            let item_capture = MenuItem::new("Capture", true, None);
            let item_repeat = MenuItem::new("Repeat capture", false, None);
            let item_locked = MenuItem::new("Capture saved areas", false, None);

            let result_sub = Submenu::new("Result", true);
            let item_show_last = MenuItem::new("Show", false, None);
            let item_clipboard = MenuItem::new("To clipboard", false, None);
            let _ = result_sub.append(&item_show_last);
            let _ = result_sub.append(&item_clipboard);

            let item_settings = MenuItem::new("Settings", true, None);
            let item_quit = MenuItem::new("Quit", true, None);

            let _ = menu.append(&item_capture);
            let _ = menu.append(&item_repeat);
            let _ = menu.append(&item_locked);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&result_sub);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&item_settings);
            let _ = menu.append(&item_quit);

            let mut id_map = HashMap::new();
            id_map.insert(item_capture.id().clone(), TrayAction::Capture);
            id_map.insert(item_repeat.id().clone(), TrayAction::RepeatCapture);
            id_map.insert(item_locked.id().clone(), TrayAction::CaptureLocked);
            id_map.insert(item_show_last.id().clone(), TrayAction::ShowLast);
            id_map.insert(item_clipboard.id().clone(), TrayAction::ToClipboard);
            id_map.insert(item_settings.id().clone(), TrayAction::Settings);
            id_map.insert(item_quit.id().clone(), TrayAction::Quit);

            let mut builder = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("ScreenTranslator");
            if let Some(icon) = icons.get(&TrayIconState::Idle).cloned() {
                builder = builder.with_icon(icon);
            }

            let tray = match builder.build() {
                Ok(t) => Some(t),
                Err(e) => {
                    warn!("Failed to initialize system tray icon: {e}");
                    None
                }
            };

            Self {
                tray,
                id_map,
                item_capture,
                item_repeat,
                item_locked,
                item_show_last,
                item_clipboard,
                item_settings,
                _item_quit: item_quit,
                icons,
            }
        }

        pub fn set_wake_callback(&self, _cb: Arc<dyn Fn() + Send + Sync>) {}

        pub fn destroy(&mut self) {
            self.tray = None;
        }

        pub fn set_state(&self, state: TrayIconState, tooltip: &str) {
            if let Some(ref tray) = self.tray {
                if let Some(icon) = self.icons.get(&state).cloned() {
                    let _ = tray.set_icon(Some(icon));
                }
                let _ = tray.set_tooltip(Some(tooltip));
            }
        }

        pub fn set_enabled_states(
            &self,
            blocked: bool,
            can_repeat: bool,
            can_locked: bool,
            has_task: bool,
        ) {
            if blocked {
                self.item_capture.set_enabled(false);
                self.item_repeat.set_enabled(false);
                self.item_locked.set_enabled(false);
                self.item_show_last.set_enabled(false);
                self.item_clipboard.set_enabled(false);
                self.item_settings.set_enabled(false);
                return;
            }
            self.item_capture.set_enabled(true);
            self.item_settings.set_enabled(true);
            self.item_repeat.set_enabled(can_repeat);
            self.item_locked.set_enabled(can_locked);
            self.item_show_last.set_enabled(has_task);
            self.item_clipboard.set_enabled(has_task);
        }

        pub fn poll_actions(&self) -> Vec<TrayAction> {
            let mut actions = Vec::new();
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if let Some(act) = self.id_map.get(&ev.id) {
                    actions.push(*act);
                }
            }
            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                match ev {
                    TrayIconEvent::DoubleClick { .. } => actions.push(TrayAction::RepeatCapture),
                    TrayIconEvent::Click {
                        button: tray_icon::MouseButton::Left,
                        button_state: tray_icon::MouseButtonState::Up,
                        ..
                    } => actions.push(TrayAction::ShowLast),
                    TrayIconEvent::Click {
                        button: tray_icon::MouseButton::Middle,
                        button_state: tray_icon::MouseButtonState::Up,
                        ..
                    } => actions.push(TrayAction::ToClipboard),
                    _ => {}
                }
            }
            actions
        }
    }

    fn decode_icon(png_bytes: &[u8]) -> Option<Icon> {
        let img = image::load_from_memory(png_bytes).ok()?.into_rgba8();
        let (w, h) = img.dimensions();
        Icon::from_rgba(img.into_raw(), w, h).ok()
    }
}

#[cfg(not(target_os = "windows"))]
pub use unix::TrayManager;
