//! 常驻输入法状态条：白色方角面板 + 蓝色图标按钮，置顶显示、可拖动。
//!
//! 依附于 TSF 宿主进程内的窗口，不启动额外进程；与托盘图标共用一套命令。
//! 按钮依次为：中 / 英切换、中文标点开关、打开本地词库目录、关于。

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};
use std::sync::Once;

use crate::candidate::{PaintStruct, Rect};
use crate::com::{HWND, LPARAM, WPARAM};
use crate::tray::{CMD_OPEN_DICT, CMD_PUNCT, CMD_SETTINGS, CMD_TOGGLE};

const BAR_W: i32 = 178;
const BAR_H: i32 = 36;
const BTN_W: i32 = 40;
const BTN_H: i32 = 30;
const PAD: i32 = 3;
const BTN_STEP: i32 = BTN_W + PAD;
const BTN_COUNT: i32 = 4;

const C_WHITE: u32 = 0x00FF_FFFF;
const C_BLUE: u32 = 0x00D4_7800; // #0078D4
const C_HOVER: u32 = 0x00FC_F6EF; // #EFF6FC
const C_BORDER: u32 = 0x00DE_D7D0; // #D0D7DE

const WM_ERASEBKGND: u32 = 0x0014;
const WM_PAINT: u32 = 0x000F;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_DESTROY: u32 = 0x0002;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;

