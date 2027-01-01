//! 零第三方依赖 Win32 FFI 声明。

#![allow(non_camel_case_types, dead_code)]

use std::ffi::c_void;

pub type HWND = isize;
pub type HDC = isize;
pub type HFONT = isize;
pub type HBRUSH = isize;
pub type HICON = isize;
pub type HMENU = isize;
pub type HKEY = isize;
pub type HANDLE = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type ATOM = u16;
pub type DWORD = u32;

pub const S_OK: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_SHOW: i32 = 5;
pub const SW_HIDE: i32 = 0;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_CTLCOLOREDIT: u32 = 0x0133;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const VK_RETURN: usize = 0x0D;
pub const VK_ESCAPE: usize = 0x1B;

pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_BORDER: u32 = 0x0080_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const ES_MULTILINE: u32 = 0x0004;
pub const ES_READONLY: u32 = 0x0800;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const TRANSPARENT: i32 = 1;
pub const DEFAULT_CHARSET: u32 = 1;
pub const FW_NORMAL: i32 = 400;
pub const FW_MEDIUM: i32 = 500;
pub const FW_SEMIBOLD: i32 = 600;
pub const DT_LEFT: u32 = 0x0000;
pub const DT_CENTER: u32 = 0x0001;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_WORDBREAK: u32 = 0x0010;
pub const DT_CALCRECT: u32 = 0x0400;
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;

pub const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002;
pub const KEY_WRITE: u32 = 0x0002_0006;
pub const KEY_READ: u32 = 0x0002_0019;
pub const REG_SZ: u32 = 1;
pub const REG_DWORD: u32 = 4;
pub const ERROR_SUCCESS: i32 = 0;

pub const MF_STRING: u32 = 0x0000;
pub const TPM_RETURNCMD: u32 = 0x0100;
pub const TPM_LEFTALIGN: u32 = 0x0000;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
pub struct WndClassExW {
    pub cb_size: u32,
    pub style: u32,
    pub lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    pub cb_cls_extra: i32,
    pub cb_wnd_extra: i32,
    pub h_instance: HANDLE,
    pub h_icon: HICON,
    pub h_cursor: HANDLE,
    pub hbr_background: HBRUSH,
    pub lpsz_menu_name: *const u16,
    pub lpsz_class_name: *const u16,
    pub h_icon_sm: HICON,
}

#[repr(C)]
#[derive(Default)]
pub struct PaintStruct {
    pub hdc: HDC,
    pub f_erase: i32,
    pub rc_paint: Rect,
    pub f_restore: i32,
    pub f_inc_update: i32,
    pub rc_bounds: Rect,
    pub h_update: HANDLE,
    pub f_erase_bk: i32,
    pub rgb_bk: u32,
}

#[repr(C)]
#[derive(Default)]
pub struct Msg {
    pub hwnd: HWND,
    pub message: u32,
    pub wparam: WPARAM,
    pub lparam: LPARAM,
    pub time: u32,
    pub pt: Point,
}

