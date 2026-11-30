// Rust | crates/ultikey-gui/src/tray.rs | Branded UltiKey Tray Launcher (left-click opens app, right-click quick settings)

use crate::clipboard;
use crate::icons::{load_embedded_tray_icon, render_ve_tray_icon};
use crate::tray_flyout::{self, FlyoutEvent, FlyoutNavTarget};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI8, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use ultikey_core::InputMethod;
use ultikey_core::config::AppConfig;
use ultikey_core::converter::{
    LegacyEncoding, auto_legacy_to_unicode, invert_case, strip_vietnamese_diacritics,
};
use ultikey_core::logger::{LogLevel, log_line};
use windows::Win32::Foundation::{GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, GetKeyboardLayoutList, HKL, HOT_KEY_MODIFIERS, INPUT,
    INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, SendInput,
    UnregisterHotKey, VK_CONTROL, VK_F6, VK_F7, VK_F8, VK_F9, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    VK_SPACE,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, GUID_TFCAT_TIP_KEYBOARD, ITfInputProcessorProfileMgr,
    ITfInputProcessorProfiles, TF_INPUTPROCESSORPROFILE, TF_IPPMF_ENABLEPROFILE,
    TF_IPPMF_FORSESSION, TF_PROFILETYPE_INPUTPROCESSOR, TF_PROFILETYPE_KEYBOARDLAYOUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyWindow, DispatchMessageW, FindWindowExW, FindWindowW, GUITHREADINFO, GetClassNameW,
    GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetMessageW, GetWindowThreadProcessId,
    HICON, IsIconic, IsWindow, KillTimer, MSG, MSGFLT_ALLOW, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SW_RESTORE, SW_SHOW, SetForegroundWindow, SetTimer,
    ShowWindow, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_HOTKEY,
    WM_INPUTLANGCHANGEREQUEST, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    WS_OVERLAPPED,
};
use windows_core::{GUID, PCWSTR};

pub const GUI_WINDOW_TITLE: &str = "UltiKey — Bộ gõ tiếng Việt";

pub const TRAY_WINDOW_CLASS: &str = "UltiKeyModernTrayHiddenClass";
const WM_TRAY_ICON: u32 = WM_APP + 50;
const WM_TRAY_SYNC: u32 = WM_APP + 51;
pub const WM_TRAY_SHOW_EXISTING: u32 = WM_APP + 52;
const WM_TRAY_SHUTDOWN: u32 = WM_APP + 53;
const WM_TRAY_VE_STATE: u32 = WM_APP + 54;

const TRAY_UID: u32 = 0x554B;
const TIMER_TRAY_RETRY: usize = 1;
const TIMER_CFG_POLL: usize = 2;
const TIMER_VE_POLL: usize = 3;
const TIMER_SINGLE_CLICK: usize = 4;
const TIMER_VERIFY_SWITCH: usize = 5;
const MAX_TRAY_RETRIES: u32 = 60;
const LANGID_VIETNAMESE: u16 = 0x042A;
const LANGID_ENGLISH_US: u16 = 0x0409;
const CLSID_ULTIKEY_TEXT_SERVICE: GUID = GUID::from_u128(0xB9E47A10_6C21_4F3A_9D82_1A4E55F80C01);
const GUID_ULTIKEY_PROFILE: GUID = GUID::from_u128(0xB9E47A10_6C21_4F3A_9D82_1A4E55F80C02);
const HK_CLIP_AUTO_UNICODE: i32 = 1;
const HK_CLIP_STRIP_ACCENTS: i32 = 2;
const HK_CLIP_INVERT_CASE: i32 = 3;
const HK_TOGGLE_METHOD: i32 = 4;

const GLOBAL_HOTKEY_SPECS: &[(i32, u32, &str)] = &[
    (HK_CLIP_AUTO_UNICODE, VK_F6.0 as u32, "Ctrl+Shift+F6"),
    (HK_CLIP_STRIP_ACCENTS, VK_F7.0 as u32, "Ctrl+Shift+F7"),
    (HK_CLIP_INVERT_CASE, VK_F8.0 as u32, "Ctrl+Shift+F8"),
    (HK_TOGGLE_METHOD, VK_F9.0 as u32, "Ctrl+Shift+F9"),
];

static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static TRAY_RETRY_COUNT: AtomicU32 = AtomicU32::new(0);
static HOTKEYS_REGISTERED_STATE: AtomicBool = AtomicBool::new(false);
static ACTIVE_VE_IS_VI: AtomicBool = AtomicBool::new(true);
static ACTIVE_HKL_IS_VI: AtomicBool = AtomicBool::new(true);
static LAST_SHOWN_IS_VI: AtomicBool = AtomicBool::new(true);
static IGNORE_NEXT_LBUTTONUP: AtomicBool = AtomicBool::new(false);
static LAST_DESKTOP_HWND: AtomicIsize = AtomicIsize::new(0);
/// Pending Windows language switch target: -1 = none, 0 = ENG, 1 = VIE
static PENDING_SWITCH_TARGET: AtomicI8 = AtomicI8::new(-1);
static PENDING_SWITCH_ATTEMPTS: AtomicU32 = AtomicU32::new(0);
static PENDING_SWITCH_MAX: AtomicU32 = AtomicU32::new(1);
static TRAY_CFG_MTIME: Mutex<Option<std::time::SystemTime>> = Mutex::new(None);

#[derive(Debug, Clone)]
pub enum TrayUiCommand {
    ShowWindow,
    OpenTab(FlyoutNavTarget),
    StatusNote(String),
    ExitApp,
}

#[derive(Clone)]
pub struct TrayController {
    hwnd_raw: Arc<Mutex<isize>>,
}

