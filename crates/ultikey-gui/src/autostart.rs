// Rust | crates/ultikey-gui/src/autostart.rs | Manage HKCU Run entry for UltiKey Control Panel

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_core::PCWSTR;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_RUN_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE_NAME: &str = "UltiKey";

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Windows Task Manager stores startup approval as a binary blob under
/// `Explorer\StartupApproved\Run\<ValueName>`: first byte even (`0x02`/`0x06`) = enabled,
/// odd (`0x03`/`0x07`) = disabled by user.
pub(crate) fn is_startup_approved_disabled_bytes(data: &[u8]) -> bool {
    data.first().is_some_and(|&b| (b & 1) == 1)
}

fn is_disabled_in_startup_approved() -> bool {
    let subkey = to_wide_null(STARTUP_APPROVED_RUN_SUBKEY);
    let val = to_wide_null(VALUE_NAME);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut buf = [0u8; 32];
        let mut size = buf.len() as u32;
        let disabled = RegQueryValueExW(
            hkey,
            PCWSTR(val.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
        .is_ok()
            && is_startup_approved_disabled_bytes(&buf[..(size as usize).min(buf.len())]);
        let _ = RegCloseKey(hkey);
        disabled
    }
}

fn clear_startup_approved_override() {
    let subkey = to_wide_null(STARTUP_APPROVED_RUN_SUBKEY);
    let val = to_wide_null(VALUE_NAME);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_WRITE,
            &mut hkey,
        )
        .is_ok()
        {
            let _ = RegDeleteValueW(hkey, PCWSTR(val.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
}

fn current_exe_command() -> Option<String> {
    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if len == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..len]);
    Some(format!("\"{path}\" --minimized"))
}

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide_null(RUN_SUBKEY);
    let val = to_wide_null(VALUE_NAME);
    let run_exists = unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut size = 0u32;
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(val.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        exists
    };
    run_exists && !is_disabled_in_startup_approved()
}

pub fn set_autostart(enable: bool) -> bool {
    let subkey = to_wide_null(RUN_SUBKEY);
    let val = to_wide_null(VALUE_NAME);
    unsafe {
        let mut hkey = HKEY::default();
        if enable {
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut hkey,
                None,
            )
            .is_err()
            {
                return false;
            }
        } else {
            let open_res = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_WRITE,
                &mut hkey,
            );
            if open_res == ERROR_FILE_NOT_FOUND {
                clear_startup_approved_override();
                return true;
            }
            if open_res.is_err() {
                return false;
            }
        }
        let ok = if enable {
            if let Some(cmd) = current_exe_command() {
                let cmd_w = to_wide_null(&cmd);
                let bytes = std::slice::from_raw_parts(cmd_w.as_ptr() as *const u8, cmd_w.len() * 2);
                let wrote = RegSetValueExW(hkey, PCWSTR(val.as_ptr()), Some(0), REG_SZ, Some(bytes)).is_ok();
                if wrote {
                    clear_startup_approved_override();
                }
                wrote
            } else {
                false
            }
        } else {
            let del_res = RegDeleteValueW(hkey, PCWSTR(val.as_ptr()));
            let removed = del_res.is_ok() || del_res == ERROR_FILE_NOT_FOUND;
            if removed {
                clear_startup_approved_override();
            }
            removed
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_approved_disabled_detection_matches_windows_format() {
        assert!(!is_startup_approved_disabled_bytes(&[]));
        assert!(!is_startup_approved_disabled_bytes(&[0x02, 0x00, 0x00, 0x00]));
        assert!(!is_startup_approved_disabled_bytes(&[0x06, 0x00, 0x00, 0x00]));
        assert!(is_startup_approved_disabled_bytes(&[0x03, 0x00, 0x00, 0x00]));
        assert!(is_startup_approved_disabled_bytes(&[0x07, 0x00, 0x00, 0x00]));
    }
}
