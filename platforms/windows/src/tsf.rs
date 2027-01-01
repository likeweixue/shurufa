//! Windows TSF（Text Services Framework）文本服务实现。
//!
//! 通过 C ABI/COM 虚表直接对接系统，不引入第三方 crate：
//! `ITfTextInputProcessor` + `ITfTextInputProcessorEx` + `ITfKeyEventSink`
//! + `ITfThreadMgrEventSink` + `ITfCompositionSink`，配合 `CandidateWindow`
//! 实现在任意支持 TSF 的应用中输入拼音、显示编码与候选词。

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::candidate::{CandidateWindow, Rect, CLICK_NEXT_PAGE, CLICK_PREV_PAGE};
use crate::com::{
    com_iface, Guid, ComInterface, ComPtr, HRESULT, LPARAM, ULONG, WPARAM, E_FAIL, E_INVALIDARG,
    E_NOINTERFACE, E_POINTER, S_OK,
};
use crate::ShurufaSession;

// ---------- IID / CLSID ----------

pub const IID_IUNKNOWN: Guid = Guid::parse("00000000-0000-0000-C000-000000000046");
pub const IID_ICLASS_FACTORY: Guid = Guid::parse("00000001-0000-0000-C000-000000000046");
pub const IID_ITF_TEXT_INPUT_PROCESSOR: Guid = Guid::parse("AA80E7F7-2021-11D2-93E0-0060B067B86E");
pub const IID_ITF_TEXT_INPUT_PROCESSOR_EX: Guid = Guid::parse("AA80E7F9-2021-11D2-93E0-0060B067B86E");
pub const IID_ITF_KEY_EVENT_SINK: Guid = Guid::parse("AA80E7F5-2021-11D2-93E0-0060B067B86E");
pub const IID_ITF_COMPOSITION_SINK: Guid = Guid::parse("A781718C-579A-4B15-A280-32B8577ACC5E");
pub const IID_ITF_THREAD_MGR_EVENT_SINK: Guid = Guid::parse("AA80E80E-2021-11D2-93E0-0060B067B86E");
pub const IID_ITF_KEYSTROKE_MGR: Guid = Guid::parse("AA80E7F0-2021-11D2-93E0-0060B067B86E");
pub const IID_ITF_SOURCE: Guid = Guid::parse("4EA48A35-60AE-446F-8FD6-E6A8D82459F7");
pub const IID_ITF_CONTEXT_COMPOSITION: Guid = Guid::parse("D40C8AAE-AC92-4FC7-9A11-0EE0E23AA39B");
pub const IID_ITF_EDIT_SESSION: Guid = Guid::parse("AA80E803-2021-11D2-93E0-0060B067B86E");
pub const IID_ITF_THREAD_MGR: Guid = Guid::parse("AA80E801-2021-11D2-93E0-0060B067B86E");

const TF_DEFAULT_SELECTION: u32 = 0xFFFF_FFFF;
// TF_ES_ASYNCDONTCARE = 0x0：由 TSF 决定同步或异步执行编辑会话
const TF_ES_ASYNCDONTCARE: u32 = 0x0;
const TF_ES_READWRITE: u32 = 0x6;
const TF_AE_END: u32 = 2;

const VK_BACK: u32 = 0x08;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_SPACE: u32 = 0x20;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_1: u32 = 0x31;
const VK_9: u32 = 0x39;
const VK_A: u32 = 0x41;
const VK_Z: u32 = 0x5A;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_MENU: i32 = 0x12;
const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;
const VK_NUMPAD1: u32 = 0x61;
const VK_NUMPAD9: u32 = 0x69;
const VK_OEM_1: u32 = 0xBA; // ;:
const VK_OEM_COMMA: u32 = 0xBC; // ,<
const VK_OEM_PERIOD: u32 = 0xBE; // .>
const VK_OEM_2: u32 = 0xBF; // /?
const VK_OEM_3: u32 = 0xC0; // `~
const VK_OEM_4: u32 = 0xDB; // [{
const VK_OEM_5: u32 = 0xDC; // \|
const VK_OEM_6: u32 = 0xDD; // ]}
const VK_OEM_7: u32 = 0xDE; // '"

// ---------- TSF 接口虚表（只声明到实际调用的方法槽位） ----------

#[repr(C)]
pub struct TfSelectionStyle {
    pub ase: u32,
    pub f_interim_char: i32,
}

#[repr(C)]
pub struct TfSelection {
    pub range: *mut ITfRange,
    pub style: TfSelectionStyle,
}

pub type RequestEditSessionFn = unsafe extern "system" fn(
    *mut ITfContext,
    u32,
    *mut ITfEditSession,
    u32,
    *mut HRESULT,
) -> HRESULT;
pub type GetSelectionFn = unsafe extern "system" fn(
    *mut ITfContext,
    u32,
    u32,
    u32,
    *mut TfSelection,
    *mut u32,
) -> HRESULT;
pub type SetSelectionFn =
    unsafe extern "system" fn(*mut ITfContext, u32, u32, *const TfSelection) -> HRESULT;
pub type GetActiveViewFn = unsafe extern "system" fn(*mut ITfContext, *mut *mut ITfContextView) -> HRESULT;
pub type GetTextExtFn = unsafe extern "system" fn(
    *mut ITfContextView,
    u32,
    *mut ITfRange,
    *mut Rect,
    *mut i32,
) -> HRESULT;
pub type SetTextFn = unsafe extern "system" fn(
    *mut ITfRange,
    u32,
    u32,
    *const u16,
    i32,
) -> HRESULT;
pub type StartCompositionFn = unsafe extern "system" fn(
    *mut ITfContextComposition,
    u32,
    *mut ITfRange,
    *mut ITfCompositionSink,
    *mut *mut ITfComposition,
) -> HRESULT;
pub type GetRangeFn = unsafe extern "system" fn(*mut ITfComposition, *mut *mut ITfRange) -> HRESULT;
pub type EndCompositionFn = unsafe extern "system" fn(*mut ITfComposition, u32) -> HRESULT;
pub type AdviseKeyEventSinkFn =
    unsafe extern "system" fn(*mut ITfKeystrokeMgr, u32, *mut ITfKeyEventSink, i32) -> HRESULT;
pub type UnadviseKeyEventSinkFn = unsafe extern "system" fn(*mut ITfKeystrokeMgr, u32) -> HRESULT;
pub type AdviseSinkFn =
    unsafe extern "system" fn(*mut ITfSource, *const Guid, *mut c_void, *mut u32) -> HRESULT;
pub type UnadviseSinkFn = unsafe extern "system" fn(*mut ITfSource, u32) -> HRESULT;
pub type DoEditSessionFn = unsafe extern "system" fn(*mut ITfEditSession, u32) -> HRESULT;
pub type GetFocusFn = unsafe extern "system" fn(*mut ITfThreadMgr, *mut *mut ITfDocumentMgr) -> HRESULT;
pub type GetTopFn = unsafe extern "system" fn(*mut ITfDocumentMgr, *mut *mut ITfContext) -> HRESULT;

com_iface!(
    ITfThreadMgr,
    ITfThreadMgrVtbl,
    IID_ITF_THREAD_MGR,
    {
        activate: usize,
        deactivate: usize,
        create_document_mgr: usize,
        enum_document_mgrs: usize,
        get_focus: GetFocusFn,
    }
);

