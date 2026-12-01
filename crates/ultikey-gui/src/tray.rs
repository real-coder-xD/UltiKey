// Rust | crates/ultikey-gui/src/tray.rs | Branded UltiKey Tray Launcher (left-click opens app, right-click quick settings)

use crate::clipboard;
use crate::icons::{load_embedded_tray_icon, render_ve_tray_icon};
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

/// STA-confined TSF session owned exclusively by the tray thread so `EnumProfiles(0x042A)` sees
/// UltiKey's TSF TIP (`type=1`), `ActivateProfile(..., TF_IPPMF_FORSESSION)` runs on an active
/// TSF thread with a real `ITfDocumentMgr`, and external Windows `VIE`/`ENG` switches push
/// instant `OnActivated` callbacks.
#[implement(ITfInputProcessorProfileActivationSink)]
struct TrayProfileSink {
    tray_hwnd_raw: isize,
}

impl ITfInputProcessorProfileActivationSink_Impl for TrayProfileSink_Impl {
    fn OnActivated(
        &self,
        _dwprofiletype: u32,
        langid: u16,
        _clsid: *const GUID,
        _catid: *const GUID,
        _guidprofile: *const GUID,
        _hkl: HKL,
        dwflags: u32,
    ) -> WinResult<()> {
        if (dwflags & TF_IPSINK_FLAG_ACTIVE) != 0
            && !IN_SELF_ACTIVATE.load(Ordering::SeqCst)
            && self.tray_hwnd_raw != 0
        {
            let is_vi = langid == LANGID_VIETNAMESE;
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.tray_hwnd_raw as *mut _)),
                    WM_TRAY_TSF_PROFILE_CHANGED,
                    WPARAM(usize::from(is_vi)),
                    LPARAM(langid as isize),
                );
            }
        }
        Ok(())
    }
}

struct TrayTsfSession {
    thread_mgr: ITfThreadMgr,
    #[allow(dead_code)]
    doc_mgr: Option<ITfDocumentMgr>,
    profile_mgr: ITfInputProcessorProfileMgr,
    sink_cookie: u32,
}

impl TrayTsfSession {
    fn init(tray_hwnd: HWND) -> Option<Self> {
        unsafe {
            let thread_mgr: ITfThreadMgr =
                CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER).ok()?;
            let client_id = thread_mgr.Activate().ok()?;
            let Ok(profile_mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            ) else {
                let _ = thread_mgr.Deactivate();
                return None;
            };

            let doc_mgr = thread_mgr.CreateDocumentMgr().ok().inspect(|dm| {
                let mut ctx = None;
                let mut cookie = 0u32;
                if dm
                    .CreateContext(client_id, 0, None, &mut ctx, &mut cookie)
                    .is_ok()
                    && let Some(c) = ctx
                {
                    let _ = dm.Push(&c);
                }
            });

            let sink_cookie = if !tray_hwnd.0.is_null()
                && let Ok(src) = thread_mgr.cast::<ITfSource>()
            {
                let sink: ITfInputProcessorProfileActivationSink = TrayProfileSink {
                    tray_hwnd_raw: tray_hwnd.0 as isize,
                }
                .into();
                src.AdviseSink(&ITfInputProcessorProfileActivationSink::IID, &sink)
                    .unwrap_or(TF_INVALID_COOKIE)
            } else {
                TF_INVALID_COOKIE
            };

            Some(Self {
                thread_mgr,
                doc_mgr,
                profile_mgr,
                sink_cookie,
            })
        }
    }

    #[cfg(test)]
    fn focus_document(&self) {
        if let Some(ref dm) = self.doc_mgr {
            unsafe {
                let _ = self.thread_mgr.SetFocus(dm);
            }
        }
    }

    #[cfg(test)]
    fn select_profile(
        &self,
        to_vietnamese: bool,
        target_hkl: Option<HKL>,
    ) -> Option<TF_INPUTPROCESSORPROFILE> {
        let target_langid = target_hkl.map(hkl_langid).unwrap_or(if to_vietnamese {
            LANGID_VIETNAMESE
        } else {
            LANGID_ENGLISH_US
        });
        unsafe {
            let enum_prof = self.profile_mgr.EnumProfiles(target_langid).ok()?;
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
                            return Some(*p);
                        }
                        if best.is_none() {
                            best = Some(*p);
                        }
                    } else if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
                        if target_hkl.is_none_or(|h| p.hkl == h) {
                            return Some(*p);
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
            best
        }
    }

    #[cfg(test)]
    fn activate_profile(&self, to_vietnamese: bool, target_hkl: Option<HKL>) -> bool {
        struct SelfActivateGuard;
        impl Drop for SelfActivateGuard {
            fn drop(&mut self) {
                IN_SELF_ACTIVATE.store(false, Ordering::SeqCst);
            }
        }
        IN_SELF_ACTIVATE.store(true, Ordering::SeqCst);
        let _guard = SelfActivateGuard;

        let target_langid = target_hkl.map(hkl_langid).unwrap_or(if to_vietnamese {
            LANGID_VIETNAMESE
        } else {
            LANGID_ENGLISH_US
        });

        unsafe {
            // 1. Prefer exact registered TF_INPUTPROCESSORPROFILE from EnumProfiles (now sees UltiKey TIP!)
            if let Some(p) = self.select_profile(to_vietnamese, target_hkl) {
                let flags = if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                    TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE
                } else {
                    TF_IPPMF_FORSESSION
                };
                if self
                    .profile_mgr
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

            // 2. Direct ActivateProfile fallback
            let direct = if to_vietnamese {
                self.profile_mgr.ActivateProfile(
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
                self.profile_mgr.ActivateProfile(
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
        }
    }

    fn shutdown(self) {
        unsafe {
            if self.sink_cookie != TF_INVALID_COOKIE
                && let Ok(src) = self.thread_mgr.cast::<ITfSource>()
            {
                let _ = src.UnadviseSink(self.sink_cookie);
            }
            let _ = self.thread_mgr.Deactivate();
        }
    }
}

thread_local! {
    static TRAY_TSF: RefCell<Option<TrayTsfSession>> = const { RefCell::new(None) };
}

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

    thread::spawn(move || {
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

/// Windows native input-language switch chords:
/// - `LeftAltShift` / `LeftCtrlShift` switch silently with ZERO right-side Windows flyout popup
///   when configured in `HKCU\Keyboard Layout\Toggle`.
/// - `WinSpace` is the universal Windows 10/11 default when `Language Hotkey` is unset or `"3"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SwitchChord {
    LeftAltShift,
    LeftCtrlShift,
    WinSpace,
}

fn parse_toggle_language_hotkey(raw: Option<&str>) -> SwitchChord {
    match raw.map(str::trim) {
        Some("1") => SwitchChord::LeftAltShift,
        Some("2") => SwitchChord::LeftCtrlShift,
        // Windows 10/11 leaves `Between input languages` unassigned ("3" or absent) by default;
        // do not waste 300ms sending a disabled Alt+Shift chord when unset.
        _ => SwitchChord::WinSpace,
    }
}

fn read_toggle_hotkey_value(value_name: &str) -> Option<String> {
    let subkey = to_wide_null(r"Keyboard Layout\Toggle");
    let value = to_wide_null(value_name);
    let mut buf = [0u16; 16];
    let mut cb = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut cb),
        )
    };
    if status.is_ok() && cb >= 2 {
        let len = ((cb as usize) / 2).saturating_sub(1).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..len]);
        if !s.trim().is_empty() {
            return Some(s);
        }
    }
    None
}

