//! Windows 候选栏：三种可切换样式（现代胶囊 / 经典白底 / 简约），跟随输入光标。

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicIsize, AtomicPtr, Ordering};
use std::sync::Once;

use shurufa_core::config::UiStyle;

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
const C_DARK: u32 = 0x001E1E1E;
const C_GREEN: u32 = 0x0060C107; // #07C160
const C_WHITE: u32 = 0x00FFFFFF;
const C_TEXT_MUTED: u32 = 0x00C4C4C4;
const C_NUM_MUTED: u32 = 0x008A8A8A;
const C_LIGHT: u32 = 0x00FAFAFA;
const C_BORDER: u32 = 0x00D4CDD0; // #D0CDD4
const C_BLUE: u32 = 0x00D47800; // #0078D4
const C_RED: u32 = 0x000000C0; // #C00000
const C_GRAY_TEXT: u32 = 0x00555555;
const C_FAINT: u32 = 0x00A0A0A0;

const PAD_X: i32 = 12;
const ITEM_GAP: i32 = 6;
const MAX_SHOWN: usize = 10;
const ARROW_W: i32 = 30;

// 现代胶囊样式：外框圆角 = 窗高/2，内边距、项间距、上下边距统一为 6，
// 每个候选项自身也是胶囊（圆角 = 项高/2）。
const MODERN_PAD: i32 = 6;
const MODERN_GAP: i32 = 6;
const MODERN_ITEM_H: i32 = 36;
const MODERN_WIN_H: i32 = 48;
const MODERN_RADIUS: i32 = 24;
const MODERN_ITEM_SIDE: i32 = 14;
const NUM_GAP: i32 = 6;

const DT_VCENTER: u32 = 0x0000_0004;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_NOPREFIX: u32 = 0x0000_0800;

/// 点击回调的特殊值：上一页 / 下一页。
pub const CLICK_PREV_PAGE: usize = usize::MAX;
pub const CLICK_NEXT_PAGE: usize = usize::MAX - 1;

static REGISTER: Once = Once::new();
static ACTIVE_WINDOW: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
/// 由 TextService 注册的点击回调：unsafe extern "system" fn(usize)
pub(crate) static SELECT_CALLBACK: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

// 进程内复用的 GDI 字体，避免每次按键创建/销毁 HFONT。
static FONT_BOLD: AtomicIsize = AtomicIsize::new(0);
static FONT_NORMAL: AtomicIsize = AtomicIsize::new(0);
static FONT_SMALL: AtomicIsize = AtomicIsize::new(0);

fn cached_font(slot: &'static AtomicIsize, size: i32, weight: i32) -> HWND {
    let cached = slot.load(Ordering::Acquire);
    if cached != 0 {
        return cached as HWND;
    }
    let h = unsafe {
        CreateFontW(
            -size, 0, 0, 0, weight, 0, 0, 0,
            DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, DEFAULT_PITCH_FF_SWISS,
            wide("Microsoft YaHei UI").as_ptr(),
        )
    };
    slot.store(h as isize, Ordering::Release);
    h
}

fn main_font(style: UiStyle) -> HWND {
    match style {
        UiStyle::Modern => cached_font(&FONT_BOLD, 20, FW_SEMIBOLD),
        _ => cached_font(&FONT_NORMAL, 18, FW_MEDIUM),
    }
}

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
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn DrawTextW(
        hdc: HWND,
        lpch_text: *const u16,
        cch_text: i32,
        lprc: *mut Rect,
        format: u32,
    ) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(cr_color: u32) -> HWND;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HWND;
    fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> HWND;
    fn SelectObject(hdc: HWND, hgdiobj: HWND) -> HWND;
    fn DeleteObject(h_object: HWND) -> i32;
    fn RoundRect(hdc: HWND, left: i32, top: i32, right: i32, bottom: i32, w: i32, h: i32) -> i32;
    fn Rectangle(hdc: HWND, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn CreatePen(style: i32, width: i32, color: u32) -> HWND;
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
    crate::guard(0, || unsafe { wnd_proc_inner(hwnd, msg, wparam, lparam) })
}

