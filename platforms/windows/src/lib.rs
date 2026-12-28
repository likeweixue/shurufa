//! Windows TSF（Text Services Framework）宿主。
//!
//! 与核心引擎通过 `ShurufaSession` 对接，注册为当前用户的中文输入法，
//! 可在任意支持 TSF 的 Windows 应用中输入拼音并显示候选栏。

#[cfg(target_os = "windows")]
mod candidate;
#[cfg(target_os = "windows")]
mod com;
#[cfg(target_os = "windows")]
mod statusbar;
#[cfg(target_os = "windows")]
mod tray;
#[cfg(target_os = "windows")]
mod tray_icons;
#[cfg(target_os = "windows")]
mod tsf;

use shurufa_core::{Engine, FeedResult};

/// 输入法 CLSID：{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}
pub const CLSID_SHURUFA: &str = "{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}";
/// TSF Language Profile GUID：{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}
pub const GUID_PROFILE: &str = "{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}";
/// zh-CN 语言标识
pub const LANGID_ZH_CN: u32 = 0x0804;

const GUID_TFCAT_TIP_KEYBOARD: &str = "{34745C63-B2F0-4784-8B67-5E12C8701A31}";
const GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT: &str = "{25504FB4-7BAB-4BC1-9C69-CF81890F0EF5}";

#[cfg(target_os = "windows")]
pub(crate) const CLSID_SHURUFA_GUID: com::Guid = com::Guid::parse("B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02");

/// 对核心引擎的安全封装，供 TSF COM 对象持有。
pub struct ShurufaSession {
    engine: Engine,
}

impl ShurufaSession {
    pub fn new() -> Self {
        Self {
            engine: Engine::new(),
        }
    }

    /// 处理按键，返回 Some(上屏文本) 或 None（仍在拼写中）。
    pub fn feed(&mut self, ch: char) -> Option<String> {
        match self.engine.feed(ch) {
            FeedResult::Composing(_) => None,
            FeedResult::Commit(text) => Some(text),
        }
    }

    pub fn candidates(&self) -> Vec<String> {
        self.engine
            .page_candidates()
            .into_iter()
            .map(|c| c.text)
            .collect()
    }

    pub fn select(&mut self, index: usize) -> Option<String> {
        let text = self.engine.select(index);
        let _ = self.engine.save();
        text
    }

    pub fn backspace(&mut self) {
        self.engine.backspace();
    }

    pub fn clear(&mut self) {
        self.engine.clear();
    }

    pub fn buffer(&self) -> &str {
        self.engine.buffer()
    }

    pub fn is_composing(&self) -> bool {
        self.engine.is_composing()
    }

    pub fn save(&mut self) -> std::io::Result<()> {
        self.engine.save()
    }

    pub fn flush(&mut self) {
        let _ = self.engine.save();
    }

    pub fn config(&self) -> &shurufa_core::config::Config {
        self.engine.config()
    }

    /// 从磁盘重新读取配置；返回是否变化，不回写文件。
    pub fn reload_config(&mut self) -> bool {
        self.engine.reload_config()
    }

    pub fn config_path(&self) -> std::path::PathBuf {
        self.engine.data_dir().join("config.toml")
    }

    pub fn page(&self) -> usize {
        self.engine.page()
    }

    pub fn page_count(&self) -> usize {
        self.engine.page_count()
    }

    /// 翻页并返回新页候选文本。
    pub fn flip_page(&mut self, delta: i32) -> Vec<String> {
        self.engine
            .flip_page(delta)
            .into_iter()
            .map(|c| c.text)
            .collect()
    }
}

impl Default for ShurufaSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "windows")]
pub use tsf::{DllCanUnloadNow, DllGetClassObject};

#[cfg(target_os = "windows")]
pub mod registry {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    type HKEY = *mut std::ffi::c_void;
    const HKEY_CURRENT_USER: HKEY = 0x8000_0001 as HKEY;
    const KEY_ALL_ACCESS: u32 = 0x000F_003F;
    const KEY_READ: u32 = 0x0002_0019;
    const REG_OPTION_NON_VOLATILE: u32 = 0;
    const REG_SZ: u32 = 1;
    const REG_MULTI_SZ: u32 = 7;
    const REG_DWORD: u32 = 4;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_FILE_NOT_FOUND: i32 = 2;

