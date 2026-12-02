// Rust | crates/ultikey-setup/src/installer.rs | Self-contained UltiKey TSF Installer & Uninstaller logic

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, WPARAM};
use windows::Win32::Security::{
    DuplicateTokenEx, GetTokenInformation, SecurityImpersonation, TOKEN_ADJUST_DEFAULT,
    TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY, TokenPrimary,
    TokenSessionId,
};
use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ,
    RegCloseKey, RegCreateKeyW, RegDeleteTreeW, RegDeleteValueW, RegEnumValueW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::Win32::System::Threading::{
    CREATE_NEW_PROCESS_GROUP, CREATE_PROCESS_LOGON_FLAGS, CreateProcessWithTokenW,
    GetCurrentProcess, LOGON_WITH_PROFILE, OpenProcess, OpenProcessToken, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, STARTUPINFOW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetKeyboardLayoutList, HKL, UnloadKeyboardLayout,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetShellWindow, GetWindowThreadProcessId, HWND_BROADCAST, PostMessageW,
    SPIF_SENDCHANGE, SYSTEM_PARAMETERS_INFO_ACTION, SystemParametersInfoW, WM_APP,
    WM_SETTINGCHANGE,
};
use windows_core::{Interface, PCWSTR, PWSTR};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const WM_TRAY_SHUTDOWN: u32 = WM_APP + 53;
const SPI_SETLANGTOGGLE: SYSTEM_PARAMETERS_INFO_ACTION = SYSTEM_PARAMETERS_INFO_ACTION(0x005B);
const CLSID_TEXT_SERVICE: &str = "{B9E47A10-6C21-4F3A-9D82-1A4E55F80C01}";
const ULTIKEY_TIP_SPEC: &str =
    "042A:{B9E47A10-6C21-4F3A-9D82-1A4E55F80C01}{B9E47A10-6C21-4F3A-9D82-1A4E55F80C02}";
const POWERSHELL_EXE: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const TASKKILL_EXE: &str = r"C:\Windows\System32\taskkill.exe";
const ICACLS_EXE: &str = r"C:\Windows\System32\icacls.exe";
const EXPLORER_EXE: &str = r"C:\Windows\explorer.exe";

pub const INSTALL_DIR: &str = r"C:\Program Files\UltiKey";
pub const DATA_DIR: &str = r"C:\ProgramData\UltiKey";
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_RUN_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const ARP_SUBKEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\UltiKey";

// Embedded release payloads staged by scripts/build-setup.ps1 (Dual-Arch x64 + x86 WoW64 TSF)
const PAYLOAD_TSF_DLL_X64: &[u8] = include_bytes!("../payload/ultikey_tsf.dll");
const PAYLOAD_TSF_DLL_X86: &[u8] = include_bytes!("../payload/ultikey_tsf_x86.dll");
const PAYLOAD_GUI_EXE: &[u8] = include_bytes!("../payload/UltiKey.exe");
const PAYLOAD_CTL_EXE: &[u8] = include_bytes!("../payload/ultikey-ctl.exe");

