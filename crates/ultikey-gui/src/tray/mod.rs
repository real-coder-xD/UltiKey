// Rust | crates/ultikey-gui/src/tray/mod.rs | Branded UltiKey Tray Launcher (left-click V/E toggle, right-click quick menu)

mod switcher;
mod tsf_session;
#[cfg(test)]
mod tests;

use switcher::*;
use tsf_session::*;

use crate::clipboard;
use crate::icons::{load_embedded_tray_icon, render_ve_tray_icon};
use crate::snip::{self, SnipOutcome};
use crate::tray_flyout::{self, FlyoutEvent, FlyoutNavTarget};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI8, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};
use ultikey_core::InputMethod;
use ultikey_core::app_memory::{
    default_app_states_path, get_app_state, remove_app_state, set_app_state,
};
use ultikey_core::config::AppConfig;
use ultikey_core::converter::{
    LegacyEncoding, auto_legacy_to_unicode, invert_case, strip_vietnamese_diacritics,
};
use ultikey_core::logger::{LogLevel, log_line};
use windows::Win32::Foundation::{
    COLORREF, CloseHandle, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyW, RegGetValueW,
    RegSetValueExW,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetDoubleClickTime, GetKeyboardLayout, GetKeyboardLayoutList, HKL,
    HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC, MOD_CONTROL,
    MOD_NOREPEAT, MOD_SHIFT, MapVirtualKeyW, RegisterHotKey, SendInput, UnregisterHotKey,
    VIRTUAL_KEY, VK_CONTROL, VK_F6, VK_F7, VK_F8, VK_F9, VK_LCONTROL, VK_LMENU, VK_LSHIFT,
    VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, CLSID_TF_ThreadMgr, GUID_TFCAT_TIP_KEYBOARD, ITfDocumentMgr,
    ITfInputProcessorProfileActivationSink, ITfInputProcessorProfileActivationSink_Impl,
    ITfInputProcessorProfileMgr, ITfSource, ITfThreadMgr, TF_INPUTPROCESSORPROFILE,
    TF_INVALID_COOKIE, TF_IPSINK_FLAG_ACTIVE,
};
#[cfg(test)]
use windows::Win32::UI::TextServices::{
    ITfInputProcessorProfiles, TF_IPPMF_ENABLEPROFILE, TF_IPPMF_FORSESSION,
    TF_PROFILETYPE_INPUTPROCESSOR, TF_PROFILETYPE_KEYBOARDLAYOUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyWindow, DispatchMessageW, EVENT_SYSTEM_FOREGROUND, FindWindowExW, FindWindowW,
    GUITHREADINFO, GetClassNameW, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetMessageW,
    GetWindowRect, GetWindowThreadProcessId, HICON, HWND_BROADCAST, IsIconic, IsWindow, KillTimer,
    LWA_ALPHA, MSG, MSGFLT_ALLOW, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SW_HIDE, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow,
    WINDOW_EX_STYLE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CLOSE, WM_DESTROY,
    WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_OVERLAPPED, WS_POPUP,
};
use windows_core::{GUID, Interface, PCWSTR, PWSTR, Result as WinResult, implement};

pub const GUI_WINDOW_TITLE: &str = "UltiKey — Bộ gõ tiếng Việt";

pub const TRAY_WINDOW_CLASS: &str = "UltiKeyModernTrayHiddenClass";
const FOCUS_HELPER_CLASS: &str = "UltiKeyFocusHelperClass";
const WM_TRAY_ICON: u32 = WM_APP + 50;
const WM_TRAY_SYNC: u32 = WM_APP + 51;
pub const WM_TRAY_SHOW_EXISTING: u32 = WM_APP + 52;
const WM_TRAY_SHUTDOWN: u32 = WM_APP + 53;
const WM_TRAY_VE_STATE: u32 = WM_APP + 54;
const WM_TRAY_TSF_PROFILE_CHANGED: u32 = WM_APP + 55;
const WM_TRAY_WIN_SPACE_DONE: u32 = WM_APP + 56;

const TRAY_UID: u32 = 0x554B;
const TIMER_TRAY_RETRY: usize = 1;
const TIMER_CFG_POLL: usize = 2;
const TIMER_VE_POLL: usize = 3;
const TIMER_VERIFY_SWITCH: usize = 5;
const TIMER_SWITCHER_UNCLOAK: usize = 6;
/// How long the Windows input-switcher popup stays cloaked after a tray-driven switch chord.
const SWITCHER_SUPPRESS_MS: u32 = 900;
const SWITCHER_UNCLOAK_RECHECK_MS: u32 = 200;
const SWITCHER_UNCLOAK_MAX_EXTENSIONS: u32 = 10;
const INPUT_SWITCHER_POPUP_CLASS: &str = "Shell_InputSwitchTopLevelWindow";
const VERIFY_SWITCH_BUSY_RETRY_MS: u32 = 100;
const VERIFY_SWITCH_WIN_SPACE_WAIT_MS: u32 = 300;
const WIN_SPACE_CLICK_SETTLE_MS: u64 = 25;
const MAX_VERIFY_BUSY_DEFERS: u32 = 15;
const MAX_TRAY_RETRIES: u32 = 60;
const LANGID_VIETNAMESE: u16 = 0x042A;
const LANGID_ENGLISH_US: u16 = 0x0409;
#[allow(dead_code)]
const CLSID_ULTIKEY_TEXT_SERVICE: GUID = GUID::from_u128(0xB9E47A10_6C21_4F3A_9D82_1A4E55F80C01);
#[allow(dead_code)]
const GUID_ULTIKEY_PROFILE: GUID = GUID::from_u128(0xB9E47A10_6C21_4F3A_9D82_1A4E55F80C02);
const HK_CLIP_AUTO_UNICODE: i32 = 1;
const HK_CLIP_STRIP_ACCENTS: i32 = 2;
const HK_CLIP_INVERT_CASE: i32 = 3;
const HK_TOGGLE_METHOD: i32 = 4;
const HK_SNIP_SCREEN: i32 = 5;

const GLOBAL_HOTKEY_SPECS: &[(i32, HOT_KEY_MODIFIERS, u32, &str)] = &[
    (
        HK_CLIP_AUTO_UNICODE,
        HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0 | MOD_NOREPEAT.0),
        VK_F6.0 as u32,
        "Ctrl+Shift+F6",
    ),
    (
        HK_CLIP_STRIP_ACCENTS,
        HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0 | MOD_NOREPEAT.0),
        VK_F7.0 as u32,
        "Ctrl+Shift+F7",
    ),
    (
        HK_CLIP_INVERT_CASE,
        HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0 | MOD_NOREPEAT.0),
        VK_F8.0 as u32,
        "Ctrl+Shift+F8",
    ),
    (
        HK_TOGGLE_METHOD,
        HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0 | MOD_NOREPEAT.0),
        VK_F9.0 as u32,
        "Ctrl+Shift+F9",
    ),
];

static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static TRAY_RETRY_COUNT: AtomicU32 = AtomicU32::new(0);
static HOTKEYS_REGISTERED_STATE: AtomicBool = AtomicBool::new(false);
static ACTIVE_VE_IS_VI: AtomicBool = AtomicBool::new(true);
static ACTIVE_HKL_IS_VI: AtomicBool = AtomicBool::new(true);
static LAST_SHOWN_IS_VI: AtomicBool = AtomicBool::new(true);
#[allow(dead_code)]
static IGNORE_NEXT_LBUTTONUP: AtomicBool = AtomicBool::new(false);
/// Last non-tray foreground desktop window (used to restore focus after tray clicks).
static LAST_DESKTOP_HWND: AtomicIsize = AtomicIsize::new(0);
/// Last non-shell desktop window that actually exposes a readable HKL (never overwritten by Desktop/Progman).
static LAST_HKL_HWND: AtomicIsize = AtomicIsize::new(0);
/// PID of the app that reported per-app English pause (`WM_TRAY_VE_STATE(0)`); cleared on focus change to another PID.
static PER_APP_DISABLED_PID: AtomicU32 = AtomicU32::new(0);
/// Guard preventing our own `ActivateProfile` call from being misread by our TSF activation sink as an external user switch.
static IN_SELF_ACTIVATE: AtomicBool = AtomicBool::new(false);
/// Guard preventing overlapping `Win + Space` SendInput threads from interleaving keystrokes.
static WIN_SPACE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
/// Set on `WM_LBUTTONDBLCLK` so an in-settle click #1 `Win + Space` aborts before sending keys.
static WIN_SPACE_CANCELLED: AtomicBool = AtomicBool::new(false);
/// Elevated desktop window to restore foreground to AFTER `Win + Space` finishes on Medium-Integrity
/// `focus_hwnd` (prevents UIPI from blocking `SendInput` when the user was in an Admin window).
static PENDING_RESTORE_AFTER_ELEVATED_HWND: AtomicIsize = AtomicIsize::new(0);

