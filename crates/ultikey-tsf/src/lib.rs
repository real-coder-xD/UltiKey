// Rust | crates/ultikey-tsf/src/lib.rs | COM DLL entrypoints & IClassFactory for ultikey_tsf.dll

mod display_attr;
mod edit_session;
mod guid;
mod register;
mod text_service;

use crate::guid::CLSID_ULTIKEY_TEXT_SERVICE;
use crate::text_service::UltiKeyTextService;
use std::ffi::c_void;
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use ultikey_core::logger::{LogLevel, extract_panic_message, log_line};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, HMODULE, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_core::{BOOL, GUID, HRESULT, IUnknown, Interface, Result, implement};

static DLL_HMODULE: AtomicIsize = AtomicIsize::new(0);
static DLL_REF_COUNT: AtomicUsize = AtomicUsize::new(0);

#[inline]
pub(crate) fn dll_add_ref() {
    DLL_REF_COUNT.fetch_add(1, Ordering::SeqCst);
}

#[inline]
pub(crate) fn dll_release() {
    loop {
        let cur = DLL_REF_COUNT.load(Ordering::SeqCst);
        if cur == 0
            || DLL_REF_COUNT
                .compare_exchange(cur, cur - 1, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        {
            break;
        }
    }
}

#[implement(IClassFactory)]
struct UltiKeyClassFactory;

impl UltiKeyClassFactory {
    fn new() -> Self {
        dll_add_ref();
        Self
    }
}

impl Drop for UltiKeyClassFactory {
    fn drop(&mut self) {
        dll_release();
    }
}

impl IClassFactory_Impl for UltiKeyClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: windows_core::Ref<'_, IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        if ppvobject.is_null() || riid.is_null() {
            return Err(E_INVALIDARG.into());
        }
        unsafe {
            *ppvobject = std::ptr::null_mut();
        }
        if !punkouter.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }

        let service: IUnknown = UltiKeyTextService::new().into();
        let hr = unsafe { service.query(riid, ppvobject) };
        hr.ok()
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() {
            dll_add_ref();
        } else {
            dll_release();
        }
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllMain(hmodule: HMODULE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        DLL_HMODULE.store(hmodule.0 as isize, Ordering::SeqCst);
    }
    BOOL(1)
}

/// # Safety
/// Called by Windows COM runtime with valid `rclsid`, `riid`, and writable `ppv` pointers.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let res = catch_unwind(|| {
        if rclsid.is_null() || riid.is_null() || ppv.is_null() {
            return E_INVALIDARG;
        }
        unsafe {
            *ppv = std::ptr::null_mut();
            if *rclsid != CLSID_ULTIKEY_TEXT_SERVICE {
                return CLASS_E_CLASSNOTAVAILABLE;
            }
            let factory: IUnknown = UltiKeyClassFactory::new().into();
            factory.query(riid, ppv)
        }
    });
    match res {
        Ok(hr) => hr,
        Err(payload) => {
            log_line(
                LogLevel::Error,
                "ultikey-tsf",
                None,
                &format!("PANIC in DllGetClassObject: {}", extract_panic_message(&*payload)),
            );
            E_FAIL
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if DLL_REF_COUNT.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllRegisterServer() -> HRESULT {
    let res = catch_unwind(|| {
        let hmod = HMODULE(DLL_HMODULE.load(Ordering::SeqCst) as *mut c_void);
        match register::register_server(hmod) {
            Ok(()) => {
                log_line(LogLevel::Info, "ultikey-tsf", None, "DllRegisterServer succeeded");
                S_OK
            }
            Err(e) => {
                log_line(
                    LogLevel::Error,
                    "ultikey-tsf",
                    None,
                    &format!("DllRegisterServer failed: {e}"),
                );
                e.code()
            }
        }
    });
    match res {
        Ok(hr) => hr,
        Err(payload) => {
            log_line(
                LogLevel::Error,
                "ultikey-tsf",
                None,
                &format!("PANIC in DllRegisterServer: {}", extract_panic_message(&*payload)),
            );
            E_FAIL
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllUnregisterServer() -> HRESULT {
    let res = catch_unwind(|| match register::unregister_server() {
        Ok(()) => {
            log_line(LogLevel::Info, "ultikey-tsf", None, "DllUnregisterServer succeeded");
            S_OK
        }
        Err(e) => {
            log_line(
                LogLevel::Error,
                "ultikey-tsf",
                None,
                &format!("DllUnregisterServer failed: {e}"),
            );
            e.code()
        }
    });
    match res {
        Ok(hr) => hr,
        Err(payload) => {
            log_line(
                LogLevel::Error,
                "ultikey-tsf",
                None,
                &format!("PANIC in DllUnregisterServer: {}", extract_panic_message(&*payload)),
            );
            E_FAIL
        }
    }
}
