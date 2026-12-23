#![cfg(target_os = "windows")]

use crate::tray::{TrayAction, TrayIconState};
use core::ffi::{c_int, c_uint, c_void};
use crossbeam_channel::{Receiver, Sender, unbounded};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use tracing::{debug, info, warn};

static PENDING_TRAY_EVENTS: AtomicBool = AtomicBool::new(false);

pub fn has_pending_events() -> bool {
    PENDING_TRAY_EVENTS.load(Ordering::Acquire)
}

#[derive(Debug, Clone, Copy, Default)]
struct MenuEnabledState {
    blocked: bool,
    can_repeat: bool,
    can_locked: bool,
    has_task: bool,
}

#[derive(Debug, Clone)]
enum TrayUpdate {
    SetState(TrayIconState, String),
    Destroy,
}

type HWND = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HICON = *mut c_void;
type HINSTANCE = *mut c_void;
type HMENU = *mut c_void;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;

const WM_NULL: u32 = 0x0000;
const WM_DESTROY: u32 = 0x0002;
const WM_USER: u32 = 0x0400;
const WM_TRAYICON: u32 = WM_USER + 1;
const WM_TRAY_UPDATE: u32 = WM_USER + 2;

const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_CONTEXTMENU: u32 = 0x007B;

const NIM_ADD: u32 = 0x00000000;
const NIM_MODIFY: u32 = 0x00000001;
const NIM_DELETE: u32 = 0x00000002;
const NIF_MESSAGE: u32 = 0x00000001;
const NIF_ICON: u32 = 0x00000002;
const NIF_TIP: u32 = 0x00000004;

const WS_POPUP: u32 = 0x80000000;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;

const MF_STRING: u32 = 0x0000;
const MF_GRAYED: u32 = 0x0001;
const MF_POPUP: u32 = 0x0010;
const MF_SEPARATOR: u32 = 0x0800;

const TPM_LEFTALIGN: u32 = 0x0000;
const TPM_BOTTOMALIGN: u32 = 0x0020;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;

const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const GWLP_USERDATA: c_int = -21;

const CMD_CAPTURE: usize = 101;
const CMD_REPEAT: usize = 102;
const CMD_LOCKED: usize = 103;
const CMD_SHOW_LAST: usize = 104;
const CMD_CLIPBOARD: usize = 105;
const CMD_SETTINGS: usize = 106;
const CMD_QUIT: usize = 107;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct NOTIFYICONDATAW {
    cb_size: u32,
    hwnd: HWND,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: HICON,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: GUID,
    h_balloon_icon: HICON,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    time: u32,
    pt: POINT,
    lprivate: u32,
}

#[repr(C)]
struct WNDCLASSW {
    style: u32,
    lpfn_wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    cb_cls_extra: c_int,
    cb_wnd_extra: c_int,
    h_instance: HINSTANCE,
    h_icon: HICON,
    h_cursor: *mut c_void,
    h_br_background: *mut c_void,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BITMAPINFO {
    bmi_header: BITMAPINFOHEADER,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct ICONINFO {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: HBITMAP,
    hbm_color: HBITMAP,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: u32, lp_data: *mut NOTIFYICONDATAW) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(wc: *const WNDCLASSW) -> u16;
    fn RegisterWindowMessageW(string: *const u16) -> u32;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: c_uint, max: c_uint) -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn PostMessageW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> i32;
    fn PostQuitMessage(exit_code: c_int);
    fn GetCursorPos(pt: *mut POINT) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(menu: HMENU, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: HMENU,
        flags: u32,
        x: c_int,
        y: c_int,
        reserved: c_int,
        hwnd: HWND,
        rect: *const c_void,
    ) -> i32;
    fn DestroyMenu(menu: HMENU) -> i32;
    fn GetWindowLongPtrW(hwnd: HWND, index: c_int) -> isize;
    fn SetWindowLongPtrW(hwnd: HWND, index: c_int, new_long: isize) -> isize;
    fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
    fn DestroyIcon(hicon: HICON) -> i32;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> c_int;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> HBITMAP;
    fn CreateBitmap(
        width: c_int,
        height: c_int,
        planes: c_uint,
        bit_count: c_uint,
        bits: *const c_void,
    ) -> HBITMAP;
    fn DeleteObject(ho: *mut c_void) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn png_to_hicon(png_bytes: &[u8]) -> Option<HICON> {
    let img = image::load_from_memory(png_bytes).ok()?.into_rgba8();
    let resized = image::imageops::resize(&img, 32, 32, image::imageops::FilterType::Lanczos3);
    let (w, h) = (32i32, 32i32);

    let screen_dc = GetDC(null_mut());
    let bmi = BITMAPINFO {
        bmi_header: BITMAPINFOHEADER {
            bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            bi_width: w,
            bi_height: -h,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        bmi_colors: [0],
    };

    let mut bits_ptr: *mut c_void = null_mut();
    let hbm_color = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, null_mut(), 0);
    ReleaseDC(null_mut(), screen_dc);
    if hbm_color.is_null() || bits_ptr.is_null() {
        return None;
    }

    let raw = resized.as_raw();
    let dst = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, raw.len());
    for chunk_idx in 0..(raw.len() / 4) {
        let i = chunk_idx * 4;
        dst[i] = raw[i + 2];     // B
        dst[i + 1] = raw[i + 1]; // G
        dst[i + 2] = raw[i];     // R
        dst[i + 3] = raw[i + 3]; // A
    }