com_iface!(
    ITfDocumentMgr,
    ITfDocumentMgrVtbl,
    Guid::parse("AA80E7F4-2021-11D2-93E0-0060B067B86E"),
    {
        create_context: usize,
        push: usize,
        pop: usize,
        get_top: GetTopFn,
    }
);

com_iface!(
    ITfContext,
    ITfContextVtbl,
    Guid::parse("AA80E7FD-2021-11D2-93E0-0060B067B86E"),
    {
        request_edit_session: RequestEditSessionFn,
        in_write_session: usize,
        get_selection: GetSelectionFn,
        set_selection: SetSelectionFn,
        get_start: usize,
        get_end: usize,
        get_active_view: GetActiveViewFn,
    }
);

com_iface!(
    ITfContextView,
    ITfContextViewVtbl,
    Guid::parse("2433BF8E-0F9B-435C-BA2C-180611978C30"),
    {
        get_range_from_point: usize,
        get_text_ext: GetTextExtFn,
    }
);

com_iface!(
    ITfRange,
    ITfRangeVtbl,
    Guid::parse("AA80E7FF-2021-11D2-93E0-0060B067B86E"),
    {
        get_text: usize,
        set_text: SetTextFn,
    }
);

com_iface!(
    ITfContextComposition,
    ITfContextCompositionVtbl,
    IID_ITF_CONTEXT_COMPOSITION,
    {
        start_composition: StartCompositionFn,
    }
);

com_iface!(
    ITfComposition,
    ITfCompositionVtbl,
    Guid::parse("20168D64-5A8F-4A5A-B7BD-CFA29F4D0FD9"),
    {
        get_range: GetRangeFn,
        shift_start: usize,
        shift_end: usize,
        end_composition: EndCompositionFn,
    }
);

com_iface!(
    ITfKeystrokeMgr,
    ITfKeystrokeMgrVtbl,
    IID_ITF_KEYSTROKE_MGR,
    {
        advise_key_event_sink: AdviseKeyEventSinkFn,
        unadvise_key_event_sink: UnadviseKeyEventSinkFn,
    }
);

com_iface!(
    ITfSource,
    ITfSourceVtbl,
    IID_ITF_SOURCE,
    {
        advise_sink: AdviseSinkFn,
        unadvise_sink: UnadviseSinkFn,
    }
);

// ---------- 文本服务自身实现的接口虚表 ----------

#[repr(C)]
pub struct ITfTextInputProcessorVtbl {
    pub query_interface: crate::com::QueryInterfaceFn,
    pub add_ref: crate::com::AddRefFn,
    pub release: crate::com::ReleaseFn,
    pub activate: unsafe extern "system" fn(*mut c_void, *mut ITfThreadMgr, u32) -> HRESULT,
    pub deactivate: unsafe extern "system" fn(*mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct ITfTextInputProcessorExVtbl {
    pub query_interface: crate::com::QueryInterfaceFn,
    pub add_ref: crate::com::AddRefFn,
    pub release: crate::com::ReleaseFn,
    pub activate: unsafe extern "system" fn(*mut c_void, *mut ITfThreadMgr, u32) -> HRESULT,
    pub deactivate: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    pub activate_ex: unsafe extern "system" fn(*mut c_void, *mut ITfThreadMgr, u32, u32) -> HRESULT,
}

#[repr(C)]
pub struct ITfKeyEventSinkVtbl {
    pub query_interface: crate::com::QueryInterfaceFn,
    pub add_ref: crate::com::AddRefFn,
    pub release: crate::com::ReleaseFn,
    pub on_set_focus: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
    pub on_test_key_down: unsafe extern "system" fn(
        *mut c_void,
        *mut ITfContext,
        WPARAM,
        LPARAM,
        *mut i32,
    ) -> HRESULT,
    pub on_test_key_up: unsafe extern "system" fn(
        *mut c_void,
        *mut ITfContext,
        WPARAM,
        LPARAM,
        *mut i32,
    ) -> HRESULT,
    pub on_key_down: unsafe extern "system" fn(
        *mut c_void,
        *mut ITfContext,
        WPARAM,
        LPARAM,
        *mut i32,
    ) -> HRESULT,
    pub on_key_up: unsafe extern "system" fn(
        *mut c_void,
        *mut ITfContext,
        WPARAM,
        LPARAM,
        *mut i32,
    ) -> HRESULT,
    pub on_preserved_key: unsafe extern "system" fn(*mut c_void, *mut ITfContext, *const Guid, *mut i32) -> HRESULT,
}

#[repr(C)]
pub struct ITfCompositionSinkVtbl {
    pub query_interface: crate::com::QueryInterfaceFn,
    pub add_ref: crate::com::AddRefFn,
    pub release: crate::com::ReleaseFn,
    pub on_composition_terminated:
        unsafe extern "system" fn(*mut c_void, u32, *mut ITfComposition) -> HRESULT,
}

#[repr(C)]
pub struct ITfThreadMgrEventSinkVtbl {
    pub query_interface: crate::com::QueryInterfaceFn,
    pub add_ref: crate::com::AddRefFn,
    pub release: crate::com::ReleaseFn,
    pub on_init_document_mgr: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    pub on_uninit_document_mgr: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    pub on_set_focus: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT,
    pub on_push_context: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    pub on_pop_context: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
}

#[repr(C)]
pub struct ITfEditSessionVtbl {
    pub query_interface: crate::com::QueryInterfaceFn,
    pub add_ref: crate::com::AddRefFn,
    pub release: crate::com::ReleaseFn,
    pub do_edit_session: DoEditSessionFn,
}

#[repr(C)]
pub struct ITfTextInputProcessor {
    pub lp_vtbl: *const ITfTextInputProcessorVtbl,
}
#[repr(C)]
pub struct ITfTextInputProcessorEx {
    pub lp_vtbl: *const ITfTextInputProcessorExVtbl,
}
#[repr(C)]
pub struct ITfKeyEventSink {
    pub lp_vtbl: *const ITfKeyEventSinkVtbl,
}
#[repr(C)]
pub struct ITfCompositionSink {
    pub lp_vtbl: *const ITfCompositionSinkVtbl,
}
#[repr(C)]
pub struct ITfThreadMgrEventSink {
    pub lp_vtbl: *const ITfThreadMgrEventSinkVtbl,
}
#[repr(C)]
pub struct ITfEditSession {
    pub lp_vtbl: *const ITfEditSessionVtbl,
}
#[repr(C)]
pub struct IClassFactory {
    pub lp_vtbl: *const IClassFactoryVtbl,
}

#[repr(C)]
pub struct IClassFactoryVtbl {
    pub query_interface: crate::com::QueryInterfaceFn,
    pub add_ref: crate::com::AddRefFn,
    pub release: crate::com::ReleaseFn,
    pub create_instance: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *const Guid,
        *mut *mut c_void,
    ) -> HRESULT,
    pub lock_server: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
}

/// 所有对外暴露的接口头部都是 { lp_vtbl, owner }。
#[repr(C)]
struct ComPart<V> {
    lp_vtbl: *const V,
    owner: *mut TextService,
}

#[repr(C)]
struct AnyPart {
    lp_vtbl: *const c_void,
    owner: *mut TextService,
}

unsafe fn owner_of(this: *mut c_void) -> &'static mut TextService {
    &mut *(*(this as *const AnyPart)).owner
}

