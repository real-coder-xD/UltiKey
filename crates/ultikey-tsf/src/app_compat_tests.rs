// Rust | crates/ultikey-tsf/src/app_compat_tests.rs | Real Win32 Edit (Notepad/Explorer CUAS), RichEdit50W, and TSF native integration tests

use super::*;
use crate::edit_session::{win32_edit_get_sel, win32_edit_text_before_caret};
use std::cell::Cell;
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, E_UNEXPECTED, POINT, RECT, S_OK};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::LoadLibraryW;
use ultikey_core::ToneStyle;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    KLF_NOTELLSHELL, LoadKeyboardLayoutW, MAPVK_VK_TO_VSC_EX, MapVirtualKeyExW, SetActiveWindow,
    SetFocus, ToUnicodeEx, VK_DELETE,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_ThreadMgr, ITextStoreACP, ITextStoreACP_Impl, ITextStoreACPSink,
    ITfCompositionView, ITfContextComposition, ITfContextOwnerCompositionSink,
    ITfContextOwnerCompositionSink_Impl, ITfEditSession, ITfEditSession_Impl,
    TEXT_STORE_LOCK_FLAGS, TF_AE_NONE, TF_ANCHOR_END, TF_ANCHOR_START, TF_E_NOLOCK,
    TF_IAS_QUERYONLY, TF_SELECTION, TF_SELECTIONSTYLE, TS_AE_NONE, TS_ATTRVAL, TS_E_NOOBJECT,
    TS_LF_READ, TS_LF_READWRITE, TS_RUNINFO, TS_SELECTION_ACP, TS_SELECTIONSTYLE, TS_STATUS, TS_TEXTCHANGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetWindowTextLengthW, GetWindowTextW, MSG,
    PM_REMOVE, PeekMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow, SW_SHOW,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CHAR, WM_USER, WS_CHILD, WS_EX_TOOLWINDOW,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows_core::{BOOL, ComObject, GUID, HRESULT, IUnknown, Interface, PCWSTR, Result, implement};

const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_AUTOHSCROLL: u32 = 0x0080;
const EM_SETSEL: u32 = 0x00B1;
const EM_REPLACESEL: u32 = 0x00C2;

fn wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn pump_messages() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn get_hwnd_text(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn set_hwnd_sel(hwnd: HWND, start: usize, end: usize) {
    unsafe {
        let _ = SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(start)), Some(LPARAM(end as isize)));
    }
}

fn flush_utf16_to_edit_hwnd(hwnd: HWND, text: &[u16]) {
    if text.is_empty() {
        return;
    }
    let mut wide = Vec::with_capacity(text.len() + 1);
    wide.extend_from_slice(text);
    wide.push(0);
    unsafe {
        let _ = SendMessageW(
            hwnd,
            EM_REPLACESEL,
            Some(WPARAM(1)),
            Some(LPARAM(wide.as_ptr() as isize)),
        );
    }
}

/// Faithful CUAS (`msctf.dll` `CicBridge`) `ITextStoreACP` + `ITfContextOwnerCompositionSink`
/// adapter backed by a REAL Win32 `"Edit"` `HWND`.
///
/// Mirrors real Windows 10 Notepad & File Explorer CUAS behavior 1:1:
/// - Pre-existing Win32 `Edit` text and blue selections are NOT exposed in `ITextStoreACP`.
/// - During an open `ITfComposition`, `buf` holds the uncommitted composition string.
/// - As soon as `OnEndComposition` fires (or `InsertTextAtSelection` runs outside a composition),
///   the finalized UTF-16 text is flushed to the real Win32 `Edit` `HWND` via `EM_REPLACESEL`
///   and the transient TSF text store resets back to empty (`len == 0`).
#[implement(ITextStoreACP, ITfContextOwnerCompositionSink)]
struct CuasWin32EditStore {
    hwnd: HWND,
    sink: RefCell<Option<ITextStoreACPSink>>,
    buf: RefCell<Vec<u16>>,
    sel_start: Cell<i32>,
    sel_end: Cell<i32>,
    in_composition: Cell<bool>,
    lock_flags: Cell<u32>,
}

impl CuasWin32EditStore {
    fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            sink: RefCell::new(None),
            buf: RefCell::new(Vec::new()),
            sel_start: Cell::new(0),
            sel_end: Cell::new(0),
            in_composition: Cell::new(false),
            lock_flags: Cell::new(0),
        }
    }

    fn flush_to_hwnd_and_clear(&self) {
        let committed = std::mem::take(&mut *self.buf.borrow_mut());
        self.sel_start.set(0);
        self.sel_end.set(0);
        flush_utf16_to_edit_hwnd(self.hwnd, &committed);
    }
}

impl ITfContextOwnerCompositionSink_Impl for CuasWin32EditStore_Impl {
    fn OnStartComposition(
        &self,
        _pcomposition: windows_core::Ref<'_, ITfCompositionView>,
    ) -> Result<BOOL> {
        self.in_composition.set(true);
        Ok(BOOL(1))
    }

    fn OnUpdateComposition(
        &self,
        _pcomposition: windows_core::Ref<'_, ITfCompositionView>,
        _prangenew: windows_core::Ref<'_, windows::Win32::UI::TextServices::ITfRange>,
    ) -> Result<()> {
        Ok(())
    }

    fn OnEndComposition(
        &self,
        _pcomposition: windows_core::Ref<'_, ITfCompositionView>,
    ) -> Result<()> {
        self.in_composition.set(false);
        self.flush_to_hwnd_and_clear();
        Ok(())
    }
}

impl ITextStoreACP_Impl for CuasWin32EditStore_Impl {
    fn AdviseSink(
        &self,
        _riid: *const GUID,
        punk: windows_core::Ref<'_, IUnknown>,
        _dwmask: u32,
    ) -> Result<()> {
        let Some(unk) = punk.as_ref() else {
            return Err(E_INVALIDARG.into());
        };
        let sink: ITextStoreACPSink = unk.cast()?;
        *self.sink.borrow_mut() = Some(sink);
        Ok(())
    }

    fn UnadviseSink(&self, _punk: windows_core::Ref<'_, IUnknown>) -> Result<()> {
        *self.sink.borrow_mut() = None;
        Ok(())
    }

    fn RequestLock(&self, dwlockflags: u32) -> Result<HRESULT> {
        let Some(sink) = self.sink.borrow().clone() else {
            return Err(E_UNEXPECTED.into());
        };
        let grant = dwlockflags & (TS_LF_READ.0 | TS_LF_READWRITE.0);
        self.lock_flags.set(grant);
        let hr = unsafe { sink.OnLockGranted(TEXT_STORE_LOCK_FLAGS(grant)) };
        self.lock_flags.set(0);
        Ok(match hr {
            Ok(()) => S_OK,
            Err(e) => e.code(),
        })
    }

    fn GetStatus(&self) -> Result<TS_STATUS> {
        Ok(TS_STATUS {
            dwDynamicFlags: 0,
            dwStaticFlags: 0,
        })
    }

    fn QueryInsert(
        &self,
        acpteststart: i32,
        acptestend: i32,
        _cch: u32,
        pacpresultstart: *mut i32,
        pacpresultend: *mut i32,
    ) -> Result<()> {
        let len = self.buf.borrow().len() as i32;
        unsafe {
            *pacpresultstart = acpteststart.clamp(0, len);
            *pacpresultend = acptestend.clamp(0, len);
        }
        Ok(())
    }

    fn GetSelection(
        &self,
        _ulindex: u32,
        ulcount: u32,
        pselection: *mut TS_SELECTION_ACP,
        pcfetched: *mut u32,
    ) -> Result<()> {
        if ulcount == 0 {
            unsafe {
                *pcfetched = 0;
            }
            return Ok(());
        }
        unsafe {
            *pselection = TS_SELECTION_ACP {
                acpStart: self.sel_start.get(),
                acpEnd: self.sel_end.get(),
                style: TS_SELECTIONSTYLE {
                    ase: TS_AE_NONE,
                    fInterimChar: BOOL(0),
                },
            };
            *pcfetched = 1;
        }
        Ok(())
    }

    fn SetSelection(&self, ulcount: u32, pselection: *const TS_SELECTION_ACP) -> Result<()> {
        if ulcount == 0 || pselection.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let len = self.buf.borrow().len() as i32;
        let sel = unsafe { *pselection };
        self.sel_start.set(sel.acpStart.clamp(0, len));
        self.sel_end.set(sel.acpEnd.clamp(0, len));
        Ok(())
    }

    fn GetText(
        &self,
        acpstart: i32,
        acpend: i32,
        pchplain: windows_core::PWSTR,
        cchplainreq: u32,
        pcchplainret: *mut u32,
        prgruninfo: *mut TS_RUNINFO,
        cruninforeq: u32,
        pcruninforet: *mut u32,
        pacpnext: *mut i32,
    ) -> Result<()> {
        let buf = self.buf.borrow();
        let len = buf.len() as i32;
        let start = acpstart.clamp(0, len) as usize;
        let end = if acpend < 0 { len } else { acpend.clamp(start as i32, len) } as usize;
        let count = (end - start).min(cchplainreq as usize);
        unsafe {
            if !pchplain.is_null() && count > 0 {
                std::ptr::copy_nonoverlapping(buf.as_ptr().add(start), pchplain.0, count);
            }
            if !pcchplainret.is_null() {
                *pcchplainret = count as u32;
            }
            if !prgruninfo.is_null() && cruninforeq > 0 && count > 0 {
                *prgruninfo = TS_RUNINFO {
                    uCount: count as u32,
                    r#type: windows::Win32::UI::TextServices::TS_RT_PLAIN,
                };
                if !pcruninforet.is_null() {
                    *pcruninforet = 1;
                }
            } else if !pcruninforet.is_null() {
                *pcruninforet = 0;
            }
            if !pacpnext.is_null() {
                *pacpnext = (start + count) as i32;
            }
        }
        Ok(())
    }