impl TrayController {
    pub fn notify_config_changed(&self) {
        if let Ok(raw) = self.hwnd_raw.lock()
            && *raw != 0
        {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(*raw as *mut _)),
                    WM_TRAY_SYNC,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn shutdown(&self) {
        if let Ok(raw) = self.hwnd_raw.lock()
            && *raw != 0
        {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(*raw as *mut _)),
                    WM_TRAY_SHUTDOWN,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
}

#[derive(Clone)]
struct ThreadLocalTray {
    hwnd: HWND,
    app_icon: Option<HICON>,
    vi_icon: Option<HICON>,
    en_icon: Option<HICON>,
    shared_cfg: Arc<Mutex<AppConfig>>,
    cfg_dirty: Arc<AtomicBool>,
    force_quit: Arc<AtomicBool>,
    cfg_path: PathBuf,
    tx: mpsc::Sender<TrayUiCommand>,
    egui_ctx: eframe::egui::Context,
}

static TRAY_CTX: Mutex<Option<ThreadLocalTray>> = Mutex::new(None);
unsafe impl Send for ThreadLocalTray {}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn spawn_tray(
    shared_cfg: Arc<Mutex<AppConfig>>,
    cfg_dirty: Arc<AtomicBool>,
    force_quit: Arc<AtomicBool>,
    cfg_path: PathBuf,
    egui_ctx: eframe::egui::Context,
) -> (TrayController, mpsc::Receiver<TrayUiCommand>) {
    let (tx, rx) = mpsc::channel();
    let (ready_tx, ready_rx) = mpsc::sync_channel::<()>(1);
    let hwnd_raw = Arc::new(Mutex::new(0isize));
    let hwnd_slot = hwnd_raw.clone();

    thread::spawn(move || {
        let cls_w = to_wide_null(TRAY_WINDOW_CLASS);
        let Ok(hmod) = (unsafe { GetModuleHandleW(None) }) else {
            let err = unsafe { GetLastError().0 };
            log_line(
                LogLevel::Error,
                "ultikey-gui",
                None,
                &format!("Tray thread GetModuleHandleW failed (err={err})"),
            );
            let _ = ready_tx.try_send(());
            return;
        };
        let hinstance: HINSTANCE = hmod.into();

        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wndproc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(cls_w.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }

        let Ok(hwnd) = (unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(cls_w.as_ptr()),
                PCWSTR::null(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinstance),
                None,
            )
        }) else {
            let err = unsafe { GetLastError().0 };
            log_line(
                LogLevel::Error,
                "ultikey-gui",
                None,
                &format!("Tray thread CreateWindowExW failed (err={err})"),
            );
            let _ = ready_tx.try_send(());
            return;
        };

        unsafe {
            let tb_w = to_wide_null("TaskbarCreated");
            let tb_msg = RegisterWindowMessageW(PCWSTR(tb_w.as_ptr()));
            WM_TASKBAR_CREATED.store(tb_msg, Ordering::SeqCst);
            let _ = ChangeWindowMessageFilterEx(hwnd, WM_TRAY_ICON, MSGFLT_ALLOW, None);
            let _ = ChangeWindowMessageFilterEx(hwnd, WM_TRAY_SHOW_EXISTING, MSGFLT_ALLOW, None);
            let _ = ChangeWindowMessageFilterEx(hwnd, WM_TRAY_VE_STATE, MSGFLT_ALLOW, None);
            if tb_msg != 0 {
                let _ = ChangeWindowMessageFilterEx(hwnd, tb_msg, MSGFLT_ALLOW, None);
            }
        }

        if let Ok(mut slot) = hwnd_slot.lock() {
            *slot = hwnd.0 as isize;
        }
        let _ = ready_tx.try_send(());

        let app_icon = load_embedded_tray_icon();
        let vi_icon = render_ve_tray_icon(true);
        let en_icon = render_ve_tray_icon(false);
        if app_icon.is_none() {
            log_line(
                LogLevel::Error,
                "ultikey-gui",
                None,
                "Tray icon handle is null (both embedded resource #1 and fallback failed)",
            );
        }

        let state = ThreadLocalTray {
            hwnd,
            app_icon,
            vi_icon,
            en_icon,
            shared_cfg,
            cfg_dirty,
            force_quit,
            cfg_path,
            tx,
            egui_ctx,
        };
        if let Ok(mut guard) = TRAY_CTX.lock() {
            *guard = Some(state.clone());
        }
        if let Ok(mut mt) = TRAY_CFG_MTIME.lock() {
            *mt = std::fs::metadata(&state.cfg_path)
                .and_then(|m| m.modified())
                .ok();
        }
        sync_global_hotkeys(&state);
        poll_foreground_hkl(&state, false);
        unsafe {
            let _ = SetTimer(Some(hwnd), TIMER_CFG_POLL, 2000, None);
            let _ = SetTimer(Some(hwnd), TIMER_VE_POLL, 150, None);
        }
        if apply_tray_icon(&state, true) {
            log_line(
                LogLevel::Info,
                "ultikey-gui",
                None,
                "System tray icon registered",
            );
        } else {
            let err = unsafe { GetLastError().0 };
            TRAY_RETRY_COUNT.store(0, Ordering::SeqCst);
            log_line(
                LogLevel::Warn,
                "ultikey-gui",
                None,
                &format!(
                    "Shell_NotifyIconW(NIM_ADD) failed at startup (err={err}); scheduling retry timer"
                ),
            );
            unsafe {
                let _ = SetTimer(Some(hwnd), TIMER_TRAY_RETRY, 1500, None);
            }
        }

        unsafe {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                DispatchMessageW(&msg);
            }
        }
    });

    let _ = ready_rx.recv_timeout(std::time::Duration::from_millis(500));
    (TrayController { hwnd_raw }, rx)
}

fn copy_wide_trunc(dst: &mut [u16], text: &str) {
    dst.fill(0);
    let w: Vec<u16> = text.encode_utf16().collect();
    let len = w.len().min(dst.len().saturating_sub(1));
    dst[..len].copy_from_slice(&w[..len]);
}

fn show_tray_toast(st: &ThreadLocalTray, title: &str, body: &str, is_warn: bool) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: st.hwnd,
        uID: TRAY_UID,
        uFlags: NIF_INFO,
        dwInfoFlags: (if is_warn { NIIF_WARNING } else { NIIF_INFO }) | NIIF_NOSOUND,
        ..Default::default()
    };
    copy_wide_trunc(&mut nid.szInfoTitle, title);
    copy_wide_trunc(&mut nid.szInfo, body);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
    let _ = st.tx.send(TrayUiCommand::StatusNote(body.to_string()));
    st.egui_ctx.request_repaint();
}

fn unregister_global_hotkeys(hwnd: HWND) {
    for &(id, _, _) in GLOBAL_HOTKEY_SPECS {
        unsafe {
            let _ = UnregisterHotKey(Some(hwnd), id);
        }
    }
    HOTKEYS_REGISTERED_STATE.store(false, Ordering::SeqCst);
}

fn sync_global_hotkeys(st: &ThreadLocalTray) {
    let want = st
        .shared_cfg
        .lock()
        .map(|g| g.global_hotkeys)
        .unwrap_or(true);
    let currently = HOTKEYS_REGISTERED_STATE.load(Ordering::SeqCst);
    if want == currently {
        return;
    }
    unregister_global_hotkeys(st.hwnd);
    if !want {
        return;
    }
    let mods: HOT_KEY_MODIFIERS = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
    let mut registered = 0usize;
    for &(id, vk, label) in GLOBAL_HOTKEY_SPECS {
        if unsafe { RegisterHotKey(Some(st.hwnd), id, mods, vk) }.is_ok() {
            registered += 1;
        } else {
            let err = unsafe { GetLastError().0 };
            log_line(
                LogLevel::Warn,
                "ultikey-gui",
                None,
                &format!("RegisterHotKey({label}) failed (err={err}); another app may own it"),
            );
        }
    }
    if registered > 0 {
        log_line(
            LogLevel::Info,
            "ultikey-gui",
            None,
            &format!(
                "Global hotkeys registered ({registered}/{})",
                GLOBAL_HOTKEY_SPECS.len()
            ),
        );
    }
    HOTKEYS_REGISTERED_STATE.store(true, Ordering::SeqCst);
}

fn poll_external_config_in_tray(st: &ThreadLocalTray) {
    let disk_mtime = std::fs::metadata(&st.cfg_path)
        .and_then(|m| m.modified())
        .ok();
    let changed = TRAY_CFG_MTIME
        .lock()
        .map(|g| *g != disk_mtime)
        .unwrap_or(false);
    if !changed {
        return;
    }
    if let Ok(loaded) = AppConfig::load_strict(&st.cfg_path) {
        if let Ok(mut mt) = TRAY_CFG_MTIME.lock() {
            *mt = disk_mtime;
        }
        if let Ok(mut cfg) = st.shared_cfg.lock() {
            *cfg = loaded;
        }
        st.cfg_dirty.store(true, Ordering::SeqCst);
        sync_global_hotkeys(st);
        apply_tray_icon(st, false);
        st.egui_ctx.request_repaint();
    }
}