    let hbm_mask = CreateBitmap(w, h, 1, 1, null());
    let info = ICONINFO {
        f_icon: 1,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask,
        hbm_color,
    };
    let hicon = CreateIconIndirect(&info);
    DeleteObject(hbm_color);
    DeleteObject(hbm_mask);

    if hicon.is_null() { None } else { Some(hicon) }
}

unsafe fn fill_nid(hwnd: HWND, hicon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cb_size = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hwnd = hwnd;
    nid.u_id = 1;
    nid.u_flags = NIF_MESSAGE | NIF_TIP | if !hicon.is_null() { NIF_ICON } else { 0 };
    nid.u_callback_message = WM_TRAYICON;
    nid.h_icon = hicon;
    let wide = to_wide(tooltip);
    let len = wide.len().min(127);
    nid.sz_tip[..len].copy_from_slice(&wide[..len]);
    nid
}

struct TrayThreadState {
    hwnd: HWND,
    icons: HashMap<TrayIconState, HICON>,
    current_state: TrayIconState,
    current_tooltip: String,
    menu_state: Arc<Mutex<MenuEnabledState>>,
    action_tx: Sender<TrayAction>,
    update_rx: Receiver<TrayUpdate>,
    wake_cb: Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>,
    taskbar_created_msg: u32,
    icon_added: bool,
}

impl TrayThreadState {
    fn emit(&self, action: TrayAction) {
        let _ = self.action_tx.send(action);
        PENDING_TRAY_EVENTS.store(true, Ordering::Release);
        if let Ok(guard) = self.wake_cb.lock() {
            if let Some(ref cb) = *guard {
                cb();
            }
        }
    }

    unsafe fn show_context_menu(&mut self) {
        let ms = *self.menu_state.lock().unwrap();
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }

        let flag = |enabled: bool| if enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
        let capture_en = !ms.blocked;
        let repeat_en = !ms.blocked && ms.can_repeat;
        let locked_en = !ms.blocked && ms.can_locked;
        let task_en = !ms.blocked && ms.has_task;
        let settings_en = !ms.blocked;

        let s_capture = to_wide("Capture");
        let s_repeat = to_wide("Repeat capture");
        let s_locked = to_wide("Capture saved areas");
        let s_result = to_wide("Result");
        let s_show = to_wide("Show");
        let s_clip = to_wide("To clipboard");
        let s_settings = to_wide("Settings");
        let s_quit = to_wide("Quit");

        AppendMenuW(menu, flag(capture_en), CMD_CAPTURE, s_capture.as_ptr());
        AppendMenuW(menu, flag(repeat_en), CMD_REPEAT, s_repeat.as_ptr());
        AppendMenuW(menu, flag(locked_en), CMD_LOCKED, s_locked.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        let sub = CreatePopupMenu();
        AppendMenuW(sub, flag(task_en), CMD_SHOW_LAST, s_show.as_ptr());
        AppendMenuW(sub, flag(task_en), CMD_CLIPBOARD, s_clip.as_ptr());
        AppendMenuW(menu, MF_POPUP, sub as usize, s_result.as_ptr());

        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, flag(settings_en), CMD_SETTINGS, s_settings.as_ptr());
        AppendMenuW(menu, MF_STRING, CMD_QUIT, s_quit.as_ptr());

