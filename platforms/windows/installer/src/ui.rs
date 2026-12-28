//! 原生 Win32 安装向导：白色方角面板 + 柔和阴影，三步安装 / 干净卸载。

use std::path::PathBuf;

use crate::register;
use crate::win::{self, HWND, LPARAM, LRESULT, WPARAM};

const W: i32 = 620;
const H: i32 = 468;
const SHADOW: i32 = 8;

const ID_CANCEL: usize = 1;
const ID_BACK: usize = 2;
const ID_NEXT: usize = 3;
const ID_BROWSE: usize = 4;

const GITHUB_URL: &str = "https://github.com/likeweixue/shurufa";

const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    b << 16 | g << 8 | r
}

const C_SHADOW: u32 = rgb(216, 216, 216);
const C_BORDER: u32 = rgb(229, 229, 229);
const C_WHITE: u32 = rgb(255, 255, 255);
const C_TEXT: u32 = rgb(31, 35, 41);
const C_MUTED: u32 = rgb(108, 112, 120);
const C_GREEN: u32 = rgb(7, 193, 96);
const C_BTN: u32 = rgb(245, 245, 245);
const C_TRACK: u32 = rgb(234, 234, 234);

#[derive(Clone, Copy)]
struct Button {
    id: usize,
    rect: win::Rect,
    label: &'static str,
    primary: bool,
}

struct State {
    step: u8, // 0=介绍 1=许可 2=位置 3=安装中 4=完成 5=卸载确认 6=卸载中 7=卸载完成
    uninstall_mode: bool,
    buttons: Vec<Button>,
    edit_license: HWND,
    edit_path: HWND,
    font_title: win::HFONT,
    font_head: win::HFONT,
    font_body: win::HFONT,
    font_small: win::HFONT,
    link_rect: win::Rect,
    progress: u32,
    status: String,
    install_dir: String,
    edition: &'static str,
    version: &'static str,
    dll_bytes: &'static [u8],
}

static mut STATE: *mut State = std::ptr::null_mut();

fn font(height: i32, weight: i32) -> win::HFONT {
    unsafe {
        win::CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            win::DEFAULT_CHARSET,
            0,
            0,
            4,
            0x20,
            win::wide("Microsoft YaHei UI").as_ptr(),
        )
    }
}

