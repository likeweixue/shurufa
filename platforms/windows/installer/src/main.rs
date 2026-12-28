#![windows_subsystem = "windows"]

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