        let mut pt = POINT::default();
        GetCursorPos(&mut pt);

        // Microsoft KB135788: SetForegroundWindow before TrackPopupMenu,
        // and PostMessage(WM_NULL) immediately after so menu dismisses cleanly.
        SetForegroundWindow(self.hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
            pt.x,
            pt.y,
            0,
            self.hwnd,
            null(),
        ) as usize;
        PostMessageW(self.hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);

        debug!("Win32 tray menu command selected: {cmd}");
        match cmd {
            CMD_CAPTURE => self.emit(TrayAction::Capture),
            CMD_REPEAT => self.emit(TrayAction::RepeatCapture),
            CMD_LOCKED => self.emit(TrayAction::CaptureLocked),
            CMD_SHOW_LAST => self.emit(TrayAction::ShowLast),
            CMD_CLIPBOARD => self.emit(TrayAction::ToClipboard),
            CMD_SETTINGS => self.emit(TrayAction::Settings),
            CMD_QUIT => {
                info!("Tray Quit selected — removing icon and exiting");
                self.remove_icon();
                self.emit(TrayAction::Quit);
                // Failsafe watchdog guarantees clean process termination even if GUI loop is busy
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    std::process::exit(0);
                });
            }
            _ => {}
        }
    }

    unsafe fn add_or_update_icon(&mut self, add: bool) {
        let hicon = self
            .icons
            .get(&self.current_state)
            .copied()
            .unwrap_or(null_mut());
        let mut nid = fill_nid(self.hwnd, hicon, &self.current_tooltip);
        let op = if add || !self.icon_added {
            NIM_ADD
        } else {
            NIM_MODIFY
        };
        if Shell_NotifyIconW(op, &mut nid) != 0 {
            self.icon_added = true;
        } else {
            warn!("Shell_NotifyIconW(op={op}) failed");
        }
    }

    unsafe fn remove_icon(&mut self) {
        if self.icon_added {
            let mut nid = fill_nid(self.hwnd, null_mut(), "");
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
            self.icon_added = false;
        }
    }

    unsafe fn process_updates(&mut self) {
        while let Ok(upd) = self.update_rx.try_recv() {
            match upd {
                TrayUpdate::SetState(state, tooltip) => {
                    self.current_state = state;
                    self.current_tooltip = tooltip;
                    self.add_or_update_icon(false);
                }
                TrayUpdate::Destroy => {
                    self.remove_icon();
                    DestroyWindow(self.hwnd);
                    return;
                }
            }
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayThreadState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;

    if msg == st.taskbar_created_msg && st.taskbar_created_msg != 0 {
        st.icon_added = false;
        st.add_or_update_icon(true);
        return 0;
    }

    match msg {
        WM_TRAY_UPDATE => {
            st.process_updates();
            0
        }
        WM_TRAYICON => {
            let ev = (lparam & 0xFFFF) as u32;
            match ev {
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    st.show_context_menu();
                }
                WM_LBUTTONUP => {
                    let ms = *st.menu_state.lock().unwrap();
                    if !ms.blocked && ms.has_task {
                        st.emit(TrayAction::ShowLast);
                    }
                }
                WM_LBUTTONDBLCLK => {
                    let ms = *st.menu_state.lock().unwrap();
                    if !ms.blocked && ms.can_repeat {
                        st.emit(TrayAction::RepeatCapture);
                    }
                }
                WM_MBUTTONUP => {
                    let ms = *st.menu_state.lock().unwrap();
                    if !ms.blocked && ms.has_task {
                        st.emit(TrayAction::ToClipboard);
                    }
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            st.remove_icon();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct Win32Tray {
    hwnd_raw: Arc<AtomicIsize>,
    menu_state: Arc<Mutex<MenuEnabledState>>,
    action_rx: Receiver<TrayAction>,
    update_tx: Sender<TrayUpdate>,
    wake_cb: Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>,
}

impl Win32Tray {
    pub fn new(
        idle_png: &[u8],
        busy_png: &[u8],
        success_png: &[u8],
        error_png: &[u8],
    ) -> Self {
        let (action_tx, action_rx) = unbounded();
        let (update_tx, update_rx) = unbounded();
        let menu_state = Arc::new(Mutex::new(MenuEnabledState::default()));
        let wake_cb: Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>> = Arc::new(Mutex::new(None));
        let hwnd_raw = Arc::new(AtomicIsize::new(0));

        let idle_bytes = idle_png.to_vec();
        let busy_bytes = busy_png.to_vec();
        let success_bytes = success_png.to_vec();
        let error_bytes = error_png.to_vec();

        let menu_state_bg = menu_state.clone();
        let wake_cb_bg = wake_cb.clone();
        let hwnd_raw_bg = hwnd_raw.clone();

        std::thread::Builder::new()
            .name("st-win32-tray".into())
            .spawn(move || unsafe {
                let hinst = GetModuleHandleW(null());
                let class_name = to_wide("ScreenTranslatorWin32Tray");
                let wc = WNDCLASSW {
                    style: 0,
                    lpfn_wnd_proc: tray_wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: hinst,
                    h_icon: null_mut(),
                    h_cursor: null_mut(),
                    h_br_background: null_mut(),
                    lpsz_menu_name: null(),
                    lpsz_class_name: class_name.as_ptr(),
                };
                RegisterClassW(&wc);

                let mut icons = HashMap::new();
                for (st, bytes) in [
                    (TrayIconState::Idle, &idle_bytes),
                    (TrayIconState::Busy, &busy_bytes),
                    (TrayIconState::Success, &success_bytes),
                    (TrayIconState::Error, &error_bytes),
                ] {
                    if let Some(hicon) = png_to_hicon(bytes) {
                        icons.insert(st, hicon);
                    }
                }

                let title = to_wide("ScreenTranslatorTray");
                let hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    hinst,
                    null_mut(),
                );
                if hwnd.is_null() {
                    warn!("Failed to create Win32 tray window");
                    return;
                }

                let taskbar_msg_name = to_wide("TaskbarCreated");
                let taskbar_created_msg = RegisterWindowMessageW(taskbar_msg_name.as_ptr());

                let mut state = Box::new(TrayThreadState {
                    hwnd,
                    icons,
                    current_state: TrayIconState::Idle,
                    current_tooltip: "ScreenTranslator".to_string(),
                    menu_state: menu_state_bg,
                    action_tx,
                    update_rx,
                    wake_cb: wake_cb_bg,
                    taskbar_created_msg,
                    icon_added: false,
                });

                let ptr = &mut *state as *mut TrayThreadState as isize;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr);
                hwnd_raw_bg.store(hwnd as isize, Ordering::Release);

                state.add_or_update_icon(true);
                // Process any state updates queued before HWND became ready
                state.process_updates();

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                for (_, hicon) in state.icons.drain() {
                    if !hicon.is_null() {
                        DestroyIcon(hicon);
                    }
                }
            })
            .expect("spawn st-win32-tray thread");

        Self {
            hwnd_raw,
            menu_state,
            action_rx,
            update_tx,
            wake_cb,
        }
    }

    pub fn set_wake_callback(&self, cb: Arc<dyn Fn() + Send + Sync>) {
        if let Ok(mut guard) = self.wake_cb.lock() {
            *guard = Some(cb);
        }
    }

    fn post_update(&self, upd: TrayUpdate) {
        let _ = self.update_tx.send(upd);
        let raw = self.hwnd_raw.load(Ordering::Acquire);
        if raw != 0 {
            unsafe { PostMessageW(raw as HWND, WM_TRAY_UPDATE, 0, 0) };
        }
    }

    pub fn set_state(&self, state: TrayIconState, tooltip: &str) {
        self.post_update(TrayUpdate::SetState(state, tooltip.to_string()));
    }

    pub fn set_enabled_states(
        &self,
        blocked: bool,
        can_repeat: bool,
        can_locked: bool,
        has_task: bool,
    ) {
        if let Ok(mut ms) = self.menu_state.lock() {
            ms.blocked = blocked;
            ms.can_repeat = can_repeat;
            ms.can_locked = can_locked;
            ms.has_task = has_task;
        }
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        PENDING_TRAY_EVENTS.store(false, Ordering::Release);
        let mut out = Vec::new();
        while let Ok(act) = self.action_rx.try_recv() {
            out.push(act);
        }
        out
    }

    pub fn destroy(&mut self) {
        self.post_update(TrayUpdate::Destroy);
    }
}

impl Drop for Win32Tray {
    fn drop(&mut self) {
        self.destroy();
    }
}