/// Full pre-click state snapshot so a double-click (`WM_LBUTTONDBLCLK`) cleanly reverts every
/// side-effect of click #1 (language switch, `cfg.enabled`, `app_states.json`, per-app PID).
#[derive(Debug, Clone)]
struct PreClickSnapshot {
    was_vi: bool,
    was_hkl_vi: bool,
    was_ve_vi: bool,
    was_cfg_enabled: bool,
    was_per_app_disabled_pid: u32,
    app_state_undo: Option<(String, Option<bool>)>,
    did_switch_windows: bool,
    clicked_at_ms: u64,
}

static PRE_CLICK_SNAP: Mutex<Option<PreClickSnapshot>> = Mutex::new(None);
/// Pending Windows language switch target: -1 = none, 0 = ENG, 1 = VIE
static PENDING_SWITCH_TARGET: AtomicI8 = AtomicI8::new(-1);
static PENDING_SWITCH_ATTEMPTS: AtomicU32 = AtomicU32::new(0);
static PENDING_SWITCH_BUSY_DEFERS: AtomicU32 = AtomicU32::new(0);
static PENDING_SWITCH_MAX: AtomicU32 = AtomicU32::new(1);
/// Whether `verify_pending_windows_switch` may restore foreground to `last_valid_desktop_hwnd()`
/// before dispatching Tier 2 `Win + Space` (disabled on double-click revert and when showing Settings
/// so verification never steals focus from or buries the UltiKey Settings window).
static PENDING_SWITCH_RESTORE_FG: AtomicBool = AtomicBool::new(true);
static TRAY_CFG_MTIME: Mutex<Option<SystemTime>> = Mutex::new(None);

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
    thread_handle: Arc<Mutex<Option<thread::JoinHandle<()>>>>,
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
        // Wait for the tray thread's WM_DESTROY to finish NIM_DELETE & uncloaking before ExitProcess
        if let Ok(mut slot) = self.thread_handle.lock()
            && let Some(handle) = slot.take()
            && handle.thread().id() != thread::current().id()
        {
            let _ = handle.join();
        }
    }
}

#[derive(Clone)]
struct ThreadLocalTray {
    hwnd: HWND,
    focus_hwnd: HWND,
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

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

unsafe extern "system" fn focus_helper_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Create an invisible 1x1 off-screen layered tool window (`alpha = 0`) that can briefly receive
/// real foreground + TSF focus during tray click handling (with zero taskbar button and zero visual flash).
fn create_focus_helper_window(hinstance: HINSTANCE) -> Option<HWND> {
    let cls_w = to_wide_null(FOCUS_HELPER_CLASS);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(focus_helper_wndproc),
        hInstance: hinstance,
        lpszClassName: PCWSTR(cls_w.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            -32000,
            -32000,
            1,
            1,
            None,
            None,
            Some(hinstance),
            None,
        )
        .ok()?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA);
        Some(hwnd)
    }
}

unsafe extern "system" fn foreground_win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    if event != EVENT_SYSTEM_FOREGROUND || hwnd.0.is_null() {
        return;
    }
    if unsafe { !IsWindow(Some(hwnd)).as_bool() } {
        return;
    }
    let cls = get_window_class_name(hwnd);
    if is_tray_or_switcher_class(&cls) {
        return;
    }
    record_desktop_foreground(hwnd);
    if let Some(st) = snapshot_tray() {
        poll_foreground_hkl(&st, true);
    }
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

    let join_handle = thread::spawn(move || {
        let hr_com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let need_uninit = hr_com.is_ok();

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
            if need_uninit {
                unsafe { CoUninitialize() };
            }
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
            if need_uninit {
                unsafe { CoUninitialize() };
            }
            return;
        };

        let focus_hwnd = create_focus_helper_window(hinstance).unwrap_or_default();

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

        ensure_silent_language_hotkey();
        TRAY_HWND_RAW.store(hwnd.0 as isize, Ordering::SeqCst);
        install_app_hotkey_hook(hinstance);

        if let Some(session) = TrayTsfSession::init(hwnd) {
            TRAY_TSF.with(|cell| {
                *cell.borrow_mut() = Some(session);
            });
        }

        let win_event_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };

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
            focus_hwnd,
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
            if !win_event_hook.0.is_null() {
                let _ = UnhookWinEvent(win_event_hook);
            }
        }
        uninstall_app_hotkey_hook();
        TRAY_HWND_RAW.store(0, Ordering::SeqCst);

        TRAY_TSF.with(|cell| {
            if let Some(session) = cell.borrow_mut().take() {
                session.shutdown();
            }
        });
        if need_uninit {
            unsafe { CoUninitialize() };
        }
    });

    let _ = ready_rx.recv_timeout(std::time::Duration::from_millis(500));
    (
        TrayController {
            hwnd_raw,
            thread_handle: Arc::new(Mutex::new(Some(join_handle))),
        },
        rx,
    )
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
    for &(id, _, _, _) in GLOBAL_HOTKEY_SPECS {
        unsafe {
            let _ = UnregisterHotKey(Some(hwnd), id);
        }
    }
    SNIP_HOTKEY_ENABLED.store(false, Ordering::SeqCst);
    SNIP_HOTKEY_SWALLOW_UP.store(false, Ordering::SeqCst);
    HOTKEYS_REGISTERED_STATE.store(false, Ordering::SeqCst);
}

// ---------------------------------------------------------------------------------------------
// Global V/E toggle hotkey (Alt+Z / Ctrl+Alt+Z / Ctrl+Shift+Z) synchronized with Windows VIE/ENG.
// A low-level keyboard hook in the tray process catches the configured hotkey on BOTH VIE and ENG
// (before the TSF TIP sees it), swallows the key + key-up + auto-repeat, defuses Alt menu bar
// activation, and runs the same native Windows switch as clicking the tray icon — keeping the
// tray `V`/`E` icon and Windows taskbar `VIE`/`ENG` indicator permanently in sync.
// ---------------------------------------------------------------------------------------------

const WM_TRAY_APP_HOTKEY: u32 = WM_APP + 57;
/// `dwExtraInfo` tag on UltiKey-injected keys so the LL hook ignores its own input.
const ULTIKEY_INJECT_TAG: usize = 0x554B_4D41;
/// Unassigned virtual key used to break an Alt tap so the host app never activates its menu bar.
const VK_ALT_MENU_DEFUSE: u16 = 0xE8;

/// 0 = disabled, 1 = Alt+Z, 2 = Ctrl+Alt+Z, 3 = Ctrl+Shift+Z.
static APP_HOTKEY_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
static APP_HOTKEY_SWALLOW_UP: AtomicBool = AtomicBool::new(false);
static SNIP_HOTKEY_ENABLED: AtomicBool = AtomicBool::new(true);
static SNIP_HOTKEY_SWALLOW_UP: AtomicBool = AtomicBool::new(false);
static APP_HOTKEY_LL_HOOK: AtomicIsize = AtomicIsize::new(0);
static TRAY_HWND_RAW: AtomicIsize = AtomicIsize::new(0);

fn app_hotkey_mode_code(hk: ultikey_core::config::AppToggleHotkey) -> u8 {
    use ultikey_core::config::AppToggleHotkey;
    match hk {
        AppToggleHotkey::AltZ => 1,
        AppToggleHotkey::CtrlAltZ => 2,
        AppToggleHotkey::CtrlShiftZ => 3,
        AppToggleHotkey::Disabled => 0,
    }
}

fn app_hotkey_modifiers_match(mode: u8, ctrl: bool, alt: bool, shift: bool, win: bool) -> bool {
    if win {
        return false;
    }
    match mode {
        1 => alt && !ctrl && !shift,
        2 => ctrl && alt && !shift,
        3 => ctrl && shift && !alt,
        _ => false,
    }
}

fn key_down_async(vk: VIRTUAL_KEY) -> bool {
    (unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000) != 0
}

/// Pure state transition on `Z` keydown in the LL hook.
/// Returns `(swallow_key, trigger_toggle)` and self-heals a stuck `swallow_up` flag when modifiers
/// no longer match so normal typing of `'z'` is never eaten after a lost key-up.
fn step_app_hotkey_keydown(
    matches: bool,
    swallow_up: &AtomicBool,
    has_tray: bool,
) -> (bool, bool) {
    if !matches {
        swallow_up.store(false, Ordering::SeqCst);
        return (false, false);
    }
    if swallow_up.load(Ordering::SeqCst) {
        return (true, false);
    }
    if has_tray {
        swallow_up.store(true, Ordering::SeqCst);
        (true, true)
    } else {
        (false, false)
    }
}

