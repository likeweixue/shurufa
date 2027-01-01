//! 最小 COM 基础设施（不依赖 windows-rs，保持零第三方依赖）。

use std::ffi::c_void;
use std::ptr;

pub type HRESULT = i32;
pub type ULONG = u32;
pub type DWORD = u32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type HWND = *mut c_void;

pub const S_OK: HRESULT = 0;
pub const S_FALSE: HRESULT = 1;
pub const E_FAIL: HRESULT = -2147467259; // 0x80004005
pub const E_NOINTERFACE: HRESULT = -2147467262; // 0x80004002
pub const E_POINTER: HRESULT = -2147467261; // 0x80004003
pub const E_INVALIDARG: HRESULT = -2147024809; // 0x80070057
pub const E_UNEXPECTED: HRESULT = -2147418113; // 0x8000FFFF
pub const CLASS_E_NOAGGREGATION: HRESULT = -2147221232; // 0x80040110
pub const CLASS_E_CLASSNOTAVAILABLE: HRESULT = -2147221231; // 0x80040111
pub const CO_E_NOTINITIALIZED: HRESULT = -2147221225; // 0x80040116

/// Win32 GUID，内存布局与 C 的 GUID 完全一致。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

const fn hex_digit(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        b'A'..=b'F' => b - b'A' + 10,
        _ => 0,
    }
}

const fn hex_byte(b: &[u8], i: usize) -> u8 {
    (hex_digit(b[i]) << 4) | hex_digit(b[i + 1])
}

const fn hex_u16(b: &[u8], i: usize) -> u16 {
    ((hex_byte(b, i) as u16) << 8) | hex_byte(b, i + 2) as u16
}

const fn hex_u32(b: &[u8], i: usize) -> u32 {
    ((hex_u16(b, i) as u32) << 16) | hex_u16(b, i + 4) as u32
}

impl Guid {
    /// 解析标准 GUID 字符串，如 "AA80E7F7-2021-11D2-93E0-0060B067B86E"。
    pub const fn parse(s: &str) -> Self {
        let b = s.as_bytes();
        assert!(b.len() == 36, "invalid GUID length");
        Self {
            data1: hex_u32(b, 0),
            data2: hex_u16(b, 9),
            data3: hex_u16(b, 14),
            data4: [
                hex_byte(b, 19),
                hex_byte(b, 21),
                hex_byte(b, 24),
                hex_byte(b, 26),
                hex_byte(b, 28),
                hex_byte(b, 30),
                hex_byte(b, 32),
                hex_byte(b, 34),
            ],
        }
    }
}

pub type QueryInterfaceFn =
    unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> HRESULT;
pub type AddRefFn = unsafe extern "system" fn(*mut c_void) -> ULONG;
pub type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> ULONG;

#[repr(C)]
pub struct IUnknownVtbl {
    pub query_interface: QueryInterfaceFn,
    pub add_ref: AddRefFn,
    pub release: ReleaseFn,
}

#[repr(C)]
pub struct IUnknown {
    pub lp_vtbl: *const IUnknownVtbl,
}

pub trait ComInterface: Sized {
    const IID: Guid;
    /// 所有 COM 接口虚表的前三项都是 IUnknown，可直接转换。
    unsafe fn unknown_vtbl(ptr: *mut Self) -> &'static IUnknownVtbl;
}

impl ComInterface for IUnknown {
    const IID: Guid = Guid::parse("00000000-0000-0000-C000-000000000046");
    unsafe fn unknown_vtbl(ptr: *mut Self) -> &'static IUnknownVtbl {
        &*(*ptr).lp_vtbl
    }
}

/// 持有 COM 引用计数的智能指针。
pub struct ComPtr<T: ComInterface> {
    ptr: *mut T,
}

impl<T: ComInterface> ComPtr<T> {
    /// 接管调用方已有的一个引用计数。
    pub fn from_raw(ptr: *mut T) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self { ptr })
        }
    }

    /// 对**借用**的 COM 指针新增一份引用并返回持有者。
    ///
    /// 直接把借用指针包成 `from_raw` 再 `clone()` 是错误的：`clone()` 加的引用会
    /// 被临时对象析构抵消，最终反而多调用一次 `Release()`。
    pub unsafe fn add_ref_from_raw(ptr: *mut T) -> Option<Self> {
        if ptr.is_null() {
            return None;
        }
        ((*T::unknown_vtbl(ptr)).add_ref)(ptr as *mut c_void);
        Some(Self { ptr })
    }

    pub fn as_ptr(&self) -> *mut T {
        self.ptr
    }

    pub fn query_interface<U: ComInterface>(&self) -> Option<ComPtr<U>> {
        let mut out: *mut c_void = ptr::null_mut();
        let hr = unsafe {
            ((*T::unknown_vtbl(self.ptr)).query_interface)(
                self.ptr as *mut c_void,
                &U::IID,
                &mut out,
            )
        };
        if hr == S_OK && !out.is_null() {
            ComPtr::from_raw(out as *mut U)
        } else {
            None
        }
    }
}

impl<T: ComInterface> Clone for ComPtr<T> {
    fn clone(&self) -> Self {
        unsafe {
            ((*T::unknown_vtbl(self.ptr)).add_ref)(self.ptr as *mut c_void);
        }
        Self { ptr: self.ptr }
    }
}

impl<T: ComInterface> Drop for ComPtr<T> {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                ((*T::unknown_vtbl(self.ptr)).release)(self.ptr as *mut c_void);
            }
        }
    }
}

/// 生成 COM 接口结构体与虚表；方法顺序必须与 SDK 的 IDL 一致。
macro_rules! com_iface {
    ($name:ident, $vtbl:ident, $iid:expr, { $($field:ident : $ty:ty,)* }) => {
        #[repr(C)]
        pub struct $vtbl {
            pub query_interface: $crate::com::QueryInterfaceFn,
            pub add_ref: $crate::com::AddRefFn,
            pub release: $crate::com::ReleaseFn,
            $( pub $field: $ty, )*
        }
        #[repr(C)]
        pub struct $name {
            pub lp_vtbl: *const $vtbl,
        }
        impl $crate::com::ComInterface for $name {
            const IID: $crate::com::Guid = $iid;
            unsafe fn unknown_vtbl(ptr: *mut Self) -> &'static $crate::com::IUnknownVtbl {
                &*((*ptr).lp_vtbl as *const $crate::com::IUnknownVtbl)
            }
        }
    };
}

pub(crate) use com_iface;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_parse() {
        assert_eq!(
            Guid::parse("AA80E7F7-2021-11D2-93E0-0060B067B86E"),
            Guid {
                data1: 0xAA80_E7F7,
                data2: 0x2021,
                data3: 0x11D2,
                data4: [0x93, 0xE0, 0x00, 0x60, 0xB0, 0x67, 0xB8, 0x6E],
            }
        );
    }
}