// ---------- 全局状态 ----------

static ACTIVE_SERVICE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static LOCK_COUNT: AtomicU32 = AtomicU32::new(0);
static OBJECT_COUNT: AtomicU32 = AtomicU32::new(0);

// ---------- 编辑会话动作 ----------

enum EditAction {
    /// 更新拼写串（编码上屏为 composition 文本）。
    Update(String),
    /// 提交最终文本并结束 composition。
    Commit(String),
    /// 取消 composition 并清空拼写串。
    Cancel,
}

#[repr(C)]
struct EditSession {
    lp_vtbl: *const ITfEditSessionVtbl,
    ref_count: u32,
    service: *mut TextService,
    /// EditSession 自己持有一份 context 引用，避免异步执行时上下文已被释放。
    context: *mut ITfContext,
    action: Option<EditAction>,
}

impl Drop for EditSession {
    fn drop(&mut self) {
        unsafe {
            if !self.context.is_null() {
                ((*ITfContext::unknown_vtbl(self.context)).release)(self.context as *mut c_void);
                self.context = ptr::null_mut();
            }
            if !self.service.is_null() {
                let base = self.service;
                self.service = ptr::null_mut();
                release(&mut (*base).tip as *mut _ as *mut c_void);
            }
        }
    }
}

static V_EDIT_SESSION: ITfEditSessionVtbl = ITfEditSessionVtbl {
    query_interface: edit_query_interface,
    add_ref: edit_add_ref,
    release: edit_release,
    do_edit_session: edit_do_edit_session,
};

unsafe extern "system" fn edit_query_interface(
    this: *mut c_void,
    riid: *const Guid,
    out: *mut *mut c_void,
) -> HRESULT {
    crate::guard(E_FAIL, || unsafe {
        if riid.is_null() || out.is_null() {
            return E_POINTER;
        }
        *out = ptr::null_mut();
        let iid = *riid;
        if iid == IID_IUNKNOWN || iid == IID_ITF_EDIT_SESSION {
            *out = this;
            edit_add_ref(this);
            S_OK
        } else {
            E_NOINTERFACE
        }
    })
}

unsafe extern "system" fn edit_add_ref(this: *mut c_void) -> ULONG {
    let es = &mut *(this as *mut EditSession);
    es.ref_count = es.ref_count.saturating_add(1);
    es.ref_count
}

unsafe extern "system" fn edit_release(this: *mut c_void) -> ULONG {
    crate::guard(0, || unsafe {
        let es = &mut *(this as *mut EditSession);
        es.ref_count = es.ref_count.saturating_sub(1);
        let count = es.ref_count;
        if count == 0 {
            drop(Box::from_raw(this as *mut EditSession));
        }
        count
    })
}

unsafe fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe fn set_selection_to(context: &ComPtr<ITfContext>, range: *mut ITfRange) {
    let sel = TfSelection {
        range,
        style: TfSelectionStyle {
            ase: TF_AE_END,
            f_interim_char: 0,
        },
    };
    ((*(*context.as_ptr()).lp_vtbl).set_selection)(context.as_ptr(), 1, 1, &sel);
}

unsafe fn composition_range(tsf: &TextService) -> Option<ComPtr<ITfRange>> {
    let comp = tsf.composition.as_ref()?;
    let mut range: *mut ITfRange = ptr::null_mut();
    let hr = ((*(*comp.as_ptr()).lp_vtbl).get_range)(comp.as_ptr(), &mut range);
    if hr == S_OK {
        ComPtr::from_raw(range)
    } else {
        None
    }
}

/// 取输入光标在屏幕上的矩形。
///
/// `ITfContextView` 不是 `ITfContext` 上可 QueryInterface 的接口，
/// 必须通过 `ITfContext::GetActiveView()` 取得；此前误用 QI 恒失败，
/// 候选栏因此一直被放在屏幕左上角 (0,0)。
unsafe fn caret_rect(context: &ComPtr<ITfContext>, ec: u32, range: *mut ITfRange) -> Rect {
    let mut rect = Rect::default();
    let mut raw_view: *mut ITfContextView = ptr::null_mut();
    let hr = ((*(*context.as_ptr()).lp_vtbl).get_active_view)(context.as_ptr(), &mut raw_view);
    if hr != S_OK || raw_view.is_null() {
        return rect;
    }
    if let Some(view) = ComPtr::from_raw(raw_view) {
        let mut clipped = 0i32;
        let hr = ((*(*view.as_ptr()).lp_vtbl).get_text_ext)(
            view.as_ptr(),
            ec,
            range,
            &mut rect,
            &mut clipped,
        );
        // 某些应用（如 Chromium）会给出全 0 或负坐标，交给上层兜底。
        if hr != S_OK || (rect.right == 0 && rect.bottom == 0) {
            return Rect::default();
        }
    }
    rect
}

unsafe extern "system" fn edit_do_edit_session(
    this: *mut ITfEditSession,
    ec: u32,
) -> HRESULT {
    crate::guard(E_FAIL, || unsafe { edit_do_edit_session_inner(this, ec) })
}

