//! 输入法设置中心：白色扁平面板 + 灰色表头菜单（选中项白色），与安卓端一致的简洁风格。

use std::path::PathBuf;
use std::ptr;

use shurufa_core::config::{Config, PinyinScheme, UiStyle};
use shurufa_core::phrases::{self, Phrase};

use crate::sound;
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
const C_BORDER: u32 = 0x00EA_E6E3; // #E3E6EA
const C_PANEL: u32 = 0x00F7_F9FA; // 预览区淡底
const C_GREEN: u32 = 0x0060_C107; // #07C160
const C_DARK: u32 = 0x001E_1E1E;
const C_RED: u32 = 0x0000_00C0;
const C_ROW_ALT: u32 = 0x00FA_FBFC;

const TABS: [(&str, i32, i32); 6] = [
    ("基本设置", 0, 104),
    ("皮肤", 104, 76),
    ("快捷短语", 180, 104),
    ("音效", 284, 76),
    ("快捷键", 360, 92),
    ("关于", W - 100, 100),
];

const SAVE: Rect = Rect { left: 36, top: 446, right: 156, bottom: 486 };
const CLOSE: Rect = Rect { left: W - 38, top: 6, right: W - 8, bottom: 38 };

// 快捷短语页
const ID_EDIT_CODE: isize = 101;
const ID_EDIT_TEXT: isize = 102;
const EDIT_CODE: Rect = Rect { left: 36, top: 158, right: 136, bottom: 194 };
const EDIT_TEXT: Rect = Rect { left: 144, top: 158, right: 548, bottom: 194 };
const ADD_BTN: Rect = Rect { left: 556, top: 158, right: 656, bottom: 194 };
const ROW_Y0: i32 = 204;
const ROW_H: i32 = 34;
const MAX_ROWS: usize = 6;

