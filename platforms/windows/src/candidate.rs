//! Windows 候选栏：仿输入法原生黑色圆角胶囊 + 绿色高亮首选项。

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Once;

use crate::com::{HWND, LPARAM, WPARAM};

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Size {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HWND,
    h_icon: HWND,
    h_cursor: HWND,
    hbr_background: HWND,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: HWND,
}

#[repr(C)]
pub(crate) struct PaintStruct {
    hdc: HWND,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    rc_bounds: Rect,
    h_update: HWND,
    f_erase_bk: i32,
    rgb_bk: u32,
}

const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_LBUTTONDOWN: u32 = 0x0201;

const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;

const TRANSPARENT: i32 = 1;
const DEFAULT_CHARSET: u32 = 1;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_PITCH_FF_SWISS: u32 = 0x20;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;

const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;

// COLORREF = 0x00BBGGRR
const BG_COLOR: u32 = 0x001E1E1E;
const GREEN_COLOR: u32 = 0x0060C107; // #07C160
const TEXT_WHITE: u32 = 0x00FFFFFF;
const TEXT_MUTED: u32 = 0x00C4C4C4;
const NUM_MUTED: u32 = 0x008A8A8A;

const PAD_X: i32 = 12;
const ITEM_H: i32 = 44;
const WIN_H: i32 = 52;
const ITEM_GAP: i32 = 6;
const MAX_SHOWN: usize = 10;

