// Rust | crates/ultikey-gui/src/hook_engine.rs | Standalone WH_KEYBOARD_LL + WH_MOUSE_LL + SendInput Vietnamese IME core
// Zero Windows TSF / zero Win+Space language switcher dependency.

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use ultikey_core::app_memory::{default_app_states_path, get_app_state, set_app_state};
use ultikey_core::config::{AppConfig, AppToggleHotkey, MacroContext};
use ultikey_core::logger::{LogLevel, log_line};
use ultikey_core::{InputMethod, TypingEngine};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_CONTROL,
    VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_LSHIFT, VK_LWIN, VK_MENU, VK_NEXT,
    VK_PACKET, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB,
    VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GA_ROOT, GWL_STYLE, GUITHREADINFO,
    GetAncestor, GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetMessageW, GetParent,
    GetWindowLongW, GetWindowThreadProcessId, HHOOK, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN,
    LLKHF_INJECTED, MSG, PostMessageW, PostThreadMessageW, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SendMessageTimeoutW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT, WM_APP, WM_GETTEXT, WM_GETTEXTLENGTH, WM_HOTKEY,
    WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};
use windows_core::PWSTR;

const ULTIKEY_SYNTHETIC_EXTRA_INFO: usize = 0x554B_5359; // "UKSY"
const VK_ALT_MENU_DEFUSE: u16 = 0xE8;
const CF_UNICODETEXT: u32 = 13;
const HK_SNIP_SCREEN_ID: usize = 5;

const EM_GETSEL: u32 = 0x00B0;
const EM_LINEINDEX: u32 = 0x00BB;
const EM_GETLINE: u32 = 0x00C4;
const EM_LINEFROMCHAR: u32 = 0x00C9;
const ES_PASSWORD: u32 = 0x0020;
const ES_READONLY: u32 = 0x0800;
const WIN32_EDIT_LINE_CAP: usize = 4096;
const WIN32_EDIT_FULL_CAP: usize = 262_144;

const WM_HOOK_RELOAD_CFG: u32 = WM_APP + 201;
const WM_HOOK_SET_VE: u32 = WM_APP + 202;
const WM_HOOK_TOGGLE_VE: u32 = WM_APP + 203;
const WM_TRAY_VE_STATE_MSG: u32 = WM_APP + 54;

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static CURRENT_VE_IS_VI: AtomicBool = AtomicBool::new(true);
static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static TRAY_NOTIFY_HWND: AtomicIsize = AtomicIsize::new(0);
static SNIP_SWALLOW_UP: AtomicBool = AtomicBool::new(false);
static TOGGLE_SWALLOW_UP: AtomicBool = AtomicBool::new(false);
static WIN_SPACE_SWALLOW_UP: AtomicBool = AtomicBool::new(false);

#[derive(Clone)]
pub struct HookController {
    thread_id: Arc<AtomicU32>,
    thread_handle: Arc<Mutex<Option<thread::JoinHandle<()>>>>,
}

impl HookController {
    pub fn notify_config_changed(&self) {
        let tid = self.thread_id.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_HOOK_RELOAD_CFG, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn set_vietnamese(&self, enabled: bool) {
        CURRENT_VE_IS_VI.store(enabled, Ordering::SeqCst);
        let tid = self.thread_id.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(
                    tid,
                    WM_HOOK_SET_VE,
                    WPARAM(usize::from(enabled)),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn toggle_vietnamese(&self) {
        let tid = self.thread_id.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_HOOK_TOGGLE_VE, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn is_vietnamese(&self) -> bool {
        CURRENT_VE_IS_VI.load(Ordering::SeqCst)
    }

    pub fn shutdown(&self) {
        let tid = self.thread_id.swap(0, Ordering::SeqCst);
        HOOK_THREAD_ID.store(0, Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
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

pub fn set_tray_notify_hwnd(hwnd: HWND) {
    TRAY_NOTIFY_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
}

pub fn current_ve_is_vi() -> bool {
    CURRENT_VE_IS_VI.load(Ordering::SeqCst)
}

fn notify_tray_ve_state(vietnamese: bool, user_toggled: bool) {
    CURRENT_VE_IS_VI.store(vietnamese, Ordering::SeqCst);
    let raw = TRAY_NOTIFY_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(raw as *mut _)),
                WM_TRAY_VE_STATE_MSG,
                WPARAM(usize::from(vietnamese)),
                LPARAM(isize::from(user_toggled)),
            );
        }
    }
}

pub fn spawn_hook_engine(cfg_path: PathBuf) -> HookController {
    let tid_arc = Arc::new(AtomicU32::new(0));
    let tid_clone = tid_arc.clone();

    let handle = thread::spawn(move || {
        let tid = unsafe { GetCurrentThreadId() };
        tid_clone.store(tid, Ordering::SeqCst);
        HOOK_THREAD_ID.store(tid, Ordering::SeqCst);

        HOOK_STATE.with(|cell| {
            *cell.borrow_mut() = Some(HookEngineState::new(cfg_path));
        });

        let kb_hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), None, 0) };
        let ms_hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(ll_mouse_proc), None, 0) };
        let fg_ev_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(win_event_foreground_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };

        match kb_hook {
            Ok(hh_kb) => {
                HOOK_ACTIVE.store(true, Ordering::SeqCst);
                let hh_ms = ms_hook.ok();
                log_line(
                    LogLevel::Info,
                    "ultikey-hook",
                    None,
                    &format!(
                        "WH_KEYBOARD_LL active (mouse_hook={}, fg_hook={})",
                        hh_ms.is_some(),
                        !fg_ev_hook.is_invalid()
                    ),
                );

                // Emit initial V/E state to tray
                HOOK_STATE.with(|cell| {
                    if let Some(st) = cell.borrow().as_ref() {
                        notify_tray_ve_state(st.engine.config.enabled, false);
                    }
                });

                let mut msg = MSG::default();
                unsafe {
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        match msg.message {
                            WM_HOOK_RELOAD_CFG => {
                                HOOK_STATE.with(|cell| {
                                    if let Some(st) = cell.borrow_mut().as_mut() {
                                        st.force_reload_config();
                                    }
                                });
                            }
                            WM_HOOK_SET_VE => {
                                let want = msg.wParam.0 != 0;
                                HOOK_STATE.with(|cell| {
                                    if let Some(st) = cell.borrow_mut().as_mut() {
                                        st.set_enabled_from_ui(want);
                                    }
                                });
                            }
                            WM_HOOK_TOGGLE_VE => {
                                HOOK_STATE.with(|cell| {
                                    if let Some(st) = cell.borrow_mut().as_mut() {
                                        st.toggle_enabled_current_app();
                                    }
                                });
                            }
                            _ => {
                                let _ = TranslateMessage(&msg);
                                DispatchMessageW(&msg);
                            }
                        }
                    }
                }

                HOOK_ACTIVE.store(false, Ordering::SeqCst);
                unsafe {
                    if !fg_ev_hook.is_invalid() {
                        let _ = UnhookWinEvent(fg_ev_hook);
                    }
                    let _ = UnhookWindowsHookEx(hh_kb);
                    if let Some(h) = hh_ms {
                        let _ = UnhookWindowsHookEx(h);
                    }
                }
            }
            Err(e) => {
                HOOK_ACTIVE.store(false, Ordering::SeqCst);
                unsafe {
                    if !fg_ev_hook.is_invalid() {
                        let _ = UnhookWinEvent(fg_ev_hook);
                    }
                }
                log_line(
                    LogLevel::Error,
                    "ultikey-hook",
                    None,
                    &format!("SetWindowsHookExW(WH_KEYBOARD_LL) failed: {e}"),
                );
            }
        }

        HOOK_STATE.with(|cell| {
            *cell.borrow_mut() = None;
        });
    });

    HookController {
        thread_id: tid_arc,
        thread_handle: Arc::new(Mutex::new(Some(handle))),
    }
}

thread_local! {
    static HOOK_STATE: RefCell<Option<HookEngineState>> = const { RefCell::new(None) };
}

struct HookEngineState {
    engine: TypingEngine,
    app_cfg: AppConfig,
    cfg_path: PathBuf,
    cfg_mtime: Option<SystemTime>,
    last_cfg_check: Instant,
    app_states_path: PathBuf,
    app_states_mtime: Option<SystemTime>,
    host_exe: Option<String>,
    fg_class: String,
    remembered_enabled: Option<bool>,
    last_fg_hwnd: isize,
    last_focus_hwnd: isize,
    last_toggle_at: Option<Instant>,
    macro_buf: String,
    emitted_text: String,
    sentence_punct_seen: bool,
    expect_sentence_cap: bool,
    ctrl_shift: CtrlShiftTapTracker,
    tracked_mods: TrackedModifiers,
    last_snip_swallow_at: Option<Instant>,
}

impl HookEngineState {
    fn new(cfg_path: PathBuf) -> Self {
        let app_cfg = AppConfig::load_or_default(&cfg_path);
        let cfg_mtime = fs::metadata(&cfg_path).and_then(|m| m.modified()).ok();
        let app_states_path = default_app_states_path();
        let app_states_mtime = fs::metadata(&app_states_path)
            .and_then(|m| m.modified())
            .ok();
        let engine = TypingEngine::new(app_cfg.to_engine_config(None));
        CURRENT_VE_IS_VI.store(engine.config.enabled, Ordering::SeqCst);

        let mut st = Self {
            engine,
            app_cfg,
            cfg_path,
            cfg_mtime,
            last_cfg_check: Instant::now(),
            app_states_path,
            app_states_mtime,
            host_exe: None,
            fg_class: String::new(),
            remembered_enabled: None,
            last_fg_hwnd: 0,
            last_focus_hwnd: 0,
            last_toggle_at: None,
            macro_buf: String::with_capacity(32),
            emitted_text: String::with_capacity(32),
            sentence_punct_seen: false,
            expect_sentence_cap: false,
            ctrl_shift: CtrlShiftTapTracker::default(),
            tracked_mods: TrackedModifiers::default(),
            last_snip_swallow_at: None,
        };
        st.sync_foreground_context();
        st
    }

    fn clear_sentence_state(&mut self) {
        self.sentence_punct_seen = false;
        self.expect_sentence_cap = false;
    }

    fn reset_word(&mut self) {
        self.engine.reset_all();
        self.macro_buf.clear();
        self.emitted_text.clear();
    }

    fn on_mouse_click(&mut self) {
        let (ctrl, shift, _, _) = read_async_modifiers();
        self.ctrl_shift.on_mouse_click(ctrl, shift);
        self.clear_sentence_state();
        if self.is_composing() {
            self.reset_word();
        }
    }

    fn is_composing(&self) -> bool {
        !self.engine.is_empty() || !self.macro_buf.is_empty() || !self.emitted_text.is_empty()
    }

    fn apply_effective_config(&mut self) {
        let host = self.host_exe.as_deref();
        let remembered = if self.app_cfg.remember_app_state {
            self.remembered_enabled
        } else {
            None
        };
        let prev_enabled = self.engine.config.enabled;
        let mut next_cfg = self.app_cfg.to_engine_config(host);
        if let Some(rem) = remembered
            && self.app_cfg.enabled
        {
            next_cfg.enabled = rem;
        }
        self.engine.config = next_cfg;
        if self.engine.config.enabled != prev_enabled {
            notify_tray_ve_state(self.engine.config.enabled, false);
        }
    }

    fn force_reload_config(&mut self) {
        self.cfg_mtime = fs::metadata(&self.cfg_path).and_then(|m| m.modified()).ok();
        self.app_cfg = AppConfig::load_or_default(&self.cfg_path);
        self.app_states_mtime = fs::metadata(&self.app_states_path)
            .and_then(|m| m.modified())
            .ok();
        if self.app_cfg.remember_app_state {
            self.remembered_enabled = self
                .host_exe
                .as_deref()
                .and_then(|exe| get_app_state(&self.app_states_path, exe));
        } else {
            self.remembered_enabled = None;
        }
        self.apply_effective_config();
        notify_tray_ve_state(self.engine.config.enabled, false);
    }

    fn reload_config_if_changed(&mut self) {
        if self.last_cfg_check.elapsed() < Duration::from_millis(350) {
            return;
        }
        self.last_cfg_check = Instant::now();
        let mtime = fs::metadata(&self.cfg_path).and_then(|m| m.modified()).ok();
        let states_mtime = fs::metadata(&self.app_states_path)
            .and_then(|m| m.modified())
            .ok();
        if mtime != self.cfg_mtime || states_mtime != self.app_states_mtime {
            self.force_reload_config();
        }
    }

    fn set_enabled_from_ui(&mut self, enabled: bool) {
        self.reset_word();
        self.app_cfg.enabled = enabled;
        let _ = self.app_cfg.save(&self.cfg_path);
        self.cfg_mtime = fs::metadata(&self.cfg_path).and_then(|m| m.modified()).ok();
        // If user explicitly flipped V/E from tray/UI while inside a remembered app, align that app too
        if self.app_cfg.remember_app_state
            && let Some(exe) = self.host_exe.clone()
        {
            self.remembered_enabled = Some(enabled);
            let _ = set_app_state(&self.app_states_path, &exe, enabled);
            self.app_states_mtime = fs::metadata(&self.app_states_path)
                .and_then(|m| m.modified())
                .ok();
        }
        self.engine.config.enabled = enabled;
        notify_tray_ve_state(enabled, true);
    }

    fn toggle_enabled_current_app(&mut self) {
        if let Some(prev) = self.last_toggle_at
            && prev.elapsed() < Duration::from_millis(200)
        {
            return;
        }
        self.last_toggle_at = Some(Instant::now());
        self.reset_word();
        let next_enabled = !self.engine.config.enabled;
        // If global switch was off and user turns Vietnamese ON via hotkey/tray, re-enable globally
        if next_enabled && !self.app_cfg.enabled {
            self.app_cfg.enabled = true;
            let _ = self.app_cfg.save(&self.cfg_path);
            self.cfg_mtime = fs::metadata(&self.cfg_path).and_then(|m| m.modified()).ok();
        }
        self.engine.config.enabled = next_enabled;
        if self.app_cfg.remember_app_state
            && let Some(exe) = self.host_exe.clone()
        {
            self.remembered_enabled = Some(next_enabled);
            let _ = set_app_state(&self.app_states_path, &exe, next_enabled);
            self.app_states_mtime = fs::metadata(&self.app_states_path)
                .and_then(|m| m.modified())
                .ok();
        } else {
            self.app_cfg.enabled = next_enabled;
            let _ = self.app_cfg.save(&self.cfg_path);
            self.cfg_mtime = fs::metadata(&self.cfg_path).and_then(|m| m.modified()).ok();
        }
        notify_tray_ve_state(next_enabled, true);
    }