#[derive(Debug, Clone)]
pub struct InstallOptions {
    pub create_shortcuts: bool,
    pub autostart: bool,
    pub launch_after: bool,
    pub restart_explorer_on_upgrade: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            create_shortcuts: true,
            autostart: true,
            launch_after: true,
            restart_explorer_on_upgrade: false,
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Evict ONLY the redundant plain `0000042a` (`VIE US` / `0x0409042A`) keyboard layout from
/// `Preload`, `Substitutes`, and the live win32k HKL table while keeping `00000409` (`ENG`)
/// and the hidden `d001042a` TSF carrier backing `VIE (UltiKey)`.
fn purge_vie_us_layout() {
    unsafe {
        // Ensure this thread isn't sitting on 0x0409042A before unloading it
        let _ = ActivateKeyboardLayout(HKL(0x0409_0409usize as *mut _), Default::default());

        // 1. Remove `0000042a` from HKCU\Keyboard Layout\Preload (keep `00000409`, `d001042a`, etc.)
        let preload_sub = to_wide_null(r"Keyboard Layout\Preload");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(preload_sub.as_ptr()),
            Some(0),
            KEY_READ | KEY_WRITE,
            &mut hkey,
        )
        .is_ok()
        {
            let mut entries: Vec<(u32, String, String)> = Vec::new();
            let mut idx = 0u32;
            loop {
                let mut name_buf = [0u16; 64];
                let mut name_len = name_buf.len() as u32;
                let mut data_buf = [0u16; 64];
                let mut data_len = (data_buf.len() * 2) as u32;
                let mut ty = 0u32;
                let st = RegEnumValueW(
                    hkey,
                    idx,
                    Some(windows_core::PWSTR(name_buf.as_mut_ptr())),
                    &mut name_len,
                    None,
                    Some(&mut ty),
                    Some(data_buf.as_mut_ptr().cast::<u8>()),
                    Some(&mut data_len),
                );
                if st.is_err() {
                    break;
                }
                let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let u16_len = ((data_len as usize) / 2).min(data_buf.len());
                let val_end = data_buf[..u16_len]
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(u16_len);
                let val = String::from_utf16_lossy(&data_buf[..val_end]);
                let order = name.parse::<u32>().unwrap_or(u32::MAX);
                entries.push((order, name, val));
                idx += 1;
            }

            if entries.iter().any(|(_, _, v)| v.eq_ignore_ascii_case("0000042a")) {
                entries.sort_by_key(|(ord, _, _)| *ord);
                for (_, name, _) in &entries {
                    let nw = to_wide_null(name);
                    let _ = RegDeleteValueW(hkey, PCWSTR(nw.as_ptr()));
                }
                let mut next_idx = 1u32;
                for (_, _, val) in &entries {
                    if !val.eq_ignore_ascii_case("0000042a") {
                        set_reg_sz(hkey, &next_idx.to_string(), val);
                        next_idx += 1;
                    }
                }
            }
            let _ = RegCloseKey(hkey);
        }

        // 2. Remove `0000042a -> 00000409` substitute (the mapping that creates "VIE US")
        let subs_sub = to_wide_null(r"Keyboard Layout\Substitutes");
        let mut hsubs = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subs_sub.as_ptr()),
            Some(0),
            KEY_WRITE,
            &mut hsubs,
        )
        .is_ok()
        {
            for stale in ["0000042a", "0000042A"] {
                let w = to_wide_null(stale);
                let _ = RegDeleteValueW(hsubs, PCWSTR(w.as_ptr()));
            }
            let _ = RegCloseKey(hsubs);
        }

        // 3. Unload live `0x0409042A` ("VIE US") HKL from the running desktop session
        let count = GetKeyboardLayoutList(None);
        if count > 0 {
            let mut hkls = vec![HKL::default(); count as usize];
            let got = GetKeyboardLayoutList(Some(&mut hkls));
            for &hkl in &hkls[..(got.max(0) as usize).min(hkls.len())] {
                let raw = (hkl.0 as usize) & 0xFFFF_FFFF;
                if raw == 0x0409_042A {
                    let _ = UnloadKeyboardLayout(hkl);
                }
            }
        }
    }
}

/// Sync Windows 10/11 `Win + Space` switcher using the official `Set-WinUserLanguageList` API
/// (same mechanism as Windows Settings -> Language), then evict any leftover `0x0409042A` ("VIE US") HKL:
/// - On install: keeps existing non-Vietnamese languages (e.g. `en-US` -> `ENG`) and configures
///   `vi-VN` with ONLY UltiKey TIP (`VIE`), eliminating any duplicate `VIE US` layout.
/// - On uninstall: removes UltiKey TIP cleanly from `vi*` and updates the switcher immediately.
fn sync_windows_input_profiles(install: bool) {
    let script = if install {
        format!(
            "$ErrorActionPreference='SilentlyContinue'; \
             $tip='{ULTIKEY_TIP_SPEC}'; \
             $list = Get-WinUserLanguageList; \
             if (-not $list -or $list.Count -eq 0) {{ $list = New-WinUserLanguageList -Language 'en-US' }}; \
             $kept = New-Object 'System.Collections.Generic.List[Microsoft.InternationalSettings.Commands.WinUserLanguage]'; \
             foreach ($item in $list) {{ if ($item.LanguageTag -notmatch '^vi(-|$)') {{ $kept.Add($item) }} }}; \
             $vi = (New-WinUserLanguageList -Language 'vi-VN')[0]; \
             $vi.InputMethodTips.Clear(); \
             $vi.InputMethodTips.Add($tip); \
             $kept.Add($vi); \
             Set-WinUserLanguageList $kept -Force"
        )
    } else {
        format!(
            "$ErrorActionPreference='SilentlyContinue'; \
             $tip='{ULTIKEY_TIP_SPEC}'; \
             $list = Get-WinUserLanguageList; \
             if ($list) {{ \
                 $kept = New-Object 'System.Collections.Generic.List[Microsoft.InternationalSettings.Commands.WinUserLanguage]'; \
                 foreach ($item in $list) {{ \
                     $rem = @($item.InputMethodTips | Where-Object {{ $_ -and -not $_.Equals($tip, 'OrdinalIgnoreCase') }}); \
                     $item.InputMethodTips.Clear(); \
                     foreach ($r in $rem) {{ $item.InputMethodTips.Add($r) }}; \
                     if ($item.InputMethodTips.Count -gt 0) {{ $kept.Add($item) }} \
                 }}; \
                 if ($kept.Count -eq 0) {{ $kept = New-WinUserLanguageList -Language 'en-US' }}; \
                 Set-WinUserLanguageList $kept -Force \
             }}"
        )
    };
    let _ = run_hidden(
        POWERSHELL_EXE,
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script],
    );
    // Run AFTER Set-WinUserLanguageList so any stale `0000042a` / `0x0409042A` ("VIE US") is evicted last.
    purge_vie_us_layout();
}

