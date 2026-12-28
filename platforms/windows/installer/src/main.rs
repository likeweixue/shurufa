// 测试时保持控制台子系统，便于 cargo test 输出断言结果。
#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::path::PathBuf;

mod register;
mod ui;
mod win;

/// 由 build.rs 在编译期嵌入对应版本（轻量版 / 完全版）的 TSF 宿主 DLL。
const DLL_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/shurufa_windows.dll"));

const EDITION: &str = if cfg!(feature = "full-dict") {
    "完全版（6 万词条）"
} else {
    "轻量版（2200 词条）"
};
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let uninstall = args.iter().any(|a| a == "--uninstall");
    let elevated = args.iter().any(|a| a == "--elevated");
    let silent = args.iter().any(|a| a == "--silent");

    // 静默模式只做注册/注销，不弹界面，供自动化构建验证安装程序的真实注册路径。
    if silent {
        let exe = std::env::current_exe().unwrap_or_default();
        let dir = PathBuf::from(ui::default_install_dir());
        let result = if uninstall {
            register::uninstall()
        } else {
            register::install(DLL_BYTES, &exe, &dir, VERSION)
        };
        if let Err(e) = &result {
            let _ = std::fs::write(std::env::temp_dir().join("shurufa-setup-silent.log"), e);
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }

    if !register::is_admin() && !elevated {
        if let Ok(exe) = std::env::current_exe() {
            let params = if uninstall {
                "--uninstall --elevated"
            } else {
                "--elevated"
            };
            unsafe {
                win::ShellExecuteW(
                    0,
                    win::wide("runas").as_ptr(),
                    win::wide(&exe.to_string_lossy()).as_ptr(),
                    win::wide(params).as_ptr(),
                    std::ptr::null(),
                    win::SW_SHOWNORMAL,
                );
            }
        }
        return;
    }

    ui::run(DLL_BYTES, EDITION, VERSION, uninstall);
}