fn transform_hotkey_clipboard(id: i32, src: &str) -> Option<(String, String, bool)> {
    match id {
        HK_CLIP_AUTO_UNICODE => {
            let (enc, converted) = auto_legacy_to_unicode(src);
            match enc {
                LegacyEncoding::UnicodeNfd => Some((
                    converted,
                    "Đã chuẩn hóa Unicode tổ hợp (NFD) -> dựng sẵn (NFC) vào Clipboard — bấm Ctrl+V để dán"
                        .to_string(),
                    false,
                )),
                LegacyEncoding::Tcvn3 => Some((
                    converted,
                    "Đã chuyển TCVN3 -> Unicode vào Clipboard — bấm Ctrl+V để dán".to_string(),
                    false,
                )),
                LegacyEncoding::VniWindows => Some((
                    converted,
                    "Đã chuyển VNI-Windows -> Unicode vào Clipboard — bấm Ctrl+V để dán"
                        .to_string(),
                    false,
                )),
                LegacyEncoding::AlreadyUnicode => Some((
                    converted,
                    "Văn bản trong Clipboard đã là Unicode chuẩn (không cần chuyển)".to_string(),
                    false,
                )),
            }
        }
        HK_CLIP_STRIP_ACCENTS => {
            let stripped = strip_vietnamese_diacritics(src);
            if stripped == src {
                Some((
                    stripped,
                    "Văn bản trong Clipboard không có dấu tiếng Việt cần bỏ".to_string(),
                    false,
                ))
            } else {
                Some((
                    stripped,
                    "Đã bỏ dấu tiếng Việt trong Clipboard — bấm Ctrl+V để dán".to_string(),
                    false,
                ))
            }
        }
        HK_CLIP_INVERT_CASE => {
            let inverted = invert_case(src);
            if inverted == src {
                Some((
                    inverted,
                    "Văn bản trong Clipboard không có chữ cái để đảo HOA/thường".to_string(),
                    false,
                ))
            } else {
                Some((
                    inverted,
                    "Đã đảo chữ HOA/thường trong Clipboard — bấm Ctrl+V để dán".to_string(),
                    false,
                ))
            }
        }
        _ => None,
    }
}

fn handle_global_hotkey(st: &ThreadLocalTray, id: i32) {
    if id == HK_TOGGLE_METHOD {
        let next_method = {
            let Ok(mut guard) = st.shared_cfg.lock() else {
                return;
            };
            // Always pull latest config.json from disk first so hotkey toggles while minimized
            // never overwrite macros/settings edited via CLI or Notepad.
            if let Ok(disk) = AppConfig::load_strict(&st.cfg_path) {
                *guard = disk;
            }
            guard.method = match guard.method {
                InputMethod::Telex => InputMethod::SimpleTelex,
                InputMethod::SimpleTelex => InputMethod::Vni,
                InputMethod::Vni => InputMethod::Telex,
            };
            let m = guard.method;
            if let Err(e) = guard.save(&st.cfg_path) {
                log_line(
                    LogLevel::Error,
                    "ultikey-gui",
                    None,
                    &format!("Failed to save config on HK_TOGGLE_METHOD: {e}"),
                );
                show_tray_toast(st, "UltiKey", "Không lưu được config.json", true);
                return;
            }
            if let Ok(mut mt) = TRAY_CFG_MTIME.lock() {
                *mt = std::fs::metadata(&st.cfg_path)
                    .and_then(|md| md.modified())
                    .ok();
            }
            st.cfg_dirty.store(true, Ordering::SeqCst);
            m
        };
        apply_tray_icon(st, false);
        let name = match next_method {
            InputMethod::Telex => "Telex",
            InputMethod::SimpleTelex => "Simple Telex",
            InputMethod::Vni => "VNI",
        };
        show_tray_toast(st, "UltiKey", &format!("Đã chuyển kiểu gõ: {name}"), false);
        return;
    }

    let Some(src) = clipboard::get_clipboard_text().filter(|s| !s.is_empty()) else {
        show_tray_toast(
            st,
            "UltiKey",
            "Clipboard đang trống hoặc không chứa văn bản",
            true,
        );
        return;
    };

    if let Some((converted, note, is_warn)) = transform_hotkey_clipboard(id, &src) {
        if converted == src {
            show_tray_toast(st, "UltiKey", &note, false);
        } else if clipboard::set_clipboard_text(&converted) {
            show_tray_toast(st, "UltiKey", &note, is_warn);
        } else {
            show_tray_toast(st, "UltiKey", "Không ghi được kết quả vào Clipboard", true);
        }
    }
}

fn get_window_class_name(hwnd: HWND) -> String {
    let mut cls_buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut cls_buf) } as usize;
    if len > 0 {
        String::from_utf16_lossy(&cls_buf[..len])
    } else {
        String::new()
    }
}

fn is_tray_or_switcher_class(cls: &str) -> bool {
    matches!(
        cls,
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "Shell_InputSwitchTopLevelWindow"
            | "Shell_InputSwitchDismissOverlay"
            | "Windows.UI.Core.CoreWindow"
            | "UltiKeyModernTrayFlyoutClass"
    )
}

fn is_shell_desktop_or_terminal_class(cls: &str) -> bool {
    matches!(
        cls,
        "Progman" | "WorkerW" | "ApplicationFrameWindow" | "CASCADIA_HOSTING_WINDOW_CLASS"
    )
}

fn hkl_langid(hkl: HKL) -> u16 {
    ((hkl.0 as usize) & 0xFFFF) as u16
}

fn list_installed_hkls() -> Vec<HKL> {
    unsafe {
        let count = GetKeyboardLayoutList(None);
        if count <= 0 {
            return Vec::new();
        }
        let mut hkls = vec![HKL::default(); count as usize];
        let got = GetKeyboardLayoutList(Some(&mut hkls));
        if got <= 0 {
            return Vec::new();
        }
        hkls.truncate(got as usize);
        hkls
    }
}

/// Select the installed HKL for Vietnamese (`0x042A`) or non-Vietnamese (`0x0409` preferred,
/// falling back to any installed non-Vietnamese layout such as `en-GB` / `en-AU`).
fn pick_target_hkl(hkls: &[HKL], to_vietnamese: bool) -> Option<HKL> {
    if to_vietnamese {
        hkls.iter()
            .copied()
            .find(|&h| hkl_langid(h) == LANGID_VIETNAMESE)
    } else {
        hkls.iter()
            .copied()
            .find(|&h| hkl_langid(h) == LANGID_ENGLISH_US)
            .or_else(|| {
                hkls.iter()
                    .copied()
                    .find(|&h| hkl_langid(h) != LANGID_VIETNAMESE)
            })
    }
}

