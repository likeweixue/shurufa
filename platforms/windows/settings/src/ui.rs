//! 输入法设置中心：白色扁平面板 + 灰色表头菜单（选中项白色），与安卓端一致的简洁风格。

use std::path::PathBuf;
use std::ptr;

use shurufa_core::config::{Config, PinyinScheme, UiStyle};

use crate::win::{self, Rect};

const W: i32 = 760;
const H: i32 = 520;
const MENU_H: i32 = 44;
const CS_DROPSHADOW: u32 = 0x0002_0000;

// COLORREF = 0x00BBGGRR
const C_WHITE: u32 = 0x00FF_FFFF;
const C_MENU: u32 = 0x00F7F5F4; // #F4F5F7
const C_TEXT: u32 = 0x0024_2120; // #202124
const C_MUTED: u32 = 0x0098_8F8A; // #8A8F98
const C_BLUE: u32 = 0x00D4_7800; // #0078D4
const C_BLUE_LIGHT: u32 = 0x00FC_F6EF; // #EFF6FC
const C_BORDER: u32 = 0x00EA_E6E3; // #E3E6EA
const C_PANEL: u32 = 0x00F7_F9FA; // 预览区淡底
const C_GREEN: u32 = 0x0060_C107; // #07C160
const C_DARK: u32 = 0x001E_1E1E;
const C_RED: u32 = 0x0000_00C0;

const TABS: [(&str, i32, i32); 3] = [
    ("基本设置", 0, 120),
    ("UI 设置", 120, 120),
    ("关于", W - 100, 100),
];

const SAVE: Rect = Rect { left: 36, top: 446, right: 156, bottom: 486 };
const CLOSE: Rect = Rect { left: W - 38, top: 6, right: W - 8, bottom: 38 };

struct State {
    cfg: Config,
    tab: usize,
    saved: bool,
    font_title: win::HFONT,
    font_head: win::HFONT,
    font_body: win::HFONT,
    font_small: win::HFONT,
}

static mut STATE: *mut State = ptr::null_mut();

fn st() -> &'static mut State {
    unsafe { &mut *STATE }
}

fn rect(l: i32, t: i32, r: i32, b: i32) -> Rect {
    Rect { left: l, top: t, right: r, bottom: b }
}

fn in_rect(r: Rect, x: i32, y: i32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

fn font(size: i32, weight: i32) -> win::HFONT {
    unsafe {
        win::CreateFontW(
            -size, 0, 0, 0, weight, 0, 0, 0,
            win::DEFAULT_CHARSET, 0, 0, 5, 0x20,
            win::wide("Microsoft YaHei UI").as_ptr(),
        )
    }
}

fn config_path() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    let dir = PathBuf::from(appdata).join("shurufa");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.toml")
}

// ---------- 绘制辅助 ----------