static BAR_HWND: AtomicIsize = AtomicIsize::new(0);
static HOVER: AtomicI32 = AtomicI32::new(-1);
static PRESSED: AtomicI32 = AtomicI32::new(-1);
static DRAGGING: AtomicBool = AtomicBool::new(false);
static DRAG_DX: AtomicI32 = AtomicI32::new(0);
static DRAG_DY: AtomicI32 = AtomicI32::new(0);
static CN_PUNCT: AtomicBool = AtomicBool::new(true);
static REGISTER: Once = Once::new();

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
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

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(wc: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HWND,
        instance: HWND,
        param: *mut c_void,
    ) -> HWND;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> isize;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn BeginPaint(hwnd: HWND, lp_paint: *mut PaintStruct) -> HWND;
    fn EndPaint(hwnd: HWND, lp_paint: *const PaintStruct) -> i32;
    fn InvalidateRect(hwnd: HWND, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn SetWindowPos(
        hwnd: HWND,
        after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    fn GetWindowRect(hwnd: HWND, rect: *mut Rect) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> HWND;
    fn SelectObject(hdc: HWND, obj: HWND) -> HWND;
    fn DeleteObject(obj: HWND) -> i32;
    fn FillRect(hdc: HWND, rect: *const Rect, brush: HWND) -> i32;
    fn SetBkMode(hdc: HWND, mode: i32) -> i32;
    fn SetTextColor(hdc: HWND, color: u32) -> u32;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        char_set: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> HWND;
    fn TextOutW(hdc: HWND, x: i32, y: i32, text: *const u16, len: i32) -> i32;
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

fn hit_test(x: i32, y: i32) -> i32 {
    if y < PAD || y >= PAD + BTN_H || x < PAD {
        return -1;
    }
    let rel = x - PAD;
    let i = rel / BTN_STEP;
    if i < 0 || i >= BTN_COUNT || rel % BTN_STEP >= BTN_W {
        return -1;
    }
    i
}

fn btn_rect(i: i32) -> Rect {
    Rect {
        left: PAD + i * BTN_STEP,
        top: PAD,
        right: PAD + i * BTN_STEP + BTN_W,
        bottom: PAD + BTN_H,
    }
}

fn label(i: i32) -> &'static str {
    match i {
        0 => {
            if crate::tray::is_english() {
                "A"
            } else {
                "中"
            }
        }
        1 => {
            if is_cn_punct() {
                "，"
            } else {
                "."
            }
        }
        2 => "词",
        3 => "设",
        _ => "",
    }
}

fn command(i: i32) -> u32 {
    match i {
        0 => CMD_TOGGLE,
        1 => CMD_PUNCT,
        2 => CMD_OPEN_DICT,
        3 => CMD_SETTINGS,
        _ => 0,
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PaintStruct = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc.is_null() {
        return;
    }
    let white = CreateSolidBrush(C_WHITE);
    let border = CreateSolidBrush(C_BORDER);
    let hover = CreateSolidBrush(C_HOVER);

    // 白色面板 + 1px 灰色边框（方角，R=0）
    let full = Rect { left: 0, top: 0, right: BAR_W, bottom: BAR_H };
    FillRect(hdc, &full, border);
    let inner = Rect { left: 1, top: 1, right: BAR_W - 1, bottom: BAR_H - 1 };
    FillRect(hdc, &inner, white);

    let hovered = HOVER.load(Ordering::Acquire);
    let pressed = PRESSED.load(Ordering::Acquire);
    for i in 0..BTN_COUNT {
        if i == hovered || i == pressed {
            FillRect(hdc, &btn_rect(i), hover);
        }
        // 分隔细线
        if i > 0 {
            let sep = Rect {
                left: PAD + i * BTN_STEP - 2,
                top: PAD + 5,
                right: PAD + i * BTN_STEP - 1,
                bottom: PAD + BTN_H - 5,
            };
            FillRect(hdc, &sep, border);
        }
    }

    let font = CreateFontW(-16, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Microsoft YaHei UI").as_ptr());
    let old_font = SelectObject(hdc, font);
    SetBkMode(hdc, 1); // TRANSPARENT
    SetTextColor(hdc, C_BLUE);
    for i in 0..BTN_COUNT {
        let text = wide(label(i));
        TextOutW(
            hdc,
            PAD + i * BTN_STEP + 12,
            PAD + 5,
            text.as_ptr(),
            (text.len() - 1) as i32,
        );
    }
    SelectObject(hdc, old_font);
    DeleteObject(font);
    DeleteObject(hover);
    DeleteObject(border);
    DeleteObject(white);
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    crate::guard(0, || unsafe { wnd_proc_inner(hwnd, msg, wparam, lparam) })
}

unsafe fn wnd_proc_inner(hwnd: HWND, msg: u32, _wparam: WPARAM, lparam: LPARAM) -> isize {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            let i = hit_test(loword(lparam), hiword(lparam));
            PRESSED.store(i, Ordering::Release);
            if i < 0 {
                // 空白处按下：开始拖动
                let mut pos = Point { x: 0, y: 0 };
                let mut rect = Rect { left: 0, top: 0, right: 0, bottom: 0 };
                GetCursorPos(&mut pos);
                GetWindowRect(hwnd, &mut rect);
                DRAG_DX.store(pos.x - rect.left, Ordering::Release);
                DRAG_DY.store(pos.y - rect.top, Ordering::Release);
                DRAGGING.store(true, Ordering::Release);
                SetCapture(hwnd);
            }
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_MOUSEMOVE => {
            let x = loword(lparam);
            let y = hiword(lparam);
            if DRAGGING.load(Ordering::Acquire) {
                let mut pos = Point { x: 0, y: 0 };
                GetCursorPos(&mut pos);
                SetWindowPos(
                    hwnd,
                    ptr::null_mut(),
                    pos.x - DRAG_DX.load(Ordering::Acquire),
                    pos.y - DRAG_DY.load(Ordering::Acquire),
                    0,
                    0,
                    SWP_NOZORDER | SWP_NOACTIVATE | 0x0001, // SWP_NOSIZE
                );
                return 0;
            }
            let i = hit_test(x, y);
            if HOVER.swap(i, Ordering::AcqRel) != i {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let i = hit_test(loword(lparam), hiword(lparam));
            let pressed = PRESSED.swap(-1, Ordering::AcqRel);
            if DRAGGING.swap(false, Ordering::AcqRel) {
                ReleaseCapture();
            }
            if i >= 0 && i == pressed {
                crate::tsf::on_tray_action(command(i));
            }
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_DESTROY => {
            BAR_HWND.store(0, Ordering::Release);
            HOVER.store(-1, Ordering::Release);
            PRESSED.store(-1, Ordering::Release);
            DRAGGING.store(false, Ordering::Release);
            0
        }
        _ => DefWindowProcW(hwnd, msg, _wparam, lparam),
    }
}

/// 创建并显示状态条（重复调用只会刷新，不重复建窗）。
pub fn show() {
    if !get_hwnd().is_null() {
        refresh();
        return;
    }
    REGISTER.call_once(|| {
        let class_name = wide("ShurufaStatusBarClass");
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
    let class_name = wide("ShurufaStatusBarClass");
    let cx = unsafe { GetSystemMetrics(0) }; // SM_CXSCREEN
    let cy = unsafe { GetSystemMetrics(1) }; // SM_CYSCREEN
    let x = (cx - BAR_W - 12).max(0);
    let y = (cy - BAR_H - 56).max(0); // 任务栏上方
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            ptr::null(),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            BAR_W,
            BAR_H,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        )
    };
    if !hwnd.is_null() {
        BAR_HWND.store(hwnd as isize, Ordering::Release);
    }
}

/// 销毁状态条。
pub fn hide() {
    let hwnd = BAR_HWND.swap(0, Ordering::AcqRel) as HWND;
    if !hwnd.is_null() {
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}

/// 状态改变后重绘图标文字。
pub fn refresh() {
    let hwnd = get_hwnd();
    if !hwnd.is_null() {
        unsafe {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
}

fn get_hwnd() -> HWND {
    BAR_HWND.load(Ordering::Acquire) as HWND
}

/// 是否使用中文标点（全角）。
pub fn is_cn_punct() -> bool {
    CN_PUNCT.load(Ordering::Acquire)
}

/// 切换中英文标点并重绘状态条。
pub fn set_cn_punct(on: bool) {
    CN_PUNCT.store(on, Ordering::Release);
    refresh();
}
