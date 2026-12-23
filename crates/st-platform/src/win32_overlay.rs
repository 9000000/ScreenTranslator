#![cfg(target_os = "windows")]

use core::ffi::{c_int, c_uint, c_void};
use image::RgbaImage;
use st_core::{LanguageId, Point, Rect};
use std::ptr::{null, null_mut};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct NativeArea {
    /// Rectangle in virtual-screen-local coordinates (0..vw, 0..vh).
    pub local_rect: Rect,
    pub source_language: LanguageId,
    pub target_language: LanguageId,
    pub use_hunspell: bool,
    pub locked: bool,
}

#[derive(Debug, Clone)]
pub struct NativeCapturedRegion {
    pub global_origin: Point,
    pub image: Arc<RgbaImage>,
    pub source_language: LanguageId,
    pub target_language: LanguageId,
    pub use_hunspell: bool,
}

#[derive(Debug, Clone)]
pub struct VirtualDesktopSnapshot {
    pub bounds: Rect,
    /// Top-down 32-bit BGRA pixels (width * height * 4) for instant GDI BitBlt.
    pub bgra: Arc<Vec<u8>>,
}

#[derive(Debug)]
pub enum NativeOverlayOutcome {
    Cancelled {
        locked_areas: Vec<NativeArea>,
        snapshot: VirtualDesktopSnapshot,
    },
    Selected {
        regions: Vec<NativeCapturedRegion>,
        locked_areas: Vec<NativeArea>,
        snapshot: VirtualDesktopSnapshot,
    },
}

// --- Win32 FFI declarations ---
type HWND = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HGDIOBJ = *mut c_void;
type HINSTANCE = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HFONT = *mut c_void;
type HMENU = *mut c_void;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;

const SM_XVIRTUALSCREEN: c_int = 76;
const SM_YVIRTUALSCREEN: c_int = 77;
const SM_CXVIRTUALSCREEN: c_int = 78;
const SM_CYVIRTUALSCREEN: c_int = 79;
const SM_CXSCREEN: c_int = 0;

const WS_POPUP: u32 = 0x80000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_EX_TOPMOST: u32 = 0x00000008;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;

const SW_SHOW: c_int = 5;
const SRCCOPY: u32 = 0x00CC0020;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const PS_SOLID: c_int = 0;
const NULL_BRUSH: c_int = 5;
const DEFAULT_GUI_FONT: c_int = 17;
const TRANSPARENT: c_int = 1;

const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SETCURSOR: u32 = 0x0020;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;

const VK_RETURN: usize = 0x0D;
const VK_CONTROL: c_int = 0x11;
const VK_ESCAPE: usize = 0x1B;

const IDC_CROSS: *const u16 = 32515 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;

const GWLP_USERDATA: c_int = -21;

const MF_STRING: u32 = 0x0000;
const MF_SEPARATOR: u32 = 0x0800;
const TPM_RETURNCMD: u32 = 0x0100;
const TPM_RIGHTBUTTON: u32 = 0x0002;

const CMD_PROCESS_ONE: usize = 1001;
const CMD_TOGGLE_LOCK: usize = 1002;
const CMD_DELETE_ONE: usize = 1003;
const CMD_PROCESS_ALL: usize = 1004;
const CMD_CANCEL: usize = 1005;

const DT_LEFT: u32 = 0x0000;
const DT_TOP: u32 = 0x0000;
const DT_NOPREFIX: u32 = 0x0800;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    f_erase: i32,
    rc_paint: RECT,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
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
    h_icon: *mut c_void,
    h_cursor: HCURSOR,
    h_br_background: HBRUSH,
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

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
}

