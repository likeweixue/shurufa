//! 任务栏状态指示：白色方块 + 蓝色「中 / A」图标，左键弹出简洁菜单。
//! 依附于 TSF 宿主线程，不启动额外常驻进程。

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use crate::com::HWND;
use crate::tray_icons::{ICON_EN, ICON_ZH};

const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;

pub const WM_TRAY: u32 = 0x0400 + 20;
pub const CMD_TOGGLE: u32 = 1;
pub const CMD_OPEN_DICT: u32 = 2;
pub const CMD_ABOUT: u32 = 3;
pub const CMD_PUNCT: u32 = 4;
pub const CMD_SETTINGS: u32 = 5;

const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const TPM_RETURNCMD: u32 = 0x0100;
const TPM_LEFTALIGN: u32 = 0x0000;
const MF_STRING: u32 = 0x0000;
const SW_SHOWNORMAL: i32 = 1;

static H_ICON: AtomicIsize = AtomicIsize::new(0);
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static ENGLISH: AtomicBool = AtomicBool::new(false);

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    h_wnd: HWND,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: isize,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: crate::com::Guid,
    h_balloon_icon: isize,
}

#[link(name = "user32")]
extern "system" {
    fn CreateIconFromResourceEx(
        bits: *const u8,
        cb_size: u32,
        f_icon: i32,
        dw_version: u32,
        cx_desired: i32,
        cy_desired: i32,
        u_flags: u32,
    ) -> isize;
    fn DestroyIcon(icon: isize) -> i32;
    fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconDataW) -> i32;
    fn CreatePopupMenu() -> isize;
    fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: isize,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: HWND,
        rect: *const c_void,
    ) -> i32;
    fn DestroyMenu(menu: isize) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleExW(flags: u32, addr: *const u16, module: *mut isize) -> i32;
    fn GetModuleFileNameW(module: isize, buf: *mut u16, size: u32) -> u32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        operation: *const u16,
        file: *const u16,
        params: *const u16,
        directory: *const u16,
        show_cmd: i32,
    ) -> isize;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn icon_from_ico(ico: &[u8]) -> isize {
    if ico.len() < 22 {
        return 0;
    }
    let image = &ico[22..];
    unsafe {
        CreateIconFromResourceEx(
            image.as_ptr(),
            image.len() as u32,
            1,
            0x0003_0000,
            32,
            32,
            0,
        )
    }
}

fn notify_data(hwnd: HWND, english: bool) -> NotifyIconDataW {
    let mut tip = [0u16; 128];
    let label = if english {
        "人民的输入法 · 英文"
    } else {
        "人民的输入法 · 中文（拼音）"
    };
    let w = wide(label);
    let n = w.len().min(tip.len());
    tip[..n].copy_from_slice(&w[..n]);
    NotifyIconDataW {
        cb_size: std::mem::size_of::<NotifyIconDataW>() as u32,
        h_wnd: hwnd,
        u_id: 1,
        u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        u_callback_message: WM_TRAY,
        h_icon: H_ICON.load(Ordering::Acquire),
        sz_tip: tip,
        dw_state: 0,
        dw_state_mask: 0,
        sz_info: [0; 256],
        u_version: 0,
        sz_info_title: [0; 64],
        dw_info_flags: 0,
        guid_item: crate::com::Guid::parse("00000000-0000-0000-0000-000000000000"),
        h_balloon_icon: 0,
    }
}

pub fn install(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    TRAY_HWND.store(hwnd as isize, Ordering::Release);
    unsafe {
        let old = H_ICON.swap(icon_from_ico(ICON_ZH), Ordering::AcqRel);
        if old != 0 {
            DestroyIcon(old);
        }
        let mut data = notify_data(hwnd, ENGLISH.load(Ordering::Acquire));
        Shell_NotifyIconW(NIM_ADD, &mut data);
    }
    crate::statusbar::show();
}