    /// Detect foreground/focus changes, update `host_exe`, per-app V/E state, Explorer `filename_mode`,
    /// foreground window class (for browser/Excel autocomplete fix), and non-US keyboard layout bypass.
    /// Returns `(focused_hwnd, in_shell_rename, non_us_layout_bypass)`.
    fn sync_foreground_context(&mut self) -> (HWND, bool, bool) {
        let fg = unsafe { GetForegroundWindow() };
        let fg_raw = fg.0 as isize;
        let focus = get_foreground_focus_hwnd(fg);
        let focus_raw = focus.0 as isize;

        if fg_raw != self.last_fg_hwnd || focus_raw != self.last_focus_hwnd {
            self.reset_word();
            self.clear_sentence_state();
            self.last_focus_hwnd = focus_raw;
        }

        if fg_raw != self.last_fg_hwnd {
            self.last_fg_hwnd = fg_raw;
            let next_class = hwnd_class_name(fg);
            if !is_ignored_chrome_window_class(&next_class) {
                self.fg_class = next_class;
                let exe = query_hwnd_exe_name(fg);
                if exe != self.host_exe {
                    self.host_exe = exe;
                    self.remembered_enabled = if self.app_cfg.remember_app_state {
                        self.host_exe
                            .as_deref()
                            .and_then(|e| get_app_state(&self.app_states_path, e))
                    } else {
                        None
                    };
                    self.apply_effective_config();
                }
            }
        }

        let in_shell_rename = is_shell_rename_edit_hwnd(focus);
        self.engine.set_filename_mode(in_shell_rename);

        let non_us_bypass = if self.app_cfg.disable_on_non_us_layout {
            let fg_tid = unsafe { GetWindowThreadProcessId(fg, None) };
            let hkl = unsafe { GetKeyboardLayout(fg_tid) };
            !is_us_or_vi_layout(hkl.0 as isize)
        } else {
            false
        };

        (focus, in_shell_rename, non_us_bypass)
    }

    fn is_word_key(&self, ch: char) -> bool {
        if !self.macro_buf.is_empty() {
            return ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-');
        }
        if self.engine.is_empty()
            && self.app_cfg.has_macro_prefix(ch)
            && !(self.engine.is_filename_mode() && is_windows_illegal_filename_char(ch))
            && (ch == ';' || !self.engine.is_in_code_context())
        {
            return true;
        }
        if ch.is_ascii_alphabetic() {
            return true;
        }
        if self.engine.config.method == InputMethod::Vni && ch.is_ascii_digit() {
            return !self.engine.is_empty();
        }
        if self.engine.config.method == InputMethod::Telex
            && self.engine.config.bracket_shortcuts
            && matches!(ch, '[' | ']' | '{' | '}')
        {
            return true;
        }
        false
    }

    fn can_rehydrate_key(&self, ch: char) -> bool {
        if !self.engine.config.enabled {
            return false;
        }
        let lc = ch.to_ascii_lowercase();
        match self.engine.config.method {
            InputMethod::Telex | InputMethod::SimpleTelex => {
                matches!(lc, 's' | 'f' | 'r' | 'x' | 'j' | 'z' | 'a' | 'e' | 'o' | 'w' | 'd')
            }
            InputMethod::Vni => ch.is_ascii_digit(),
        }
    }

    /// Finalize active buffer. Returns `(text, left_steps, has_cursor, expanded_macro)`.
    fn finalize_buffer_with_boundary(
        &mut self,
        boundary: Option<char>,
        allow_macro: bool,
    ) -> (String, usize, bool, bool) {
        let filename_mode = self.engine.is_filename_mode();
        let sanitize_macro = |(text, left_steps, has_cursor): (String, usize, bool)| {
            if !filename_mode {
                return (text, left_steps, has_cursor, true);
            }
            let clean = sanitize_macro_for_filename(&text);
            let clamped = left_steps.min(clean.chars().count());
            (clean, clamped, has_cursor, true)
        };
        if !self.macro_buf.is_empty() {
            let raw = std::mem::take(&mut self.macro_buf);
            if allow_macro
                && let Some(expanded) = expand_macro_lazy(&self.app_cfg, &raw)
            {
                self.engine.reset_all();
                return sanitize_macro(expanded);
            }
            if let Some(b) = boundary {
                self.engine.commit_with_boundary(b);
            } else {
                self.engine.reset_all();
            }
            return (raw, 0, false, false);
        }
        let raw_before_commit = self.engine.raw_string();
        let pre_restore_cells = self.engine.unrestored_cells_text();
        let committed = match boundary {
            Some(b) => self.engine.commit_with_boundary(b),
            None => {
                let s = self.engine.commit();
                self.engine.reset_all();
                s
            }
        };
        if allow_macro {
            if let Some(expanded) = expand_macro_lazy(&self.app_cfg, &committed) {
                return sanitize_macro(expanded);
            }
            if let Some(ref pre) = pre_restore_cells
                && pre != &committed
                && let Some(expanded) = expand_macro_lazy(&self.app_cfg, pre)
            {
                return sanitize_macro(expanded);
            }
            if !raw_before_commit.is_empty()
                && raw_before_commit != committed
                && let Some(expanded) = expand_macro_lazy(&self.app_cfg, &raw_before_commit)
            {
                return sanitize_macro(expanded);
            }
        }
        (committed, 0, false, false)
    }

    fn on_key_up(&mut self, vk: u16) {
        self.tracked_mods.on_key_up(vk);
        let (ctrl, shift, alt, win) = read_async_modifiers();
        if self.ctrl_shift.on_key_up(vk, ctrl, shift, alt, win) {
            self.reload_config_if_changed();
            if self.app_cfg.app_toggle_hotkey == AppToggleHotkey::CtrlShift {
                defuse_alt_menu_activation();
                let _ = self.sync_foreground_context();
                self.toggle_enabled_current_app();
            }
        }
    }