    fn SetText(
        &self,
        _dwflags: u32,
        acpstart: i32,
        acpend: i32,
        pchtext: &windows_core::PCWSTR,
        cch: u32,
    ) -> Result<TS_TEXTCHANGE> {
        if (self.lock_flags.get() & TS_LF_READWRITE.0) != TS_LF_READWRITE.0 {
            return Err(TF_E_NOLOCK.into());
        }
        let mut buf = self.buf.borrow_mut();
        let len = buf.len() as i32;
        let s = acpstart.clamp(0, len) as usize;
        let e = acpend.clamp(s as i32, len) as usize;
        let slice = if cch == 0 || pchtext.is_null() {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(pchtext.0, cch as usize) }
        };
        buf.splice(s..e, slice.iter().copied());
        let new_end = (s + slice.len()) as i32;
        self.sel_start.set(new_end);
        self.sel_end.set(new_end);
        Ok(TS_TEXTCHANGE {
            acpStart: s as i32,
            acpOldEnd: e as i32,
            acpNewEnd: new_end,
        })
    }

    fn GetFormattedText(
        &self,
        _acpstart: i32,
        _acpend: i32,
    ) -> Result<windows::Win32::System::Com::IDataObject> {
        Err(E_NOTIMPL.into())
    }

    fn GetEmbedded(
        &self,
        _acppos: i32,
        _rguidservice: *const GUID,
        _riid: *const GUID,
    ) -> Result<IUnknown> {
        Err(TS_E_NOOBJECT.into())
    }

    fn QueryInsertEmbedded(
        &self,
        _pguidservice: *const GUID,
        _pformatetc: *const windows::Win32::System::Com::FORMATETC,
    ) -> Result<BOOL> {
        Ok(BOOL(0))
    }

    fn InsertEmbedded(
        &self,
        _dwflags: u32,
        _acpstart: i32,
        _acpend: i32,
        _pdataobject: windows_core::Ref<'_, windows::Win32::System::Com::IDataObject>,
    ) -> Result<TS_TEXTCHANGE> {
        Err(E_NOTIMPL.into())
    }

    fn InsertTextAtSelection(
        &self,
        dwflags: u32,
        pchtext: &windows_core::PCWSTR,
        cch: u32,
        pacpstart: *mut i32,
        pacpend: *mut i32,
        pchange: *mut TS_TEXTCHANGE,
    ) -> Result<()> {
        let s = self.sel_start.get();
        let e = self.sel_end.get();
        if (dwflags & TF_IAS_QUERYONLY.0) != 0 {
            unsafe {
                *pacpstart = s;
                *pacpend = e;
            }
            return Ok(());
        }
        let slice = if cch == 0 || pchtext.is_null() {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(pchtext.0, cch as usize) }
        };
        if !self.in_composition.get() {
            // Outside an open composition, CUAS flushes directly to the Win32 Edit HWND and keeps
            // its transient TSF text store empty!
            flush_utf16_to_edit_hwnd(self.hwnd, slice);
            unsafe {
                *pacpstart = 0;
                *pacpend = 0;
                *pchange = TS_TEXTCHANGE {
                    acpStart: 0,
                    acpOldEnd: 0,
                    acpNewEnd: 0,
                };
            }
            return Ok(());
        }
        let change = self.SetText(0, s, e, pchtext, cch)?;
        unsafe {
            *pacpstart = change.acpStart;
            *pacpend = change.acpNewEnd;
            *pchange = change;
        }
        Ok(())
    }

    fn InsertEmbeddedAtSelection(
        &self,
        _dwflags: u32,
        _pdataobject: windows_core::Ref<'_, windows::Win32::System::Com::IDataObject>,
        _pacpstart: *mut i32,
        _pacpend: *mut i32,
        _pchange: *mut TS_TEXTCHANGE,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn RequestSupportedAttrs(
        &self,
        _dwflags: u32,
        _cfilterattrs: u32,
        _pafilterattrs: *const GUID,
    ) -> Result<()> {
        Ok(())
    }

    fn RequestAttrsAtPosition(
        &self,
        _acppos: i32,
        _cfilterattrs: u32,
        _pafilterattrs: *const GUID,
        _dwflags: u32,
    ) -> Result<()> {
        Ok(())
    }

    fn RequestAttrsTransitioningAtPosition(
        &self,
        _acppos: i32,
        _cfilterattrs: u32,
        _pafilterattrs: *const GUID,
        _dwflags: u32,
    ) -> Result<()> {
        Ok(())
    }

    fn FindNextAttrTransition(
        &self,
        _acpstart: i32,
        _acphalt: i32,
        _cfilterattrs: u32,
        _pafilterattrs: *const GUID,
        _dwflags: u32,
        pacpnext: *mut i32,
        pffound: *mut BOOL,
        plfoundoffset: *mut i32,
    ) -> Result<()> {
        unsafe {
            *pacpnext = 0;
            *pffound = BOOL(0);
            *plfoundoffset = 0;
        }
        Ok(())
    }

    fn RetrieveRequestedAttrs(
        &self,
        _ulcount: u32,
        _paattrvals: *mut TS_ATTRVAL,
        pcfetched: *mut u32,
    ) -> Result<()> {
        unsafe {
            *pcfetched = 0;
        }
        Ok(())
    }

    fn GetEndACP(&self) -> Result<i32> {
        Ok(self.buf.borrow().len() as i32)
    }

    fn GetActiveView(&self) -> Result<u32> {
        Ok(1)
    }

    fn GetACPFromPoint(&self, _vcview: u32, _ptscreen: *const POINT, _dwflags: u32) -> Result<i32> {
        Err(E_NOTIMPL.into())
    }

    fn GetTextExt(
        &self,
        _vcview: u32,
        _acpstart: i32,
        _acpend: i32,
        _prc: *mut RECT,
        _pfclipped: *mut BOOL,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn GetScreenExt(&self, _vcview: u32) -> Result<RECT> {
        Ok(RECT::default())
    }

    fn GetWnd(&self, _vcview: u32) -> Result<HWND> {
        Ok(self.hwnd)
    }
}

fn count_open_compositions(context: &ITfContext) -> usize {
    let Ok(ctx_comp) = context.cast::<ITfContextComposition>() else {
        return 0;
    };
    let Ok(enum_comp) = (unsafe { ctx_comp.EnumCompositions() }) else {
        return 0;
    };
    let mut total = 0usize;
    loop {
        let mut comps = [None];
        let mut fetched = 0u32;
        let ok = unsafe { enum_comp.Next(&mut comps, &mut fetched) }.is_ok();
        if !ok || fetched == 0 {
            break;
        }
        total += fetched as usize;
    }
    total
}

#[implement(ITfEditSession)]
struct ReadFullTextSession {
    context: ITfContext,
    out: Rc<RefCell<String>>,
}

impl ITfEditSession_Impl for ReadFullTextSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let sr = unsafe { self.context.GetStart(ec)? };
        let er = unsafe { self.context.GetEnd(ec)? };
        unsafe {
            sr.ShiftEndToRange(ec, &er, TF_ANCHOR_END)?;
            let mut buf = [0u16; 1024];
            let mut got = 0u32;
            sr.GetText(ec, 0, &mut buf, &mut got)?;
            *self.out.borrow_mut() = String::from_utf16_lossy(&buf[..got as usize]);
        }
        Ok(())
    }
}

#[implement(ITfEditSession)]
struct SetSelectionRangeSession {
    context: ITfContext,
    start_acp: i32,
    end_acp: i32,
}

impl ITfEditSession_Impl for SetSelectionRangeSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let r = unsafe { self.context.GetStart(ec)? };
        unsafe {
            let mut shifted = 0i32;
            r.Collapse(ec, TF_ANCHOR_START)?;
            if self.end_acp > 0 {
                r.ShiftEnd(ec, self.end_acp, &mut shifted, std::ptr::null())?;
            }
            if self.start_acp > 0 {
                r.ShiftStart(ec, self.start_acp, &mut shifted, std::ptr::null())?;
            }
            let mut sels = [TF_SELECTION {
                range: std::mem::ManuallyDrop::new(Some(r)),
                style: TF_SELECTIONSTYLE {
                    ase: TF_AE_NONE,
                    fInterimChar: BOOL(0),
                },
            }];
            let res = self.context.SetSelection(ec, &sels);
            std::mem::ManuallyDrop::drop(&mut sels[0].range);
            res
        }
    }
}

fn read_context_text(context: &ITfContext, client_id: u32) -> String {
    let out = Rc::new(RefCell::new(String::new()));
    let sess: ITfEditSession = ReadFullTextSession {
        context: context.clone(),
        out: out.clone(),
    }
    .into();
    let _ = unsafe { context.RequestEditSession(client_id, &sess, TF_ES_SYNC | TF_ES_READ) };
    let val = out.borrow().clone();
    drop(sess);
    val
}

fn set_context_selection(context: &ITfContext, client_id: u32, start_acp: i32, end_acp: i32) {
    let sess: ITfEditSession = SetSelectionRangeSession {
        context: context.clone(),
        start_acp,
        end_acp,
    }
    .into();
    let _ = unsafe { context.RequestEditSession(client_id, &sess, TF_ES_SYNC | TF_ES_READWRITE) };
}

struct TsfHarness {
    tm: ITfThreadMgr,
    tid: u32,
    svc: ComObject<UltiKeyTextService>,
    doc_mgr: ITfDocumentMgr,
    context: ITfContext,
    parent_hwnd: Option<HWND>,
    child_hwnd: Option<HWND>,
    extra_hwnds: Vec<HWND>,
    _cuas_store: Option<IUnknown>,
    com_inited: bool,
}

impl TsfHarness {
    fn new_tsf_native(underline: bool) -> Self {
        let com_inited = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        let tm: ITfThreadMgr =
            unsafe { CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER) }
                .expect("CLSID_TF_ThreadMgr must instantiate");
        let tid = unsafe { tm.Activate() }.expect("ITfThreadMgr::Activate must succeed");
        let doc_mgr = unsafe { tm.CreateDocumentMgr() }.expect("CreateDocumentMgr");
        let (context, _cookie) = unsafe {
            let mut ctx = None;
            let mut cookie = 0u32;
            doc_mgr
                .CreateContext(tid, 0, None, &mut ctx, &mut cookie)
                .expect("CreateContext");
            (ctx.expect("context"), cookie)
        };
        unsafe {
            doc_mgr.Push(&context).expect("Push context");
            tm.SetFocus(&doc_mgr).expect("SetFocus doc_mgr");
        }

