// Rust | crates/ultikey-gui/src/tray.rs | Branded UltiKey Tray Launcher (left-click opens app, right-click quick settings)

use crate::clipboard;
use crate::icons::{load_embedded_tray_icon, render_ve_tray_icon};
use crate::tray_flyout::{self, FlyoutEvent, FlyoutNavTarget};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, HKL, HOT_KEY_MODIFIERS, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    RegisterHotKey, UnregisterHotKey, VK_F6, VK_F7, VK_F8, VK_F9,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr,
    TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_ENABLEPROFILE, TF_IPPMF_FORSESSION,
    TF_PROFILETYPE_INPUTPROCESSOR, TF_PROFILETYPE_KEYBOARDLAYOUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyWindow, DispatchMessageW, FindWindowW, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetMessageW, GetWindowThreadProcessId, HICON, IsIconic, KillTimer, MSG, MSGFLT_ALLOW,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SW_RESTORE, SW_SHOW,
    SetForegroundWindow, SetTimer, ShowWindow, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY,
    WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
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
            let _ = SetTimer(Some(hwnd), TIMER_VE_POLL, 200, None);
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

/// Switch the live Windows desktop session input language (`ENG` <-> `VIE - UltiKey`) natively
/// via `ITfInputProcessorProfileMgr::ActivateProfile(..., TF_IPPMF_FORSESSION)` so the Windows
/// taskbar `ENG`/`VIE` indicator and UltiKey's red `V` / blue `E` tray icon stay 100% unified.
fn switch_windows_input_profile(to_vietnamese: bool) -> bool {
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
            let flags = TF_IPPMF_FORSESSION
                | TF_IPPMF_ENABLEPROFILE
                | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;
            if to_vietnamese {
                mgr.ActivateProfile(
                    TF_PROFILETYPE_INPUTPROCESSOR,
                    LANGID_VIETNAMESE,
                    &CLSID_ULTIKEY_TEXT_SERVICE,
                    &GUID_ULTIKEY_PROFILE,
                    HKL(std::ptr::null_mut()),
                    flags,
                )
                .is_ok()
            } else {
                let zero = GUID::zeroed();
                mgr.ActivateProfile(
                    TF_PROFILETYPE_KEYBOARDLAYOUT,
                    LANGID_ENGLISH_US,
                    &zero,
                    &zero,
                    HKL(0x0409_0409usize as *mut _),
                    flags,
                )
                .is_ok()
            }
        })();
        if need_uninit {
            CoUninitialize();
        }
        ok
    }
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
            let mut prof = windows::Win32::UI::TextServices::TF_INPUTPROCESSORPROFILE::default();
            mgr.GetActiveProfile(
                &windows::Win32::UI::TextServices::GUID_TFCAT_TIP_KEYBOARD,
                &mut prof,
            )
            .ok()?;
            Some(prof.langid == LANGID_VIETNAMESE)
        })();
        if need_uninit {
            CoUninitialize();
        }
        res
    }
}

/// Detect whether the active foreground desktop window currently uses Windows Vietnamese layout (`0x042A`),
/// ignoring the taskbar (`Shell_TrayWnd`) and UltiKey's own flyout so clicking the tray never flickers.
fn poll_foreground_hkl(st: &ThreadLocalTray, refresh_icon: bool) {
    let fg = unsafe { GetForegroundWindow() };
    let mut is_vi_hkl = None;
    if !fg.0.is_null() {
        let mut cls_buf = [0u16; 64];
        let len = unsafe { GetClassNameW(fg, &mut cls_buf) } as usize;
        let cls = if len > 0 {
            String::from_utf16_lossy(&cls_buf[..len])
        } else {
            String::new()
        };
        if cls == "Shell_TrayWnd"
            || cls == "NotifyIconOverflowWindow"
            || cls == "TopLevelWindowForOverflowXamlIsland"
            || cls == "UltiKeyModernTrayFlyoutClass"
        {
            return;
        }
        // Desktop shell, UWP ApplicationFrameWindow, and Windows Terminal don't expose real TSF
        // language via GetKeyboardLayout(top_level_tid) -> query TSF session profile directly.
        let use_session_profile = cls == "Progman"
            || cls == "WorkerW"
            || cls == "ApplicationFrameWindow"
            || cls == "CASCADIA_HOSTING_WINDOW_CLASS";
        if use_session_profile {
            is_vi_hkl = is_session_profile_vietnamese();
        } else {
            let tid = unsafe { GetWindowThreadProcessId(fg, None) };
            if tid != 0 {
                let hkl = unsafe { GetKeyboardLayout(tid) };
                is_vi_hkl = Some(((hkl.0 as usize) & 0xFFFF) == (LANGID_VIETNAMESE as usize));
            }
        }
    }
    let Some(is_vi_hkl) = is_vi_hkl.or_else(is_session_profile_vietnamese) else {
        return;
    };
    let prev = ACTIVE_HKL_IS_VI.swap(is_vi_hkl, Ordering::SeqCst);
    if is_vi_hkl && !prev {
        // Switched back to VIE via Win+Space -> assume active unless TSF reports per-app E
        ACTIVE_VE_IS_VI.store(true, Ordering::SeqCst);
    }
    if refresh_icon {
        let global_enabled = st.shared_cfg.lock().map(|g| g.enabled).unwrap_or(true);
        let effective_vi = global_enabled && is_vi_hkl && ACTIVE_VE_IS_VI.load(Ordering::SeqCst);
        if effective_vi != LAST_SHOWN_IS_VI.load(Ordering::SeqCst) {
            apply_tray_icon(st, false);
        }
    }
}

/// Unified 1-click V <-> E toggle: switches Windows' actual session input language (`VIE` <-> `ENG`)
/// while keeping `cfg.enabled = true` so tray `V`/`E` and taskbar `VIE`/`ENG` never desync.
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

    if switch_windows_input_profile(want_vi) {
        ACTIVE_HKL_IS_VI.store(want_vi, Ordering::SeqCst);
        ACTIVE_VE_IS_VI.store(want_vi, Ordering::SeqCst);
    } else {
        // Fallback if TSF ActivateProfile is blocked: toggle config.enabled directly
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
}
