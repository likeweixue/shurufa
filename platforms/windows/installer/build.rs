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
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("shurufa_windows.dll");
    fs::copy(&dll, &out).unwrap_or_else(|e| panic!("复制 DLL {} 失败：{e}", dll.display()));
}
