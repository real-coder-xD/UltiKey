// Rust | crates/ultikey-gui/src/tray/mod.rs | Branded UltiKey Tray Launcher (direct WH_KEYBOARD_LL V/E toggle, zero TSF / Win+Space)

use crate::clipboard;
use crate::hook_engine::{HookController, set_tray_notify_hwnd, spawn_hook_engine};
use crate::icons::{load_embedded_tray_icon, render_ve_tray_icon};
use crate::osd;
use crate::snip::{self, SnipOutcome};
use crate::tray_flyout::{self, FlyoutEvent, FlyoutNavTarget};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::SystemTime;
use ultikey_core::InputMethod;
use ultikey_core::config::AppConfig;
use ultikey_core::converter::{
    LegacyEncoding, auto_legacy_to_unicode, invert_case, strip_vietnamese_diacritics,
};
use ultikey_core::logger::{LogLevel, log_line};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
    UnregisterHotKey, VK_F6, VK_F7, VK_F8, VK_F9,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow,
    DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, GetWindowRect, HICON, IsIconic,
    IsWindowVisible, KillTimer, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TranslateMessage, WINDOW_EX_STYLE,
    WM_APP, WM_CLOSE, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP,
    WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};
use windows_core::PCWSTR;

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
const MAX_TRAY_RETRIES: u32 = 60;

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
    (
        HK_SNIP_SCREEN,
        HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_NOREPEAT.0),
        b'S' as u32,
        "Ctrl+Alt+S",
    ),
];

static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static TRAY_RETRY_COUNT: AtomicU32 = AtomicU32::new(0);
static HOTKEYS_REGISTERED_STATE: AtomicBool = AtomicBool::new(false);
static ACTIVE_VE_IS_VI: AtomicBool = AtomicBool::new(true);
static GUI_NEEDS_INITIAL_CENTER: AtomicBool = AtomicBool::new(false);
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
    hook: HookController,
}