fn run_hidden(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Không chạy được {program}: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} thoát với mã {:?}",
            output.status.code()
        ))
    }
}

fn stop_running_gui() {
    // Ask the running tray cleanly to remove its System Tray icon (`NIM_DELETE`) first so no ghost icon lingers.
    let tray_cls = to_wide_null("UltiKeyModernTrayHiddenClass");
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(tray_cls.as_ptr()), PCWSTR::null()) } {
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_TRAY_SHUTDOWN, WPARAM(0), LPARAM(0));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }

    for name in ["UltiKey.exe", "ultikey-gui.exe", "ultikey-daemon.exe"] {
        let _ = Command::new(TASKKILL_EXE)
            .args(["/F", "/IM", name])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
}

fn is_hotswap_backup_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ((lower.starts_with("ultikey_tsf.old") || lower.starts_with("ultikey_tsf_x86.old"))
        && lower.ends_with(".dll"))
        || ((lower.starts_with("ultikey.old")
            || lower.starts_with("ultikey-ctl.old")
            || lower.starts_with("ultikeysetup.old"))
            && lower.ends_with(".exe"))
}

fn sweep_old_dlls(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if is_hotswap_backup_name(&s) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

fn unique_old_backup_path(path: &Path) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let pid = std::process::id();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("ultikey_tsf");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("dll");
    path.with_file_name(format!("{stem}.old.{stamp}.{pid}.{ext}"))
}

/// Write file directly, or hot-swap via rename + `MOVEFILE_DELAY_UNTIL_REBOOT` if locked.
/// Returns `Ok(true)` if a hot-swap rename was required (meaning an active process held the old file).
fn write_file_with_hotswap(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    let write_err = match fs::write(path, bytes) {
        Ok(()) => return Ok(false),
        Err(e) => e,
    };
    if !path.exists() {
        return Err(format!("Không ghi được {}: {write_err}", path.display()));
    }
    // Locked by an open Windows process -> hot-swap rename and schedule old file cleanup on reboot
    let backup = unique_old_backup_path(path);

    fs::rename(path, &backup)
        .map_err(|e| format!("File {} đang bị khóa và không đổi tên được: {e}", path.display()))?;

    if let Err(e) = fs::write(path, bytes) {
        // Roll back rename so the previous working binary is not left missing.
        let _ = fs::rename(&backup, path);
        return Err(format!("Không ghi được {}: {e}", path.display()));
    }

    let backup_w = to_wide_null(&backup.to_string_lossy());
    unsafe {
        let _ = MoveFileExW(PCWSTR(backup_w.as_ptr()), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT);
    }
    Ok(true)
}

fn set_reg_sz(hkey: HKEY, name: &str, value: &str) {
    let n = to_wide_null(name);
    let v = to_wide_null(value);
    unsafe {
        let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2);
        let _ = RegSetValueExW(hkey, PCWSTR(n.as_ptr()), Some(0), REG_SZ, Some(bytes));
    }
}

fn set_reg_dword(hkey: HKEY, name: &str, value: u32) {
    let n = to_wide_null(name);
    let bytes = value.to_le_bytes();
    unsafe {
        let _ = RegSetValueExW(hkey, PCWSTR(n.as_ptr()), Some(0), REG_DWORD, Some(&bytes));
    }
}

/// Register UltiKey in Windows Settings -> Apps -> Installed Apps (Add/Remove Programs).
fn register_arp_uninstall(install_dir: &Path, gui_path: &Path, setup_copy_path: &Path) {
    let subkey = to_wide_null(ARP_SUBKEY);
    let mut hkey = HKEY::default();
    let res = unsafe { RegCreateKeyW(HKEY_LOCAL_MACHINE, PCWSTR(subkey.as_ptr()), &mut hkey) };
    if res.is_err() {
        return;
    }
    set_reg_sz(hkey, "DisplayName", "UltiKey — Bộ gõ tiếng Việt (Windows TSF)");
    set_reg_sz(hkey, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    set_reg_sz(hkey, "Publisher", "UltiKey");
    set_reg_sz(hkey, "DisplayIcon", &format!("{},0", gui_path.display()));
    set_reg_sz(hkey, "InstallLocation", &install_dir.to_string_lossy());
    set_reg_sz(hkey, "UninstallString", &format!("\"{}\"", setup_copy_path.display()));
    set_reg_sz(
        hkey,
        "QuietUninstallString",
        &format!("\"{}\" /uninstall", setup_copy_path.display()),
    );
    set_reg_dword(hkey, "EstimatedSize", 12_500);
    set_reg_dword(hkey, "NoModify", 1);
    set_reg_dword(hkey, "NoRepair", 1);
    unsafe {
        let _ = RegCloseKey(hkey);
    }
}

fn unregister_arp_uninstall() {
    let subkey = to_wide_null(ARP_SUBKEY);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(subkey.as_ptr()));
    }
}