/// For UWP `ApplicationFrameWindow` containers, unwrap the inner `Windows.UI.Core.CoreWindow`
/// child whose UI thread owns the real active keyboard layout.
fn resolve_effective_input_hwnd(hwnd: HWND, cls: &str) -> HWND {
    if cls == "ApplicationFrameWindow" {
        let core_cls = to_wide_null("Windows.UI.Core.CoreWindow");
        if let Ok(core) = unsafe { FindWindowExW(Some(hwnd), None, PCWSTR(core_cls.as_ptr()), None) }
            && !core.0.is_null()
        {
            return core;
        }
    }
    hwnd
}

/// Read whether a specific non-tray window's UI thread currently uses Vietnamese (`0x042A`).
fn read_window_layout_is_vi(hwnd: HWND) -> Option<bool> {
    if hwnd.0.is_null() || unsafe { !IsWindow(Some(hwnd)).as_bool() } {
        return None;
    }
    let cls = get_window_class_name(hwnd);
    let target = resolve_effective_input_hwnd(hwnd, &cls);
    let target_cls = if target == hwnd {
        cls
    } else {
        get_window_class_name(target)
    };
    if is_shell_desktop_or_terminal_class(&target_cls) {
        return None;
    }
    let tid = unsafe { GetWindowThreadProcessId(target, None) };
    if tid == 0 || tid == unsafe { GetCurrentThreadId() } {
        return None;
    }
    let hkl = unsafe { GetKeyboardLayout(tid) };
    if hkl.0.is_null() {
        return None;
    }
    Some(hkl_langid(hkl) == LANGID_VIETNAMESE)
}

fn last_valid_desktop_hwnd() -> Option<HWND> {
    let raw = LAST_DESKTOP_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return None;
    }
    let hwnd = HWND(raw as *mut _);
    if unsafe { IsWindow(Some(hwnd)).as_bool() } {
        Some(hwnd)
    } else {
        LAST_DESKTOP_HWND.store(0, Ordering::SeqCst);
        None
    }
}

/// Post `WM_INPUTLANGCHANGEREQUEST` to a target top-level window AND its focused child window
/// (from `GetGUIThreadInfo`), which is the exact Win32 path used by Windows' own input switcher.
fn post_lang_change_request_to_window(hwnd: HWND, target_hkl: HKL) -> bool {
    if hwnd.0.is_null() || unsafe { !IsWindow(Some(hwnd)).as_bool() } {
        return false;
    }
    let cls = get_window_class_name(hwnd);
    let effective = resolve_effective_input_hwnd(hwnd, &cls);
    let mut posted = unsafe {
        PostMessageW(
            Some(effective),
            WM_INPUTLANGCHANGEREQUEST,
            WPARAM(0),
            LPARAM(target_hkl.0 as isize),
        )
        .is_ok()
    };
    let tid = unsafe { GetWindowThreadProcessId(effective, None) };
    if tid != 0 {
        let mut gti = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetGUIThreadInfo(tid, &mut gti) }.is_ok()
            && !gti.hwndFocus.0.is_null()
            && gti.hwndFocus != effective
        {
            let ok_focus = unsafe {
                PostMessageW(
                    Some(gti.hwndFocus),
                    WM_INPUTLANGCHANGEREQUEST,
                    WPARAM(0),
                    LPARAM(target_hkl.0 as isize),
                )
                .is_ok()
            };
            posted |= ok_focus;
        }
    }
    posted
}

/// Activate the target profile at the TSF session level (`TF_IPPMF_FORSESSION`, intentionally
/// WITHOUT `TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE`, which defers switching instead of switching now).
fn activate_tsf_profile_for_session(to_vietnamese: bool, target_hkl: Option<HKL>) -> bool {
    let target_langid = target_hkl.map(hkl_langid).unwrap_or(if to_vietnamese {
        LANGID_VIETNAMESE
    } else {
        LANGID_ENGLISH_US
    });
    unsafe {
        let hr_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr_init.is_ok();
        let ok = (|| -> bool {
            let Ok(mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            ) else {
                return false;
            };

            // 1. Prefer the exact registered TF_INPUTPROCESSORPROFILE from EnumProfiles(target_langid)
            if let Ok(enum_prof) = mgr.EnumProfiles(target_langid) {
                let mut best: Option<TF_INPUTPROCESSORPROFILE> = None;
                loop {
                    let mut arr = [TF_INPUTPROCESSORPROFILE::default(); 8];
                    let mut fetched = 0u32;
                    let hr = enum_prof.Next(&mut arr, &mut fetched);
                    if fetched == 0 {
                        break;
                    }
                    for p in &arr[..fetched as usize] {
                        if p.langid != target_langid {
                            continue;
                        }
                        if to_vietnamese {
                            if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR
                                && p.clsid == CLSID_ULTIKEY_TEXT_SERVICE
                                && p.guidProfile == GUID_ULTIKEY_PROFILE
                            {
                                best = Some(*p);
                                break;
                            }
                            if best.is_none() {
                                best = Some(*p);
                            }
                        } else if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
                            if target_hkl.is_none_or(|h| p.hkl == h) {
                                best = Some(*p);
                                break;
                            }
                            if best.is_none() {
                                best = Some(*p);
                            }
                        } else if best.is_none() {
                            best = Some(*p);
                        }
                    }
                    if hr.is_err() || fetched < 8 {
                        break;
                    }
                }
                if let Some(p) = best {
                    let flags = if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                        TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE
                    } else {
                        TF_IPPMF_FORSESSION
                    };
                    if mgr
                        .ActivateProfile(
                            p.dwProfileType,
                            p.langid,
                            &p.clsid,
                            &p.guidProfile,
                            p.hkl,
                            flags,
                        )
                        .is_ok()
                    {
                        return true;
                    }
                }
            }

            // 2. Direct ActivateProfile fallback
            let direct = if to_vietnamese {
                mgr.ActivateProfile(
                    TF_PROFILETYPE_INPUTPROCESSOR,
                    LANGID_VIETNAMESE,
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                    &GUID_ULTIKEY_PROFILE,
                    HKL(std::ptr::null_mut()),
                    TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE,
                )
            } else {
                let zero = GUID::zeroed();
                let hkl = target_hkl.unwrap_or(HKL(0x0409_0409usize as *mut _));
                mgr.ActivateProfile(
                    TF_PROFILETYPE_KEYBOARDLAYOUT,
                    target_langid,
                    &zero,
                    &zero,
                    hkl,
                    TF_IPPMF_FORSESSION,
                )
            };
            if direct.is_ok() {
                return true;
            }

            // 3. Legacy ITfInputProcessorProfiles::ChangeCurrentLanguage fallback
            if let Ok(profs) = CoCreateInstance::<_, ITfInputProcessorProfiles>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            ) && profs.ChangeCurrentLanguage(target_langid).is_ok()
            {
                return true;
            }

            if let Err(err) = direct {
                log_line(
                    LogLevel::Warn,
                    "ultikey-gui",
                    None,
                    &format!(
                        "TSF ActivateProfile(to_vi={to_vietnamese}, lang=0x{target_langid:04X}) failed: {err:?}"
                    ),
                );
            }
            false
        })();
        if need_uninit {
            CoUninitialize();
        }
        ok
    }
}