#[link(name = "gdi32")]
extern "system" {
    fn RoundRect(hdc: win::HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
    fn CreatePen(style: i32, width: i32, color: u32) -> win::HANDLE;
}

unsafe fn fill(hdc: win::HDC, r: Rect, color: u32) {
    let b = win::CreateSolidBrush(color);
    win::FillRect(hdc, &r, b);
    win::DeleteObject(b);
}

unsafe fn frame(hdc: win::HDC, r: Rect, color: u32) {
    let b = win::CreateSolidBrush(color);
    win::FrameRect(hdc, &r, b);
    win::DeleteObject(b);
}

/// 圆角矩形（填充 + 1px 边框）。
unsafe fn rounded(hdc: win::HDC, r: Rect, radius: i32, bg: u32, border: u32) {
    let brush = win::CreateSolidBrush(bg);
    let pen = CreatePen(0, 1, border);
    let old_b = win::SelectObject(hdc, brush);
    let old_p = win::SelectObject(hdc, pen);
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
    win::SelectObject(hdc, old_b);
    win::SelectObject(hdc, old_p);
    win::DeleteObject(brush);
    win::DeleteObject(pen);
}

unsafe fn text(hdc: win::HDC, s: &str, r: Rect, f: win::HFONT, color: u32, flags: u32) {
    win::SelectObject(hdc, f);
    win::SetBkMode(hdc, win::TRANSPARENT);
    win::SetTextColor(hdc, color);
    let w = win::wide(s);
    let mut rr = r;
    win::DrawTextW(hdc, w.as_ptr(), -1, &mut rr, flags);
}

fn txt(hdc: win::HDC, s: &str, r: Rect, f: win::HFONT, color: u32) {
    unsafe { text(hdc, s, r, f, color, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE) }
}

fn txt_center(hdc: win::HDC, s: &str, r: Rect, f: win::HFONT, color: u32) {
    unsafe { text(hdc, s, r, f, color, win::DT_CENTER | win::DT_VCENTER | win::DT_SINGLELINE) }
}

unsafe fn label(hdc: win::HDC, s: &str, r: Rect, f: win::HFONT, color: u32) {
    text(hdc, s, r, f, color, win::DT_LEFT | win::DT_SINGLELINE);
}

/// 选项按钮：选中蓝底白字，未选中白底灰字 + 边框。
unsafe fn option(hdc: win::HDC, r: Rect, title: &str, selected: bool, f: win::HFONT) {
    if selected {
        rounded(hdc, r, 4, C_BLUE, C_BLUE);
        txt_center(hdc, title, r, f, C_WHITE);
    } else {
        rounded(hdc, r, 4, C_WHITE, C_BORDER);
        txt_center(hdc, title, r, f, C_MUTED);
    }
}

// ---------- 页面 ----------

fn paint_menu(hdc: win::HDC, s: &State) {
    unsafe {
        fill(hdc, rect(0, 0, W, MENU_H), C_MENU);
        for (i, (name, x, w)) in TABS.iter().enumerate() {
            let r = rect(*x, 0, *x + *w, MENU_H);
            if i == s.tab {
                fill(hdc, r, C_WHITE);
                // 选中项底部蓝色细线
                fill(hdc, rect(*x, MENU_H - 2, *x + *w, MENU_H), C_BLUE);
            }
            let f = if i == s.tab { s.font_head } else { s.font_body };
            let c = if i == s.tab { C_TEXT } else { C_MUTED };
            txt_center(hdc, name, r, f, c);
        }
        frame(hdc, rect(0, MENU_H - 1, W, MENU_H), C_BORDER);
        // 右上角关闭
        txt_center(hdc, "×", CLOSE, s.font_head, C_MUTED);
    }
}

fn paint_basic(hdc: win::HDC, s: &State) {
    unsafe {
        txt(hdc, "基本设置", rect(36, 68, 400, 102), s.font_title, C_TEXT);
        label(hdc, "设置会立即生效，无需重启输入法", rect(36, 104, 700, 126), s.font_small, C_MUTED);
        frame(hdc, rect(36, 136, W - 36, 137), C_BORDER);

        label(hdc, "拼音方案", rect(36, 158, 190, 184), s.font_body, C_TEXT);
        option(hdc, rect(200, 150, 280, 186), "全拼", s.cfg.scheme == PinyinScheme::Quanpin, s.font_body);
        option(hdc, rect(288, 150, 438, 186), "双拼 · 微软", s.cfg.scheme == PinyinScheme::Shuangpin, s.font_body);
        option(hdc, rect(446, 150, 576, 186), "九键", s.cfg.scheme == PinyinScheme::Nine, s.font_body);
        label(
            hdc,
            "九键：用右侧数字小键盘 2–9 拼写（2=abc … 9=wxyz），主键盘 1–9 仍用于选词",
            rect(200, 186, 724, 208),
            s.font_small,
            C_MUTED,
        );

        label(hdc, "每页候选数", rect(36, 218, 190, 244), s.font_body, C_TEXT);
        option(hdc, rect(150, 210, 194, 246), "−", false, s.font_head);
        rounded(hdc, rect(200, 210, 280, 246), 4, C_PANEL, C_BORDER);
        txt_center(hdc, &s.cfg.page_size.to_string(), rect(200, 210, 280, 246), s.font_head, C_TEXT);
        option(hdc, rect(286, 210, 330, 246), "+", false, s.font_head);
        label(hdc, "可设 1–10，默认 5", rect(346, 218, 700, 244), s.font_small, C_MUTED);

        label(hdc, "模糊音", rect(36, 278, 190, 304), s.font_body, C_TEXT);
        option(hdc, rect(200, 270, 280, 306), if s.cfg.fuzzy_pinyin { "开启" } else { "关闭" }, s.cfg.fuzzy_pinyin, s.font_body);
        label(hdc, "zh/z、ch/c、sh/s、in/ing、n/l 等", rect(296, 278, 700, 304), s.font_small, C_MUTED);

        label(hdc, "自动记忆用户词", rect(36, 338, 190, 364), s.font_body, C_TEXT);
        option(hdc, rect(200, 330, 280, 366), if s.cfg.auto_learn { "开启" } else { "关闭" }, s.cfg.auto_learn, s.font_body);

        frame(hdc, rect(36, 410, W - 36, 411), C_BORDER);
        rounded(hdc, SAVE, 4, C_BLUE, C_BLUE);
        txt_center(hdc, "保存设置", SAVE, s.font_body, C_WHITE);
        if s.saved {
            label(hdc, "已保存，输入时即时生效", rect(172, 456, 500, 480), s.font_body, C_GREEN);
        }
    }
}

fn paint_ui(hdc: win::HDC, s: &State) {
    unsafe {
        txt(hdc, "UI 设置", rect(36, 68, 400, 102), s.font_title, C_TEXT);
        label(hdc, "选择候选栏外观，保存后即时生效", rect(36, 104, 700, 126), s.font_small, C_MUTED);

        let cards = [
            (UiStyle::Modern, rect(36, 140, 246, 250)),
            (UiStyle::Classic, rect(262, 140, 472, 250)),
            (UiStyle::Minimal, rect(488, 140, 698, 250)),
        ];
        for (style, r) in cards {
            let on = s.cfg.ui_style == style;
            rounded(hdc, r, 4, if on { C_BLUE_LIGHT } else { C_WHITE }, if on { C_BLUE } else { C_BORDER });
            let preview = rect(r.left + 14, r.top + 14, r.right - 14, r.top + 62);
            draw_preview(hdc, preview, style, s, false);
            txt(hdc, style.label(), rect(r.left + 14, r.top + 70, r.right - 14, r.bottom - 8), s.font_body, if on { C_BLUE } else { C_TEXT });
        }

        let panel = rect(36, 280, 724, 412);
        rounded(hdc, panel, 4, C_PANEL, C_BORDER);
        label(hdc, "预览 · 输入 nihao 时", rect(52, 292, 400, 316), s.font_small, C_MUTED);
        draw_preview(hdc, rect(70, 330, 690, 390), s.cfg.ui_style, s, true);

        rounded(hdc, SAVE, 4, C_BLUE, C_BLUE);
        txt_center(hdc, "保存设置", SAVE, s.font_body, C_WHITE);
        if s.saved {
            label(hdc, "已保存，输入时即时生效", rect(172, 456, 500, 480), s.font_body, C_GREEN);
        }
    }
}

fn paint_about(hdc: win::HDC, s: &State) {
    unsafe {
        txt(hdc, "关于", rect(36, 68, 400, 102), s.font_title, C_TEXT);
        frame(hdc, rect(36, 136, W - 36, 137), C_BORDER);
        let ver = format!("输入法 v{}", env!("CARGO_PKG_VERSION"));
        txt(hdc, &ver, rect(36, 160, 500, 200), s.font_title, C_TEXT);
        label(hdc, "轻量 · 离线 · 单机 · 零第三方依赖", rect(36, 206, 700, 230), s.font_body, C_MUTED);

        label(hdc, "项目地址", rect(36, 258, 200, 280), s.font_small, C_MUTED);
        txt(hdc, "https://github.com/likeweixue/shurufa", rect(36, 282, 700, 310), s.font_body, C_BLUE);

        label(hdc, "开发者", rect(36, 330, 200, 352), s.font_small, C_MUTED);
        txt(hdc, "WorkBuddy & likeweixue", rect(36, 354, 700, 382), s.font_body, C_TEXT);

        label(hdc, "开源许可", rect(36, 400, 200, 422), s.font_small, C_MUTED);
        txt(hdc, "MIT License", rect(36, 424, 700, 450), s.font_body, C_TEXT);

        label(hdc, "配置保存在 %APPDATA%\\shurufa\\config.toml", rect(36, 476, 700, 500), s.font_small, C_MUTED);
    }
}

/// 候选栏样式预览（缩略 / 大图两种尺寸）。
fn draw_preview(hdc: win::HDC, r: Rect, style: UiStyle, s: &State, large: bool) {
    let f = if large { s.font_head } else { s.font_small };
    unsafe {
        match style {
            UiStyle::Modern => {
                let h = if large { 48 } else { 36 };
                let bar = rect(r.left, r.top, r.right.min(r.left + if large { 560 } else { 210 }), r.top + h);
                let brush = win::CreateSolidBrush(C_DARK);
                let old = win::SelectObject(hdc, brush);
                RoundRect(hdc, bar.left, bar.top, bar.right, bar.bottom, h, h);
                win::SelectObject(hdc, old);
                win::DeleteObject(brush);
                // 内边距与项间距一致，选中项独立成胶囊
                let pad = if large { 6 } else { 4 };
                let green = rect(bar.left + pad, bar.top + pad, bar.left + (if large { 108 } else { 82 }), bar.bottom - pad);
                let gh = green.bottom - green.top;
                let b = win::CreateSolidBrush(C_GREEN);
                let old = win::SelectObject(hdc, b);
                RoundRect(hdc, green.left, green.top, green.right, green.bottom, gh, gh);
                win::SelectObject(hdc, old);
                win::DeleteObject(b);
                text(hdc, "1 你好", green, f, C_WHITE, win::DT_CENTER | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, "2 逆号  3 泥嚎", rect(green.right + pad, bar.top, bar.right, bar.bottom), f, 0x00C4_C4C4, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
            }
            UiStyle::Classic => {
                let h = if large { 60 } else { 44 };
                let bar = rect(r.left, r.top, r.right.min(r.left + if large { 560 } else { 180 }), r.top + h);
                rounded(hdc, bar, 0, C_WHITE, C_BORDER);
                text(hdc, "nihao", rect(bar.left + 10, bar.top + 2, bar.right, bar.top + 22), f, C_BLUE, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, "1. 你好  2. 逆号  3. 泥嚎", rect(bar.left + 10, bar.top + 22, bar.right, bar.bottom), f, C_RED, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
            }
            UiStyle::Minimal => {
                let h = if large { 46 } else { 36 };
                let bar = rect(r.left, r.top, r.right.min(r.left + if large { 560 } else { 180 }), r.top + h);
                rounded(hdc, bar, 6, 0x00FA_FAFA, 0x00ED_EDED);
                text(hdc, "1 你好", rect(bar.left + 10, bar.top, bar.left + 90, bar.bottom), f, C_BLUE, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, "2 逆号  3 泥嚎", rect(bar.left + 96, bar.top, bar.right, bar.bottom), f, 0x0055_5555, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
            }
        }
    }
}

fn paint(hwnd: win::HWND) {
    let s = st();
    unsafe {
        let mut ps = win::PaintStruct::default();
        let hdc = win::BeginPaint(hwnd, &mut ps);
        if hdc == 0 {
            return;
        }
        fill(hdc, rect(0, 0, W, H), C_WHITE);
        paint_menu(hdc, s);
        match s.tab {
            0 => paint_basic(hdc, s),
            1 => paint_ui(hdc, s),
            _ => paint_about(hdc, s),
        }
        win::EndPaint(hwnd, &ps);
    }
}

fn save(hwnd: win::HWND) {
    let s = st();
    match s.cfg.save(&config_path()) {
        Ok(()) => s.saved = true,
        Err(_) => s.saved = false,
    }
    unsafe { win::InvalidateRect(hwnd, ptr::null(), 0) };
}

fn click(hwnd: win::HWND, x: i32, y: i32) {
    let s = st();
    if in_rect(CLOSE, x, y) {
        unsafe { win::PostQuitMessage(0) };
        return;
    }
    if y < MENU_H {
        for (i, (_, left, width)) in TABS.iter().enumerate() {
            if x >= *left && x < *left + *width {
                s.tab = i;
                s.saved = false;
                unsafe { win::InvalidateRect(hwnd, ptr::null(), 0) };
                return;
            }
        }
        return;
    }
    s.saved = false;
    match s.tab {
        0 => {
            if in_rect(rect(200, 150, 280, 186), x, y) {
                s.cfg.scheme = PinyinScheme::Quanpin;
            } else if in_rect(rect(288, 150, 438, 186), x, y) {
                s.cfg.scheme = PinyinScheme::Shuangpin;
            } else if in_rect(rect(446, 150, 576, 186), x, y) {
                s.cfg.scheme = PinyinScheme::Nine;
            } else if in_rect(rect(200, 270, 280, 306), x, y) {
                s.cfg.fuzzy_pinyin = !s.cfg.fuzzy_pinyin;
            } else if in_rect(rect(200, 330, 280, 366), x, y) {
                s.cfg.auto_learn = !s.cfg.auto_learn;
            } else if in_rect(rect(150, 210, 194, 246), x, y) {
                s.cfg.page_size = s.cfg.page_size.saturating_sub(1).max(1);
            } else if in_rect(rect(286, 210, 330, 246), x, y) {
                s.cfg.page_size = (s.cfg.page_size + 1).min(10);
            } else if in_rect(SAVE, x, y) {
                save(hwnd);
                return;
            }
        }
        1 => {
            let cards = [
                (UiStyle::Modern, rect(36, 140, 246, 250)),
                (UiStyle::Classic, rect(262, 140, 472, 250)),
                (UiStyle::Minimal, rect(488, 140, 698, 250)),
            ];
            for (style, r) in cards {
                if in_rect(r, x, y) {
                    s.cfg.ui_style = style;
                    break;
                }
            }
            if in_rect(SAVE, x, y) {
                save(hwnd);
                return;
            }
        }
        _ => {
            if in_rect(rect(36, 282, 700, 310), x, y) {
                unsafe {
                    win::ShellExecuteW(
                        0,
                        win::wide("open").as_ptr(),
                        win::wide("https://github.com/likeweixue/shurufa").as_ptr(),
                        ptr::null(),
                        ptr::null(),
                        win::SW_SHOWNORMAL,
                    );
                }
                return;
            }
        }
    }
    unsafe { win::InvalidateRect(hwnd, ptr::null(), 0) };
}

unsafe extern "system" fn wnd_proc(
    hwnd: win::HWND,
    msg: u32,
    wparam: win::WPARAM,
    lparam: win::LPARAM,
) -> win::LRESULT {
    match msg {
        win::WM_PAINT => {
            paint(hwnd);
            0
        }
        win::WM_ERASEBKGND => 1,
        win::WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            click(hwnd, x, y);
            0
        }
        win::WM_CLOSE | win::WM_DESTROY => {
            win::PostQuitMessage(0);
            0
        }
        _ => win::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run() {
    let cfg = Config::load(&config_path());
    let s = Box::new(State {
        cfg,
        tab: 0,
        saved: false,
        font_title: font(22, win::FW_SEMIBOLD),
        font_head: font(17, win::FW_SEMIBOLD),
        font_body: font(14, win::FW_NORMAL),
        font_small: font(12, win::FW_NORMAL),
    });
    unsafe {
        STATE = Box::into_raw(s);
        let class_name = win::wide("ShurufaSettingsClass");
        let wc = win::WndClassExW {
            cb_size: std::mem::size_of::<win::WndClassExW>() as u32,
            style: CS_DROPSHADOW,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: 0,
            h_icon: 0,
            h_cursor: win::LoadCursorW(0, 32512usize as *const u16),
            hbr_background: 0,
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: 0,
        };
        win::RegisterClassExW(&wc);
        let sx = win::GetSystemMetrics(win::SM_CXSCREEN);
        let sy = win::GetSystemMetrics(win::SM_CYSCREEN);
        let hwnd = win::CreateWindowExW(
            win::WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            win::wide("输入法 设置").as_ptr(),
            win::WS_POPUP | win::WS_VISIBLE,
            (sx - W) / 2,
            (sy - H) / 2,
            W,
            H,
            0,
            0,
            0,
            ptr::null_mut(),
        );
        if hwnd == 0 {
            return;
        }
        win::ShowWindow(hwnd, win::SW_SHOWNORMAL);
        win::UpdateWindow(hwnd);
        let mut msg = win::Msg::default();
        while win::GetMessageW(&mut msg, 0, 0, 0) > 0 {
            win::TranslateMessage(&msg);
            win::DispatchMessageW(&msg);
        }
    }
}
