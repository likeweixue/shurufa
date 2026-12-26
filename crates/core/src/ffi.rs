//! C ABI 桥接层：供 macOS / Windows / Android / iOS 原生宿主调用。
//!
//! 所有字符串均为 UTF-8，输出写入调用方提供的缓冲区，返回写入字节数（不含结尾 NUL）。
//! 宿主在缓冲区不足时可用返回 0 或按 `strlen` 语义判断；建议预留 >= 256 字节。

use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;

use crate::engine::{Engine, FeedResult};

static VERSION: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

/// 创建引擎实例；`data_dir` 为 NULL 时使用默认配置目录。
///
/// # Safety
/// `data_dir` 必须为有效的 NUL 结尾 C 字符串或 NULL。
#[no_mangle]
pub unsafe extern "C" fn shurufa_engine_new(data_dir: *const c_char) -> *mut c_void {
    let engine = if data_dir.is_null() {
        Engine::new()
    } else {
        let Ok(dir) = CStr::from_ptr(data_dir).to_str() else {
            return ptr::null_mut();
        };
        match Engine::with_data_dir(dir) {
            Ok(e) => e,
            Err(_) => return ptr::null_mut(),
        }
    };
    Box::into_raw(Box::new(engine)) as *mut c_void
}

/// 释放引擎实例。
///
/// # Safety
/// `ptr` 必须来自 `shurufa_engine_new` 且不可重复释放。
#[no_mangle]
pub unsafe extern "C" fn shurufa_engine_free(ptr: *mut c_void) {
    if !ptr.is_null() {
        drop(Box::from_raw(ptr as *mut Engine));
    }
}

/// 输入一个 Unicode 码点（ASCII 按键传其 ASCII 值）。
/// 返回 1 表示直接上屏文本（已写入 `out`），0 表示仍在拼写中。
///
/// # Safety
/// `engine` 必须有效；`out` 非空且 `cap > 0`。
#[no_mangle]
pub unsafe extern "C" fn shurufa_feed(
    engine: *mut c_void,
    codepoint: u32,
    out: *mut u8,
    cap: usize,
) -> i32 {
    let Some(e) = engine_mut(engine) else {
        return -1;
    };
    let Some(ch) = char::from_u32(codepoint) else {
        return -1;
    };
    match e.feed(ch) {
        FeedResult::Composing(_) => 0,
        FeedResult::Commit(text) => {
            write_str(&text, out, cap);
            1
        }
    }
}

/// 批量输入一段文本（例如从宿主一次性传入的 ASCII 串）。
/// 返回上屏文本写入 `out` 的字节数；0 表示本轮无上屏文本（仍在拼写中）。
///
/// # Safety
/// `engine`、`text` 必须有效；`out` 非空且 `cap > 0`。
#[no_mangle]
pub unsafe extern "C" fn shurufa_feed_str(
    engine: *mut c_void,
    text: *const c_char,
    out: *mut u8,
    cap: usize,
) -> usize {
    let (Some(e), Some(s)) = (engine_mut(engine), cstr_str(text)) else {
        return 0;
    };
    let mut committed = String::new();
    for ch in s.chars() {
        if let FeedResult::Commit(t) = e.feed(ch) {
            committed.push_str(&t);
        }
    }
    write_str(&committed, out, cap)
}

/// 退格，返回当前页候选数量。
///
/// # Safety
/// `engine` 必须有效。
#[no_mangle]
pub unsafe extern "C" fn shurufa_backspace(engine: *mut c_void) -> usize {
    engine_mut(engine).map(|e| e.backspace().len()).unwrap_or(0)
}

/// 清空拼写缓冲。
///
/// # Safety
/// `engine` 必须有效。
#[no_mangle]
pub unsafe extern "C" fn shurufa_clear(engine: *mut c_void) {
    if let Some(e) = engine_mut(engine) {
        e.clear();
    }
}

/// 当前拼写串写入 `out`，返回字节数。
///
/// # Safety
/// `engine` 必须有效；`out` 非空且 `cap > 0`。
#[no_mangle]
pub unsafe extern "C" fn shurufa_buffer(engine: *mut c_void, out: *mut u8, cap: usize) -> usize {
    engine_mut(engine)
        .map(|e| write_str(e.buffer(), out, cap))
        .unwrap_or(0)
}

/// 当前页候选数量。
///
/// # Safety
/// `engine` 必须有效。
#[no_mangle]
pub unsafe extern "C" fn shurufa_candidate_count(engine: *mut c_void) -> usize {
    engine_mut(engine)
        .map(|e| e.page_candidates().len())
        .unwrap_or(0)
}

/// 当前页第 `index` 个候选写入 `out`，返回字节数；越界返回 0。
///
/// # Safety
/// `engine` 必须有效；`out` 非空且 `cap > 0`。
#[no_mangle]
pub unsafe extern "C" fn shurufa_candidate_at(
    engine: *mut c_void,
    index: usize,
    out: *mut u8,
    cap: usize,
) -> usize {
    let Some(e) = engine_mut(engine) else {
        return 0;
    };
    let page = e.page_candidates();
    let Some(text) = page.get(index).map(|c| c.text.clone()) else {
        return 0;
    };
    write_str(&text, out, cap)
}

