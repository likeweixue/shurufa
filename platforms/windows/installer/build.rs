use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=SHURUFA_DLL_PATH");
    let raw = env::var("SHURUFA_DLL_PATH")
        .expect("请设置 SHURUFA_DLL_PATH 指向编译好的 shurufa_windows.dll");
    let dll = PathBuf::from(&raw);
    let dll = if dll.is_absolute() {
        dll
    } else {
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join(dll)
    };
    println!("cargo:rerun-if-changed={}", dll.display());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let out = out_dir.join("shurufa_windows.dll");
    fs::copy(&dll, &out).unwrap_or_else(|e| panic!("复制 DLL {} 失败：{e}", dll.display()));

    // 设置中心 exe 由安装程序内嵌并写到安装目录；本地仅做类型检查时允许省略。
    println!("cargo:rerun-if-env-changed=SHURUFA_SETTINGS_PATH");
    let settings_out = out_dir.join("shurufa-settings.exe");
    if let Ok(raw) = env::var("SHURUFA_SETTINGS_PATH") {
        let p = PathBuf::from(&raw);
        let p = if p.is_absolute() {
            p
        } else {
            PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join(p)
        };
        println!("cargo:rerun-if-changed={}", p.display());
        fs::copy(&p, &settings_out)
            .unwrap_or_else(|e| panic!("复制设置程序 {} 失败：{e}", p.display()));
    } else {
        fs::write(&settings_out, b"").unwrap();
    }
}
