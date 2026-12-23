use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use st_core::Settings;
use std::collections::HashMap;
use tracing::{debug, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyAction {
    Capture,
    RepeatCapture,
    ShowLast,
    Clipboard,
    CaptureLocked,
    Cancel,
}

pub struct HotkeyManager {
    manager: Option<GlobalHotKeyManager>,
    registered: HashMap<u32, (HotkeyAction, HotKey)>,
    cancel_hotkey: Option<HotKey>,
    blocked: bool,
    last_settings: Option<Settings>,
}

impl Default for HotkeyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl HotkeyManager {
    pub fn new() -> Self {
        let manager = match GlobalHotKeyManager::new() {
            Ok(m) => Some(m),
            Err(e) => {
                warn!("GlobalHotKeyManager unavailable (e.g. Wayland): {e}");
                None
            }
        };
        Self {
            manager,
            registered: HashMap::new(),
            cancel_hotkey: None,
            blocked: false,
            last_settings: None,
        }
    }

    pub fn update_from_settings(&mut self, settings: &Settings) -> Vec<String> {
        self.last_settings = Some(settings.clone());
        self.unregister_all();
        if self.blocked {
            return Vec::new();
        }
        self.register_all(settings)
    }

    pub fn set_blocked(&mut self, blocked: bool) {
        if self.blocked == blocked {
            return;
        }
        self.blocked = blocked;
        if blocked {
            self.unregister_all();
        } else if let Some(s) = self.last_settings.clone() {
            let _ = self.register_all(&s);
        }
    }

    /// Temporarily registers/unregisters global Escape while capture overlay or
    /// result popup is active so Esc ALWAYS cancels even when Windows blocks focus.
    pub fn set_cancel_hotkey_enabled(&mut self, enabled: bool) {
        let Some(ref mgr) = self.manager else {
            return;
        };
        if enabled {
            if self.cancel_hotkey.is_some() {
                return;
            }
            let esc = HotKey::new(None, Code::Escape);
            match mgr.register(esc) {
                Ok(()) => {
                    self.cancel_hotkey = Some(esc);
                    debug!("Registered temporary global Escape hotkey");
                }
                Err(e) => {
                    warn!("Could not register temporary Escape hotkey: {e}");
                }
            }
        } else if let Some(esc) = self.cancel_hotkey.take() {
            let _ = mgr.unregister(esc);
            debug!("Unregistered temporary global Escape hotkey");
        }
    }

    pub fn poll_events(&self) -> Vec<HotkeyAction> {
        let mut actions = Vec::new();
        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state == HotKeyState::Pressed {
                if let Some(esc) = self.cancel_hotkey {
                    if ev.id == esc.id() {
                        debug!("Global Escape cancel triggered");
                        actions.push(HotkeyAction::Cancel);
                        continue;
                    }
                }
                if let Some((action, _)) = self.registered.get(&ev.id) {
                    debug!("Global hotkey triggered: {action:?}");
                    actions.push(*action);
                }
            }
        }
        actions
    }

    fn unregister_all(&mut self) {
        if let Some(ref mgr) = self.manager {
            for (_, (_, hk)) in self.registered.drain() {
                let _ = mgr.unregister(hk);
            }
        } else {
            self.registered.clear();
        }
    }

    fn register_all(&mut self, settings: &Settings) -> Vec<String> {
        let Some(ref mgr) = self.manager else {
            return Vec::new();
        };

        let bindings = [
            (HotkeyAction::Capture, settings.capture_hotkey.as_str()),
            (HotkeyAction::RepeatCapture, settings.repeat_capture_hotkey.as_str()),
            (HotkeyAction::ShowLast, settings.show_last_hotkey.as_str()),
            (HotkeyAction::Clipboard, settings.clipboard_hotkey.as_str()),
            (HotkeyAction::CaptureLocked, settings.capture_locked_hotkey.as_str()),
        ];

        let mut failed = Vec::new();
        for (action, seq) in bindings {
            let trimmed = seq.trim();
            if trimmed.is_empty() {
                continue;
            }
            match parse_hotkey(trimmed) {
                Some(hk) => match mgr.register(hk) {
                    Ok(()) => {
                        self.registered.insert(hk.id(), (action, hk));
                    }
                    Err(e) => {
                        warn!("Failed to register global hotkey '{trimmed}': {e}");
                        failed.push(trimmed.to_string());
                    }
                },
                None => {
                    warn!("Invalid hotkey sequence '{trimmed}'");
                    failed.push(trimmed.to_string());
                }
            }
        }
        failed
    }
}

