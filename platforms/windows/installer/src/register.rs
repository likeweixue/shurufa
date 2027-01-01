//! Windows 原生安装/卸载：HKLM COM + TSF TIP 注册 + 用户输入法启用 + 卸载登记。
//! 全部通过 Win32 API 完成，不落地任何 PowerShell 脚本，避免被误认为流氓软件。

use std::ffi::c_void;
use std::fs;
use std::path::Path;

use crate::win::{self, Guid};

pub const CLSID_STR: &str = "{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}";
pub const PROFILE_STR: &str = "{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}";
const TIP_ID: &str = "0804:{B7A4E2C1-9D3F-4E58-8A21-6F1C4D9B7E02}{3C8F1A56-2B74-4D90-A5E3-7C1B9F2D6A84}";
const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\ShurufaIME";
const APP_NAME: &str = "人民的输入法 (WorkBuddy & likeweixue)";
/// 由 build.rs 嵌入的设置中心（本地类型检查时为空）。
const SETTINGS_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/shurufa-settings.exe"));

#[repr(C)]
struct IUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct ProfilesVtbl {
    unk: IUnknownVtbl,
    register: unsafe extern "system" fn(*mut c_void, *const Guid) -> i32,
    unregister: unsafe extern "system" fn(*mut c_void, *const Guid) -> i32,
    add_language_profile: unsafe extern "system" fn(
        *mut c_void, *const Guid, u16, *const Guid, *const u16, u32, *const u16, u32, u32,
    ) -> i32,
    remove_language_profile:
        unsafe extern "system" fn(*mut c_void, *const Guid, u16, *const Guid) -> i32,
    _slot4: usize,
    _slot5: usize,
    _slot6: usize,
    _slot7: usize,
    _slot8: usize,
    _slot9: usize,
    _slot10: usize,
    _slot11: usize,
    _slot12: usize,
    _slot13: usize,
    enable_language_profile:
        unsafe extern "system" fn(*mut c_void, *const Guid, u16, *const Guid, i32) -> i32,
    _slot15: usize,
    enable_language_profile_by_default:
        unsafe extern "system" fn(*mut c_void, *const Guid, u16, *const Guid, i32) -> i32,
}

#[repr(C)]
struct CategoryVtbl {
    unk: IUnknownVtbl,
    register_category:
        unsafe extern "system" fn(*mut c_void, *const Guid, *const Guid, *const Guid) -> i32,
    unregister_category:
        unsafe extern "system" fn(*mut c_void, *const Guid, *const Guid, *const Guid) -> i32,
}

#[repr(C)]
struct ComObject<T> {
    lp_vtbl: *const T,
}

unsafe fn release_profiles(obj: *mut ComObject<ProfilesVtbl>) {
    if !obj.is_null() {
        ((*(*obj).lp_vtbl).unk.release)(obj as *mut c_void);
    }
}

unsafe fn release_category(obj: *mut ComObject<CategoryVtbl>) {
    if !obj.is_null() {
        ((*(*obj).lp_vtbl).unk.release)(obj as *mut c_void);
    }
}

fn reg_set(key: win::HKEY, name: &str, value: &str) -> Result<(), String> {
    let data = win::wide(value);
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
    let rc = unsafe {
        win::RegSetValueExW(
            key,
            win::wide(name).as_ptr(),
            0,
            win::REG_SZ,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    };
    if rc == win::ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("写入注册表 {name} 失败 ({rc})"))
    }
}