#[link(name = "user32")]
extern "system" {
    fn GetSystemMetrics(n_index: c_int) -> c_int;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> c_int;
    fn RegisterClassW(wc: *const WNDCLASSW) -> u16;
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
    fn ShowWindow(hwnd: HWND, cmd_show: c_int) -> i32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
    fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: i32) -> i32;
    fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> i32;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: c_uint, max: c_uint) -> i32;
    fn TranslateMessage(msg: *const MSG) -> i32;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(exit_code: c_int);
    fn LoadCursorW(instance: HINSTANCE, cursor_name: *const u16) -> HCURSOR;
    fn SetCursor(cursor: HCURSOR) -> HCURSOR;
    fn GetKeyState(vk: c_int) -> i16;
    fn GetWindowLongPtrW(hwnd: HWND, index: c_int) -> isize;
    fn SetWindowLongPtrW(hwnd: HWND, index: c_int, new_long: isize) -> isize;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> c_int;
    fn DrawTextW(hdc: HDC, text: *const u16, len: c_int, rect: *mut RECT, format: u32) -> c_int;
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
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> i32;
    fn CreateCompatibleBitmap(hdc: HDC, cx: c_int, cy: c_int) -> HBITMAP;
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> i32;
    fn BitBlt(
        dest: HDC,
        x: c_int,
        y: c_int,
        cx: c_int,
        cy: c_int,
        src: HDC,
        x1: c_int,
        y1: c_int,
        rop: u32,
    ) -> i32;
    fn CreatePen(style: c_int, width: c_int, color: u32) -> HPEN;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn GetStockObject(i: c_int) -> HGDIOBJ;
    fn Rectangle(hdc: HDC, left: c_int, top: c_int, right: c_int, bottom: c_int) -> i32;
    fn SetBkMode(hdc: HDC, mode: c_int) -> c_int;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn get_xy(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam & 0xFFFF) as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

/// Captures the entire virtual desktop directly via Win32 GDI BitBlt (< 5 ms).
pub fn capture_virtual_desktop() -> Result<VirtualDesktopSnapshot, String> {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return Err("Invalid virtual screen dimensions".into());
        }

        let screen_dc = GetDC(null_mut());
        if screen_dc.is_null() {
            return Err("GetDC(NULL) failed".into());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmi_header: BITMAPINFOHEADER {
                bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                bi_width: vw,
                bi_height: -vh, // top-down DIB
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
        let hbm = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, null_mut(), 0);
        if hbm.is_null() || bits_ptr.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(null_mut(), screen_dc);
            return Err("CreateDIBSection failed".into());
        }

        let old = SelectObject(mem_dc, hbm);
        BitBlt(mem_dc, 0, 0, vw, vh, screen_dc, vx, vy, SRCCOPY);

        let byte_len = (vw as usize) * (vh as usize) * 4;
        let slice = std::slice::from_raw_parts(bits_ptr as *const u8, byte_len);
        let bgra = slice.to_vec();

        SelectObject(mem_dc, old);
        DeleteObject(hbm);
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);

        Ok(VirtualDesktopSnapshot {
            bounds: Rect::new(vx, vy, vw, vh),
            bgra: Arc::new(bgra),
        })
    }
}

/// Crops a local rectangle from a `VirtualDesktopSnapshot` into an `RgbaImage`.
pub fn crop_snapshot_rgba(snap: &VirtualDesktopSnapshot, local_rect: Rect) -> Option<RgbaImage> {
    let vw = snap.bounds.width;
    let vh = snap.bounds.height;
    let x0 = local_rect.x.clamp(0, vw);
    let y0 = local_rect.y.clamp(0, vh);
    let x1 = (local_rect.x + local_rect.width).clamp(0, vw);
    let y1 = (local_rect.y + local_rect.height).clamp(0, vh);
    let w = (x1 - x0) as u32;
    let h = (y1 - y0) as u32;
    if w == 0 || h == 0 {
        return None;
    }

    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    let src = &snap.bgra;
    for row in 0..h as usize {
        let sy = (y0 as usize) + row;
        let src_row_off = (sy * (vw as usize) + (x0 as usize)) * 4;
        let dst_row_off = row * (w as usize) * 4;
        for col in 0..w as usize {
            let si = src_row_off + col * 4;
            let di = dst_row_off + col * 4;
            // BGRA -> RGBA (force opaque alpha = 255)
            rgba[di] = src[si + 2];
            rgba[di + 1] = src[si + 1];
            rgba[di + 2] = src[si];
            rgba[di + 3] = 255;
        }
    }

    RgbaImage::from_raw(w, h, rgba)
}

struct OverlayWindowState {
    bounds: Rect,
    desktop_dc: HDC,
    desktop_bmp: HBITMAP,
    desktop_old: HGDIOBJ,
    back_dc: HDC,
    back_bmp: HBITMAP,
    back_old: HGDIOBJ,

    areas: Vec<NativeArea>,
    default_source: LanguageId,
    default_target: LanguageId,
    default_hunspell: bool,

    dragging: bool,
    drag_start: (i32, i32),
    drag_curr: (i32, i32),
    cursor_pos: (i32, i32),
    help_on_right: bool,
    primary_width: i32,

    selected_areas: Option<Vec<NativeArea>>,
}