#[repr(C)]
pub struct BrowseInfoW {
    pub hwnd_owner: HWND,
    pub pidl_root: *const c_void,
    pub psz_display_name: *const u16,
    pub psz_title: *const u16,
    pub ul_flags: u32,
    pub pfn_callback: Option<unsafe extern "system" fn(HWND, u32, LPARAM, LPARAM) -> i32>,
    pub lparam: LPARAM,
    pub i_image: i32,
    pub psz_edit_path: *const u16,
    pub reserved: *const c_void,
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(wc: *const WndClassExW) -> ATOM;
    pub fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        instance: HANDLE,
        param: *mut c_void,
    ) -> HWND;
    pub fn DestroyWindow(hwnd: HWND) -> i32;
    pub fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    pub fn UpdateWindow(hwnd: HWND) -> i32;
    pub fn GetMessageW(msg: *mut Msg, hwnd: HWND, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(msg: *const Msg) -> i32;
    pub fn DispatchMessageW(msg: *const Msg) -> LRESULT;
    pub fn PostQuitMessage(code: i32);
    pub fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    pub fn LoadCursorW(instance: HANDLE, cursor_name: *const u16) -> HANDLE;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn SetWindowPos(
        hwnd: HWND,
        after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    pub fn GetClientRect(hwnd: HWND, rect: *mut Rect) -> i32;
    pub fn GetWindowRect(hwnd: HWND, rect: *mut Rect) -> i32;
    pub fn BeginPaint(hwnd: HWND, ps: *mut PaintStruct) -> HDC;
    pub fn EndPaint(hwnd: HWND, ps: *const PaintStruct) -> i32;
    pub fn FillRect(hdc: HDC, rect: *const Rect, brush: HBRUSH) -> i32;
    pub fn FrameRect(hdc: HDC, rect: *const Rect, brush: HBRUSH) -> i32;
    pub fn DrawTextW(
        hdc: HDC,
        text: *const u16,
        count: i32,
        rect: *mut Rect,
        flags: u32,
    ) -> i32;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetTextColor(hdc: HDC, color: u32) -> u32;
    pub fn SelectObject(hdc: HDC, obj: HANDLE) -> HANDLE;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    pub fn InvalidateRect(hwnd: HWND, rect: *const Rect, erase: i32) -> i32;
    pub fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, flags: u32) -> i32;
    pub fn SendMessageW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    pub fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    pub fn SetWindowTextW(hwnd: HWND, text: *const u16) -> i32;
    pub fn SetForegroundWindow(hwnd: HWND) -> i32;
    pub fn SetFocus(hwnd: HWND) -> HWND;
    pub fn GetKeyState(n_virt_key: i32) -> i16;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(menu: HMENU, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenu(
        menu: HMENU,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: HWND,
        rect: *const Rect,
    ) -> i32;
    pub fn DestroyMenu(menu: HMENU) -> i32;
    pub fn ClientToScreen(hwnd: HWND, point: *mut Point) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateSolidBrush(color: u32) -> HBRUSH;
    pub fn DeleteObject(obj: HANDLE) -> i32;
    pub fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> HFONT;
}

#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(
        hwnd: HWND,
        operation: *const u16,
        file: *const u16,
        params: *const u16,
        directory: *const u16,
        show_cmd: i32,
    ) -> HANDLE;
    pub fn SHBrowseForFolderW(info: *mut BrowseInfoW) -> *mut c_void;
    pub fn SHGetPathFromIDListW(pidl: *const c_void, path: *mut u16) -> i32;
    pub fn CoTaskMemFree(ptr: *mut c_void);
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegCreateKeyExW(
        key: HKEY,
        sub_key: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        access: u32,
        security: *const c_void,
        result: *mut HKEY,
        disposed: *mut u32,
    ) -> i32;
    pub fn RegSetValueExW(
        key: HKEY,
        name: *const u16,
        reserved: u32,
        value_type: u32,
        data: *const u8,
        size: u32,
    ) -> i32;
    pub fn RegDeleteTreeW(key: HKEY, sub_key: *const u16) -> i32;
    pub fn RegQueryValueExW(
        key: HKEY,
        name: *const u16,
        reserved: *mut u32,
        value_type: *mut u32,
        data: *mut u8,
        size: *mut u32,
    ) -> i32;
    pub fn RegCloseKey(key: HKEY) -> i32;
    pub fn OpenProcessToken(process: HANDLE, access: u32, token: *mut HANDLE) -> i32;
    pub fn GetTokenInformation(
        token: HANDLE,
        info_class: u32,
        info: *mut c_void,
        info_len: u32,
        returned: *mut u32,
    ) -> i32;
    pub fn CheckTokenMembership(
        token: HANDLE,
        sid: *const c_void,
        is_member: *mut i32,
    ) -> i32;
    pub fn AllocateAndInitializeSid(
        identifier_authority: *const u8,
        sub_authority_count: u8,
        s1: u32,
        s2: u32,
        s3: u32,
        s4: u32,
        s5: u32,
        s6: u32,
        s7: u32,
        s8: u32,
        sid: *mut *mut c_void,
    ) -> i32;
    pub fn FreeSid(sid: *mut c_void) -> *mut c_void;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn CloseHandle(handle: HANDLE) -> i32;
    pub fn LoadLibraryW(name: *const u16) -> HANDLE;
    pub fn GetProcAddress(module: HANDLE, name: *const u8) -> isize;
    pub fn FreeLibrary(module: HANDLE) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    pub fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> i32;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        clsid: *const Guid,
        outer: *mut c_void,
        clsctx: u32,
        iid: *const Guid,
        out: *mut *mut c_void,
    ) -> i32;
}

/// input.dll 无公开导入库，需通过 LoadLibraryW / GetProcAddress 动态调用。
pub type InstallLayoutOrTipFn = unsafe extern "system" fn(*const u16, u32) -> i32;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// 兼容 `XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX` 与带花括号的 `{XXXX...}` 两种写法。
    /// 注册表路径与 TIP_ID 需要花括号形式，COM 接口需要裸 GUID 字节，二者必须解析一致。
    pub fn parse(s: &str) -> Self {
        let s = s.trim().trim_start_matches('{').trim_end_matches('}');
        let b = s.as_bytes();
        debug_assert_eq!(b.len(), 36, "GUID 格式不合法: {s}");
        let hex = |i: usize| -> u8 {
            let Some(&c) = b.get(i) else {
                return 0;
            };
            match c {
                b'0'..=b'9' => c - b'0',
                b'a'..=b'f' => c - b'a' + 10,
                b'A'..=b'F' => c - b'A' + 10,
                _ => 0,
            }
        };
        let u32_at = |i: usize| -> u32 {
            ((hex(i) as u32) << 28)
                | ((hex(i + 1) as u32) << 24)
                | ((hex(i + 2) as u32) << 20)
                | ((hex(i + 3) as u32) << 16)
                | ((hex(i + 4) as u32) << 12)
                | ((hex(i + 5) as u32) << 8)
                | ((hex(i + 6) as u32) << 4)
                | (hex(i + 7) as u32)
        };
        let u16_at = |i: usize| -> u16 {
            ((hex(i) as u16) << 12)
                | ((hex(i + 1) as u16) << 8)
                | ((hex(i + 2) as u16) << 4)
                | (hex(i + 3) as u16)
        };
        let d4 = [
            (hex(19) << 4) | hex(20),
            (hex(21) << 4) | hex(22),
            hex(24) << 4 | hex(25),
            hex(26) << 4 | hex(27),
            hex(28) << 4 | hex(29),
            hex(30) << 4 | hex(31),
            hex(32) << 4 | hex(33),
            hex(34) << 4 | hex(35),
        ];
        Self {
            data1: u32_at(0),
            data2: u16_at(9),
            data3: u16_at(14),
            data4: d4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Guid;

    #[test]
    fn guid_parse_accepts_braces() {
        let plain = Guid::parse("B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02");
        let braced = Guid::parse("{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}");
        assert_eq!(plain, braced);
        assert_eq!(plain.data1, 0xB7A4_E2C1);
        assert_eq!(plain.data2, 0x9D3F);
        assert_eq!(plain.data3, 0x4E58);
        assert_eq!(plain.data4, [0x8A, 0x21, 0x6F, 0x1C, 0x4D, 0x9B, 0x7E, 0x02]);
        assert_eq!(
            Guid::parse("{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}").data1,
            0x3C8F_1A56
        );
    }
}