    /// Process a physical `WM_KEYDOWN` / `WM_SYSKEYDOWN`. Returns `true` to eat the keystroke.
    fn on_key_down(&mut self, vk: u16, ll_alt_down: bool) -> bool {
        self.tracked_mods.on_key_down(vk);
        let (ac, ash, aa, aw) = read_async_modifiers();
        let (ctrl, shift, alt, win) = self.tracked_mods.effective(ac, ash, aa, aw, ll_alt_down);
        self.ctrl_shift.on_key_down(vk, ctrl, shift, alt, win);

        self.reload_config_if_changed();
        let (focus_hwnd, in_shell_rename, non_us_bypass) = self.sync_foreground_context();

        // 1. Standalone modifiers never disrupt composition
        if is_standalone_modifier_vk(vk) {
            return false;
        }

        // 1b. Active screen snip overlay owns Esc / Enter / Space / 1..3 unconditionally
        if crate::snip::is_snip_active()
            && !ctrl
            && !alt
            && !win
            && crate::snip::dispatch_snip_key(vk)
        {
            return true;
        }

        // 2. Global Ctrl+Alt+S screen snip hotkey (handled reliably via LL hook even on 0ms chords
        //    and in both Vietnamese V and English E modes; auto-expires stale swallow flag after 1.5s)
        if vk == b'S' as u16 && self.app_cfg.global_hotkeys && ctrl && alt && !shift && !win {
            let tray_raw = TRAY_NOTIFY_HWND.load(Ordering::SeqCst);
            if tray_raw != 0 {
                if self
                    .last_snip_swallow_at
                    .is_some_and(|t| t.elapsed() > Duration::from_millis(1500))
                {
                    SNIP_SWALLOW_UP.store(false, Ordering::SeqCst);
                }
                if !SNIP_SWALLOW_UP.swap(true, Ordering::SeqCst) {
                    self.last_snip_swallow_at = Some(Instant::now());
                    self.reset_word();
                    defuse_alt_menu_activation();
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(tray_raw as *mut _)),
                            WM_HOTKEY,
                            WPARAM(HK_SNIP_SCREEN_ID),
                            LPARAM(0),
                        );
                    }
                }
                return true;
            }
        } else if vk == b'S' as u16 {
            SNIP_SWALLOW_UP.store(false, Ordering::SeqCst);
            self.last_snip_swallow_at = None;
        }

        // 2b. Win + Space V<->E toggle (active ONLY when WinSpace is selected)
        if vk == VK_SPACE.0 && matches_win_space_pure(self.app_cfg.app_toggle_hotkey, ctrl, alt, shift, win) {
            if !WIN_SPACE_SWALLOW_UP.swap(true, Ordering::SeqCst) {
                defuse_alt_menu_activation();
                self.toggle_enabled_current_app();
            }
            return true;
        } else if vk == VK_SPACE.0 {
            WIN_SPACE_SWALLOW_UP.store(false, Ordering::SeqCst);
        }

        // 2c. Global / per-app Z toggle hotkey (Alt+Z / Ctrl+Alt+Z / Ctrl+Shift+Z)
        if matches_app_toggle_hotkey_pure(self.app_cfg.app_toggle_hotkey, vk, ctrl, alt, shift, win) {
            if !TOGGLE_SWALLOW_UP.swap(true, Ordering::SeqCst) {
                if alt {
                    defuse_alt_menu_activation();
                }
                self.toggle_enabled_current_app();
            }
            return true;
        } else if vk == b'Z' as u16 {
            TOGGLE_SWALLOW_UP.store(false, Ordering::SeqCst);
        }

        let modifiers_down = ctrl || alt || win;
        let password_or_readonly = is_win32_edit_password_or_readonly(focus_hwnd);
        let ch_opt = vk_to_us_qwerty(vk);
        let rehydrate_prev_word = if !modifiers_down
            && !non_us_bypass
            && self.engine.config.enabled
            && !password_or_readonly
            && !self.is_composing()
            && ch_opt.is_some_and(|c| self.can_rehydrate_key(c))
        {
            read_win32_edit_word_before_caret(focus_hwnd, in_shell_rename)
        } else {
            None
        };

        let fg_class = self.fg_class.clone();
        self.process_key_event(
            vk,
            ch_opt,
            modifiers_down,
            in_shell_rename,
            password_or_readonly,
            non_us_bypass,
            &fg_class,
            rehydrate_prev_word,
            &mut emit_diff_and_tail_with_hints,
        )
    }

    fn build_emit_hints(
        &self,
        prev: &str,
        next: &str,
        fg_class: &str,
        is_macro: bool,
        left_steps: usize,
    ) -> EmitHints {
        let (del_chars, _) = compute_char_diff(prev, next);
        EmitHints {
            is_macro,
            clear_autocomplete: should_prepend_autocomplete_clear(
                self.app_cfg.fix_autocomplete,
                del_chars,
                fg_class,
            ),
            use_clipboard_paste: is_macro
                && should_paste_macro_via_clipboard(
                    self.app_cfg.macro_paste_clipboard,
                    next,
                    left_steps,
                ),
        }
    }

    /// Lightweight pass-through macro collector used when Vietnamese mode is OFF (`E`)
    /// and `macros_in_english == true`. Never alters normal English words.
    fn process_english_macro_only(
        &mut self,
        vk: u16,
        ch_opt: Option<char>,
        in_shell_rename: bool,
        fg_class: &str,
        emit: &mut impl FnMut(&str, &str, Option<TailKey>, usize, EmitHints),
    ) -> bool {
        if vk == VK_ESCAPE.0 || is_navigation_vk(vk) {
            self.reset_word();
            return false;
        }
        if vk == VK_BACK.0 {
            if !self.macro_buf.is_empty() {
                self.macro_buf.pop();
                self.emitted_text.pop();
            }
            return false;
        }
        if vk == VK_SPACE.0 || vk == VK_RETURN.0 || vk == VK_TAB.0 {
            if self.macro_buf.is_empty() {
                return false;
            }
            let prev = std::mem::take(&mut self.emitted_text);
            let raw = std::mem::take(&mut self.macro_buf);
            if let Some((expanded, left_steps, has_cursor)) = expand_macro_lazy(&self.app_cfg, &raw)
            {
                let (committed, clamped_left) = if in_shell_rename {
                    let clean = sanitize_macro_for_filename(&expanded);
                    let cl = left_steps.min(clean.chars().count());
                    (clean, cl)
                } else {
                    (expanded, left_steps)
                };
                let swallow = has_cursor
                    || clamped_left > 0
                    || (vk != VK_SPACE.0 && committed.contains('\n'));
                let tail = if swallow {
                    None
                } else if vk == VK_SPACE.0 {
                    Some(TailKey::Char(' '))
                } else {
                    Some(TailKey::Vk(vk, false))
                };
                let hints = self.build_emit_hints(&prev, &committed, fg_class, true, clamped_left);
                emit(&prev, &committed, tail, clamped_left, hints);
                return true;
            }
            return false;
        }
        if let Some(ch) = ch_opt {
            if in_shell_rename && is_windows_illegal_filename_char(ch) {
                self.reset_word();
                return false;
            }
            let is_macro_char = if self.macro_buf.is_empty() {
                self.app_cfg.has_macro_prefix(ch) || ch.is_ascii_alphanumeric()
            } else {
                ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-')
            };
            if is_macro_char {
                if self.macro_buf.len() < 32 {
                    self.macro_buf.push(ch);
                    self.emitted_text.push(ch);
                } else {
                    self.reset_word();
                }
                return false; // always native pass-through while typing in English mode
            }
            if !self.macro_buf.is_empty() {
                let prev = std::mem::take(&mut self.emitted_text);
                let raw = std::mem::take(&mut self.macro_buf);
                if self.app_cfg.macro_on_punctuation
                    && let Some((expanded, left_steps, has_cursor)) =
                        expand_macro_lazy(&self.app_cfg, &raw)
                {
                    let (committed, clamped_left) = if in_shell_rename {
                        let clean = sanitize_macro_for_filename(&expanded);
                        let cl = left_steps.min(clean.chars().count());
                        (clean, cl)
                    } else {
                        (expanded, left_steps)
                    };
                    let steps = if has_cursor { clamped_left + 1 } else { 0 };
                    let hints = self.build_emit_hints(&prev, &committed, fg_class, true, steps);
                    emit(&prev, &committed, Some(TailKey::Char(ch)), steps, hints);
                    return true;
                }
            }
            return false;
        }
        self.reset_word();
        false
    }

    /// Pure deterministic keystroke state machine (shared by live `WH_KEYBOARD_LL` and unit tests).
    #[allow(clippy::too_many_arguments)]
    fn process_key_event(
        &mut self,
        vk: u16,
        ch_opt: Option<char>,
        modifiers_down: bool,
        in_shell_rename: bool,
        password_or_readonly: bool,
        non_us_layout_bypass: bool,
        fg_class: &str,
        rehydrate_prev_word: Option<String>,
        emit: &mut impl FnMut(&str, &str, Option<TailKey>, usize, EmitHints),
    ) -> bool {
        self.engine.set_filename_mode(in_shell_rename);

        if is_standalone_modifier_vk(vk) {
            return false;
        }

        // 3. Any Ctrl / Alt / Win chord passes straight through after resetting active buffer
        if modifiers_down {
            self.clear_sentence_state();
            if self.is_composing() {
                self.reset_word();
            }
            return false;
        }

        // 4. Bypass inside password/readonly Edit controls or non-US keyboard layouts
        if password_or_readonly || non_us_layout_bypass {
            self.clear_sentence_state();
            if self.is_composing() {
                self.reset_word();
            }
            return false;
        }

        // 4b. Vietnamese mode OFF (`E`): optionally still expand macros if `macros_in_english` is ON
        if !self.engine.config.enabled {
            self.clear_sentence_state();
            if self.app_cfg.macros_enabled && self.app_cfg.macros_in_english {
                return self.process_english_macro_only(vk, ch_opt, in_shell_rename, fg_class, emit);
            }
            if self.is_composing() {
                self.reset_word();
            }
            return false;
        }

        // 5. Escape: optionally restore raw ASCII if current word has Vietnamese marks
        if vk == VK_ESCAPE.0 {
            self.clear_sentence_state();
            if self.is_composing()
                && self.app_cfg.esc_restore_raw
                && self.macro_buf.is_empty()
                && self.engine.has_transformation()
                && let Some(raw) = self.engine.restore_raw()
            {
                let prev = std::mem::take(&mut self.emitted_text);
                let hints = self.build_emit_hints(&prev, &raw, fg_class, false, 0);
                emit(&prev, &raw, None, 0, hints);
                self.engine.reset_all();
                return true;
            }
            self.reset_word();
            return false;
        }

        // 6. Backspace inside active word
        if vk == VK_BACK.0 {
            self.clear_sentence_state();
            if !self.is_composing() {
                return false;
            }
            if !self.macro_buf.is_empty() {
                self.macro_buf.pop();
                self.emitted_text.pop();
                return false; // native Backspace deletes the 1 char cleanly
            }
            let prev = self.emitted_text.clone();
            let outcome = self.engine.backspace();
            let next = outcome.text;
            if prev.chars().count() == next.chars().count() + 1 && prev.starts_with(&next) {
                self.emitted_text = next;
                return false; // 1-to-1 deletion: pass native Backspace through!
            }
            let hints = self.build_emit_hints(&prev, &next, fg_class, false, 0);
            emit(&prev, &next, None, 0, hints);
            self.emitted_text = next;
            return true;
        }

        // 7. Navigation / cursor keys: commit auto-restore if needed, clear buffer, pass through!
        if is_navigation_vk(vk) {
            self.clear_sentence_state();
            if self.is_composing() {
                let prev = std::mem::take(&mut self.emitted_text);
                let (committed, _, _, _) = self.finalize_buffer_with_boundary(None, false);
                if committed != prev {
                    let hints = self.build_emit_hints(&prev, &committed, fg_class, false, 0);
                    emit(
                        &prev,
                        &committed,
                        Some(TailKey::Vk(vk, is_extended_vk(vk))),
                        0,
                        hints,
                    );
                    return true;
                }
            } else {
                self.engine.reset_all();
            }
            return false;
        }

        // 8. Space: finalize/auto-restore/expand macro & promote sentence-end punctuation -> cap
        if vk == VK_SPACE.0 {
            if self.sentence_punct_seen && !in_shell_rename {
                self.expect_sentence_cap = true;
                self.sentence_punct_seen = false;
            }
            if !self.is_composing() {
                self.engine.commit_with_boundary(' ');
                return false;
            }
            let prev = std::mem::take(&mut self.emitted_text);
            let (committed, left_steps, has_cursor, is_macro) =
                self.finalize_buffer_with_boundary(Some(' '), true);
            if committed == prev && left_steps == 0 && !has_cursor && !committed.contains('\n') {
                return false; // fast path: pass native Space through!
            }
            let tail = if has_cursor {
                None
            } else {
                Some(TailKey::Char(' '))
            };
            let hints = self.build_emit_hints(&prev, &committed, fg_class, is_macro, left_steps);
            emit(&prev, &committed, tail, left_steps, hints);
            return true;
        }

        // 9. Enter & Tab: finalize/auto-restore/expand macro cleanly
        if vk == VK_RETURN.0 || vk == VK_TAB.0 {
            if vk == VK_RETURN.0 && !in_shell_rename {
                self.expect_sentence_cap = true;
                self.sentence_punct_seen = false;
            } else {
                self.clear_sentence_state();
            }
            if !self.is_composing() {
                self.engine.reset_all();
                return false;
            }
            let prev = std::mem::take(&mut self.emitted_text);
            let (committed, left_steps, has_cursor, is_macro) =
                self.finalize_buffer_with_boundary(None, true);
            let swallow = has_cursor || left_steps > 0 || committed.contains('\n');
            if committed == prev && !swallow {
                return false; // fast path: pass native Enter/Tab through!
            }
            let tail = if swallow {
                None
            } else {
                Some(TailKey::Vk(vk, false))
            };
            let hints = self.build_emit_hints(&prev, &committed, fg_class, is_macro, left_steps);
            emit(&prev, &committed, tail, left_steps, hints);
            return true;
        }

        // 10. Numpad 0..9: update digit context cleanly
        if (0x60..=0x69).contains(&vk) {
            self.clear_sentence_state();
            let digit = (b'0' + (vk - 0x60) as u8) as char;
            if !self.is_composing() {
                self.engine.commit_with_boundary(digit);
                return false;
            }
            let prev = std::mem::take(&mut self.emitted_text);
            let (committed, _, _, _) = self.finalize_buffer_with_boundary(Some(digit), false);
            if committed == prev {
                return false;
            }
            let hints = self.build_emit_hints(&prev, &committed, fg_class, false, 0);
            emit(&prev, &committed, Some(TailKey::Char(digit)), 0, hints);
            return true;
        }

        // 11. Printable US-QWERTY character
        if let Some(ch_phys) = ch_opt {
            // Inside Explorer Rename, never force-inject illegal filename chars (`\ / : * ? " < > |`)
            if in_shell_rename && is_windows_illegal_filename_char(ch_phys) {
                self.clear_sentence_state();
                self.reset_word();
                return false;
            }

            // Optional auto-capitalize first lowercase letter after `Enter` or `. ! ?` + Space
            let ch = if self.app_cfg.auto_capitalize_sentence
                && self.expect_sentence_cap
                && !in_shell_rename
                && !self.is_composing()
                && ch_phys.is_ascii_lowercase()
            {
                self.clear_sentence_state();
                ch_phys.to_ascii_uppercase()
            } else {
                ch_phys
            };

            // Committed-word re-hydration in classic Win32 `Edit` controls (Notepad / Explorer Rename)
            // when the user moved the cursor back right after an existing word (`hoa` + `f` -> `hòa`)
            if !self.is_composing()
                && self.can_rehydrate_key(ch)
                && let Some(prev_word) = rehydrate_prev_word
                && let Some(outcome) = self.engine.hydrate_and_push(&prev_word, ch)
            {
                self.clear_sentence_state();
                let hints = self.build_emit_hints(&prev_word, &outcome.text, fg_class, false, 0);
                emit(&prev_word, &outcome.text, None, 0, hints);
                self.emitted_text = outcome.text;
                return true;
            }

            if self.is_word_key(ch) {
                self.clear_sentence_state();
                let prev = self.emitted_text.clone();
                let next = if !self.macro_buf.is_empty()
                    || (self.engine.is_empty()
                        && self.app_cfg.has_macro_prefix(ch)
                        && !(in_shell_rename && is_windows_illegal_filename_char(ch))
                        && (ch == ';' || !self.engine.is_in_code_context()))
                {
                    self.macro_buf.push(ch);
                    self.macro_buf.clone()
                } else {
                    self.engine.push_char(ch).text
                };

                // Fast native pass-through when keystroke simply appends the physical char unchanged!
                if ch == ch_phys
                    && next.len() == prev.len() + ch_phys.len_utf8()
                    && next.starts_with(&prev)
                    && next.ends_with(ch_phys)
                {
                    self.emitted_text = next;
                    return false;
                }

                let hints = self.build_emit_hints(&prev, &next, fg_class, false, 0);
                emit(&prev, &next, None, 0, hints);
                self.emitted_text = next;
                return true;
            }

            // Punctuation / boundary key
            let was_in_code = self.engine.is_in_code_context();
            let is_sentence_ender = matches!(ch, '.' | '!' | '?') && !in_shell_rename && !was_in_code;
            if self.is_composing() {
                let allow_punct_macro = self.app_cfg.macro_on_punctuation;
                let prev = std::mem::take(&mut self.emitted_text);
                let (committed, left_steps, has_cursor, is_macro) =
                    self.finalize_buffer_with_boundary(Some(ch), allow_punct_macro);
                if is_sentence_ender {
                    self.sentence_punct_seen = true;
                    self.expect_sentence_cap = false;
                } else {
                    self.clear_sentence_state();
                }
                if committed == prev && left_steps == 0 && !has_cursor && !committed.contains('\n')
                {
                    return false; // native punctuation pass-through!
                }
                let steps = if has_cursor { left_steps + 1 } else { 0 };
                let hints = self.build_emit_hints(&prev, &committed, fg_class, is_macro, steps);
                emit(&prev, &committed, Some(TailKey::Char(ch)), steps, hints);
                return true;
            } else {
                self.engine.commit_with_boundary(ch);
                if is_sentence_ender {
                    self.sentence_punct_seen = true;
                    self.expect_sentence_cap = false;
                } else {
                    self.clear_sentence_state();
                }
                return false;
            }
        }

        // 12. Any other unhandled key (F-keys, Insert, etc.): reset cleanly and pass through
        self.clear_sentence_state();
        if self.is_composing() {
            let prev = std::mem::take(&mut self.emitted_text);
            let (committed, _, _, _) = self.finalize_buffer_with_boundary(None, false);
            if committed != prev {
                let hints = self.build_emit_hints(&prev, &committed, fg_class, false, 0);
                emit(&prev, &committed, None, 0, hints);
            }
        }
        false
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam.0 != 0 {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let is_own_synthetic = kb.dwExtraInfo == ULTIKEY_SYNTHETIC_EXTRA_INFO
            || ((kb.flags.0 & LLKHF_INJECTED.0) != 0 && kb.vkCode as u16 == VK_PACKET.0);
        if !is_own_synthetic {
            let msg = wparam.0 as u32;
            let vk = kb.vkCode as u16;
            let ll_alt_down = (kb.flags.0 & LLKHF_ALTDOWN.0) != 0;
            if msg == WM_KEYUP || msg == WM_SYSKEYUP {
                HOOK_STATE.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut()
                        && let Some(st) = guard.as_mut()
                    {
                        st.on_key_up(vk);
                    }
                });
                if vk == b'S' as u16 && SNIP_SWALLOW_UP.swap(false, Ordering::SeqCst) {
                    return LRESULT(1);
                }
                if vk == VK_SPACE.0 && WIN_SPACE_SWALLOW_UP.swap(false, Ordering::SeqCst) {
                    return LRESULT(1);
                }
                if vk == b'Z' as u16 && TOGGLE_SWALLOW_UP.swap(false, Ordering::SeqCst) {
                    return LRESULT(1);
                }
            } else if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                let eat = HOOK_STATE.with(|cell| {
                    cell.try_borrow_mut()
                        .ok()
                        .and_then(|mut g| g.as_mut().map(|st| st.on_key_down(vk, ll_alt_down)))
                        .unwrap_or(false)
                });
                if eat {
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(Some(HHOOK::default()), code, wparam, lparam) }
}

unsafe extern "system" fn ll_mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN {
            HOOK_STATE.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut()
                    && let Some(st) = guard.as_mut()
                {
                    st.on_mouse_click();
                }
            });
        }
    }
    unsafe { CallNextHookEx(Some(HHOOK::default()), code, wparam, lparam) }
}

unsafe extern "system" fn win_event_foreground_proc(
    _h_win_event_hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    HOOK_STATE.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut()
            && let Some(st) = guard.as_mut()
        {
            let _ = st.sync_foreground_context();
        }
    });
}

pub(crate) fn is_ignored_chrome_window_class(class_name: &str) -> bool {
    class_name.eq_ignore_ascii_case("Shell_TrayWnd")
        || class_name.eq_ignore_ascii_case("Shell_SecondaryTrayWnd")
        || class_name.eq_ignore_ascii_case("NotifyIconOverflowWindow")
        || class_name.eq_ignore_ascii_case("TopLevelWindowForOverflowXamlIsland")
        || class_name.eq_ignore_ascii_case("TaskListThumbnailWnd")
        || class_name.eq_ignore_ascii_case("UltiKeyModernTrayFlyoutClass")
        || class_name.eq_ignore_ascii_case("UltiKeyModernTrayHiddenClass")
        || class_name.eq_ignore_ascii_case("UltiKeySnipOverlayClass")
        || class_name.eq_ignore_ascii_case("UltiKeyVeOsdClass")
}