/// Runs a flicker-free native Win32 GDI fullscreen overlay covering all monitors.
/// Blocks the calling thread (run on a dedicated background thread!) until the user
/// selects region(s) or cancels with Esc / right-click.
pub fn run_capture_overlay(
    existing_snapshot: Option<VirtualDesktopSnapshot>,
    locked_areas: Vec<NativeArea>,
    default_source: LanguageId,
    default_target: LanguageId,
    default_hunspell: bool,
) -> Result<NativeOverlayOutcome, String> {
    let snapshot = match existing_snapshot {
        Some(s) => s,
        None => capture_virtual_desktop()?,
    };

    let bounds = snapshot.bounds;
    unsafe {
        let hinst = GetModuleHandleW(null());
        let class_name = to_wide("ScreenTranslatorWin32OverlayClass");
        let wc = WNDCLASSW {
            style: 0,
            lpfn_wnd_proc: overlay_wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_CROSS),
            h_br_background: null_mut(), // NEVER erase background -> zero flicker
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let screen_dc = GetDC(null_mut());
        let desktop_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmi_header: BITMAPINFOHEADER {
                bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                bi_width: bounds.width,
                bi_height: -bounds.height,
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
        let desktop_bmp = CreateDIBSection(
            desktop_dc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            null_mut(),
            0,
        );
        if desktop_bmp.is_null() || bits_ptr.is_null() {
            DeleteDC(desktop_dc);
            ReleaseDC(null_mut(), screen_dc);
            return Err("Failed to create overlay DIB".into());
        }
        std::ptr::copy_nonoverlapping(
            snapshot.bgra.as_ptr(),
            bits_ptr as *mut u8,
            snapshot.bgra.len(),
        );
        let desktop_old = SelectObject(desktop_dc, desktop_bmp);

        let back_dc = CreateCompatibleDC(screen_dc);
        let back_bmp = CreateCompatibleBitmap(screen_dc, bounds.width, bounds.height);
        let back_old = SelectObject(back_dc, back_bmp);
        ReleaseDC(null_mut(), screen_dc);

        let primary_width = GetSystemMetrics(SM_CXSCREEN).max(640);
        let mut state = Box::new(OverlayWindowState {
            bounds,
            desktop_dc,
            desktop_bmp,
            desktop_old,
            back_dc,
            back_bmp,
            back_old,
            areas: locked_areas,
            default_source,
            default_target,
            default_hunspell,
            dragging: false,
            drag_start: (0, 0),
            drag_curr: (0, 0),
            cursor_pos: (0, 0),
            help_on_right: false,
            primary_width,
            selected_areas: None,
        });

        let title = to_wide("ScreenTranslator Capture");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );

        let state_ptr = &mut *state as *mut OverlayWindowState as isize;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Clean up GDI objects
        SelectObject(state.back_dc, state.back_old);
        DeleteObject(state.back_bmp);
        DeleteDC(state.back_dc);

        SelectObject(state.desktop_dc, state.desktop_old);
        DeleteObject(state.desktop_bmp);
        DeleteDC(state.desktop_dc);

        let locked_out: Vec<NativeArea> = state
            .areas
            .iter()
            .filter(|a| a.locked)
            .cloned()
            .collect();

        if let Some(chosen) = state.selected_areas.take() {
            let mut regions = Vec::new();
            for area in chosen {
                if let Some(img) = crop_snapshot_rgba(&snapshot, area.local_rect) {
                    regions.push(NativeCapturedRegion {
                        global_origin: Point::new(
                            bounds.x + area.local_rect.x,
                            bounds.y + area.local_rect.y,
                        ),
                        image: Arc::new(img),
                        source_language: area.source_language,
                        target_language: area.target_language,
                        use_hunspell: area.use_hunspell,
                    });
                }
            }
            Ok(NativeOverlayOutcome::Selected {
                regions,
                locked_areas: locked_out,
                snapshot,
            })
        } else {
            Ok(NativeOverlayOutcome::Cancelled {
                locked_areas: locked_out,
                snapshot,
            })
        }
    }
}

