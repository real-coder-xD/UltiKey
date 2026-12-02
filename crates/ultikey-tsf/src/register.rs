// Rust | crates/ultikey-tsf/src/register.rs | COM CLSID, TSF Profile & Category registration

use crate::guid::{
    CLSID_ULTIKEY_TEXT_SERVICE, GUID_ULTIKEY_PROFILE, LANGID_VIETNAMESE, PROFILE_NAME,
    SERVICE_DESC, format_guid_braced,
};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIP_KEYBOARD, GUID_TFCAT_TIPCAP_COMLESS, GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_SECUREMODE, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED, ITfCategoryMgr, ITfInputProcessorProfileMgr,
};
use windows_core::{GUID, PCWSTR, Result};

/// Standard TSF GUIDs (`msctf.h`): enable IME in both classic Win32 and UWP/Immersive apps (Edge, Notepad, Start).
const GUID_TFCAT_TIPCAP_IMMERSIVEENABLED: GUID =
    GUID::from_u128(0x3A4259AC_640D_4AD4_89F7_1EB67E7C4EE8);
const GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT: GUID =
    GUID::from_u128(0x13A016DF_560B_46CD_947A_4C3AF1E0E35D);

/// Match Microsoft's built-in Vietnamese Telex TIP categories: intentionally omit
/// `GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT` and `GUID_TFCAT_TIPCAP_UIELEMENTENABLED` so
/// Windows Input Indicator does NOT reserve an extra CJK IME-mode slot (`(X) IME is disabled`)
/// next to `VIE` on the taskbar.
const CATEGORIES: &[GUID] = &[
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_SECUREMODE,
    GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_IMMERSIVEENABLED,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
];

/// Categories registered by older builds that must be cleaned up on upgrade/uninstall.
const LEGACY_CATEGORIES: &[GUID] = &[
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
];

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_module_path(hmodule: HMODULE) -> Result<String> {
    let mut buf = vec![0u16; 1024];
    let len = unsafe { GetModuleFileNameW(Some(hmodule), &mut buf) } as usize;
    if len == 0 {
        return Err(windows_core::Error::from_win32());
    }
    Ok(String::from_utf16_lossy(&buf[..len]))
}

fn reg_set_sz(hkey: HKEY, name: Option<&str>, value: &str) -> Result<()> {
    let name_w = name.map(to_wide_null);
    let val_w = to_wide_null(value);
    let bytes = unsafe {
        std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2)
    };
    let status = unsafe {
        RegSetValueExW(
            hkey,
            name_w
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null()),
            Some(0),
            REG_SZ,
            Some(bytes),
        )
    };
    status.ok()
}

fn register_com_server(dll_path: &str) -> Result<()> {
    let clsid_str = format_guid_braced(&CLSID_ULTIKEY_TEXT_SERVICE);
    let subkey = to_wide_null(&format!("CLSID\\{clsid_str}"));
    let inproc_subkey = to_wide_null(&format!("CLSID\\{clsid_str}\\InprocServer32"));

    unsafe {
        let mut hkey = HKEY::default();
        RegCreateKeyExW(
            HKEY_CLASSES_ROOT,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()?;
        let r1 = reg_set_sz(hkey, None, SERVICE_DESC);
        let _ = RegCloseKey(hkey);
        r1?;

        let mut hkey_inproc = HKEY::default();
        RegCreateKeyExW(
            HKEY_CLASSES_ROOT,
            PCWSTR(inproc_subkey.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey_inproc,
            None,
        )
        .ok()?;
        let r2 = reg_set_sz(hkey_inproc, None, dll_path)
            .and_then(|_| reg_set_sz(hkey_inproc, Some("ThreadingModel"), "Apartment"));
        let _ = RegCloseKey(hkey_inproc);
        r2
    }
}

fn unregister_com_server() {
    let clsid_str = format_guid_braced(&CLSID_ULTIKEY_TEXT_SERVICE);
    let subkey = to_wide_null(&format!("CLSID\\{clsid_str}"));
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CLASSES_ROOT, PCWSTR(subkey.as_ptr()));
    }
}