#[derive(Debug, Clone, Copy)]
enum TailKey {
    Char(char),
    Vk(u16, bool),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct EmitHints {
    is_macro: bool,
    clear_autocomplete: bool,
    use_clipboard_paste: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct TrackedModifiers {
    ctrl_at: Option<Instant>,
    shift_at: Option<Instant>,
    alt_at: Option<Instant>,
    win_at: Option<Instant>,
}

impl TrackedModifiers {
    /// Max window to bridge Windows `GetAsyncKeyState` lag on fast 0ms modifier chords
    /// while remaining 100% immune to stuck modifiers if a KEYUP was lost across UAC/Lock.
    const FRESH_BRIDGE_MS: u64 = 250;

    pub(crate) fn on_key_down(&mut self, vk: u16) {
        let now = Some(Instant::now());
        match vk {
            0x11 | 0xA2 | 0xA3 => self.ctrl_at = now,
            0x10 | 0xA0 | 0xA1 => self.shift_at = now,
            0x12 | 0xA4 | 0xA5 => self.alt_at = now,
            0x5B | 0x5C => self.win_at = now,
            _ => {}
        }
    }

    pub(crate) fn on_key_up(&mut self, vk: u16) {
        match vk {
            0x11 | 0xA2 | 0xA3 => self.ctrl_at = None,
            0x10 | 0xA0 | 0xA1 => self.shift_at = None,
            0x12 | 0xA4 | 0xA5 => self.alt_at = None,
            0x5B | 0x5C => self.win_at = None,
            _ => {}
        }
    }

    pub(crate) fn effective(
        &mut self,
        async_ctrl: bool,
        async_shift: bool,
        async_alt: bool,
        async_win: bool,
        ll_alt_down: bool,
    ) -> (bool, bool, bool, bool) {
        let bridge = |slot: &mut Option<Instant>, async_down: bool| -> bool {
            if async_down {
                return true;
            }
            if let Some(t) = *slot {
                if t.elapsed() <= Duration::from_millis(Self::FRESH_BRIDGE_MS) {
                    return true;
                }
                *slot = None;
            }
            false
        };
        let c = bridge(&mut self.ctrl_at, async_ctrl);
        let s = bridge(&mut self.shift_at, async_shift);
        let a = bridge(&mut self.alt_at, async_alt || ll_alt_down);
        let w = bridge(&mut self.win_at, async_win);
        (c, s, a, w)
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct CtrlShiftTapTracker {
    armed: bool,
    poisoned: bool,
}

impl CtrlShiftTapTracker {
    fn is_ctrl_vk(vk: u16) -> bool {
        matches!(vk, 0x11 | 0xA2 | 0xA3)
    }

    fn is_shift_vk(vk: u16) -> bool {
        matches!(vk, 0x10 | 0xA0 | 0xA1)
    }

    /// Only poison an in-progress `Ctrl+Shift` hold when a mouse button is clicked while Ctrl or Shift
    /// is actually held down (e.g. Ctrl+Shift+Click). Plain clicks before pressing Ctrl+Shift never poison.
    pub(crate) fn on_mouse_click(&mut self, ctrl_down: bool, shift_down: bool) {
        if self.armed || ctrl_down || shift_down {
            self.armed = false;
            self.poisoned = true;
        }
    }

    pub(crate) fn on_key_down(
        &mut self,
        vk: u16,
        ctrl_down: bool,
        shift_down: bool,
        alt_down: bool,
        win_down: bool,
    ) {
        if Self::is_ctrl_vk(vk) || Self::is_shift_vk(vk) {
            if alt_down || win_down {
                self.armed = false;
                self.poisoned = true;
                return;
            }
            // Fresh modifier chord starting from zero modifiers held: always clear any stale poison
            if !ctrl_down && !shift_down {
                self.poisoned = false;
            }
            let ctrl_now = ctrl_down || Self::is_ctrl_vk(vk);
            let shift_now = shift_down || Self::is_shift_vk(vk);
            if !self.poisoned && ctrl_now && shift_now {
                self.armed = true;
            }
        } else {
            self.armed = false;
            self.poisoned = true;
        }
    }

    /// Returns `true` ONLY when `Ctrl + Shift` were tapped and released with zero other keys pressed.
    pub(crate) fn on_key_up(
        &mut self,
        vk: u16,
        ctrl_down: bool,
        shift_down: bool,
        alt_down: bool,
        win_down: bool,
    ) -> bool {
        if Self::is_ctrl_vk(vk) || Self::is_shift_vk(vk) {
            let should_fire = self.armed && !self.poisoned && !alt_down && !win_down;
            self.armed = false;
            let ctrl_still = ctrl_down && !Self::is_ctrl_vk(vk);
            let shift_still = shift_down && !Self::is_shift_vk(vk);
            if !ctrl_still && !shift_still {
                self.poisoned = false;
            }
            return should_fire;
        }
        if !ctrl_down && !shift_down && !alt_down && !win_down {
            self.poisoned = false;
        }
        false
    }
}

pub(crate) fn is_autocomplete_host_class(class_name: &str) -> bool {
    class_name.eq_ignore_ascii_case("Chrome_WidgetWin_1")
        || class_name.eq_ignore_ascii_case("Chrome_WidgetWin_0")
        || class_name.eq_ignore_ascii_case("MozillaWindowClass")
        || class_name.eq_ignore_ascii_case("XLMAIN")
        || class_name.eq_ignore_ascii_case("ApplicationFrameWindow")
}

pub(crate) fn should_prepend_autocomplete_clear(
    fix_autocomplete: bool,
    del_chars: usize,
    fg_class: &str,
) -> bool {
    fix_autocomplete && del_chars > 0 && is_autocomplete_host_class(fg_class)
}

pub(crate) fn should_paste_macro_via_clipboard(
    enabled: bool,
    text: &str,
    left_steps: usize,
) -> bool {
    enabled && left_steps == 0 && (text.contains('\n') || text.chars().count() >= 20)
}

/// Returns `true` for US English (`0x0409`), Vietnamese (`0x042A`), or unknown (`0`).
pub(crate) fn is_us_or_vi_layout(hkl_raw: isize) -> bool {
    let lang_id = (hkl_raw as usize) & 0xFFFF;
    lang_id == 0 || lang_id == 0x0409 || lang_id == 0x042A
}

/// Compute `(delete_char_count, insert_suffix)` between `prev` and `next` after stripping
/// their longest common `char` prefix (minimal backspaces -> zero flicker).
pub(crate) fn compute_char_diff<'a>(prev: &str, next: &'a str) -> (usize, &'a str) {
    let mut prefix_bytes = 0usize;
    for (a, b) in prev.chars().zip(next.chars()) {
        if a == b {
            prefix_bytes += a.len_utf8();
        } else {
            break;
        }
    }
    let del_chars = prev[prefix_bytes..].chars().count();
    (del_chars, &next[prefix_bytes..])
}

fn push_vk_tap(inputs: &mut Vec<INPUT>, vk: u16, extended: bool) {
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    let ext = if extended {
        KEYEVENTF_EXTENDEDKEY
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: ext,
                time: 0,
                dwExtraInfo: ULTIKEY_SYNTHETIC_EXTRA_INFO,
            },
        },
    });
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: ext | KEYEVENTF_KEYUP,
                time: 0,
                dwExtraInfo: ULTIKEY_SYNTHETIC_EXTRA_INFO,
            },
        },
    });
}

fn push_unicode_str(inputs: &mut Vec<INPUT>, text: &str) {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    for ch in normalized.chars() {
        if ch == '\n' {
            push_vk_tap(inputs, VK_RETURN.0, false);
            continue;
        }
        let mut buf = [0u16; 2];
        for unit in ch.encode_utf16(&mut buf).iter().copied() {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: ULTIKEY_SYNTHETIC_EXTRA_INFO,
                    },
                },
            });
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: unit,
                        dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: ULTIKEY_SYNTHETIC_EXTRA_INFO,
                    },
                },
            });
        }
    }
}

pub(crate) fn held_shift_vks_to_release(lshift_down: bool, rshift_down: bool) -> Vec<u16> {
    let mut out = Vec::with_capacity(2);
    if lshift_down {
        out.push(VK_LSHIFT.0);
    }
    if rshift_down {
        out.push(VK_RSHIFT.0);
    }
    out
}

fn push_release_held_shifts(inputs: &mut Vec<INPUT>) {
    let (lshift, rshift) = unsafe {
        (
            (GetAsyncKeyState(VK_LSHIFT.0 as i32) as u16 & 0x8000) != 0,
            (GetAsyncKeyState(VK_RSHIFT.0 as i32) as u16 & 0x8000) != 0,
        )
    };
    for vk in held_shift_vks_to_release(lshift, rshift) {
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: scan,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: ULTIKEY_SYNTHETIC_EXTRA_INFO,
                },
            },
        });
    }
}

fn emit_macro_via_clipboard(
    del_chars: usize,
    ins_str: &str,
    tail: Option<TailKey>,
    clear_autocomplete: bool,
) -> bool {
    let mut paste_str = ins_str.to_string();
    let mut post_vk: Option<(u16, bool)> = None;
    if let Some(t) = tail {
        match t {
            TailKey::Char(c) => paste_str.push(c),
            TailKey::Vk(vk, ext) => post_vk = Some((vk, ext)),
        }
    }

    let prev_snapshot = crate::clipboard::inspect_clipboard_for_macro_paste();
    if matches!(
        prev_snapshot,
        crate::clipboard::ClipboardMacroSnapshot::PreserveNonText
    ) {
        return false;
    }
    if !crate::clipboard::set_clipboard_text(&paste_str) {
        return false;
    }

    let mut inputs: Vec<INPUT> = Vec::with_capacity((del_chars + 8) * 2);
    if clear_autocomplete && del_chars > 0 {
        push_unicode_str(&mut inputs, " ");
        push_vk_tap(&mut inputs, VK_BACK.0, false);
    }
    for _ in 0..del_chars {
        push_vk_tap(&mut inputs, VK_BACK.0, false);
    }

    // Release any physically held Shift (e.g. from `;long!`) so Ctrl+V never becomes Ctrl+Shift+V.
    push_release_held_shifts(&mut inputs);

    // Atomic Ctrl+V paste tagged with ULTIKEY_SYNTHETIC_EXTRA_INFO
    let ctrl_scan = unsafe { MapVirtualKeyW(VK_CONTROL.0 as u32, MAPVK_VK_TO_VSC) } as u16;
    let v_scan = unsafe { MapVirtualKeyW(b'V' as u32, MAPVK_VK_TO_VSC) } as u16;
    let mk_vk = |vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: ULTIKEY_SYNTHETIC_EXTRA_INFO,
            },
        },
    };
    inputs.push(mk_vk(VK_CONTROL.0, ctrl_scan, KEYBD_EVENT_FLAGS(0)));
    inputs.push(mk_vk(b'V' as u16, v_scan, KEYBD_EVENT_FLAGS(0)));
    inputs.push(mk_vk(b'V' as u16, v_scan, KEYEVENTF_KEYUP));
    inputs.push(mk_vk(VK_CONTROL.0, ctrl_scan, KEYEVENTF_KEYUP));
    if let Some((vk, ext)) = post_vk {
        push_vk_tap(&mut inputs, vk, ext);
    }

    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }

    // Restore original clipboard asynchronously after the target app finishes handling Ctrl+V,
    // only if the user hasn't copied something else in the meantime.
    let expected = paste_str;
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(160));
        if crate::clipboard::get_clipboard_text().as_deref() == Some(expected.as_str()) {
            match prev_snapshot {
                crate::clipboard::ClipboardMacroSnapshot::PlainText(orig) => {
                    let _ = crate::clipboard::set_clipboard_text(&orig);
                }
                crate::clipboard::ClipboardMacroSnapshot::Empty => {
                    let _ = crate::clipboard::clear_clipboard();
                }
                crate::clipboard::ClipboardMacroSnapshot::PreserveNonText => {}
            }
        }
    });
    true
}