/// 选择当前页第 `index` 个候选，上屏文字写入 `out`，返回字节数。
///
/// # Safety
/// `engine` 必须有效；`out` 非空且 `cap > 0`。
#[no_mangle]
pub unsafe extern "C" fn shurufa_select(
    engine: *mut c_void,
    index: usize,
    out: *mut u8,
    cap: usize,
) -> usize {
    engine_mut(engine)
        .and_then(|e| e.select(index))
        .map(|text| write_str(&text, out, cap))
        .unwrap_or(0)
}

/// 放弃拼写，将拼音串原样上屏，返回字节数。
///
/// # Safety
/// `engine` 必须有效；`out` 非空且 `cap > 0`。
#[no_mangle]
pub unsafe extern "C" fn shurufa_commit_raw(engine: *mut c_void, out: *mut u8, cap: usize) -> usize {
    engine_mut(engine)
        .map(|e| write_str(&e.commit_raw(), out, cap))
        .unwrap_or(0)
}

/// 翻页（`delta` 通常为 1 或 -1），返回新页候选数量。
///
/// # Safety
/// `engine` 必须有效。
#[no_mangle]
pub unsafe extern "C" fn shurufa_flip_page(engine: *mut c_void, delta: i32) -> usize {
    engine_mut(engine)
        .map(|e| e.flip_page(delta).len())
        .unwrap_or(0)
}

/// 添加用户词，成功返回 true。
///
/// # Safety
/// `engine`、`word`、`pinyin` 必须有效。
#[no_mangle]
pub unsafe extern "C" fn shurufa_add_word(
    engine: *mut c_void,
    word: *const c_char,
    pinyin: *const c_char,
) -> bool {
    let (Some(e), Some(w), Some(p)) = (
        engine_mut(engine),
        cstr_str(word),
        cstr_str(pinyin),
    ) else {
        return false;
    };
    e.add_word(w, p).is_ok()
}

/// 保存用户词库到本地磁盘。
///
/// # Safety
/// `engine` 必须有效。
#[no_mangle]
pub unsafe extern "C" fn shurufa_save(engine: *mut c_void) -> bool {
    engine_mut(engine)
        .map(|e| e.save().is_ok())
        .unwrap_or(false)
}

/// 设置模糊音开关。
///
/// # Safety
/// `engine` 必须有效。
#[no_mangle]
pub unsafe extern "C" fn shurufa_set_fuzzy(engine: *mut c_void, enabled: bool) {
    if let Some(e) = engine_mut(engine) {
        let mut cfg = e.config().clone();
        cfg.fuzzy_pinyin = enabled;
        e.set_config(cfg);
    }
}

/// 返回静态版本号字符串（NUL 结尾）。
#[no_mangle]
pub extern "C" fn shurufa_version() -> *const c_char {
    VERSION.as_ptr() as *const c_char
}

unsafe fn engine_mut(ptr: *mut c_void) -> Option<&'static mut Engine> {
    if ptr.is_null() {
        None
    } else {
        Some(&mut *(ptr as *mut Engine))
    }
}

unsafe fn cstr_str(ptr: *const c_char) -> Option<&'static str> {
    if ptr.is_null() {
        None
    } else {
        CStr::from_ptr(ptr).to_str().ok()
    }
}

/// 写入 UTF-8 字符串并补 NUL；返回不含 NUL 的字节数。
unsafe fn write_str(s: &str, out: *mut u8, cap: usize) -> usize {
    if out.is_null() || cap == 0 {
        return 0;
    }
    let bytes = s.as_bytes();
    let n = bytes.len().min(cap - 1);
    ptr::copy_nonoverlapping(bytes.as_ptr(), out, n);
    *out.add(n) = 0;
    n
}

/// 将字符串转为 NUL 结尾的 CString（供宿主测试工具使用）。
pub fn to_cstring(s: &str) -> Option<CString> {
    CString::new(s).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_full_flow() {
        let dir = std::env::temp_dir().join(format!("shurufa_ffi_{}", std::process::id()));
        let c_dir = CString::new(dir.to_str().unwrap()).unwrap();
        unsafe {
            let e = shurufa_engine_new(c_dir.as_ptr());
            assert!(!e.is_null());
            let mut buf = [0u8; 256];
            for ch in "nihao".chars() {
                assert_eq!(shurufa_feed(e, ch as u32, buf.as_mut_ptr(), buf.len()), 0);
            }
            let n = shurufa_buffer(e, buf.as_mut_ptr(), buf.len());
            assert_eq!(std::str::from_utf8(&buf[..n]).unwrap(), "nihao");
            assert!(shurufa_candidate_count(e) > 0);
            let n = shurufa_candidate_at(e, 0, buf.as_mut_ptr(), buf.len());
            assert_eq!(std::str::from_utf8(&buf[..n]).unwrap(), "你好");
            let n = shurufa_select(e, 0, buf.as_mut_ptr(), buf.len());
            assert_eq!(std::str::from_utf8(&buf[..n]).unwrap(), "你好");
            shurufa_engine_free(e);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