        let svc = Self::make_service(&tm, tid, underline, "chrome.exe");
        Self {
            tm,
            tid,
            svc,
            doc_mgr,
            context,
            parent_hwnd: None,
            child_hwnd: None,
            extra_hwnds: Vec::new(),
            _cuas_store: None,
            com_inited,
        }
    }

    fn new_cuas_win32_edit(style: u32, initial: &str, underline: bool, host_exe: &str) -> Self {
        let com_inited = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        let tm: ITfThreadMgr =
            unsafe { CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER) }
                .expect("CLSID_TF_ThreadMgr must instantiate");
        let tid = unsafe { tm.Activate() }.expect("ITfThreadMgr::Activate must succeed");

        let parent_cls = wide_nul("Static");
        let parent_title = wide_nul("UltiKeyCuasTestHost");
        let parent_hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(parent_cls.as_ptr()),
                PCWSTR(parent_title.as_ptr()),
                WINDOW_STYLE(WS_OVERLAPPEDWINDOW.0 | WS_VISIBLE.0),
                -2000,
                -2000,
                400,
                200,
                None,
                None,
                None,
                None,
            )
            .expect("host window")
        };

        let child_cls = wide_nul("Edit");
        let child_text = wide_nul(initial);
        let child_hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(child_cls.as_ptr()),
                PCWSTR(child_text.as_ptr()),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
                0,
                0,
                380,
                160,
                Some(parent_hwnd),
                None,
                None,
                None,
            )
            .expect("Win32 Edit control")
        };
        unsafe {
            let _ = ShowWindow(parent_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(parent_hwnd);
            let _ = SetActiveWindow(parent_hwnd);
            let _ = SetFocus(Some(child_hwnd));
        }
        // Place collapsed caret at end of initial text
        let end_u16 = initial.encode_utf16().count();
        set_hwnd_sel(child_hwnd, end_u16, end_u16);
        pump_messages();

        let store_unk: IUnknown = CuasWin32EditStore::new(child_hwnd).into();
        let doc_mgr = unsafe { tm.CreateDocumentMgr() }.expect("CreateDocumentMgr");
        let (context, _cookie) = unsafe {
            let mut ctx = None;
            let mut cookie = 0u32;
            doc_mgr
                .CreateContext(tid, 0, &store_unk, &mut ctx, &mut cookie)
                .expect("CreateContext(CuasWin32EditStore)");
            (ctx.expect("context"), cookie)
        };
        unsafe {
            doc_mgr.Push(&context).expect("Push CUAS context");
            tm.SetFocus(&doc_mgr).expect("SetFocus CUAS doc_mgr");
        }

        let svc = Self::make_service(&tm, tid, underline, host_exe);
        Self {
            tm,
            tid,
            svc,
            doc_mgr,
            context,
            parent_hwnd: Some(parent_hwnd),
            child_hwnd: Some(child_hwnd),
            extra_hwnds: Vec::new(),
            _cuas_store: Some(store_unk),
            com_inited,
        }
    }

    fn new_richedit50w(initial: &str, underline: bool) -> Self {
        let com_inited = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        let dll = wide_nul("Msftedit.dll");
        let _ = unsafe { LoadLibraryW(PCWSTR(dll.as_ptr())) };

        let tm: ITfThreadMgr =
            unsafe { CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER) }
                .expect("CLSID_TF_ThreadMgr must instantiate");
        let tid = unsafe { tm.Activate() }.expect("ITfThreadMgr::Activate must succeed");

        let parent_cls = wide_nul("Static");
        let parent_title = wide_nul("UltiKeyRichEditHost");
        let parent_hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(parent_cls.as_ptr()),
                PCWSTR(parent_title.as_ptr()),
                WINDOW_STYLE(WS_OVERLAPPEDWINDOW.0 | WS_VISIBLE.0),
                -2000,
                -2000,
                400,
                200,
                None,
                None,
                None,
                None,
            )
            .expect("host window")
        };

        let child_cls = wide_nul("RICHEDIT50W");
        let child_text = wide_nul(initial);
        let child_hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(child_cls.as_ptr()),
                PCWSTR(child_text.as_ptr()),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL),
                0,
                0,
                380,
                160,
                Some(parent_hwnd),
                None,
                None,
                None,
            )
            .expect("RICHEDIT50W control")
        };
        const EM_SETEDITSTYLE: u32 = WM_USER + 204;
        const SES_USECTF: usize = 0x0001_0000;
        unsafe {
            let _ = SendMessageW(
                child_hwnd,
                EM_SETEDITSTYLE,
                Some(WPARAM(SES_USECTF)),
                Some(LPARAM(SES_USECTF as isize)),
            );
            let _ = ShowWindow(parent_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(parent_hwnd);
            let _ = SetActiveWindow(parent_hwnd);
            let _ = SetFocus(Some(child_hwnd));
        }
        let end_u16 = initial.encode_utf16().count();
        set_hwnd_sel(child_hwnd, end_u16, end_u16);
        pump_messages();

        let doc_mgr = unsafe { tm.GetFocus() }.expect("RICHEDIT50W tm.GetFocus()");
        let context = unsafe { doc_mgr.GetTop() }.expect("RICHEDIT50W doc_mgr.GetTop()");
        let svc = Self::make_service(&tm, tid, underline, "wordpad.exe");

        Self {
            tm,
            tid,
            svc,
            doc_mgr,
            context,
            parent_hwnd: Some(parent_hwnd),
            child_hwnd: Some(child_hwnd),
            extra_hwnds: Vec::new(),
            _cuas_store: None,
            com_inited,
        }
    }

    fn make_service(
        tm: &ITfThreadMgr,
        tid: u32,
        underline: bool,
        host_exe: &str,
    ) -> ComObject<UltiKeyTextService> {
        let svc = UltiKeyTextService::new();
        {
            let mut st = svc.state.borrow_mut();
            st.app_cfg = AppConfig::default();
            st.app_cfg.composition_underline = underline;
            st.app_cfg.debug_log = false;
            st.app_cfg.remember_app_state = false;
            st.app_cfg.macros.insert(";vn".into(), "Việt Nam".into());
            st.host_exe = Some(host_exe.to_string());
            st.engine.config = st.app_cfg.to_engine_config(Some(host_exe));
            st.client_id = tid;
            st.thread_mgr = Some(tm.clone());
            st.slot.borrow_mut().display_attr_atom =
                crate::display_attr::register_display_attribute_atom();
            // Prevent reload_config_if_changed from overwriting test config from disk during tests
            st.last_cfg_check = Instant::now() + Duration::from_secs(3600);
        }
        ComObject::new(svc)
    }

    fn send_vk_shifted(&self, vk: u16, shift: bool) -> bool {
        TEST_SHIFT_OVERRIDE.with(|c| *c.borrow_mut() = Some(shift));
        let key_sink: ITfKeyEventSink =
            ComObjectInterface::<ITfKeyEventSink>::as_interface_ref(&*self.svc).to_owned();
        let test_eat = unsafe {
            key_sink
                .OnTestKeyDown(&self.context, WPARAM(vk as usize), LPARAM(0))
                .expect("OnTestKeyDown")
                .as_bool()
        };
        let eaten = if test_eat {
            unsafe {
                key_sink
                    .OnKeyDown(&self.context, WPARAM(vk as usize), LPARAM(0))
                    .expect("OnKeyDown")
                    .as_bool()
            }
        } else {
            false
        };
        TEST_SHIFT_OVERRIDE.with(|c| *c.borrow_mut() = None);
        if !eaten {
            if let Some(hwnd) = self.child_hwnd {
                if vk == VK_SPACE.0 {
                    unsafe {
                        let _ = SendMessageW(hwnd, WM_CHAR, Some(WPARAM(' ' as usize)), Some(LPARAM(1)));
                    }
                } else if vk == VK_BACK.0 {
                    unsafe {
                        if is_win32_edit_hwnd(hwnd) {
                            let _ = SendMessageW(hwnd, WM_CHAR, Some(WPARAM(0x08)), Some(LPARAM(1)));
                        } else {
                            let _ = SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(VK_BACK.0 as usize)), Some(LPARAM(1)));
                            let _ = SendMessageW(hwnd, WM_KEYUP, Some(WPARAM(VK_BACK.0 as usize)), Some(LPARAM(0xC000_0001_u32 as isize)));
                        }
                    }
                } else if let Some(ch) = vk_to_us_qwerty_with_state(vk, shift, false) {
                    unsafe {
                        let _ = SendMessageW(hwnd, WM_CHAR, Some(WPARAM(ch as usize)), Some(LPARAM(1)));
                    }
                }
            } else if vk == VK_SPACE.0 {
                let _ = self.svc.run_edit(
                    &self.context,
                    TF_ES_SYNC | TF_ES_READWRITE,
                    EditOp::InsertDirect {
                        text: " ".to_string(),
                    },
                );
            } else if let Some(ch) = vk_to_us_qwerty_with_state(vk, shift, false) {
                let _ = self.svc.run_edit(
                    &self.context,
                    TF_ES_SYNC | TF_ES_READWRITE,
                    EditOp::InsertDirect {
                        text: ch.to_string(),
                    },
                );
            }
        }
        pump_messages();
        eaten
    }

    fn send_vk(&self, vk: u16) -> bool {
        self.send_vk_shifted(vk, false)
    }

    fn type_ascii(&self, s: &str) {
        let underline = self.svc.state.borrow().app_cfg.composition_underline;
        for ch in s.chars() {
            let (vk, shift) = match ch {
                'a'..='z' => ((ch.to_ascii_uppercase() as u8) as u16, false),
                'A'..='Z' => ((ch as u8) as u16, true),
                '0'..='9' => ((ch as u8) as u16, false),
                ' ' => (VK_SPACE.0, false),
                ';' => (VK_OEM_1.0, false),
                ':' => (VK_OEM_1.0, true),
                '.' => (VK_OEM_PERIOD.0, false),
                ',' => (VK_OEM_COMMA.0, false),
                '-' => (VK_OEM_MINUS.0, false),
                '_' => (VK_OEM_MINUS.0, true),
                '=' => (VK_OEM_PLUS.0, false),
                '[' => (VK_OEM_4.0, false),
                ']' => (VK_OEM_6.0, false),
                '/' => (VK_OEM_2.0, false),
                '\\' => (VK_OEM_5.0, false),
                '@' => (b'2' as u16, true),
                '\x08' => (VK_BACK.0, false),
                '\x1b' => (VK_ESCAPE.0, false),
                '\'' => (VK_OEM_7.0, false),
                '`' => (VK_OEM_3.0, false),
                _ => panic!("unsupported test char: {ch:?}"),
            };
            let _ = self.send_vk_shifted(vk, shift);
            if !underline {
                assert_eq!(
                    self.open_compositions(),
                    0,
                    "no-underline mode must NEVER leave an open ITfComposition after {ch:?}"
                );
            }
        }
    }

    fn text(&self) -> String {
        if let Some(hwnd) = self.child_hwnd {
            get_hwnd_text(hwnd)
        } else {
            read_context_text(&self.context, self.tid)
        }
    }

    fn open_compositions(&self) -> usize {
        count_open_compositions(&self.context)
    }

    fn reset_hwnd(&self, initial: &str) {
        let hwnd = self.child_hwnd.expect("child_hwnd");
        let w = wide_nul(initial);
        unsafe {
            let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr()));
            let _ = SetFocus(Some(hwnd));
        }
        let end_u16 = initial.encode_utf16().count();
        set_hwnd_sel(hwnd, end_u16, end_u16);
        let mut st = self.svc.state.borrow_mut();
        st.engine.reset_all();
        st.macro_buf.clear();
        st.slot.borrow_mut().clear();
        st.engine.config.enabled = true;
        st.app_cfg.enabled = true;
        pump_messages();
    }

    fn set_underline(&self, underline: bool) {
        self.svc.state.borrow_mut().app_cfg.composition_underline = underline;
    }

    fn set_enabled(&self, enabled: bool) {
        let mut st = self.svc.state.borrow_mut();
        st.app_cfg.enabled = enabled;
        st.engine.config.enabled = enabled;
    }

    fn add_sibling_edit(&mut self, initial: &str) -> HWND {
        let parent = self.parent_hwnd.expect("parent_hwnd");
        let cls = wide_nul("Edit");
        let txt = wide_nul(initial);
        let h = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(cls.as_ptr()),
                PCWSTR(txt.as_ptr()),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | ES_AUTOHSCROLL),
                0,
                160,
                380,
                28,
                Some(parent),
                None,
                None,
                None,
            )
            .expect("sibling Edit")
        };
        self.extra_hwnds.push(h);
        h
    }
}

impl Drop for TsfHarness {
    fn drop(&mut self) {
        unsafe {
            let _ = self.tm.Deactivate();
            for h in self.extra_hwnds.drain(..) {
                let _ = DestroyWindow(h);
            }
            if let Some(ch) = self.child_hwnd.take() {
                let _ = DestroyWindow(ch);
            }
            if let Some(p) = self.parent_hwnd.take() {
                let _ = DestroyWindow(p);
            }
            if self.com_inited {
                CoUninitialize();
            }
        }
    }
}

#[test]
fn notepad_win32_edit_cuas_full_matrix() {
    let _guard = super::tests::TEST_COM_LOCK.lock().unwrap();
    let mut h = TsfHarness::new_cuas_win32_edit(
        ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL,
        "",
        true,
        "notepad.exe",
    );
    let hwnd = h.child_hwnd.unwrap();
    let hwnd_b = h.add_sibling_edit("KHONG_CHAM");

    for underline in [true, false] {
        h.set_underline(underline);

        // 1. Basic Vietnamese sentence + Backspace mid-word & last char + English auto-restore + Macro + Esc
        h.reset_hwnd("");
        h.type_ascii("tieengs vieetj dduwowcj ");
        assert_eq!(
            h.text(),
            "tiếng việt được ",
            "Notepad sentence failed (underline={underline})"
        );
        assert_eq!(h.open_compositions(), 0);

        // Backspace mid-word (`tiếng` -> `tiến` -> `tiế` -> `tiếng `)
        h.type_ascii("tieengs\x08\x08ng ");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng ",
            "Notepad mid-word Backspace failed (underline={underline})"
        );

        // Backspace deleting the LAST remaining char of a word (`t` + BS -> ``)
        h.type_ascii("t\x08");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng ",
            "Notepad last-char Backspace failed (underline={underline})"
        );
        assert!(!h.svc.is_composing());

        // English auto-restore (`telex `, `software.`)
        h.type_ascii("telex software.");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng telex software.",
            "Notepad English auto-restore failed (underline={underline})"
        );

        // Esc restore raw (`vieetj` -> `việt` + Esc -> `vieetj`)
        h.type_ascii(" vieetj\x1b ");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng telex software. vieetj ",
            "Notepad Esc restore raw failed (underline={underline})"
        );

        // Macro expansion (`;vn ` -> `Việt Nam `)
        h.type_ascii(";vn ");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng telex software. vieetj Việt Nam ",
            "Notepad macro failed (underline={underline})"
        );

        // KBDVNTC digits & brackets in Vietnamese and English modes
        h.type_ascii("2026-01 [ok]");
        h.set_enabled(false);
        h.type_ascii(" 9-8=1");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng telex software. vieetj Việt Nam 2026-01 [ok] 9-8=1",
            "Notepad KBDVNTC digits failed (underline={underline})"
        );

        // 2. Multiline Notepad (typing on line 3 via O(1) EM_LINEFROMCHAR/EM_LINEINDEX/EM_GETLINE)
        h.reset_hwnd("Dòng 1\r\nDòng 2\r\n");
        assert_eq!(win32_edit_text_before_caret(hwnd, 10), Some(vec![]));
        h.type_ascii("tieengs vieetj ");
        assert_eq!(
            h.text(),
            "Dòng 1\r\nDòng 2\r\ntiếng việt ",
            "Notepad multiline failed (underline={underline})"
        );

        // 3. Committed-word re-hydration in Windows 10 Notepad (`xin hoa` + `f` -> `xin hoà` + `n` -> `xin hoàn` + BS -> `xin hoà `)
        h.reset_hwnd("xin hoa");
        h.type_ascii("fn\x08 ");
        assert_eq!(
            h.text(),
            "xin hoà ",
            "Notepad re-hydration failed (underline={underline})"
        );
        assert_eq!(h.open_compositions(), 0);

        // 4. Blur / focus switch mid-word (`telex` -> `têlêx` in hwnd, click into hwnd_b):
        //    commits auto-restored `telex` into hwnd and NEVER modifies hwnd_b!
        h.reset_hwnd("");
        let sibling_w = wide_nul("KHONG_CHAM");
        unsafe {
            let _ = SetWindowTextW(hwnd_b, PCWSTR(sibling_w.as_ptr()));
        }
        h.type_ascii("telex");
        assert!(h.svc.is_composing());

        unsafe {
            let _ = SetFocus(Some(hwnd_b));
        }
        let end_b = "KHONG_CHAM".encode_utf16().count();
        set_hwnd_sel(hwnd_b, end_b, end_b);
        let tm_sink: ITfThreadMgrEventSink =
            ComObjectInterface::<ITfThreadMgrEventSink>::as_interface_ref(&*h.svc).to_owned();
        unsafe {
            tm_sink
                .OnSetFocus(None, &h.doc_mgr)
                .expect("ThreadMgr.OnSetFocus");
        }
        assert_eq!(
            h.text(),
            "telex",
            "Notepad blur must auto-restore English in original HWND (underline={underline})"
        );
        assert_eq!(
            get_hwnd_text(hwnd_b),
            "KHONG_CHAM",
            "Notepad blur must NEVER modify newly focused sibling HWND (underline={underline})"
        );
        assert!(!h.svc.is_composing());
        assert_eq!(h.open_compositions(), 0);
    }

    // 5. No-underline stale-caret guards in Notepad (mid-word mouse click, stale Backspace, stale Space)
    h.set_underline(false);
    h.reset_hwnd("hello ");

    // 5a. Mid-word click away: type `tieeng` -> `"hello tiêng"`, click to pos 0, type `hoaf `
    h.type_ascii("tieeng");
    assert_eq!(h.text(), "hello tiêng");
    set_hwnd_sel(hwnd, 0, 0);
    h.type_ascii("hoaf ");
    assert_eq!(
        h.text(),
        "hoà hello tiêng",
        "No-underline mid-word click must never corrupt original word"
    );

    // 5b. Stale Backspace on 1-char word: type `t` at end, move caret after `he`, press BS
    let full_end = h.text().encode_utf16().count();
    set_hwnd_sel(hwnd, full_end, full_end);
    h.type_ascii("t");
    assert_eq!(h.text(), "hoà hello tiêngt");
    set_hwnd_sel(hwnd, 6, 6); // right after `"hoà he"`
    let eaten = h.send_vk(VK_BACK.0);
    assert!(
        !eaten,
        "Stale-caret Backspace on 1-char word must pass through, not be swallowed"
    );
    assert_eq!(
        h.text(),
        "hoà hllo tiêngt",
        "Stale-caret Backspace must delete at relocated cursor, keeping original 't'"
    );

    // 5c. Stale Space on auto-restore word (`telex` -> `têlêx` at end, move caret to pos 0, press Space)
    let full_end2 = h.text().encode_utf16().count();
    set_hwnd_sel(hwnd, full_end2, full_end2);
    h.type_ascii(" telex");
    set_hwnd_sel(hwnd, 0, 0);
    let _ = h.send_vk(VK_SPACE.0);
    assert!(
        h.text().starts_with(' '),
        "Stale-caret Space must insert space at relocated cursor without corrupting text: {:?}",
        h.text()
    );

    // 6. Long Notepad line (> 4096 UTF-16 code units) exercises bounded GetWindowTextW fallback
    {
        let prefix = "a".repeat(4500);
        h.set_underline(false);
        h.reset_hwnd(&format!("{prefix} "));
        h.type_ascii("tieengs vieetj ");
        let actual = h.text();
        assert!(
            actual.starts_with(&prefix) && actual.ends_with(" tiếng việt "),
            "Long >4096-char Notepad line failed in no-underline mode (len={})",
            actual.len()
        );
    }

    // 7. VNI method on Notepad Win32 Edit (`tie6ng1 d9u7o7c5 ` + re-hydration `xin hoa` + `2`)
    for underline in [true, false] {
        h.set_underline(underline);
        h.reset_hwnd("");
        h.svc.state.borrow_mut().engine.config.method = InputMethod::Vni;
        h.type_ascii("tie6ng1 d9u7o7c5 2026 ");
        assert_eq!(
            h.text(),
            "tiếng được 2026 ",
            "Notepad VNI sentence failed (underline={underline})"
        );
        h.reset_hwnd("xin hoa");
        h.svc.state.borrow_mut().engine.config.method = InputMethod::Vni;
        h.type_ascii("2 ");
        assert_eq!(
            h.text(),
            "xin hoà ",
            "Notepad VNI re-hydration failed (underline={underline})"
        );
    }
    h.svc.state.borrow_mut().engine.config.method = InputMethod::Telex;

    // 8. Mid-word live toggle `underline: false -> true` must finish current word without duplicating
    h.set_underline(false);
    h.reset_hwnd("");
    h.type_ascii("tie");
    assert_eq!(h.text(), "tie");
    h.set_underline(true);
    h.type_ascii("engs vieetj ");
    assert_eq!(
        h.text(),
        "tiếng việt ",
        "Mid-word underline false->true toggle must never duplicate direct_text"
    );
    assert_eq!(h.open_compositions(), 0);
}