unsafe fn edit_do_edit_session_inner(this: *mut ITfEditSession, ec: u32) -> HRESULT {
    let es = &*(this as *const EditSession);
    let tsf = &mut *es.service;
    // EditSession 自己持有一份 context 引用；这里再临时加一份供本次会话使用。
    let Some(context) = ComPtr::add_ref_from_raw(es.context) else {
        return E_INVALIDARG;
    };
    let Some(action) = es.action.as_ref() else {
        return E_FAIL;
    };

    match action {
        EditAction::Update(preedit) => {
            if tsf.composition.is_none() {
                let mut sel = TfSelection {
                    range: ptr::null_mut(),
                    style: TfSelectionStyle {
                        ase: TF_AE_END,
                        f_interim_char: 0,
                    },
                };
                let mut fetched = 0u32;
                let hr = ((*(*context.as_ptr()).lp_vtbl).get_selection)(
                    context.as_ptr(),
                    ec,
                    TF_DEFAULT_SELECTION,
                    1,
                    &mut sel,
                    &mut fetched,
                );
                if hr != S_OK || sel.range.is_null() {
                    return E_FAIL;
                }
                let initial = ComPtr::from_raw(sel.range).unwrap();
                if let Some(cc) = context.query_interface::<ITfContextComposition>() {
                    let mut comp: *mut ITfComposition = ptr::null_mut();
                    let sink = &tsf.comp_sink as *const _ as *mut ITfCompositionSink;
                    let hr = ((*(*cc.as_ptr()).lp_vtbl).start_composition)(
                        cc.as_ptr(),
                        ec,
                        initial.as_ptr(),
                        sink,
                        &mut comp,
                    );
                    if hr == S_OK {
                        tsf.composition = ComPtr::from_raw(comp);
                    }
                }
            }
            if tsf.composition.is_none() {
                return E_FAIL;
            }
            let text = wide(preedit);
            if let Some(range) = composition_range(tsf) {
                let hr = ((*(*range.as_ptr()).lp_vtbl).set_text)(
                    range.as_ptr(),
                    ec,
                    0,
                    text.as_ptr(),
                    text.len() as i32 - 1,
                );
                if hr != S_OK {
                    return hr;
                }
                set_selection_to(&context, range.as_ptr());
                tsf.last_rect = caret_rect(&context, ec, range.as_ptr());
            }
            S_OK
        }
        EditAction::Commit(text) => {
            let wide_text = wide(text);
            if let Some(range) = composition_range(tsf) {
                ((*(*range.as_ptr()).lp_vtbl).set_text)(
                    range.as_ptr(),
                    ec,
                    0,
                    wide_text.as_ptr(),
                    wide_text.len() as i32 - 1,
                );
                set_selection_to(&context, range.as_ptr());
                if let Some(comp) = tsf.composition.take() {
                    ((*(*comp.as_ptr()).lp_vtbl).end_composition)(comp.as_ptr(), ec);
                }
            } else {
                let mut sel = TfSelection {
                    range: ptr::null_mut(),
                    style: TfSelectionStyle {
                        ase: TF_AE_END,
                        f_interim_char: 0,
                    },
                };
                let mut fetched = 0u32;
                if ((*(*context.as_ptr()).lp_vtbl).get_selection)(
                    context.as_ptr(),
                    ec,
                    TF_DEFAULT_SELECTION,
                    1,
                    &mut sel,
                    &mut fetched,
                ) == S_OK
                    && !sel.range.is_null()
                {
                    let r = ComPtr::from_raw(sel.range).unwrap();
                    ((*(*r.as_ptr()).lp_vtbl).set_text)(
                        r.as_ptr(),
                        ec,
                        0,
                        wide_text.as_ptr(),
                        wide_text.len() as i32 - 1,
                    );
                    set_selection_to(&context, r.as_ptr());
                }
            }
            S_OK
        }
        EditAction::Cancel => {
            if let Some(range) = composition_range(tsf) {
                ((*(*range.as_ptr()).lp_vtbl).set_text)(range.as_ptr(), ec, 0, ptr::null(), 0);
                if let Some(comp) = tsf.composition.take() {
                    ((*(*comp.as_ptr()).lp_vtbl).end_composition)(comp.as_ptr(), ec);
                }
            }
            S_OK
        }
    }
}

// ---------- 自定义快捷键匹配 ----------

fn is_ctrl_vk(vk: u32) -> bool {
    matches!(vk, 0x11 | 0xA2 | 0xA3)
}
fn is_shift_vk(vk: u32) -> bool {
    matches!(vk, 0x10 | 0xA0 | 0xA1)
}
fn is_alt_vk(vk: u32) -> bool {
    matches!(vk, 0x12 | 0xA4 | 0xA5)
}
fn is_win_vk(vk: u32) -> bool {
    matches!(vk, 0x5B | 0x5C)
}

fn is_modifier_key(vk: u32) -> bool {
    is_ctrl_vk(vk) || is_shift_vk(vk) || is_alt_vk(vk) || is_win_vk(vk)
}

/// 快捷键是否只由修饰键组成（如 `ctrl+shift`）。
/// 这类组合走「按下记录、抬起触发」路径，且不吞修饰键，避免破坏 Ctrl+Shift+C 等。
fn shortcut_is_modifier_only(spec: &str) -> bool {
    let mut has_mod = false;
    for tok in spec.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        match tok.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "ctl" | "alt" | "shift" | "win" | "super" | "meta" => {
                has_mod = true
            }
            _ => return false,
        }
    }
    has_mod
}

fn key_token_to_vk(k: &str) -> Option<u32> {
    if k.len() == 1 {
        let b = k.as_bytes()[0].to_ascii_lowercase();
        if b.is_ascii_lowercase() {
            return Some(b.to_ascii_uppercase() as u32);
        }
        if b.is_ascii_digit() {
            return Some(b as u32);
        }
        return None;
    }
    match k {
        "space" => Some(0x20),
        "enter" | "return" => Some(0x0D),
        "tab" => Some(0x09),
        "esc" | "escape" => Some(0x1B),
        _ => None,
    }
}

fn modifier_held(which: u32) -> bool {
    unsafe {
        let down = |vk: i32| GetKeyState(vk) < 0;
        match which {
            0 => down(VK_CONTROL) || down(0xA2) || down(0xA3),
            1 => down(VK_MENU) || down(0xA4) || down(0xA5),
            2 => down(VK_SHIFT) || down(0xA0) || down(0xA1),
            3 => down(VK_LWIN as i32) || down(VK_RWIN as i32),
            _ => false,
        }
    }
}

/// 判断组合键配置（如 `ctrl+shift`、`ctrl+space`）是否在本次按键触发。
fn shortcut_matches(spec: &str, vk: u32) -> bool {
    let spec = spec.trim().to_ascii_lowercase();
    if spec.is_empty() {
        return false;
    }
    let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
    let mut key: Option<u32> = None;
    for tok in spec.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        match tok {
            "ctrl" | "control" | "ctl" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            "win" | "super" | "meta" => win = true,
            other => {
                if let Some(code) = key_token_to_vk(other) {
                    key = Some(code);
                }
            }
        }
    }
    if ctrl && !(modifier_held(0) || is_ctrl_vk(vk)) {
        return false;
    }
    if alt && !(modifier_held(1) || is_alt_vk(vk)) {
        return false;
    }
    if shift && !(modifier_held(2) || is_shift_vk(vk)) {
        return false;
    }
    if win && !(modifier_held(3) || is_win_vk(vk)) {
        return false;
    }
    match key {
        Some(code) => vk == code,
        None => {
            let modifier_count = ctrl as u8 + alt as u8 + shift as u8 + win as u8;
            if modifier_count < 2 {
                return false;
            }
            is_ctrl_vk(vk) || is_shift_vk(vk) || is_alt_vk(vk) || is_win_vk(vk)
        }
    }
}

// ---------- TextService ----------

pub struct TextService {
    pub tip: ComPart<ITfTextInputProcessorVtbl>,
    pub tip_ex: ComPart<ITfTextInputProcessorExVtbl>,
    pub key: ComPart<ITfKeyEventSinkVtbl>,
    pub comp_sink: ComPart<ITfCompositionSinkVtbl>,
    pub thread_sink: ComPart<ITfThreadMgrEventSinkVtbl>,
    ref_count: ULONG,
    thread_mgr: Option<ComPtr<ITfThreadMgr>>,
    keystroke_mgr: Option<ComPtr<ITfKeystrokeMgr>>,
    source: Option<ComPtr<ITfSource>>,
    thread_sink_cookie: u32,
    client_id: u32,
    session: ShurufaSession,
    context: Option<ComPtr<ITfContext>>,
    composition: Option<ComPtr<ITfComposition>>,
    candidate: CandidateWindow,
    last_rect: Rect,
    active: bool,
    cfg_stamp: u64,
    last_cfg_check: Instant,
    /// 快捷键触发节流，避免长按重复切换。
    last_shortcut: Option<Instant>,
    /// 修饰键组合已按下（等待抬起触发快捷键）。
    shortcut_pending: bool,
}