fn emit_diff_and_tail_with_hints(
    prev: &str,
    next: &str,
    tail: Option<TailKey>,
    left_steps: usize,
    hints: EmitHints,
) {
    let (del_chars, ins_str) = compute_char_diff(prev, next);
    if hints.use_clipboard_paste
        && left_steps == 0
        && !ins_str.is_empty()
        && emit_macro_via_clipboard(del_chars, ins_str, tail, hints.clear_autocomplete)
    {
        return;
    }

    let mut inputs: Vec<INPUT> =
        Vec::with_capacity((del_chars + ins_str.len() + left_steps + 4) * 2);

    if hints.clear_autocomplete && del_chars > 0 {
        // Replace any inline highlighted omnibox/Excel autocomplete suffix with `' '` then remove `' '`
        // (100% no-op when no suggestion is highlighted; cleanly prevents eaten-backspace duplication).
        push_unicode_str(&mut inputs, " ");
        push_vk_tap(&mut inputs, VK_BACK.0, false);
    }

    for _ in 0..del_chars {
        push_vk_tap(&mut inputs, VK_BACK.0, false);
    }
    if !ins_str.is_empty() {
        push_unicode_str(&mut inputs, ins_str);
    }
    if let Some(t) = tail {
        match t {
            TailKey::Char(c) => {
                let mut s = [0u8; 4];
                push_unicode_str(&mut inputs, c.encode_utf8(&mut s));
            }
            TailKey::Vk(vk, ext) => push_vk_tap(&mut inputs, vk, ext),
        }
    }
    if left_steps > 0 {
        // Release any physically held Shift (e.g. shifted punctuation `;cur!`) so VK_LEFT
        // moves the caret cleanly instead of Shift+Left selecting text.
        push_release_held_shifts(&mut inputs);
        for _ in 0..left_steps.min(256) {
            push_vk_tap(&mut inputs, VK_LEFT.0, true);
        }
    }
    if !inputs.is_empty() {
        unsafe {
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

fn is_standalone_modifier_vk(vk: u16) -> bool {
    matches!(
        vk,
        0x10 | 0x11 | 0x12 | 0xA0..=0xA5 | 0x5B | 0x5C | 0x14 | 0x90 | 0x91
    )
}

fn is_navigation_vk(vk: u16) -> bool {
    matches!(
        vk,
        v if v == VK_LEFT.0
            || v == VK_RIGHT.0
            || v == VK_UP.0
            || v == VK_DOWN.0
            || v == VK_HOME.0
            || v == VK_END.0
            || v == VK_PRIOR.0
            || v == VK_NEXT.0
            || v == VK_DELETE.0
    )
}

fn is_extended_vk(vk: u16) -> bool {
    is_navigation_vk(vk)
}

fn read_async_modifiers() -> (bool, bool, bool, bool) {
    unsafe {
        let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
        let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
        let win = (GetAsyncKeyState(VK_LWIN.0 as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_RWIN.0 as i32) as u16 & 0x8000) != 0;
        (ctrl, shift, alt, win)
    }
}

fn defuse_alt_menu_activation() {
    let mk = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(VK_ALT_MENU_DEFUSE),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: ULTIKEY_SYNTHETIC_EXTRA_INFO,
            },
        },
    };
    let seq = [mk(KEYBD_EVENT_FLAGS(0)), mk(KEYEVENTF_KEYUP)];
    unsafe {
        let _ = SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
}

fn matches_win_space_pure(
    hk: AppToggleHotkey,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
) -> bool {
    hk == AppToggleHotkey::WinSpace && win && !ctrl && !alt && !shift
}

fn matches_app_toggle_hotkey_pure(
    hk: AppToggleHotkey,
    vk: u16,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
) -> bool {
    if vk != b'Z' as u16 || win {
        return false;
    }
    match hk {
        AppToggleHotkey::WinSpace | AppToggleHotkey::CtrlShift | AppToggleHotkey::Disabled => false,
        AppToggleHotkey::AltZ => alt && !ctrl && !shift,
        AppToggleHotkey::CtrlAltZ => ctrl && alt && !shift,
        AppToggleHotkey::CtrlShiftZ => ctrl && shift && !alt,
    }
}

pub(crate) fn vk_to_us_qwerty_with_mods(vk: u16, shift: bool, caps: bool) -> Option<char> {
    if (b'A' as u16..=b'Z' as u16).contains(&vk) {
        let upper = shift ^ caps;
        let base = (vk as u8) as char;
        return Some(if upper {
            base
        } else {
            base.to_ascii_lowercase()
        });
    }
    match vk {
        0x30 => Some(if shift { ')' } else { '0' }),
        0x31 => Some(if shift { '!' } else { '1' }),
        0x32 => Some(if shift { '@' } else { '2' }),
        0x33 => Some(if shift { '#' } else { '3' }),
        0x34 => Some(if shift { '$' } else { '4' }),
        0x35 => Some(if shift { '%' } else { '5' }),
        0x36 => Some(if shift { '^' } else { '6' }),
        0x37 => Some(if shift { '&' } else { '7' }),
        0x38 => Some(if shift { '*' } else { '8' }),
        0x39 => Some(if shift { '(' } else { '9' }),
        0xBA => Some(if shift { ':' } else { ';' }),
        0xBB => Some(if shift { '+' } else { '=' }),
        0xBC => Some(if shift { '<' } else { ',' }),
        0xBD => Some(if shift { '_' } else { '-' }),
        0xBE => Some(if shift { '>' } else { '.' }),
        0xBF => Some(if shift { '?' } else { '/' }),
        0xC0 => Some(if shift { '~' } else { '`' }),
        0xDB => Some(if shift { '{' } else { '[' }),
        0xDC => Some(if shift { '|' } else { '\\' }),
        0xDD => Some(if shift { '}' } else { ']' }),
        0xDE => Some(if shift { '"' } else { '\'' }),
        0x6A => Some('*'),
        0x6B => Some('+'),
        0x6D => Some('-'),
        0x6E => Some('.'),
        0x6F => Some('/'),
        _ => None,
    }
}

fn vk_to_us_qwerty(vk: u16) -> Option<char> {
    let shift = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
    let caps = unsafe { (GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0 };
    vk_to_us_qwerty_with_mods(vk, shift, caps)
}

fn read_clipboard_text_for_macro() -> String {
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let mut out = String::new();
        if let Ok(handle) = GetClipboardData(CF_UNICODETEXT) {
            let hglobal = windows::Win32::Foundation::HGLOBAL(handle.0);
            let byte_len = GlobalSize(hglobal);
            let ptr = GlobalLock(hglobal) as *const u16;
            if !ptr.is_null() && byte_len >= 2 {
                let cap_u16 = (byte_len / 2).min(4096);
                let slice = std::slice::from_raw_parts(ptr, cap_u16);
                let nul_pos = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                out = String::from_utf16_lossy(&slice[..nul_pos]);
                let _ = GlobalUnlock(hglobal);
            }
        }
        let _ = CloseClipboard();
        out
    }
}

fn expand_macro_lazy(cfg: &AppConfig, key: &str) -> Option<(String, usize, bool)> {
    if !cfg.macros_enabled {
        return None;
    }
    let has_cursor = cfg.macro_has_cursor(key);
    let expanded = if cfg.macro_uses_clipboard(key) {
        let clip = read_clipboard_text_for_macro();
        let ctx = MacroContext {
            clipboard: Some(&clip),
        };
        cfg.expand_macro_with_cursor(key, &ctx)
    } else {
        cfg.expand_macro_with_cursor(key, &MacroContext::default())
    };
    expanded.map(|(text, left)| (text, left, has_cursor))
}

pub(crate) fn is_windows_illegal_filename_char(ch: char) -> bool {
    matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

pub(crate) fn sanitize_macro_for_filename(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_space = false;
    for ch in text.chars() {
        if matches!(ch, '\r' | '\n' | '\t') || is_windows_illegal_filename_char(ch) {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            prev_space = ch == ' ';
            out.push(ch);
        }
    }
    out.trim_end().to_string()
}

fn hwnd_class_name(hwnd: HWND) -> String {
    if hwnd.0.is_null() {
        return String::new();
    }
    let mut cls = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut cls) } as usize;
    String::from_utf16_lossy(&cls[..len])
}

fn get_foreground_focus_hwnd(fg: HWND) -> HWND {
    if fg.0.is_null() {
        return HWND::default();
    }
    let tid = unsafe { GetWindowThreadProcessId(fg, None) };
    if tid == 0 {
        return fg;
    }
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetGUIThreadInfo(tid, &mut info) }.is_ok() && !info.hwndFocus.0.is_null() {
        info.hwndFocus
    } else {
        fg
    }
}

fn query_hwnd_exe_name(hwnd: HWND) -> Option<String> {
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return None;
    }
    unsafe {
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(proc);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&full)
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
    }
}

fn is_win32_edit_hwnd(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    if !hwnd_class_name(hwnd).eq_ignore_ascii_case("Edit") {
        return false;
    }
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    (style & (ES_READONLY | ES_PASSWORD)) == 0
}

fn is_win32_edit_password_or_readonly(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    if !hwnd_class_name(hwnd).eq_ignore_ascii_case("Edit") {
        return false;
    }
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    (style & (ES_READONLY | ES_PASSWORD)) != 0
}

fn is_shell_rename_edit_hwnd(hwnd: HWND) -> bool {
    if !is_win32_edit_hwnd(hwnd) {
        return false;
    }
    let mut cur = hwnd;
    for _ in 0..8 {
        let Ok(parent) = (unsafe { GetParent(cur) }) else {
            break;
        };
        if parent.0.is_null() || parent == cur {
            break;
        }
        let pcls = hwnd_class_name(parent);
        if pcls.eq_ignore_ascii_case("Address Band Root")
            || pcls.eq_ignore_ascii_case("SearchEditBoxWrapperClass")
            || pcls.eq_ignore_ascii_case("UniversalSearchBand")
            || pcls.eq_ignore_ascii_case("Breadcrumb Parent")
            || pcls.eq_ignore_ascii_case("ComboBoxEx32")
            || pcls.eq_ignore_ascii_case("ComboBox")
        {
            return false;
        }
        if pcls.eq_ignore_ascii_case("SHELLDLL_DefView")
            || pcls.eq_ignore_ascii_case("SysListView32")
            || pcls.eq_ignore_ascii_case("DirectUIHWND")
            || pcls.eq_ignore_ascii_case("UIItemsView")
        {
            return true;
        }
        if pcls.eq_ignore_ascii_case("SysTreeView32") {
            let root = unsafe { GetAncestor(parent, GA_ROOT) };
            let rcls = hwnd_class_name(root);
            if rcls.eq_ignore_ascii_case("CabinetWClass")
                || rcls.eq_ignore_ascii_case("ExploreWClass")
                || rcls.eq_ignore_ascii_case("#32770")
            {
                return true;
            }
        }
        cur = parent;
    }
    false
}

/// Bounded Win32 message query (`35ms` timeout) so `WH_KEYBOARD_LL` can NEVER stall >300ms
/// and get silently evicted by Windows `LowLevelHooksTimeout` when a target app hangs.
fn send_msg_timeout(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<usize> {
    let mut res = 0usize;
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            msg,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            35,
            Some(&mut res),
        )
    };
    if ok.0 != 0 { Some(res) } else { None }
}

fn win32_edit_get_sel(hwnd: HWND) -> Option<(u32, u32)> {
    let mut start = 0u32;
    let mut end = 0u32;
    send_msg_timeout(
        hwnd,
        EM_GETSEL,
        WPARAM(&mut start as *mut u32 as usize),
        LPARAM(&mut end as *mut u32 as isize),
    )?;
    Some((start, end))
}

fn win32_edit_text_before_caret(hwnd: HWND, max_u16: usize) -> Option<Vec<u16>> {
    if !is_win32_edit_hwnd(hwnd) {
        return None;
    }
    let (start, end) = win32_edit_get_sel(hwnd)?;
    if start != end {
        return None;
    }
    let caret = start as usize;
    if caret == 0 || max_u16 == 0 {
        return Some(Vec::new());
    }
    let line = send_msg_timeout(hwnd, EM_LINEFROMCHAR, WPARAM(caret), LPARAM(0))? as isize;
    if line >= 0 {
        let line_start =
            send_msg_timeout(hwnd, EM_LINEINDEX, WPARAM(line as usize), LPARAM(0))? as isize;
        if line_start >= 0 && (line_start as usize) <= caret {
            let col = caret - (line_start as usize);
            if col == 0 {
                return Some(Vec::new());
            }
            if col <= WIN32_EDIT_LINE_CAP {
                let mut line_buf = vec![0u16; WIN32_EDIT_LINE_CAP];
                line_buf[0] = WIN32_EDIT_LINE_CAP as u16;
                let copied = send_msg_timeout(
                    hwnd,
                    EM_GETLINE,
                    WPARAM(line as usize),
                    LPARAM(line_buf.as_mut_ptr() as isize),
                )?;
                let avail = copied.min(line_buf.len());
                if col <= avail {
                    let from = col.saturating_sub(max_u16);
                    return Some(line_buf[from..col].to_vec());
                }
            }
        }
    }
    let total_len = send_msg_timeout(hwnd, WM_GETTEXTLENGTH, WPARAM(0), LPARAM(0))? as isize;
    if total_len <= 0 || (total_len as usize) > WIN32_EDIT_FULL_CAP {
        return None;
    }
    let mut full = vec![0u16; (total_len as usize) + 1];
    let got = send_msg_timeout(
        hwnd,
        WM_GETTEXT,
        WPARAM(full.len()),
        LPARAM(full.as_mut_ptr() as isize),
    )?;
    if caret > got {
        return None;
    }
    let from = caret.saturating_sub(max_u16);
    Some(full[from..caret].to_vec())
}

fn win32_edit_char_after_caret(hwnd: HWND) -> Option<char> {
    if !is_win32_edit_hwnd(hwnd) {
        return None;
    }
    let (start, end) = win32_edit_get_sel(hwnd)?;
    if start != end {
        return None;
    }
    let caret = start as usize;
    let line = send_msg_timeout(hwnd, EM_LINEFROMCHAR, WPARAM(caret), LPARAM(0))? as isize;
    if line >= 0 {
        let line_start =
            send_msg_timeout(hwnd, EM_LINEINDEX, WPARAM(line as usize), LPARAM(0))? as isize;
        if line_start >= 0 && (line_start as usize) <= caret {
            let col = caret - (line_start as usize);
            if col < WIN32_EDIT_LINE_CAP {
                let mut line_buf = vec![0u16; WIN32_EDIT_LINE_CAP];
                line_buf[0] = WIN32_EDIT_LINE_CAP as u16;
                let copied = send_msg_timeout(
                    hwnd,
                    EM_GETLINE,
                    WPARAM(line as usize),
                    LPARAM(line_buf.as_mut_ptr() as isize),
                )?;
                let avail = copied.min(line_buf.len());
                if col < avail {
                    let take = (avail - col).min(2);
                    return char::decode_utf16(line_buf[col..col + take].iter().copied())
                        .next()
                        .and_then(std::result::Result::ok);
                }
                if col == avail && avail < WIN32_EDIT_LINE_CAP - 1 {
                    return None;
                }
            }
        }
    }
    None
}

fn read_win32_edit_word_before_caret(hwnd: HWND, filename_mode: bool) -> Option<String> {
    if !is_win32_edit_hwnd(hwnd) {
        return None;
    }
    if win32_edit_char_after_caret(hwnd).is_some_and(char::is_alphabetic) {
        return None;
    }
    let u16s = win32_edit_text_before_caret(hwnd, 16)?;
    if u16s.is_empty() {
        return None;
    }
    let s = String::from_utf16_lossy(&u16s);
    extract_rehydratable_word(&s, filename_mode)
}