#[test]
fn explorer_rename_address_search_full_matrix() {
    let _guard = super::tests::TEST_COM_LOCK.lock().unwrap();
    let h = TsfHarness::new_cuas_win32_edit(ES_AUTOHSCROLL, "", true, "explorer.exe");
    let hwnd = h.child_hwnd.unwrap();

    for underline in [true, false] {
        h.set_underline(underline);

        // 1. Explorer F2 Rename file stem: `"báo cáo.docx"` with `0..7` selected -> `"dự án.docx"`
        h.reset_hwnd("báo cáo.docx");
        set_hwnd_sel(hwnd, 0, 7);
        h.type_ascii("duwj ans");
        assert!(h.svc.should_eat_key(
            Some(&h.context),
            WPARAM(VK_RETURN.0 as usize),
            LPARAM(0)
        ));
        let (committed, left_steps, _) = h.svc.finalize_buffer_with_boundary(None, true);
        h.svc.commit_text_cleanly(&h.context, committed, left_steps, None);
        assert_eq!(
            h.text(),
            "dự án.docx",
            "Explorer F2 stem rename failed (underline={underline})"
        );
        assert!(!h.svc.is_composing());
        assert_eq!(h.open_compositions(), 0);
        let (s, e) = win32_edit_get_sel(hwnd);
        assert_eq!((s, e), (5, 5), "Caret must sit right before .docx");

        // 2. Explorer F2 Rename partial trailing highlight (`Zalo [Alo]` -> `Zalo tiếng`, zero sticking)
        h.reset_hwnd("Zalo Alo");
        set_hwnd_sel(hwnd, 5, 8);
        h.type_ascii("tieengs");
        let (committed, _, _) = h.svc.finalize_buffer_with_boundary(None, true);
        h.svc.commit_text_cleanly(&h.context, committed, 0, None);
        assert_eq!(
            h.text(),
            "Zalo tiếng",
            "Explorer trailing selection replace failed (underline={underline})"
        );
        assert_eq!(h.open_compositions(), 0);

        // 3. Explorer New Folder English name auto-restore (`New folder` selected -> `software`)
        h.reset_hwnd("New folder");
        set_hwnd_sel(hwnd, 0, 10);
        h.type_ascii("software");
        let (committed, _, _) = h.svc.finalize_buffer_with_boundary(None, true);
        h.svc.commit_text_cleanly(&h.context, committed, 0, None);
        assert_eq!(
            h.text(),
            "software",
            "Explorer English folder rename failed (underline={underline})"
        );

        // 4. Explorer Address Bar path (`c:\users\admin\tieengs`) -> code passthrough preserves path!
        h.reset_hwnd("");
        h.type_ascii("c\\users\\admin\\tieengs");
        let (committed, _, _) = h.svc.finalize_buffer_with_boundary(None, true);
        h.svc.commit_text_cleanly(&h.context, committed, 0, None);
        assert_eq!(
            h.text(),
            "c\\users\\admin\\tieengs",
            "Explorer Address Bar path must stay raw ASCII (underline={underline})"
        );

        // 5. Explorer Search Box (`.gitignore ` + Vietnamese query `baos caos`)
        h.reset_hwnd("");
        h.type_ascii(".gitignore baos caos");
        let (committed, _, _) = h.svc.finalize_buffer_with_boundary(None, true);
        h.svc.commit_text_cleanly(&h.context, committed, 0, None);
        assert_eq!(
            h.text(),
            ".gitignore báo cáo",
            "Explorer Search dotfile + Vietnamese failed (underline={underline})"
        );

        // 6. Explorer Rename Esc behavior: untransformed `"alo"` passes Esc through; transformed `"mucj"` restores
        h.reset_hwnd("");
        h.type_ascii("alo");
        let eaten = h.send_vk(VK_ESCAPE.0);
        assert!(
            !eaten,
            "Esc on plain ASCII in Explorer rename must pass through (underline={underline})"
        );
        assert_eq!(h.text(), "alo");

        h.type_ascii(" mucj");
        let eaten_vn = h.send_vk(VK_ESCAPE.0);
        assert!(
            eaten_vn,
            "Esc on transformed Vietnamese must restore raw ASCII (underline={underline})"
        );
        assert_eq!(h.text(), "alo mucj");

        // 7. Explorer Rename with KBDVNTC digits & brackets (`2026-[nhaps]` -> `2026-[nháp]`)
        h.reset_hwnd("old.txt");
        set_hwnd_sel(hwnd, 0, 3);
        h.type_ascii("2026-[nhaps]");
        let (committed, _, _) = h.svc.finalize_buffer_with_boundary(None, true);
        h.svc.commit_text_cleanly(&h.context, committed, 0, None);
        assert_eq!(
            h.text(),
            "2026-[nháp].txt",
            "Explorer digits+brackets rename failed (underline={underline})"
        );
    }
}

#[test]
fn richedit50w_wordpad_full_matrix() {
    let _guard = super::tests::TEST_COM_LOCK.lock().unwrap();

    for underline in [true, false] {
        let h = TsfHarness::new_richedit50w("", underline);
        h.type_ascii("tieengs vieetj dduwowcj ");
        assert_eq!(
            h.text(),
            "tiếng việt được ",
            "RICHEDIT50W sentence failed (underline={underline})"
        );
        assert_eq!(h.open_compositions(), 0);

        // Mid-word Backspace + last-char Backspace
        h.type_ascii("tieengs\x08\x08ng t\x08");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng ",
            "RICHEDIT50W Backspace failed (underline={underline})"
        );

        // English auto-restore + Esc restore raw + Macro
        h.type_ascii("telex software. vieetj\x1b ;vn ");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng telex software. vieetj Việt Nam ",
            "RICHEDIT50W restore/macro failed (underline={underline})"
        );

        // Re-hydration (`hoa` + Space + BS + `f` -> `hoà`, then `n` -> `hoàn `)
        h.type_ascii("hoa \x08fn ");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng telex software. vieetj Việt Nam hoàn ",
            "RICHEDIT50W re-hydration failed (underline={underline})"
        );

        // Selection replacement (highlight trailing `"hoàn "` and replace with `"mới "`)
        let hwnd = h.child_hwnd.unwrap();
        let total = h.text().encode_utf16().count();
        set_hwnd_sel(hwnd, total - 5, total);
        h.type_ascii("mowis ");
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng telex software. vieetj Việt Nam mới ",
            "RICHEDIT50W selection replacement failed (underline={underline})"
        );

        // Blur commit mid-word
        h.type_ascii("telex");
        h.svc.finalize_context_on_blur(&h.context);
        assert_eq!(
            h.text(),
            "tiếng việt được tiếng telex software. vieetj Việt Nam mới telex",
            "RICHEDIT50W blur commit failed (underline={underline})"
        );
        assert_eq!(h.open_compositions(), 0);
    }
}

#[test]
fn tsf_native_chromium_electron_full_matrix() {
    let _guard = super::tests::TEST_COM_LOCK.lock().unwrap();

    for underline in [true, false] {
        let h = TsfHarness::new_tsf_native(underline);
        h.type_ascii("tieengs");
        assert_eq!(h.text(), "tiếng");
        if underline {
            assert!(h.open_compositions() >= 1);
        } else {
            assert_eq!(h.open_compositions(), 0);
        }

        // Simulate quirky host firing OnCompositionTerminated during no-underline mode:
        // must NOT wipe active `tiếng` word buffer when `slot.composition` is None!
        if !underline {
            let comp_sink: ITfCompositionSink =
                ComObjectInterface::<ITfCompositionSink>::as_interface_ref(&*h.svc).to_owned();
            unsafe {
                comp_sink
                    .OnCompositionTerminated(0, None)
                    .expect("OnCompositionTerminated");
            }
            assert!(
                h.svc.is_composing(),
                "Spurious OnCompositionTerminated must not wipe no-underline engine state"
            );
        }

        h.type_ascii(" vieetj telex. ;vn.");
        assert_eq!(
            h.text(),
            "tiếng việt telex. Việt Nam.",
            "TSF native sentence/restore/macro failed (underline={underline})"
        );
        assert_eq!(h.open_compositions(), 0);

        // Mid-word toggle underline ON <-> OFF cleanly between words
        h.set_underline(!underline);
        h.type_ascii(" dduwowcj ");
        assert_eq!(
            h.text(),
            "tiếng việt telex. Việt Nam. được ",
            "TSF native live underline toggle failed (from underline={underline})"
        );
        assert_eq!(h.open_compositions(), 0);
    }

    // No-underline stale-caret recovery on TSF native (simulating mouse click in Chrome/Electron)
    {
        let h = TsfHarness::new_tsf_native(false);
        h.type_ascii("hello tieeng");
        assert_eq!(h.text(), "hello tiêng");
        // Relocate caret to start (pos 0) mid-word
        set_context_selection(&h.context, h.tid, 0, 0);
        h.type_ascii("xin ");
        assert_eq!(
            h.text(),
            "xin hello tiêng",
            "TSF native stale-caret recovery must preserve original word untouched"
        );

        // Relocate caret mid-word on `telex` and press Space -> must insert space without deleting text
        let end = h.text().encode_utf16().count() as i32;
        set_context_selection(&h.context, h.tid, end, end);
        h.type_ascii(" telex");
        set_context_selection(&h.context, h.tid, 0, 0);
        let _ = h.send_vk(VK_SPACE.0);
        assert!(
            h.text().starts_with(" xin "),
            "TSF native stale-caret Space must insert space cleanly at relocated caret: {:?}",
            h.text()
        );
    }
}