/// Ensure Windows native language toggle hotkey is configured to `1` (Left Alt + Shift)
/// under `HKCU\Keyboard Layout\Toggle` (preserving an existing `"1"` or `"2"` preference)
/// so the taskbar tray icon can switch languages silently without `Win+Space`.
fn ensure_silent_language_hotkey() {
    use windows::Win32::System::Registry::{RRF_RT_REG_SZ, RegGetValueW};
    use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW};

    let subkey = to_wide_null(r"Keyboard Layout\Toggle");
    let val_name = to_wide_null("Language Hotkey");
    let mut buf = [0u16; 16];
    let mut cb = (buf.len() * 2) as u32;
    if unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(val_name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut cb),
        )
    }
    .is_ok()
        && cb >= 2
    {
        let len = ((cb as usize) / 2).saturating_sub(1).min(buf.len());
        let cur = String::from_utf16_lossy(&buf[..len]);
        if matches!(cur.trim(), "1" | "2") {
            return;
        }
    }

    let mut hkey = HKEY::default();
    if unsafe { RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), &mut hkey) }.is_ok() {
        set_reg_sz(hkey, "Language Hotkey", "1");
        set_reg_sz(hkey, "Hotkey", "1");
        unsafe {
            let _ = RegCloseKey(hkey);
            // Reload win32k's cached language-toggle hotkey immediately without requiring logoff.
            let _ = SystemParametersInfoW(SPI_SETLANGTOGGLE, 0, None, SPIF_SENDCHANGE);
            let _ = SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(subkey.as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                500,
                None,
            );
        }
    }
}

