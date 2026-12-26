//! Windows TSF（Text Services Framework）宿主基础模块。
//!
//! 当前进度：核心引擎接入 + TSF 注册表注册/反注册；
//! `ITfTextInputProcessor` / `ITfKeyEventSink` 等 COM 接口实现将在后续版本补齐。

use shurufa_core::{Engine, FeedResult};

/// 输入法 CLSID：{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}
pub const CLSID_SHURUFA: &str = "{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}";
/// TSF Language Profile GUID：{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}
pub const GUID_PROFILE: &str = "{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}";
/// zh-CN 语言标识
pub const LANGID_ZH_CN: u32 = 0x0804;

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

    pub fn flush(&mut self) {
        let _ = self.engine.save();
    }
}

impl Default for ShurufaSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "windows")]
pub mod registry {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    type HKEY = *mut std::ffi::c_void;
    const HKEY_CURRENT_USER: HKEY = 0x8000_0001 as HKEY;
    const KEY_ALL_ACCESS: u32 = 0x000F_003F;
    const REG_OPTION_NON_VOLATILE: u32 = 0;
    const REG_SZ: u32 = 1;
    const REG_DWORD: u32 = 4;
    const ERROR_SUCCESS: i32 = 0;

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
        fn RegSetValueExW(
            h_key: HKEY,
            lp_value_name: *const u16,
            reserved: u32,
            dw_type: u32,
            lp_data: *const u8,
            cb_data: u32,
        ) -> i32;
        fn RegDeleteTreeW(h_key: HKEY, lp_sub_key: *const u16) -> i32;
        fn RegCloseKey(h_key: HKEY) -> i32;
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

    /// 在当前用户下注册 TSF 输入法（无需管理员权限）。
    pub fn register() -> std::io::Result<()> {
        let base = format!(
            "Software\\Microsoft\\CTF\\TIP\\{CLSID_SHURUFA}\\LanguageProfile\\{LANGID_ZH_CN:08x}\\{GUID_PROFILE}"
        );
        let key = create_key(&base)?;
        set_string(key, "DisplayName", "输入法")?;
        set_dword(key, "Enable", 1)?;
        unsafe { RegCloseKey(key) };
        Ok(())
    }

    /// 注销当前用户的 TSF 输入法。
    pub fn unregister() -> std::io::Result<()> {
        let path = wide(&format!("Software\\Microsoft\\CTF\\TIP\\{CLSID_SHURUFA}"));
        let rc = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()) };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(rc))
        }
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