static REGISTER: Once = Once::new();
static ACTIVE_WINDOW: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
/// 由 TextService 注册的点击回调：unsafe extern "system" fn(usize)
pub(crate) static SELECT_CALLBACK: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lp_wc: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        hwnd_parent: HWND,
        h_menu: HWND,
        h_instance: HWND,
        lp_param: *mut c_void,
    ) -> HWND;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn SetWindowPos(
        hwnd: HWND,
        hwnd_insert_after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn SetWindowRgn(hwnd: HWND, h_rgn: HWND, b_redraw: i32) -> i32;
    fn BeginPaint(hwnd: HWND, lp_paint: *mut PaintStruct) -> HWND;
    fn EndPaint(hwnd: HWND, lp_paint: *const PaintStruct) -> i32;
    fn GetClientRect(hwnd: HWND, lp_rect: *mut Rect) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(cr_color: u32) -> HWND;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HWND;
    fn SelectObject(hdc: HWND, hgdiobj: HWND) -> HWND;
    fn DeleteObject(h_object: HWND) -> i32;
    fn RoundRect(hdc: HWND, left: i32, top: i32, right: i32, bottom: i32, w: i32, h: i32) -> i32;
    fn SetBkMode(hdc: HWND, mode: i32) -> i32;
    fn SetTextColor(hdc: HWND, cr_color: u32) -> u32;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        n_escapement: i32,
        n_orientation: i32,
        fn_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        fdw_char_set: u32,
        fdw_out_precision: u32,
        fdw_clip_precision: u32,
        fdw_quality: u32,
        fdw_pitch_and_family: u32,
        lpsz_face: *const u16,
    ) -> HWND;
    fn GetTextExtentPoint32W(
        hdc: HWND,
        lp_string: *const u16,
        c_string: i32,
        lp_size: *mut Size,
    ) -> i32;
    fn TextOutW(hdc: HWND, x: i32, y: i32, lp_string: *const u16, c_string: i32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn loword(v: LPARAM) -> i32 {
    (v & 0xFFFF) as i16 as i32
}

fn hiword(v: LPARAM) -> i32 {
    ((v >> 16) & 0xFFFF) as i16 as i32
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let win = ACTIVE_WINDOW.load(Ordering::Acquire) as *const CandidateWindow;
            if !win.is_null() {
                (*win).paint(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let win = ACTIVE_WINDOW.load(Ordering::Acquire) as *const CandidateWindow;
            if !win.is_null() {
                let x = loword(lparam);
                let y = hiword(lparam);
                if let Some(index) = (*win).hit_test(x, y) {
                    let cb = SELECT_CALLBACK.load(Ordering::Acquire);
                    if !cb.is_null() {
                        let f: unsafe extern "system" fn(usize) = std::mem::transmute(cb);
                        f(index);
                    }
                }
            }
            0
        }
        WM_DESTROY => {
            ACTIVE_WINDOW.store(ptr::null_mut(), Ordering::Release);
            0
        }
        crate::tray::WM_TRAY => {
            crate::tray::handle_message(hwnd, msg, lparam as i32);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[link(name = "user32")]
extern "system" {
    fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> isize;
}

pub struct CandidateWindow {
    hwnd: HWND,
    candidates: Vec<String>,
    item_rects: Vec<Rect>,
}

impl CandidateWindow {
    pub fn new() -> Self {
        Self {
            hwnd: ptr::null_mut(),
            candidates: Vec::new(),
            item_rects: Vec::new(),
        }
    }

    fn ensure_window(&mut self) -> bool {
        if !self.hwnd.is_null() {
            return true;
        }
        REGISTER.call_once(|| {
            let class_name = wide("ShurufaCandidateClass");
            let wc = WndClassExW {
                cb_size: std::mem::size_of::<WndClassExW>() as u32,
                style: 0,
                lpfn_wnd_proc: Some(wnd_proc),
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: ptr::null_mut(),
                h_icon: ptr::null_mut(),
                h_cursor: ptr::null_mut(),
                hbr_background: ptr::null_mut(),
                lpsz_menu_name: ptr::null(),
                lpsz_class_name: class_name.as_ptr(),
                h_icon_sm: ptr::null_mut(),
            };
            unsafe {
                RegisterClassExW(&wc);
            }
        });
        let class_name = wide("ShurufaCandidateClass");
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                ptr::null(),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                200,
                WIN_H,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if hwnd.is_null() {
            return false;
        }
        self.hwnd = hwnd;
        ACTIVE_WINDOW.store(self as *mut Self as *mut c_void, Ordering::Release);
        true
    }

    /// 确保窗口存在并显示任务栏状态图标。
    pub fn show_tray(&mut self) {
        if self.ensure_window() {
            crate::tray::install(self.hwnd);
        }
    }

    /// 更新候选并定位到输入光标附近。
    pub fn update(&mut self, candidates: &[String], anchor: Rect) {
        self.candidates = candidates.iter().take(MAX_SHOWN).cloned().collect();
        if self.candidates.is_empty() {
            self.hide();
            return;
        }
        if !self.ensure_window() {
            return;
        }

        let hdc = unsafe { crate::candidate::GetDC(self.hwnd) };
        let font = unsafe {
            CreateFontW(
                -20,
                0,
                0,
                0,
                FW_MEDIUM,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                0,
                0,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH_FF_SWISS,
                wide("Microsoft YaHei UI").as_ptr(),
            )
        };
        let old_font = unsafe { SelectObject(hdc, font) };

        let mut x = PAD_X;
        self.item_rects.clear();
        for (i, cand) in self.candidates.iter().enumerate() {
            let label = format!("{} {}", i + 1, cand);
            let text = wide(&label);
            let mut size = Size { cx: 0, cy: 0 };
            unsafe {
                GetTextExtentPoint32W(hdc, text.as_ptr(), (text.len() - 1) as i32, &mut size);
            }
            let item_w = size.cx + 24;
            self.item_rects.push(Rect {
                left: x,
                top: 4,
                right: x + item_w,
                bottom: 4 + ITEM_H,
            });
            x += item_w + ITEM_GAP;
        }
        let win_w = x - ITEM_GAP + PAD_X;

        unsafe {
            SelectObject(hdc, old_font);
            DeleteObject(font);
            ReleaseDC(ptr::null_mut(), hdc);
        }

        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let mut left = anchor.left;
        let mut top = anchor.bottom + 6;
        if left < 0 {
            left = 0;
        }
        if top < 0 {
            top = 0;
        }
        if left + win_w > screen_w {
            left = (screen_w - win_w).max(0);
        }
        if top + WIN_H > screen_h {
            top = (anchor.top - WIN_H - 6).max(0);
        }

        unsafe {
            SetWindowPos(
                self.hwnd,
                -1isize as HWND,
                left,
                top,
                win_w,
                WIN_H,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let rgn = CreateRoundRectRgn(0, 0, win_w, WIN_H, 14, 14);
            SetWindowRgn(self.hwnd, rgn, 1);
            InvalidateRect(self.hwnd, ptr::null(), 1);
        }
    }

    pub fn hide(&mut self) {
        self.candidates.clear();
        self.item_rects.clear();
        if !self.hwnd.is_null() {
            unsafe { ShowWindow(self.hwnd, 0) };
        }
    }

    pub fn destroy(&mut self) {
        self.hide();
        ACTIVE_WINDOW.store(ptr::null_mut(), Ordering::Release);
        if !self.hwnd.is_null() {
            unsafe {
                DestroyWindow(self.hwnd);
            }
            self.hwnd = ptr::null_mut();
        }
    }

    fn hit_test(&self, x: i32, y: i32) -> Option<usize> {
        self.item_rects.iter().position(|r| {
            x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
        })
    }

    unsafe fn paint(&self, hwnd: HWND) {
        let mut ps = PaintStruct {
            hdc: ptr::null_mut(),
            f_erase: 0,
            rc_paint: Rect::default(),
            f_restore: 0,
            f_inc_update: 0,
            rc_bounds: Rect::default(),
            h_update: ptr::null_mut(),
            f_erase_bk: 0,
            rgb_bk: 0,
        };
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_null() {
            return;
        }
        let mut rc = Rect::default();
        GetClientRect(hwnd, &mut rc);

        let bg_brush = CreateSolidBrush(BG_COLOR);
        let old_brush = SelectObject(hdc, bg_brush);
        RoundRect(hdc, 0, 0, rc.right, rc.bottom, 14, 14);
        SelectObject(hdc, old_brush);
        DeleteObject(bg_brush);

        let font = CreateFontW(
            -20,
            0,
            0,
            0,
            FW_SEMIBOLD,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH_FF_SWISS,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let old_font = SelectObject(hdc, font);
        SetBkMode(hdc, TRANSPARENT);

        for (i, cand) in self.candidates.iter().enumerate() {
            let Some(r) = self.item_rects.get(i) else { break };
            let pad = 12;
            if i == 0 {
                let green = CreateSolidBrush(GREEN_COLOR);
                let old = SelectObject(hdc, green);
                RoundRect(hdc, r.left, r.top, r.right, r.bottom, 10, 10);
                SelectObject(hdc, old);
                DeleteObject(green);
            }
            let num = format!("{}", i + 1);
            let num_wide = wide(&num);
            SetTextColor(hdc, if i == 0 { TEXT_WHITE } else { NUM_MUTED });
            TextOutW(hdc, r.left + pad, 12, num_wide.as_ptr(), (num_wide.len() - 1) as i32);

            let mut num_size = Size { cx: 0, cy: 0 };
            GetTextExtentPoint32W(
                hdc,
                num_wide.as_ptr(),
                (num_wide.len() - 1) as i32,
                &mut num_size,
            );
            let word_wide = wide(cand);
            SetTextColor(hdc, if i == 0 { TEXT_WHITE } else { TEXT_MUTED });
            TextOutW(
                hdc,
                r.left + pad + num_size.cx + 8,
                12,
                word_wide.as_ptr(),
                (word_wide.len() - 1) as i32,
            );
        }

        SelectObject(hdc, old_font);
        DeleteObject(font);
        EndPaint(hwnd, &ps);
    }
}

impl Default for CandidateWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for CandidateWindow {
    fn drop(&mut self) {
        self.destroy();
    }
}

#[link(name = "user32")]
extern "system" {
    fn GetDC(hwnd: HWND) -> HWND;
    fn ReleaseDC(hwnd: HWND, hdc: HWND) -> i32;
    fn InvalidateRect(hwnd: HWND, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> i32;
}