#[test]
fn kbdvntc_live_windows_layout_diff_and_numpad_punctuation_suite() {
    let _guard = super::tests::TEST_COM_LOCK.lock().unwrap();

    // 1. Live Windows OS verification: query actual KBDUS (00000409) vs KBDVNTC (0000042a) across
    //    ALL 254 VKs x Shift x NumLock and assert ZERO unshielded KBDVNTC remapped keys exist.
    let us_klid = wide_nul("00000409");
    let vn_klid = wide_nul("0000042a");
    let hkl_us = unsafe { LoadKeyboardLayoutW(PCWSTR(us_klid.as_ptr()), KLF_NOTELLSHELL) }
        .expect("00000409 US layout must load");
    let hkl_vn = unsafe { LoadKeyboardLayoutW(PCWSTR(vn_klid.as_ptr()), KLF_NOTELLSHELL) }
        .expect("0000042a KBDVNTC layout must load");

    let to_key_text = |vk: u32, shift: bool, numlock: bool, hkl| -> String {
        let mut state = [0u8; 256];
        if shift {
            state[VK_SHIFT.0 as usize] = 0x80;
        }
        if numlock {
            state[0x90] = 0x01; // VK_NUMLOCK toggled
        }
        let scan = unsafe { MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC_EX, Some(hkl)) };
        let mut buf = [0u16; 8];
        // Flag 4 = keep keyboard dead-key state intact
        let rc = unsafe { ToUnicodeEx(vk, scan, &state, &mut buf, 4, Some(hkl)) };
        if rc <= 0 {
            String::new()
        } else {
            let n = (rc as usize).min(buf.len());
            String::from_utf16_lossy(&buf[..n])
        }
    };

    let mut diff_count = 0usize;
    for vk in 0x01u32..=0xFE {
        for numlock in [true, false] {
            for shift in [false, true] {
                let us = to_key_text(vk, shift, numlock, hkl_us);
                let vn = to_key_text(vk, shift, numlock, hkl_vn);
                if us != vn {
                    diff_count += 1;
                    assert!(
                        is_kbdvntc_remapped_vk(vk as u16),
                        "Unshielded KBDVNTC key VK=0x{vk:02X} (shift={shift}, numlock={numlock}): US={us:?} vs VN={vn:?}"
                    );
                    let expected_ch = us.chars().next();
                    assert_eq!(
                        vk_to_us_qwerty_with_state(vk as u16, shift, false),
                        expected_ch,
                        "US QWERTY decoder mismatch for KBDVNTC key VK=0x{vk:02X} (shift={shift}): expected {expected_ch:?}"
                    );
                }
            }
        }
    }
    assert!(
        diff_count >= 12,
        "Expected KBDVNTC to differ from US QWERTY on digits, VK_DECIMAL, =, [, ]"
    );

    // 2. End-to-end Numpad `.` (`VK_DECIMAL = 0x6E`) & punctuation tests on real Notepad CUAS Edit
    let h = TsfHarness::new_cuas_win32_edit(
        ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL,
        "",
        true,
        "notepad.exe",
    );
    for underline in [true, false] {
        h.set_underline(underline);
        h.reset_hwnd("");

        // 2a. IP address & decimals using Numpad `.` (`VK_DECIMAL`) in Vietnamese mode
        h.type_ascii("192");
        assert!(h.send_vk(VK_DECIMAL.0), "VK_DECIMAL must be eaten to shield from KBDVNTC ','");
        h.type_ascii("168");
        assert!(h.send_vk(VK_DECIMAL.0));
        h.type_ascii("1");
        assert!(h.send_vk(VK_DECIMAL.0));
        h.type_ascii("1 ");
        assert_eq!(
            h.text(),
            "192.168.1.1 ",
            "Numpad decimal must output '.' not ',' (underline={underline})"
        );

        // 2b. Numpad `.` mid-word commits Vietnamese word + appends '.' cleanly
        h.type_ascii("tieengs");
        assert!(h.send_vk(VK_DECIMAL.0));
        assert_eq!(
            h.text(),
            "192.168.1.1 tiếng.",
            "Numpad decimal after Vietnamese word failed (underline={underline})"
        );

        // 2c. Numpad `.` after English auto-restore word (`telex` + Numpad `.` + `exe` -> `telex.exe`)
        h.type_ascii(" telex");
        assert!(h.send_vk(VK_DECIMAL.0));
        h.type_ascii("exe ");
        assert_eq!(
            h.text(),
            "192.168.1.1 tiếng. telex.exe ",
            "Numpad decimal after English word + code passthrough failed (underline={underline})"
        );

        // 2d. Numpad `.` after macro (`;vn` + Numpad `.` -> `Việt Nam.`)
        h.type_ascii(";vn");
        assert!(h.send_vk(VK_DECIMAL.0));
        assert_eq!(
            h.text(),
            "192.168.1.1 tiếng. telex.exe Việt Nam.",
            "Numpad decimal after macro failed (underline={underline})"
        );

        // 2e. Numpad `.` in English mode (`enabled = false`, still on VIE KBDVNTC layout!)
        h.set_enabled(false);
        h.type_ascii(" 3");
        assert!(
            h.send_vk(VK_DECIMAL.0),
            "VK_DECIMAL must STILL be shielded in English mode under VIE profile"
        );
        h.type_ascii("14");
        assert_eq!(
            h.text(),
            "192.168.1.1 tiếng. telex.exe Việt Nam. 3.14",
            "Numpad decimal in English mode must output '.' not ',' (underline={underline})"
        );

        // 2f. Numpad operators (`+`, `-`, `*`, `/`) mid-word commit cleanly + when idle pass through
        h.set_enabled(true);
        h.reset_hwnd("");
        assert!(!h.svc.should_eat_key(Some(&h.context), WPARAM(VK_ADD.0 as usize), LPARAM(0)));
        assert!(!h.svc.should_eat_key(Some(&h.context), WPARAM(VK_SUBTRACT.0 as usize), LPARAM(0)));
        assert!(!h.svc.should_eat_key(Some(&h.context), WPARAM(VK_MULTIPLY.0 as usize), LPARAM(0)));
        assert!(!h.svc.should_eat_key(Some(&h.context), WPARAM(VK_DIVIDE.0 as usize), LPARAM(0)));
        // NumLock OFF sends VK_DELETE (never eaten)
        assert!(!h.svc.should_eat_key(Some(&h.context), WPARAM(VK_DELETE.0 as usize), LPARAM(0)));

        h.type_ascii("toans");
        assert!(h.send_vk(VK_ADD.0));
        h.type_ascii("hoas");
        assert!(h.send_vk(VK_SUBTRACT.0));
        h.type_ascii("lys");
        assert!(h.send_vk(VK_MULTIPLY.0));
        h.type_ascii("anh");
        assert!(h.send_vk(VK_DIVIDE.0));
        assert_eq!(
            h.text(),
            "toán+hoá-lý*anh/",
            "Numpad operators mid-word commit failed (underline={underline})"
        );

        // 2g. All ASCII punctuation keys (`,`, `.`, `;`, `'`, `` ` ``, `-`, `=`, `[`, `]`, `/`, `\`)
        h.reset_hwnd("");
        h.type_ascii("chaof, banj. khoer; 'ok' `1` a-b=c [x] /y \\z ");
        assert_eq!(
            h.text(),
            "chào, bạn. khoẻ; 'ok' `1` a-b=c [x] /y \\z ",
            "All ASCII punctuation keys failed (underline={underline})"
        );

        // 2h. Numpad digits (`VK_NUMPAD0..9`) arm digit-attached code passthrough (`0xdead`, `100ms`)
        h.reset_hwnd("");
        assert!(!h.send_vk(0x60)); // VK_NUMPAD0
        let hwnd = h.child_hwnd.unwrap();
        flush_utf16_to_edit_hwnd(hwnd, &['0' as u16]);
        h.type_ascii("xdead ");
        assert_eq!(
            h.text(),
            "0xdead ",
            "Numpad 0 + hex token must stay raw ASCII (underline={underline})"
        );
    }
}

#[test]
fn vietnamese_diacritics_and_tone_marks_full_suite() {
    let _guard = super::tests::TEST_COM_LOCK.lock().unwrap();

    let h = TsfHarness::new_cuas_win32_edit(
        ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL,
        "",
        true,
        "notepad.exe",
    );

    for underline in [true, false] {
        h.set_underline(underline);

        // 1. All 5 tones + tone removal (`z`) + live tone replacement (`s`->`f`->`r`->`x`->`j`)
        h.reset_hwnd("");
        h.svc.state.borrow_mut().engine.config.method = InputMethod::Telex;
        h.svc.state.borrow_mut().engine.config.tone_style = ToneStyle::Modern;
        h.type_ascii("ma mas maf mar max maj masz masf masfr masfrx masfrxj ");
        assert_eq!(
            h.text(),
            "ma má mà mả mã mạ ma mà mả mã mạ ",
            "Telex 5 tones / remove / replace failed (underline={underline})"
        );

        // 2. All vowel diacritics (`ă â ê ô ơ ư đ`) + standalone `w` -> `ư` in Telex
        h.reset_hwnd("");
        h.type_ascii("aw aa ee oo ow uw dd w ");
        assert_eq!(
            h.text(),
            "ă â ê ô ơ ư đ ư ",
            "Telex vowel diacritics failed (underline={underline})"
        );

        // 3. Double-tap undo for every tone & diacritic (`ss ff rr xx jj aa ee oo dd ww`)
        h.reset_hwnd("");
        h.type_ascii("cass maff marr maxx majj aaa eee ooo ddd aww oww uww ");
        assert_eq!(
            h.text(),
            "cas maf mar max maj aa ee oo dd aw ow uw ",
            "Telex double-tap undo failed (underline={underline})"
        );

        // 4. Tone placement: Modern (`hoà, thuý, khoẻ`) vs Classic (`hòa, thúy, khỏe`)
        h.reset_hwnd("");
        h.svc.state.borrow_mut().engine.config.tone_style = ToneStyle::Modern;
        h.type_ascii("hoaf thuys khoer toanf quyf giar quas ");
        assert_eq!(
            h.text(),
            "hoà thuý khoẻ toàn quỳ giả quá ",
            "Modern tone placement failed (underline={underline})"
        );

        h.reset_hwnd("");
        h.svc.state.borrow_mut().engine.config.tone_style = ToneStyle::Classic;
        h.type_ascii("hoaf thuys khoer toanf quyf giar quas ");
        assert_eq!(
            h.text(),
            "hòa thúy khỏe toàn quỳ giả quá ",
            "Classic tone placement failed (underline={underline})"
        );

        // 5. Complex diphthongs/triphthongs + free-order tone & diacritic placement
        h.reset_hwnd("");
        h.svc.state.borrow_mut().engine.config.tone_style = ToneStyle::Modern;
        h.type_ascii(
            "tieengs tieesng tiseeng nguyeenx nguyeexn nguowif dduwowcj khuyeen ngoaij tuowis huowu giuowngf quyeenr giaays ",
        );
        assert_eq!(
            h.text(),
            "tiếng tiếng tiếng nguyễn nguyễn người được khuyên ngoại tưới hươu giường quyển giấy ",
            "Complex diphthongs & free-order tones failed (underline={underline})"
        );

        // 6. Simple Telex: standalone `w` stays literal `w`, `uw`/`ow`/`aw` still transform
        h.reset_hwnd("");
        h.svc.state.borrow_mut().engine.config.method = InputMethod::SimpleTelex;
        h.type_ascii("w web dduwowcj tieengs ");
        assert_eq!(
            h.text(),
            "w web được tiếng ",
            "Simple Telex diacritics failed (underline={underline})"
        );

        // 7. VNI all 10 tone/diacritic digits (`1..9, 0`) + double-tap undo (`11`, `66`, `99`)
        h.reset_hwnd("");
        h.svc.state.borrow_mut().engine.config.method = InputMethod::Vni;
        h.svc.state.borrow_mut().engine.config.tone_style = ToneStyle::Modern;
        h.type_ascii(
            "ma1 ma2 ma3 ma4 ma5 ma10 a8 a6 e6 o6 o7 u7 d9 tie6ng1 nguo7i2 d9u7o7c5 ma11 a66 d99 ",
        );
        assert_eq!(
            h.text(),
            "má mà mả mã mạ ma ă â ê ô ơ ư đ tiếng người được ma1 a6 d9 ",
            "VNI all 10 mark keys & undo failed (underline={underline})"
        );
    }
}