pub(crate) fn extract_rehydratable_word(text_before_caret: &str, filename_mode: bool) -> Option<String> {
    let mut word_start = text_before_caret.len();
    for (idx, ch) in text_before_caret.char_indices().rev() {
        if ch.is_alphabetic() {
            word_start = idx;
        } else {
            break;
        }
    }
    let word = &text_before_caret[word_start..];
    if word.is_empty() || word.chars().count() > 7 {
        return None;
    }
    let prefix = &text_before_caret[..word_start];
    if let Some(prev) = prefix.chars().next_back() {
        if prev.is_ascii_digit() {
            return None;
        }
        if matches!(prev, '_' | '\\' | '@') {
            if filename_mode && prev == '_' {
                // `_Tài liệu`, `01_Báo_cáo` allow re-hydration in folder rename
            } else if filename_mode && prev == '@' && prefix == "@" {
                // leading `@Thư mục` allows re-hydration
            } else {
                return None;
            }
        }
        if matches!(prev, '.' | ':' | '/') {
            let before_sep = prefix[..prefix.len() - prev.len_utf8()].chars().next_back();
            if filename_mode && prev == '.' && before_sep.is_some_and(|c| c.is_ascii_digit()) {
                // `01.Kế hoạch` allows re-hydration
            } else if before_sep.is_some_and(|c| !c.is_whitespace()) {
                return None;
            }
        }
    }
    Some(word.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ultikey_core::ToneStyle;

    /// Deterministic virtual text editor simulating a real Windows host (Notepad / Explorer / Browser)
    /// driven strictly through `HookEngineState::process_key_event` with zero real SendInput.
    struct VirtualHost {
        state: HookEngineState,
        buf: Vec<char>,
        caret: usize,
        sel_anchor: Option<usize>,
        in_shell_rename: bool,
        password_or_readonly: bool,
        non_us_layout_bypass: bool,
        fg_class: String,
        rehydrate_enabled: bool,
        synthetic_emits: usize,
        synthetic_backspaces: usize,
        native_passthroughs: usize,
        autocomplete_clears: usize,
        clipboard_pastes: usize,
    }

    impl VirtualHost {
        fn new(cfg: AppConfig) -> Self {
            let engine = TypingEngine::new(cfg.to_engine_config(None));
            let state = HookEngineState {
                engine,
                app_cfg: cfg,
                cfg_path: PathBuf::from("nonexistent_test_cfg.json"),
                cfg_mtime: None,
                last_cfg_check: Instant::now(),
                app_states_path: PathBuf::from("nonexistent_test_states.json"),
                app_states_mtime: None,
                host_exe: Some("notepad.exe".to_string()),
                fg_class: "Notepad".to_string(),
                remembered_enabled: None,
                last_fg_hwnd: 1,
                last_focus_hwnd: 1,
                last_toggle_at: None,
                macro_buf: String::new(),
                emitted_text: String::new(),
                sentence_punct_seen: false,
                expect_sentence_cap: false,
                ctrl_shift: CtrlShiftTapTracker::default(),
                tracked_mods: TrackedModifiers::default(),
                last_snip_swallow_at: None,
            };
            Self {
                state,
                buf: Vec::new(),
                caret: 0,
                sel_anchor: None,
                in_shell_rename: false,
                password_or_readonly: false,
                non_us_layout_bypass: false,
                fg_class: "Notepad".to_string(),
                rehydrate_enabled: true,
                synthetic_emits: 0,
                synthetic_backspaces: 0,
                native_passthroughs: 0,
                autocomplete_clears: 0,
                clipboard_pastes: 0,
            }
        }

        fn text(&self) -> String {
            self.buf.iter().collect()
        }

        fn clear(&mut self) {
            self.buf.clear();
            self.caret = 0;
            self.sel_anchor = None;
            self.state.reset_word();
            self.state.clear_sentence_state();
            self.synthetic_emits = 0;
            self.synthetic_backspaces = 0;
            self.native_passthroughs = 0;
            self.autocomplete_clears = 0;
            self.clipboard_pastes = 0;
        }

        fn delete_selection(&mut self) -> bool {
            if let Some(anchor) = self.sel_anchor.take() {
                let (lo, hi) = if anchor < self.caret {
                    (anchor, self.caret)
                } else {
                    (self.caret, anchor)
                };
                if lo < hi {
                    self.buf.drain(lo..hi);
                    self.caret = lo;
                    return true;
                }
            }
            false
        }

        fn insert_char(&mut self, c: char) {
            self.delete_selection();
            self.buf.insert(self.caret, c);
            self.caret += 1;
        }

        fn backspace_once(&mut self) {
            if !self.delete_selection() && self.caret > 0 {
                self.caret -= 1;
                self.buf.remove(self.caret);
            }
        }

        fn apply_vk_native(&mut self, vk: u16, ch: Option<char>, shift_select: bool) {
            match vk {
                v if v == VK_BACK.0 => self.backspace_once(),
                v if v == VK_SPACE.0 => self.insert_char(' '),
                v if v == VK_RETURN.0 => self.insert_char('\n'),
                v if v == VK_TAB.0 => self.insert_char('\t'),
                v if v == VK_LEFT.0 => {
                    if shift_select {
                        if self.sel_anchor.is_none() {
                            self.sel_anchor = Some(self.caret);
                        }
                        self.caret = self.caret.saturating_sub(1);
                    } else {
                        self.sel_anchor = None;
                        self.caret = self.caret.saturating_sub(1);
                    }
                }
                v if v == VK_RIGHT.0 => {
                    if shift_select {
                        if self.sel_anchor.is_none() {
                            self.sel_anchor = Some(self.caret);
                        }
                        self.caret = (self.caret + 1).min(self.buf.len());
                    } else {
                        self.sel_anchor = None;
                        self.caret = (self.caret + 1).min(self.buf.len());
                    }
                }
                v if v == VK_HOME.0 => {
                    self.sel_anchor = None;
                    let mut pos = self.caret;
                    while pos > 0 && self.buf[pos - 1] != '\n' {
                        pos -= 1;
                    }
                    self.caret = pos;
                }
                v if v == VK_END.0 => {
                    self.sel_anchor = None;
                    let mut pos = self.caret;
                    while pos < self.buf.len() && self.buf[pos] != '\n' {
                        pos += 1;
                    }
                    self.caret = pos;
                }
                v if v == VK_DELETE.0 => {
                    if !self.delete_selection() && self.caret < self.buf.len() {
                        self.buf.remove(self.caret);
                    }
                }
                0x60..=0x69 => self.insert_char((b'0' + (vk - 0x60) as u8) as char),
                _ => {
                    if let Some(c) = ch {
                        self.insert_char(c);
                    }
                }
            }
        }

        fn current_rehydrate_word(&self) -> Option<String> {
            if !self.rehydrate_enabled || self.sel_anchor.is_some() || self.password_or_readonly {
                return None;
            }
            if self.caret < self.buf.len() && self.buf[self.caret].is_alphabetic() {
                return None;
            }
            let from = self.caret.saturating_sub(16);
            let before: String = self.buf[from..self.caret].iter().collect();
            extract_rehydratable_word(&before, self.in_shell_rename)
        }

        fn send_key(&mut self, vk: u16, ch: Option<char>, mods_down: bool, shift_select: bool) -> bool {
            let rehydrate = if !mods_down
                && !self.non_us_layout_bypass
                && self.state.engine.config.enabled
                && !self.password_or_readonly
                && !self.state.is_composing()
                && ch.is_some_and(|c| self.state.can_rehydrate_key(c))
            {
                self.current_rehydrate_word()
            } else {
                None
            };

            let mut ops: Vec<(usize, String, Option<TailKey>, usize, EmitHints)> = Vec::new();
            let fg_class = self.fg_class.clone();
            let eaten = self.state.process_key_event(
                vk,
                ch,
                mods_down,
                self.in_shell_rename,
                self.password_or_readonly,
                self.non_us_layout_bypass,
                &fg_class,
                rehydrate,
                &mut |prev, next, tail, left_steps, hints| {
                    let (del, ins) = compute_char_diff(prev, next);
                    ops.push((del, ins.to_string(), tail, left_steps, hints));
                },
            );

            if eaten {
                for (del, ins, tail, left_steps, hints) in ops {
                    self.synthetic_emits += 1;
                    self.synthetic_backspaces += del;
                    if hints.clear_autocomplete {
                        self.autocomplete_clears += 1;
                        // Simulate `' '` + `VK_BACK` clearing any active inline autocomplete selection
                        self.insert_char(' ');
                        self.backspace_once();
                    }
                    if hints.use_clipboard_paste {
                        self.clipboard_pastes += 1;
                    }
                    for _ in 0..del {
                        self.backspace_once();
                    }
                    for c in ins.chars() {
                        self.insert_char(c);
                    }
                    if let Some(t) = tail {
                        match t {
                            TailKey::Char(c) => self.insert_char(c),
                            TailKey::Vk(tvk, _) => self.apply_vk_native(tvk, None, false),
                        }
                    }
                    for _ in 0..left_steps {
                        self.caret = self.caret.saturating_sub(1);
                    }
                }
            } else {
                self.native_passthroughs += 1;
                if !mods_down {
                    self.apply_vk_native(vk, ch, shift_select);
                }
            }
            eaten
        }

        fn char_to_vk(ch: char) -> u16 {
            match ch {
                'a'..='z' => ch.to_ascii_uppercase() as u16,
                'A'..='Z' => ch as u16,
                '0'..='9' => ch as u16,
                ' ' => VK_SPACE.0,
                '\n' => VK_RETURN.0,
                '\t' => VK_TAB.0,
                '\x08' => VK_BACK.0,
                '\x1b' => VK_ESCAPE.0,
                ';' | ':' => 0xBA,
                '=' | '+' => 0xBB,
                ',' | '<' => 0xBC,
                '-' | '_' => 0xBD,
                '.' | '>' => 0xBE,
                '/' | '?' => 0xBF,
                '`' | '~' => 0xC0,
                '[' | '{' => 0xDB,
                '\\' | '|' => 0xDC,
                ']' | '}' => 0xDD,
                '\'' | '"' => 0xDE,
                '!' => b'1' as u16,
                '@' => b'2' as u16,
                '#' => b'3' as u16,
                '$' => b'4' as u16,
                '%' => b'5' as u16,
                '^' => b'6' as u16,
                '&' => b'7' as u16,
                '*' => b'8' as u16,
                '(' => b'9' as u16,
                ')' => b'0' as u16,
                _ => 0,
            }
        }

        fn type_str(&mut self, s: &str) {
            for ch in s.chars() {
                let vk = Self::char_to_vk(ch);
                let ch_opt = if matches!(ch, ' ' | '\n' | '\t' | '\x08' | '\x1b') {
                    None
                } else {
                    Some(ch)
                };
                self.send_key(vk, ch_opt, false, false);
            }
        }

        fn mouse_click(&mut self, pos: usize) {
            self.caret = pos.min(self.buf.len());
            self.sel_anchor = None;
            self.state.on_mouse_click();
        }

        fn switch_app(&mut self, exe: &str) {
            self.state.reset_word();
            self.state.host_exe = Some(exe.to_ascii_lowercase());
            self.state.remembered_enabled = None;
            self.state.apply_effective_config();
        }
    }

    #[test]
    fn win_space_and_z_toggle_hotkey_matchers() {
        // Win+Space ONLY matches when AppToggleHotkey::WinSpace is selected (leaves Win+Space free for Windows layouts otherwise)
        assert!(matches_win_space_pure(AppToggleHotkey::WinSpace, false, false, false, true));
        assert!(!matches_win_space_pure(AppToggleHotkey::AltZ, false, false, false, true));
        assert!(!matches_win_space_pure(AppToggleHotkey::CtrlAltZ, false, false, false, true));
        assert!(!matches_win_space_pure(AppToggleHotkey::Disabled, false, false, false, true));
        assert!(!matches_win_space_pure(AppToggleHotkey::WinSpace, true, false, false, true));
        assert!(!matches_win_space_pure(AppToggleHotkey::WinSpace, false, true, false, true));
        assert!(!matches_win_space_pure(AppToggleHotkey::WinSpace, false, false, false, false));

        // Selecting WinSpace frees Alt+Z for VS Code / NVIDIA Overlay
        assert!(!matches_app_toggle_hotkey_pure(AppToggleHotkey::WinSpace, b'Z' as u16, false, true, false, false));
        assert!(matches_app_toggle_hotkey_pure(AppToggleHotkey::AltZ, b'Z' as u16, false, true, false, false));
        assert!(matches_app_toggle_hotkey_pure(AppToggleHotkey::CtrlAltZ, b'Z' as u16, true, true, false, false));
        assert!(matches_app_toggle_hotkey_pure(AppToggleHotkey::CtrlShiftZ, b'Z' as u16, true, false, true, false));
        assert!(!matches_app_toggle_hotkey_pure(AppToggleHotkey::Disabled, b'Z' as u16, false, true, false, false));
    }

    #[test]
    fn char_diff_minimizes_backspaces() {
        assert_eq!(compute_char_diff("tiêng", "tiếng"), (3, "ếng"));
        assert_eq!(compute_char_diff("đươc", "được"), (2, "ợc"));
        assert_eq!(compute_char_diff("abc", "abc"), (0, ""));
        assert_eq!(compute_char_diff("hoa", "hòa"), (2, "òa"));
        assert_eq!(compute_char_diff("telex", "telex"), (0, ""));
        assert_eq!(compute_char_diff("", "ư"), (0, "ư"));
        assert_eq!(compute_char_diff("ư", ""), (1, ""));
    }

    #[test]
    fn rehydratable_word_guards_code_and_allows_filename_mode() {
        assert_eq!(extract_rehydratable_word("xin hoa", false).as_deref(), Some("hoa"));
        assert_eq!(extract_rehydratable_word("foo_bar", false), None);
        assert_eq!(extract_rehydratable_word("01_bao", true).as_deref(), Some("bao"));
        assert_eq!(extract_rehydratable_word("01.Ke", true).as_deref(), Some("Ke"));
        assert_eq!(extract_rehydratable_word("test.gif", false), None);
        assert_eq!(extract_rehydratable_word("user@mail", false), None);
        assert_eq!(extract_rehydratable_word("@Thu", true).as_deref(), Some("Thu"));
        assert_eq!(extract_rehydratable_word("foo@bar", true), None);
        assert_eq!(extract_rehydratable_word("123abc", false), None);
        assert_eq!(extract_rehydratable_word("C:\\Users\\abc", false), None);
        assert_eq!(extract_rehydratable_word("std::vec", false), None);
        assert_eq!(extract_rehydratable_word("https://abc", false), None);
        assert_eq!(extract_rehydratable_word("abcdefgh", false), None); // > 7 chars
    }

    #[test]
    fn sanitize_macro_strips_illegal_filename_chars() {
        assert_eq!(
            sanitize_macro_for_filename("a/b:c*d?e\"f<g>h|i\nline2"),
            "a b c d e f g h i line2"
        );
        assert_eq!(sanitize_macro_for_filename("///leading"), "leading");
        assert_eq!(sanitize_macro_for_filename("clean name"), "clean name");
    }

    #[test]
    fn qwerty_decoder_matrix_covers_shift_capslock_numbers_and_symbols() {
        assert_eq!(vk_to_us_qwerty_with_mods(b'A' as u16, false, false), Some('a'));
        assert_eq!(vk_to_us_qwerty_with_mods(b'A' as u16, true, false), Some('A'));
        assert_eq!(vk_to_us_qwerty_with_mods(b'A' as u16, false, true), Some('A'));
        assert_eq!(vk_to_us_qwerty_with_mods(b'A' as u16, true, true), Some('a'));
        assert_eq!(vk_to_us_qwerty_with_mods(b'1' as u16, false, true), Some('1'));
        assert_eq!(vk_to_us_qwerty_with_mods(b'1' as u16, true, false), Some('!'));
        assert_eq!(vk_to_us_qwerty_with_mods(b'2' as u16, true, false), Some('@'));
        assert_eq!(vk_to_us_qwerty_with_mods(0xBA, false, false), Some(';'));
        assert_eq!(vk_to_us_qwerty_with_mods(0xBA, true, false), Some(':'));
        assert_eq!(vk_to_us_qwerty_with_mods(0xBD, false, false), Some('-'));
        assert_eq!(vk_to_us_qwerty_with_mods(0xBD, true, false), Some('_'));
        assert_eq!(vk_to_us_qwerty_with_mods(0xDB, false, false), Some('['));
        assert_eq!(vk_to_us_qwerty_with_mods(0xDB, true, false), Some('{'));
        assert_eq!(vk_to_us_qwerty_with_mods(0x6E, false, false), Some('.'));
        assert_eq!(vk_to_us_qwerty_with_mods(0x6F, false, false), Some('/'));
        assert_eq!(vk_to_us_qwerty_with_mods(VK_LEFT.0, false, false), None);
    }

    #[test]
    fn telex_modern_and_classic_sentences_and_recent_engine_fixes() {
        let mut h = VirtualHost::new(AppConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            ..Default::default()
        });
        h.type_str(
            "Tieengs Vieetj raats thus vij, giwx gifn banr sawcs, giwax giwongf, suees, ngoefo ngoafo, khuyru, thurow! ",
        );
        assert_eq!(
            h.text(),
            "Tiếng Việt rất thú vị, giữ gìn bản sắc, giữa giường, suế, ngoèo ngoào, khuỷu, thuở! "
        );

        // Modern vs Classic tone placement
        h.clear();
        h.type_str("hoaf hoas khoer thuys tuyf ");
        assert_eq!(h.text(), "hoà hoá khoẻ thuý tuỳ ");

        let mut hc = VirtualHost::new(AppConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Classic,
            ..Default::default()
        });
        hc.type_str("hoaf hoas khoer thuys tuyf ");
        assert_eq!(hc.text(), "hòa hóa khỏe thúy tùy ");
    }

    #[test]
    fn simple_telex_quick_telex_vni_and_bracket_shortcuts() {
        // SimpleTelex: standalone w stays w, uw/ow/aw still transform
        let mut st = VirtualHost::new(AppConfig {
            method: InputMethod::SimpleTelex,
            quick_telex: true,
            ..Default::default()
        });
        st.type_str("w ww ccao gga kki nna ppa qqa tta gg dduwowcj ");
        assert_eq!(st.text(), "w ww chao gia khi nga pha qua tha gg được ");

        // VNI: full Vietnamese + tone clear `0` + double-tap undo + bare digits passthrough
        let mut vni = VirtualHost::new(AppConfig {
            method: InputMethod::Vni,
            tone_style: ToneStyle::Modern,
            ..Default::default()
        });
        vni.type_str("Tie6ng1 Vie6t5 d9uo7c5 nguo7i2 hoa2 vie6t50 d9uo7c50 a66 2026 ");
        assert_eq!(vni.text(), "Tiếng Việt được người hoà viêt đươc a6 2026 ");

        // Extended Telex brackets `[` -> `ư`, `]` -> `ơ`, `{` -> `Ư`, `}` -> `Ơ` + undo
        let mut br = VirtualHost::new(AppConfig {
            method: InputMethod::Telex,
            bracket_shortcuts: true,
            ..Default::default()
        });
        br.type_str("ng[]if {] [[ ]] ");
        assert_eq!(br.text(), "người Ươ [ ] ");
    }

    #[test]
    fn fast_passthrough_and_minimal_diff_avoid_unnecessary_sendinput() {
        let mut h = VirtualHost::new(AppConfig::default());
        // Plain letters before any diacritic MUST pass through natively (0 synthetic emits!)
        h.type_str("tie");
        assert_eq!(h.text(), "tie");
        assert_eq!(h.synthetic_emits, 0);
        assert_eq!(h.native_passthroughs, 3);

        // `e` turns `tie` -> `tiê`: minimal diff deletes ONLY 1 char (`e`), not all 3!
        h.type_str("e");
        assert_eq!(h.text(), "tiê");
        assert_eq!(h.synthetic_emits, 1);
        assert_eq!(h.synthetic_backspaces, 1);

        // `n`, `g` pass through natively
        h.type_str("ng");
        assert_eq!(h.text(), "tiêng");
        assert_eq!(h.synthetic_emits, 1);

        // `s` turns `tiêng` -> `tiếng`: deletes 3 (`êng`), not 5!
        h.type_str("s");
        assert_eq!(h.text(), "tiếng");
        assert_eq!(h.synthetic_emits, 2);
        assert_eq!(h.synthetic_backspaces, 1 + 3);

        // Space on an already-valid word passes through natively (0 extra synthetic emits!)
        let emits_before_space = h.synthetic_emits;
        h.type_str(" ");
        assert_eq!(h.text(), "tiếng ");
        assert_eq!(h.synthetic_emits, emits_before_space);
    }

    #[test]
    fn english_auto_restore_code_url_path_email_undo_and_esc() {
        let mut h = VirtualHost::new(AppConfig {
            method: InputMethod::Telex,
            auto_restore_english: true,
            english_dict_override: true,
            esc_restore_raw: true,
            ..Default::default()
        });
        h.type_str("Windows usize loop test password software buffer error array diff boxes tested ");
        assert_eq!(
            h.text(),
            "Windows usize loop test password software buffer error array diff boxes tested "
        );

        h.clear();
        h.type_str("foo_bar_baz 0xDEAD_BEEF 100ms test.gif https://github.com/ultikey user@domain.com std::vec ");
        assert_eq!(
            h.text(),
            "foo_bar_baz 0xDEAD_BEEF 100ms test.gif https://github.com/ultikey user@domain.com std::vec "
        );

        // Double-tap undo + z tone clear + Esc raw restore
        h.clear();
        h.type_str("aaa eee ooo ddd ass ww giww tieengsz vieetjz dduwowcjz ");
        assert_eq!(h.text(), "aa ee oo dd as w giw tiêng viêt đươc ");

        h.clear();
        h.type_str("vieetj\x1b ");
        assert_eq!(h.text(), "vieetj ");

        // Esc on untransformed word must NOT be eaten
        h.clear();
        h.type_str("abc");
        let eaten = h.send_key(VK_ESCAPE.0, None, false, false);
        assert!(!eaten, "Esc on plain untransformed word must pass through");
    }

    #[test]
    fn cursor_navigation_selection_mouse_click_backspace_and_rehydration() {
        let mut h = VirtualHost::new(AppConfig {
            method: InputMethod::Telex,
            tone_style: ToneStyle::Classic,
            ..Default::default()
        });

        // 1. Mid-composition Left x2 + insert X (`tiêng` -> `tiêXng`)
        h.type_str("tieeng");
        h.send_key(VK_LEFT.0, None, false, false);
        h.send_key(VK_LEFT.0, None, false, false);
        h.type_str("X");
        assert_eq!(h.text(), "tiêXng");
        assert_eq!(h.caret, 4);

        // 2. Mid-composition Home & End
        h.clear();
        h.type_str("vieetj");
        h.send_key(VK_HOME.0, None, false, false);
        h.type_str("Tieengs ");
        h.send_key(VK_END.0, None, false, false);
        h.type_str(" Nam");
        assert_eq!(h.text(), "Tiếng việt Nam");
        assert_eq!(h.caret, 14);

        // 3. Auto-restore word + Left arrow restores raw BEFORE moving cursor!
        h.clear();
        h.type_str("telex");
        h.send_key(VK_LEFT.0, None, false, false);
        assert_eq!(h.text(), "telex");
        assert_eq!(h.caret, 4);

        // 4. Cursor return + re-hydration (`hoa nha` -> Left x4 -> `f` -> `hòa nha`)
        h.clear();
        h.type_str("hoa nha");
        for _ in 0..4 {
            h.send_key(VK_LEFT.0, None, false, false);
        }
        h.type_str("f");
        assert_eq!(h.text(), "hòa nha");
        assert_eq!(h.caret, 3);

        // 5. Mid-word cursor MUST NOT re-hydrate (`da|ta ` + `s` -> `dasta `, NOT `dáta `)
        h.clear();
        h.type_str("data ");
        assert_eq!(h.text(), "data ");
        h.mouse_click(2);
        h.type_str("s");
        assert_eq!(h.text(), "dasta ");

        // 6. Shift+Left selection replace (`Tiếng Anh` -> select `Anh` -> `Vieetj` -> `Tiếng Việt`)
        h.clear();
        h.type_str("Tieengs Anh");
        for _ in 0..3 {
            h.send_key(VK_LEFT.0, None, false, true);
        }
        h.type_str("Vieetj");
        assert_eq!(h.text(), "Tiếng Việt");

        // 7. Mouse click mid-composition (`Xin chao` -> click pos 4 -> `kinhs ` -> `Xin kính chao`)
        h.clear();
        h.type_str("Xin chao");
        h.mouse_click(4);
        h.type_str("kinhs ");
        assert_eq!(h.text(), "Xin kính chao");
        assert_eq!(h.caret, 9);

        // 8. Backspace 1-to-1 fast path & retype (`dduwowcj<BS>c nguwowif<BS>i`)
        h.clear();
        h.type_str("dduwowcj");
        let emits_before_bs = h.synthetic_emits;
        h.type_str("\x08");
        assert_eq!(h.text(), "đượ");
        assert_eq!(
            h.synthetic_emits, emits_before_bs,
            "1-to-1 Backspace must pass through natively"
        );
        h.type_str("c nguwowif\x08i");
        assert_eq!(h.text(), "được người");
    }

    #[test]
    fn explorer_folder_rename_filename_mode_and_illegal_chars() {
        let mut h = VirtualHost::new(AppConfig::default());
        h.in_shell_rename = true;

        h.type_str("_Taif lieeuj 01_Duwj_ans_mowis 01.Kees hoachj @Thuw mucj 2026Baos caos");
        assert_eq!(
            h.text(),
            "_Tài liệu 01_Dự_án_mới 01.Kế hoạch @Thư mục 2026Báo cáo"
        );

        // Extension shield after digit-dot (`01.rar` stays `01.rar`, not `01.rả`)
        h.clear();
        h.type_str("01.rar ");
        assert_eq!(h.text(), "01.rar ");

        // Illegal filename char `:` must NOT be eaten and must NOT poison next word
        h.clear();
        h.type_str("Thuw ");
        let eaten = h.send_key(0xBA, Some(':'), false, false);
        assert!(!eaten);
        // Simulate Explorer rejecting `:` (do not keep `:` in buffer)
        h.backspace_once();
        h.type_str("mucj");
        assert_eq!(h.text(), "Thư mục");

        // Macro containing `/` and `\n` is sanitized cleanly in filename mode
        h.clear();
        h.state
            .app_cfg
            .macros
            .insert(";bad".to_string(), "A/B:C\nD".to_string());
        h.type_str(";bad ");
        assert_eq!(h.text(), "A B C D ");
    }

    #[test]
    fn macros_cursor_multiline_punctuation_and_disabled() {
        let mut cfg = AppConfig::default();
        cfg.macros.insert(";vn".to_string(), "Việt Nam".to_string());
        cfg.macros.insert(";div".to_string(), "<div>{cursor}</div>".to_string());
        cfg.macros.insert(";ml".to_string(), "Dòng 1\nDòng 2".to_string());
        cfg.macros_enabled = true;
        cfg.macro_on_punctuation = true;

        let mut h = VirtualHost::new(cfg);

        // Space + punctuation macro expansion
        h.type_str(";vn ;vn.");
        assert_eq!(h.text(), "Việt Nam Việt Nam.");

        // `{cursor}` macro swallows Space and positions caret inside `<div>|</div>`
        h.clear();
        h.type_str(";div ");
        assert_eq!(h.text(), "<div></div>");
        assert_eq!(h.caret, 5);
        h.type_str("hi");
        assert_eq!(h.text(), "<div>hi</div>");

        // Multiline macro swallows Enter
        h.clear();
        h.type_str(";ml\n");
        assert_eq!(h.text(), "Dòng 1\nDòng 2");

        // Disabled macros stay literal
        h.clear();
        h.state.app_cfg.macros_enabled = false;
        h.type_str(";vn ");
        assert_eq!(h.text(), ";vn ");
    }

    #[test]
    fn smart_app_switch_per_app_method_password_and_modifiers() {
        let mut cfg = AppConfig {
            smart_app_switch: true,
            ..Default::default()
        };
        cfg.app_methods.insert("vniapp.exe".to_string(), InputMethod::Vni);
        let mut h = VirtualHost::new(cfg);

        // Switching to `code.exe` (in default english_apps) auto-disables Vietnamese
        h.switch_app("code.exe");
        assert!(!h.state.engine.config.enabled);
        h.type_str("tieengs ");
        assert_eq!(h.text(), "tieengs ");

        // Switching back to `notepad.exe` re-enables Vietnamese
        h.clear();
        h.switch_app("notepad.exe");
        assert!(h.state.engine.config.enabled);
        h.type_str("tieengs ");
        assert_eq!(h.text(), "tiếng ");

        // Per-app input method override (`vniapp.exe` -> VNI)
        h.clear();
        h.switch_app("vniapp.exe");
        assert_eq!(h.state.engine.config.method, InputMethod::Vni);
        h.type_str("tie6ng1 ");
        assert_eq!(h.text(), "tiếng ");

        // Password / readonly field always bypasses Vietnamese engine
        h.clear();
        h.switch_app("notepad.exe");
        h.password_or_readonly = true;
        h.type_str("tieengs");
        assert_eq!(h.text(), "tieengs");
        assert_eq!(h.synthetic_emits, 0);

        // Ctrl/Alt/Win shortcut resets buffer and passes through
        h.clear();
        h.password_or_readonly = false;
        h.type_str("tie");
        assert!(h.state.is_composing());
        let eaten = h.send_key(b'C' as u16, Some('c'), true, false);
        assert!(!eaten);
        assert!(!h.state.is_composing());
    }

    #[test]
    fn win32_edit_password_readonly_and_multiline_surrounding_text_real_hwnd() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE,
            WS_OVERLAPPED,
        };
        const EM_SETSEL: u32 = 0x00B1;
        const ES_MULTILINE: u32 = 0x0004;

        let edit_cls: Vec<u16> = "Edit\0".encode_utf16().collect();
        let text: Vec<u16> = "Dòng 1\r\nxin hoa\0".encode_utf16().collect();
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows_core::PCWSTR(edit_cls.as_ptr()),
                windows_core::PCWSTR(text.as_ptr()),
                WINDOW_STYLE(WS_OVERLAPPED.0 | ES_MULTILINE),
                0,
                0,
                240,
                80,
                None,
                None,
                None,
                None,
            )
            .expect("Edit HWND must be created");

            assert!(is_win32_edit_hwnd(hwnd));
            assert!(!is_win32_edit_password_or_readonly(hwnd));

            // Caret at end of line 2 ("Dòng 1\r\nxin hoa" = 15 UTF-16 units)
            let end_pos = "Dòng 1\r\nxin hoa".encode_utf16().count();
            let _ = SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(end_pos)), Some(LPARAM(end_pos as isize)));
            assert_eq!(read_win32_edit_word_before_caret(hwnd, false).as_deref(), Some("hoa"));

            // Caret mid-word ("xin h|oa" = 13) must refuse re-hydration
            let mid_pos = end_pos - 2;
            let _ = SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(mid_pos)), Some(LPARAM(mid_pos as isize)));
            assert_eq!(read_win32_edit_word_before_caret(hwnd, false), None);

            // Non-empty selection must refuse re-hydration
            let _ = SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(12)), Some(LPARAM(end_pos as isize)));
            assert_eq!(read_win32_edit_word_before_caret(hwnd, false), None);
            let _ = DestroyWindow(hwnd);

            // Password Edit must be detected and bypassed
            let pw = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows_core::PCWSTR(edit_cls.as_ptr()),
                windows_core::PCWSTR(text.as_ptr()),
                WINDOW_STYLE(WS_OVERLAPPED.0 | ES_PASSWORD),
                0,
                0,
                160,
                24,
                None,
                None,
                None,
                None,
            )
            .expect("Password Edit must be created");
            assert!(!is_win32_edit_hwnd(pw));
            assert!(is_win32_edit_password_or_readonly(pw));
            let _ = DestroyWindow(pw);

            // Read-only Edit must be detected and bypassed
            let ro = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows_core::PCWSTR(edit_cls.as_ptr()),
                windows_core::PCWSTR(text.as_ptr()),
                WINDOW_STYLE(WS_OVERLAPPED.0 | ES_READONLY),
                0,
                0,
                160,
                24,
                None,
                None,
                None,
                None,
            )
            .expect("Read-only Edit must be created");
            assert!(!is_win32_edit_hwnd(ro));
            assert!(is_win32_edit_password_or_readonly(ro));
            let _ = DestroyWindow(ro);
        }
    }

    #[test]
    fn ctrl_shift_tap_tracker_fires_on_clean_tap_and_ignores_chords() {
        const LCTRL: u16 = 0xA2;
        const LSHIFT: u16 = 0xA0;
        const LALT: u16 = 0xA4;

        let mut t = CtrlShiftTapTracker::default();

        // 1. Clean LCtrl -> LShift -> release LShift -> release LCtrl => fires EXACTLY ONCE
        t.on_key_down(LCTRL, false, false, false, false);
        t.on_key_down(LSHIFT, true, false, false, false);
        assert!(t.on_key_up(LSHIFT, true, true, false, false));
        assert!(!t.on_key_up(LCTRL, true, false, false, false));

        // 2. Clean LShift -> LCtrl -> release LCtrl -> release LShift => fires EXACTLY ONCE
        t.on_key_down(LSHIFT, false, false, false, false);
        t.on_key_down(LCTRL, false, true, false, false);
        assert!(t.on_key_up(LCTRL, true, true, false, false));
        assert!(!t.on_key_up(LSHIFT, false, true, false, false));

        // 3. Ctrl+Shift+C must NEVER fire
        t.on_key_down(LCTRL, false, false, false, false);
        t.on_key_down(LSHIFT, true, false, false, false);
        t.on_key_down(b'C' as u16, true, true, false, false);
        assert!(!t.on_key_up(b'C' as u16, true, true, false, false));
        assert!(!t.on_key_up(LSHIFT, true, true, false, false));
        assert!(!t.on_key_up(LCTRL, true, false, false, false));

        // 4. Ctrl+Shift+Left (word selection) must NEVER fire
        t.on_key_down(LCTRL, false, false, false, false);
        t.on_key_down(LSHIFT, true, false, false, false);
        t.on_key_down(VK_LEFT.0, true, true, false, false);
        assert!(!t.on_key_up(VK_LEFT.0, true, true, false, false));
        t.on_key_down(VK_LEFT.0, true, true, false, false);
        assert!(!t.on_key_up(VK_LEFT.0, true, true, false, false));
        assert!(!t.on_key_up(LSHIFT, true, true, false, false));
        assert!(!t.on_key_up(LCTRL, true, false, false, false));

        // 5. Ctrl+Shift+Alt must NEVER fire
        t.on_key_down(LCTRL, false, false, false, false);
        t.on_key_down(LSHIFT, true, false, false, false);
        t.on_key_down(LALT, true, true, false, false);
        assert!(!t.on_key_up(LALT, true, true, true, false));
        assert!(!t.on_key_up(LSHIFT, true, true, false, false));
        assert!(!t.on_key_up(LCTRL, true, false, false, false));

        // 6. Ctrl+Shift + mouse click while held MUST NOT fire
        t.on_key_down(LCTRL, false, false, false, false);
        t.on_key_down(LSHIFT, true, false, false, false);
        t.on_mouse_click(true, true);
        assert!(!t.on_key_up(LSHIFT, true, true, false, false));
        assert!(!t.on_key_up(LCTRL, true, false, false, false));

        // 7. Plain mouse click (e.g. clicking UI button or Notepad) MUST NOT block next Ctrl+Shift tap!
        t.on_mouse_click(false, false);
        t.on_key_down(LCTRL, false, false, false, false);
        t.on_key_down(LSHIFT, true, false, false, false);
        assert!(t.on_key_up(LSHIFT, true, true, false, false));
        assert!(!t.on_key_up(LCTRL, true, false, false, false));
    }

    #[test]
    fn chrome_edge_excel_autocomplete_fix_clears_inline_suggestion_cleanly() {
        assert!(is_autocomplete_host_class("Chrome_WidgetWin_1"));
        assert!(is_autocomplete_host_class("MozillaWindowClass"));
        assert!(is_autocomplete_host_class("XLMAIN"));
        assert!(!is_autocomplete_host_class("Notepad"));
        assert!(!is_autocomplete_host_class("CabinetWClass"));

        // Simulate Chrome omnibox where typing `go` shows highlighted inline suggestion `go[ogle.com]`
        let mut h = VirtualHost::new(AppConfig {
            fix_autocomplete: true,
            ..Default::default()
        });
        h.fg_class = "Chrome_WidgetWin_1".to_string();
        h.type_str("go");
        // Inject highlighted inline autocomplete suffix `[ogle.com]` after caret (caret=2, sel_anchor=10)
        for c in "ogle.com".chars() {
            h.buf.push(c);
        }
        h.sel_anchor = Some(h.buf.len());
        // Now press `o` -> must wipe `[ogle.com]` via `' '`+`BS`, then replace `o` with `ô` -> exact `"gô"`!
        h.type_str("o");
        assert_eq!(h.text(), "gô");
        assert_eq!(h.autocomplete_clears, 1);

        // On Notepad, fix_autocomplete does NOT fire even when enabled
        h.clear();
        h.fg_class = "Notepad".to_string();
        h.type_str("goo");
        assert_eq!(h.text(), "gô");
        assert_eq!(h.autocomplete_clears, 0);

        // When disabled, even Chrome does NOT prepend autocomplete clear
        h.clear();
        h.fg_class = "Chrome_WidgetWin_1".to_string();
        h.state.app_cfg.fix_autocomplete = false;
        h.type_str("goo");
        assert_eq!(h.text(), "gô");
        assert_eq!(h.autocomplete_clears, 0);
    }

    #[test]
    fn auto_capitalize_sentence_after_period_bang_question_and_enter() {
        let mut h = VirtualHost::new(AppConfig {
            auto_capitalize_sentence: true,
            ..Default::default()
        });

        h.type_str("xin chaof. hoom nay! toots? tuyeetj\ndongf hai\ndduwowcj");
        assert_eq!(
            h.text(),
            "xin chào. Hôm nay! Tốt? Tuyệt\nDòng hai\nĐược"
        );

        // Code/extensions (`test.gif`, `1.2 a`) must NOT auto-capitalize
        h.clear();
        h.type_str("test.gif 1.2 a");
        assert_eq!(h.text(), "test.gif 1.2 a");

        // Backspace after `. ` cancels pending capitalization
        h.clear();
        h.type_str("xong. \x08a");
        assert_eq!(h.text(), "xong.a");

        // Never auto-capitalizes inside Explorer folder rename boxes
        h.clear();
        h.in_shell_rename = true;
        h.type_str("01.baos caos");
        assert_eq!(h.text(), "01.báo cáo");
    }

    #[test]
    fn macros_in_english_mode_and_fast_clipboard_paste_hints() {
        let mut cfg = AppConfig {
            enabled: false,
            macros_enabled: true,
            macros_in_english: true,
            macro_paste_clipboard: true,
            ..Default::default()
        };
        cfg.macros.insert(";vn".to_string(), "Việt Nam".to_string());
        cfg.macros.insert(
            ";long".to_string(),
            "Cộng hòa xã hội chủ nghĩa Việt Nam".to_string(),
        );
        cfg.macros
            .insert(";cur".to_string(), "<section>{cursor}</section>".to_string());

        let mut h = VirtualHost::new(cfg);
        assert!(!h.state.engine.config.enabled);

        // Normal English words stay completely untouched in E mode, while macros expand!
        h.type_str("tieengs ;vn ;long ");
        assert_eq!(
            h.text(),
            "tieengs Việt Nam Cộng hòa xã hội chủ nghĩa Việt Nam "
        );
        // Short macro `;vn` (8 chars) uses SendInput; long macro `;long` (>=20 chars) triggers fast clipboard paste!
        assert_eq!(h.clipboard_pastes, 1);

        // `{cursor}` macro keeps deterministic SendInput + VK_LEFT (never uses clipboard paste)
        h.clear();
        h.type_str(";cur ");
        assert_eq!(h.text(), "<section></section>");
        assert_eq!(h.caret, 9);
        assert_eq!(h.clipboard_pastes, 0);

        // Turning `macros_in_english = false` leaves `;vn ` literal in E mode
        h.clear();
        h.state.app_cfg.macros_in_english = false;
        h.type_str(";vn ");
        assert_eq!(h.text(), ";vn ");
    }

    #[test]
    fn non_us_layout_bypass_and_fjzw_consonants_through_virtual_host() {
        assert!(is_us_or_vi_layout(0x0409_0409)); // EN-US
        assert!(is_us_or_vi_layout(0x042A_042A)); // VI-VN
        assert!(is_us_or_vi_layout(0)); // unknown fallback
        assert!(!is_us_or_vi_layout(0x0411_0411)); // Japanese
        assert!(!is_us_or_vi_layout(0x0412_0412)); // Korean
        assert!(!is_us_or_vi_layout(0x040C_040C)); // French

        let mut h = VirtualHost::new(AppConfig {
            allow_fjzw_consonants: true,
            disable_on_non_us_layout: true,
            ..Default::default()
        });

        // On US layout: f, j, z initials accept Vietnamese diacritics
        h.type_str("fas jowf zoos ");
        assert_eq!(h.text(), "fá jờ zố ");

        // On Japanese/Korean layout: full Vietnamese bypass (zero synthetic emits)
        h.clear();
        h.non_us_layout_bypass = true;
        h.type_str("tieengs vieetj ");
        assert_eq!(h.text(), "tieengs vieetj ");
        assert_eq!(h.synthetic_emits, 0);
    }

    #[test]
    fn win_space_only_intercepted_when_winspace_hotkey_selected() {
        // Win+Space MUST match ONLY when AppToggleHotkey::WinSpace is configured
        assert!(matches_win_space_pure(
            AppToggleHotkey::WinSpace,
            false,
            false,
            false,
            true
        ));
        assert!(!matches_win_space_pure(
            AppToggleHotkey::WinSpace,
            true,
            false,
            false,
            true
        ));
        // Other toggle hotkeys MUST leave Win+Space free for Windows keyboard layout switching
        for hk in [
            AppToggleHotkey::CtrlShift,
            AppToggleHotkey::AltZ,
            AppToggleHotkey::CtrlAltZ,
            AppToggleHotkey::CtrlShiftZ,
            AppToggleHotkey::Disabled,
        ] {
            assert!(
                !matches_win_space_pure(hk, false, false, false, true),
                "Win+Space must NOT be hijacked when hotkey is {hk:?}"
            );
        }
    }

    #[test]
    fn held_shift_vks_release_and_chrome_window_filter() {
        assert_eq!(held_shift_vks_to_release(false, false), Vec::<u16>::new());
        assert_eq!(held_shift_vks_to_release(true, false), vec![VK_LSHIFT.0]);
        assert_eq!(held_shift_vks_to_release(false, true), vec![VK_RSHIFT.0]);
        assert_eq!(
            held_shift_vks_to_release(true, true),
            vec![VK_LSHIFT.0, VK_RSHIFT.0]
        );

        // Taskbar/tray/overlay chrome must NOT overwrite active app host_exe
        assert!(is_ignored_chrome_window_class("Shell_TrayWnd"));
        assert!(is_ignored_chrome_window_class("NotifyIconOverflowWindow"));
        assert!(is_ignored_chrome_window_class("UltiKeyModernTrayFlyoutClass"));
        assert!(is_ignored_chrome_window_class("UltiKeySnipOverlayClass"));
        assert!(is_ignored_chrome_window_class("UltiKeyVeOsdClass"));
        // Normal typing hosts MUST sync immediately
        assert!(!is_ignored_chrome_window_class("Notepad"));
        assert!(!is_ignored_chrome_window_class("WordPadClass"));
        assert!(!is_ignored_chrome_window_class("Chrome_WidgetWin_1"));
        assert!(!is_ignored_chrome_window_class("CabinetWClass"));
    }

    #[test]
    fn tracked_modifiers_bridge_fast_zero_ms_ctrl_alt_s_chord() {
        let mut tm = TrackedModifiers::default();
        // Fast chord where GetAsyncKeyState hasn't updated yet (all false)
        tm.on_key_down(0xA2); // LCtrl
        tm.on_key_down(0xA4); // LAlt
        let (c, s, a, w) = tm.effective(false, false, false, false, false);
        assert!(c && a && !s && !w);
        // Keyup clears immediately
        tm.on_key_up(0xA4);
        tm.on_key_up(0xA2);
        let (c2, s2, a2, w2) = tm.effective(false, false, false, false, false);
        assert!(!c2 && !a2 && !s2 && !w2);
        // LLKHF_ALTDOWN also guarantees Alt detection
        let (c3, _, a3, _) = tm.effective(true, false, false, false, true);
        assert!(c3 && a3);
    }
}