    #[repr(C)]
    struct SECURITY_ATTRIBUTES {
        n_length: u32,
        lp_security_descriptor: *mut std::ffi::c_void,
        b_inherit_handle: i32,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(
            h_key: HKEY,
            lp_sub_key: *const u16,
            reserved: u32,
            lp_class: *const u16,
            options: u32,
            lp_security_attributes: *const SECURITY_ATTRIBUTES,
            lph_key_result: *mut HKEY,
            lpdw_disposition: *mut u32,
        ) -> i32;
        fn RegOpenKeyExW(
            h_key: HKEY,
            lp_sub_key: *const u16,
            options: u32,
            sam_desired: u32,
            ph_key_result: *mut HKEY,
        ) -> i32;
        fn RegSetValueExW(
            h_key: HKEY,
            lp_value_name: *const u16,
            reserved: u32,
            dw_type: u32,
            lp_data: *const u8,
            cb_data: u32,
        ) -> i32;
        fn RegQueryValueExW(
            h_key: HKEY,
            lp_value_name: *const u16,
            lp_reserved: *mut u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;
        fn RegDeleteTreeW(h_key: HKEY, lp_sub_key: *const u16) -> i32;
        fn RegCloseKey(h_key: HKEY) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleFileNameW(h_module: *mut std::ffi::c_void, lp_filename: *mut u16, n_size: u32) -> u32;
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn set_string(key: HKEY, name: &str, value: &str) -> std::io::Result<()> {
        let name = wide(name);
        let data = wide(value);
        let rc = unsafe {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(rc))
        }
    }

    fn set_dword(key: HKEY, name: &str, value: u32) -> std::io::Result<()> {
        let name = wide(name);
        let rc = unsafe {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_DWORD,
                &value as *const u32 as *const u8,
                4,
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(rc))
        }
    }