fn normalized_rect(p1: (i32, i32), p2: (i32, i32)) -> Rect {
    let x0 = p1.0.min(p2.0);
    let y0 = p1.1.min(p2.1);
    let x1 = p1.0.max(p2.0);
    let y1 = p1.1.max(p2.1);
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

fn rect_contains(r: Rect, x: i32, y: i32) -> bool {
    x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
}

unsafe fn paint_overlay(hwnd: HWND, st: &OverlayWindowState) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let dc = st.back_dc;

    // 1. Exact 1:1 frozen desktop image (zero dimming -> zero perceived flash!)
    BitBlt(
        dc,
        0,
        0,
        st.bounds.width,
        st.bounds.height,
        st.desktop_dc,
        0,
        0,
        SRCCOPY,
    );

    let font = GetStockObject(DEFAULT_GUI_FONT) as HFONT;
    let old_font = SelectObject(dc, font);
    let null_brush = GetStockObject(NULL_BRUSH);
    SetBkMode(dc, TRANSPARENT);

    // 2. Draw existing / locked selection rectangles
    let pen_red = CreatePen(PS_SOLID, 2, rgb(225, 45, 45));
    let pen_gold = CreatePen(PS_SOLID, 2, rgb(255, 190, 40));
    let label_bg = CreateSolidBrush(rgb(235, 235, 235));

    for area in &st.areas {
        let r = area.local_rect;
        let old_pen = SelectObject(dc, if area.locked { pen_gold } else { pen_red });
        let old_brush = SelectObject(dc, null_brush);
        Rectangle(dc, r.x, r.y, r.x + r.width, r.y + r.height);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);

        let tag = format!(
            "{}{} -> {}",
            if area.locked { "[LOCKED] " } else { "" },
            area.source_language,
            area.target_language
        );
        let mut tr = RECT {
            left: r.x,
            top: (r.y - 20).max(2),
            right: r.x + 170,
            bottom: (r.y - 2).max(20),
        };
        FillRect(dc, &tr, label_bg);
        SetTextColor(dc, rgb(15, 15, 15));
        let wide = to_wide(&tag);
        tr.left += 4;
        DrawTextW(dc, wide.as_ptr(), -1, &mut tr, DT_LEFT | DT_TOP | DT_NOPREFIX);
    }

    // 3. Draw active drag rectangle
    if st.dragging {
        let r = normalized_rect(st.drag_start, st.drag_curr);
        if r.width > 1 && r.height > 1 {
            let old_pen = SelectObject(dc, pen_red);
            let old_brush = SelectObject(dc, null_brush);
            Rectangle(dc, r.x, r.y, r.x + r.width, r.y + r.height);
            SelectObject(dc, old_pen);
            SelectObject(dc, old_brush);
        }
    }

    // 4. Draw help HUD (mirrors C++ CaptureAreaSelector::drawHelpRects, dodges cursor)
    let origin_x = (-st.bounds.x).max(0);
    let origin_y = (-st.bounds.y).max(0);
    let hud_w = 270;
    let hud_h = 84;
    let hud_x = if st.help_on_right {
        origin_x + st.primary_width - hud_w - 16
    } else {
        origin_x + 16
    };
    let hud_y = origin_y + 16;
    let hud_rect = RECT {
        left: hud_x,
        top: hud_y,
        right: hud_x + hud_w,
        bottom: hud_y + hud_h,
    };
    let hud_bg = CreateSolidBrush(rgb(230, 230, 230));
    let hud_border = CreatePen(PS_SOLID, 1, rgb(90, 90, 90));
    FillRect(dc, &hud_rect, hud_bg);
    let old_pen = SelectObject(dc, hud_border);
    let old_brush = SelectObject(dc, null_brush);
    Rectangle(dc, hud_rect.left, hud_rect.top, hud_rect.right, hud_rect.bottom);
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);

    SetTextColor(dc, rgb(15, 15, 15));
    let help = to_wide(
        "Drag: select region\n\
         Ctrl + Drag: keep selecting\n\
         Right-click area: lock / delete\n\
         Enter: process all  |  Esc / Right-click: cancel",
    );
    let mut text_rect = RECT {
        left: hud_rect.left + 8,
        top: hud_rect.top + 6,
        right: hud_rect.right - 8,
        bottom: hud_rect.bottom - 6,
    };
    DrawTextW(dc, help.as_ptr(), -1, &mut text_rect, DT_LEFT | DT_TOP | DT_NOPREFIX);

    DeleteObject(hud_bg);
    DeleteObject(hud_border);
    DeleteObject(pen_red);
    DeleteObject(pen_gold);
    DeleteObject(label_bg);
    SelectObject(dc, old_font);

    // Present double-buffered frame in a single atomic BitBlt
    BitBlt(hdc, 0, 0, st.bounds.width, st.bounds.height, dc, 0, 0, SRCCOPY);
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayWindowState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *ptr;

    match msg {
        WM_ERASEBKGND => 1, // Prevent Windows background clear flash
        WM_PAINT => {
            paint_overlay(hwnd, st);
            0
        }
        WM_SETCURSOR => {
            let (cx, cy) = st.cursor_pos;
            let over_area = st.areas.iter().any(|a| rect_contains(a.local_rect, cx, cy));
            let cur = LoadCursorW(null_mut(), if over_area { IDC_HAND } else { IDC_CROSS });
            SetCursor(cur);
            1
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE {
                st.selected_areas = None;
                DestroyWindow(hwnd);
                return 0;
            }
            if wparam == VK_RETURN {
                if !st.areas.is_empty() {
                    st.selected_areas = Some(st.areas.clone());
                }
                DestroyWindow(hwnd);
                return 0;
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = get_xy(lparam);
            let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
            if !ctrl {
                if let Some(area) = st
                    .areas
                    .iter()
                    .find(|a| rect_contains(a.local_rect, x, y))
                    .cloned()
                {
                    st.selected_areas = Some(vec![area]);
                    DestroyWindow(hwnd);
                    return 0;
                }
            }
            st.dragging = true;
            st.drag_start = (x, y);
            st.drag_curr = (x, y);
            SetCapture(hwnd);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = get_xy(lparam);
            st.cursor_pos = (x, y);

            // Dodge help box if cursor enters its corner
            let origin_x = (-st.bounds.x).max(0);
            let origin_y = (-st.bounds.y).max(0);
            let near_left = x >= origin_x && x <= origin_x + 300 && y >= origin_y && y <= origin_y + 120;
            let near_right = x >= origin_x + st.primary_width - 300
                && x <= origin_x + st.primary_width
                && y >= origin_y
                && y <= origin_y + 120;
            let mut changed = false;
            if near_left && !st.help_on_right {
                st.help_on_right = true;
                changed = true;
            } else if near_right && st.help_on_right {
                st.help_on_right = false;
                changed = true;
            }

            if st.dragging {
                st.drag_curr = (x, y);
                changed = true;
            }
            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            if !st.dragging {
                return 0;
            }
            st.dragging = false;
            ReleaseCapture();
            let (x, y) = get_xy(lparam);
            st.drag_curr = (x, y);
            let rect = normalized_rect(st.drag_start, st.drag_curr);
            if rect.width >= 6 && rect.height >= 6 {
                let area = NativeArea {
                    local_rect: rect,
                    source_language: st.default_source.clone(),
                    target_language: st.default_target.clone(),
                    use_hunspell: st.default_hunspell,
                    locked: false,
                };
                let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                if ctrl {
                    st.areas.push(area);
                    InvalidateRect(hwnd, null(), 0);
                } else {
                    st.selected_areas = Some(vec![area]);
                    DestroyWindow(hwnd);
                }
            } else {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_RBUTTONUP => {
            let (x, y) = get_xy(lparam);
            if let Some(idx) = st.areas.iter().position(|a| rect_contains(a.local_rect, x, y)) {
                let menu = CreatePopupMenu();
                let is_locked = st.areas[idx].locked;
                let s_proc = to_wide("Process this area");
                let s_lock = to_wide(if is_locked {
                    "Unlock area"
                } else {
                    "Lock area (Save)"
                });
                let s_del = to_wide("Delete area");
                let s_all = to_wide("Process all areas");
                let s_cancel = to_wide("Cancel");

                AppendMenuW(menu, MF_STRING, CMD_PROCESS_ONE, s_proc.as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_TOGGLE_LOCK, s_lock.as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_DELETE_ONE, s_del.as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, CMD_PROCESS_ALL, s_all.as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_CANCEL, s_cancel.as_ptr());

                let screen_x = st.bounds.x + x;
                let screen_y = st.bounds.y + y;
                let cmd = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    screen_x,
                    screen_y,
                    0,
                    hwnd,
                    null(),
                ) as usize;
                DestroyMenu(menu);

                match cmd {
                    CMD_PROCESS_ONE => {
                        st.selected_areas = Some(vec![st.areas[idx].clone()]);
                        DestroyWindow(hwnd);
                    }
                    CMD_TOGGLE_LOCK => {
                        st.areas[idx].locked = !st.areas[idx].locked;
                        InvalidateRect(hwnd, null(), 0);
                    }
                    CMD_DELETE_ONE => {
                        st.areas.remove(idx);
                        InvalidateRect(hwnd, null(), 0);
                    }
                    CMD_PROCESS_ALL => {
                        st.selected_areas = Some(st.areas.clone());
                        DestroyWindow(hwnd);
                    }
                    CMD_CANCEL => {
                        st.selected_areas = None;
                        DestroyWindow(hwnd);
                    }
                    _ => {}
                }
            } else {
                // Right-click on empty desktop cancels immediately
                st.selected_areas = None;
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