unsafe fn wnd_proc_inner(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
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

/// 各样式的几何参数：(候选行高, 窗口高, 圆角半径, 上行编码区高度)
fn metrics(style: UiStyle) -> (i32, i32, i32, i32) {
    match style {
        UiStyle::Modern => (MODERN_ITEM_H, MODERN_WIN_H, MODERN_RADIUS, 0),
        UiStyle::Classic => (32, 70, 0, 30),
        UiStyle::Minimal => (32, 40, 6, 0),
    }
}

pub struct CandidateWindow {
    hwnd: HWND,
    candidates: Vec<String>,
    item_rects: Vec<Rect>,
    style: UiStyle,
    preedit: String,
    page: usize,
    page_count: usize,
    win_w: i32,
    win_h: i32,
}

impl CandidateWindow {
    pub fn new() -> Self {
        Self {
            hwnd: ptr::null_mut(),
            candidates: Vec::new(),
            item_rects: Vec::new(),
            style: UiStyle::Modern,
            preedit: String::new(),
            page: 0,
            page_count: 1,
            win_w: 200,
            win_h: 52,
        }
    }

    pub fn set_style(&mut self, style: UiStyle) {
        if self.style != style && !self.hwnd.is_null() {
            self.style = style;
            let (_, h, radius, _) = metrics(style);
            unsafe {
                let rgn = if radius > 0 {
                    CreateRoundRectRgn(0, 0, self.win_w, h, radius * 2, radius * 2)
                } else {
                    CreateRectRgn(0, 0, self.win_w, h)
                };
                SetWindowRgn(self.hwnd, rgn, 1);
                InvalidateRect(self.hwnd, ptr::null(), 1);
            }
        } else {
            self.style = style;
        }
    }

    pub fn style(&self) -> UiStyle {
        self.style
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
                self.win_h,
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
    pub fn update(
        &mut self,
        candidates: &[String],
        preedit: &str,
        anchor: Rect,
        page: usize,
        page_count: usize,
    ) {
        self.candidates = candidates.iter().take(MAX_SHOWN).cloned().collect();
        self.preedit = preedit.to_string();
        self.page = page;
        self.page_count = page_count;
        if self.candidates.is_empty() {
            self.hide();
            return;
        }
        if !self.ensure_window() {
            return;
        }

        let (item_h, win_h, radius, header_h) = metrics(self.style);
        let hdc = unsafe { GetDC(self.hwnd) };
        if hdc.is_null() {
            return;
        }
        let font = main_font(self.style);
        let old_font = unsafe { SelectObject(hdc, font) };

        self.item_rects.clear();
        let win_w;
        if self.style == UiStyle::Modern {
            // 现代胶囊：左右内边距 = 项间距 = 上下边距 = MODERN_PAD。
            let mut x = MODERN_PAD;
            let top = (win_h - item_h) / 2;
            for (i, cand) in self.candidates.iter().enumerate() {
                let num = wide(&format!("{}", i + 1));
                let word = wide(cand);
                let mut nsize = Size { cx: 0, cy: 0 };
                let mut wsize = Size { cx: 0, cy: 0 };
                unsafe {
                    GetTextExtentPoint32W(hdc, num.as_ptr(), (num.len() - 1) as i32, &mut nsize);
                    GetTextExtentPoint32W(hdc, word.as_ptr(), (word.len() - 1) as i32, &mut wsize);
                }
                let item_w = MODERN_ITEM_SIDE * 2 + nsize.cx + NUM_GAP + wsize.cx;
                self.item_rects.push(Rect {
                    left: x,
                    top,
                    right: x + item_w,
                    bottom: top + item_h,
                });
                x += item_w + MODERN_GAP;
            }
            win_w = x - MODERN_GAP + MODERN_PAD;
        } else {
            let mut x = PAD_X;
            for (i, cand) in self.candidates.iter().enumerate() {
                let label = match self.style {
                    UiStyle::Classic => format!("{}. {}", i + 1, cand),
                    _ => format!("{} {}", i + 1, cand),
                };
                let text = wide(&label);
                let mut size = Size { cx: 0, cy: 0 };
                unsafe {
                    GetTextExtentPoint32W(hdc, text.as_ptr(), (text.len() - 1) as i32, &mut size);
                }
                let item_w = size.cx + 12;
                self.item_rects.push(Rect {
                    left: x,
                    top: header_h + (win_h - header_h - item_h) / 2,
                    right: x + item_w,
                    bottom: header_h + (win_h - header_h - item_h) / 2 + item_h,
                });
                x += item_w + ITEM_GAP;
            }
            let arrows = if self.style == UiStyle::Classic && self.page_count > 1 {
                ARROW_W * 2
            } else {
                0
            };
            win_w = x - ITEM_GAP + PAD_X + arrows;
        }
        self.win_w = win_w;
        self.win_h = win_h;

        unsafe {
            SelectObject(hdc, old_font);
            ReleaseDC(ptr::null_mut(), hdc);
        }

        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        // 光标矩形取不到时退回鼠标位置，绝不落到屏幕左上角。
        let a = if anchor.left == 0 && anchor.top == 0 && anchor.right == 0 && anchor.bottom == 0 {
            let mut pt = Point { x: 0, y: 0 };
            unsafe { GetCursorPos(&mut pt) };
            Rect { left: pt.x, top: pt.y, right: pt.x, bottom: pt.y + 20 }
        } else {
            anchor
        };
        let mut left = a.left;
        let mut top = a.bottom + 6;
        if left < 0 {
            left = 0;
        }
        if top < 0 {
            top = 0;
        }
        if left + win_w > screen_w {
            left = (screen_w - win_w).max(0);
        }
        if top + win_h > screen_h {
            top = (a.top - win_h - 6).max(0);
        }

        unsafe {
            SetWindowPos(
                self.hwnd,
                -1isize as HWND,
                left,
                top,
                win_w,
                win_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let rgn = if radius > 0 {
                CreateRoundRectRgn(0, 0, win_w, win_h, radius * 2, radius * 2)
            } else {
                CreateRectRgn(0, 0, win_w, win_h)
            };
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
        if self.style == UiStyle::Classic && self.page_count > 1 {
            let (_, win_h, _, header_h) = metrics(self.style);
            if y >= header_h && y <= win_h {
                let arrows_right = self.win_w - PAD_X;
                let next_left = arrows_right - ARROW_W;
                let prev_left = next_left - ARROW_W;
                if x >= prev_left && x < next_left {
                    return Some(CLICK_PREV_PAGE);
                }
                if x >= next_left && x < arrows_right {
                    return Some(CLICK_NEXT_PAGE);
                }
            }
        }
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
        SetBkMode(hdc, TRANSPARENT);
        let font = main_font(self.style);
        let old_font = SelectObject(hdc, font);

        match self.style {
            UiStyle::Modern => self.paint_modern(hdc, &rc),
            UiStyle::Classic => self.paint_classic(hdc, &rc),
            UiStyle::Minimal => self.paint_minimal(hdc, &rc),
        }

        SelectObject(hdc, old_font);
        EndPaint(hwnd, &ps);
    }

    unsafe fn paint_modern(&self, hdc: HWND, rc: &Rect) {
        let bg = CreateSolidBrush(C_DARK);
        let old = SelectObject(hdc, bg);
        RoundRect(hdc, 0, 0, rc.right, rc.bottom, rc.bottom, rc.bottom);
        SelectObject(hdc, old);
        DeleteObject(bg);

        for (i, cand) in self.candidates.iter().enumerate() {
            let Some(r) = self.item_rects.get(i) else { break };
            let item_h = r.bottom - r.top;
            if i == 0 {
                let green = CreateSolidBrush(C_GREEN);
                let old = SelectObject(hdc, green);
                // 选中项独立成胶囊，圆角直径 = 项高。
                RoundRect(hdc, r.left, r.top, r.right, r.bottom, item_h, item_h);
                SelectObject(hdc, old);
                DeleteObject(green);
            }
            let num = wide(&format!("{}", i + 1));
            let word = wide(cand);
            let mut nsize = Size { cx: 0, cy: 0 };
            let mut wsize = Size { cx: 0, cy: 0 };
            GetTextExtentPoint32W(hdc, num.as_ptr(), (num.len() - 1) as i32, &mut nsize);
            GetTextExtentPoint32W(hdc, word.as_ptr(), (word.len() - 1) as i32, &mut wsize);
            // 数字与词整体在胶囊内水平居中、垂直居中。
            let total = nsize.cx + NUM_GAP + wsize.cx;
            let text_left = r.left + (r.right - r.left - total) / 2;
            SetTextColor(hdc, if i == 0 { C_WHITE } else { C_NUM_MUTED });
            let mut nr = Rect {
                left: text_left,
                top: r.top,
                right: text_left + nsize.cx + 2,
                bottom: r.bottom,
            };
            DrawTextW(
                hdc,
                num.as_ptr(),
                (num.len() - 1) as i32,
                &mut nr,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SetTextColor(hdc, if i == 0 { C_WHITE } else { C_TEXT_MUTED });
            let word_left = text_left + nsize.cx + NUM_GAP;
            let mut wr = Rect {
                left: word_left,
                top: r.top,
                right: word_left + wsize.cx + 2,
                bottom: r.bottom,
            };
            DrawTextW(
                hdc,
                word.as_ptr(),
                (word.len() - 1) as i32,
                &mut wr,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
    }

    unsafe fn paint_classic(&self, hdc: HWND, rc: &Rect) {
        let bg = CreateSolidBrush(C_WHITE);
        let old = SelectObject(hdc, bg);
        Rectangle(hdc, 0, 0, rc.right, rc.bottom);
        SelectObject(hdc, old);
        DeleteObject(bg);
        let pen = CreatePen(0, 1, C_BORDER);
        let old_pen = SelectObject(hdc, pen);
        let null_brush = SelectObject(hdc, GetStockObject(5)); // NULL_BRUSH
        Rectangle(hdc, 0, 0, rc.right - 1, rc.bottom - 1);
        SelectObject(hdc, null_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(pen);

        // 上行：蓝色拼音编码
        let small = cached_font(&FONT_SMALL, 15, FW_MEDIUM);
        let old_font = SelectObject(hdc, small);
        SetTextColor(hdc, C_BLUE);
        let code = wide(&self.preedit);
        TextOutW(hdc, PAD_X, 5, code.as_ptr(), (code.len() - 1) as i32);
        SelectObject(hdc, old_font);

        for (i, cand) in self.candidates.iter().enumerate() {
            let Some(r) = self.item_rects.get(i) else { break };
            SetTextColor(hdc, if i == 0 { C_RED } else { C_BLUE });
            let label = wide(&format!("{}. {}", i + 1, cand));
            TextOutW(hdc, r.left + 6, r.top + 6, label.as_ptr(), (label.len() - 1) as i32);
        }
        if self.page_count > 1 {
            SetTextColor(hdc, if self.page > 0 { C_BLUE } else { C_FAINT });
            let prev = wide("‹");
            let next = wide("›");
            let next_x = rc.right - PAD_X - ARROW_W;
            TextOutW(hdc, next_x - ARROW_W, 36, prev.as_ptr(), 1);
            SetTextColor(hdc, if self.page + 1 < self.page_count { C_BLUE } else { C_FAINT });
            TextOutW(hdc, next_x, 36, next.as_ptr(), 1);
        }
    }

    unsafe fn paint_minimal(&self, hdc: HWND, rc: &Rect) {
        let bg = CreateSolidBrush(C_LIGHT);
        let old = SelectObject(hdc, bg);
        RoundRect(hdc, 0, 0, rc.right, rc.bottom, 12, 12);
        SelectObject(hdc, old);
        DeleteObject(bg);
        let pen = CreatePen(0, 1, 0x00EDEDED);
        let old_pen = SelectObject(hdc, pen);
        let null_brush = SelectObject(hdc, GetStockObject(5));
        RoundRect(hdc, 0, 0, rc.right - 1, rc.bottom - 1, 12, 12);
        SelectObject(hdc, null_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(pen);

        for (i, cand) in self.candidates.iter().enumerate() {
            let Some(r) = self.item_rects.get(i) else { break };
            SetTextColor(hdc, if i == 0 { C_BLUE } else { C_GRAY_TEXT });
            let label = wide(&format!("{} {}", i + 1, cand));
            TextOutW(hdc, r.left + 6, r.top + 6, label.as_ptr(), (label.len() - 1) as i32);
        }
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

#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(index: i32) -> HWND;
}