pub fn remove() {
    crate::statusbar::hide();
    let hwnd = TRAY_HWND.swap(0, Ordering::AcqRel) as HWND;
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let mut data = notify_data(hwnd, false);
        Shell_NotifyIconW(NIM_DELETE, &mut data);
        let icon = H_ICON.swap(0, Ordering::AcqRel);
        if icon != 0 {
            DestroyIcon(icon);
        }
    }
}

pub fn set_english(english: bool) {
    ENGLISH.store(english, Ordering::Release);
    let hwnd = TRAY_HWND.load(Ordering::Acquire) as HWND;
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let new_icon = icon_from_ico(if english { ICON_EN } else { ICON_ZH });
        let old = H_ICON.swap(new_icon, Ordering::AcqRel);
        if old != 0 {
            DestroyIcon(old);
        }
        let mut data = notify_data(hwnd, english);
        Shell_NotifyIconW(NIM_MODIFY, &mut data);
    }
    crate::statusbar::refresh();
}

pub fn is_english() -> bool {
    ENGLISH.load(Ordering::Acquire)
}

pub fn handle_message(hwnd: HWND, msg: u32, lparam: i32) {
    if msg != WM_TRAY {
        return;
    }
    let event = (lparam & 0xFFFF) as u32;
    if event != WM_LBUTTONUP && event != WM_RBUTTONUP {
        return;
    }
    unsafe {
        let menu = CreatePopupMenu();
        if menu == 0 {
            return;
        }
        let english = is_english();
        let mode_label = wide(if english { "切换为中文拼音" } else { "切换为英文输入" });
        AppendMenuW(menu, MF_STRING, CMD_TOGGLE as usize, mode_label.as_ptr());
        let punct_label = wide(if crate::statusbar::is_cn_punct() {
            "切换为英文标点"
        } else {
            "切换为中文标点"
        });
        AppendMenuW(menu, MF_STRING, CMD_PUNCT as usize, punct_label.as_ptr());
        let dict_label = wide("打开本地词库目录");
        AppendMenuW(menu, MF_STRING, CMD_OPEN_DICT as usize, dict_label.as_ptr());
        let settings_label = wide("打开设置");
        AppendMenuW(menu, MF_STRING, CMD_SETTINGS as usize, settings_label.as_ptr());
        let about_label = wide("关于 人民的输入法");
        AppendMenuW(menu, MF_STRING, CMD_ABOUT as usize, about_label.as_ptr());

        let mut pos = Point { x: 0, y: 0 };
        GetCursorPos(&mut pos);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN, pos.x, pos.y, 0, hwnd, ptr::null());
        DestroyMenu(menu);
        if cmd != 0 {
            crate::tsf::on_tray_action(cmd as u32);
        }
    }
}

/// 启动同目录下的设置中心（shurufa-settings.exe）。
pub fn open_settings() {
    // 通过 DLL 内某个静态地址反查自身模块句柄，取得安装目录，避免依赖注册表/环境变量。
    static MARKER: u8 = 0;
    let mut module: isize = 0;
    let ok = unsafe {
        GetModuleHandleExW(
            0x0000_0004 | 0x0000_0002, // FROM_ADDRESS | UNCHANGED_REFCOUNT
            &MARKER as *const u8 as *const u16,
            &mut module,
        )
    };
    let mut path = String::new();
    if ok != 0 {
        let mut buf = [0u16; 512];
        let len = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) };
        if len > 0 {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            if let Some(pos) = full.rfind('\\') {
                path = format!("{}\\shurufa-settings.exe", &full[..pos]);
            }
        }
    }
    if path.is_empty() {
        let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        path = format!("{pf}\\Shurufa\\shurufa-settings.exe");
    }
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            wide("open").as_ptr(),
            wide(&path).as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn open_dict_dir() {
    let path = std::env::var("APPDATA")
        .map(|p| format!("{p}\\shurufa"))
        .unwrap_or_else(|_| "".into());
    if path.is_empty() {
        return;
    }
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            wide("open").as_ptr(),
            wide(&path).as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}