    fn set_multi_sz(key: HKEY, name: &str, values: &[&str]) -> std::io::Result<()> {
        let data: Vec<u16> = values
            .iter()
            .flat_map(|s| OsStr::new(s).encode_wide())
            .chain(Some(0))
            .chain(Some(0))
            .collect();
        let name = wide(name);
        let rc = unsafe {
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_MULTI_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(rc))
        }
    }

    fn create_key(path: &str) -> std::io::Result<HKEY> {
        let path = wide(path);
        let mut key: HKEY = ptr::null_mut();
        let mut disposition = 0u32;
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                ptr::null(),
                &mut key,
                &mut disposition,
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(key)
        } else {
            Err(std::io::Error::from_raw_os_error(rc))
        }
    }

    fn get_multi_sz(path: &str, name: &str) -> Vec<String> {
        let mut key: HKEY = ptr::null_mut();
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, KEY_READ, &mut key) }
            != ERROR_SUCCESS
        {
            return Vec::new();
        }
        let mut size = 0u32;
        let mut kind = 0u32;
        let qname = wide(name);
        let rc = unsafe {
            RegQueryValueExW(
                key,
                qname.as_ptr(),
                ptr::null_mut(),
                &mut kind,
                ptr::null_mut(),
                &mut size,
            )
        };
        if rc != ERROR_SUCCESS || kind != REG_MULTI_SZ || size == 0 {
            unsafe { RegCloseKey(key) };
            return Vec::new();
        }
        let mut buf = vec![0u16; (size / 2) as usize];
        let rc = unsafe {
            RegQueryValueExW(
                key,
                qname.as_ptr(),
                ptr::null_mut(),
                &mut kind,
                buf.as_mut_ptr() as *mut u8,
                &mut size,
            )
        };
        unsafe { RegCloseKey(key) };
        if rc != ERROR_SUCCESS {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut cur = Vec::new();
        for u in buf {
            if u == 0 {
                if !cur.is_empty() {
                    out.push(String::from_utf16_lossy(&cur));
                    cur.clear();
                }
            } else {
                cur.push(u);
            }
        }
        out
    }

    /// 把 zh-CN 加入当前用户的已安装语言列表，确保输入法可在设置中启用。
    fn ensure_zh_cn_language() -> std::io::Result<()> {
        let path = "Control Panel\\International\\User Profile";
        let mut langs = get_multi_sz(path, "Languages");
        if !langs.iter().any(|s| s.eq_ignore_ascii_case("zh-CN")) {
            langs.push("zh-CN".into());
        }
        let refs: Vec<&str> = langs.iter().map(String::as_str).collect();
        let key = create_key(path)?;
        let result = set_multi_sz(key, "Languages", &refs);
        unsafe { RegCloseKey(key) };
        result
    }

    /// 注册 COM 组件与 TSF 语言配置文件（仅当前用户，无需管理员权限）。
    pub fn register_with_path(dll_path: &str) -> std::io::Result<()> {
        let clsid_root = format!("Software\\Classes\\CLSID\\{CLSID_SHURUFA}");
        let clsid_key = create_key(&clsid_root)?;
        set_string(clsid_key, "", "输入法 (WorkBuddy & likeweixue)")?;
        unsafe { RegCloseKey(clsid_key) };

        let inproc = format!("{clsid_root}\\InprocServer32");
        let inproc_key = create_key(&inproc)?;
        set_string(inproc_key, "", dll_path)?;
        set_string(inproc_key, "ThreadingModel", "Apartment")?;
        unsafe { RegCloseKey(inproc_key) };

        let tip_root = format!("Software\\Microsoft\\CTF\\TIP\\{CLSID_SHURUFA}");
        let tip_key = create_key(&tip_root)?;
        set_dword(tip_key, "Enable", 1)?;
        unsafe { RegCloseKey(tip_key) };

        let _ = create_key(&format!("{tip_root}\\Category\\{GUID_TFCAT_TIP_KEYBOARD}"))?;
        let _ = create_key(&format!("{tip_root}\\Category\\{GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT}"))?;

        let profile = format!(
            "{tip_root}\\LanguageProfile\\{:08x}\\{GUID_PROFILE}",
            LANGID_ZH_CN
        );
        let profile_key = create_key(&profile)?;
        set_string(profile_key, "DisplayName", "输入法")?;
        set_string(profile_key, "Description", "WorkBuddy & likeweixue 轻量离线拼音输入法")?;
        set_dword(profile_key, "Enable", 1)?;
        unsafe { RegCloseKey(profile_key) };

        ensure_zh_cn_language()?;
        Ok(())
    }

    /// 使用当前 DLL 路径注册。
    pub fn register() -> std::io::Result<()> {
        let mut buf = [0u16; 32768];
        let len = unsafe { GetModuleFileNameW(ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
        if len == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        register_with_path(&path)
    }

    /// 注销当前用户的 COM 组件与 TSF 配置。
    pub fn unregister() -> std::io::Result<()> {
        let mut last = Ok(());
        for path in [
            format!("Software\\Classes\\CLSID\\{CLSID_SHURUFA}"),
            format!("Software\\Microsoft\\CTF\\TIP\\{CLSID_SHURUFA}"),
        ] {
            let wide_path = wide(&path);
            let rc = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide_path.as_ptr()) };
            if rc != ERROR_SUCCESS && rc != ERROR_FILE_NOT_FOUND {
                last = Err(std::io::Error::from_raw_os_error(rc));
            }
        }
        last
    }
}

#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "system" fn DllRegisterServer() -> com::HRESULT {
    match registry::register() {
        Ok(()) => com::S_OK,
        Err(_) => com::E_FAIL,
    }
}

#[cfg(target_os = "windows")]
#[no_mangle]
pub extern "system" fn DllUnregisterServer() -> com::HRESULT {
    match registry::unregister() {
        Ok(()) => com::S_OK,
        Err(_) => com::E_FAIL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_basic_flow() {
        let mut s = ShurufaSession::new();
        for ch in "nihao".chars() {
            assert_eq!(s.feed(ch), None);
        }
        assert!(s.candidates().contains(&"你好".to_string()));
        assert_eq!(s.select(0).as_deref(), Some("你好"));
    }
}