/// Native Windows 10/11 system input switcher fallback (`Win + Space`), executed on a short
/// background thread ONLY when direct `WM_INPUTLANGCHANGEREQUEST` + TSF `ActivateProfile`
/// could not flip a protected/UWP/Admin/Desktop target.
fn send_win_space_async() {
    thread::spawn(|| unsafe {
        // Never fire Win+Space if user is physically holding Ctrl/Alt/Shift/Win
        let mods_held = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            .any(|vk| (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0);
        if mods_held {
            return;
        }
        let make_key = |vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY,
                        flags: KEYBD_EVENT_FLAGS|
         -> INPUT {
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: 0,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            }
        };
        let lwin_down = [make_key(VK_LWIN, KEYEVENTF_EXTENDEDKEY)];
        let space_down = [make_key(VK_SPACE, KEYBD_EVENT_FLAGS(0))];
        let space_up = [make_key(VK_SPACE, KEYEVENTF_KEYUP)];
        let lwin_up = [make_key(VK_LWIN, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)];
        let sz = std::mem::size_of::<INPUT>() as i32;

        let _ = SendInput(&lwin_down, sz);
        thread::sleep(std::time::Duration::from_millis(15));
        let _ = SendInput(&space_down, sz);
        thread::sleep(std::time::Duration::from_millis(25));
        let _ = SendInput(&space_up, sz);
        thread::sleep(std::time::Duration::from_millis(25));
        let _ = SendInput(&lwin_up, sz);
    });
}

fn is_session_profile_vietnamese() -> Option<bool> {
    unsafe {
        let hr_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr_init.is_ok();
        let res = (|| -> Option<bool> {
            let mgr: ITfInputProcessorProfileMgr = CoCreateInstance(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .ok()?;
            let mut prof = TF_INPUTPROCESSORPROFILE::default();
            mgr.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut prof)
                .ok()?;
            Some(prof.langid == LANGID_VIETNAMESE)
        })();
        if need_uninit {
            CoUninitialize();
        }
        res
    }
}

/// Read the active keyboard layout from an EXTERNAL window thread only (never falling back to
/// UltiKey's own hidden tray thread, which `ActivateProfile` already modified).
fn read_external_window_is_vi() -> Option<bool> {
    let fg = unsafe { GetForegroundWindow() };
    if !fg.0.is_null() {
        let cls = get_window_class_name(fg);
        if !is_tray_or_switcher_class(&cls) {
            LAST_DESKTOP_HWND.store(fg.0 as isize, Ordering::SeqCst);
            if let Some(is_vi) = read_window_layout_is_vi(fg) {
                return Some(is_vi);
            }
        }
    }
    if let Some(last_hwnd) = last_valid_desktop_hwnd()
        && let Some(is_vi) = read_window_layout_is_vi(last_hwnd)
    {
        return Some(is_vi);
    }
    None
}

/// Read the REAL external Windows desktop input language (`VIE` vs `ENG`), prioritizing the
/// active/last desktop window's UI thread HKL so our own hidden tray thread never masks it.
fn read_live_windows_is_vi() -> Option<bool> {
    read_external_window_is_vi().or_else(is_session_profile_vietnamese)
}

/// Detect whether the active foreground desktop window currently uses Windows Vietnamese layout (`0x042A`),
/// staying in lockstep even when the user switches via Windows' taskbar `ENG`/`VIE` popup or `Win+Space`.
fn poll_foreground_hkl(st: &ThreadLocalTray, refresh_icon: bool) {
    let Some(is_vi_hkl) = read_live_windows_is_vi() else {
        return;
    };
    let pending = PENDING_SWITCH_TARGET.load(Ordering::SeqCst);
    if pending != -1 {
        let want_vi = pending == 1;
        if read_external_window_is_vi() == Some(want_vi) {
            PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
            unsafe {
                let _ = KillTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH);
            }
        } else {
            // Switch is still settling via TIMER_VERIFY_SWITCH — don't flicker mid-transition
            return;
        }
    }
    let prev = ACTIVE_HKL_IS_VI.swap(is_vi_hkl, Ordering::SeqCst);
    if is_vi_hkl != prev {
        // Synchronize UltiKey's tray state directly with Windows' VIE/ENG switch
        ACTIVE_VE_IS_VI.store(is_vi_hkl, Ordering::SeqCst);
    }
    if refresh_icon {
        let global_enabled = st.shared_cfg.lock().map(|g| g.enabled).unwrap_or(true);
        let effective_vi = global_enabled && is_vi_hkl && ACTIVE_VE_IS_VI.load(Ordering::SeqCst);
        if effective_vi != LAST_SHOWN_IS_VI.load(Ordering::SeqCst) {
            apply_tray_icon(st, false);
        }
    }
}

/// Verify after Tier 1 (`WM_INPUTLANGCHANGEREQUEST` + TSF `ActivateProfile`) whether Windows
/// actually flipped to the requested language; if a UWP/Admin/Desktop target ignored it,
/// transparently invoke Windows' native `Win + Space` switcher.
fn verify_pending_windows_switch(st: &ThreadLocalTray) {
    unsafe {
        let _ = KillTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH);
    }
    let pending = PENDING_SWITCH_TARGET.load(Ordering::SeqCst);
    if pending == -1 {
        return;
    }
    let want_vi = pending == 1;
    let external_is_vi = read_external_window_is_vi();

    if external_is_vi == Some(want_vi) {
        PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
        ACTIVE_HKL_IS_VI.store(want_vi, Ordering::SeqCst);
        ACTIVE_VE_IS_VI.store(want_vi, Ordering::SeqCst);
        apply_tray_icon(st, false);
        return;
    }

    let attempt = PENDING_SWITCH_ATTEMPTS.fetch_add(1, Ordering::SeqCst);
    // If no external window exposes HKL (e.g. bare Desktop Progman or Windows Terminal),
    // send at most 1 Win+Space tap so we never overshoot or toggle back.
    let max_attempts = if external_is_vi.is_none() {
        1
    } else {
        PENDING_SWITCH_MAX.load(Ordering::SeqCst).clamp(1, 4)
    };
    if attempt < max_attempts {
        send_win_space_async();
        if external_is_vi.is_some() {
            unsafe {
                let _ = SetTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH, 180, None);
            }
        } else {
            PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
            ACTIVE_HKL_IS_VI.store(want_vi, Ordering::SeqCst);
            ACTIVE_VE_IS_VI.store(want_vi, Ordering::SeqCst);
            apply_tray_icon(st, false);
        }
    } else {
        // Never leave tray icon out of sync with real Windows taskbar state
        PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
        let real_vi = external_is_vi.or_else(is_session_profile_vietnamese).unwrap_or(want_vi);
        ACTIVE_HKL_IS_VI.store(real_vi, Ordering::SeqCst);
        ACTIVE_VE_IS_VI.store(real_vi, Ordering::SeqCst);
        apply_tray_icon(st, false);
    }
}