/// Ensure Windows native language toggle hotkey is configured to `1` (Left Alt + Shift)
/// under `HKCU\Keyboard Layout\Toggle` so clicking the tray icon switches languages
/// silently via hardware scan codes without triggering the Windows 10/11 `Win+Space` flyout.
fn ensure_silent_language_hotkey() {
    let current = read_toggle_hotkey_value("Language Hotkey");
    if matches!(current.as_deref(), Some("1") | Some("2")) {
        return;
    }
    let subkey = to_wide_null(r"Keyboard Layout\Toggle");
    let mut hkey = HKEY::default();
    if unsafe { RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), &mut hkey) }.is_ok() {
        let val_1 = to_wide_null("1");
        let bytes = unsafe {
            std::slice::from_raw_parts(val_1.as_ptr() as *const u8, val_1.len() * 2)
        };
        for name in &["Language Hotkey", "Hotkey"] {
            let nw = to_wide_null(name);
            unsafe {
                let _ = RegSetValueExW(hkey, PCWSTR(nw.as_ptr()), Some(0), REG_SZ, Some(bytes));
            }
        }
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW};
            let _ = RegCloseKey(hkey);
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

fn detect_silent_windows_switch_chord() -> SwitchChord {
    let mut raw = read_toggle_hotkey_value("Language Hotkey")
        .or_else(|| read_toggle_hotkey_value("Hotkey"));
    if !matches!(raw.as_deref(), Some("1") | Some("2")) {
        ensure_silent_language_hotkey();
        raw = read_toggle_hotkey_value("Language Hotkey")
            .or_else(|| read_toggle_hotkey_value("Hotkey"));
    }
    parse_toggle_language_hotkey(raw.as_deref())
}

/// Build balanced `SendInput` events for the requested Windows language-switch chord.
/// `LeftAltShift` and `LeftCtrlShift` use `KEYEVENTF_SCANCODE` (`wVk = 0`) so `win32k` processes
/// them through the exact hardware scan-code `gfsLangToggle` path (switching silently with ZERO
/// `Shell_InputSwitchTopLevelWindow` popup); `WinSpace` uses `VK_LWIN` + `VK_SPACE` as fallback.
fn build_switch_chord_inputs(chord: SwitchChord) -> [INPUT; 4] {
    let make_vk = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| -> INPUT {
        let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };
    let make_scan = |vk: VIRTUAL_KEY, extra_flags: KEYBD_EVENT_FLAGS| -> INPUT {
        let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: scan,
                    dwFlags: KEYEVENTF_SCANCODE | extra_flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };
    match chord {
        SwitchChord::LeftAltShift => [
            make_scan(VK_LMENU, KEYBD_EVENT_FLAGS(0)),
            make_scan(VK_LSHIFT, KEYBD_EVENT_FLAGS(0)),
            make_scan(VK_LSHIFT, KEYEVENTF_KEYUP),
            make_scan(VK_LMENU, KEYEVENTF_KEYUP),
        ],
        SwitchChord::LeftCtrlShift => [
            make_scan(VK_LCONTROL, KEYBD_EVENT_FLAGS(0)),
            make_scan(VK_LSHIFT, KEYBD_EVENT_FLAGS(0)),
            make_scan(VK_LSHIFT, KEYEVENTF_KEYUP),
            make_scan(VK_LCONTROL, KEYEVENTF_KEYUP),
        ],
        SwitchChord::WinSpace => [
            make_vk(VK_LWIN, KEYEVENTF_EXTENDEDKEY),
            make_vk(VK_SPACE, KEYBD_EVENT_FLAGS(0)),
            make_vk(VK_SPACE, KEYEVENTF_KEYUP),
            make_vk(VK_LWIN, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
        ],
    }
}

#[cfg(test)]
fn build_win_space_inputs() -> [INPUT; 4] {
    build_switch_chord_inputs(SwitchChord::WinSpace)
}

/// Check whether the user is currently holding any modifier key (`Ctrl`/`Alt`/`Shift`/`Win`)
/// so synthetic switch chords never collide with an in-progress user chord.
fn are_modifier_keys_held() -> bool {
    unsafe {
        [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            .any(|vk| (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0)
    }
}

/// Saved state of one cloaked `Shell_InputSwitchTopLevelWindow` so it can be restored exactly.
#[derive(Debug, Clone, Copy)]
struct CloakedSwitcher {
    hwnd_raw: isize,
    orig_exstyle: isize,
    added_layered: bool,
    /// `(color key, alpha, flags)` if the window was already layered via `SetLayeredWindowAttributes`.
    orig_attrs: Option<(u32, u8, u32)>,
    /// Original window rect `(x, y)` if we moved it off-screen.
    moved_from: Option<(i32, i32)>,
}

static SWITCHER_SUPPRESS_ACTIVE: AtomicBool = AtomicBool::new(false);
static SWITCHER_UNCLOAK_EXTENSIONS: AtomicU32 = AtomicU32::new(0);
static SWITCHER_HOOK: AtomicIsize = AtomicIsize::new(0);
static SWITCHER_CLOAKED: Mutex<Vec<CloakedSwitcher>> = Mutex::new(Vec::new());

/// Make the Windows input-switcher popup fully transparent (layered alpha 0) for the duration of
/// a tray-driven switch. The window keeps its internal state (InputSwitch still hides it itself);
/// only its pixels are suppressed, so no flash reaches the screen.
fn cloak_switcher_window(h: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetLayeredWindowAttributes, GetWindowLongPtrW, LAYERED_WINDOW_ATTRIBUTES_FLAGS,
        SetWindowLongPtrW,
    };
    if h.0.is_null() || unsafe { !IsWindow(Some(h)).as_bool() } {
        return;
    }
    let Ok(mut list) = SWITCHER_CLOAKED.lock() else {
        return;
    };
    if list.iter().any(|c| c.hwnd_raw == h.0 as isize) {
        return;
    }
    let orig_exstyle = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) };
    let had_layered = (orig_exstyle as u32 & WS_EX_LAYERED.0) != 0;
    let mut orig_attrs = None;
    if had_layered {
        let mut key = COLORREF(0);
        let mut alpha = 0u8;
        let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
        if unsafe {
            GetLayeredWindowAttributes(h, Some(&mut key), Some(&mut alpha), Some(&mut flags))
        }
        .is_ok()
        {
            orig_attrs = Some((key.0, alpha, flags.0));
        } else {
            // Already layered via UpdateLayeredWindow / DirectComposition: do NOT call
            // SetLayeredWindowAttributes (which would clobber per-pixel alpha with no way to
            // restore the original surface). Use reversible off-screen placement instead.
            list.push(CloakedSwitcher {
                hwnd_raw: h.0 as isize,
                orig_exstyle,
                added_layered: false,
                orig_attrs: None,
                moved_from: None,
            });
            drop(list);
            move_switcher_offscreen(h);
            return;
        }
    } else {
        unsafe {
            SetWindowLongPtrW(h, GWL_EXSTYLE, orig_exstyle | WS_EX_LAYERED.0 as isize);
        }
    }
    let ok = unsafe { SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA) }.is_ok();
    if !ok {
        if !had_layered {
            unsafe {
                SetWindowLongPtrW(h, GWL_EXSTYLE, orig_exstyle);
            }
        }
        // Per-pixel (UpdateLayeredWindow) surface: fall back to off-screen placement only.
        list.push(CloakedSwitcher {
            hwnd_raw: h.0 as isize,
            orig_exstyle,
            added_layered: false,
            orig_attrs: None,
            moved_from: None,
        });
        drop(list);
        move_switcher_offscreen(h);
        return;
    }
    list.push(CloakedSwitcher {
        hwnd_raw: h.0 as isize,
        orig_exstyle,
        added_layered: !had_layered,
        orig_attrs,
        moved_from: None,
    });
}

