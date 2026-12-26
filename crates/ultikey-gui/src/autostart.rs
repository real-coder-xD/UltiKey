// Rust | crates/ultikey-gui/src/autostart.rs | Manage HKCU Run entry + optional Task Scheduler Admin (/RL HIGHEST) startup

use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcessToken, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
use windows_core::PCWSTR;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_RUN_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE_NAME: &str = "UltiKey";
pub const ADMIN_TASK_NAME: &str = "UltiKeyAdmin";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

pub fn current_exe_path() -> Option<String> {
    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len]))
}

fn current_exe_command() -> Option<String> {
    let path = current_exe_path()?;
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

/// Returns `true` when the current `UltiKey.exe` process holds an elevated Administrator token.
pub fn is_current_process_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut TOKEN_ELEVATION as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

/// Build `schtasks.exe` arguments to create the elevated logon task (`UltiKeyAdmin` / `/RL HIGHEST`).
pub(crate) fn build_admin_task_create_args(exe_path: &str) -> Vec<String> {
    let tr = format!("\"{exe_path}\" --minimized");
    vec![
        "/Create".to_string(),
        "/TN".to_string(),
        ADMIN_TASK_NAME.to_string(),
        "/SC".to_string(),
        "ONLOGON".to_string(),
        "/RL".to_string(),
        "HIGHEST".to_string(),
        "/TR".to_string(),
        tr,
        "/F".to_string(),
    ]
}

/// Build `schtasks.exe` command-line string for `ShellExecuteExW("runas", "schtasks.exe", ...)`.
pub(crate) fn build_admin_task_create_cmdline(exe_path: &str) -> String {
    format!(
        "/Create /TN \"{ADMIN_TASK_NAME}\" /SC ONLOGON /RL HIGHEST /TR \"\\\"{exe_path}\\\" --minimized\" /F"
    )
}

pub(crate) fn build_admin_task_delete_args() -> Vec<String> {
    vec![
        "/Delete".to_string(),
        "/TN".to_string(),
        ADMIN_TASK_NAME.to_string(),
        "/F".to_string(),
    ]
}

pub(crate) fn build_admin_task_delete_cmdline() -> String {
    format!("/Delete /TN \"{ADMIN_TASK_NAME}\" /F")
}

/// Query whether the elevated logon Task Scheduler job `UltiKeyAdmin` currently exists.
pub fn is_admin_autostart_enabled() -> bool {
    Command::new("schtasks.exe")
        .args(["/Query", "/TN", ADMIN_TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn run_elevated_shell_command(file: &str, params: &str, hide: bool) -> bool {
    let verb_w = to_wide_null("runas");
    let file_w = to_wide_null(file);
    let params_w = to_wide_null(params);
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb_w.as_ptr()),
        lpFile: PCWSTR(file_w.as_ptr()),
        lpParameters: PCWSTR(params_w.as_ptr()),
        nShow: if hide { SW_HIDE.0 } else { SW_SHOWNORMAL.0 },
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut sei).is_err() {
            return false;
        }
        if !sei.hProcess.0.is_null() {
            let _ = WaitForSingleObject(sei.hProcess, 8_000);
            let _ = CloseHandle(sei.hProcess);
        }
        true
    }
}

/// Enable or disable elevated Task Scheduler startup (`/RL HIGHEST`) so UltiKey runs as Admin
/// without UAC prompts at logon and can type Vietnamese inside elevated windows.
pub fn set_admin_autostart(enable: bool) -> Result<(), String> {
    let exe_path = current_exe_path().ok_or_else(|| "Không xác định được đường dẫn UltiKey.exe".to_string())?;
    if is_current_process_elevated() {
        let args = if enable {
            build_admin_task_create_args(&exe_path)
        } else {
            build_admin_task_delete_args()
        };
        let out = Command::new("schtasks.exe")
            .args(&args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Lỗi chạy schtasks: {e}"))?;
        if !out.status.success() && (enable || is_admin_autostart_enabled()) {
            return Err("Không cập nhật được Task Scheduler UltiKeyAdmin".to_string());
        }
    } else {
        let cmdline = if enable {
            build_admin_task_create_cmdline(&exe_path)
        } else {
            build_admin_task_delete_cmdline()
        };
        if !run_elevated_shell_command("schtasks.exe", &cmdline, true) {
            return Err("Người dùng đã hủy UAC hoặc không có quyền Admin".to_string());
        }
        if enable && !is_admin_autostart_enabled() {
            return Err("Tạo tác vụ khởi động Admin không thành công".to_string());
        }
        if !enable && is_admin_autostart_enabled() {
            return Err("Gỡ tác vụ khởi động Admin không thành công".to_string());
        }
    }
    Ok(())
}

/// Relaunch `UltiKey.exe` immediately with UAC elevation (`runas`).
pub fn relaunch_as_admin() -> bool {
    let Some(exe_path) = current_exe_path() else {
        return false;
    };
    let verb_w = to_wide_null("runas");
    let file_w = to_wide_null(&exe_path);
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        lpVerb: PCWSTR(verb_w.as_ptr()),
        lpFile: PCWSTR(file_w.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut sei).is_ok() }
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

    #[test]
    fn admin_task_schtasks_args_and_cmdline_are_well_formed() {
        let exe = r"C:\Program Files\UltiKey\UltiKey.exe";
        let args = build_admin_task_create_args(exe);
        assert!(args.contains(&"/Create".to_string()));
        assert!(args.contains(&"ONLOGON".to_string()));
        assert!(args.contains(&"HIGHEST".to_string()));
        assert!(args.contains(&ADMIN_TASK_NAME.to_string()));
        assert!(args.contains(&format!("\"{exe}\" --minimized")));

        let cmd = build_admin_task_create_cmdline(exe);
        assert!(cmd.contains("/RL HIGHEST"));
        assert!(cmd.contains("--minimized"));
        assert!(cmd.contains(ADMIN_TASK_NAME));

        let del_args = build_admin_task_delete_args();
        assert_eq!(del_args, vec!["/Delete", "/TN", ADMIN_TASK_NAME, "/F"]);
        assert_eq!(
            build_admin_task_delete_cmdline(),
            format!("/Delete /TN \"{ADMIN_TASK_NAME}\" /F")
        );

        // Elevation check must never panic in either elevated or non-elevated shells
        let _ = is_current_process_elevated();
    }
}