unsafe extern "system" fn app_hotkey_ll_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, HC_ACTION, KBDLLHOOKSTRUCT, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
        WM_SYSKEYUP,
    };
    if code == HC_ACTION as i32 && lparam.0 != 0 {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if kb.dwExtraInfo != ULTIKEY_INJECT_TAG && kb.vkCode == u32::from(b'S') {
            let msg = wparam.0 as u32;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            if is_up && SNIP_HOTKEY_SWALLOW_UP.swap(false, Ordering::SeqCst) {
                return LRESULT(1);
            }
            if is_down && SNIP_HOTKEY_ENABLED.load(Ordering::SeqCst) {
                let matches = key_down_async(VK_CONTROL)
                    && key_down_async(VK_MENU)
                    && !key_down_async(VK_SHIFT)
                    && !(key_down_async(VK_LWIN) || key_down_async(VK_RWIN));
                let tray_raw = TRAY_HWND_RAW.load(Ordering::SeqCst);
                let (swallow, trigger) =
                    step_app_hotkey_keydown(matches, &SNIP_HOTKEY_SWALLOW_UP, tray_raw != 0);
                if trigger {
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(tray_raw as *mut _)),
                            WM_HOTKEY,
                            WPARAM(HK_SNIP_SCREEN as usize),
                            LPARAM(0),
                        );
                    }
                }
                if swallow {
                    return LRESULT(1);
                }
            }
        }
        if kb.dwExtraInfo != ULTIKEY_INJECT_TAG && kb.vkCode == u32::from(b'Z') {
            let msg = wparam.0 as u32;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            if is_up && APP_HOTKEY_SWALLOW_UP.swap(false, Ordering::SeqCst) {
                return LRESULT(1);
            }
            if is_down {
                let mode = APP_HOTKEY_MODE.load(Ordering::SeqCst);
                let matches = app_hotkey_modifiers_match(
                    mode,
                    key_down_async(VK_CONTROL),
                    key_down_async(VK_MENU),
                    key_down_async(VK_SHIFT),
                    key_down_async(VK_LWIN) || key_down_async(VK_RWIN),
                );
                let tray_raw = TRAY_HWND_RAW.load(Ordering::SeqCst);
                let (swallow, trigger) =
                    step_app_hotkey_keydown(matches, &APP_HOTKEY_SWALLOW_UP, tray_raw != 0);
                if trigger {
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(tray_raw as *mut _)),
                            WM_TRAY_APP_HOTKEY,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
                if swallow {
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn install_app_hotkey_hook(hinstance: HINSTANCE) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowsHookExW, WH_KEYBOARD_LL};
    if APP_HOTKEY_LL_HOOK.load(Ordering::SeqCst) != 0 {
        return;
    }
    match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(app_hotkey_ll_proc), Some(hinstance), 0) } {
        Ok(h) => APP_HOTKEY_LL_HOOK.store(h.0 as isize, Ordering::SeqCst),
        Err(e) => log_line(
            LogLevel::Warn,
            "ultikey-gui",
            None,
            &format!("Per-app hotkey LL hook install failed: {e}"),
        ),
    }
}

fn uninstall_app_hotkey_hook() {
    use windows::Win32::UI::WindowsAndMessaging::{HHOOK, UnhookWindowsHookEx};
    let raw = APP_HOTKEY_LL_HOOK.swap(0, Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(raw as *mut _));
        }
    }
}