struct State {
    cfg: Config,
    phrases: Vec<Phrase>,
    tab: usize,
    saved: bool,
    capturing: bool,
    edit_code: win::HWND,
    edit_text: win::HWND,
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

fn data_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    let dir = PathBuf::from(appdata).join("shurufa");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

fn phrases_path() -> PathBuf {
    data_dir().join("phrases.txt")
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

/// 底部保存按钮与「已保存」提示。
unsafe fn paint_footer(hdc: win::HDC, s: &State) {
    frame(hdc, rect(36, 410, W - 36, 411), C_BORDER);
    rounded(hdc, SAVE, 4, C_BLUE, C_BLUE);
    txt_center(hdc, "保存设置", SAVE, s.font_body, C_WHITE);
    if s.saved {
        label(hdc, "已保存，输入时即时生效", rect(172, 456, 520, 480), s.font_body, C_GREEN);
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
        option(hdc, rect(200, 150, 270, 186), "全拼", s.cfg.scheme == PinyinScheme::Quanpin, s.font_body);
        option(hdc, rect(278, 150, 418, 186), "双拼 · 微软", s.cfg.scheme == PinyinScheme::Shuangpin, s.font_body);
        option(hdc, rect(426, 150, 520, 186), "九键", s.cfg.scheme == PinyinScheme::Nine, s.font_body);
        option(hdc, rect(528, 150, 618, 186), "五笔", s.cfg.scheme == PinyinScheme::Wubi, s.font_body);
        label(
            hdc,
            "九键用右侧数字小键盘 2–9 拼写；五笔 86 为 1–4 位字母，如 khlg=中国",
            rect(200, 186, 730, 208),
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

        paint_footer(hdc, s);
    }
}

fn paint_skin(hdc: win::HDC, s: &State) {
    unsafe {
        txt(hdc, "皮肤", rect(36, 68, 400, 102), s.font_title, C_TEXT);
        label(hdc, "选择候选栏外观，保存后即时生效", rect(36, 104, 700, 126), s.font_small, C_MUTED);

        let cards = [
            (UiStyle::Modern, rect(36, 140, 246, 250)),
            (UiStyle::Classic, rect(262, 140, 472, 250)),
            (UiStyle::Minimal, rect(488, 140, 698, 250)),
        ];
        for (style, r) in cards {
            let selected = s.cfg.ui_style == style;
            rounded(hdc, r, 8, if selected { 0x00FF_FAF4 } else { C_WHITE }, if selected { C_BLUE } else { C_BORDER });
            txt(hdc, style.label(), rect(r.left + 14, r.top + 10, r.right - 10, r.top + 34), s.font_head, C_TEXT);
            draw_preview(hdc, rect(r.left + 14, r.top + 46, r.right - 14, r.bottom - 12), style, s, false);
        }
        paint_footer(hdc, s);
    }
}

fn paint_phrases(hdc: win::HDC, s: &State) {
    unsafe {
        txt(hdc, "快捷短语", rect(36, 68, 400, 102), s.font_title, C_TEXT);
        let count = format!("共 {} 条", s.phrases.len());
        label(
            hdc,
            "输入编码后候选栏首项直接出现整句，例如 sh → 社会你麻哥，未来无所不能",
            rect(36, 104, 590, 126),
            s.font_small,
            C_MUTED,
        );
        txt(hdc, &count, rect(600, 104, 724, 126), s.font_small, C_MUTED);
        frame(hdc, rect(36, 136, W - 36, 137), C_BORDER);

        label(hdc, "编码（字母/数字）", rect(36, 140, 134, 156), s.font_small, C_MUTED);
        label(hdc, "短语内容", rect(144, 140, 400, 156), s.font_small, C_MUTED);
        rounded(hdc, ADD_BTN, 4, C_BLUE, C_BLUE);
        txt_center(hdc, "添加", ADD_BTN, s.font_body, C_WHITE);

        for (i, p) in s.phrases.iter().take(MAX_ROWS).enumerate() {
            let y = ROW_Y0 + i as i32 * ROW_H;
            let row = rect(36, y, W - 36, y + ROW_H - 2);
            rounded(hdc, row, 4, if i % 2 == 0 { C_ROW_ALT } else { C_WHITE }, C_BORDER);
            txt(hdc, &p.code, rect(48, y, 140, y + ROW_H - 2), s.font_body, C_BLUE);
            text(
                hdc,
                &p.text,
                rect(144, y, 630, y + ROW_H - 2),
                s.font_body,
                C_TEXT,
                win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE,
            );
            txt_center(hdc, "删除", rect(636, y, 706, y + ROW_H - 2), s.font_small, C_RED);
        }
        if s.phrases.len() > MAX_ROWS {
            label(
                hdc,
                &format!("仅显示前 {} 条，其余可在 phrases.txt 中管理", MAX_ROWS),
                rect(36, 362, 724, 384),
                s.font_small,
                C_MUTED,
            );
        }
        if s.phrases.is_empty() {
            label(hdc, "还没有快捷短语，在上方输入编码与内容后点「添加」", rect(40, 216, 720, 240), s.font_body, C_MUTED);
        }
        paint_footer(hdc, s);
    }
}

fn paint_sound(hdc: win::HDC, s: &State) {
    unsafe {
        txt(hdc, "音效", rect(36, 68, 400, 102), s.font_title, C_TEXT);
        label(hdc, "按键时播放机械键盘实录，模拟轴体手感（Cherry MX）", rect(36, 104, 700, 126), s.font_small, C_MUTED);
        frame(hdc, rect(36, 136, W - 36, 137), C_BORDER);

        label(hdc, "按键音效", rect(36, 158, 190, 184), s.font_body, C_TEXT);
        option(hdc, rect(200, 150, 280, 186), "开启", s.cfg.sound_enabled, s.font_body);
        option(hdc, rect(290, 150, 370, 186), "关闭", !s.cfg.sound_enabled, s.font_body);
        label(hdc, "输入法接收按键时播放（拼音、九键、五笔均生效）", rect(390, 158, 724, 184), s.font_small, C_MUTED);

        label(hdc, "轴体音色", rect(36, 228, 190, 254), s.font_body, C_TEXT);
        option(hdc, rect(200, 220, 300, 256), "红轴", s.cfg.sound_pack == sound::PACK_RED, s.font_body);
        option(hdc, rect(312, 220, 412, 256), "青轴", s.cfg.sound_pack == sound::PACK_BLUE, s.font_body);
        option(hdc, rect(424, 220, 524, 256), "茶轴", s.cfg.sound_pack == sound::PACK_BROWN, s.font_body);
        let desc = match s.cfg.sound_pack.as_str() {
            sound::PACK_BLUE => "段落点击，清脆 Click",
            sound::PACK_BROWN => "轻段落，声音居中",
            _ => "线性手感，偏闷 Thock",
        };
        label(hdc, desc, rect(540, 228, 724, 254), s.font_small, C_MUTED);

        rounded(hdc, rect(200, 280, 300, 316), 4, C_WHITE, C_BLUE);
        txt_center(hdc, "试听", rect(200, 280, 300, 316), s.font_body, C_BLUE);
        label(hdc, "点击试听当前音色", rect(316, 288, 724, 312), s.font_small, C_MUTED);

        label(
            hdc,
            "音效来自开源 MIT 许可的 Cherry MX 实录音效包，离线内嵌、不联网。",
            rect(36, 348, 724, 372),
            s.font_small,
            C_MUTED,
        );
        paint_footer(hdc, s);
    }
}

fn paint_shortcut(hdc: win::HDC, s: &State) {
    unsafe {
        txt(hdc, "快捷键", rect(36, 68, 400, 102), s.font_title, C_TEXT);
        label(hdc, "自定义「切换中英文」组合键，默认 Ctrl + Shift", rect(36, 104, 700, 126), s.font_small, C_MUTED);
        frame(hdc, rect(36, 136, W - 36, 137), C_BORDER);

        label(hdc, "切换中英文", rect(36, 162, 190, 190), s.font_body, C_TEXT);
        let key_box = rect(200, 152, 470, 192);
        rounded(hdc, key_box, 6, if s.capturing { 0x00FC_F6EF } else { C_PANEL }, if s.capturing { C_BLUE } else { C_BORDER });
        let shown = if s.capturing {
            "请按下新的组合键…（Esc 取消）".to_string()
        } else {
            shortcut_display(&s.cfg.toggle_shortcut)
        };
        txt_center(hdc, &shown, key_box, s.font_head, if s.capturing { C_BLUE } else { C_TEXT });
        rounded(hdc, rect(482, 152, 590, 192), 4, C_WHITE, C_BLUE);
        txt_center(hdc, if s.capturing { "录制中…" } else { "点击录制" }, rect(482, 152, 590, 192), s.font_body, C_BLUE);

        label(
            hdc,
            "点击上方按钮后按下新的组合键即可；支持 Ctrl / Alt / Shift / Win 组合，",
            rect(200, 212, 728, 236),
            s.font_small,
            C_MUTED,
        );
        label(
            hdc,
            "如 Ctrl+Shift、Ctrl+Space、Ctrl+Alt+P；纯修饰键组合至少需要两个修饰键。",
            rect(200, 236, 728, 260),
            s.font_small,
            C_MUTED,
        );

        rounded(hdc, rect(200, 286, 310, 322), 4, C_WHITE, C_BORDER);
        txt_center(hdc, "恢复默认", rect(200, 286, 310, 322), s.font_body, C_TEXT);
        label(hdc, "默认 Ctrl + Shift（与系统切换输入法习惯一致）", rect(326, 292, 724, 316), s.font_small, C_MUTED);

        label(
            hdc,
            "提示：Ctrl+Shift 是 Windows 系统切换输入法的默认热键，若冲突可在系统语言设置中关闭。",
            rect(36, 348, 724, 372),
            s.font_small,
            C_MUTED,
        );
        paint_footer(hdc, s);
    }
}

fn paint_about(hdc: win::HDC, s: &State) {
    unsafe {
        txt(hdc, "关于", rect(36, 68, 400, 102), s.font_title, C_TEXT);
        frame(hdc, rect(36, 136, W - 36, 137), C_BORDER);
        let ver = format!("人民的输入法 v{}", env!("CARGO_PKG_VERSION"));
        txt(hdc, &ver, rect(36, 160, 500, 200), s.font_title, C_TEXT);
        label(hdc, "轻量 · 离线 · 单机 · 零第三方依赖", rect(36, 206, 700, 230), s.font_body, C_MUTED);

        label(hdc, "项目地址", rect(36, 258, 200, 280), s.font_small, C_MUTED);
        txt(hdc, "https://github.com/likeweixue/shurufa", rect(36, 282, 700, 310), s.font_body, C_BLUE);

        label(hdc, "开发者", rect(36, 330, 200, 352), s.font_small, C_MUTED);
        txt(hdc, "WorkBuddy & likeweixue", rect(36, 354, 700, 382), s.font_body, C_TEXT);

        label(hdc, "开源许可", rect(36, 400, 200, 422), s.font_small, C_MUTED);
        txt(hdc, "MIT License", rect(36, 424, 700, 450), s.font_body, C_TEXT);

        label(hdc, "词库与音效来源", rect(36, 462, 240, 484), s.font_small, C_MUTED);
        txt(hdc, "jieba / pypinyin、WindInputDicts、Clacketier（均 MIT）", rect(36, 482, 724, 506), s.font_small, C_MUTED);
    }
}

/// 候选栏样式预览（缩略 / 大图两种尺寸）。
fn draw_preview(hdc: win::HDC, r: Rect, style: UiStyle, s: &State, large: bool) {
    let f = if large { s.font_head } else { s.font_small };
    unsafe {
        match style {
            UiStyle::Modern => {
                let h = if large { 48 } else { 34 };
                let bar = rect(r.left, r.top, r.right.min(r.left + if large { 560 } else { 190 }), r.top + h);
                let brush = win::CreateSolidBrush(C_DARK);
                let old = win::SelectObject(hdc, brush);
                RoundRect(hdc, bar.left, bar.top, bar.right, bar.bottom, h, h);
                win::SelectObject(hdc, old);
                win::DeleteObject(brush);
                // 内边距与项间距一致，选中项独立成胶囊
                let pad = if large { 6 } else { 4 };
                let green = rect(bar.left + pad, bar.top + pad, bar.left + (if large { 108 } else { 76 }), bar.bottom - pad);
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
                let bar = rect(r.left, r.top, r.right.min(r.left + if large { 560 } else { 190 }), r.top + h);
                rounded(hdc, bar, 0, C_WHITE, C_BORDER);
                text(hdc, "nihao", rect(bar.left + 10, bar.top + 2, bar.right, bar.top + 22), f, C_BLUE, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, "1. 你好  2. 逆号  3. 泥嚎", rect(bar.left + 10, bar.top + 22, bar.right, bar.bottom), f, C_RED, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
            }
            UiStyle::Minimal => {
                let h = if large { 46 } else { 34 };
                let bar = rect(r.left, r.top, r.right.min(r.left + if large { 560 } else { 190 }), r.top + h);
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
            1 => paint_skin(hdc, s),
            2 => paint_phrases(hdc, s),
            3 => paint_sound(hdc, s),
            4 => paint_shortcut(hdc, s),
            _ => paint_about(hdc, s),
        }
        win::EndPaint(hwnd, &ps);
    }
}

fn save(hwnd: win::HWND) {
    let s = st();
    let ok_cfg = s.cfg.save(&config_path()).is_ok();
    let ok_phrases = phrases::save(&phrases_path(), &s.phrases).is_ok();
    s.saved = ok_cfg && ok_phrases;
    unsafe { win::InvalidateRect(hwnd, ptr::null(), 0) };
}

fn sync_edits() {
    let s = st();
    let show = s.tab == 2;
    unsafe {
        win::ShowWindow(s.edit_code, if show { win::SW_SHOW } else { win::SW_HIDE });
        win::ShowWindow(s.edit_text, if show { win::SW_SHOW } else { win::SW_HIDE });
        if show {
            win::SetWindowPos(
                s.edit_code,
                0,
                EDIT_CODE.left,
                EDIT_CODE.top,
                EDIT_CODE.right - EDIT_CODE.left,
                EDIT_CODE.bottom - EDIT_CODE.top,
                0x0014,
            );
            win::SetWindowPos(
                s.edit_text,
                0,
                EDIT_TEXT.left,
                EDIT_TEXT.top,
                EDIT_TEXT.right - EDIT_TEXT.left,
                EDIT_TEXT.bottom - EDIT_TEXT.top,
                0x0014,
            );
        }
    }
}

unsafe fn edit_text_of(h: win::HWND) -> String {
    if h == 0 {
        return String::new();
    }
    let len = win::GetWindowTextLengthW(h);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    let n = win::GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

unsafe fn set_edit_text(h: win::HWND, s: &str) {
    if h != 0 {
        win::SetWindowTextW(h, win::wide(s).as_ptr());
    }
}

fn vk_name(vk: u32) -> Option<String> {
    if (0x41..=0x5A).contains(&vk) {
        return Some(((vk as u8) as char).to_ascii_lowercase().to_string());
    }
    if (0x30..=0x39).contains(&vk) {
        return Some(((vk as u8) as char).to_string());
    }
    match vk {
        0x20 => Some("space".into()),
        0x0D => Some("enter".into()),
        0x09 => Some("tab".into()),
        0x70..=0x7B => Some(format!("f{}", vk - 0x70 + 1)),
        _ => None,
    }
}

/// 从捕获到的按键与当前修饰键状态生成配置串（如 `ctrl+shift`）。
fn shortcut_from_vk(vk: u32) -> Option<String> {
    let held = |base: i32, a: i32, b: i32| -> bool {
        unsafe { win::GetKeyState(base) < 0 || win::GetKeyState(a) < 0 || win::GetKeyState(b) < 0 }
    };
    let is_mod = matches!(
        vk,
        0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5
    );
    let ctrl = held(0x11, 0xA2, 0xA3) || matches!(vk, 0x11 | 0xA2 | 0xA3);
    let alt = held(0x12, 0xA4, 0xA5) || matches!(vk, 0x12 | 0xA4 | 0xA5);
    let shift = held(0x10, 0xA0, 0xA1) || matches!(vk, 0x10 | 0xA0 | 0xA1);
    let win_key = unsafe { win::GetKeyState(0x5B) < 0 || win::GetKeyState(0x5C) < 0 }
        || matches!(vk, 0x5B | 0x5C);
    let mut parts: Vec<String> = Vec::new();
    if ctrl {
        parts.push("ctrl".into());
    }
    if alt {
        parts.push("alt".into());
    }
    if shift {
        parts.push("shift".into());
    }
    if win_key {
        parts.push("win".into());
    }
    if is_mod {
        if parts.len() < 2 {
            return None;
        }
        return Some(parts.join("+"));
    }
    if parts.is_empty() {
        return None;
    }
    let key = vk_name(vk)?;
    parts.push(key);
    Some(parts.join("+"))
}

fn shortcut_display(spec: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for tok in spec.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        let d = match tok {
            "ctrl" | "control" | "ctl" => "Ctrl".to_string(),
            "alt" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            "win" | "super" | "meta" => "Win".to_string(),
            "space" => "Space".to_string(),
            "enter" | "return" => "Enter".to_string(),
            "tab" => "Tab".to_string(),
            "esc" | "escape" => "Esc".to_string(),
            other => other.to_ascii_uppercase(),
        };
        parts.push(d);
    }
    if parts.is_empty() {
        "未设置".into()
    } else {
        parts.join(" + ")
    }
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
                s.capturing = false;
                sync_edits();
                unsafe {
                    win::SetFocus(hwnd);
                    win::InvalidateRect(hwnd, ptr::null(), 0);
                }
                return;
            }
        }
        return;
    }
    s.saved = false;
    match s.tab {
        0 => {
            if in_rect(rect(200, 150, 270, 186), x, y) {
                s.cfg.scheme = PinyinScheme::Quanpin;
            } else if in_rect(rect(278, 150, 418, 186), x, y) {
                s.cfg.scheme = PinyinScheme::Shuangpin;
            } else if in_rect(rect(426, 150, 520, 186), x, y) {
                s.cfg.scheme = PinyinScheme::Nine;
            } else if in_rect(rect(528, 150, 618, 186), x, y) {
                s.cfg.scheme = PinyinScheme::Wubi;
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
        2 => {
            if in_rect(ADD_BTN, x, y) {
                unsafe {
                    let code = phrases::normalize_code(&edit_text_of(s.edit_code));
                    let text = edit_text_of(s.edit_text).trim().to_string();
                    if !code.is_empty() && !text.is_empty() {
                        if let Some(existing) = s.phrases.iter_mut().find(|p| p.code == code) {
                            existing.text = text;
                        } else {
                            s.phrases.push(Phrase { code, text });
                        }
                        set_edit_text(s.edit_code, "");
                        set_edit_text(s.edit_text, "");
                        save(hwnd);
                    }
                }
                return;
            }
            if y >= ROW_Y0 {
                let row = ((y - ROW_Y0) / ROW_H) as usize;
                let local_y = (y - ROW_Y0) % ROW_H;
                if row < MAX_ROWS && row < s.phrases.len() && x >= 630 && x <= 712 && local_y <= ROW_H - 2 {
                    s.phrases.remove(row);
                    save(hwnd);
                    return;
                }
            }
            if in_rect(SAVE, x, y) {
                save(hwnd);
                return;
            }
        }
        3 => {
            if in_rect(rect(200, 150, 280, 186), x, y) {
                s.cfg.sound_enabled = true;
            } else if in_rect(rect(290, 150, 370, 186), x, y) {
                s.cfg.sound_enabled = false;
            } else if in_rect(rect(200, 220, 300, 256), x, y) {
                s.cfg.sound_pack = sound::PACK_RED.into();
            } else if in_rect(rect(312, 220, 412, 256), x, y) {
                s.cfg.sound_pack = sound::PACK_BLUE.into();
            } else if in_rect(rect(424, 220, 524, 256), x, y) {
                s.cfg.sound_pack = sound::PACK_BROWN.into();
            } else if in_rect(rect(200, 280, 300, 316), x, y) {
                sound::play(&s.cfg.sound_pack, sound::KIND_KEY);
            } else if in_rect(SAVE, x, y) {
                save(hwnd);
                return;
            }
        }
        4 => {
            if in_rect(rect(200, 152, 590, 192), x, y) {
                s.capturing = true;
                unsafe { win::SetFocus(hwnd) };
            } else if in_rect(rect(200, 286, 310, 322), x, y) {
                s.cfg.toggle_shortcut = "ctrl+shift".into();
                s.capturing = false;
                save(hwnd);
                return;
            } else if in_rect(SAVE, x, y) {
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
        win::WM_KEYDOWN | win::WM_SYSKEYDOWN => {
            let s = st();
            if s.capturing {
                let vk = wparam as u32;
                if vk == 0x1B {
                    s.capturing = false;
                } else if let Some(spec) = shortcut_from_vk(vk) {
                    s.capturing = false;
                    s.cfg.toggle_shortcut = spec;
                    save(hwnd);
                }
                0
            } else {
                win::DefWindowProcW(hwnd, msg, wparam, lparam)
            }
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
    let list = phrases::load(&phrases_path());
    let s = Box::new(State {
        cfg,
        phrases: list,
        tab: 0,
        saved: false,
        capturing: false,
        edit_code: 0,
        edit_text: 0,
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
            win::wide("人民的输入法 设置").as_ptr(),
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
        // 快捷短语页的两个输入框（默认隐藏，仅快捷短语页显示）
        let edit_style = win::WS_CHILD | win::WS_BORDER | win::ES_AUTOHSCROLL;
        let edit_code = win::CreateWindowExW(
            0,
            win::wide("EDIT").as_ptr(),
            ptr::null(),
            edit_style,
            EDIT_CODE.left,
            EDIT_CODE.top,
            EDIT_CODE.right - EDIT_CODE.left,
            EDIT_CODE.bottom - EDIT_CODE.top,
            hwnd,
            ID_EDIT_CODE,
            0,
            ptr::null_mut(),
        );
        let edit_text = win::CreateWindowExW(
            0,
            win::wide("EDIT").as_ptr(),
            ptr::null(),
            edit_style,
            EDIT_TEXT.left,
            EDIT_TEXT.top,
            EDIT_TEXT.right - EDIT_TEXT.left,
            EDIT_TEXT.bottom - EDIT_TEXT.top,
            hwnd,
            ID_EDIT_TEXT,
            0,
            ptr::null_mut(),
        );
        {
            let s = st();
            s.edit_code = edit_code;
            s.edit_text = edit_text;
            win::SendMessageW(edit_code, win::WM_SETFONT, s.font_body as usize, 1);
            win::SendMessageW(edit_text, win::WM_SETFONT, s.font_body as usize, 1);
        }
        sync_edits();
        win::ShowWindow(hwnd, win::SW_SHOWNORMAL);
        win::UpdateWindow(hwnd);
        let mut msg = win::Msg::default();
        while win::GetMessageW(&mut msg, 0, 0, 0) > 0 {
            win::TranslateMessage(&msg);
            win::DispatchMessageW(&msg);
        }
    }
}