pub fn parse_hotkey(seq: &str) -> Option<HotKey> {
    let mut mods = Modifiers::empty();
    let mut code = None;

    for raw in seq.split('+') {
        let part = raw.trim().to_ascii_lowercase();
        match part.as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "alt" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "meta" | "super" | "win" | "cmd" => mods |= Modifiers::SUPER,
            other => {
                code = parse_key_code(other);
            }
        }
    }

    let key = code?;
    let opt_mods = if mods.is_empty() { None } else { Some(mods) };
    Some(HotKey::new(opt_mods, key))
}

fn parse_key_code(s: &str) -> Option<Code> {
    Some(match s {
        "a" => Code::KeyA, "b" => Code::KeyB, "c" => Code::KeyC, "d" => Code::KeyD,
        "e" => Code::KeyE, "f" => Code::KeyF, "g" => Code::KeyG, "h" => Code::KeyH,
        "i" => Code::KeyI, "j" => Code::KeyJ, "k" => Code::KeyK, "l" => Code::KeyL,
        "m" => Code::KeyM, "n" => Code::KeyN, "o" => Code::KeyO, "p" => Code::KeyP,
        "q" => Code::KeyQ, "r" => Code::KeyR, "s" => Code::KeyS, "t" => Code::KeyT,
        "u" => Code::KeyU, "v" => Code::KeyV, "w" => Code::KeyW, "x" => Code::KeyX,
        "y" => Code::KeyY, "z" => Code::KeyZ,
        "0" => Code::Digit0, "1" => Code::Digit1, "2" => Code::Digit2, "3" => Code::Digit3,
        "4" => Code::Digit4, "5" => Code::Digit5, "6" => Code::Digit6, "7" => Code::Digit7,
        "8" => Code::Digit8, "9" => Code::Digit9,
        "f1" => Code::F1, "f2" => Code::F2, "f3" => Code::F3, "f4" => Code::F4,
        "f5" => Code::F5, "f6" => Code::F6, "f7" => Code::F7, "f8" => Code::F8,
        "f9" => Code::F9, "f10" => Code::F10, "f11" => Code::F11, "f12" => Code::F12,
        "space" => Code::Space,
        "enter" | "return" => Code::Enter,
        "esc" | "escape" => Code::Escape,
        "tab" => Code::Tab,
        "printscreen" | "prtsc" => Code::PrintScreen,
        "insert" => Code::Insert,
        "delete" | "del" => Code::Delete,
        "home" => Code::Home,
        "end" => Code::End,
        "pageup" => Code::PageUp,
        "pagedown" => Code::PageDown,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_shortcuts() {
        assert!(parse_hotkey("Ctrl+Alt+Z").is_some());
        assert!(parse_hotkey("Ctrl+Alt+S").is_some());
        assert!(parse_hotkey("Ctrl+Alt+X").is_some());
        assert!(parse_hotkey("Ctrl+Alt+C").is_some());
        assert!(parse_hotkey("Ctrl+Alt+Q").is_some());
        assert!(parse_hotkey("Shift+F5").is_some());
        assert!(parse_hotkey("Esc").is_some());
        assert!(parse_hotkey("InvalidKeyXYZ").is_none());
    }
}