fn set_autostart_registry(exe_path: Option<&Path>) {
    let subkey = to_wide_null(RUN_SUBKEY);
    let val_name = to_wide_null("UltiKey");
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_WRITE,
            &mut hkey,
        )
        .is_err()
        {
            return;
        }
        if let Some(exe) = exe_path {
            let cmd = format!("\"{}\" --minimized", exe.display());
            let cmd_w = to_wide_null(&cmd);
            let bytes = std::slice::from_raw_parts(cmd_w.as_ptr() as *const u8, cmd_w.len() * 2);
            let _ = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), Some(0), REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
        }
        let _ = RegCloseKey(hkey);
    }

    // Clear any stale Task Manager `StartupApproved\Run\UltiKey` disabled override
    // so enabling autostart during install/upgrade actually runs on reboot.
    let approved_sub = to_wide_null(STARTUP_APPROVED_RUN_SUBKEY);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(approved_sub.as_ptr()),
            Some(0),
            KEY_WRITE,
            &mut hkey,
        )
        .is_ok()
        {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, description: &str) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let need_uninit = hr.is_ok();

    let res = (|| -> Result<(), String> {
        let link: IShellLinkW = unsafe {
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("IShellLinkW error: {e}"))?
        };
        let target_w = to_wide_null(&target_exe.to_string_lossy());
        let work_dir = target_exe
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let work_w = to_wide_null(&work_dir);
        let desc_w = to_wide_null(description);
        let lnk_w = to_wide_null(&lnk_path.to_string_lossy());

        unsafe {
            link.SetPath(PCWSTR(target_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetWorkingDirectory(PCWSTR(work_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetDescription(PCWSTR(desc_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetIconLocation(PCWSTR(target_w.as_ptr()), 0)
                .map_err(|e| e.to_string())?;

            let persist: IPersistFile = link.cast().map_err(|e| e.to_string())?;
            persist
                .Save(PCWSTR(lnk_w.as_ptr()), true)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    })();

    if need_uninit {
        unsafe { CoUninitialize() };
    }
    res
}

fn shortcut_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(pub_dir) = std::env::var("PUBLIC") {
        paths.push(PathBuf::from(pub_dir).join("Desktop").join("UltiKey.lnk"));
    }
    if let Ok(prog_data) = std::env::var("ProgramData") {
        paths.push(
            PathBuf::from(prog_data)
                .join(r"Microsoft\Windows\Start Menu\Programs\UltiKey.lnk"),
        );
    }
    paths
}

/// Duplicate the logged-in desktop user's unelevated primary token from `explorer.exe`.
/// Caller owns the returned `HANDLE` and must release it with `CloseHandle`.
fn duplicate_shell_primary_token() -> Option<HANDLE> {
    unsafe {
        let shell_hwnd = GetShellWindow();
        if shell_hwnd.0.is_null() {
            return None;
        }
        let mut shell_pid = 0u32;
        GetWindowThreadProcessId(shell_hwnd, Some(&mut shell_pid));
        if shell_pid == 0 {
            return None;
        }
        let shell_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, shell_pid).ok()?;
        let mut shell_tok = HANDLE::default();
        let mut primary_tok = HANDLE::default();
        let dup_ok = OpenProcessToken(shell_proc, TOKEN_DUPLICATE | TOKEN_QUERY, &mut shell_tok)
            .is_ok()
            && {
                let ok = DuplicateTokenEx(
                    shell_tok,
                    TOKEN_QUERY
                        | TOKEN_DUPLICATE
                        | TOKEN_ASSIGN_PRIMARY
                        | TOKEN_ADJUST_DEFAULT
                        | TOKEN_ADJUST_SESSIONID,
                    None,
                    SecurityImpersonation,
                    TokenPrimary,
                    &mut primary_tok,
                )
                .is_ok();
                let _ = CloseHandle(shell_tok);
                ok
            };
        let _ = CloseHandle(shell_proc);
        if dup_ok { Some(primary_tok) } else { None }
    }
}

fn spawn_with_primary_token(primary_tok: HANDLE, exe_path: &Path) -> bool {
    unsafe {
        let app_w = to_wide_null(&exe_path.to_string_lossy());
        let work_dir_w = exe_path
            .parent()
            .map(|p| to_wide_null(&p.to_string_lossy()));
        let mut desktop_w = to_wide_null(r"winsta0\default");
        let si = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop_w.as_mut_ptr()),
            ..Default::default()
        };
        let mut pi = PROCESS_INFORMATION::default();
        let try_spawn = |flags: CREATE_PROCESS_LOGON_FLAGS, pi: &mut PROCESS_INFORMATION| {
            let mut cmd_w = to_wide_null(&format!("\"{}\"", exe_path.display()));
            CreateProcessWithTokenW(
                primary_tok,
                flags,
                PCWSTR(app_w.as_ptr()),
                Some(PWSTR(cmd_w.as_mut_ptr())),
                CREATE_NEW_PROCESS_GROUP,
                None,
                work_dir_w
                    .as_ref()
                    .map(|w| PCWSTR(w.as_ptr()))
                    .unwrap_or(PCWSTR::null()),
                &si,
                pi,
            )
        };
        let res = try_spawn(CREATE_PROCESS_LOGON_FLAGS(0), &mut pi)
            .or_else(|_| try_spawn(LOGON_WITH_PROFILE, &mut pi));
        if res.is_ok() {
            if !pi.hThread.is_invalid() {
                let _ = CloseHandle(pi.hThread);
            }
            if !pi.hProcess.is_invalid() {
                let _ = CloseHandle(pi.hProcess);
            }
            true
        } else {
            false
        }
    }
}

/// Launch `UltiKey.exe` under the logged-in desktop user's standard (unelevated) token obtained
/// from `explorer.exe` (`GetShellWindow`), preventing High-Integrity UIPI isolation and keeping
/// the launched app completely detached from the elevated installer process.
fn launch_unelevated(exe_path: &Path) {
    let launched = if let Some(primary_tok) = duplicate_shell_primary_token() {
        let ok = spawn_with_primary_token(primary_tok, exe_path);
        unsafe {
            let _ = CloseHandle(primary_tok);
        }
        ok
    } else {
        false
    };

    if !launched {
        if current_shell_pid() != 0 {
            // Fallback through running unelevated Windows Explorer shell
            let _ = Command::new(EXPLORER_EXE).arg(exe_path).spawn();
        } else {
            let _ = Command::new(exe_path).spawn();
        }
    }
}

fn current_shell_pid() -> u32 {
    unsafe {
        let shell_hwnd = GetShellWindow();
        if shell_hwnd.0.is_null() {
            return 0;
        }
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(shell_hwnd, Some(&mut pid));
        pid
    }
}

fn is_fresh_explorer_pid(old_shell_pid: u32, shell_pid: u32, tray_pid: u32) -> bool {
    shell_pid != 0
        && tray_pid != 0
        && (old_shell_pid == 0 || (shell_pid != old_shell_pid && tray_pid != old_shell_pid))
}

fn is_fresh_explorer_ready(old_shell_pid: u32) -> bool {
    let shell_pid = current_shell_pid();
    if shell_pid == 0 {
        return false;
    }
    let tray_cls = to_wide_null("Shell_TrayWnd");
    let tray_pid = unsafe {
        let Ok(tray_hwnd) = FindWindowW(PCWSTR(tray_cls.as_ptr()), PCWSTR::null()) else {
            return false;
        };
        if tray_hwnd.0.is_null() {
            return false;
        }
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(tray_hwnd, Some(&mut pid));
        pid
    };
    is_fresh_explorer_pid(old_shell_pid, shell_pid, tray_pid)
}

fn wait_for_fresh_explorer(old_shell_pid: u32, max_ticks_100ms: usize) -> bool {
    for _ in 0..max_ticks_100ms {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if is_fresh_explorer_ready(old_shell_pid) {
            return true;
        }
    }
    false
}

/// Restart Windows Explorer cleanly under the standard unelevated desktop user token so
/// `explorer.exe` immediately loads the upgraded `ultikey_tsf.dll` instead of keeping the old
/// hot-swapped `.old.*.dll` mapped in RAM. Always falls back to direct `explorer.exe` spawn if
/// `CreateProcessWithTokenW` fails so the user's desktop/taskbar can never stay missing.
fn current_session_id() -> Option<u32> {
    let mut tok = HANDLE::default();
    let mut sid = 0u32;
    let mut ret_len = 0u32;
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).is_err() {
            return None;
        }
        let ok = GetTokenInformation(
            tok,
            TokenSessionId,
            Some((&mut sid as *mut u32).cast()),
            std::mem::size_of::<u32>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(tok);
        ok.then_some(sid)
    }
}