/// Unified 1-click V <-> E toggle: restores focus to the active desktop window and switches
/// Windows' actual input language (`VIE` <-> `ENG`) so tray `V`/`E` and taskbar `VIE`/`ENG`
/// stay 100% synchronized in both directions.
fn toggle_global_ve_from_tray(st: &ThreadLocalTray) {
    let currently_vi = LAST_SHOWN_IS_VI.load(Ordering::SeqCst);
    let want_vi = !currently_vi;

    // Ensure `cfg.enabled` is true whenever switching to Vietnamese so a previously disabled
    // config.json never leaves tray stuck on `E` while Windows taskbar displays `VIE`.
    if want_vi
        && let Ok(mut guard) = st.shared_cfg.lock()
        && !guard.enabled
    {
        guard.enabled = true;
        if guard.save(&st.cfg_path).is_ok()
            && let Ok(mut mt) = TRAY_CFG_MTIME.lock()
        {
            *mt = std::fs::metadata(&st.cfg_path)
                .and_then(|md| md.modified())
                .ok();
        }
        st.cfg_dirty.store(true, Ordering::SeqCst);
    }

    let hkls = list_installed_hkls();
    let target_hkl = pick_target_hkl(&hkls, want_vi);

    if hkls.len() >= 2
        && let Some(hkl) = target_hkl
    {
        // Tier 1: Restore foreground to the user's app and request exact HKL switch silently (zero popup)
        if let Some(last_hwnd) = last_valid_desktop_hwnd() {
            unsafe {
                let _ = SetForegroundWindow(last_hwnd);
            }
            let _ = post_lang_change_request_to_window(last_hwnd, hkl);
        }
        let tray_cls = to_wide_null("Shell_TrayWnd");
        if let Ok(shell_tray) = unsafe { FindWindowW(PCWSTR(tray_cls.as_ptr()), PCWSTR::null()) }
            && !shell_tray.0.is_null()
        {
            let _ = post_lang_change_request_to_window(shell_tray, hkl);
        }
        let _ = activate_tsf_profile_for_session(want_vi, Some(hkl));

        // Optimistically show target icon while Tier 2 verifies real Windows state in 90ms
        ACTIVE_HKL_IS_VI.store(want_vi, Ordering::SeqCst);
        ACTIVE_VE_IS_VI.store(want_vi, Ordering::SeqCst);
        PENDING_SWITCH_TARGET.store(if want_vi { 1 } else { 0 }, Ordering::SeqCst);
        PENDING_SWITCH_ATTEMPTS.store(0, Ordering::SeqCst);
        PENDING_SWITCH_MAX.store((hkls.len().saturating_sub(1) as u32).clamp(1, 4), Ordering::SeqCst);
        unsafe {
            let _ = SetTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH, 90, None);
        }
    } else {
        // PC only has a single keyboard layout installed (no ENG layout to switch to):
        // toggle UltiKey's internal Vietnamese engine directly.
        if let Ok(mut guard) = st.shared_cfg.lock() {
            if let Ok(disk) = AppConfig::load_strict(&st.cfg_path) {
                *guard = disk;
            }
            guard.enabled = want_vi;
            if guard.save(&st.cfg_path).is_ok()
                && let Ok(mut mt) = TRAY_CFG_MTIME.lock()
            {
                *mt = std::fs::metadata(&st.cfg_path)
                    .and_then(|md| md.modified())
                    .ok();
            }
            st.cfg_dirty.store(true, Ordering::SeqCst);
        }
        ACTIVE_VE_IS_VI.store(want_vi, Ordering::SeqCst);
    }

    apply_tray_icon(st, false);
    let note = if want_vi {
        "Đã chuyển sang Tiếng Việt (V · VIE)"
    } else {
        "Đã chuyển sang Tiếng Anh (E · ENG)"
    };
    let _ = st.tx.send(TrayUiCommand::StatusNote(note.to_string()));
    st.egui_ctx.request_repaint();
}

fn apply_tray_icon(st: &ThreadLocalTray, is_add: bool) -> bool {
    let (method, global_enabled) = st
        .shared_cfg
        .lock()
        .map(|g| (g.method, g.enabled))
        .unwrap_or((InputMethod::Telex, true));

    let method_str = match method {
        InputMethod::Telex => "Telex",
        InputMethod::SimpleTelex => "Simple Telex",
        InputMethod::Vni => "VNI",
    };
    let hkl_vi = ACTIVE_HKL_IS_VI.load(Ordering::SeqCst);
    let is_vi = global_enabled && hkl_vi && ACTIVE_VE_IS_VI.load(Ordering::SeqCst);
    LAST_SHOWN_IS_VI.store(is_vi, Ordering::SeqCst);

    let hicon = if is_vi {
        st.vi_icon.or(st.app_icon).unwrap_or_default()
    } else {
        st.en_icon.or(st.app_icon).unwrap_or_default()
    };
    let state_tag = if is_vi {
        "V · Tiếng Việt"
    } else if !global_enabled {
        "E · Tạm tắt"
    } else if !hkl_vi {
        "E · Windows ENG"
    } else {
        "E · Tiếng Anh"
    };
    let tip = format!("UltiKey ({state_tag} · {method_str}) · Click đổi V/E · Đúp mở cài đặt");

    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: st.hwnd,
        uID: TRAY_UID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: hicon,
        ..Default::default()
    };
    let tip_w: Vec<u16> = tip.encode_utf16().collect();
    let len = tip_w.len().min(nid.szTip.len() - 1);
    nid.szTip[..len].copy_from_slice(&tip_w[..len]);

    unsafe {
        if is_add {
            Shell_NotifyIconW(NIM_ADD, &nid).as_bool()
        } else {
            Shell_NotifyIconW(NIM_MODIFY, &nid).as_bool()
                || Shell_NotifyIconW(NIM_ADD, &nid).as_bool()
        }
    }
}

fn find_gui_hwnd() -> Option<HWND> {
    let title_w = to_wide_null(GUI_WINDOW_TITLE);
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title_w.as_ptr())).ok() }
}

