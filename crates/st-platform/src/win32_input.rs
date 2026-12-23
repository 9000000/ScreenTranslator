use st_core::Rect;
use std::sync::atomic::{AtomicBool, Ordering};

static PREV_LBUTTON: AtomicBool = AtomicBool::new(false);
static PREV_RBUTTON: AtomicBool = AtomicBool::new(false);
static WATCH_POPUPS: AtomicBool = AtomicBool::new(false);

pub fn set_watching_popups(active: bool) {
    WATCH_POPUPS.store(active, Ordering::Release);
    if active {
        reset_mouse_state();
    }
}

pub fn is_watching_popups() -> bool {
    WATCH_POPUPS.load(Ordering::Acquire)
}

#[cfg(target_os = "windows")]
mod win {
    use core::ffi::c_int;

    pub const VK_LBUTTON: c_int = 0x01;
    pub const VK_RBUTTON: c_int = 0x02;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn GetAsyncKeyState(vkey: c_int) -> i16;
        pub fn GetCursorPos(lp_point: *mut POINT) -> i32;
        pub fn FindWindowW(class_name: *const u16, window_name: *const u16) -> *mut core::ffi::c_void;
        pub fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd_show: c_int) -> i32;
        pub fn SetForegroundWindow(hwnd: *mut core::ffi::c_void) -> i32;
        pub fn BringWindowToTop(hwnd: *mut core::ffi::c_void) -> i32;
    }

    pub const SW_RESTORE: c_int = 9;

    pub fn is_button_down(vk: c_int) -> bool {
        unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
    }

    pub fn cursor_pos() -> Option<(i32, i32)> {
        let mut pt = POINT::default();
        let ok = unsafe { GetCursorPos(&mut pt) };
        if ok != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

pub fn reset_mouse_state() {
    #[cfg(target_os = "windows")]
    {
        PREV_LBUTTON.store(win::is_button_down(win::VK_LBUTTON), Ordering::Relaxed);
        PREV_RBUTTON.store(win::is_button_down(win::VK_RBUTTON), Ordering::Relaxed);
    }
}

/// Non-destructive check used by the background watcher thread to wake egui
/// as soon as the user clicks while a result popup is open.
pub fn has_new_mouse_click() -> bool {
    if !WATCH_POPUPS.load(Ordering::Acquire) {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        let l_now = win::is_button_down(win::VK_LBUTTON);
        let r_now = win::is_button_down(win::VK_RBUTTON);
        let l_prev = PREV_LBUTTON.load(Ordering::Relaxed);
        let r_prev = PREV_RBUTTON.load(Ordering::Relaxed);
        (l_now && !l_prev) || (r_now && !r_prev)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Returns `true` if a fresh left or right mouse click occurred outside all `popup_rects`
/// (in physical screen pixel coordinates). Updates internal edge-detection state.
pub fn poll_click_outside(popup_rects: &[Rect]) -> bool {
    #[cfg(target_os = "windows")]
    {
        let l_now = win::is_button_down(win::VK_LBUTTON);
        let r_now = win::is_button_down(win::VK_RBUTTON);
        let l_prev = PREV_LBUTTON.swap(l_now, Ordering::Relaxed);
        let r_prev = PREV_RBUTTON.swap(r_now, Ordering::Relaxed);

        let newly_pressed = (l_now && !l_prev) || (r_now && !r_prev);
        if !newly_pressed || popup_rects.is_empty() {
            return false;
        }

        let Some((cx, cy)) = win::cursor_pos() else {
            return false;
        };

        let margin = 6;
        let inside_any = popup_rects.iter().any(|r| {
            cx >= r.x - margin
                && cx <= r.x + r.width + margin
                && cy >= r.y - margin
                && cy <= r.y + r.height + margin
        });

        !inside_any
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = popup_rects;
        false
    }
}

/// Brings a top-level window matching `title` to the foreground on Windows
/// (useful when opening Settings from the background tray icon).
pub fn bring_window_to_front(title: &str) {
    #[cfg(target_os = "windows")]
    {
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let hwnd = win::FindWindowW(std::ptr::null(), wide.as_ptr());
            if !hwnd.is_null() {
                win::ShowWindow(hwnd, win::SW_RESTORE);
                win::BringWindowToTop(hwnd);
                win::SetForegroundWindow(hwnd);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = title;
    }
}