impl TextService {
    fn new() -> Box<Self> {
        OBJECT_COUNT.fetch_add(1, Ordering::AcqRel);
        let mut boxed = Box::new(Self {
            tip: ComPart { lp_vtbl: &V_TIP, owner: ptr::null_mut() },
            tip_ex: ComPart { lp_vtbl: &V_TIP_EX, owner: ptr::null_mut() },
            key: ComPart { lp_vtbl: &V_KEY, owner: ptr::null_mut() },
            comp_sink: ComPart { lp_vtbl: &V_COMP_SINK, owner: ptr::null_mut() },
            thread_sink: ComPart { lp_vtbl: &V_THREAD_SINK, owner: ptr::null_mut() },
            ref_count: 1,
            thread_mgr: None,
            keystroke_mgr: None,
            source: None,
            thread_sink_cookie: 0,
            client_id: 0,
            session: ShurufaSession::new(),
            context: None,
            composition: None,
            candidate: CandidateWindow::new(),
            last_rect: Rect::default(),
            active: false,
            cfg_stamp: 0,
            last_cfg_check: Instant::now() - Duration::from_millis(500),
            last_shortcut: None,
            shortcut_pending: false,
        });
        let base = &mut *boxed as *mut Self;
        boxed.tip.owner = base;
        boxed.tip_ex.owner = base;
        boxed.key.owner = base;
        boxed.comp_sink.owner = base;
        boxed.thread_sink.owner = base;
        boxed
    }

    fn activate(&mut self, ptim: *mut ITfThreadMgr, tid: u32) -> HRESULT {
        if ptim.is_null() {
            return E_INVALIDARG;
        }
        // 对借用的线程管理器指针新增一份引用（不能 from_raw+clone，会多 Release 一次）。
        let Some(mgr) = (unsafe { ComPtr::add_ref_from_raw(ptim) }) else {
            return E_FAIL;
        };
        self.deactivate();
        self.thread_mgr = Some(mgr.clone());
        self.client_id = tid;
        self.keystroke_mgr = mgr.query_interface::<ITfKeystrokeMgr>();
        if let Some(keys) = &self.keystroke_mgr {
            let sink = &mut self.key as *mut _ as *mut ITfKeyEventSink;
            unsafe { ((*(*keys.as_ptr()).lp_vtbl).advise_key_event_sink)(keys.as_ptr(), tid, sink, 1) };
        }
        self.source = mgr.query_interface::<ITfSource>();
        if let Some(src) = &self.source {
            let sink = &mut self.thread_sink as *mut _ as *mut c_void;
            unsafe {
                ((*(*src.as_ptr()).lp_vtbl).advise_sink)(
                    src.as_ptr(),
                    &IID_ITF_THREAD_MGR_EVENT_SINK,
                    sink,
                    &mut self.thread_sink_cookie,
                )
            };
        }
        self.active = true;
        self.sync_config();
        self.candidate.show_tray();
        ACTIVE_SERVICE.store(self as *mut Self as *mut c_void, Ordering::Release);
        crate::candidate::SELECT_CALLBACK
            .store(TextService::on_candidate_selected as *mut c_void, Ordering::Release);
        S_OK
    }

    fn deactivate(&mut self) {
        crate::tray::remove();
        ACTIVE_SERVICE.store(ptr::null_mut(), Ordering::Release);
        crate::candidate::SELECT_CALLBACK.store(ptr::null_mut(), Ordering::Release);
        if let Some(keys) = &self.keystroke_mgr {
            unsafe { ((*(*keys.as_ptr()).lp_vtbl).unadvise_key_event_sink)(keys.as_ptr(), self.client_id) };
        }
        if let Some(src) = &self.source {
            if self.thread_sink_cookie != 0 {
                unsafe { ((*(*src.as_ptr()).lp_vtbl).unadvise_sink)(src.as_ptr(), self.thread_sink_cookie) };
                self.thread_sink_cookie = 0;
            }
        }
        self.candidate.destroy();
        self.composition = None;
        self.context = None;
        self.keystroke_mgr = None;
        self.source = None;
        self.thread_mgr = None;
        self.session.clear();
        let _ = self.session.save();
        self.shortcut_pending = false;
        self.last_shortcut = None;
        self.active = false;
    }

    /// 候选栏被鼠标点击时由 WndProc 回调。
    unsafe extern "system" fn on_candidate_selected(index: usize) {
        crate::guard((), || unsafe {
            let base = ACTIVE_SERVICE.load(Ordering::Acquire);
            if base.is_null() {
                return;
            }
            let tsf = &mut *(base as *mut TextService);
            match index {
                CLICK_PREV_PAGE => tsf.flip_page(-1),
                CLICK_NEXT_PAGE => tsf.flip_page(1),
                _ => tsf.commit_index(index),
            }
        });
    }

    /// 配置热更新：每 400ms 最多检查一次 config.toml 的修改时间，
    /// 变更后重载拼音方案/候选数/候选栏样式，无需重启输入法。
    fn sync_config(&mut self) {
        if self.last_cfg_check.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.last_cfg_check = Instant::now();
        let stamp = std::fs::metadata(self.session.config_path())
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if stamp == self.cfg_stamp {
            return;
        }
        self.cfg_stamp = stamp;
        self.session.reload_config();
        self.candidate.set_style(self.session.config().ui_style);
    }

    /// 用当前会话状态刷新候选栏（样式、编码、页码由候选栏自绘）。
    fn refresh_candidates(&mut self) {
        let cands = self.session.candidates();
        let preedit = self.session.buffer().to_string();
        let page = self.session.page();
        let page_count = self.session.page_count();
        self.candidate
            .update(&cands, &preedit, self.last_rect, page, page_count);
    }

    fn flip_page(&mut self, delta: i32) {
        self.session.flip_page(delta);
        self.refresh_candidates();
    }

    fn commit_index(&mut self, index: usize) {
        let Some(text) = self.session.select(index) else {
            return;
        };
        self.request_edit(EditAction::Commit(text));
        self.candidate.hide();
    }

    fn request_edit(&mut self, action: EditAction) -> bool {
        let Some(context) = self.context.clone().or_else(|| self.focused_context()) else {
            return false;
        };
        let ctx_ptr = context.as_ptr();
        // EditSession 与 service 各自持有独立引用，异步执行时也不会悬垂。
        unsafe {
            ((*ITfContext::unknown_vtbl(ctx_ptr)).add_ref)(ctx_ptr as *mut c_void);
            add_ref(&mut self.tip as *mut _ as *mut c_void);
        }
        let session = Box::new(EditSession {
            lp_vtbl: &V_EDIT_SESSION,
            ref_count: 1,
            service: self as *mut Self,
            context: ctx_ptr,
            action: Some(action),
        });
        let raw = Box::into_raw(session) as *mut ITfEditSession;
        let mut hr_session = S_OK;
        let hr = unsafe {
            ((*(*context.as_ptr()).lp_vtbl).request_edit_session)(
                context.as_ptr(),
                self.client_id,
                raw,
                TF_ES_ASYNCDONTCARE | TF_ES_READWRITE,
                &mut hr_session,
            )
        };
        // 释放我们持有的初始引用；若 TSF 异步排队，它会自己持有引用。
        unsafe { edit_release(raw as *mut c_void) };
        // 异步执行时 hr_session 为 TF_S_ASYNC（正数成功码），因此按 >= 0 判断成功。
        hr == S_OK && hr_session >= 0
    }