/// Secondary guard: park the popup off-screen (position restored on uncloak).
fn move_switcher_offscreen(h: HWND) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    };
    let Ok(mut list) = SWITCHER_CLOAKED.lock() else {
        return;
    };
    let Some(entry) = list.iter_mut().find(|c| c.hwnd_raw == h.0 as isize) else {
        return;
    };
    if entry.moved_from.is_some() {
        return;
    }
    let mut rc = RECT::default();
    if unsafe { GetWindowRect(h, &mut rc) }.is_err() {
        return;
    }
    if rc.left <= -30000 {
        return;
    }
    entry.moved_from = Some((rc.left, rc.top));
    unsafe {
        let _ = SetWindowPos(
            h,
            None,
            -32000,
            -32000,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

fn find_switcher_windows() -> Vec<HWND> {
    let cls = to_wide_null(INPUT_SWITCHER_POPUP_CLASS);
    let mut out = Vec::new();
    let mut after: Option<HWND> = None;
    for _ in 0..8 {
        let next = unsafe { FindWindowExW(None, after, PCWSTR(cls.as_ptr()), PCWSTR::null()) };
        match next {
            Ok(h) if !h.0.is_null() => {
                out.push(h);
                after = Some(h);
            }
            _ => break,
        }
    }
    out
}

unsafe extern "system" fn switcher_win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    use windows::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW};
    if !SWITCHER_SUPPRESS_ACTIVE.load(Ordering::SeqCst) || id_object != 0 || hwnd.0.is_null() {
        return;
    }
    if event != EVENT_OBJECT_CREATE && event != EVENT_OBJECT_SHOW {
        return;
    }
    if get_window_class_name(hwnd) != INPUT_SWITCHER_POPUP_CLASS {
        return;
    }
    cloak_switcher_window(hwnd);
    if event == EVENT_OBJECT_SHOW {
        move_switcher_offscreen(hwnd);
    }
}

/// Arm popup suppression right before a synthetic switch chord is sent from the tray thread.
fn arm_switcher_suppression(timer_hwnd: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW};
    SWITCHER_SUPPRESS_ACTIVE.store(true, Ordering::SeqCst);
    SWITCHER_UNCLOAK_EXTENSIONS.store(0, Ordering::SeqCst);
    if SWITCHER_HOOK.load(Ordering::SeqCst) == 0 {
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_CREATE,
                EVENT_OBJECT_SHOW,
                None,
                Some(switcher_win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        SWITCHER_HOOK.store(hook.0 as isize, Ordering::SeqCst);
    }
    for h in find_switcher_windows() {
        cloak_switcher_window(h);
    }
    unsafe {
        let _ = SetTimer(Some(timer_hwnd), TIMER_SWITCHER_UNCLOAK, SWITCHER_SUPPRESS_MS, None);
    }
}