/// Tap an unassigned key so releasing Alt afterwards never opens the host app's menu bar.
fn defuse_alt_menu_activation() {
    let mk = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(VK_ALT_MENU_DEFUSE),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: ULTIKEY_INJECT_TAG,
            },
        },
    };
    let seq = [mk(KEYBD_EVENT_FLAGS(0)), mk(KEYEVENTF_KEYUP)];
    unsafe {
        let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Toggle hotkey pressed anywhere: behave identically to a tray click so the tray `V`/`E` icon
/// and the Windows taskbar `VIE`/`ENG` indicator always move together (V <-> VIE, E <-> ENG).
fn handle_app_hotkey(st: &ThreadLocalTray) {
    if key_down_async(VK_MENU) {
        defuse_alt_menu_activation();
    }
    poll_foreground_hkl(st, true);
    // Switch chord dispatch waits for the user to release the modifiers (verify timer retries).
    toggle_global_ve_from_tray(st);
}

fn sync_global_hotkeys(st: &ThreadLocalTray) {
    if let Ok(g) = st.shared_cfg.lock() {
        APP_HOTKEY_MODE.store(app_hotkey_mode_code(g.app_toggle_hotkey), Ordering::SeqCst);
    }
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
    SNIP_HOTKEY_ENABLED.store(true, Ordering::SeqCst);
    let mut registered = 0usize;
    for &(id, mods, vk, label) in GLOBAL_HOTKEY_SPECS {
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
    if id == HK_SNIP_SCREEN {
        tray_flyout::hide_flyout();
        let st_clone = st.clone();
        let _ = snip::spawn_snip_overlay(move |outcome| match outcome {
            SnipOutcome::Copied { width, height } => {
                show_tray_toast(
                    &st_clone,
                    "UltiKey Snip",
                    &format!("Đã chụp {width}×{height} vào Clipboard — bấm Ctrl+V để dán"),
                    false,
                );
            }
            SnipOutcome::SavedAndCopied {
                width,
                height,
                path,
            } => {
                let name = std::path::Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("PNG");
                show_tray_toast(
                    &st_clone,
                    "UltiKey Snip",
                    &format!("Đã lưu {name} ({width}×{height}) và copy vào Clipboard"),
                    false,
                );
            }
            SnipOutcome::Failed(msg) => {
                show_tray_toast(&st_clone, "UltiKey Snip", &msg, true);
            }
            SnipOutcome::Cancelled => {}
        });
        return;
    }

    if id == HK_TOGGLE_METHOD {
        let save_result: Result<InputMethod, String> = {
            let Ok(mut guard) = st.shared_cfg.lock() else {
                return;
            };
            // Always pull latest config.json from disk first so hotkey toggles while minimized
            // never overwrite macros/settings edited via CLI or Notepad.
            if let Ok(disk) = AppConfig::load_strict(&st.cfg_path) {
                *guard = disk;
            }
            let prev_method = guard.method;
            let next = match prev_method {
                InputMethod::Telex => InputMethod::SimpleTelex,
                InputMethod::SimpleTelex => InputMethod::Vni,
                InputMethod::Vni => InputMethod::Telex,
            };
            guard.method = next;
            if let Err(e) = guard.save(&st.cfg_path) {
                guard.method = prev_method;
                Err(e.to_string())
            } else {
                if let Ok(mut mt) = TRAY_CFG_MTIME.lock() {
                    *mt = std::fs::metadata(&st.cfg_path)
                        .and_then(|md| md.modified())
                        .ok();
                }
                st.cfg_dirty.store(true, Ordering::SeqCst);
                Ok(next)
            }
        };
        let next_method = match save_result {
            Ok(m) => m,
            Err(e) => {
                log_line(
                    LogLevel::Error,
                    "ultikey-gui",
                    None,
                    &format!("Failed to save config on HK_TOGGLE_METHOD: {e}"),
                );
                show_tray_toast(st, "UltiKey", "Không lưu được config.json", true);
                return;
            }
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
            | TRAY_WINDOW_CLASS
            | FOCUS_HELPER_CLASS
    )
}

fn is_bare_desktop_class(cls: &str) -> bool {
    matches!(cls, "Progman" | "WorkerW")
}

fn is_desktop_wallpaper_class(cls: &str) -> bool {
    is_bare_desktop_class(cls) || cls == "ApplicationFrameWindow"
}

fn hkl_langid(hkl: HKL) -> u16 {
    ((hkl.0 as usize) & 0xFFFF) as u16
}

/// Decode `WM_TRAY_VE_STATE` `lparam` (`(sender_pid << 1) | user_toggled`), remaining 100%
/// backwards-compatible with legacy `0`/`1` payloads from older `ultikey_tsf.dll` instances.
fn decode_tray_ve_lparam(raw: usize) -> (bool, u32) {
    let user_toggled = (raw & 1) != 0;
    let sender_pid = (raw >> 1) as u32;
    (user_toggled, sender_pid)
}

/// Pure admission filter for `WM_TRAY_VE_STATE`:
/// - Rejects non-user-toggled focus bounces while a tray V<->E switch is settling.
/// - Rejects self-notifications from `UltiKey.exe`'s own `TrayTsfSession`/`focus_hwnd` unless
///   UltiKey's Settings GUI window is actually in the foreground.
/// - Rejects late async notifications from a background process after foreground has moved away.
fn should_accept_tray_ve_state(
    user_toggled: bool,
    sender_pid: u32,
    my_pid: u32,
    fg_pid: u32,
    gui_is_fg: bool,
    pending_target: i8,
) -> bool {
    if pending_target != -1 && !user_toggled {
        return false;
    }
    if !user_toggled && sender_pid != 0 {
        if sender_pid == my_pid && !gui_is_fg {
            return false;
        }
        if fg_pid != 0 && fg_pid != sender_pid {
            return false;
        }
    }
    true
}

fn current_non_tray_foreground_pid() -> (u32, bool) {
    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() {
        return (0, false);
    }
    let gui_is_fg = find_gui_hwnd().is_some_and(|gh| gh == fg);
    let cls = get_window_class_name(fg);
    if is_tray_or_switcher_class(&cls) {
        return (0, gui_is_fg);
    }
    let effective = resolve_effective_input_hwnd(fg, &cls);
    (get_window_pid(effective), gui_is_fg)
}

fn is_per_app_disabled_for_current_fg() -> bool {
    let disabled_pid = PER_APP_DISABLED_PID.load(Ordering::SeqCst);
    if disabled_pid == 0 {
        return false;
    }
    let (fg_pid, _) = current_non_tray_foreground_pid();
    if fg_pid != 0 {
        return fg_pid == disabled_pid;
    }
    if let Some(lh) = last_valid_desktop_hwnd() {
        let cls = get_window_class_name(lh);
        let effective = resolve_effective_input_hwnd(lh, &cls);
        let last_pid = get_window_pid(effective);
        if last_pid != 0 {
            return last_pid == disabled_pid;
        }
    }
    false
}

fn get_window_pid(hwnd: HWND) -> u32 {
    if hwnd.0.is_null() {
        return 0;
    }
    let mut pid = 0u32;
    unsafe {
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid
}

fn get_window_process_exe_lower(hwnd: HWND) -> Option<String> {
    let pid = get_window_pid(hwnd);
    if pid == 0 {
        return None;
    }
    unsafe {
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            hproc,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(hproc);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_ascii_lowercase())
    }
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

/// Read whether a specific non-tray window's UI thread (or its focused child thread, e.g. XAML Island
/// inside Windows Terminal) currently uses Vietnamese (`0x042A`).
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
    if is_desktop_wallpaper_class(&target_cls) {
        return None;
    }
    let my_tid = unsafe { GetCurrentThreadId() };
    let tid = unsafe { GetWindowThreadProcessId(target, None) };
    if tid == 0 || tid == my_tid {
        return None;
    }

    // Prefer focused child window's thread when it differs (handles hosted controls / islands)
    let mut effective_tid = tid;
    let mut gti = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetGUIThreadInfo(tid, &mut gti) }.is_ok() && !gti.hwndFocus.0.is_null() {
        let focus_tid = unsafe { GetWindowThreadProcessId(gti.hwndFocus, None) };
        if focus_tid != 0 && focus_tid != my_tid {
            effective_tid = focus_tid;
        }
    }

    let hkl = unsafe { GetKeyboardLayout(effective_tid) };
    if hkl.0.is_null() {
        return None;
    }
    Some(hkl_langid(hkl) == LANGID_VIETNAMESE)
}

fn load_valid_hwnd(slot: &AtomicIsize) -> Option<HWND> {
    let raw = slot.load(Ordering::SeqCst);
    if raw == 0 {
        return None;
    }
    let hwnd = HWND(raw as *mut _);
    if unsafe { IsWindow(Some(hwnd)).as_bool() } {
        Some(hwnd)
    } else {
        slot.store(0, Ordering::SeqCst);
        None
    }
}

fn last_valid_desktop_hwnd() -> Option<HWND> {
    load_valid_hwnd(&LAST_DESKTOP_HWND)
}

fn last_valid_hkl_hwnd() -> Option<HWND> {
    load_valid_hwnd(&LAST_HKL_HWND)
}

/// Update tracked foreground desktop window + HKL source window, and clear any stale per-app
/// English pause flag as soon as focus leaves that process.
fn record_desktop_foreground(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    LAST_DESKTOP_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
    if read_window_layout_is_vi(hwnd).is_some() {
        LAST_HKL_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
    }
    let cls = get_window_class_name(hwnd);
    let effective = resolve_effective_input_hwnd(hwnd, &cls);
    let fg_pid = get_window_pid(effective);
    clear_per_app_disable_if_pid_changed(fg_pid);
}

fn clear_per_app_disable_if_pid_changed(fg_pid: u32) -> bool {
    let disabled_pid = PER_APP_DISABLED_PID.load(Ordering::SeqCst);
    if disabled_pid != 0 && fg_pid != 0 && fg_pid != disabled_pid {
        PER_APP_DISABLED_PID.store(0, Ordering::SeqCst);
        ACTIVE_VE_IS_VI.store(ACTIVE_HKL_IS_VI.load(Ordering::SeqCst), Ordering::SeqCst);
        true
    } else {
        false
    }
}

/// Post `WM_INPUTLANGCHANGEREQUEST` to a target window and its focused child.
/// Retained for direct Win32 HKL testing; NOT used to switch away from UltiKey's TSF TIP
/// because `DefWindowProcW(WM_INPUTLANGCHANGEREQUEST)` mutates legacy `GetKeyboardLayout`
/// without deactivating TSF or updating the Windows 10/11 taskbar `VIE`/`ENG` indicator.
#[cfg(test)]
fn post_lang_change_request_to_window(hwnd: HWND, target_hkl: HKL) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::WM_INPUTLANGCHANGEREQUEST;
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

/// Briefly take real foreground + TSF document focus on our invisible 1x1 `focus_hwnd` (succeeding
/// via Windows' tray-click foreground grant), activate the target TSF profile at the session level,
/// run `handoff` WHILE `focus_hwnd` still owns foreground rights (so `SetForegroundWindow` to a
/// desktop app or UltiKey Settings succeeds reliably), and THEN hide `focus_hwnd`.
#[cfg(test)]
fn activate_tsf_profile_with_handoff<F>(
    st: &ThreadLocalTray,
    to_vietnamese: bool,
    target_hkl: Option<HKL>,
    handoff: F,
) -> bool
where
    F: FnOnce(),
{
    let have_helper = !st.focus_hwnd.0.is_null() && unsafe { IsWindow(Some(st.focus_hwnd)).as_bool() };
    if have_helper {
        unsafe {
            let _ = ShowWindow(st.focus_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(st.focus_hwnd);
        }
    }

    let ok = TRAY_TSF.with(|cell| {
        if let Some(ref session) = *cell.borrow() {
            session.focus_document();
            session.activate_profile(to_vietnamese, target_hkl)
        } else {
            false
        }
    });

    // Transfer foreground WHILE `focus_hwnd` still owns foreground rights, THEN hide `focus_hwnd`.
    handoff();
    if have_helper {
        unsafe {
            let _ = ShowWindow(st.focus_hwnd, SW_HIDE);
        }
    }
    ok
}

/// Check whether the process owning `hwnd` is elevated (High Integrity / Administrator).
/// If querying the process or token fails (e.g. `ERROR_ACCESS_DENIED`), conservatively treats
/// the window as elevated so we never focus a higher-integrity window before `SendInput` (UIPI).
fn is_window_elevated(hwnd: HWND) -> bool {
    let pid = get_window_pid(hwnd);
    if pid == 0 {
        return false;
    }
    if pid == unsafe { GetCurrentProcessId() } {
        return false;
    }
    unsafe {
        let Ok(hproc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return true;
        };
        let mut token = HANDLE::default();
        if OpenProcessToken(hproc, TOKEN_QUERY, &mut token).is_err() {
            let _ = CloseHandle(hproc);
            return true;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elev as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        let _ = CloseHandle(hproc);
        if !ok {
            return true;
        }
        elev.TokenIsElevated != 0
    }
}

/// Hold our invisible Medium-Integrity `focus_hwnd` in the foreground so `SendInput(Win + Space)`
/// is never blocked by UIPI when the user's previous app was elevated (Admin) or bare Desktop.
fn hold_medium_integrity_focus_for_win_space(st: &ThreadLocalTray) {
    let have_helper = !st.focus_hwnd.0.is_null() && unsafe { IsWindow(Some(st.focus_hwnd)).as_bool() };
    if have_helper {
        unsafe {
            let _ = ShowWindow(st.focus_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(st.focus_hwnd);
        }
    }
}

/// Complete foreground handoff after `Win + Space` finishes on an elevated/Desktop target:
/// restore focus to `PENDING_RESTORE_AFTER_ELEVATED_HWND` (unless Settings is open), then hide `focus_hwnd`.
fn finish_focus_after_win_space(st: &ThreadLocalTray) {
    let restore_raw = PENDING_RESTORE_AFTER_ELEVATED_HWND.swap(0, Ordering::SeqCst);
    let allow_restore = PENDING_SWITCH_RESTORE_FG.load(Ordering::SeqCst);
    let fg = unsafe { GetForegroundWindow() };
    let gui_is_fg = find_gui_hwnd().is_some_and(|gh| gh == fg);
    if restore_raw != 0 && allow_restore && !gui_is_fg {
        let lh = HWND(restore_raw as *mut _);
        if unsafe { IsWindow(Some(lh)).as_bool() } {
            unsafe {
                let _ = SetForegroundWindow(lh);
            }
        }
    }
    if !st.focus_hwnd.0.is_null() && unsafe { IsWindow(Some(st.focus_hwnd)).as_bool() } {
        unsafe {
            let _ = ShowWindow(st.focus_hwnd, SW_HIDE);
        }
    }
}

/// Hand foreground focus cleanly back to `target_hwnd` by briefly taking foreground on `focus_hwnd`
/// during the tray-click foreground grant, transferring foreground to `target_hwnd` BEFORE hiding.
fn handoff_foreground_to(st: &ThreadLocalTray, target_hwnd: Option<HWND>) {
    let Some(lh) = target_hwnd else {
        return;
    };
    if unsafe { !IsWindow(Some(lh)).as_bool() } {
        return;
    }
    if unsafe { GetForegroundWindow() } == lh {
        return;
    }
    let have_helper = !st.focus_hwnd.0.is_null() && unsafe { IsWindow(Some(st.focus_hwnd)).as_bool() };
    unsafe {
        if have_helper {
            let _ = ShowWindow(st.focus_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(st.focus_hwnd);
        }
        let _ = SetForegroundWindow(lh);
        if have_helper {
            let _ = ShowWindow(st.focus_hwnd, SW_HIDE);
        }
    }
}


fn is_session_profile_vietnamese() -> Option<bool> {
    TRAY_TSF.with(|cell| {
        let guard = cell.borrow();
        let session = guard.as_ref()?;
        let mut prof = TF_INPUTPROCESSORPROFILE::default();
        unsafe {
            session
                .profile_mgr
                .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut prof)
                .ok()?;
        }
        Some(prof.langid == LANGID_VIETNAMESE)
    })
}

/// Read the active keyboard layout from an EXTERNAL desktop window thread only (never falling back
/// to UltiKey's own tray thread). When the user's active surface is bare Desktop (`Progman` /
/// `WorkerW`), reads `Shell_TrayWnd`'s HKL instead of a stale background window's `LAST_HKL_HWND`.
fn read_external_window_is_vi() -> Option<bool> {
    let fg = unsafe { GetForegroundWindow() };
    if !fg.0.is_null() {
        let cls = get_window_class_name(fg);
        if !is_tray_or_switcher_class(&cls) {
            record_desktop_foreground(fg);
            if is_bare_desktop_class(&cls) {
                return read_shell_tray_is_vi();
            }
            if let Some(is_vi) = read_window_layout_is_vi(fg) {
                return Some(is_vi);
            }
        }
    }
    if let Some(last_hwnd) = last_valid_desktop_hwnd() {
        let last_cls = get_window_class_name(last_hwnd);
        if is_bare_desktop_class(&last_cls) {
            return read_shell_tray_is_vi();
        }
        if let Some(is_vi) = read_window_layout_is_vi(last_hwnd) {
            return Some(is_vi);
        }
    }
    if let Some(hkl_hwnd) = last_valid_hkl_hwnd()
        && let Some(is_vi) = read_window_layout_is_vi(hkl_hwnd)
    {
        return Some(is_vi);
    }
    None
}

/// Whether committing a Windows language state (`VIE` vs `ENG`) should also synchronize
/// `ACTIVE_VE_IS_VI` and clear `PER_APP_DISABLED_PID`. Preserves an active per-app Blue `E` pause
/// when Windows is on `VIE` (`is_vi == true`) for the currently disabled foreground app.
fn should_sync_ve_to_windows_lang(is_vi: bool, per_app_disabled_for_fg: bool) -> bool {
    !is_vi || !per_app_disabled_for_fg
}

fn commit_windows_lang_state(is_vi: bool) {
    ACTIVE_HKL_IS_VI.store(is_vi, Ordering::SeqCst);
    if should_sync_ve_to_windows_lang(is_vi, is_per_app_disabled_for_current_fg()) {
        PER_APP_DISABLED_PID.store(0, Ordering::SeqCst);
        ACTIVE_VE_IS_VI.store(is_vi, Ordering::SeqCst);
    }
}

/// Detect whether the active foreground desktop window currently uses Windows Vietnamese layout (`0x042A`),
/// staying in lockstep even when the user switches via Windows' taskbar `ENG`/`VIE` popup or `Win+Space`.
fn poll_foreground_hkl(st: &ThreadLocalTray, refresh_icon: bool) {
    let external_is_vi = read_external_window_is_vi();
    let Some(is_vi_hkl) = external_is_vi.or_else(is_session_profile_vietnamese) else {
        return;
    };
    let pending = PENDING_SWITCH_TARGET.load(Ordering::SeqCst);
    if pending != -1 {
        let want_vi = pending == 1;
        if external_is_vi == Some(want_vi) {
            PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
            PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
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
        // Synchronize UltiKey's tray state directly with Windows' VIE/ENG switch, while
        // preserving an active per-app Blue E pause if the foreground app ALREADY reported it
        // right as Windows entered VIE (e.g. `code.exe` in `english_apps`).
        if should_sync_ve_to_windows_lang(is_vi_hkl, is_per_app_disabled_for_current_fg()) {
            PER_APP_DISABLED_PID.store(0, Ordering::SeqCst);
            ACTIVE_VE_IS_VI.store(is_vi_hkl, Ordering::SeqCst);
        }
    }
    if refresh_icon {
        let global_enabled = st.shared_cfg.lock().map(|g| g.enabled).unwrap_or(true);
        let effective_vi = global_enabled && is_vi_hkl && ACTIVE_VE_IS_VI.load(Ordering::SeqCst);
        if effective_vi != LAST_SHOWN_IS_VI.load(Ordering::SeqCst) {
            apply_tray_icon(st, false);
        }
    }
}

/// Read `Shell_TrayWnd`'s own thread HKL as a secondary verification oracle when the user is on
/// a bare Desktop with zero open application windows (prevents Tier 2 `Win+Space` from toggling
/// back when Tier 1 already switched Explorer's taskbar).
fn read_shell_tray_is_vi() -> Option<bool> {
    let tray_cls = to_wide_null("Shell_TrayWnd");
    let shell_tray = unsafe { FindWindowW(PCWSTR(tray_cls.as_ptr()), PCWSTR::null()).ok()? };
    if shell_tray.0.is_null() {
        return None;
    }
    let tid = unsafe { GetWindowThreadProcessId(shell_tray, None) };
    if tid == 0 {
        return None;
    }
    let hkl = unsafe { GetKeyboardLayout(tid) };
    if hkl.0.is_null() {
        return None;
    }
    Some(hkl_langid(hkl) == LANGID_VIETNAMESE)
}

/// Whether `verify_pending_windows_switch` should restore foreground to `last_valid_desktop_hwnd()`
/// before sending Tier 2 `Win + Space`. Never steals focus away from the UltiKey Settings window
/// (e.g. after a double-click revert + `show_gui_window`, or when Settings is already foreground).
fn should_restore_foreground_on_verify(
    allow_restore_fg: bool,
    gui_is_fg: bool,
    target_is_gui: bool,
) -> bool {
    if !allow_restore_fg {
        return false;
    }
    if gui_is_fg && !target_is_gui {
        return false;
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingTsfProfileAction {
    /// No switch is pending; apply external TSF profile change immediately.
    ApplyExternal,
    /// Pending switch is confirmed by an external window (`external_is_vi == Some(want_vi)`).
    ConfirmPending,
    /// Pending switch is not yet externally confirmed (including `external_is_vi == None`);
    /// keep `TIMER_VERIFY_SWITCH` armed so verification still runs.
    KeepWaiting,
}

fn evaluate_tsf_profile_change(
    pending: i8,
    reported_is_vi: bool,
    external_is_vi: Option<bool>,
) -> PendingTsfProfileAction {
    if pending == -1 {
        return PendingTsfProfileAction::ApplyExternal;
    }
    let want_vi = pending == 1;
    if reported_is_vi == want_vi && external_is_vi == Some(want_vi) {
        PendingTsfProfileAction::ConfirmPending
    } else {
        PendingTsfProfileAction::KeepWaiting
    }
}

#[derive(Debug, Clone, Copy)]
struct VerifySwitchInput {
    pending: i8,
    attempt: u32,
    busy_defers: u32,
    max_cfg: u32,
    external_is_vi: Option<bool>,
    shell_tray_is_vi: Option<bool>,
    allow_restore_fg: bool,
    gui_is_fg: bool,
    target_is_gui: bool,
    win_space_busy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VerifySwitchOutcome {
    Idle,
    Confirmed { want_vi: bool },
    DeferredBusy { delay_ms: u32 },
    DispatchedWait { delay_ms: u32 },
    DispatchedOptimistic { want_vi: bool },
    Exhausted { real_vi: bool },
}

fn step_pending_windows_switch<FRestore, FSend, FSession>(
    input: VerifySwitchInput,
    restore_fg: FRestore,
    send_win_space: FSend,
    read_session_is_vi: FSession,
) -> VerifySwitchOutcome
where
    FRestore: FnOnce(),
    FSend: FnOnce() -> bool,
    FSession: FnOnce() -> Option<bool>,
{
    if input.pending == -1 {
        return VerifySwitchOutcome::Idle;
    }
    let want_vi = input.pending == 1;
    let observed_is_vi = input.external_is_vi.or(input.shell_tray_is_vi);

    if observed_is_vi == Some(want_vi) {
        return VerifySwitchOutcome::Confirmed { want_vi };
    }

    let exhaust = |read_session: FSession| {
        let real_vi = observed_is_vi.or_else(read_session).unwrap_or(want_vi);
        VerifySwitchOutcome::Exhausted { real_vi }
    };

    let max_attempts = if observed_is_vi.is_none() {
        1
    } else {
        input.max_cfg.clamp(1, 4)
    };
    if input.attempt < max_attempts {
        if input.win_space_busy {
            return if input.busy_defers < MAX_VERIFY_BUSY_DEFERS {
                VerifySwitchOutcome::DeferredBusy {
                    delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS,
                }
            } else {
                exhaust(read_session_is_vi)
            };
        }
        if should_restore_foreground_on_verify(
            input.allow_restore_fg,
            input.gui_is_fg,
            input.target_is_gui,
        ) {
            restore_fg();
        }
        if !send_win_space() {
            return if input.busy_defers < MAX_VERIFY_BUSY_DEFERS {
                VerifySwitchOutcome::DeferredBusy {
                    delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS,
                }
            } else {
                exhaust(read_session_is_vi)
            };
        }
        if observed_is_vi.is_some() {
            VerifySwitchOutcome::DispatchedWait {
                delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS,
            }
        } else {
            VerifySwitchOutcome::DispatchedOptimistic { want_vi }
        }
    } else {
        exhaust(read_session_is_vi)
    }
}

/// Verify after Tier 1 (focused TSF `ActivateProfile`) whether Windows actually flipped to the
/// requested language; if per-window input mode, an Admin/UWP window, or `ctfmon` didn't push the
/// switch, invoke Windows' native `Win + Space` switcher and wait cleanly for it to commit.
fn verify_pending_windows_switch(st: &ThreadLocalTray) {
    unsafe {
        let _ = KillTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH);
    }
    let pending = PENDING_SWITCH_TARGET.load(Ordering::SeqCst);
    if pending == -1 {
        return;
    }
    let attempt = PENDING_SWITCH_ATTEMPTS.load(Ordering::SeqCst);
    let busy_defers = PENDING_SWITCH_BUSY_DEFERS.load(Ordering::SeqCst);
    let max_cfg = PENDING_SWITCH_MAX.load(Ordering::SeqCst);
    let external_is_vi = read_external_window_is_vi();
    let shell_tray_is_vi = if external_is_vi.is_some() {
        None
    } else {
        read_shell_tray_is_vi()
    };
    let fg = unsafe { GetForegroundWindow() };
    let gui_hwnd = find_gui_hwnd();
    let gui_is_fg = gui_hwnd.is_some_and(|gh| gh == fg);
    let last_hwnd = last_valid_desktop_hwnd();
    let target_is_gui = matches!((gui_hwnd, last_hwnd), (Some(gh), Some(lh)) if gh == lh);
    let allow_restore_fg = PENDING_SWITCH_RESTORE_FG.load(Ordering::SeqCst);
    let win_space_busy = WIN_SPACE_IN_FLIGHT.load(Ordering::SeqCst) || are_modifier_keys_held();

    let outcome = step_pending_windows_switch(
        VerifySwitchInput {
            pending,
            attempt,
            busy_defers,
            max_cfg,
            external_is_vi,
            shell_tray_is_vi,
            allow_restore_fg,
            gui_is_fg,
            target_is_gui,
            win_space_busy,
        },
        || {
            // If an elevated Admin window currently owns foreground, briefly take Medium-Integrity
            // focus on our hidden helper HWND so SendInput is not dropped by UIPI; otherwise
            // best-effort restore foreground for non-elevated apps.
            let fg_now = unsafe { GetForegroundWindow() };
            if !fg_now.0.is_null() && is_window_elevated(fg_now) {
                hold_medium_integrity_focus_for_win_space(st);
            } else if let Some(lh) = last_hwnd
                && !is_bare_desktop_class(&get_window_class_name(lh))
                && !is_window_elevated(lh)
            {
                unsafe {
                    let _ = SetForegroundWindow(lh);
                }
            }
        },
        || {
            // Always use the same silent chord on every attempt — never escalate to Win+Space
            // when a silent chord (Alt+Shift / Ctrl+Shift) is configured, because Win+Space
            // triggers Shell_InputSwitchTopLevelWindow popup. If win32k ignores the chord
            // (session not yet reloaded from registry), the switch simply doesn't happen on
            // this attempt; next click will retry. No popup, ever.
            // Only use Win+Space when the primary chord itself IS Win+Space (Language Hotkey unset).
            let chord = detect_silent_windows_switch_chord();
            send_switch_chord_async_ex(chord, 0, Some(st.hwnd))
        },
        is_session_profile_vietnamese,
    );

    match outcome {
        VerifySwitchOutcome::Idle => {}
        VerifySwitchOutcome::Confirmed { want_vi } => {
            PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
            PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
            commit_windows_lang_state(want_vi);
            apply_tray_icon(st, false);
        }
        VerifySwitchOutcome::DeferredBusy { delay_ms } => {
            // Another Win+Space tap is still in flight or user is holding a modifier key;
            // do not consume an attempt or clear pending (bounded by MAX_VERIFY_BUSY_DEFERS).
            PENDING_SWITCH_BUSY_DEFERS.fetch_add(1, Ordering::SeqCst);
            unsafe {
                let _ = SetTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH, delay_ms, None);
            }
        }
        VerifySwitchOutcome::DispatchedWait { delay_ms } => {
            PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
            PENDING_SWITCH_ATTEMPTS.fetch_add(1, Ordering::SeqCst);
            // Give Windows 10/11 Win+Space overlay ample time (~350ms) to commit without double-firing
            unsafe {
                let _ = SetTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH, delay_ms, None);
            }
        }
        VerifySwitchOutcome::DispatchedOptimistic { want_vi } => {
            PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
            PENDING_SWITCH_ATTEMPTS.fetch_add(1, Ordering::SeqCst);
            PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
            commit_windows_lang_state(want_vi);
            apply_tray_icon(st, false);
        }
        VerifySwitchOutcome::Exhausted { real_vi } => {
            // Never leave tray icon out of sync with real Windows taskbar state
            PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
            PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
            commit_windows_lang_state(real_vi);
            apply_tray_icon(st, false);
        }
    }
}

/// If the user explicitly clicks `E -> V` while focused on an `english_apps` app (e.g. VS Code or
/// Windows Terminal) or a `Ctrl+Shift+Z`-paused app, persist `app_states[exe] = true` so
/// `UltiKeyTextService::OnSetFocus(true)` unlocks Vietnamese instead of snapping back to `E`.
/// Returns `Some(previous_state)` when an entry was written so a double-click can revert cleanly.
fn unlock_per_app_vietnamese_if_needed(
    cfg: &AppConfig,
    exe_lower: &str,
    app_states_path: &std::path::Path,
) -> Option<Option<bool>> {
    if !cfg.remember_app_state {
        return None;
    }
    let is_english_app = cfg.smart_app_switch
        && cfg
            .english_apps
            .iter()
            .any(|a| a.eq_ignore_ascii_case(exe_lower));
    let prev_state = get_app_state(app_states_path, exe_lower);
    let remembered_disabled = prev_state == Some(false);
    let pid_disabled = PER_APP_DISABLED_PID.load(Ordering::SeqCst) != 0;
    if (is_english_app || remembered_disabled || pid_disabled)
        && set_app_state(app_states_path, exe_lower, true).is_ok()
    {
        Some(prev_state)
    } else {
        None
    }
}

fn restore_app_state_entry(
    app_states_path: &std::path::Path,
    exe_lower: &str,
    prev_state: Option<bool>,
) {
    match prev_state {
        Some(v) => {
            let _ = set_app_state(app_states_path, exe_lower, v);
        }
        None => {
            let _ = remove_app_state(app_states_path, exe_lower);
        }
    }
}

fn save_cfg_enabled_state(st: &ThreadLocalTray, enabled: bool, reload_disk_first: bool) {
    if let Ok(mut guard) = st.shared_cfg.lock() {
        if reload_disk_first && let Ok(disk) = AppConfig::load_strict(&st.cfg_path) {
            *guard = disk;
        }
        if guard.enabled != enabled {
            guard.enabled = enabled;
            if guard.save(&st.cfg_path).is_ok()
                && let Ok(mut mt) = TRAY_CFG_MTIME.lock()
            {
                *mt = std::fs::metadata(&st.cfg_path)
                    .and_then(|md| md.modified())
                    .ok();
            }
            st.cfg_dirty.store(true, Ordering::SeqCst);
        }
    }
}

/// Unified 1-click V <-> E toggle: directly triggers Windows' native `Win + Space` input switcher
/// (`InputSwitch.dll`) instead of calling `ActivateProfile` beforehand (which only mutated `ctfmon`'s
/// deferred session default without repainting the Windows 10 taskbar until the user clicked elsewhere).
/// Non-elevated apps receive foreground first so cursor focus returns immediately and per-window mode
/// works; elevated (Admin) apps stay behind Medium-Integrity `focus_hwnd` during `SendInput` (UIPI-safe)
/// and regain focus on `WM_TRAY_WIN_SPACE_DONE`.
fn toggle_global_ve_from_tray(st: &ThreadLocalTray) {
    let currently_vi = LAST_SHOWN_IS_VI.load(Ordering::SeqCst);
    let want_vi = !currently_vi;
    let was_hkl_vi = ACTIVE_HKL_IS_VI.load(Ordering::SeqCst);
    let was_ve_vi = ACTIVE_VE_IS_VI.load(Ordering::SeqCst);
    let was_per_app_disabled_pid = PER_APP_DISABLED_PID.load(Ordering::SeqCst);
    let (was_cfg_enabled, debug_log) = st
        .shared_cfg
        .lock()
        .map(|g| (g.enabled, g.debug_log))
        .unwrap_or((true, false));

    let last_hwnd = last_valid_desktop_hwnd();
    let mut app_state_undo: Option<(String, Option<bool>)> = None;

    // Ensure `cfg.enabled` is true AND any per-app English pause on `last_hwnd` is lifted when
    // switching to Vietnamese so refocusing VS Code / Terminal / Notepad never snaps back to `E`.
    if want_vi {
        if !was_cfg_enabled {
            save_cfg_enabled_state(st, true, false);
        }
        let cfg_snapshot = st.shared_cfg.lock().ok().map(|g| g.clone());
        if let (Some(cfg), Some(lh)) = (cfg_snapshot, last_hwnd) {
            let cls = get_window_class_name(lh);
            let effective_lh = resolve_effective_input_hwnd(lh, &cls);
            if let Some(exe) = get_window_process_exe_lower(effective_lh)
                && let Some(prev_state) =
                    unlock_per_app_vietnamese_if_needed(&cfg, &exe, &default_app_states_path())
            {
                app_state_undo = Some((exe, prev_state));
            }
        }
        PER_APP_DISABLED_PID.store(0, Ordering::SeqCst);
    }

    let hkls = list_installed_hkls();
    let target_hkl = pick_target_hkl(&hkls, want_vi);
    let mut did_switch_windows = false;

    if hkls.len() >= 2 && target_hkl.is_some() {
        // Fast-path: Windows is ALREADY on the requested language (e.g. lifted a per-app pause,
        // or user double-tapped the hotkey before a deferred chord ran) and no chord is in flight.
        if !WIN_SPACE_IN_FLIGHT.load(Ordering::SeqCst)
            && read_external_window_is_vi() == Some(want_vi)
        {
            PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
            PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
            PENDING_RESTORE_AFTER_ELEVATED_HWND.store(0, Ordering::SeqCst);
            unsafe {
                let _ = KillTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH);
            }
            handoff_foreground_to(st, last_hwnd);
            ACTIVE_HKL_IS_VI.store(want_vi, Ordering::SeqCst);
            ACTIVE_VE_IS_VI.store(want_vi, Ordering::SeqCst);
        } else {
            did_switch_windows = true;
            let mut held_elevated = false;
            if let Some(lh) = last_hwnd {
                let cls = get_window_class_name(lh);
                if !is_bare_desktop_class(&cls) && !is_window_elevated(lh) {
                    // Normal Medium-Integrity app: hand focus back immediately so cursor stays
                    // in the user's app and Win+Space updates app + ctfmon + taskbar atomically.
                    PENDING_RESTORE_AFTER_ELEVATED_HWND.store(0, Ordering::SeqCst);
                    handoff_foreground_to(st, Some(lh));
                } else {
                    // Elevated (Admin) app or bare Desktop: keep Medium-Integrity focus during
                    // SendInput so UIPI never blocks Win+Space, then restore focus on completion.
                    held_elevated = true;
                    PENDING_RESTORE_AFTER_ELEVATED_HWND.store(
                        if is_bare_desktop_class(&cls) {
                            0
                        } else {
                            lh.0 as isize
                        },
                        Ordering::SeqCst,
                    );
                    hold_medium_integrity_focus_for_win_space(st);
                }
            } else {
                PENDING_RESTORE_AFTER_ELEVATED_HWND.store(0, Ordering::SeqCst);
            }

            let primary_chord = detect_silent_windows_switch_chord();
            let dispatched =
                send_switch_chord_async_ex(primary_chord, WIN_SPACE_CLICK_SETTLE_MS, Some(st.hwnd));
            if !dispatched && held_elevated {
                finish_focus_after_win_space(st);
            }

            if debug_log {
                log_line(
                    LogLevel::Info,
                    "ultikey-gui",
                    None,
                    &format!(
                        "Tray click V/E -> want_vi={want_vi} chord={primary_chord:?} dispatched={dispatched} held_elevated={held_elevated} layouts={}",
                        hkls.len()
                    ),
                );
            }

            ACTIVE_HKL_IS_VI.store(want_vi, Ordering::SeqCst);
            ACTIVE_VE_IS_VI.store(want_vi, Ordering::SeqCst);
            PENDING_SWITCH_TARGET.store(if want_vi { 1 } else { 0 }, Ordering::SeqCst);
            PENDING_SWITCH_ATTEMPTS.store(u32::from(dispatched), Ordering::SeqCst);
            PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
            // No Win+Space escalation retry when primary chord is a silent chord —
            // silent chords never cause popup, so no extra attempt slot needed.
            // When primary IS Win+Space (Language Hotkey unset), allow 1 retry normally.
            let extra_fallback = 0usize;
            PENDING_SWITCH_MAX.store(
                (hkls.len().saturating_sub(1).saturating_add(extra_fallback) as u32).clamp(1, 4),
                Ordering::SeqCst,
            );
            PENDING_SWITCH_RESTORE_FG.store(true, Ordering::SeqCst);
            let verify_delay_ms = if dispatched {
                VERIFY_SWITCH_WIN_SPACE_WAIT_MS
            } else {
                VERIFY_SWITCH_BUSY_RETRY_MS
            };
            unsafe {
                let _ = SetTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH, verify_delay_ms, None);
            }
        }
    } else {
        // PC only has a single keyboard layout installed (no ENG layout to switch to):
        // toggle UltiKey's internal Vietnamese engine directly.
        save_cfg_enabled_state(st, want_vi, true);
        ACTIVE_VE_IS_VI.store(want_vi, Ordering::SeqCst);
    }

    if let Ok(mut slot) = PRE_CLICK_SNAP.lock() {
        *slot = Some(PreClickSnapshot {
            was_vi: currently_vi,
            was_hkl_vi,
            was_ve_vi,
            was_cfg_enabled,
            was_per_app_disabled_pid,
            app_state_undo,
            did_switch_windows,
            clicked_at_ms: now_epoch_ms(),
        });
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

/// Revert every side-effect of click #1 (language switch, `cfg.enabled`, `app_states.json`,
/// per-app PID) if the user immediately completed a double-click to open settings.
/// Cancels any pre-settle `Win + Space` before keys are sent, hands foreground directly to
/// Settings BEFORE hiding `focus_hwnd`, and arms verification (`PENDING_SWITCH_RESTORE_FG = false`)
/// to revert Windows language via `Win + Space` only if click #1 already committed.
#[allow(dead_code)]
fn revert_recent_single_click_on_dblclk(st: &ThreadLocalTray, handoff_to_gui: bool) -> bool {
    WIN_SPACE_CANCELLED.store(true, Ordering::SeqCst);
    PENDING_RESTORE_AFTER_ELEVATED_HWND.store(0, Ordering::SeqCst);
    unsafe {
        let _ = KillTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH);
    }
    PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
    PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
    PENDING_SWITCH_RESTORE_FG.store(false, Ordering::SeqCst);
    let snap = PRE_CLICK_SNAP.lock().ok().and_then(|mut g| g.take());
    let Some(snap) = snap else {
        return false;
    };
    let dbl_ms = unsafe { GetDoubleClickTime() }.clamp(250, 1000) as u64;
    if now_epoch_ms().saturating_sub(snap.clicked_at_ms) > dbl_ms {
        return false;
    }

    if let Some((exe, prev_state)) = snap.app_state_undo {
        restore_app_state_entry(&default_app_states_path(), &exe, prev_state);
    }
    save_cfg_enabled_state(st, snap.was_cfg_enabled, false);
    PER_APP_DISABLED_PID.store(snap.was_per_app_disabled_pid, Ordering::SeqCst);

    let mut gui_shown = false;
    if handoff_to_gui {
        show_gui_window(st);
        gui_shown = true;
    }
    if !st.focus_hwnd.0.is_null() && unsafe { IsWindow(Some(st.focus_hwnd)).as_bool() } {
        unsafe {
            let _ = ShowWindow(st.focus_hwnd, SW_HIDE);
        }
    }

    let hkls = list_installed_hkls();
    ACTIVE_HKL_IS_VI.store(snap.was_hkl_vi, Ordering::SeqCst);
    ACTIVE_VE_IS_VI.store(snap.was_ve_vi, Ordering::SeqCst);
    if snap.did_switch_windows
        && hkls.len() >= 2
        && pick_target_hkl(&hkls, snap.was_hkl_vi).is_some()
    {
        // Wait ~120ms for any in-flight click #1 tap to settle (or cancel cleanly); if Windows
        // actually flipped, `verify_pending_windows_switch` will issue 1 revert `Win+Space` tap
        // WITHOUT stealing focus from the Settings window (`PENDING_SWITCH_RESTORE_FG == false`).
        PENDING_SWITCH_TARGET.store(if snap.was_hkl_vi { 1 } else { 0 }, Ordering::SeqCst);
        PENDING_SWITCH_ATTEMPTS.store(0, Ordering::SeqCst);
        PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
        PENDING_SWITCH_MAX
            .store((hkls.len().saturating_sub(1) as u32).clamp(1, 4), Ordering::SeqCst);
        PENDING_SWITCH_RESTORE_FG.store(false, Ordering::SeqCst);
        unsafe {
            let _ = SetTimer(Some(st.hwnd), TIMER_VERIFY_SWITCH, 120, None);
        }
    }
    let _ = snap.was_vi;
    apply_tray_icon(st, false);
    gui_shown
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
        "E · Tắt theo app (VIE)"
    };
    let tip = format!("UltiKey ({state_tag} · {method_str}) · Click đổi V/E");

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

static GUI_NEEDS_INITIAL_CENTER: AtomicBool = AtomicBool::new(false);

pub fn set_gui_needs_initial_center(needs_center: bool) {
    GUI_NEEDS_INITIAL_CENTER.store(needs_center, Ordering::SeqCst);
}

fn center_hwnd_on_active_monitor(hwnd: HWND) {
    unsafe {
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return;
        }
        let win_w = (wr.right - wr.left).max(1);
        let win_h = (wr.bottom - wr.top).max(1);
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return;
        }
        let work = mi.rcWork;
        let x = work.left + ((work.right - work.left) - win_w) / 2;
        let y = work.top + ((work.bottom - work.top) - win_h) / 2;
        let _ = SetWindowPos(
            hwnd,
            None,
            x.max(work.left),
            y.max(work.top),
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Unhide & focus the eframe GUI window directly via Win32 `ShowWindow` + `SetForegroundWindow`
/// (bypasses the winit hidden-window repaint stall where `ViewportCommand::Visible(true)` never flushes).
fn show_gui_window(st: &ThreadLocalTray) {
    PENDING_SWITCH_RESTORE_FG.store(false, Ordering::SeqCst);
    let _ = st.tx.send(TrayUiCommand::ShowWindow);
    if let Some(gui_hwnd) = find_gui_hwnd() {
        unsafe {
            if GUI_NEEDS_INITIAL_CENTER.swap(false, Ordering::SeqCst) {
                center_hwnd_on_active_monitor(gui_hwnd);
            }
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
                show_modern_flyout();
            } else if ev == WM_LBUTTONUP {
                // Left click -> silent V/E toggle only, no flyout/menu.
                tray_flyout::hide_flyout();
                if let Some(st) = snapshot_tray() {
                    toggle_global_ve_from_tray(&st);
                }
            } else if ev == WM_LBUTTONDBLCLK {
                // Left double-click no longer opens Settings/menu; let the trailing
                // WM_LBUTTONUP perform the normal V/E toggle on rapid clicks.
                tray_flyout::hide_flyout();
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
        WM_TRAY_APP_HOTKEY => {
            if let Some(st) = snapshot_tray() {
                handle_app_hotkey(&st);
            }
            LRESULT(0)
        }
        WM_TRAY_WIN_SPACE_DONE => {
            if let Some(st) = snapshot_tray() {
                finish_focus_after_win_space(&st);
            }
            LRESULT(0)
        }
        WM_TRAY_TSF_PROFILE_CHANGED => {
            let is_vi = wparam.0 != 0;
            let pending = PENDING_SWITCH_TARGET.load(Ordering::SeqCst);
            let external_is_vi = if pending != -1 {
                read_external_window_is_vi()
            } else {
                None
            };
            let confirmed_no_hkl = pending != -1
                && external_is_vi.is_none()
                && PENDING_SWITCH_ATTEMPTS.load(Ordering::SeqCst) >= 1
                && (pending == 1) == is_vi;
            match evaluate_tsf_profile_change(pending, is_vi, external_is_vi) {
                PendingTsfProfileAction::ApplyExternal => {}
                PendingTsfProfileAction::ConfirmPending => {
                    PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
                    PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_VERIFY_SWITCH);
                    }
                }
                PendingTsfProfileAction::KeepWaiting if confirmed_no_hkl => {
                    PENDING_SWITCH_TARGET.store(-1, Ordering::SeqCst);
                    PENDING_SWITCH_BUSY_DEFERS.store(0, Ordering::SeqCst);
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_VERIFY_SWITCH);
                    }
                }
                PendingTsfProfileAction::KeepWaiting => {
                    return LRESULT(0);
                }
            }
            commit_windows_lang_state(is_vi);
            if let Some(st) = snapshot_tray() {
                apply_tray_icon(&st, false);
            }
            LRESULT(0)
        }
        WM_TRAY_VE_STATE => {
            let is_vi = wparam.0 != 0;
            let (user_toggled, sender_pid) = decode_tray_ve_lparam(lparam.0 as usize);
            let my_pid = unsafe { GetCurrentProcessId() };
            let (fg_pid, gui_is_fg) = current_non_tray_foreground_pid();
            let pending = PENDING_SWITCH_TARGET.load(Ordering::SeqCst);
            if !should_accept_tray_ve_state(
                user_toggled,
                sender_pid,
                my_pid,
                fg_pid,
                gui_is_fg,
                pending,
            ) {
                return LRESULT(0);
            }
            if is_vi {
                PER_APP_DISABLED_PID.store(0, Ordering::SeqCst);
                if user_toggled || read_external_window_is_vi() != Some(false) {
                    ACTIVE_HKL_IS_VI.store(true, Ordering::SeqCst);
                }
            } else {
                let effective_pid = if sender_pid != 0 {
                    sender_pid
                } else {
                    fg_pid
                };
                PER_APP_DISABLED_PID.store(effective_pid, Ordering::SeqCst);
                if user_toggled || read_external_window_is_vi() != Some(false) {
                    ACTIVE_HKL_IS_VI.store(true, Ordering::SeqCst);
                }
            }
            ACTIVE_VE_IS_VI.store(is_vi, Ordering::SeqCst);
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
            if wparam.0 == TIMER_SWITCHER_UNCLOAK {
                let ext = SWITCHER_UNCLOAK_EXTENSIONS.fetch_add(1, Ordering::SeqCst);
                let force = ext >= SWITCHER_UNCLOAK_MAX_EXTENSIONS;
                let in_flight = WIN_SPACE_IN_FLIGHT.load(Ordering::SeqCst);
                if (!in_flight || force) && release_switcher_suppression(force) {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_SWITCHER_UNCLOAK);
                    }
                } else {
                    unsafe {
                        let _ = SetTimer(
                            Some(hwnd),
                            TIMER_SWITCHER_UNCLOAK,
                            SWITCHER_UNCLOAK_RECHECK_MS,
                            None,
                        );
                    }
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
                let _ = KillTimer(Some(hwnd), TIMER_VERIFY_SWITCH);
                let _ = KillTimer(Some(hwnd), TIMER_SWITCHER_UNCLOAK);
            }
            release_switcher_suppression(true);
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
                    if !st.focus_hwnd.0.is_null() {
                        let _ = DestroyWindow(st.focus_hwnd);
                    }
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