fn reg_create(path: &str) -> Result<win::HKEY, String> {
    let mut key: win::HKEY = 0;
    let rc = unsafe {
        win::RegCreateKeyExW(
            win::HKEY_LOCAL_MACHINE,
            win::wide(path).as_ptr(),
            0,
            std::ptr::null(),
            0,
            win::KEY_WRITE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if rc == win::ERROR_SUCCESS {
        Ok(key)
    } else {
        Err(format!("创建注册表项 {path} 失败 ({rc})，请确认以管理员身份运行"))
    }
}

pub fn is_admin() -> bool {
    unsafe {
        let mut token: win::HANDLE = 0;
        if win::OpenProcessToken(-1, 0x0008, &mut token) == 0 {
            return false;
        }
        let mut sid: *mut c_void = std::ptr::null_mut();
        // SECURITY_NT_AUTHORITY = {0,0,0,0,0,5}; SECURITY_BUILTIN_DOMAIN_RID=32; DOMAIN_ALIAS_RID_ADMINS=544
        let auth: [u8; 6] = [0, 0, 0, 0, 0, 5];
        let ok = win::AllocateAndInitializeSid(
            auth.as_ptr(),
            2,
            32,
            544,
            0,
            0,
            0,
            0,
            0,
            0,
            &mut sid,
        );
        let mut member = 0i32;
        if ok != 0 {
            win::CheckTokenMembership(token, sid, &mut member);
            win::FreeSid(sid);
        }
        win::CloseHandle(token);
        member != 0
    }
}

fn register_com_and_tsf(dll_path: &Path, add: bool) -> Result<(), String> {
    let clsid = Guid::parse(CLSID_STR);
    let profile = Guid::parse(PROFILE_STR);
    let clsid_key_path = format!(r"Software\Classes\CLSID\{CLSID_STR}");

    if add {
        let key = reg_create(&clsid_key_path)?;
        reg_set(key, "", APP_NAME)?;
        unsafe { win::RegCloseKey(key) };
        let inproc = reg_create(&format!(r"{clsid_key_path}\InprocServer32"))?;
        reg_set(inproc, "", &dll_path.to_string_lossy())?;
        reg_set(inproc, "ThreadingModel", "Apartment")?;
        unsafe { win::RegCloseKey(inproc) };
    }

    unsafe {
        win::CoInitializeEx(std::ptr::null_mut(), 2); // COINIT_APARTMENTTHREADED
    }

    let c_profiles = Guid::parse("33C53A50-F456-4884-B049-85FD643ECFED");
    let i_profiles = Guid::parse("1F02B6C5-7842-4EE6-8A0B-9A24183A95CA");
    let c_cat = Guid::parse("A4B544A1-438D-4B41-9325-869523E2D6C7");
    let i_cat = Guid::parse("C3ACEFB5-F69D-4905-938F-FCADCF4BE830");
    let cat_keyboard = Guid::parse("34745C63-B2F0-4784-8B67-5E12C8701A31");

    unsafe {
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = win::CoCreateInstance(&c_cat, std::ptr::null_mut(), 1, &i_cat, &mut raw);
        if hr == win::S_OK && !raw.is_null() {
            let cat = raw as *mut ComObject<CategoryVtbl>;
            let vtbl = &*(*cat).lp_vtbl;
            if add {
                (vtbl.register_category)(raw, &clsid, &cat_keyboard, &clsid);
            } else {
                (vtbl.unregister_category)(raw, &clsid, &cat_keyboard, &clsid);
            }
            release_category(cat);
        }

        raw = std::ptr::null_mut();
        let hr = win::CoCreateInstance(&c_profiles, std::ptr::null_mut(), 1, &i_profiles, &mut raw);
        if hr == win::S_OK && !raw.is_null() {
            let profiles = raw as *mut ComObject<ProfilesVtbl>;
            let vtbl = &*(*profiles).lp_vtbl;
            let desc = win::wide("人民的输入法");
            if add {
                (vtbl.register)(raw, &clsid);
                (vtbl.add_language_profile)(
                    raw, &clsid, 0x0804, &profile, desc.as_ptr(), (desc.len() - 1) as u32,
                    std::ptr::null(), 0, 0,
                );
                (vtbl.enable_language_profile)(raw, &clsid, 0x0804, &profile, 1);
                (vtbl.enable_language_profile_by_default)(raw, &clsid, 0x0804, &profile, 1);
            } else {
                (vtbl.remove_language_profile)(raw, &clsid, 0x0804, &profile);
                (vtbl.unregister)(raw, &clsid);
            }
            release_profiles(profiles);
        }
        win::CoUninitialize();
    }

    // 把 TIP 加入/移出当前用户的输入法列表（动态加载 input.dll）
    unsafe {
        let lib = win::LoadLibraryW(win::wide("input.dll").as_ptr());
        if lib != 0 {
            let proc = win::GetProcAddress(lib, b"InstallLayoutOrTip\0".as_ptr());
            if proc != 0 {
                let f: win::InstallLayoutOrTipFn = std::mem::transmute(proc);
                f(win::wide(TIP_ID).as_ptr(), if add { 0 } else { 1 });
            }
            win::FreeLibrary(lib);
        }
    }

    if !add {
        let _ = unsafe {
            win::RegDeleteTreeW(
                win::HKEY_LOCAL_MACHINE,
                win::wide(&format!(r"SOFTWARE\Microsoft\CTF\TIP\{CLSID_STR}")).as_ptr(),
            )
        };
        let _ = unsafe {
            win::RegDeleteTreeW(
                win::HKEY_LOCAL_MACHINE,
                win::wide(&clsid_key_path).as_ptr(),
            )
        };
    }
    Ok(())
}

pub fn install(dll_bytes: &[u8], self_exe: &Path, target_dir: &Path, version: &str) -> Result<(), String> {
    fs::create_dir_all(target_dir).map_err(|e| format!("创建目录失败：{e}"))?;
    let dll_path = target_dir.join("shurufa_windows.dll");
    let uninstall_exe = target_dir.join("uninstall.exe");
    fs::write(&dll_path, dll_bytes).map_err(|e| format!("写入核心 DLL 失败：{e}"))?;
    fs::copy(self_exe, &uninstall_exe).map_err(|e| format!("写入卸载程序失败：{e}"))?;
    if !SETTINGS_BYTES.is_empty() {
        fs::write(target_dir.join("shurufa-settings.exe"), SETTINGS_BYTES)
            .map_err(|e| format!("写入设置中心失败：{e}"))?;
    }

    // 先清理一次旧注册（含旧版本可能残留的错误 GUID 项），再按正确的 CLSID 重新注册，
    // 保证重复安装 / 覆盖安装是幂等的。
    register_com_and_tsf(&dll_path, false)?;
    register_com_and_tsf(&dll_path, true)?;

    let key = reg_create(UNINSTALL_KEY)?;
    reg_set(key, "DisplayName", APP_NAME)?;
    reg_set(key, "DisplayVersion", version)?;
    reg_set(key, "Publisher", "WorkBuddy & likeweixue")?;
    reg_set(key, "InstallLocation", &target_dir.to_string_lossy())?;
    reg_set(
        key,
        "UninstallString",
        &format!("\"{}\" --uninstall", uninstall_exe.display()),
    )?;
    reg_set(key, "DisplayIcon", &dll_path.to_string_lossy())?;
    reg_set(key, "NoModify", "1")?;
    reg_set(key, "NoRepair", "1")?;
    unsafe { win::RegCloseKey(key) };
    Ok(())
}

pub fn uninstall() -> Result<(), String> {
    let mut dir: Option<std::path::PathBuf> = None;
    unsafe {
        let mut key: win::HKEY = 0;
        if win::RegCreateKeyExW(
            win::HKEY_LOCAL_MACHINE,
            win::wide(UNINSTALL_KEY).as_ptr(),
            0,
            std::ptr::null(),
            0,
            win::KEY_READ,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        ) == win::ERROR_SUCCESS
        {
            let mut buf = [0u16; 512];
            let mut len = (buf.len() * 2) as u32;
            if win::RegQueryValueExW(
                key,
                win::wide("InstallLocation").as_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                buf.as_mut_ptr() as *mut u8,
                &mut len,
            ) == win::ERROR_SUCCESS
            {
                let s = String::from_utf16_lossy(&buf[..(len as usize / 2)]);
                dir = Some(std::path::PathBuf::from(s.trim_end_matches('\0')));
            }
            win::RegCloseKey(key);
        }
    }

    register_com_and_tsf(Path::new(""), false)?;
    unsafe {
        win::RegDeleteTreeW(
            win::HKEY_LOCAL_MACHINE,
            win::wide(UNINSTALL_KEY).as_ptr(),
        );
    }

    if let Some(dir) = dir {
        for name in ["shurufa_windows.dll", "uninstall.exe", "shurufa-settings.exe"] {
            let _ = fs::remove_file(dir.join(name));
        }
        let _ = fs::remove_dir(&dir);
    }
    Ok(())
}