/// Restore every cloaked popup. Without `force`, waits (returns `false`) while any is still visible
/// so restoring alpha never reveals a popup mid-animation.
fn release_switcher_suppression(force: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, IsWindowVisible, LAYERED_WINDOW_ATTRIBUTES_FLAGS, SWP_ASYNCWINDOWPOS,
        SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    };
    let Ok(mut list) = SWITCHER_CLOAKED.lock() else {
        return true;
    };
    if !force
        && list.iter().any(|c| {
            let h = HWND(c.hwnd_raw as *mut _);
            unsafe { IsWindow(Some(h)).as_bool() && IsWindowVisible(h).as_bool() }
        })
    {
        return false;
    }
    SWITCHER_SUPPRESS_ACTIVE.store(false, Ordering::SeqCst);
    let hook_raw = SWITCHER_HOOK.swap(0, Ordering::SeqCst);
    if hook_raw != 0 {
        unsafe {
            let _ = UnhookWinEvent(HWINEVENTHOOK(hook_raw as *mut _));
        }
    }
    for c in list.drain(..) {
        let h = HWND(c.hwnd_raw as *mut _);
        if unsafe { !IsWindow(Some(h)).as_bool() } {
            continue;
        }
        unsafe {
            if let Some((x, y)) = c.moved_from {
                let _ = SetWindowPos(
                    h,
                    None,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
            if c.added_layered {
                SetWindowLongPtrW(h, GWL_EXSTYLE, c.orig_exstyle);
            } else if let Some((key, alpha, flags)) = c.orig_attrs {
                let _ = SetLayeredWindowAttributes(
                    h,
                    COLORREF(key),
                    alpha,
                    LAYERED_WINDOW_ATTRIBUTES_FLAGS(flags),
                );
            }
        }
    }
    true
}

/// Native Windows 10/11 system input switcher (`Left Alt + Shift` / `Left Ctrl + Shift` silent
/// chord by default, or `Win + Space` fallback), executed on a short background thread so
/// `InputSwitch.dll` atomically switches `ctfmon.exe`, the active TSF TIP, the foreground app,
/// AND repaints the taskbar `VIE`/`ENG` indicator immediately in one shot.
fn send_switch_chord_async_ex(
    chord: SwitchChord,
    pre_delay_ms: u64,
    notify_hwnd: Option<HWND>,
) -> bool {
    if are_modifier_keys_held() {
        return false;
    }
    if WIN_SPACE_IN_FLIGHT
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return false;
    }
    WIN_SPACE_CANCELLED.store(false, Ordering::SeqCst);
    if let Some(h) = notify_hwnd {
        // Cloak Shell_InputSwitchTopLevelWindow BEFORE any key reaches InputSwitch.dll.
        arm_switcher_suppression(h);
    }
    let notify_raw = notify_hwnd.map(|h| h.0 as isize).unwrap_or(0);
    if thread::Builder::new()
        .name("ultikey-lang-switch".to_string())
        .spawn(move || {
            struct InFlightGuard {
                notify_raw: isize,
            }
            impl Drop for InFlightGuard {
                fn drop(&mut self) {
                    WIN_SPACE_IN_FLIGHT.store(false, Ordering::SeqCst);
                    if self.notify_raw != 0 {
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(self.notify_raw as *mut _)),
                                WM_TRAY_WIN_SPACE_DONE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            }
            let _guard = InFlightGuard { notify_raw };
            if pre_delay_ms > 0 {
                thread::sleep(std::time::Duration::from_millis(pre_delay_ms));
            }
            if WIN_SPACE_CANCELLED.load(Ordering::SeqCst) {
                return;
            }
            unsafe {
                // Re-check inside worker in case a modifier was pressed during settle/startup
                if are_modifier_keys_held() {
                    return;
                }
                let seq = build_switch_chord_inputs(chord);
                let sz = std::mem::size_of::<INPUT>() as i32;

                if chord == SwitchChord::WinSpace {
                    // Single atomic batch keeps VK_LWIN hold at 0ms so InputSwitch's _OnHotkey
                    // sees VK_LWIN already released and calls UnhookModalAndHide immediately.
                    let _ = SendInput(&seq, sz);
                } else {
                    let _ = SendInput(&seq[0..1], sz);
                    thread::sleep(std::time::Duration::from_millis(8));
                    let _ = SendInput(&seq[1..2], sz);
                    thread::sleep(std::time::Duration::from_millis(10));
                    let _ = SendInput(&seq[2..3], sz);
                    thread::sleep(std::time::Duration::from_millis(8));
                    let _ = SendInput(&seq[3..4], sz);
                }
            }
        })
        .is_err()
    {
        WIN_SPACE_IN_FLIGHT.store(false, Ordering::SeqCst);
        if let Some(h) = notify_hwnd {
            unsafe {
                let _ = KillTimer(Some(h), TIMER_SWITCHER_UNCLOAK);
            }
            let _ = release_switcher_suppression(true);
        }
        return false;
    }
    true
}

#[cfg(test)]
fn send_win_space_async_ex(pre_delay_ms: u64, notify_hwnd: Option<HWND>) -> bool {
    send_switch_chord_async_ex(SwitchChord::WinSpace, pre_delay_ms, notify_hwnd)
}

#[cfg(test)]
fn send_win_space_async() -> bool {
    send_win_space_async_ex(0, None)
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
            // Best-effort restore foreground for non-elevated apps so Win+Space applies cleanly
            // without UIPI blocking SendInput on Administrator windows.
            if let Some(lh) = last_hwnd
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
            focus_hwnd: HWND::default(),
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

    #[test]
    fn decode_tray_ve_lparam_handles_legacy_and_pid_encoded_formats() {
        assert_eq!(decode_tray_ve_lparam(0), (false, 0));
        assert_eq!(decode_tray_ve_lparam(1), (true, 0));

        let pid: u32 = 18700;
        let encoded_focus = (pid as usize) << 1;
        let encoded_toggle = ((pid as usize) << 1) | 1;
        assert_eq!(decode_tray_ve_lparam(encoded_focus), (false, pid));
        assert_eq!(decode_tray_ve_lparam(encoded_toggle), (true, pid));
    }

    #[test]
    fn win_space_inputs_carry_hardware_scan_codes_and_balanced_keyups() {
        let seq = build_win_space_inputs();
        assert_eq!(seq.len(), 4);
        unsafe {
            assert_eq!(seq[0].Anonymous.ki.wVk, VK_LWIN);
            assert!((seq[0].Anonymous.ki.dwFlags.0 & KEYEVENTF_EXTENDEDKEY.0) != 0);
            assert!((seq[0].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) == 0);
            assert!(seq[0].Anonymous.ki.wScan != 0, "LWin must carry scan code");

            assert_eq!(seq[1].Anonymous.ki.wVk, VK_SPACE);
            assert!((seq[1].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) == 0);
            assert!(seq[1].Anonymous.ki.wScan != 0, "Space must carry scan code");

            assert_eq!(seq[2].Anonymous.ki.wVk, VK_SPACE);
            assert!((seq[2].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);

            assert_eq!(seq[3].Anonymous.ki.wVk, VK_LWIN);
            assert!((seq[3].Anonymous.ki.dwFlags.0 & KEYEVENTF_EXTENDEDKEY.0) != 0);
            assert!((seq[3].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);
        }
    }

    #[test]
    fn per_app_disable_clears_when_foreground_pid_changes() {
        ACTIVE_HKL_IS_VI.store(true, Ordering::SeqCst);
        ACTIVE_VE_IS_VI.store(false, Ordering::SeqCst);
        PER_APP_DISABLED_PID.store(4242, Ordering::SeqCst);

        // Same PID keeps per-app disable intact
        assert!(!clear_per_app_disable_if_pid_changed(4242));
        assert_eq!(PER_APP_DISABLED_PID.load(Ordering::SeqCst), 4242);
        assert!(!ACTIVE_VE_IS_VI.load(Ordering::SeqCst));

        // Leaving code.exe (4242) for explorer/chrome (9999) clears stale Blue E immediately
        assert!(clear_per_app_disable_if_pid_changed(9999));
        assert_eq!(PER_APP_DISABLED_PID.load(Ordering::SeqCst), 0);
        assert!(ACTIVE_VE_IS_VI.load(Ordering::SeqCst));
    }

    #[test]
    fn per_app_english_override_writes_app_state_true_on_tray_enable() {
        let tmp_states = std::env::temp_dir().join(format!(
            "ultikey_tray_app_states_test_{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&tmp_states);

        let cfg = AppConfig {
            smart_app_switch: true,
            remember_app_state: true,
            english_apps: vec!["code.exe".to_string(), "windowsterminal.exe".to_string()],
            ..Default::default()
        };

        // Clicking tray E -> V while focused on code.exe persists true and returns previous None
        assert_eq!(
            unlock_per_app_vietnamese_if_needed(&cfg, "code.exe", &tmp_states),
            Some(None)
        );
        assert_eq!(get_app_state(&tmp_states, "code.exe"), Some(true));

        // Double-click revert removes the freshly created entry cleanly
        restore_app_state_entry(&tmp_states, "code.exe", None);
        assert_eq!(get_app_state(&tmp_states, "code.exe"), None);

        // Normal app without prior false state doesn't needlessly create an entry
        PER_APP_DISABLED_PID.store(0, Ordering::SeqCst);
        assert_eq!(
            unlock_per_app_vietnamese_if_needed(&cfg, "notepad.exe", &tmp_states),
            None
        );
        assert_eq!(get_app_state(&tmp_states, "notepad.exe"), None);

        // Normal app previously toggled off via Ctrl+Shift+Z DOES get unlocked to true, and
        // double-click revert restores its prior Some(false) state cleanly
        set_app_state(&tmp_states, "notepad.exe", false).unwrap();
        assert_eq!(
            unlock_per_app_vietnamese_if_needed(&cfg, "notepad.exe", &tmp_states),
            Some(Some(false))
        );
        assert_eq!(get_app_state(&tmp_states, "notepad.exe"), Some(true));
        restore_app_state_entry(&tmp_states, "notepad.exe", Some(false));
        assert_eq!(get_app_state(&tmp_states, "notepad.exe"), Some(false));

        let _ = std::fs::remove_file(&tmp_states);
    }

    #[test]
    fn should_accept_tray_ve_state_filters_self_stale_and_pending_notifications() {
        let my_pid = 18700;
        let code_pid = 5000;
        let notepad_pid = 6000;

        // Mid-transition non-user-toggled bounces are rejected; explicit Ctrl+Shift+Z is accepted
        assert!(!should_accept_tray_ve_state(false, code_pid, my_pid, code_pid, false, 0));
        assert!(should_accept_tray_ve_state(true, code_pid, my_pid, code_pid, false, 0));

        // Self-notification from UltiKey.exe's own TrayTsfSession/focus_hwnd is rejected unless
        // UltiKey's Settings GUI window is actually foreground
        assert!(!should_accept_tray_ve_state(false, my_pid, my_pid, notepad_pid, false, -1));
        assert!(!should_accept_tray_ve_state(false, my_pid, my_pid, 0, false, -1));
        assert!(should_accept_tray_ve_state(false, my_pid, my_pid, my_pid, true, -1));

        // Late async notification from a background app (code.exe) after focus moved to notepad.exe is rejected
        assert!(!should_accept_tray_ve_state(false, code_pid, my_pid, notepad_pid, false, -1));

        // Matching foreground app notification is accepted
        assert!(should_accept_tray_ve_state(false, code_pid, my_pid, code_pid, false, -1));
        // Legacy 0-PID notifications remain backwards-compatible when idle
        assert!(should_accept_tray_ve_state(false, 0, my_pid, notepad_pid, false, -1));
    }

    #[test]
    fn bare_desktop_class_separation_and_win_space_guard() {
        assert!(is_bare_desktop_class("Progman"));
        assert!(is_bare_desktop_class("WorkerW"));
        assert!(!is_bare_desktop_class("ApplicationFrameWindow"));
        assert!(is_desktop_wallpaper_class("ApplicationFrameWindow"));
        assert!(!is_desktop_wallpaper_class("CASCADIA_HOSTING_WINDOW_CLASS"));

        // Verify WIN_SPACE_IN_FLIGHT blocks concurrent overlap cleanly
        WIN_SPACE_IN_FLIGHT.store(true, Ordering::SeqCst);
        assert!(!send_win_space_async());
        WIN_SPACE_IN_FLIGHT.store(false, Ordering::SeqCst);
    }

    #[test]
    fn focus_helper_window_creates_invisible_layered_toolwindow_and_destroys_cleanly() {
        unsafe {
            let hmod = GetModuleHandleW(None).unwrap();
            let hinst: HINSTANCE = hmod.into();
            let hwnd = create_focus_helper_window(hinst)
                .expect("focus helper window must be created");
            assert!(IsWindow(Some(hwnd)).as_bool());
            assert_eq!(get_window_class_name(hwnd), FOCUS_HELPER_CLASS);
            assert!(is_tray_or_switcher_class(&get_window_class_name(hwnd)));
            assert!(get_window_process_exe_lower(hwnd).is_some());
            assert!(DestroyWindow(hwnd).is_ok());
        }
    }

    #[test]
    fn tsf_session_enumerates_ultikey_tip_advises_sink_and_switches_profiles_cleanly() {
        use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, TranslateMessage};

        let hkls = list_installed_hkls();
        let (Some(hkl_en), Some(hkl_vi)) =
            (pick_target_hkl(&hkls, false), pick_target_hkl(&hkls, true))
        else {
            return;
        };

        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let need_uninit = hr.is_ok();

            let cls = to_wide_null("UltiKeyTsfSessionUnitTestClass");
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
            .expect("TSF test window must be created");

            let session = TrayTsfSession::init(hwnd)
                .expect("TrayTsfSession must initialize on STA thread");
            assert_ne!(
                session.sink_cookie, TF_INVALID_COOKIE,
                "ITfInputProcessorProfileActivationSink must advise on ITfThreadMgr"
            );

            // Pump Cicero's async startup messages (takes ~15-25ms on Windows 10) until TSF
            // finishes loading registered TIP profiles for this thread.
            let mut msg = MSG::default();
            let mut vi_prof = session.select_profile(true, Some(hkl_vi));
            for _ in 0..25 {
                if vi_prof
                    .as_ref()
                    .is_some_and(|p| p.clsid == CLSID_ULTIKEY_TEXT_SERVICE)
                {
                    break;
                }
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                thread::sleep(std::time::Duration::from_millis(10));
                vi_prof = session.select_profile(true, Some(hkl_vi));
            }

            let mut orig_prof = TF_INPUTPROCESSORPROFILE::default();
            let has_orig = session
                .profile_mgr
                .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut orig_prof)
                .is_ok();

            let vi_prof = vi_prof.expect("Vietnamese profile must be enumerated");
            assert_eq!(vi_prof.langid, LANGID_VIETNAMESE);
            // If UltiKey COM CLSID is registered on this machine, select_profile MUST return the
            // real TSF TIP (type=1), never the legacy HKL (type=2).
            let ultikey_registered =
                std::path::Path::new(r"C:\Program Files\UltiKey\ultikey_tsf.dll").exists();
            if ultikey_registered {
                assert_eq!(vi_prof.dwProfileType, TF_PROFILETYPE_INPUTPROCESSOR);
                assert_eq!(vi_prof.clsid, CLSID_ULTIKEY_TEXT_SERVICE);
                assert_eq!(vi_prof.guidProfile, GUID_ULTIKEY_PROFILE);
            }

            let en_prof = session
                .select_profile(false, Some(hkl_en))
                .expect("English profile must be enumerated");
            assert_eq!(en_prof.langid, hkl_langid(hkl_en));
            assert_eq!(en_prof.dwProfileType, TF_PROFILETYPE_KEYBOARDLAYOUT);

            // Drain any queued messages before verifying sink suppression during self-activate
            while PeekMessageW(&mut msg, Some(hwnd), 0, 0, PM_REMOVE).as_bool() {}

            // Switch to ENG via session.activate_profile (IN_SELF_ACTIVATE=true must suppress sink)
            assert!(session.activate_profile(false, Some(hkl_en)));
            let mut active = TF_INPUTPROCESSORPROFILE::default();
            session
                .profile_mgr
                .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut active)
                .expect("GetActiveProfile after ENG switch");
            assert_eq!(active.langid, hkl_langid(hkl_en));
            assert_eq!(active.dwProfileType, TF_PROFILETYPE_KEYBOARDLAYOUT);

            let mut saw_self_sink_msg = false;
            while PeekMessageW(&mut msg, Some(hwnd), WM_TRAY_TSF_PROFILE_CHANGED, WM_TRAY_TSF_PROFILE_CHANGED, PM_REMOVE).as_bool() {
                saw_self_sink_msg = true;
            }
            assert!(
                !saw_self_sink_msg,
                "IN_SELF_ACTIVATE must suppress self-triggered WM_TRAY_TSF_PROFILE_CHANGED"
            );

            // External profile activation (IN_SELF_ACTIVATE=false) MUST fire TrayProfileSink!
            let flags_vi = if vi_prof.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE
            } else {
                TF_IPPMF_FORSESSION
            };
            session
                .profile_mgr
                .ActivateProfile(
                    vi_prof.dwProfileType,
                    vi_prof.langid,
                    &vi_prof.clsid,
                    &vi_prof.guidProfile,
                    vi_prof.hkl,
                    flags_vi,
                )
                .expect("External ActivateProfile to VIE must succeed");
            let mut active_vi = TF_INPUTPROCESSORPROFILE::default();
            session
                .profile_mgr
                .GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut active_vi)
                .expect("GetActiveProfile after VIE switch");
            assert_eq!(active_vi.langid, LANGID_VIETNAMESE);
            if ultikey_registered {
                assert_eq!(active_vi.dwProfileType, TF_PROFILETYPE_INPUTPROCESSOR);
                assert_eq!(active_vi.clsid, CLSID_ULTIKEY_TEXT_SERVICE);
            }

            let mut saw_ext_vi_msg = false;
            while PeekMessageW(&mut msg, Some(hwnd), WM_TRAY_TSF_PROFILE_CHANGED, WM_TRAY_TSF_PROFILE_CHANGED, PM_REMOVE).as_bool() {
                if msg.wParam.0 == 1 {
                    saw_ext_vi_msg = true;
                }
            }
            assert!(
                saw_ext_vi_msg,
                "TrayProfileSink must post WM_TRAY_TSF_PROFILE_CHANGED(1) on external VIE switch"
            );

            // Restore original profile cleanly
            if has_orig {
                let flags = if orig_prof.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR {
                    TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE
                } else {
                    TF_IPPMF_FORSESSION
                };
                let _ = session.profile_mgr.ActivateProfile(
                    orig_prof.dwProfileType,
                    orig_prof.langid,
                    &orig_prof.clsid,
                    &orig_prof.guidProfile,
                    orig_prof.hkl,
                    flags,
                );
            }
            session.shutdown();
            let _ = DestroyWindow(hwnd);
            if need_uninit {
                CoUninitialize();
            }
        }
    }

    #[test]
    fn verify_restore_foreground_policy_protects_settings_window_and_dblclk_revert() {
        // Double-click revert (`allow_restore_fg = false`) must NEVER steal focus back to the
        // previous desktop app, regardless of whether Settings is already foreground or opening.
        assert!(!should_restore_foreground_on_verify(false, false, false));
        assert!(!should_restore_foreground_on_verify(false, true, false));
        assert!(!should_restore_foreground_on_verify(false, false, true));
        assert!(!should_restore_foreground_on_verify(false, true, true));

        // Even on a normal single-click (`allow_restore_fg = true`), if Settings is now foreground
        // and the saved target is a different window, do NOT bury Settings.
        assert!(!should_restore_foreground_on_verify(true, true, false));
        // If Settings itself is the target or Settings is not foreground, restore is allowed.
        assert!(should_restore_foreground_on_verify(true, true, true));
        assert!(should_restore_foreground_on_verify(true, false, false));
        assert!(should_restore_foreground_on_verify(true, false, true));

        // End-to-end step check: double-click revert must NOT invoke `restore_fg` before Win+Space.
        let mut restored = false;
        let mut sent = false;
        let outcome = step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: Some(false),
                shell_tray_is_vi: None,
                allow_restore_fg: false,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || restored = true,
            || {
                sent = true;
                true
            },
            || Some(false),
        );
        assert!(!restored, "double-click revert must not call SetForegroundWindow");
        assert!(sent, "Win+Space fallback must still be dispatched");
        assert_eq!(
            outcome,
            VerifySwitchOutcome::DispatchedWait {
                delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS
            }
        );

        // Normal single-click with another desktop app DOES restore foreground before Win+Space.
        let mut restored_single = false;
        let outcome_single = step_pending_windows_switch(
            VerifySwitchInput {
                pending: 0,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: Some(true),
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || restored_single = true,
            || true,
            || Some(true),
        );
        assert!(restored_single);
        assert_eq!(
            outcome_single,
            VerifySwitchOutcome::DispatchedWait {
                delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS
            }
        );
    }

    #[test]
    fn tsf_profile_change_requires_external_confirmation_before_canceling_verify_timer() {
        // Idle (no pending switch): apply external profile notifications immediately.
        assert_eq!(
            evaluate_tsf_profile_change(-1, true, None),
            PendingTsfProfileAction::ApplyExternal
        );
        assert_eq!(
            evaluate_tsf_profile_change(-1, false, Some(true)),
            PendingTsfProfileAction::ApplyExternal
        );

        // Pending switch with `external_is_vi == None`: MUST keep waiting (never cancel timer
        // without external confirmation).
        assert_eq!(
            evaluate_tsf_profile_change(1, true, None),
            PendingTsfProfileAction::KeepWaiting
        );
        assert_eq!(
            evaluate_tsf_profile_change(0, false, None),
            PendingTsfProfileAction::KeepWaiting
        );

        // Pending switch with mismatched external or reported side: keep waiting.
        assert_eq!(
            evaluate_tsf_profile_change(1, true, Some(false)),
            PendingTsfProfileAction::KeepWaiting
        );
        assert_eq!(
            evaluate_tsf_profile_change(1, false, Some(true)),
            PendingTsfProfileAction::KeepWaiting
        );
        assert_eq!(
            evaluate_tsf_profile_change(0, false, Some(true)),
            PendingTsfProfileAction::KeepWaiting
        );
        assert_eq!(
            evaluate_tsf_profile_change(0, true, Some(false)),
            PendingTsfProfileAction::KeepWaiting
        );

        // Pending switch confirmed by matching external HKL (`Some(want_vi)`): cancel timer.
        assert_eq!(
            evaluate_tsf_profile_change(1, true, Some(true)),
            PendingTsfProfileAction::ConfirmPending
        );
        assert_eq!(
            evaluate_tsf_profile_change(0, false, Some(false)),
            PendingTsfProfileAction::ConfirmPending
        );
    }

    #[test]
    fn verify_switch_defers_without_consuming_attempt_when_win_space_in_flight() {
        // Case 1: `WIN_SPACE_IN_FLIGHT` is already true -> defer 100ms without calling restore_fg
        // or send_win_space, even when `external_is_vi` is None.
        let mut restored = false;
        let mut send_called = false;
        let busy_none = step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 1,
                external_is_vi: None,
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: true,
            },
            || restored = true,
            || {
                send_called = true;
                true
            },
            || None,
        );
        assert!(!restored);
        assert!(!send_called);
        assert_eq!(
            busy_none,
            VerifySwitchOutcome::DeferredBusy {
                delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS
            }
        );

        // Case 2: Race where `send_win_space_async()` returns `false` while `external_is_vi.is_none()`
        // -> must still return `DeferredBusy { delay_ms: 100 }` instead of settling optimistically.
        let race_none = step_pending_windows_switch(
            VerifySwitchInput {
                pending: 0,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: None,
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || false,
            || None,
        );
        assert_eq!(
            race_none,
            VerifySwitchOutcome::DeferredBusy {
                delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS
            }
        );

        // Case 3: Race where `send_win_space_async()` returns `false` with `external_is_vi.is_some()`
        // -> must defer 100ms (not wait 350ms or consume an attempt).
        let race_some = step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: Some(false),
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || false,
            || Some(false),
        );
        assert_eq!(
            race_some,
            VerifySwitchOutcome::DeferredBusy {
                delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS
            }
        );

        // Case 4: Once in-flight tap finishes, retry at `attempt = 0` succeeds cleanly.
        let retry_ok = step_pending_windows_switch(
            VerifySwitchInput {
                pending: 0,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 1,
                external_is_vi: None,
                shell_tray_is_vi: None,
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || true,
            || None,
        );
        assert_eq!(
            retry_ok,
            VerifySwitchOutcome::DispatchedOptimistic { want_vi: false }
        );

        // Case 5: Shell_TrayWnd confirms switch when external_is_vi is None -> Confirmed without Win+Space.
        let mut send_on_confirm = false;
        let confirmed = step_pending_windows_switch(
            VerifySwitchInput {
                pending: 1,
                attempt: 0,
                busy_defers: 0,
                max_cfg: 2,
                external_is_vi: None,
                shell_tray_is_vi: Some(true),
                allow_restore_fg: true,
                gui_is_fg: false,
                target_is_gui: false,
                win_space_busy: false,
            },
            || {},
            || {
                send_on_confirm = true;
                true
            },
            || None,
        );
        assert!(!send_on_confirm);
        assert_eq!(confirmed, VerifySwitchOutcome::Confirmed { want_vi: true });

        // Case 6: Exhausted attempts reconcile with observed -> session -> want_vi.
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: 1,
                    attempt: 2,
                    busy_defers: 0,
                    max_cfg: 2,
                    external_is_vi: Some(false),
                    shell_tray_is_vi: None,
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: false,
                },
                || {},
                || true,
                || Some(true),
            ),
            VerifySwitchOutcome::Exhausted { real_vi: false }
        );
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: 1,
                    attempt: 1,
                    busy_defers: 0,
                    max_cfg: 4,
                    external_is_vi: None,
                    shell_tray_is_vi: None,
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: false,
                },
                || {},
                || true,
                || Some(false),
            ),
            VerifySwitchOutcome::Exhausted { real_vi: false }
        );
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: -1,
                    attempt: 0,
                    busy_defers: 0,
                    max_cfg: 2,
                    external_is_vi: None,
                    shell_tray_is_vi: None,
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: false,
                },
                || {},
                || true,
                || None,
            ),
            VerifySwitchOutcome::Idle
        );
    }

    #[test]
    fn verify_switch_caps_busy_defers_and_uses_shell_tray_oracle_for_multi_layout() {
        // Busy deferrals MUST cap at MAX_VERIFY_BUSY_DEFERS so TIMER_VERIFY_SWITCH never spins
        // forever and freezes HKL/TSF/VE synchronization.
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: 1,
                    attempt: 0,
                    busy_defers: MAX_VERIFY_BUSY_DEFERS - 1,
                    max_cfg: 2,
                    external_is_vi: Some(false),
                    shell_tray_is_vi: None,
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: true,
                },
                || {},
                || true,
                || Some(true),
            ),
            VerifySwitchOutcome::DeferredBusy {
                delay_ms: VERIFY_SWITCH_BUSY_RETRY_MS
            }
        );
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: 1,
                    attempt: 0,
                    busy_defers: MAX_VERIFY_BUSY_DEFERS,
                    max_cfg: 2,
                    external_is_vi: Some(false),
                    shell_tray_is_vi: None,
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: true,
                },
                || {},
                || true,
                || Some(true),
            ),
            VerifySwitchOutcome::Exhausted { real_vi: false }
        );
        // Same cap applies when `send_win_space` returns false repeatedly (e.g. spawn failure).
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: 0,
                    attempt: 0,
                    busy_defers: MAX_VERIFY_BUSY_DEFERS,
                    max_cfg: 2,
                    external_is_vi: None,
                    shell_tray_is_vi: Some(true),
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: false,
                },
                || {},
                || false,
                || Some(false),
            ),
            VerifySwitchOutcome::Exhausted { real_vi: true }
        );

        // 3+ layout bare-desktop case (`external_is_vi == None`, `shell_tray_is_vi == Some(false)`):
        // must use `shell_tray_is_vi` as a real verification oracle (`DispatchedWait` up to `max_cfg`)
        // instead of prematurely settling with `DispatchedOptimistic` after 1 Win+Space tap.
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: 1,
                    attempt: 0,
                    busy_defers: 0,
                    max_cfg: 2,
                    external_is_vi: None,
                    shell_tray_is_vi: Some(false),
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: false,
                },
                || {},
                || true,
                || Some(false),
            ),
            VerifySwitchOutcome::DispatchedWait {
                delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS
            }
        );
        // Second tap (`attempt = 1 < max_cfg = 2`) still dispatches and waits on Shell_TrayWnd.
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: 1,
                    attempt: 1,
                    busy_defers: 0,
                    max_cfg: 2,
                    external_is_vi: None,
                    shell_tray_is_vi: Some(false),
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: false,
                },
                || {},
                || true,
                || Some(false),
            ),
            VerifySwitchOutcome::DispatchedWait {
                delay_ms: VERIFY_SWITCH_WIN_SPACE_WAIT_MS
            }
        );
        // After `max_cfg = 2` attempts with Shell_TrayWnd still false, exhausts to real_vi = false.
        assert_eq!(
            step_pending_windows_switch(
                VerifySwitchInput {
                    pending: 1,
                    attempt: 2,
                    busy_defers: 0,
                    max_cfg: 2,
                    external_is_vi: None,
                    shell_tray_is_vi: Some(false),
                    allow_restore_fg: true,
                    gui_is_fg: false,
                    target_is_gui: false,
                    win_space_busy: false,
                },
                || {},
                || true,
                || Some(true),
            ),
            VerifySwitchOutcome::Exhausted { real_vi: false }
        );
    }

    #[test]
    fn windows_lang_sync_preserves_per_app_blue_e_and_focus_handoff_runs_before_hide() {
        use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;

        // Switching to VIE while current foreground app has per-app Blue E pause must NOT clobber VE.
        assert!(!should_sync_ve_to_windows_lang(true, true));
        // Switching to VIE on a normal app DOES sync VE to true.
        assert!(should_sync_ve_to_windows_lang(true, false));
        // Switching to ENG always syncs VE to false and clears per-app disable.
        assert!(should_sync_ve_to_windows_lang(false, true));
        assert!(should_sync_ve_to_windows_lang(false, false));

        // Verify `activate_tsf_profile_with_handoff` invokes its handoff closure WHILE `focus_hwnd`
        // is still visible (preserving Windows foreground lock for `show_gui_window`), and hides
        // `focus_hwnd` immediately afterward.
        unsafe {
            let hmod = GetModuleHandleW(None).unwrap();
            let hinst: HINSTANCE = hmod.into();
            let focus_hwnd =
                create_focus_helper_window(hinst).expect("focus helper window must be created");
            let (tx, _rx) = mpsc::channel();
            let st = ThreadLocalTray {
                hwnd: HWND::default(),
                focus_hwnd,
                app_icon: None,
                vi_icon: None,
                en_icon: None,
                shared_cfg: Arc::new(Mutex::new(AppConfig::default())),
                cfg_dirty: Arc::new(AtomicBool::new(false)),
                force_quit: Arc::new(AtomicBool::new(false)),
                cfg_path: std::env::temp_dir().join("ultikey_handoff_unused.json"),
                tx,
                egui_ctx: eframe::egui::Context::default(),
            };

            let mut visible_during_handoff = false;
            let _ = activate_tsf_profile_with_handoff(&st, true, None, || {
                visible_during_handoff = IsWindowVisible(focus_hwnd).as_bool();
            });
            let visible_after = IsWindowVisible(focus_hwnd).as_bool();
            let _ = DestroyWindow(focus_hwnd);

            assert!(
                visible_during_handoff,
                "handoff must run while focus_hwnd is still shown and owns foreground rights"
            );
            assert!(
                !visible_after,
                "focus_hwnd must be hidden after handoff completes"
            );
        }
    }

    #[test]
    fn elevation_check_and_win_space_cancel_guard_work_cleanly() {
        use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW};

        // Null HWND is never elevated
        assert!(!is_window_elevated(HWND::default()));

        unsafe {
            let hmod = GetModuleHandleW(None).unwrap();
            let hinst: HINSTANCE = hmod.into();
            let focus_hwnd =
                create_focus_helper_window(hinst).expect("focus helper window must be created");
            // Our own process window returns false (same integrity level)
            assert!(!is_window_elevated(focus_hwnd));

            // Launch send_win_space_async_ex with a 120ms settle delay and immediately cancel it
            // (simulating fast double-click): worker MUST abort before sending any keystrokes and
            // MUST post WM_TRAY_WIN_SPACE_DONE + release WIN_SPACE_IN_FLIGHT.
            if !are_modifier_keys_held() {
                assert!(send_win_space_async_ex(120, Some(focus_hwnd)));
                WIN_SPACE_CANCELLED.store(true, Ordering::SeqCst);

                let mut saw_done = false;
                let mut msg = MSG::default();
                for _ in 0..40 {
                    while PeekMessageW(
                        &mut msg,
                        Some(focus_hwnd),
                        WM_TRAY_WIN_SPACE_DONE,
                        WM_TRAY_WIN_SPACE_DONE,
                        PM_REMOVE,
                    )
                    .as_bool()
                    {
                        saw_done = true;
                    }
                    if saw_done && !WIN_SPACE_IN_FLIGHT.load(Ordering::SeqCst) {
                        break;
                    }
                    thread::sleep(std::time::Duration::from_millis(10));
                }
                assert!(saw_done, "WM_TRAY_WIN_SPACE_DONE must be posted on exit");
                assert!(
                    !WIN_SPACE_IN_FLIGHT.load(Ordering::SeqCst),
                    "WIN_SPACE_IN_FLIGHT must be cleared on cancel"
                );
            }
            let _ = DestroyWindow(focus_hwnd);
        }
    }

    #[test]
    fn silent_switch_chord_parser_and_scancodes_cover_all_windows_modes() {
        assert_eq!(parse_toggle_language_hotkey(None), SwitchChord::WinSpace);
        assert_eq!(parse_toggle_language_hotkey(Some("")), SwitchChord::WinSpace);
        assert_eq!(
            parse_toggle_language_hotkey(Some("1")),
            SwitchChord::LeftAltShift
        );
        assert_eq!(
            parse_toggle_language_hotkey(Some(" 2 ")),
            SwitchChord::LeftCtrlShift
        );
        assert_eq!(
            parse_toggle_language_hotkey(Some("3")),
            SwitchChord::WinSpace
        );

        let alt_shift = build_switch_chord_inputs(SwitchChord::LeftAltShift);
        let ctrl_shift = build_switch_chord_inputs(SwitchChord::LeftCtrlShift);
        unsafe {
            assert_eq!(alt_shift[0].Anonymous.ki.wVk, VIRTUAL_KEY(0));
            assert_eq!(alt_shift[0].Anonymous.ki.wScan, 0x38);
            assert!((alt_shift[0].Anonymous.ki.dwFlags.0 & KEYEVENTF_SCANCODE.0) != 0);
            assert_eq!(alt_shift[1].Anonymous.ki.wScan, 0x2A);
            assert!((alt_shift[1].Anonymous.ki.dwFlags.0 & KEYEVENTF_SCANCODE.0) != 0);
            assert_eq!(alt_shift[2].Anonymous.ki.wScan, 0x2A);
            assert!((alt_shift[2].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);
            assert_eq!(alt_shift[3].Anonymous.ki.wScan, 0x38);
            assert!((alt_shift[3].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);

            assert_eq!(ctrl_shift[0].Anonymous.ki.wVk, VIRTUAL_KEY(0));
            assert_eq!(ctrl_shift[0].Anonymous.ki.wScan, 0x1D);
            assert!((ctrl_shift[0].Anonymous.ki.dwFlags.0 & KEYEVENTF_SCANCODE.0) != 0);
            assert_eq!(ctrl_shift[1].Anonymous.ki.wScan, 0x2A);
            assert_eq!(ctrl_shift[2].Anonymous.ki.wScan, 0x2A);
            assert!((ctrl_shift[2].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);
            assert_eq!(ctrl_shift[3].Anonymous.ki.wScan, 0x1D);
            assert!((ctrl_shift[3].Anonymous.ki.dwFlags.0 & KEYEVENTF_KEYUP.0) != 0);
        }

        // ensure_silent_language_hotkey configures Language Hotkey to 1 (Left Alt+Shift)
        // so detect_silent_windows_switch_chord detects a silent chord out-of-the-box.
        ensure_silent_language_hotkey();
        let chord = detect_silent_windows_switch_chord();
        assert!(matches!(
            chord,
            SwitchChord::LeftAltShift | SwitchChord::LeftCtrlShift
        ));
    }

    #[test]
    fn app_hotkey_modifier_matching_covers_all_modes() {
        use ultikey_core::config::AppToggleHotkey;
        let alt_z = app_hotkey_mode_code(AppToggleHotkey::AltZ);
        let ctrl_alt_z = app_hotkey_mode_code(AppToggleHotkey::CtrlAltZ);
        let ctrl_shift_z = app_hotkey_mode_code(AppToggleHotkey::CtrlShiftZ);
        let off = app_hotkey_mode_code(AppToggleHotkey::Disabled);

        // (ctrl, alt, shift, win)
        assert!(app_hotkey_modifiers_match(alt_z, false, true, false, false));
        assert!(!app_hotkey_modifiers_match(alt_z, true, true, false, false));
        assert!(!app_hotkey_modifiers_match(alt_z, false, true, true, false));
        assert!(!app_hotkey_modifiers_match(alt_z, false, true, false, true));
        assert!(!app_hotkey_modifiers_match(alt_z, false, false, false, false));

        assert!(app_hotkey_modifiers_match(ctrl_alt_z, true, true, false, false));
        assert!(!app_hotkey_modifiers_match(ctrl_alt_z, false, true, false, false));

        assert!(app_hotkey_modifiers_match(ctrl_shift_z, true, false, true, false));
        assert!(!app_hotkey_modifiers_match(ctrl_shift_z, true, true, true, false));

        assert!(!app_hotkey_modifiers_match(off, false, true, false, false));

        // Verify keydown state machine: first press triggers, repeat swallows without double-trigger,
        // and a lost key-up self-heals on the next plain 'z' so normal typing is never eaten.
        let swallow_up = AtomicBool::new(false);
        assert_eq!(step_app_hotkey_keydown(true, &swallow_up, true), (true, true));
        assert_eq!(step_app_hotkey_keydown(true, &swallow_up, true), (true, false));
        // Simulate lost Z key-up -> user types plain 'z' (matches = false) -> must pass through & clear flag.
        assert_eq!(step_app_hotkey_keydown(false, &swallow_up, true), (false, false));
        assert!(!swallow_up.load(Ordering::SeqCst));
        // Next hotkey chord works immediately again.
        assert_eq!(step_app_hotkey_keydown(true, &swallow_up, true), (true, true));
    }
}