    fn focused_context(&mut self) -> Option<ComPtr<ITfContext>> {
        let mgr = self.thread_mgr.as_ref()?;
        let doc = unsafe {
            let mut doc: *mut ITfDocumentMgr = ptr::null_mut();
            if ((*(*mgr.as_ptr()).lp_vtbl).get_focus)(mgr.as_ptr(), &mut doc) == S_OK {
                ComPtr::from_raw(doc)
            } else {
                None
            }
        }?;
        let ctx = unsafe {
            let mut ctx: *mut ITfContext = ptr::null_mut();
            if ((*(*doc.as_ptr()).lp_vtbl).get_top)(doc.as_ptr(), &mut ctx) == S_OK {
                ComPtr::from_raw(ctx)
            } else {
                None
            }
        };
        if let Some(c) = &ctx {
            self.context = Some(c.clone());
        }
        ctx
    }

    /// 中文标点态下需要拦截上屏的按键（Shift 组合与拼写中一律透传）。
    fn cn_punct(&self, vk: u32) -> Option<String> {
        if crate::tray::is_english()
            || !crate::statusbar::is_cn_punct()
            || self.session.is_composing()
        {
            return None;
        }
        // Shift 按下时交给系统，避免把 `<` `>` `?` 等误转成全角标点。
        if unsafe { GetKeyState(VK_SHIFT) } < 0 {
            return None;
        }
        let text = match vk {
            VK_OEM_COMMA => "，",
            VK_OEM_PERIOD => "。",
            VK_OEM_1 => "；",
            VK_OEM_2 | VK_OEM_5 => "、",
            VK_OEM_4 => "【",
            VK_OEM_6 => "】",
            VK_OEM_7 => "‘",
            VK_OEM_3 => "·",
            _ => return None,
        };
        Some(text.to_string())
    }

    /// 切换中 / 英文输入状态；拼写中则取消当前拼写。
    fn toggle_language(&mut self) {
        let next = !crate::tray::is_english();
        crate::tray::set_english(next);
        if self.session.is_composing() {
            self.session.clear();
            self.request_edit(EditAction::Cancel);
            self.candidate.hide();
        }
    }

    /// 检查并触发自定义快捷键（带普通按键的组合，如 Ctrl+Space）。
    fn try_shortcut(&mut self, vk: u32) -> bool {
        let spec = self.session.config().toggle_shortcut.clone();
        if shortcut_is_modifier_only(&spec) {
            // 纯修饰键组合由 on_test_key_down / on_key_up 路径处理
            return false;
        }
        if !shortcut_matches(&spec, vk) {
            return false;
        }
        if let Some(t) = self.last_shortcut {
            if t.elapsed() < Duration::from_millis(600) {
                return true;
            }
        }
        self.last_shortcut = Some(Instant::now());
        self.toggle_language();
        true
    }

    /// 播放按键音效（仅在开启音效且按键被输入法消费时调用）。
    fn play_key_sound(&self, vk: u32) {
        let cfg = self.session.config();
        if !cfg.sound_enabled {
            return;
        }
        let kind = match vk {
            VK_SPACE => crate::sound::KIND_SPACE,
            VK_RETURN => crate::sound::KIND_ENTER,
            VK_BACK => crate::sound::KIND_BACKSPACE,
            _ => crate::sound::KIND_KEY,
        };
        crate::sound::play(&cfg.sound_pack, kind);
    }

    fn would_eat(&self, vk: u32) -> bool {
        // 带普通按键的快捷键需要先被吃掉，TSF 才会回调 OnKeyDown。
        let spec = &self.session.config().toggle_shortcut;
        if !shortcut_is_modifier_only(spec) && shortcut_matches(spec, vk) {
            return true;
        }
        if crate::tray::is_english() && !self.session.is_composing() {
            return false;
        }
        if self.cn_punct(vk).is_some() {
            return true;
        }
        let letter = (VK_A..=VK_Z).contains(&vk);
        let digit_row = (VK_1..=VK_9).contains(&vk);
        let numpad = (VK_NUMPAD1..=VK_NUMPAD9).contains(&vk);
        let nine = self.session.config().scheme == shurufa_core::config::PinyinScheme::Nine;
        if nine {
            // 九键：数字小键盘 1-9 用于输入 T9 编码，主键盘 1-9 仍用于选词。
            if numpad {
                return true;
            }
            if self.session.is_composing() {
                return letter
                    || digit_row
                    || matches!(
                        vk,
                        VK_BACK | VK_SPACE | VK_RETURN | VK_ESCAPE | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN
                    );
            }
            return false;
        }
        if self.session.is_composing() {
            letter
                || digit_row
                || matches!(
                    vk,
                    VK_BACK | VK_SPACE | VK_RETURN | VK_ESCAPE | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN
                )
        } else {
            letter
        }
    }

    /// 向会话送入一个编码字符并更新 composition / 候选栏。
    fn feed_compose_char(&mut self, ch: char) {
        match self.session.feed(ch) {
            None => {
                let preedit = self.session.buffer().to_string();
                if self.request_edit(EditAction::Update(preedit)) {
                    self.refresh_candidates();
                }
            }
            Some(text) => {
                self.request_edit(EditAction::Commit(text));
                self.candidate.hide();
            }
        }
    }

    fn process_key(&mut self, pic: *mut ITfContext, vk: u32) -> bool {
        self.sync_config();
        if self.try_shortcut(vk) {
            return true;
        }
        if !self.would_eat(vk) {
            return false;
        }
        self.play_key_sound(vk);
        if let Some(text) = self.cn_punct(vk) {
            self.request_edit(EditAction::Commit(text));
            return true;
        }
        if !pic.is_null() {
            // pic 是 TSF 借给回调的指针，必须新增引用后再持有。
            if let Some(c) = unsafe { ComPtr::add_ref_from_raw(pic) } {
                self.context = Some(c);
            }
        }
        let nine = self.session.config().scheme == shurufa_core::config::PinyinScheme::Nine;
        let letter = (VK_A..=VK_Z).contains(&vk);
        if nine {
            if (VK_NUMPAD1..=VK_NUMPAD9).contains(&vk) {
                let digit = (vk - VK_NUMPAD1 + 1) as u8 as char;
                if digit != '1' {
                    self.feed_compose_char(digit);
                }
                return true;
            }
            if letter && self.session.is_composing() {
                // 九键拼写中按到字母：把数字编码原样上屏并附上该字母。
                let mut raw = self.session.buffer().to_string();
                raw.push((vk as u8 as char).to_ascii_lowercase());
                self.session.clear();
                self.request_edit(EditAction::Commit(raw));
                self.candidate.hide();
                return true;
            }
        }
        if letter && !nine {
            let ch = (vk as u8 as char).to_ascii_lowercase();
            self.feed_compose_char(ch);
            return true;
        }
        if !self.session.is_composing() {
            return false;
        }
        match vk {
            VK_BACK => {
                self.session.backspace();
                if self.session.buffer().is_empty() {
                    self.session.clear();
                    self.request_edit(EditAction::Cancel);
                    self.candidate.hide();
                } else {
                    let preedit = self.session.buffer().to_string();
                    if self.request_edit(EditAction::Update(preedit)) {
                        self.refresh_candidates();
                    }
                }
            }
            VK_ESCAPE => {
                self.session.clear();
                self.request_edit(EditAction::Cancel);
                self.candidate.hide();
            }
            VK_SPACE => self.commit_index(0),
            VK_RETURN => {
                let raw = self.session.buffer().to_string();
                self.session.clear();
                self.request_edit(EditAction::Commit(raw));
                self.candidate.hide();
            }
            VK_1..=VK_9 => self.commit_index((vk - VK_1) as usize),
            VK_UP => self.flip_page(-1),
            VK_DOWN => self.flip_page(1),
            // 左右方向键吞掉但不处理，避免拼音串被误当作英文上屏
            VK_LEFT | VK_RIGHT => {}
            _ => return false,
        }
        true
    }