/// Unhide & focus the eframe GUI window directly via Win32 `ShowWindow` + `SetForegroundWindow`
/// (bypasses the winit hidden-window repaint stall where `ViewportCommand::Visible(true)` never flushes).
fn show_gui_window(st: &ThreadLocalTray) {
    let _ = st.tx.send(TrayUiCommand::ShowWindow);
    if let Some(gui_hwnd) = find_gui_hwnd() {
        unsafe {
            if IsIconic(gui_hwnd).as_bool() {
                let _ = ShowWindow(gui_hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(gui_hwnd, SW_SHOW);
            }
            let _ = BringWindowToTop(gui_hwnd);
            let _ = SetForegroundWindow(gui_hwnd);
        }
    }
    st.egui_ctx
        .send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
    st.egui_ctx
        .send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
    st.egui_ctx.request_repaint();
}

fn quit_gui_window(st: &ThreadLocalTray) {
    st.force_quit.store(true, Ordering::SeqCst);
    let _ = st.tx.send(TrayUiCommand::ExitApp);
    if let Some(gui_hwnd) = find_gui_hwnd() {
        unsafe {
            let _ = PostMessageW(Some(gui_hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    st.egui_ctx
        .send_viewport_cmd(eframe::egui::ViewportCommand::Close);
    st.egui_ctx.request_repaint();
    unsafe {
        let _ = DestroyWindow(st.hwnd);
    }
}

fn snapshot_tray() -> Option<ThreadLocalTray> {
    TRAY_CTX.lock().ok().and_then(|g| g.clone())
}

fn show_modern_flyout() {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }

    let Some(st0) = snapshot_tray() else {
        return;
    };

    tray_flyout::toggle_or_show(pt, st0.shared_cfg, st0.cfg_path, move |ev| {
        // Clone state & drop TRAY_CTX lock BEFORE any Win32 call (DestroyWindow/ShowWindow)
        // so WM_DESTROY never deadlocks on TRAY_CTX.
        let Some(st) = snapshot_tray() else {
            return;
        };
        match ev {
            FlyoutEvent::ConfigChanged => {
                if let Ok(mut mt) = TRAY_CFG_MTIME.lock() {
                    *mt = std::fs::metadata(&st.cfg_path)
                        .and_then(|md| md.modified())
                        .ok();
                }
                st.cfg_dirty.store(true, Ordering::SeqCst);
                apply_tray_icon(&st, false);
                st.egui_ctx.request_repaint();
            }
            FlyoutEvent::StatusNote(note) => {
                let _ = st.tx.send(TrayUiCommand::StatusNote(note.to_string()));
                st.egui_ctx.request_repaint();
            }
            FlyoutEvent::OpenTab(tab) => {
                let _ = st.tx.send(TrayUiCommand::OpenTab(tab));
                show_gui_window(&st);
            }
            FlyoutEvent::ExitApp => {
                quit_gui_window(&st);
            }
        }
    });
}

unsafe extern "system" fn tray_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_ICON => {
            let ev = lparam.0 as u32;
            if ev == WM_RBUTTONUP {
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_SINGLE_CLICK);
                }
                show_modern_flyout();
            } else if ev == WM_LBUTTONUP {
                if IGNORE_NEXT_LBUTTONUP.swap(false, Ordering::SeqCst) {
                    return LRESULT(0);
                }
                tray_flyout::hide_flyout();
                // Defer single-click toggle by 180ms so double-click opens settings cleanly with zero flicker
                unsafe {
                    let _ = SetTimer(Some(hwnd), TIMER_SINGLE_CLICK, 180, None);
                }
            } else if ev == WM_LBUTTONDBLCLK {
                IGNORE_NEXT_LBUTTONUP.store(true, Ordering::SeqCst);
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_SINGLE_CLICK);
                }
                tray_flyout::hide_flyout();
                if let Some(st) = snapshot_tray() {
                    show_gui_window(&st);
                }
            }
            LRESULT(0)
        }
        WM_TRAY_SYNC => {
            if let Some(st) = snapshot_tray() {
                if let Ok(mut mt) = TRAY_CFG_MTIME.lock() {
                    *mt = std::fs::metadata(&st.cfg_path)
                        .and_then(|md| md.modified())
                        .ok();
                }
                sync_global_hotkeys(&st);
                apply_tray_icon(&st, false);
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if let Some(st) = snapshot_tray() {
                handle_global_hotkey(&st, wparam.0 as i32);
            }
            LRESULT(0)
        }
        WM_TRAY_SHOW_EXISTING => {
            tray_flyout::hide_flyout();
            if let Some(st) = snapshot_tray() {
                show_gui_window(&st);
            }
            LRESULT(0)
        }
        WM_TRAY_SHUTDOWN => {
            tray_flyout::destroy_flyout();
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_TRAY_VE_STATE => {
            let is_vi = wparam.0 != 0;
            let user_toggled = lparam.0 != 0;
            ACTIVE_VE_IS_VI.store(is_vi, Ordering::SeqCst);
            if is_vi {
                ACTIVE_HKL_IS_VI.store(true, Ordering::SeqCst);
            }
            if let Some(st) = snapshot_tray() {
                apply_tray_icon(&st, false);
                if user_toggled {
                    let msg = if is_vi {
                        "Đã chuyển ứng dụng này sang Tiếng Việt (V)"
                    } else {
                        "Đã chuyển ứng dụng này sang Tiếng Anh (E)"
                    };
                    show_tray_toast(&st, "UltiKey", msg, false);
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_SINGLE_CLICK {
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_SINGLE_CLICK);
                }
                if let Some(st) = snapshot_tray() {
                    toggle_global_ve_from_tray(&st);
                }
            } else if wparam.0 == TIMER_VERIFY_SWITCH {
                if let Some(st) = snapshot_tray() {
                    verify_pending_windows_switch(&st);
                }
            } else if wparam.0 == TIMER_VE_POLL {
                if let Some(st) = snapshot_tray() {
                    poll_foreground_hkl(&st, true);
                }
            } else if wparam.0 == TIMER_CFG_POLL {
                if let Some(st) = snapshot_tray() {
                    poll_external_config_in_tray(&st);
                }
            } else if wparam.0 == TIMER_TRAY_RETRY {
                if let Some(st) = snapshot_tray() {
                    if apply_tray_icon(&st, true) || apply_tray_icon(&st, false) {
                        unsafe {
                            let _ = KillTimer(Some(hwnd), TIMER_TRAY_RETRY);
                        }
                        log_line(
                            LogLevel::Info,
                            "ultikey-gui",
                            None,
                            "System tray icon registered after retry",
                        );
                    } else if TRAY_RETRY_COUNT.fetch_add(1, Ordering::SeqCst) + 1 >= MAX_TRAY_RETRIES
                    {
                        unsafe {
                            let _ = KillTimer(Some(hwnd), TIMER_TRAY_RETRY);
                        }
                        log_line(
                            LogLevel::Error,
                            "ultikey-gui",
                            None,
                            "System tray icon NIM_ADD retry limit reached",
                        );
                    }
                } else {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_TRAY_RETRY);
                    }
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unregister_global_hotkeys(hwnd);
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_TRAY_RETRY);
                let _ = KillTimer(Some(hwnd), TIMER_CFG_POLL);
                let _ = KillTimer(Some(hwnd), TIMER_VE_POLL);
                let _ = KillTimer(Some(hwnd), TIMER_SINGLE_CLICK);
                let _ = KillTimer(Some(hwnd), TIMER_VERIFY_SWITCH);
            }
            tray_flyout::destroy_flyout();
            if let Ok(mut guard) = TRAY_CTX.lock()
                && let Some(st) = guard.take()
            {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: st.hwnd,
                    uID: TRAY_UID,
                    ..Default::default()
                };
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                    if let Some(ic) = st.vi_icon {
                        let _ = DestroyIcon(ic);
                    }
                    if let Some(ic) = st.en_icon {
                        let _ = DestroyIcon(ic);
                    }
                }
            }
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        other => {
            let tb_msg = WM_TASKBAR_CREATED.load(Ordering::SeqCst);
            if tb_msg != 0 && other == tb_msg {
                if let Some(st) = snapshot_tray() {
                    if apply_tray_icon(&st, true) || apply_tray_icon(&st, false) {
                        log_line(
                            LogLevel::Info,
                            "ultikey-gui",
                            None,
                            "System tray icon restored after TaskbarCreated",
                        );
                    } else {
                        TRAY_RETRY_COUNT.store(0, Ordering::SeqCst);
                        unsafe {
                            let _ = SetTimer(Some(hwnd), TIMER_TRAY_RETRY, 1500, None);
                        }
                    }
                }
                return LRESULT(0);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_clipboard_transforms_cover_all_actions() {
        let (out_tcvn3, msg_tcvn3, warn1) =
            transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, "TiÕng ViÖt §Ñp").unwrap();
        assert_eq!(out_tcvn3, "Tiếng Việt Đẹp");
        assert!(msg_tcvn3.contains("TCVN3"));
        assert!(!warn1);

        let (out_vni, msg_vni, warn2) =
            transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, "Tieáng Vieät Coäng Hoøa").unwrap();
        assert_eq!(out_vni, "Tiếng Việt Cộng Hòa");
        assert!(msg_vni.contains("VNI"));
        assert!(!warn2);

        let (out_uni, msg_uni, _) =
            transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, "Tiếng Việt chuẩn").unwrap();
        assert_eq!(out_uni, "Tiếng Việt chuẩn");
        assert!(msg_uni.contains("Unicode"));

        let (out_strip, _, _) =
            transform_hotkey_clipboard(HK_CLIP_STRIP_ACCENTS, "Tiếng Việt Đẹp").unwrap();
        assert_eq!(out_strip, "Tieng Viet Dep");

        let (out_inv, _, _) =
            transform_hotkey_clipboard(HK_CLIP_INVERT_CASE, "xIN CHÀO").unwrap();
        assert_eq!(out_inv, "Xin chào");

        assert!(transform_hotkey_clipboard(999, "abc").is_none());
    }

    unsafe extern "system" fn test_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    #[test]
    fn win32_register_and_unregister_hotkey_roundtrip() {
        unsafe {
            let cls = to_wide_null("UltiKeyHotkeyUnitTestClass");
            let hmod = GetModuleHandleW(None).unwrap();
            let hinst: HINSTANCE = hmod.into();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(test_wndproc),
                hInstance: hinst,
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(cls.as_ptr()),
                PCWSTR::null(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst),
                None,
            )
            .expect("test window must be created");

            // Use an uncommon test hotkey (Ctrl+Shift+Alt+F12 = 0x7B) to avoid colliding with running UltiKey
            let mods: HOT_KEY_MODIFIERS = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
            let res = RegisterHotKey(Some(hwnd), 0x7701, mods, 0x7B);
            assert!(res.is_ok(), "RegisterHotKey failed: {res:?}");
            assert!(UnregisterHotKey(Some(hwnd), 0x7701).is_ok());
            let _ = DestroyWindow(hwnd);
        }
    }

    #[test]
    fn hotkey_toggle_method_reloads_disk_config_without_clobbering_external_macros() {
        let tmp_path = std::env::temp_dir().join(format!(
            "ultikey_tray_sync_test_{}.json",
            std::process::id()
        ));
        let mut disk_cfg = AppConfig {
            method: InputMethod::Telex,
            ..Default::default()
        };
        disk_cfg
            .macros
            .insert(";cli_added".to_string(), "Giữ nguyên".to_string());
        disk_cfg.save(&tmp_path).expect("save temp config");

        // Stale in-memory shared_cfg does NOT have `;cli_added`
        let stale_cfg = Arc::new(Mutex::new(AppConfig::default()));
        let (tx, _rx) = mpsc::channel();
        let st = ThreadLocalTray {
            hwnd: HWND::default(),
            app_icon: None,
            vi_icon: None,
            en_icon: None,
            shared_cfg: stale_cfg.clone(),
            cfg_dirty: Arc::new(AtomicBool::new(false)),
            force_quit: Arc::new(AtomicBool::new(false)),
            cfg_path: tmp_path.clone(),
            tx,
            egui_ctx: eframe::egui::Context::default(),
        };

        handle_global_hotkey(&st, HK_TOGGLE_METHOD);

        let reloaded = AppConfig::load_strict(&tmp_path).expect("reload temp config");
        assert_eq!(reloaded.method, InputMethod::SimpleTelex);
        assert_eq!(
            reloaded.macros.get(";cli_added").map(String::as_str),
            Some("Giữ nguyên"),
            "external macro was clobbered by stale shared_cfg!"
        );
        let _ = std::fs::remove_file(&tmp_path);
    }

    #[test]
    fn hotkey_clipboard_noop_reports_accurate_status() {
        let (out1, note1, warn1) =
            transform_hotkey_clipboard(HK_CLIP_STRIP_ACCENTS, "Hello ASCII 123").unwrap();
        assert_eq!(out1, "Hello ASCII 123");
        assert!(!warn1);
        assert!(note1.contains("không có dấu"), "unexpected note: {note1}");

        let (out2, note2, warn2) =
            transform_hotkey_clipboard(HK_CLIP_INVERT_CASE, "12345 !@#").unwrap();
        assert_eq!(out2, "12345 !@#");
        assert!(!warn2);
        assert!(note2.contains("không có chữ cái"), "unexpected note: {note2}");

        let nfd = "Tie\u{0302}\u{0301}ng Vie\u{0302}\u{0323}t";
        let (out3, note3, warn3) = transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, nfd).unwrap();
        assert_eq!(out3, "Tiếng Việt");
        assert!(!warn3);
        assert!(note3.contains("NFD"), "unexpected note: {note3}");
    }

    #[test]
    fn pick_target_hkl_selects_vietnamese_english_and_fallback_layouts() {
        let hkl_en_us = HKL(0x0409_0409usize as *mut _);
        let hkl_vi_sub = HKL(0xD001_042Ausize as *mut _);
        let hkl_en_gb = HKL(0x0809_0809usize as *mut _);

        let pair = [hkl_en_us, hkl_vi_sub];
        assert_eq!(pick_target_hkl(&pair, true), Some(hkl_vi_sub));
        assert_eq!(pick_target_hkl(&pair, false), Some(hkl_en_us));

        // Non-US English layout fallback
        let uk_pair = [hkl_en_gb, hkl_vi_sub];
        assert_eq!(pick_target_hkl(&uk_pair, false), Some(hkl_en_gb));
        assert_eq!(pick_target_hkl(&uk_pair, true), Some(hkl_vi_sub));

        // Single layout edge case
        assert_eq!(pick_target_hkl(&[hkl_vi_sub], false), None);
        assert_eq!(pick_target_hkl(&[hkl_en_us], true), None);
    }

    #[test]
    fn win32_post_lang_change_request_switches_real_window_hkl() {
        use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, TranslateMessage};

        let hkls = list_installed_hkls();
        let (Some(hkl_en), Some(hkl_vi)) =
            (pick_target_hkl(&hkls, false), pick_target_hkl(&hkls, true))
        else {
            return;
        };

        unsafe {
            let cls = to_wide_null("UltiKeyLangSwitchUnitTestClass");
            let hmod = GetModuleHandleW(None).unwrap();
            let hinst: HINSTANCE = hmod.into();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(test_wndproc),
                hInstance: hinst,
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(cls.as_ptr()),
                PCWSTR::null(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst),
                None,
            )
            .expect("test window must be created");

            let tid = GetWindowThreadProcessId(hwnd, None);
            let orig = GetKeyboardLayout(tid);

            let pump = || {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, Some(hwnd), 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            };

            assert!(post_lang_change_request_to_window(hwnd, hkl_en));
            pump();
            assert_eq!(hkl_langid(GetKeyboardLayout(tid)), hkl_langid(hkl_en));

            assert!(post_lang_change_request_to_window(hwnd, hkl_vi));
            pump();
            assert_eq!(hkl_langid(GetKeyboardLayout(tid)), LANGID_VIETNAMESE);

            // Restore original thread layout
            let _ = post_lang_change_request_to_window(hwnd, orig);
            pump();
            let _ = DestroyWindow(hwnd);
        }
    }
}