pub fn register_server(hmodule: HMODULE) -> Result<()> {
    let dll_path = get_module_path(hmodule)?;
    register_com_server(&dll_path)?;

    let hr_init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let need_uninit = hr_init.is_ok();

    let res = (|| -> Result<()> {
        let profile_mgr: ITfInputProcessorProfileMgr =
            unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)? };

        let desc_w: Vec<u16> = PROFILE_NAME.encode_utf16().collect();
        // Pass NULL hklSubstitute so Windows does NOT spawn a duplicate "VIE US" keyboard layout alongside UltiKey.
        // KBDVNTC number-row/bracket keys are shielded natively in `text_service.rs`.
        let hkl_none = HKL(std::ptr::null_mut());

        unsafe {
            // Clear any prior registration first so Windows updates profile metadata & native "VIE" label cleanly
            let _ = profile_mgr.UnregisterProfile(
                &CLSID_ULTIKEY_TEXT_SERVICE,
                LANGID_VIETNAMESE,
                &GUID_ULTIKEY_PROFILE,
                0,
            );
            // Pass empty icon path (`&[]`) so Windows Win+Space switcher displays native "VIE" matching "ENG",
            // and `bEnabledByDefault = false` (matching Microsoft's built-in Vietnamese Telex) so regsvr32
            // never triggers legacy Preload `VIE US` fallback — the installer activates UltiKey cleanly via User Profile.
            profile_mgr.RegisterProfile(
                &CLSID_ULTIKEY_TEXT_SERVICE,
                LANGID_VIETNAMESE,
                &GUID_ULTIKEY_PROFILE,
                &desc_w,
                &[],
                0,
                hkl_none,
                0,
                false,
                0,
            )?;
        }

        let cat_mgr: ITfCategoryMgr =
            unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)? };
        for cat in LEGACY_CATEGORIES {
            unsafe {
                let _ = cat_mgr.UnregisterCategory(
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                    cat,
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                );
            }
        }
        for cat in CATEGORIES {
            unsafe {
                cat_mgr.RegisterCategory(
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                    cat,
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                )?;
            }
        }
        Ok(())
    })();

    if need_uninit {
        unsafe { CoUninitialize() };
    }
    res
}

pub fn unregister_server() -> Result<()> {
    let hr_init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let need_uninit = hr_init.is_ok();

    if let Ok(cat_mgr) =
        unsafe { CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) }
    {
        for cat in CATEGORIES.iter().chain(LEGACY_CATEGORIES.iter()) {
            unsafe {
                let _ = cat_mgr.UnregisterCategory(
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                    cat,
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                );
            }
        }
    }

    if let Ok(profile_mgr) = unsafe {
        CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        )
    } {
        unsafe {
            let _ = profile_mgr.UnregisterProfile(
                &CLSID_ULTIKEY_TEXT_SERVICE,
                LANGID_VIETNAMESE,
                &GUID_ULTIKEY_PROFILE,
                0,
            );
        }
    }

    if need_uninit {
        unsafe { CoUninitialize() };
    }
    unregister_com_server();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsf_categories_match_windows_vietnamese_telex_without_ime_disabled_slot() {
        assert!(CATEGORIES.contains(&GUID_TFCAT_TIP_KEYBOARD));
        assert!(CATEGORIES.contains(&GUID_TFCAT_TIPCAP_SECUREMODE));
        assert!(CATEGORIES.contains(&GUID_TFCAT_TIPCAP_COMLESS));
        assert!(CATEGORIES.contains(&GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT));
        assert!(CATEGORIES.contains(&GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT));

        // Must NEVER re-register CJK mode categories that spawn the stray `(X) IME is disabled` icon next to VIE.
        assert!(!CATEGORIES.contains(&GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT));
        assert!(!CATEGORIES.contains(&GUID_TFCAT_TIPCAP_UIELEMENTENABLED));

        // Legacy upgrade cleanup must explicitly unregister both removed categories.
        assert!(LEGACY_CATEGORIES.contains(&GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT));
        assert!(LEGACY_CATEGORIES.contains(&GUID_TFCAT_TIPCAP_UIELEMENTENABLED));
    }
}