    fn on_focus_changed(&mut self, focused: bool) {
        if focused {
            ACTIVE_SERVICE.store(self as *mut Self as *mut c_void, Ordering::Release);
        } else {
            self.candidate.hide();
        }
    }
}

const V_TIP: ITfTextInputProcessorVtbl = ITfTextInputProcessorVtbl {
    query_interface: query_interface,
    add_ref: add_ref,
    release: release,
    activate: activate,
    deactivate: deactivate,
};

const V_TIP_EX: ITfTextInputProcessorExVtbl = ITfTextInputProcessorExVtbl {
    query_interface: query_interface,
    add_ref: add_ref,
    release: release,
    activate: activate,
    deactivate: deactivate,
    activate_ex: activate_ex,
};

const V_KEY: ITfKeyEventSinkVtbl = ITfKeyEventSinkVtbl {
    query_interface: query_interface,
    add_ref: add_ref,
    release: release,
    on_set_focus: on_key_set_focus,
    on_test_key_down: on_test_key_down,
    on_test_key_up: on_test_key_up,
    on_key_down: on_key_down,
    on_key_up: on_key_up,
    on_preserved_key: on_preserved_key,
};

const V_COMP_SINK: ITfCompositionSinkVtbl = ITfCompositionSinkVtbl {
    query_interface: query_interface,
    add_ref: add_ref,
    release: release,
    on_composition_terminated: on_composition_terminated,
};

const V_THREAD_SINK: ITfThreadMgrEventSinkVtbl = ITfThreadMgrEventSinkVtbl {
    query_interface: query_interface,
    add_ref: add_ref,
    release: release,
    on_init_document_mgr: stub_sink,
    on_uninit_document_mgr: stub_sink,
    on_set_focus: on_thread_set_focus,
    on_push_context: stub_sink,
    on_pop_context: stub_sink,
};