fn rect(l: i32, t: i32, r: i32, b: i32) -> win::Rect {
    win::Rect {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

fn text(
    hdc: win::HDC,
    s: &str,
    r: win::Rect,
    font: win::HFONT,
    color: u32,
    flags: u32,
) {
    unsafe {
        win::SelectObject(hdc, font);
        win::SetTextColor(hdc, color);
        let mut rc = r;
        let w = win::wide(s);
        win::DrawTextW(hdc, w.as_ptr(), -1, &mut rc, flags);
    }
}

fn fill(hdc: win::HDC, r: win::Rect, color: u32) {
    let brush = unsafe { win::CreateSolidBrush(color) };
    unsafe {
        win::FillRect(hdc, &r, brush);
        win::DeleteObject(brush);
    }
}

fn default_install_dir() -> String {
    let program_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    format!("{program_files}\\Shurufa")
}

unsafe fn sync_controls(st: &State) {
    let show_license = (!st.uninstall_mode && st.step == 1) as i32;
    let show_path = (!st.uninstall_mode && st.step == 2) as i32;
    win::ShowWindow(st.edit_license, if show_license != 0 { 1 } else { 0 });
    win::ShowWindow(st.edit_path, if show_path != 0 { 1 } else { 0 });
    if show_license != 0 {
        win::SetWindowPos(st.edit_license, -1, 36, 178, W - 72, 198, 0x0010);
    }
    if show_path != 0 {
        win::SetWindowPos(st.edit_path, -1, 36, 226, W - 150, 36, 0x0010);
    }
}

unsafe fn build_buttons(st: &mut State) {
    st.buttons.clear();
    let y = H - 60;
    match st.step {
        0 | 1 | 2 => {
            st.buttons.push(Button {
                id: ID_CANCEL,
                rect: rect(36, y, 126, y + 36),
                label: "取消",
                primary: false,
            });
            if st.step > 0 {
                st.buttons.push(Button {
                    id: ID_BACK,
                    rect: rect(W - 236, y, W - 146, y + 36),
                    label: "上一步",
                    primary: false,
                });
            }
            st.buttons.push(Button {
                id: ID_NEXT,
                rect: rect(W - 136, y, W - 36, y + 36),
                label: if st.step == 2 { "安装" } else { "下一步" },
                primary: true,
            });
        }
        4 | 7 => {
            st.buttons.push(Button {
                id: ID_CANCEL,
                rect: rect(W - 136, y, W - 36, y + 36),
                label: "完成",
                primary: true,
            });
        }
        5 => {
            st.buttons.push(Button {
                id: ID_CANCEL,
                rect: rect(36, y, 126, y + 36),
                label: "取消",
                primary: false,
            });
            st.buttons.push(Button {
                id: ID_NEXT,
                rect: rect(W - 136, y, W - 36, y + 36),
                label: "卸载",
                primary: true,
            });
        }
        _ => {}
    }
    if st.step == 2 {
        st.buttons.push(Button {
            id: ID_BROWSE,
            rect: rect(W - 104, 226, W - 36, 262),
            label: "浏览…",
            primary: false,
        });
    }
}

unsafe fn paint(hwnd: HWND) {
    let st = &mut *STATE;
    let mut ps = win::PaintStruct::default();
    let hdc = win::BeginPaint(hwnd, &mut ps);
    if hdc == 0 {
        return;
    }
    // 伪柔和阴影：外层浅灰 + 1px 边框 + 白色方角面板（R=0）
    fill(hdc, rect(0, 0, W, H), C_SHADOW);
    fill(hdc, rect(2, 2, W - 2, H - 2), C_BORDER);
    fill(hdc, rect(SHADOW, SHADOW, W - SHADOW, H - SHADOW), C_WHITE);

    text(hdc, "输入法", rect(36, 26, 300, 62), st.font_title, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
    text(hdc, "轻量 · 离线 · 单机  |  WorkBuddy & likeweixue", rect(36, 66, W - 36, 88), st.font_small, C_MUTED, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);

    if !st.uninstall_mode && st.step <= 4 {
        // 步骤指示
        let names = ["1  介绍", "2  许可", "3  位置"];
        for (i, name) in names.iter().enumerate() {
            let x = 36 + (i as i32) * 150;
            let active = st.step == i as u8;
            let done = st.step > i as u8;
            let c = if active || done { C_GREEN } else { C_MUTED };
            text(hdc, name, rect(x, 102, x + 130, 130), st.font_body, c, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
        }
        fill(hdc, rect(36, 138, W - 36, 139), C_BORDER);
    } else {
        fill(hdc, rect(36, 102, W - 36, 103), C_BORDER);
    }

    if st.uninstall_mode {
        match st.step {
            5 => {
                text(hdc, "卸载 输入法", rect(36, 130, W - 36, 166), st.font_head, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(
                    hdc,
                    "将移除 TSF 输入法注册、程序文件与卸载登记，\n不保留后台进程，不改动系统其它输入法。",
                    rect(36, 184, W - 36, 260),
                    st.font_body,
                    C_MUTED,
                    win::DT_LEFT | win::DT_WORDBREAK,
                );
            }
            6 => {
                text(hdc, "正在卸载…", rect(36, 150, W - 36, 190), st.font_head, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, &st.status.clone(), rect(36, 210, W - 36, 240), st.font_body, C_MUTED, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                progress_bar(hdc, rect(36, 262, W - 36, 278), st.progress);
            }
            _ => {
                text(hdc, "卸载完成", rect(36, 150, W - 36, 190), st.font_head, C_GREEN, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, &st.status.clone(), rect(36, 206, W - 36, 290), st.font_body, C_TEXT, win::DT_LEFT | win::DT_WORDBREAK);
            }
        }
    } else {
        match st.step {
            0 => {
                text(hdc, "输入法 —— 轻量离线拼音输入法", rect(36, 156, W - 36, 190), st.font_head, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(
                    hdc,
                    "纯 Rust 编写，无网络请求、无账号登录、无后台常驻进程。\n单文件 TSF 输入法，安装后即可在任意应用中使用拼音输入。\n支持全拼、简拼、模糊音与本地词库自动学习。",
                    rect(36, 204, W - 36, 284),
                    st.font_body,
                    C_MUTED,
                    win::DT_LEFT | win::DT_WORDBREAK,
                );
                text(hdc, &format!("版本：v{} · {}", st.version, st.edition), rect(36, 298, W - 36, 324), st.font_body, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, "开发者：WorkBuddy & likeweixue", rect(36, 326, W - 36, 352), st.font_body, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, "开源许可：MIT", rect(36, 354, W - 36, 378), st.font_body, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                st.link_rect = rect(36, 382, W - 36, 410);
                text(hdc, GITHUB_URL, st.link_rect, st.font_body, C_GREEN, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
            }
            1 => {
                text(hdc, "MIT 许可证", rect(36, 150, W - 36, 176), st.font_head, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, "无需勾选同意，直接点击「下一步」继续。", rect(36, 384, W - 36, 408), st.font_small, C_MUTED, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
            }
            2 => {
                text(hdc, "选择安装位置", rect(36, 156, W - 36, 190), st.font_head, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, "输入法将安装到以下目录：", rect(36, 196, W - 36, 220), st.font_body, C_MUTED, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(
                    hdc,
                    "安装内容：TSF 输入法 DLL、卸载程序，以及系统输入法注册与「应用和功能」卸载入口。",
                    rect(36, 282, W - 36, 348),
                    st.font_small,
                    C_MUTED,
                    win::DT_LEFT | win::DT_WORDBREAK,
                );
            }
            3 => {
                text(hdc, "正在安装输入法…", rect(36, 156, W - 36, 194), st.font_head, C_TEXT, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(hdc, &st.status.clone(), rect(36, 210, W - 36, 240), st.font_body, C_MUTED, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                progress_bar(hdc, rect(36, 262, W - 36, 278), st.progress);
            }
            _ => {
                text(hdc, "安装完成", rect(36, 156, W - 36, 196), st.font_head, C_GREEN, win::DT_LEFT | win::DT_VCENTER | win::DT_SINGLELINE);
                text(
                    hdc,
                    "按 Win + 空格，选择「中文(简体，中国) → 输入法」即可开始打字。\n若输入法列表未立即刷新，注销并重新登录一次。\n\n输入拼音：空格 / 1-9 选词，Enter 上屏拼音，Esc 取消。",
                    rect(36, 214, W - 36, 360),
                    st.font_body,
                    C_TEXT,
                    win::DT_LEFT | win::DT_WORDBREAK,
                );
            }
        }
    }

    for b in &st.buttons {
        fill(hdc, b.rect, if b.primary { C_GREEN } else { C_BTN });
        text(
            hdc,
            b.label,
            b.rect,
            st.font_body,
            if b.primary { C_WHITE } else { C_TEXT },
            win::DT_CENTER | win::DT_VCENTER | win::DT_SINGLELINE,
        );
    }
    win::EndPaint(hwnd, &ps);
}

fn progress_bar(hdc: win::HDC, r: win::Rect, percent: u32) {
    fill(hdc, r, C_TRACK);
    let w = ((r.right - r.left) * percent.min(100) as i32) / 100;
    if w > 0 {
        fill(hdc, rect(r.left, r.top, r.left + w, r.bottom), C_GREEN);
    }
}

unsafe fn do_install(hwnd: HWND) {
    let st = &mut *STATE;
    st.step = 3;
    st.progress = 20;
    st.status = "准备安装文件…".into();
    build_buttons(st);
    sync_controls(st);
    win::InvalidateRect(hwnd, std::ptr::null(), 1);

    let mut path = PathBuf::from(st.install_dir.trim());
    if path.as_os_str().is_empty() {
        path = PathBuf::from(default_install_dir());
    }
    let self_exe = std::env::current_exe().unwrap_or_default();
    st.progress = 55;
    st.status = "注册系统输入法…".into();
    win::InvalidateRect(hwnd, std::ptr::null(), 1);

    let result = register::install(st.dll_bytes, &self_exe, &path, st.version);
    st.progress = 100;
    match result {
        Ok(()) => {
            st.step = 4;
            st.status = "完成".into();
        }
        Err(e) => {
            st.status = e.clone();
            win::MessageBoxW(
                hwnd,
                win::wide(&e).as_ptr(),
                win::wide("安装失败").as_ptr(),
                0,
            );
        }
    }
    build_buttons(st);
    sync_controls(st);
    win::InvalidateRect(hwnd, std::ptr::null(), 1);
}

unsafe fn do_uninstall(hwnd: HWND) {
    let st = &mut *STATE;
    st.step = 6;
    st.progress = 40;
    st.status = "正在清理系统注册与文件…".into();
    build_buttons(st);
    win::InvalidateRect(hwnd, std::ptr::null(), 1);
    match register::uninstall() {
        Ok(()) => {
            st.step = 7;
            st.status = "输入法已从系统中移除。\n如需再次使用，可重新运行安装程序。".into();
        }
        Err(e) => {
            st.status = e.clone();
            win::MessageBoxW(hwnd, win::wide(&e).as_ptr(), win::wide("卸载失败").as_ptr(), 0);
        }
    }
    st.progress = 100;
    build_buttons(st);
    win::InvalidateRect(hwnd, std::ptr::null(), 1);
}

unsafe fn browse_folder(hwnd: HWND) {
    let st = &mut *STATE;
    let mut title = win::wide("选择安装位置");
    let mut bi = win::BrowseInfoW {
        hwnd_owner: hwnd,
        pidl_root: std::ptr::null(),
        psz_display_name: std::ptr::null(),
        psz_title: title.as_mut_ptr(),
        ul_flags: 0x0000_0001, // BIF_RETURNONLYFSDIRS
        pfn_callback: None,
        lparam: 0,
        i_image: 0,
        psz_edit_path: std::ptr::null(),
        reserved: std::ptr::null(),
    };
    let pidl = win::SHBrowseForFolderW(&mut bi);
    if !pidl.is_null() {
        let mut buf = [0u16; 512];
        if win::SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) != 0 {
            let s = String::from_utf16_lossy(&buf).trim_end_matches('\0').to_string();
            st.install_dir = s.clone();
            win::SetWindowTextW(st.edit_path, win::wide(&s).as_ptr());
        }
        win::CoTaskMemFree(pidl);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        win::WM_ERASEBKGND => 1,
        win::WM_PAINT => {
            paint(hwnd);
            0
        }
        win::WM_CLOSE => {
            win::PostQuitMessage(0);
            0
        }
        win::WM_LBUTTONDOWN => {
            let st = &mut *STATE;
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let in_rect = |r: win::Rect| x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
            if st.step == 0 && in_rect(st.link_rect) {
                win::ShellExecuteW(
                    hwnd,
                    win::wide("open").as_ptr(),
                    win::wide(GITHUB_URL).as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    win::SW_SHOWNORMAL,
                );
                return 0;
            }
            for b in st.buttons.clone() {
                if in_rect(b.rect) {
                    match b.id {
                        ID_CANCEL => win::PostQuitMessage(0),
                        ID_BACK => {
                            st.step = st.step.saturating_sub(1);
                            build_buttons(st);
                            sync_controls(st);
                            win::InvalidateRect(hwnd, std::ptr::null(), 1);
                        }
                        ID_NEXT => {
                            if st.uninstall_mode {
                                do_uninstall(hwnd);
                            } else if st.step == 2 {
                                do_install(hwnd);
                            } else {
                                if st.step == 2 {
                                    let len = win::GetWindowTextLengthW(st.edit_path);
                                    let mut buf = vec![0u16; (len + 1) as usize];
                                    win::GetWindowTextW(st.edit_path, buf.as_mut_ptr(), buf.len() as i32);
                                    st.install_dir = String::from_utf16_lossy(&buf).trim_end_matches('\0').to_string();
                                }
                                st.step += 1;
                                build_buttons(st);
                                sync_controls(st);
                                win::InvalidateRect(hwnd, std::ptr::null(), 1);
                            }
                        }
                        ID_BROWSE => browse_folder(hwnd),
                        _ => {}
                    }
                    return 0;
                }
            }
            0
        }
        win::WM_KEYDOWN => {
            if wparam == win::VK_ESCAPE {
                win::PostQuitMessage(0);
                0
            } else {
                win::DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        _ => win::DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run(
    dll_bytes: &'static [u8],
    edition: &'static str,
    version: &'static str,
    uninstall_mode: bool,
) {
    let mut st = Box::new(State {
        step: if uninstall_mode { 5 } else { 0 },
        uninstall_mode,
        buttons: Vec::new(),
        edit_license: 0,
        edit_path: 0,
        font_title: font(28, win::FW_SEMIBOLD),
        font_head: font(18, win::FW_SEMIBOLD),
        font_body: font(14, win::FW_NORMAL),
        font_small: font(12, win::FW_NORMAL),
        link_rect: rect(0, 0, 0, 0),
        progress: 0,
        status: String::new(),
        install_dir: default_install_dir(),
        edition,
        version,
        dll_bytes,
    });

    unsafe {
        let class_name = win::wide("ShurufaSetupClass");
        let wc = win::WndClassExW {
            cb_size: std::mem::size_of::<win::WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: 0,
            h_icon: 0,
            h_cursor: win::LoadCursorW(0, 32512usize as *const u16), // IDC_ARROW
            hbr_background: 0,
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: 0,
        };
        win::RegisterClassExW(&wc);

        let sx = win::GetSystemMetrics(win::SM_CXSCREEN);
        let sy = win::GetSystemMetrics(win::SM_CYSCREEN);
        let hwnd = win::CreateWindowExW(
            win::WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            win::wide("输入法 安装程序").as_ptr(),
            win::WS_POPUP | win::WS_VISIBLE,
            (sx - W) / 2,
            (sy - H) / 2,
            W,
            H,
            0,
            0,
            0,
            std::ptr::null_mut(),
        );
        if hwnd == 0 {
            return;
        }

        // MIT 许可证只读框
        let license = include_str!("../../../../LICENSE");
        st.edit_license = win::CreateWindowExW(
            0,
            win::wide("EDIT").as_ptr(),
            std::ptr::null(),
            win::WS_CHILD | win::WS_VSCROLL | win::ES_MULTILINE | win::ES_READONLY | win::WS_BORDER,
            36, 178, W - 72, 198,
            hwnd, 0, 0, std::ptr::null_mut(),
        );
        win::SendMessageW(st.edit_license, win::WM_SETFONT, st.font_small as usize, 1);
        win::SetWindowTextW(st.edit_license, win::wide(license).as_ptr());

        // 安装位置输入框
        st.edit_path = win::CreateWindowExW(
            0,
            win::wide("EDIT").as_ptr(),
            std::ptr::null(),
            win::WS_CHILD | win::WS_TABSTOP | win::ES_AUTOHSCROLL | win::WS_BORDER,
            36, 226, W - 150, 36,
            hwnd, 0, 0, std::ptr::null_mut(),
        );
        win::SendMessageW(st.edit_path, win::WM_SETFONT, st.font_body as usize, 1);
        win::SetWindowTextW(st.edit_path, win::wide(&st.install_dir).as_ptr());

        STATE = &mut *st;
        build_buttons(&mut *STATE);
        sync_controls(&*STATE);
        win::ShowWindow(hwnd, win::SW_SHOWNORMAL);
        win::UpdateWindow(hwnd);

        let mut msg = win::Msg::default();
        while win::GetMessageW(&mut msg, 0, 0, 0) > 0 {
            win::TranslateMessage(&msg);
            win::DispatchMessageW(&msg);
        }
        STATE = std::ptr::null_mut();
    }
}