#[test]
fn visual_underline_on_vs_off_richedit50w_pixel_and_hot_reload_probe() {
    use crate::guid::GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontW,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, FONT_CHARSET, FONT_CLIP_PRECISION,
        FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_NORMAL, SelectObject,
    };
    use windows::Win32::UI::TextServices::{
        GUID_PROP_ATTRIBUTE, TF_ATTR_INPUT, TF_DISPLAYATTRIBUTE, TF_LS_SOLID,
    };
    use windows::Win32::UI::WindowsAndMessaging::WM_SETFONT;

    let _guard = super::tests::TEST_COM_LOCK.lock().unwrap();

    const WM_PRINT: u32 = 0x0317;
    const PRF_CLIENT: isize = 0x04;
    const PRF_ERASEBKGND: isize = 0x08;

    #[implement(ITfEditSession)]
    struct ReadDisplayAttrSession {
        context: ITfContext,
        out_atom: Rc<RefCell<Option<i32>>>,
    }

    impl ITfEditSession_Impl for ReadDisplayAttrSession_Impl {
        fn DoEditSession(&self, ec: u32) -> Result<()> {
            let sr = unsafe { self.context.GetStart(ec)? };
            let er = unsafe { self.context.GetEnd(ec)? };
            unsafe {
                sr.ShiftEndToRange(ec, &er, TF_ANCHOR_END)?;
                if let Ok(prop) = self.context.GetProperty(&GUID_PROP_ATTRIBUTE) {
                    let mut enum_r = None;
                    if prop.EnumRanges(ec, &mut enum_r, &sr).is_ok()
                        && let Some(enum_r) = enum_r
                    {
                        loop {
                            let mut ranges = [None];
                            let mut fetched = 0u32;
                            if enum_r.Next(&mut ranges, &mut fetched).is_err() || fetched == 0 {
                                break;
                            }
                            if let Some(r) = ranges[0].take()
                                && let Ok(val) = prop.GetValue(ec, &r)
                                && !val.is_empty()
                                && let Ok(atom) = i32::try_from(&val)
                            {
                                *self.out_atom.borrow_mut() = Some(atom);
                                break;
                            }
                        }
                    }
                }
            }
            Ok(())
        }
    }

    let read_display_attr = |ctx: &ITfContext, tid: u32| -> Option<i32> {
        let out = Rc::new(RefCell::new(None));
        let sess: ITfEditSession = ReadDisplayAttrSession {
            context: ctx.clone(),
            out_atom: out.clone(),
        }
        .into();
        let _ = unsafe { ctx.RequestEditSession(tid, &sess, TF_ES_SYNC | TF_ES_READ) };
        let val = *out.borrow();
        drop(sess);
        val
    };

    let render_richedit = |underline: bool| -> (String, usize, Option<i32>, Option<i32>, Vec<u8>, i32, i32) {
        let h = TsfHarness::new_richedit50w("", underline);
        let hwnd = h.child_hwnd.unwrap();

        // Verify ITfDisplayAttributeProvider COM interface exposes TF_LS_DOT + TF_ATTR_INPUT
        let prov: ITfDisplayAttributeProvider =
            ComObjectInterface::<ITfDisplayAttributeProvider>::as_interface_ref(&*h.svc).to_owned();
        let info = unsafe { prov.GetDisplayAttributeInfo(&GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT) }
            .expect("GetDisplayAttributeInfo must succeed");
        let mut da = TF_DISPLAYATTRIBUTE::default();
        unsafe {
            info.GetAttributeInfo(&mut da).expect("GetAttributeInfo");
        }
        assert_eq!(da.lsStyle, TF_LS_SOLID);
        assert_eq!(da.bAttr, TF_ATTR_INPUT);
        let enum_da = unsafe { prov.EnumDisplayAttributeInfo() }.expect("EnumDisplayAttributeInfo");
        let mut items = [None];
        let mut fetched = 0u32;
        assert!(unsafe { enum_da.Next(&mut items, &mut fetched) }.is_ok());
        assert_eq!(fetched, 1);
        assert!(items[0].is_some());

        let font_name = wide_nul("Segoe UI");
        let hfont = unsafe {
            CreateFontW(
                -36,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                FONT_CHARSET(1),
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(5), // CLEARTYPE_QUALITY
                0,
                PCWSTR(font_name.as_ptr()),
            )
        };
        unsafe {
            let _ = SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(hfont.0 as usize)), Some(LPARAM(1)));
        }
        pump_messages();

        // Type `tieengs` and STOP mid-word (before Space!) to inspect live composition underline
        h.type_ascii("tieengs");
        let text = h.text();
        let open_comps = h.open_compositions();
        let atom_mid_word = read_display_attr(&h.context, h.tid);

        let (w, ht) = (320i32, 90i32);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -ht, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let hdc = unsafe { CreateCompatibleDC(None) };
        let hbmp = unsafe {
            CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .expect("CreateDIBSection")
        };
        let old = unsafe { SelectObject(hdc, hbmp.into()) };
        let slice = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, (w * ht * 4) as usize) };
        slice.fill(255);
        unsafe {
            let _ = SendMessageW(
                hwnd,
                WM_PRINT,
                Some(WPARAM(hdc.0 as usize)),
                Some(LPARAM(PRF_CLIENT | PRF_ERASEBKGND)),
            );
        }
        let pixels = slice.to_vec();
        unsafe {
            SelectObject(hdc, old);
            let _ = DeleteObject(hbmp.into());
            let _ = DeleteDC(hdc);
            let _ = DeleteObject(hfont.into());
        }

        // Now press Space to commit -> display attribute & composition MUST be cleared!
        h.type_ascii(" ");
        let atom_after_commit = read_display_attr(&h.context, h.tid);
        assert_eq!(h.open_compositions(), 0);
        (text, open_comps, atom_mid_word, atom_after_commit, pixels, w, ht)
    };

    let (t_on, comps_on, attr_on_mid, attr_on_after, px_on, w, ht) = render_richedit(true);
    let (t_off, comps_off, attr_off_mid, attr_off_after, px_off, _, _) = render_richedit(false);

    if let Ok(dir) = std::env::var("ULTIKEY_DUMP_VISUAL_DIR") {
        let save_bmp = |name: &str, px: &[u8]| {
            let path = std::path::Path::new(&dir).join(name);
            let file_size = 54 + px.len() as u32;
            let mut bmp = Vec::with_capacity(file_size as usize);
            bmp.extend_from_slice(b"BM");
            bmp.extend_from_slice(&file_size.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(&54u32.to_le_bytes());
            bmp.extend_from_slice(&40u32.to_le_bytes());
            bmp.extend_from_slice(&w.to_le_bytes());
            bmp.extend_from_slice(&(-ht).to_le_bytes());
            bmp.extend_from_slice(&1u16.to_le_bytes());
            bmp.extend_from_slice(&32u16.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(&(px.len() as u32).to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(px);
            let _ = std::fs::write(path, bmp);
        };
        save_bmp("richedit_underline_on.bmp", &px_on);
        save_bmp("richedit_underline_off.bmp", &px_off);
    }

    eprintln!(
        "[VISUAL RICHEDIT] ON : text={t_on:?} open_comps={comps_on} attr_mid={attr_on_mid:?} attr_after_commit={attr_on_after:?}"
    );
    eprintln!(
        "[VISUAL RICHEDIT] OFF: text={t_off:?} open_comps={comps_off} attr_mid={attr_off_mid:?} attr_after_commit={attr_off_after:?}"
    );

    assert_eq!(t_on, "tiếng");
    assert_eq!(t_off, "tiếng");
    assert!(comps_on >= 1, "underline=true must keep an active ITfComposition");
    assert!(
        attr_on_mid.is_some(),
        "underline=true must set GUID_PROP_ATTRIBUTE (TF_LS_DOT) on the composing range"
    );
    assert_eq!(
        attr_on_after, None,
        "GUID_PROP_ATTRIBUTE must be cleared cleanly after committing the word"
    );
    assert_eq!(comps_off, 0, "underline=false must leave ZERO active ITfComposition");
    assert_eq!(
        attr_off_mid, None,
        "underline=false must NEVER set GUID_PROP_ATTRIBUTE while typing"
    );
    assert_eq!(attr_off_after, None);

    // Verify live disk config hot-reload toggling composition_underline true -> false -> true
    let tmp_cfg = std::env::temp_dir().join(format!(
        "ultikey_tsf_underline_hotreload_{}.json",
        std::process::id()
    ));
    let mut cfg = AppConfig {
        composition_underline: true,
        ..Default::default()
    };
    cfg.save(&tmp_cfg).expect("save temp config true");

    let h = TsfHarness::new_tsf_native(false);
    {
        let mut st = h.svc.state.borrow_mut();
        st.cfg_path = tmp_cfg.clone();
        st.cfg_mtime = None;
        st.last_cfg_check = Instant::now() - Duration::from_secs(1);
    }
    h.svc.reload_config_if_changed();
    assert!(
        h.svc.state.borrow().app_cfg.composition_underline,
        "hot-reload must pick up composition_underline=true from disk"
    );
    h.type_ascii("tieengs");
    assert!(h.open_compositions() >= 1);
    assert!(read_display_attr(&h.context, h.tid).is_some());
    h.type_ascii(" ");
    assert_eq!(h.open_compositions(), 0);
    assert_eq!(read_display_attr(&h.context, h.tid), None);

    // Flip to false on disk (ensure mtime advances)
    std::thread::sleep(Duration::from_millis(20));
    cfg.composition_underline = false;
    cfg.save(&tmp_cfg).expect("save temp config false");
    {
        let mut st = h.svc.state.borrow_mut();
        st.cfg_mtime = None;
        st.last_cfg_check = Instant::now() - Duration::from_secs(1);
    }
    h.svc.reload_config_if_changed();
    assert!(
        !h.svc.state.borrow().app_cfg.composition_underline,
        "hot-reload must pick up composition_underline=false from disk"
    );
    h.type_ascii("vieetj");
    assert_eq!(h.open_compositions(), 0);
    assert_eq!(read_display_attr(&h.context, h.tid), None);
    h.type_ascii(" ");
    assert_eq!(h.text(), "tiếng việt ");
    let _ = std::fs::remove_file(&tmp_cfg);
}

#[test]
fn deep_audit_regressions_tsf_com_macros_and_win32_edit() {
    // 1. Deactivate() mid-word commits & closes open ITfComposition (zero orphaned underline / ref leak)
    {
        let h = TsfHarness::new_tsf_native(true);
        h.type_ascii("tieengs");
        assert!(h.open_compositions() >= 1);
        let tip: ITfTextInputProcessor =
            ComObjectInterface::<ITfTextInputProcessor>::as_interface_ref(&*h.svc).to_owned();
        unsafe { tip.Deactivate().expect("Deactivate must succeed") };
        assert_eq!(
            h.open_compositions(),
            0,
            "Deactivate() mid-word must end open ITfComposition cleanly"
        );
        assert_eq!(h.text(), "tiếng");
    }

    // 2. Non-`;` macro prefixes (`/mail`) must NOT corrupt URLs/paths/digits (`example.com/mail`, `v2/mail`)
    {
        let h = TsfHarness::new_tsf_native(false);
        {
            let mut st = h.svc.state.borrow_mut();
            st.app_cfg.macros_enabled = true;
            st.app_cfg.macros.insert("/mail".into(), "demo@example.com".into());
        }
        // `example.com/mail` -> dot + slash put engine in code context, must NOT expand `/mail`
        h.type_ascii("example.com/mail ");
        assert_eq!(h.text(), "example.com/mail ");
        // `v2/baos.vn` -> digit + slash put engine in code context, must NOT apply Telex `s` or start macro
        h.type_ascii("v2/baos.vn ");
        assert_eq!(h.text(), "example.com/mail v2/baos.vn ");
        // Standalone `/mail ` at word boundary DOES expand
        h.type_ascii("/mail ");
        assert_eq!(h.text(), "example.com/mail v2/baos.vn demo@example.com ");
    }

    // 3. Consonantal `đ`-prefixed UniKey macro (`đc -> được`) expands even with auto_restore_english=true
    {
        let h = TsfHarness::new_tsf_native(false);
        {
            let mut st = h.svc.state.borrow_mut();
            st.app_cfg.macros_enabled = true;
            st.app_cfg.auto_restore_english = true;
            st.app_cfg.macros.insert("đc".into(), "được".into());
            st.engine.config.auto_restore_english = true;
        }
        h.type_ascii("ddc ");
        assert_eq!(h.text(), "được ");
    }

    // 4. No-underline stale-caret recovery:
    //    - prefix-preserving macro ("ok" -> "ok cảm ơn bạn") on relocated caret must NOT append tail to unrelated text
    //    - `-` after relocated `;v` must emit `-` instead of being swallowed
    {
        let h = TsfHarness::new_cuas_win32_edit(
            ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL,
            "hello world ",
            false,
            "notepad.exe",
        );
        {
            let mut st = h.svc.state.borrow_mut();
            st.app_cfg.macros_enabled = true;
            st.app_cfg.macros.insert("ok".into(), "ok cảm ơn bạn".into());
        }
        let hwnd = h.child_hwnd.unwrap();
        h.type_ascii("ok");
        assert_eq!(h.text(), "hello world ok");
        // User clicks caret back to position 5 (right after "hello") before pressing Space
        set_hwnd_sel(hwnd, 5, 5);
        h.type_ascii(" ");
        assert_eq!(
            h.text(),
            "hello  world ok",
            "relocated caret with prefix-preserving macro must only insert Space, never macro tail"
        );

        // Now type `;v`, relocate caret to start (0), and press `-`
        let end = h.text().encode_utf16().count();
        set_hwnd_sel(hwnd, end, end);
        h.type_ascii(";v");
        set_hwnd_sel(hwnd, 0, 0);
        h.type_ascii("-");
        assert!(
            h.text().starts_with('-'),
            "non-word key `-` after stale no-underline macro buffer must still be inserted; got {:?}",
            h.text()
        );
    }

    // 5. No-underline selection replacement in Win32 Edit preserves single-step EM_UNDO (Ctrl+Z)
    {
        let h = TsfHarness::new_cuas_win32_edit(
            ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL,
            "hello world",
            false,
            "notepad.exe",
        );
        let hwnd = h.child_hwnd.unwrap();
        // Select "world" (UTF-16 range 6..11) and type `a`
        set_hwnd_sel(hwnd, 6, 11);
        h.type_ascii("a");
        assert_eq!(h.text(), "hello a");
        // Single EM_UNDO must restore "hello world" (proving selection was not pre-cleared in a separate undo step)
        const EM_UNDO: u32 = 0x00C7;
        unsafe {
            let _ = SendMessageW(hwnd, EM_UNDO, Some(WPARAM(0)), Some(LPARAM(0)));
        }
        assert_eq!(
            h.text(),
            "hello world",
            "single Ctrl+Z after replacing selection in no-underline Win32 Edit must restore original text"
        );
    }

    // 6. COM spec compliance: IEnumTfDisplayAttributeInfo::Next(ulcount > 1, ..., NULL) -> E_INVALIDARG
    {
        let provider: ITfDisplayAttributeProvider =
            ComObject::new(UltiKeyTextService::new()).into_interface();
        let enumerator = unsafe {
            provider
                .EnumDisplayAttributeInfo()
                .expect("EnumDisplayAttributeInfo")
        };
        let mut out: [Option<ITfDisplayAttributeInfo>; 2] = [None, None];
        let err = unsafe { enumerator.Next(&mut out, std::ptr::null_mut()) }
            .expect_err("Next(2, ..., NULL) must return E_INVALIDARG");
        assert_eq!(err.code(), E_INVALIDARG);
    }
}

#[test]
fn cuas_floating_transitory_extension_bypasses_start_composition_and_guards_synthetic_keys() {
    use crate::edit_session::is_transitory_floating_context;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::TextServices::{
        GUID_COMPARTMENT_TRANSITORYEXTENSION, ITfCompartmentMgr,
    };

    // 1. Char-level diff & synthetic SendInput event stamping (`ULTIKEY_SYNTHETIC_EXTRA_INFO`)
    assert_eq!(compute_char_diff("", "t"), (0, "t"));
    assert_eq!(compute_char_diff("t", "ti"), (0, "i"));
    assert_eq!(compute_char_diff("tiêng", "tiếng"), (3, "ếng"));
    assert_eq!(compute_char_diff("tiếng", "tiếng"), (0, ""));
    assert_eq!(compute_char_diff("a😀", "a😂"), (1, "😂"));

    let (ev_noop, del_noop) = build_cuas_inline_diff_events("tiếng", "tiếng");
    assert!(ev_noop.is_empty());
    assert_eq!(del_noop, 0);

    let (ev_diff, del_diff) = build_cuas_inline_diff_events("tiêng", "tiếng");
    assert_eq!(del_diff, 3);
    // 3 Backspace pairs (6) + 3 BMP Unicode pairs (6) = 12 events, all tagged with ULTIKEY_SYNTHETIC_EXTRA_INFO
    assert_eq!(ev_diff.len(), 12);
    for inp in &ev_diff {
        let extra = unsafe { inp.Anonymous.ki.dwExtraInfo };
        assert_eq!(extra, ULTIKEY_SYNTHETIC_EXTRA_INFO);
    }

    // 2. Native TSF & RichEdit50W must NEVER be misclassified as floating transitory popups
    {
        let h_native = TsfHarness::new_tsf_native(true);
        assert!(
            !is_transitory_floating_context(&h_native.context),
            "native TSF must not trigger floating transitory fallback"
        );
    }
    {
        let h_re = TsfHarness::new_richedit50w("", true);
        assert!(
            !is_transitory_floating_context(&h_re.context),
            "RICHEDIT50W must not trigger floating transitory fallback"
        );
    }

    // 3. DocumentMgr with GUID_COMPARTMENT_TRANSITORYEXTENSION = TF_TRANSITORYEXTENSION_FLOATING (1)
    //    must be detected immediately and NEVER open ITfComposition (preventing Windows' green-arrow box)
    {
        let h = TsfHarness::new_tsf_native(true);
        let mgr: ITfCompartmentMgr = h.doc_mgr.cast().expect("ITfCompartmentMgr");
        let comp = unsafe {
            mgr.GetCompartment(&GUID_COMPARTMENT_TRANSITORYEXTENSION)
                .expect("GUID_COMPARTMENT_TRANSITORYEXTENSION")
        };
        let floating = VARIANT::from(1i32); // TF_TRANSITORYEXTENSION_FLOATING
        unsafe {
            comp.SetValue(h.tid, &floating)
                .expect("SetValue TF_TRANSITORYEXTENSION_FLOATING");
        }
        assert!(
            is_transitory_floating_context(&h.context),
            "TF_TRANSITORYEXTENSION_FLOATING must be detected before StartComposition"
        );

        // Capture CUAS SendInput events deterministically without injecting into the live desktop,
        // and replay every VK_BACK + KEYEVENTF_UNICODE event into a virtual screen buffer!
        TEST_CUAS_INPUT_CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
        let replay_captured = || -> String {
            let events = TEST_CUAS_INPUT_CAPTURE.with(|c| {
                c.borrow_mut().as_mut().map(std::mem::take).unwrap_or_default()
            });
            let mut u16_buf: Vec<u16> = Vec::new();
            for inp in events {
                let ki = unsafe { inp.Anonymous.ki };
                assert_eq!(ki.dwExtraInfo, ULTIKEY_SYNTHETIC_EXTRA_INFO);
                if (ki.dwFlags & KEYEVENTF_KEYUP) != KEYBD_EVENT_FLAGS(0) {
                    continue;
                }
                if (ki.dwFlags & KEYEVENTF_UNICODE) != KEYBD_EVENT_FLAGS(0) {
                    u16_buf.push(ki.wScan);
                } else if ki.wVk == VK_BACK {
                    u16_buf.pop();
                }
            }
            String::from_utf16_lossy(&u16_buf)
        };

        // Even with underline=true, typing must NOT open any ITfComposition (which triggers the green-arrow box)
        let key_sink: ITfKeyEventSink =
            ComObjectInterface::<ITfKeyEventSink>::as_interface_ref(&*h.svc).to_owned();
        for vk in [b'T' as u16, b'I' as u16, b'E' as u16, b'E' as u16, b'N' as u16, b'G' as u16, b'S' as u16] {
            let eat = unsafe {
                key_sink
                    .OnTestKeyDown(&h.context, WPARAM(vk as usize), LPARAM(0))
                    .expect("OnTestKeyDown")
                    .as_bool()
            };
            assert!(eat);
            let _ = unsafe {
                key_sink
                    .OnKeyDown(&h.context, WPARAM(vk as usize), LPARAM(0))
                    .expect("OnKeyDown")
            };
            assert_eq!(
                h.open_compositions(),
                0,
                "floating transitory context must NEVER open an ITfComposition"
            );
        }
        assert_eq!(h.svc.state.borrow().slot.borrow().cuas_inline_text, "tiếng");

        // 4. Synthetic VK_PACKET (from KEYEVENTF_UNICODE) MUST pass through OnTestKeyDown untouched
        //    without committing or resetting the active composition!
        let eat_packet = unsafe {
            key_sink
                .OnTestKeyDown(&h.context, WPARAM(VK_PACKET.0 as usize), LPARAM(0))
                .expect("OnTestKeyDown VK_PACKET")
                .as_bool()
        };
        assert!(!eat_packet, "VK_PACKET must pass through untouched");
        assert!(
            h.svc.is_composing(),
            "VK_PACKET must NEVER commit/clear active composition"
        );
        assert_eq!(h.svc.state.borrow().slot.borrow().cuas_inline_text, "tiếng");

        // 5. Fallback pending synthetic VK_BACK counter passes synthetic Backspaces through without
        //    eating them, then eats the next genuine user Backspace cleanly
        {
            let mut st = h.svc.state.borrow_mut();
            st.synthetic_backspaces_pending = 2;
            st.synthetic_backspaces_deadline = Some(Instant::now() + Duration::from_secs(5));
        }
        for _ in 0..2 {
            let eat_bs = unsafe {
                key_sink
                    .OnTestKeyDown(&h.context, WPARAM(VK_BACK.0 as usize), LPARAM(0))
                    .expect("OnTestKeyDown synthetic VK_BACK")
                    .as_bool()
            };
            assert!(!eat_bs, "pending synthetic VK_BACK must pass through");
        }
        assert_eq!(h.svc.state.borrow().slot.borrow().cuas_inline_text, "tiếng");
        let eat_real_bs = unsafe {
            key_sink
                .OnTestKeyDown(&h.context, WPARAM(VK_BACK.0 as usize), LPARAM(0))
                .expect("OnTestKeyDown real VK_BACK")
                .as_bool()
        };
        assert!(eat_real_bs, "genuine user VK_BACK after synthetic ones must be eaten");

        // Commit via Space and verify the replayed virtual app screen received exact `"tiếng "`!
        let _ = unsafe {
            key_sink
                .OnKeyDown(&h.context, WPARAM(VK_SPACE.0 as usize), LPARAM(0))
                .expect("OnKeyDown Space")
        };
        assert_eq!(replay_captured(), "tiếng ");

        // Type English auto-restore word `telex ` and verify backspaces restore `"telex "` cleanly!
        for vk in [b'T' as u16, b'E' as u16, b'L' as u16, b'E' as u16, b'X' as u16, VK_SPACE.0] {
            let _ = unsafe {
                key_sink
                    .OnKeyDown(&h.context, WPARAM(vk as usize), LPARAM(0))
                    .expect("OnKeyDown telex")
            };
        }
        assert_eq!(replay_captured(), "telex ");

        // 6. Blur in CUAS inline mode clears state cleanly and emits ZERO SendInput events
        for vk in [b'V' as u16, b'I' as u16, b'E' as u16, b'E' as u16, b'T' as u16, b'J' as u16] {
            let _ = unsafe {
                key_sink
                    .OnKeyDown(&h.context, WPARAM(vk as usize), LPARAM(0))
                    .expect("OnKeyDown viet")
            };
        }
        assert_eq!(replay_captured(), "việt");
        h.svc.finalize_context_on_blur(&h.context);
        assert!(!h.svc.is_composing());
        assert!(h.svc.state.borrow().slot.borrow().cuas_inline_text.is_empty());
        assert_eq!(
            replay_captured(),
            "",
            "blur in CUAS inline mode must NEVER emit SendInput into the newly focused window"
        );
        TEST_CUAS_INPUT_CAPTURE.with(|c| *c.borrow_mut() = None);
    }

    // 7. Dedicated class matchers for msctf.dll's exact floating box classes (`MSCTFIME Composition`,
    //    `DefaultCompositionWindow`) and async keystroke-#2 recovery when the popup spawns after
    //    keystroke #1's RequestEditSession returns (e.g. Qt/Telegram/Java/game CUAS windows).
    {
        use crate::edit_session::{is_dedicated_comp_popup_class, is_floating_ime_window_class};
        assert!(is_dedicated_comp_popup_class("MSCTFIME Composition"));
        assert!(is_dedicated_comp_popup_class("DefaultCompositionWindow"));
        assert!(!is_dedicated_comp_popup_class("CiceroUIWndFrame"));
        assert!(is_floating_ime_window_class("MSCTFIME Composition"));
        assert!(is_floating_ime_window_class("DefaultCompositionWindow"));
        assert!(is_floating_ime_window_class("CiceroUIWndFrame"));
        assert!(is_floating_ime_window_class("MSCTFIME UI"));

        let h = TsfHarness::new_tsf_native(true);
        TEST_CUAS_INPUT_CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
        TEST_FORCE_FLOATING_COMP_POPUP.with(|c| *c.borrow_mut() = false);

        let key_sink: ITfKeyEventSink =
            ComObjectInterface::<ITfKeyEventSink>::as_interface_ref(&*h.svc).to_owned();

        // Keystroke #1 ('t') starts a TSF composition before msctf.dll paints `MSCTFIME Composition`
        let _ = unsafe { key_sink.OnKeyDown(&h.context, WPARAM(b'T' as usize), LPARAM(0)) };
        assert!(h.open_compositions() >= 1);

        // Now msctf.dll asynchronously displays `MSCTFIME Composition` before keystroke #2 ('i')!
        TEST_FORCE_FLOATING_COMP_POPUP.with(|c| *c.borrow_mut() = true);
        for vk in [b'I' as u16, b'E' as u16, b'E' as u16, b'N' as u16, b'G' as u16, b'S' as u16, VK_SPACE.0] {
            let _ = unsafe { key_sink.OnKeyDown(&h.context, WPARAM(vk as usize), LPARAM(0)) };
            assert_eq!(
                h.open_compositions(),
                0,
                "once MSCTFIME Composition appears, composition must be cancelled immediately"
            );
        }
        TEST_FORCE_FLOATING_COMP_POPUP.with(|c| *c.borrow_mut() = false);

        // Verify ALL characters including keystroke #1 ('t') were emitted inline cleanly with ZERO loss!
        let events = TEST_CUAS_INPUT_CAPTURE.with(|c| c.borrow_mut().take().unwrap_or_default());
        let mut u16_buf: Vec<u16> = Vec::new();
        for inp in events {
            let ki = unsafe { inp.Anonymous.ki };
            if (ki.dwFlags & KEYEVENTF_KEYUP) != KEYBD_EVENT_FLAGS(0) {
                continue;
            }
            if (ki.dwFlags & KEYEVENTF_UNICODE) != KEYBD_EVENT_FLAGS(0) {
                u16_buf.push(ki.wScan);
            } else if ki.wVk == VK_BACK {
                u16_buf.pop();
            }
        }
        assert_eq!(
            String::from_utf16_lossy(&u16_buf),
            "tiếng ",
            "async MSCTFIME Composition recovery must preserve keystroke #1 and emit full word inline"
        );
    }

    // 8. Word-baseline delta catches an untitled/localized `CiceroUIWndFrame` popping up
    //    asynchronously between keystroke #1 and #2 even when a pre-existing Language Bar (1) exists
    {
        let h = TsfHarness::new_tsf_native(true);
        TEST_CUAS_INPUT_CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
        TEST_FORCE_FLOATING_COMP_POPUP.with(|c| *c.borrow_mut() = false);
        TEST_EXTRA_FLOATING_POPUP_COUNT.with(|c| *c.borrow_mut() = 1); // pre-existing Language Bar

        let key_sink: ITfKeyEventSink =
            ComObjectInterface::<ITfKeyEventSink>::as_interface_ref(&*h.svc).to_owned();

        // Keystroke #1 ('t'): pre-existing Language Bar (1 == 1) must NOT false-trigger
        let _ = unsafe { key_sink.OnKeyDown(&h.context, WPARAM(b'T' as usize), LPARAM(0)) };
        assert!(
            h.open_compositions() >= 1,
            "pre-existing Language Bar must NOT falsely abort normal TSF composition"
        );

        // Between keystroke #1 and #2, Windows spawns a new untitled CiceroUIWndFrame (count 1 -> 2)
        TEST_EXTRA_FLOATING_POPUP_COUNT.with(|c| *c.borrow_mut() = 2);
        for vk in [b'I' as u16, b'E' as u16, b'E' as u16, b'N' as u16, b'G' as u16, b'S' as u16, VK_SPACE.0] {
            let _ = unsafe { key_sink.OnKeyDown(&h.context, WPARAM(vk as usize), LPARAM(0)) };
            assert_eq!(h.open_compositions(), 0);
        }
        TEST_EXTRA_FLOATING_POPUP_COUNT.with(|c| *c.borrow_mut() = 0);

        let events = TEST_CUAS_INPUT_CAPTURE.with(|c| c.borrow_mut().take().unwrap_or_default());
        let mut u16_buf: Vec<u16> = Vec::new();
        for inp in events {
            let ki = unsafe { inp.Anonymous.ki };
            if (ki.dwFlags & KEYEVENTF_KEYUP) != KEYBD_EVENT_FLAGS(0) {
                continue;
            }
            if (ki.dwFlags & KEYEVENTF_UNICODE) != KEYBD_EVENT_FLAGS(0) {
                u16_buf.push(ki.wScan);
            } else if ki.wVk == VK_BACK {
                u16_buf.pop();
            }
        }
        assert_eq!(String::from_utf16_lossy(&u16_buf), "tiếng ");
    }

    // 9. Regression for `FFaFacFaceFacebFaceboFacebooFacebook` duplication in File Explorer Rename:
    //    even if a floating IME popup is visible elsewhere on the desktop, Win32 `Edit` controls
    //    (Explorer Rename / Notepad) MUST stay on native inline TSF and NEVER ping-pong into
    //    `abort_floating_comp_popup_if_present` -> `apply_cuas_inline_update`.
    {
        let h = TsfHarness::new_cuas_win32_edit(ES_AUTOHSCROLL, "", true, "explorer.exe");
        TEST_CUAS_INPUT_CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
        TEST_FORCE_FLOATING_COMP_POPUP.with(|c| *c.borrow_mut() = true);

        h.type_ascii("facebook ");

        TEST_FORCE_FLOATING_COMP_POPUP.with(|c| *c.borrow_mut() = false);
        let leaked = TEST_CUAS_INPUT_CAPTURE.with(|c| c.borrow_mut().take().unwrap_or_default());

        assert!(
            leaked.is_empty(),
            "Win32 Edit (Explorer Rename) must NEVER fall into CUAS SendInput fallback; leaked {} events",
            leaked.len()
        );
        assert_eq!(
            h.text(),
            "facebook ",
            "Win32 Edit must never duplicate cumulative text (`ffafacface...`)"
        );
    }
}

#[test]
fn shell_folder_rename_cursor_movement_and_special_cases_suite() {
    let _guard = super::tests::TEST_COM_LOCK.lock().unwrap();
    let mut h = TsfHarness::new_cuas_win32_edit(ES_AUTOHSCROLL, "", true, "explorer.exe");
    let hwnd = h.child_hwnd.unwrap();
    let hwnd_next = h.add_sibling_edit("Folder 2");

    struct ResetShellFlag;
    impl Drop for ResetShellFlag {
        fn drop(&mut self) {
            TEST_FORCE_SHELL_RENAME.with(|c| *c.borrow_mut() = false);
        }
    }
    TEST_FORCE_SHELL_RENAME.with(|c| *c.borrow_mut() = true);
    let _reset = ResetShellFlag;

    // Even with global `composition_underline = true`, Shell Rename MUST use direct atomic
    // Win32 Edit mode (zero open CUAS compositions, zero lost words on click-outside/cursor move).
    h.set_underline(true);

    // 1. Type Vietnamese folder name over "New folder" selection, verify text is ALREADY in
    //    GetWindowTextW BEFORE Enter/blur (so clicking outside never drops the last word!)
    h.reset_hwnd("New folder");
    set_hwnd_sel(hwnd, 0, 10);
    h.type_ascii("thuw mujc");
    assert_eq!(h.open_compositions(), 0);
    assert_eq!(
        h.text(),
        "thư mục",
        "Shell Rename must synchronously hold full text in Edit before blur/Enter"
    );

    // 2. Move cursor via Left/Home mid-composition: commit synchronously, never teleport `"mục"`!
    let eaten_left = h.send_vk(VK_LEFT.0);
    assert!(!eaten_left, "VK_LEFT must pass through after synchronous commit");
    assert!(!h.svc.is_composing());
    assert_eq!(h.text(), "thư mục");

    // Simulate cursor moved to position 0 (Home), insert `"01_"` + `"mowis "`
    set_hwnd_sel(hwnd, 0, 0);
    h.type_ascii("01_");
    assert_eq!(h.text(), "01_thư mục");
    // Move cursor to middle right after `"01_thư "` (pos 7), insert `"mowis "`
    set_hwnd_sel(hwnd, 7, 7);
    h.type_ascii("mowis ");
    assert_eq!(h.text(), "01_thư mới mục");

    // 3. Mouse-click cursor relocation mid-word:
    //    3a. Click after `"thư"` (pos 6: `"01_thư| mới mục"`) while `"mục"` was composing ->
    //        proactively clears stale state and re-hydrates `"thư"` + `s` -> `"thứ"`!
    h.reset_hwnd("thư mục");
    set_hwnd_sel(hwnd, 7, 7);
    h.type_ascii(" mowis"); // `"thư mục mới"`, composing `"mới"` at caret 11
    assert_eq!(h.text(), "thư mục mới");
    set_hwnd_sel(hwnd, 3, 3); // mouse click right after `"thư"`
    h.type_ascii("s");
    assert_eq!(
        h.text(),
        "thứ mục mới",
        "Mouse click after word must clear stale buffer and re-hydrate word at new cursor"
    );

    //    3b. Click in the MIDDLE of letters (`"da|ta"`) and type `s` -> MUST NOT re-hydrate `"da"` into `"dá"`!
    h.reset_hwnd("data");
    set_hwnd_sel(hwnd, 2, 2); // `"da|ta"`
    h.type_ascii("s");
    assert_eq!(
        h.text(),
        "dasta",
        "Mid-word caret must NEVER re-hydrate preceding prefix (`dáta`)"
    );

    //    3c. Click between IDENTICAL words (`"mục mục"`): caret offset check catches relocation!
    h.reset_hwnd("mục ");
    set_hwnd_sel(hwnd, 4, 4);
    h.type_ascii("mujc"); // `"mục mục"`, caret at 7
    assert_eq!(h.text(), "mục mục");
    set_hwnd_sel(hwnd, 3, 3); // mouse click after the FIRST `"mục"` (identical text, different offset!)
    let eaten_esc = h.send_vk(VK_ESCAPE.0);
    assert!(
        !eaten_esc,
        "Mouse click to identical earlier word must clear stale state so Esc cancels rename immediately"
    );

    //    3d. Drag-select a substring while composing and press Backspace / type replacement
    h.reset_hwnd("thư ");
    set_hwnd_sel(hwnd, 4, 4);
    h.type_ascii("mujc"); // `"thư mục"`, composing `"mục"`
    set_hwnd_sel(hwnd, 0, 3); // drag-select `"thư"`
    let eaten_bs = h.send_vk(VK_BACK.0);
    assert!(!eaten_bs, "Backspace over dragged selection must delete selection");
    assert_eq!(h.text(), " mục");

    set_hwnd_sel(hwnd, 0, 0);
    h.type_ascii("duwj");
    assert_eq!(h.text(), "dự mục");

    // 4. Special folder naming patterns: `_`, `01.`, `1.2.`, `@`, Numpad digit mid-word
    h.reset_hwnd("");
    h.type_ascii("thuw_mujc_mowis");
    assert_eq!(h.text(), "thư_mục_mới");

    h.reset_hwnd("");
    h.type_ascii("01.taif lieeuj");
    assert_eq!(h.text(), "01.tài liệu");

    h.reset_hwnd("");
    h.type_ascii("1.2.kees hoachj");
    assert_eq!(h.text(), "1.2.kế hoạch");

    // Re-hydration after `_` and `01.` inside folder rename
    h.reset_hwnd("thư_muc");
    set_hwnd_sel(hwnd, 7, 7);
    h.type_ascii("j");
    assert_eq!(h.text(), "thư_mục");

    h.reset_hwnd("01.bao");
    set_hwnd_sel(hwnd, 6, 6);
    h.type_ascii("s");
    assert_eq!(h.text(), "01.báo");

    // Numpad digit (`VK_NUMPAD1 = 0x61`) mid-word commits atomically as `"thư mục1"`
    h.reset_hwnd("");
    h.type_ascii("thuw mujc");
    assert!(h.send_vk(0x61));
    assert_eq!(h.text(), "thư mục1");
    assert!(!h.svc.is_composing());

    // 5. Illegal Windows filename chars (`/`, `\`, `:`) while composing MUST NOT be injected via
    //    EM_REPLACESEL and MUST NOT poison code_passthrough for the next Vietnamese word!
    h.reset_hwnd("");
    h.type_ascii("thuw mujc");
    let key_sink: ITfKeyEventSink =
        ComObjectInterface::<ITfKeyEventSink>::as_interface_ref(&*h.svc).to_owned();
    for illegal_vk in [VK_OEM_2.0, VK_OEM_5.0] {
        let eat = unsafe {
            key_sink
                .OnTestKeyDown(&h.context, WPARAM(illegal_vk as usize), LPARAM(0))
                .expect("OnTestKeyDown illegal")
                .as_bool()
        };
        assert!(!eat, "Illegal filename char 0x{illegal_vk:X} must pass to Explorer tooltip, not EM_REPLACESEL");
    }
    assert_eq!(h.text(), "thư mục");
    h.type_ascii(" mowis");
    assert_eq!(
        h.text(),
        "thư mục mới",
        "Rejected illegal filename char must never poison code_passthrough"
    );

    // 6. Macro sanitization in Shell Rename (`;date` -> no `/`, `;time` -> no `:`)
    h.reset_hwnd("");
    h.type_ascii(";date ");
    let date_out = h.text();
    assert!(
        !date_out.contains('/') && date_out.contains('-'),
        ";date in Shell Rename must sanitize '/' to '-', got {date_out:?}"
    );
    h.reset_hwnd("");
    h.type_ascii(";time ");
    let time_out = h.text();
    assert!(
        !time_out.contains(':') && time_out.contains('-'),
        ";time in Shell Rename must sanitize ':' to '-', got {time_out:?}"
    );

    // 7. Rapid Tab transition to sibling Edit #2 while Edit #1 is still alive:
    //    must immediately type into Edit #2 without corrupting Edit #1!
    h.reset_hwnd("");
    h.type_ascii("thuw mujc");
    unsafe {
        let _ = SetFocus(Some(hwnd_next));
    }
    set_hwnd_sel(hwnd_next, 0, 8); // `"Folder 2"` selected
    h.type_ascii("baos caos");
    assert_eq!(h.text(), "thư mục", "Edit #1 must remain intact after Tab focus move");
    assert_eq!(
        get_hwnd_text(hwnd_next),
        "báo cáo",
        "Edit #2 must cleanly replace its selection after rapid focus switch"
    );
}