impl TrayController {
    pub fn notify_config_changed(&self) {
        self.hook.notify_config_changed();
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

    pub fn is_vietnamese(&self) -> bool {
        self.hook.is_vietnamese()
    }

    pub fn set_vietnamese(&self, enabled: bool) {
        self.hook.set_vietnamese(enabled);
    }

    pub fn shutdown(&self) {
        self.hook.shutdown();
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
    app_icon: Option<HICON>,
    vi_icon: Option<HICON>,
    en_icon: Option<HICON>,
    shared_cfg: Arc<Mutex<AppConfig>>,
    cfg_dirty: Arc<AtomicBool>,
    force_quit: Arc<AtomicBool>,
    cfg_path: PathBuf,
    tx: mpsc::Sender<TrayUiCommand>,
    egui_ctx: Arc<Mutex<Option<eframe::egui::Context>>>,
    hook: HookController,
}

static TRAY_CTX: Mutex<Option<ThreadLocalTray>> = Mutex::new(None);
unsafe impl Send for ThreadLocalTray {}

fn request_gui_repaint_if_visible(st: &ThreadLocalTray) {
    let Some(gui_hwnd) = find_gui_hwnd() else {
        return;
    };
    if !unsafe { IsWindowVisible(gui_hwnd).as_bool() } {
        return;
    }
    if let Ok(guard) = st.egui_ctx.lock()
        && let Some(ctx) = guard.as_ref()
    {
        ctx.request_repaint();
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn set_gui_needs_initial_center(needs_center: bool) {
    GUI_NEEDS_INITIAL_CENTER.store(needs_center, Ordering::SeqCst);
}

pub fn spawn_tray(
    shared_cfg: Arc<Mutex<AppConfig>>,
    cfg_dirty: Arc<AtomicBool>,
    force_quit: Arc<AtomicBool>,
    cfg_path: PathBuf,
    egui_ctx: Arc<Mutex<Option<eframe::egui::Context>>>,
) -> (TrayController, mpsc::Receiver<TrayUiCommand>) {
    let (tx, rx) = mpsc::channel();
    let hwnd_raw = Arc::new(Mutex::new(0isize));
    let hwnd_raw_clone = hwnd_raw.clone();

    let hook = spawn_hook_engine(cfg_path.clone());
    let hook_for_thread = hook.clone();

    let handle = thread::spawn(move || unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let cls_w = to_wide_null(TRAY_WINDOW_CLASS);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wndproc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(cls_w.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let tb_msg_w = to_wide_null("TaskbarCreated");
        WM_TASKBAR_CREATED.store(RegisterWindowMessageW(PCWSTR(tb_msg_w.as_ptr())), Ordering::SeqCst);

        let Ok(hwnd) = CreateWindowExW(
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
            Some(hinstance.into()),
            None,
        ) else {
            return;
        };

        if let Ok(mut g) = hwnd_raw_clone.lock() {
            *g = hwnd.0 as isize;
        }
        set_tray_notify_hwnd(hwnd);

        let initial_enabled = shared_cfg.lock().map(|c| c.enabled).unwrap_or(true);
        ACTIVE_VE_IS_VI.store(initial_enabled, Ordering::SeqCst);
        if let Ok(mut mt) = TRAY_CFG_MTIME.lock() {
            *mt = std::fs::metadata(&cfg_path).and_then(|m| m.modified()).ok();
        }

        let app_icon = load_embedded_tray_icon();
        let vi_icon = render_ve_tray_icon(true);
        let en_icon = render_ve_tray_icon(false);

        let st = ThreadLocalTray {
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
            hook: hook_for_thread,
        };
        if let Ok(mut guard) = TRAY_CTX.lock() {
            *guard = Some(st.clone());
        }

        sync_global_hotkeys(&st);
        if !apply_tray_icon(&st, true) {
            TRAY_RETRY_COUNT.store(0, Ordering::SeqCst);
            let _ = SetTimer(Some(hwnd), TIMER_TRAY_RETRY, 1000, None);
        }
        let _ = SetTimer(Some(hwnd), TIMER_CFG_POLL, 1500, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        set_tray_notify_hwnd(HWND::default());
        if let Ok(mut g) = hwnd_raw_clone.lock() {
            *g = 0;
        }
    });

    (
        TrayController {
            hwnd_raw,
            thread_handle: Arc::new(Mutex::new(Some(handle))),
            hook,
        },
        rx,
    )
}

fn copy_wide_trunc(dst: &mut [u16], text: &str) {
    dst.fill(0);
    let max_len = dst.len().saturating_sub(1);
    for (slot, unit) in dst.iter_mut().take(max_len).zip(text.encode_utf16()) {
        *slot = unit;
    }
}

fn show_tray_toast(st: &ThreadLocalTray, title: &str, body: &str, is_warn: bool) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: st.hwnd,
        uID: TRAY_UID,
        uFlags: NIF_INFO,
        dwInfoFlags: if is_warn {
            NIIF_WARNING | NIIF_NOSOUND
        } else {
            NIIF_INFO | NIIF_NOSOUND
        },
        ..Default::default()
    };
    copy_wide_trunc(&mut nid.szInfoTitle, title);
    copy_wide_trunc(&mut nid.szInfo, body);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn unregister_global_hotkeys(hwnd: HWND) {
    for &(id, _, _, _) in GLOBAL_HOTKEY_SPECS {
        unsafe {
            let _ = UnregisterHotKey(Some(hwnd), id);
        }
    }
    HOTKEYS_REGISTERED_STATE.store(false, Ordering::SeqCst);
}

fn sync_global_hotkeys(st: &ThreadLocalTray) {
    let want = st.shared_cfg.lock().map(|c| c.global_hotkeys).unwrap_or(true);
    let active = HOTKEYS_REGISTERED_STATE.load(Ordering::SeqCst);
    if want == active {
        return;
    }
    if want {
        for &(id, mods, vk, label) in GLOBAL_HOTKEY_SPECS {
            if let Err(e) = unsafe { RegisterHotKey(Some(st.hwnd), id, mods, vk) } {
                log_line(
                    LogLevel::Warn,
                    "ultikey-gui",
                    None,
                    &format!("RegisterHotKey {label} failed: {e}"),
                );
            }
        }
        HOTKEYS_REGISTERED_STATE.store(true, Ordering::SeqCst);
    } else {
        unregister_global_hotkeys(st.hwnd);
    }
}

fn poll_external_config_in_tray(st: &ThreadLocalTray) {
    let mtime = std::fs::metadata(&st.cfg_path).and_then(|m| m.modified()).ok();
    let changed = TRAY_CFG_MTIME
        .lock()
        .map(|g| *g != mtime)
        .unwrap_or(false);
    if !changed {
        return;
    }
    if let Ok(mut g) = TRAY_CFG_MTIME.lock() {
        *g = mtime;
    }
    if let Ok(disk) = AppConfig::load_strict(&st.cfg_path)
        && let Ok(mut guard) = st.shared_cfg.lock()
    {
        *guard = disk;
    }
    st.cfg_dirty.store(true, Ordering::SeqCst);
    sync_global_hotkeys(st);
    apply_tray_icon(st, false);
    request_gui_repaint_if_visible(st);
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
                    "Đã chuyển VNI-Windows -> Unicode vào Clipboard — bấm Ctrl+V để dán".to_string(),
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
        st.hook.notify_config_changed();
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

fn apply_tray_icon(st: &ThreadLocalTray, is_add: bool) -> bool {
    let is_vi = ACTIVE_VE_IS_VI.load(Ordering::SeqCst);
    let (method_label, toggle_label) = st
        .shared_cfg
        .lock()
        .map(|c| {
            let m = match c.method {
                InputMethod::Telex => "Telex",
                InputMethod::SimpleTelex => "Simple Telex",
                InputMethod::Vni => "VNI",
            };
            (m, c.app_toggle_hotkey.label())
        })
        .unwrap_or(("Telex", "Alt + Z"));

    let tip = if is_vi {
        format!("UltiKey · Tiếng Việt ({method_label}) · Bấm chuột trái hoặc {toggle_label} để đổi")
    } else {
        format!("UltiKey · Tiếng Anh (E) · Bấm chuột trái hoặc {toggle_label} để bật lại")
    };

    let hicon = if is_vi {
        st.vi_icon.or(st.app_icon).unwrap_or_default()
    } else {
        st.en_icon.or(st.app_icon).unwrap_or_default()
    };

    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: st.hwnd,
        uID: TRAY_UID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: hicon,
        ..Default::default()
    };
    copy_wide_trunc(&mut nid.szTip, &tip);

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

fn focus_existing_gui_window(st: &ThreadLocalTray) {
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
        if let Ok(guard) = st.egui_ctx.lock()
            && let Some(ctx) = guard.as_ref()
        {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
            ctx.request_repaint();
        }
    }
}

fn show_gui_window(st: &ThreadLocalTray) {
    let _ = st.tx.send(TrayUiCommand::ShowWindow);
    focus_existing_gui_window(st);
}

fn quit_gui_window(st: &ThreadLocalTray) {
    st.force_quit.store(true, Ordering::SeqCst);
    st.hook.shutdown();
    let _ = st.tx.send(TrayUiCommand::ExitApp);
    if let Some(gui_hwnd) = find_gui_hwnd() {
        unsafe {
            let _ = PostMessageW(Some(gui_hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    if let Ok(guard) = st.egui_ctx.lock()
        && let Some(ctx) = guard.as_ref()
    {
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
        ctx.request_repaint();
    }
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
                st.hook.notify_config_changed();
                apply_tray_icon(&st, false);
                request_gui_repaint_if_visible(&st);
            }
            FlyoutEvent::StatusNote(note) => {
                let _ = st.tx.send(TrayUiCommand::StatusNote(note.to_string()));
                request_gui_repaint_if_visible(&st);
            }
            FlyoutEvent::OpenTab(tab) => {
                let _ = st.tx.send(TrayUiCommand::OpenTab(tab));
                focus_existing_gui_window(&st);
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
    let tb_created = WM_TASKBAR_CREATED.load(Ordering::SeqCst);
    if tb_created != 0 && msg == tb_created {
        if let Some(st) = snapshot_tray() {
            let _ = apply_tray_icon(&st, true);
        }
        return LRESULT(0);
    }

    match msg {
        WM_TRAY_ICON => {
            let ev = lparam.0 as u32;
            if ev == WM_RBUTTONUP {
                show_modern_flyout();
            } else if ev == WM_LBUTTONUP {
                tray_flyout::hide_flyout();
                if let Some(st) = snapshot_tray() {
                    st.hook.toggle_vietnamese();
                }
            } else if ev == WM_LBUTTONDBLCLK {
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
        WM_TRAY_VE_STATE => {
            let is_vi = wparam.0 != 0;
            let user_toggled = lparam.0 != 0;
            ACTIVE_VE_IS_VI.store(is_vi, Ordering::SeqCst);
            tray_flyout::repaint_if_visible();
            if let Some(st) = snapshot_tray() {
                apply_tray_icon(&st, false);
                if user_toggled
                    && st
                        .shared_cfg
                        .lock()
                        .map(|c| c.show_ve_osd)
                        .unwrap_or(true)
                {
                    osd::show_ve_osd(is_vi);
                }
                request_gui_repaint_if_visible(&st);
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
            osd::destroy_osd();
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let id = wparam.0;
            if id == TIMER_TRAY_RETRY {
                if let Some(st) = snapshot_tray()
                    && (apply_tray_icon(&st, true)
                        || TRAY_RETRY_COUNT.fetch_add(1, Ordering::SeqCst) >= MAX_TRAY_RETRIES)
                {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_TRAY_RETRY);
                    }
                }
            } else if id == TIMER_CFG_POLL
                && let Some(st) = snapshot_tray()
            {
                poll_external_config_in_tray(&st);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            tray_flyout::destroy_flyout();
            osd::destroy_osd();
            unregister_global_hotkeys(hwnd);
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_TRAY_RETRY);
                let _ = KillTimer(Some(hwnd), TIMER_CFG_POLL);
            }
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_UID,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if let Ok(mut guard) = TRAY_CTX.lock()
                && let Some(st) = guard.take()
            {
                unsafe {
                    if let Some(ic) = st.vi_icon {
                        let _ = DestroyIcon(ic);
                    }
                    if let Some(ic) = st.en_icon {
                        let _ = DestroyIcon(ic);
                    }
                }
            }
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_wide_trunc_nul_terminates_and_clamps_vietnamese() {
        let mut buf = [0xFFFFu16; 6];
        copy_wide_trunc(&mut buf, "Tiếng Việt dài");
        assert_eq!(buf[5], 0);
        let decoded = String::from_utf16_lossy(&buf[..5]);
        assert_eq!(decoded, "Tiếng");

        let mut exact = [0xFFFFu16; 4];
        copy_wide_trunc(&mut exact, "AB");
        assert_eq!(exact, [b'A' as u16, b'B' as u16, 0, 0]);
    }

    #[test]
    fn transform_hotkey_clipboard_handles_all_modes() {
        // NFD decomposed Vietnamese -> NFC precomposed
        let nfd = "Tie\u{0302}\u{0301}ng Vie\u{0323}\u{0302}t";
        let (conv, _, warn) = transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, nfd).unwrap();
        assert!(!warn);
        assert_eq!(conv, "Tiếng Việt");

        // Already NFC stays unchanged
        let (same, _, _) = transform_hotkey_clipboard(HK_CLIP_AUTO_UNICODE, "Tiếng Việt").unwrap();
        assert_eq!(same, "Tiếng Việt");

        // Strip accents
        let (stripped, _, _) =
            transform_hotkey_clipboard(HK_CLIP_STRIP_ACCENTS, "Tiếng Việt Đẹp").unwrap();
        assert_eq!(stripped, "Tieng Viet Dep");

        // Invert case (CapsLock fix)
        let (inv, _, _) = transform_hotkey_clipboard(HK_CLIP_INVERT_CASE, "tIẾNG vIỆT").unwrap();
        assert_eq!(inv, "Tiếng Việt");

        // Unknown hotkey ID returns None
        assert!(transform_hotkey_clipboard(999, "abc").is_none());
    }
}