unsafe extern "system" fn query_interface(
    this: *mut c_void,
    riid: *const Guid,
    out: *mut *mut c_void,
) -> HRESULT {
    if riid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = ptr::null_mut();
    let owner = owner_of(this);
    let iid = *riid;
    let part = if iid == IID_IUNKNOWN || iid == IID_ITF_TEXT_INPUT_PROCESSOR {
        &mut owner.tip as *mut _ as *mut c_void
    } else if iid == IID_ITF_TEXT_INPUT_PROCESSOR_EX {
        &mut owner.tip_ex as *mut _ as *mut c_void
    } else if iid == IID_ITF_KEY_EVENT_SINK {
        &mut owner.key as *mut _ as *mut c_void
    } else if iid == IID_ITF_COMPOSITION_SINK {
        &mut owner.comp_sink as *mut _ as *mut c_void
    } else if iid == IID_ITF_THREAD_MGR_EVENT_SINK {
        &mut owner.thread_sink as *mut _ as *mut c_void
    } else {
        return E_NOINTERFACE;
    };
    add_ref(this);
    *out = part;
    S_OK
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> ULONG {
    let owner = owner_of(this);
    owner.ref_count += 1;
    owner.ref_count
}

unsafe extern "system" fn release(this: *mut c_void) -> ULONG {
    let owner = owner_of(this);
    owner.ref_count -= 1;
    let count = owner.ref_count;
    if count == 0 {
        crate::tray::remove();
        ACTIVE_SERVICE.store(ptr::null_mut(), Ordering::Release);
        OBJECT_COUNT.fetch_sub(1, Ordering::AcqRel);
        drop(Box::from_raw(owner));
    }
    count
}

unsafe extern "system" fn activate(
    this: *mut c_void,
    ptim: *mut ITfThreadMgr,
    tid: u32,
) -> HRESULT {
    crate::guard(E_FAIL, || unsafe { owner_of(this).activate(ptim, tid) })
}

unsafe extern "system" fn activate_ex(
    this: *mut c_void,
    ptim: *mut ITfThreadMgr,
    tid: u32,
    _flags: u32,
) -> HRESULT {
    crate::guard(E_FAIL, || unsafe { owner_of(this).activate(ptim, tid) })
}

unsafe extern "system" fn deactivate(this: *mut c_void) -> HRESULT {
    crate::guard(E_FAIL, || unsafe {
        owner_of(this).deactivate();
        S_OK
    })
}

unsafe extern "system" fn on_key_set_focus(this: *mut c_void, foreground: i32) -> HRESULT {
    crate::guard(S_OK, || unsafe {
        owner_of(this).on_focus_changed(foreground != 0);
        S_OK
    })
}

unsafe extern "system" fn on_test_key_down(
    this: *mut c_void,
    _pic: *mut ITfContext,
    wparam: WPARAM,
    _lparam: LPARAM,
    eaten: *mut i32,
) -> HRESULT {
    if eaten.is_null() {
        return E_POINTER;
    }
    *eaten = 0;
    crate::guard(E_FAIL, || unsafe {
        let owner = owner_of(this);
        let vk = wparam as u32;
        let spec = owner.session.config().toggle_shortcut.clone();
        if shortcut_is_modifier_only(&spec) {
            if shortcut_matches(&spec, vk) {
                // 修饰键组合：先记录，抬起时再切换；不吞掉修饰键本身。
                owner.shortcut_pending = true;
                return S_OK;
            }
            if owner.shortcut_pending && !is_modifier_key(vk) {
                // 期间按了其他键（如 Ctrl+Shift+C），取消本次快捷键。
                owner.shortcut_pending = false;
            }
        }
        *eaten = owner.would_eat(vk) as i32;
        S_OK
    })
}

unsafe extern "system" fn on_test_key_up(
    this: *mut c_void,
    _pic: *mut ITfContext,
    wparam: WPARAM,
    _lparam: LPARAM,
    eaten: *mut i32,
) -> HRESULT {
    if eaten.is_null() {
        return E_POINTER;
    }
    *eaten = 0;
    crate::guard(E_FAIL, || unsafe {
        let owner = owner_of(this);
        let vk = wparam as u32;
        if owner.shortcut_pending && is_modifier_key(vk) {
            let spec = owner.session.config().toggle_shortcut.clone();
            if shortcut_is_modifier_only(&spec) && shortcut_matches(&spec, vk) {
                *eaten = 1;
            }
        }
        S_OK
    })
}

unsafe extern "system" fn on_key_down(
    this: *mut c_void,
    pic: *mut ITfContext,
    wparam: WPARAM,
    _lparam: LPARAM,
    eaten: *mut i32,
) -> HRESULT {
    if eaten.is_null() {
        return E_POINTER;
    }
    *eaten = 0;
    crate::guard(E_FAIL, || unsafe {
        *eaten = owner_of(this).process_key(pic, wparam as u32) as i32;
        S_OK
    })
}

unsafe extern "system" fn on_key_up(
    this: *mut c_void,
    _pic: *mut ITfContext,
    _wparam: WPARAM,
    _lparam: LPARAM,
    eaten: *mut i32,
) -> HRESULT {
    if eaten.is_null() {
        return E_POINTER;
    }
    *eaten = 0;
    crate::guard(E_FAIL, || unsafe {
        let owner = owner_of(this);
        if owner.shortcut_pending {
            owner.shortcut_pending = false;
            owner.toggle_language();
            *eaten = 1;
        }
        S_OK
    })
}

unsafe extern "system" fn on_preserved_key(
    _this: *mut c_void,
    _pic: *mut ITfContext,
    _rguid: *const Guid,
    eaten: *mut i32,
) -> HRESULT {
    if eaten.is_null() {
        return E_POINTER;
    }
    *eaten = 0;
    S_OK
}

unsafe extern "system" fn on_composition_terminated(
    this: *mut c_void,
    _ec: u32,
    _comp: *mut ITfComposition,
) -> HRESULT {
    crate::guard(S_OK, || unsafe {
        let owner = owner_of(this);
        owner.composition = None;
        owner.session.clear();
        owner.candidate.hide();
        S_OK
    })
}

unsafe extern "system" fn stub_sink(_this: *mut c_void, _arg: *mut c_void) -> HRESULT {
    S_OK
}

unsafe extern "system" fn on_thread_set_focus(
    this: *mut c_void,
    _focus: *mut c_void,
    _prev: *mut c_void,
) -> HRESULT {
    crate::guard(S_OK, || unsafe {
        let owner = owner_of(this);
        owner.context = None;
        owner.candidate.hide();
        S_OK
    })
}

// ---------- IClassFactory / DLL 导出 ----------

#[repr(C)]
struct ClassFactory {
    lp_vtbl: *const IClassFactoryVtbl,
    ref_count: ULONG,
}

const V_CLASS_FACTORY: IClassFactoryVtbl = IClassFactoryVtbl {
    query_interface: cf_query_interface,
    add_ref: cf_add_ref,
    release: cf_release,
    create_instance: cf_create_instance,
    lock_server: cf_lock_server,
};

unsafe extern "system" fn cf_query_interface(
    this: *mut c_void,
    riid: *const Guid,
    out: *mut *mut c_void,
) -> HRESULT {
    if riid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = ptr::null_mut();
    if *riid == IID_IUNKNOWN || *riid == IID_ICLASS_FACTORY {
        *out = this;
        cf_add_ref(this);
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn cf_add_ref(this: *mut c_void) -> ULONG {
    let cf = &mut *(this as *mut ClassFactory);
    cf.ref_count += 1;
    cf.ref_count
}

unsafe extern "system" fn cf_release(this: *mut c_void) -> ULONG {
    let cf = &mut *(this as *mut ClassFactory);
    cf.ref_count -= 1;
    let count = cf.ref_count;
    if count == 0 {
        drop(Box::from_raw(cf));
    }
    count
}

unsafe extern "system" fn cf_create_instance(
    _this: *mut c_void,
    outer: *mut c_void,
    riid: *const Guid,
    out: *mut *mut c_void,
) -> HRESULT {
    crate::guard(E_FAIL, || unsafe {
        if !outer.is_null() {
            return crate::com::CLASS_E_NOAGGREGATION;
        }
        if riid.is_null() || out.is_null() {
            return E_POINTER;
        }
        *out = ptr::null_mut();
        let iid = *riid;
        if iid != IID_ITF_TEXT_INPUT_PROCESSOR
            && iid != IID_ITF_TEXT_INPUT_PROCESSOR_EX
            && iid != IID_IUNKNOWN
        {
            return E_NOINTERFACE;
        }
        let service = TextService::new();
        // 必须移交 Box 所有权，否则函数返回时对象被销毁，TSF 将拿到悬垂指针。
        let base = Box::into_raw(service);
        let part: *mut c_void = if iid == IID_ITF_TEXT_INPUT_PROCESSOR_EX {
            &mut (*base).tip_ex as *mut _ as *mut c_void
        } else {
            &mut (*base).tip as *mut _ as *mut c_void
        };
        let hr = query_interface(part, &iid, out);
        // 释放构造时的初始引用，保留 QueryInterface 增加的引用供 TSF 持有。
        release(part);
        hr
    })
}

unsafe extern "system" fn cf_lock_server(_this: *mut c_void, lock: i32) -> HRESULT {
    if lock != 0 {
        LOCK_COUNT.fetch_add(1, Ordering::AcqRel);
    } else {
        LOCK_COUNT.fetch_sub(1, Ordering::AcqRel);
    }
    S_OK
}

#[no_mangle]
pub extern "system" fn DllGetClassObject(
    rclsid: *const Guid,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> HRESULT {
    crate::guard(E_FAIL, || unsafe {
        if rclsid.is_null() || riid.is_null() || ppv.is_null() {
            return E_POINTER;
        }
        *ppv = ptr::null_mut();
        let clsid = *rclsid;
        if clsid != crate::CLSID_SHURUFA_GUID {
            return crate::com::CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory = Box::new(ClassFactory {
            lp_vtbl: &V_CLASS_FACTORY,
            ref_count: 1,
        });
        let base = Box::into_raw(factory) as *mut c_void;
        let hr = cf_query_interface(base, riid, ppv);
        cf_release(base);
        hr
    })
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LOCK_COUNT.load(Ordering::Acquire) == 0 && OBJECT_COUNT.load(Ordering::Acquire) == 0 {
        crate::com::S_OK
    } else {
        crate::com::S_FALSE
    }
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, flags: u32) -> i32;
    fn GetKeyState(n_virt_key: i32) -> i16;
}

pub(crate) fn on_tray_action(cmd: u32) {
    // 设置中心是独立进程，不需要 TSF 已激活。
    if cmd == crate::tray::CMD_SETTINGS {
        crate::tray::open_settings();
        return;
    }
    let base = ACTIVE_SERVICE.load(Ordering::Acquire);
    if base.is_null() {
        return;
    }
    unsafe {
        let tsf = &mut *(base as *mut TextService);
        match cmd {
            crate::tray::CMD_TOGGLE => tsf.toggle_language(),
            crate::tray::CMD_OPEN_DICT => crate::tray::open_dict_dir(),
            crate::tray::CMD_PUNCT => {
                crate::statusbar::set_cn_punct(!crate::statusbar::is_cn_punct());
            }
            crate::tray::CMD_ABOUT => {
                let msg = "人民的输入法 v0.6.0\n轻量 · 离线 · 单机\nWorkBuddy & likeweixue\nhttps://github.com/likeweixue/shurufa";
                let text: Vec<u16> = msg.encode_utf16().chain(Some(0)).collect();
                let cap: Vec<u16> = "关于 人民的输入法".encode_utf16().chain(Some(0)).collect();
                MessageBoxW(ptr::null_mut(), text.as_ptr(), cap.as_ptr(), 0);
            }
            _ => {}
        }
    }
}