fn restart_windows_explorer() {
    let old_shell_pid = current_shell_pid();
    let saved_tok = duplicate_shell_primary_token();
    if let Some(session_id) = current_session_id() {
        let filter = format!("SESSION eq {session_id}");
        let _ = Command::new(TASKKILL_EXE)
            .args(["/F", "/FI", &filter, "/IM", "explorer.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    } else {
        let _ = Command::new(TASKKILL_EXE)
            .args(["/F", "/IM", "explorer.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    // Give Winlogon's AutoRestartShell a brief window to bring a new Explorer PID back.
    let mut shell_ready = wait_for_fresh_explorer(old_shell_pid, 15);

    let explorer_path = Path::new(EXPLORER_EXE);
    // Tier 1: Relaunch Explorer explicitly with the saved unelevated user token.
    if !shell_ready
        && let Some(tok) = saved_tok
        && spawn_with_primary_token(tok, explorer_path)
    {
        shell_ready = wait_for_fresh_explorer(old_shell_pid, 25);
    }

    // Tier 2 (absolute safety net): Direct spawn if seclogon/CreateProcessWithTokenW failed.
    if !shell_ready {
        let _ = Command::new(explorer_path).spawn();
        let _ = wait_for_fresh_explorer(old_shell_pid, 35);
    }

    if let Some(tok) = saved_tok {
        unsafe {
            let _ = CloseHandle(tok);
        }
    }
    // Brief settle so the fresh taskbar is ready for Shell_NotifyIconW(NIM_ADD).
    std::thread::sleep(std::time::Duration::from_millis(400));
}

pub fn perform_install(
    opts: &InstallOptions,
    mut on_progress: impl FnMut(u32, &str),
) -> Result<String, String> {
    on_progress(10, "Đang dừng tiến trình UltiKey cũ...");
    stop_running_gui();

    on_progress(25, "Đang giải nén file vào C:\\Program Files\\UltiKey...");
    let install_dir = PathBuf::from(INSTALL_DIR);
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Không tạo được {}: {e}", install_dir.display()))?;
    sweep_old_dlls(&install_dir);

    let dll_x64_path = install_dir.join("ultikey_tsf.dll");
    let dll_x86_path = install_dir.join("ultikey_tsf_x86.dll");
    let gui_path = install_dir.join("UltiKey.exe");
    let ctl_path = install_dir.join("ultikey-ctl.exe");

    let mut dll_hotswapped = false;
    dll_hotswapped |= write_file_with_hotswap(&dll_x64_path, PAYLOAD_TSF_DLL_X64)?;
    dll_hotswapped |= write_file_with_hotswap(&dll_x86_path, PAYLOAD_TSF_DLL_X86)?;
    let _ = write_file_with_hotswap(&gui_path, PAYLOAD_GUI_EXE)?;
    let _ = write_file_with_hotswap(&ctl_path, PAYLOAD_CTL_EXE)?;

    on_progress(50, "Đang cấu hình thư mục dữ liệu & phân quyền AppContainer...");
    let data_dir = PathBuf::from(DATA_DIR);
    let log_dir = data_dir.join("logs");
    fs::create_dir_all(&log_dir)
        .map_err(|e| format!("Không tạo được {}: {e}", log_dir.display()))?;

    let _ = run_hidden(
        ICACLS_EXE,
        &[
            DATA_DIR,
            "/grant",
            "*S-1-15-2-1:(OI)(CI)(RX)",
            "/grant",
            "*S-1-15-2-2:(OI)(CI)(RX)",
            "/grant",
            "*S-1-5-32-545:(OI)(CI)(M)",
            "/Q",
        ],
    );
    let log_dir_s = log_dir.to_string_lossy().to_string();
    let _ = run_hidden(
        ICACLS_EXE,
        &[
            &log_dir_s,
            "/grant",
            "*S-1-15-2-1:(OI)(CI)(M)",
            "/grant",
            "*S-1-15-2-2:(OI)(CI)(M)",
            "/grant",
            "*S-1-5-32-545:(OI)(CI)(M)",
            "/Q",
        ],
    );
    // Allow Low-IL & LPAC sandboxed hosts (Edge/Chrome/WebView2) to write logs and per-app states.
    let _ = run_hidden(
        ICACLS_EXE,
        &[&log_dir_s, "/setintegritylevel", "(OI)(CI)L", "/Q"],
    );

    if !data_dir.join("config.json").exists() {
        let _ = run_hidden(&ctl_path.to_string_lossy(), &["method", "telex"]);
    }

    on_progress(75, "Đang đăng ký bộ gõ Windows TSF (64-bit & 32-bit WoW64)...");
    run_hidden(
        r"C:\Windows\System32\regsvr32.exe",
        &["/s", &dll_x64_path.to_string_lossy()],
    )?;
    let regsvr32_x86 = Path::new(r"C:\Windows\SysWOW64\regsvr32.exe");
    if regsvr32_x86.is_file() {
        run_hidden(
            &regsvr32_x86.to_string_lossy(),
            &["/s", &dll_x86_path.to_string_lossy()],
        )?;
    }
    sync_windows_input_profiles(true);
    ensure_silent_language_hotkey();

    on_progress(90, "Đang tạo lối tắt, đăng ký Installed Apps & khởi động...");
    // Copy running UltiKeySetup.exe into Program Files so Windows Settings -> Installed Apps can uninstall natively
    let setup_copy_path = install_dir.join("UltiKeySetup.exe");
    if let Ok(cur_exe) = std::env::current_exe()
        && !cur_exe
            .to_string_lossy()
            .eq_ignore_ascii_case(&setup_copy_path.to_string_lossy())
        && let Ok(bytes) = fs::read(&cur_exe)
    {
        let _ = write_file_with_hotswap(&setup_copy_path, &bytes);
    }
    register_arp_uninstall(&install_dir, &gui_path, &setup_copy_path);

    if opts.create_shortcuts {
        for lnk in shortcut_paths() {
            let _ = create_shortcut(&lnk, &gui_path, "UltiKey — Bộ gõ tiếng Việt (Windows TSF)");
        }
    }
    // Flush Windows Shell & Taskbar icon cache so updated icons take effect immediately
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    if opts.autostart {
        set_autostart_registry(Some(&gui_path));
    } else {
        set_autostart_registry(None);
    }

    if opts.restart_explorer_on_upgrade && dll_hotswapped {
        on_progress(95, "Đang khởi động lại Windows Explorer để nạp ngay DLL mới...");
        restart_windows_explorer();
        sweep_old_dlls(&install_dir);
    }

    if opts.launch_after {
        launch_unelevated(&gui_path);
    }

    on_progress(100, "Cài đặt UltiKey thành công!");
    Ok(format!(
        "Đã cài đặt UltiKey v0.2 tại {}\nBấm Win + Space để chọn 'UltiKey (Telex/VNI)'.",
        install_dir.display()
    ))
}

pub fn perform_uninstall(mut on_progress: impl FnMut(u32, &str)) -> Result<String, String> {
    on_progress(20, "Đang đóng UltiKey...");
    stop_running_gui();

    let install_dir = PathBuf::from(INSTALL_DIR);
    let dll_x64_path = install_dir.join("ultikey_tsf.dll");
    let dll_x86_path = install_dir.join("ultikey_tsf_x86.dll");

    on_progress(50, "Đang gỡ đăng ký bộ gõ Windows TSF (x64 & x86)...");
    sync_windows_input_profiles(false);
    if dll_x64_path.exists() {
        let _ = run_hidden(
            r"C:\Windows\System32\regsvr32.exe",
            &["/u", "/s", &dll_x64_path.to_string_lossy()],
        );
    }
    let regsvr32_x86 = Path::new(r"C:\Windows\SysWOW64\regsvr32.exe");
    if dll_x86_path.exists() && regsvr32_x86.is_file() {
        let _ = run_hidden(
            &regsvr32_x86.to_string_lossy(),
            &["/u", "/s", &dll_x86_path.to_string_lossy()],
        );
    }
    // Direct registry cleanup fallback in case a DLL was already deleted/corrupted or regsvr32 failed.
    cleanup_tsf_registry_fallback();

    on_progress(75, "Đang xóa lối tắt, mục Installed Apps & khởi động...");
    set_autostart_registry(None);
    unregister_arp_uninstall();
    for lnk in shortcut_paths() {
        let _ = fs::remove_file(&lnk);
    }
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }

    on_progress(90, "Đang dọn thư mục cài đặt...");
    if install_dir.exists() {
        if let Ok(entries) = fs::read_dir(&install_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if fs::remove_file(&p).is_err() {
                    schedule_delete_locked_file(&p);
                }
            }
        }
        if fs::remove_dir(&install_dir).is_err() {
            // Schedule directory removal after all scheduled `.old.*` files inside it are removed on reboot.
            // Windows only removes an empty directory here, so reinstalling before reboot stays safe.
            let dir_w = to_wide_null(&install_dir.to_string_lossy());
            unsafe {
                let _ = MoveFileExW(
                    PCWSTR(dir_w.as_ptr()),
                    PCWSTR::null(),
                    MOVEFILE_DELAY_UNTIL_REBOOT,
                );
            }
        }
    }

    on_progress(100, "Đã gỡ cài đặt UltiKey.");
    Ok("Đã gỡ đăng ký UltiKey khỏi Windows. (File cấu hình giữ nguyên trong C:\\ProgramData\\UltiKey.)".to_string())
}

/// Remove residual COM CLSID and CTF TIP registry subtrees for both 64-bit and WoW64 32-bit views.
fn cleanup_tsf_registry_fallback() {
    let hklm_paths = [
        format!(r"SOFTWARE\Classes\CLSID\{CLSID_TEXT_SERVICE}"),
        format!(r"SOFTWARE\Classes\WOW6432Node\CLSID\{CLSID_TEXT_SERVICE}"),
        format!(r"SOFTWARE\Microsoft\CTF\TIP\{CLSID_TEXT_SERVICE}"),
        format!(r"SOFTWARE\WOW6432Node\Microsoft\CTF\TIP\{CLSID_TEXT_SERVICE}"),
    ];
    for sub in &hklm_paths {
        let w = to_wide_null(sub);
        unsafe {
            let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(w.as_ptr()));
        }
    }
    let hkcu_tip = to_wide_null(&format!(r"Software\Microsoft\CTF\TIP\{CLSID_TEXT_SERVICE}"));
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(hkcu_tip.as_ptr()));
    }
}

/// Rename a locked file to a unique `.old.*` name BEFORE scheduling `MOVEFILE_DELAY_UNTIL_REBOOT`.
/// Prevents `PendingFileRenameOperations` from deleting a freshly reinstalled live binary on next reboot.
fn schedule_delete_locked_file(path: &Path) {
    let target = if path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(is_hotswap_backup_name)
    {
        path.to_path_buf()
    } else {
        let renamed = unique_old_backup_path(path);
        if fs::rename(path, &renamed).is_ok() {
            renamed
        } else {
            path.to_path_buf()
        }
    };
    let w = to_wide_null(&target.to_string_lossy());
    unsafe {
        let _ = MoveFileExW(
            PCWSTR(w.as_ptr()),
            PCWSTR::null(),
            MOVEFILE_DELAY_UNTIL_REBOOT,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{is_fresh_explorer_pid, is_hotswap_backup_name, write_file_with_hotswap};
    use std::path::Path;

    #[test]
    fn explorer_restart_wait_rejects_dying_pid_and_missing_taskbar() {
        // Dying old Explorer still owns Progman or Shell_TrayWnd -> NOT ready
        assert!(!is_fresh_explorer_pid(4200, 4200, 4200));
        assert!(!is_fresh_explorer_pid(4200, 9100, 4200));
        assert!(!is_fresh_explorer_pid(4200, 4200, 9100));
        // New Progman exists, taskbar Shell_TrayWnd not created yet -> NOT ready
        assert!(!is_fresh_explorer_pid(4200, 9100, 0));
        assert!(!is_fresh_explorer_pid(4200, 0, 9100));
        // Both shell & taskbar belong to the new Explorer PID -> READY
        assert!(is_fresh_explorer_pid(4200, 9100, 9100));
        // When Explorer was already dead before restart (old_shell_pid == 0), any valid non-zero pair is ready
        assert!(is_fresh_explorer_pid(0, 9100, 9100));
        assert!(!is_fresh_explorer_pid(0, 9100, 0));
    }

    #[test]
    fn hotswap_backup_names_and_fresh_write_error_handling() {
        assert!(is_hotswap_backup_name("ultikey_tsf.old.123.45.dll"));
        assert!(is_hotswap_backup_name("ultikey_tsf_x86.old.123.45.dll"));
        assert!(is_hotswap_backup_name("UltiKey.old.123.45.exe"));
        assert!(is_hotswap_backup_name("ultikey-ctl.old.123.45.exe"));
        assert!(is_hotswap_backup_name("UltiKeySetup.old.123.45.exe"));
        assert!(!is_hotswap_backup_name("ultikey_tsf.dll"));
        assert!(!is_hotswap_backup_name("UltiKey.exe"));

        // Fresh write to a non-existent parent dir must return the real write error, not a rename error
        let missing = Path::new(r"Z:\__ultikey_nonexistent_dir_test__\file.dll");
        let err = write_file_with_hotswap(missing, b"test").unwrap_err();
        assert!(
            err.contains("Không ghi được"),
            "expected direct write error, got: {err}"
        );
    }
}
