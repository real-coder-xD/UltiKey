// Rust | crates/ultikey-tsf/src/text_service.rs | Standalone zero-daemon Windows TSF Vietnamese IME

use crate::display_attr::{
    UltiKeyDisplayAttributeInfo, UltiKeyEnumDisplayAttributeInfo, register_display_attribute_atom,
};
use crate::edit_session::{
    CompositionSlot, EditOp, UltiKeyEditSession, clear_focused_win32_edit_selection,
    count_visible_floating_ime_popups_global, has_visible_dedicated_comp_popup, hwnd_class_name,
    is_protected_inline_hwnd, is_shell_rename_edit_hwnd, is_transitory_floating_context,
    is_windows_illegal_filename_char, resolve_target_hwnd, sanitize_macro_for_filename,
    win32_edit_get_sel, win32_edit_has_selection,
};
#[cfg(test)]
use crate::edit_session::{clear_win32_edit_selection_for_hwnd, is_win32_edit_hwnd};
use crate::guid::{GUID_PRESERVEDKEY_ALT_Z, GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT};
use std::cell::RefCell;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};
use ultikey_core::app_memory::{default_app_states_path, get_app_state, set_app_state};
use ultikey_core::config::{AppConfig, AppToggleHotkey, MacroContext};
use ultikey_core::logger::{LogLevel, extract_panic_message, log_line};
use ultikey_core::{InputMethod, TypingEngine};
use windows::Win32::Foundation::{E_INVALIDARG, HGLOBAL, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MapVirtualKeyW,
    SendInput, VIRTUAL_KEY, VK_ADD, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DECIMAL, VK_DIVIDE,
    VK_ESCAPE, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_MULTIPLY, VK_OEM_1,
    VK_OEM_2, VK_OEM_3, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA, VK_OEM_MINUS,
    VK_OEM_PERIOD, VK_OEM_PLUS, VK_PACKET, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN,
    VK_SHIFT, VK_SPACE, VK_SUBTRACT, VK_TAB,
};
use windows::Win32::UI::TextServices::{
    IEnumTfDisplayAttributeInfo, ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl,
    ITfContext, ITfDisplayAttributeInfo, ITfDisplayAttributeProvider,
    ITfDisplayAttributeProvider_Impl, ITfDocumentMgr, ITfKeyEventSink, ITfKeyEventSink_Impl,
    ITfKeystrokeMgr, ITfSource, ITfTextInputProcessor, ITfTextInputProcessor_Impl,
    ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl, ITfThreadMgr, ITfThreadMgrEventSink,
    ITfThreadMgrEventSink_Impl, TF_CONTEXT_EDIT_CONTEXT_FLAGS, TF_ES_READ, TF_ES_READWRITE,
    TF_ES_SYNC, TF_INVALID_COOKIE, TF_MOD_ALT, TF_MOD_CONTROL, TF_MOD_SHIFT, TF_PRESERVEDKEY,
    TS_SD_READONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetMessageExtraInfo, IsWindow, PostMessageW, WM_APP, WM_KEYDOWN, WM_KEYUP,
};
#[cfg(test)]
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
use windows_core::{BOOL, ComObjectInterface, Interface, PCWSTR, Result, implement};

const TRAY_WINDOW_CLASS: &str = "UltiKeyModernTrayHiddenClass";
const WM_TRAY_VE_STATE: u32 = WM_APP + 54;
/// Magic `dwExtraInfo` tag ("UKSY") stamped onto all synthetic `SendInput` events emitted by
/// UltiKey so `ITfKeyEventSink::OnTestKeyDown` / `OnKeyDown` immediately pass them through
/// without re-entering composition or cancelling the active word buffer.
pub(crate) const ULTIKEY_SYNTHETIC_EXTRA_INFO: usize = 0x554B_5359;
#[cfg(test)]
const ES_READONLY: u32 = 0x0800;

fn hotkey_to_preserved_key(hk: AppToggleHotkey) -> Option<TF_PRESERVEDKEY> {
    match hk {
        AppToggleHotkey::AltZ => Some(TF_PRESERVEDKEY {
            uVKey: 0x5A,
            uModifiers: TF_MOD_ALT,
        }),
        AppToggleHotkey::CtrlAltZ => Some(TF_PRESERVEDKEY {
            uVKey: 0x5A,
            uModifiers: TF_MOD_CONTROL | TF_MOD_ALT,
        }),
        AppToggleHotkey::CtrlShiftZ => Some(TF_PRESERVEDKEY {
            uVKey: 0x5A,
            uModifiers: TF_MOD_CONTROL | TF_MOD_SHIFT,
        }),
        AppToggleHotkey::Disabled => None,
    }
}

pub(crate) fn matches_app_toggle_hotkey_with_state(
    hk: AppToggleHotkey,
    vk: u16,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
) -> bool {
    if vk != 0x5A || win {
        return false;
    }
    match hk {
        AppToggleHotkey::AltZ => alt && !ctrl && !shift,
        AppToggleHotkey::CtrlAltZ => ctrl && alt && !shift,
        AppToggleHotkey::CtrlShiftZ => ctrl && shift && !alt,
        AppToggleHotkey::Disabled => false,
    }
}

fn matches_app_toggle_hotkey(hk: AppToggleHotkey, vk: u16) -> bool {
    if vk != 0x5A || hk == AppToggleHotkey::Disabled {
        return false;
    }
    let (ctrl, alt, shift, win) = unsafe {
        (
            (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0,
            (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0,
            (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0,
            (GetKeyState(VK_LWIN.0 as i32) as u16 & 0x8000) != 0
                || (GetKeyState(VK_RWIN.0 as i32) as u16 & 0x8000) != 0,
        )
    };
    matches_app_toggle_hotkey_with_state(hk, vk, ctrl, alt, shift, win)
}

/// Asynchronously notify `UltiKey.exe`'s tray window of the active app's V/E state (zero blocking).
/// `lparam` encodes `(sender_pid << 1) | user_toggled` (backwards-compatible with legacy `0`/`1`).
fn notify_tray_ve_state(vietnamese: bool, user_toggled: bool) {
    let cls_w: Vec<u16> = TRAY_WINDOW_CLASS
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR(cls_w.as_ptr()), PCWSTR::null()) {
            let pid = GetCurrentProcessId() as usize;
            let lp = ((pid << 1) | usize::from(user_toggled)) as isize;
            let _ = PostMessageW(
                Some(hwnd),
                WM_TRAY_VE_STATE,
                WPARAM(usize::from(vietnamese)),
                LPARAM(lp),
            );
        }
    }
}

/// Build balanced `SendInput` events for `VK_LEFT` caret placement, temporarily releasing any
/// physically held Shift key so `VK_LEFT` never turns into `Shift+Left` text selection.
pub(crate) fn build_left_arrow_sendinput_events(
    steps: usize,
    lshift_down: bool,
    rshift_down: bool,
) -> Vec<INPUT> {
    if steps == 0 {
        return Vec::new();
    }
    let clamped = steps.min(512);
    let mut inputs = Vec::with_capacity(clamped * 2 + 4);
    if lshift_down {
        push_vk_input(&mut inputs, VK_LSHIFT, true);
    }
    if rshift_down {
        push_vk_input(&mut inputs, VK_RSHIFT, true);
    }
    for _ in 0..clamped {
        push_vk_input(&mut inputs, VK_LEFT, false);
        push_vk_input(&mut inputs, VK_LEFT, true);
    }
    if lshift_down {
        push_vk_input(&mut inputs, VK_LSHIFT, false);
    }
    if rshift_down {
        push_vk_input(&mut inputs, VK_RSHIFT, false);
    }
    inputs
}

fn send_left_arrow_steps(steps: usize) {
    if steps == 0 {
        return;
    }
    let (lshift_down, rshift_down) = unsafe {
        (
            (GetKeyState(VK_LSHIFT.0 as i32) as u16 & 0x8000) != 0,
            (GetKeyState(VK_RSHIFT.0 as i32) as u16 & 0x8000) != 0,
        )
    };
    let inputs = build_left_arrow_sendinput_events(steps, lshift_down, rshift_down);
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn detect_host_exe_lower() -> Option<String> {
    let mut buf = [0u16; 512];
    let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if len == 0 {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..len]);
    let basename = full.rsplit(['\\', '/']).next()?;
    Some(basename.to_ascii_lowercase())
}

/// Read UTF-16 text from the Windows clipboard safely (only invoked when a matched macro uses `{clip}`).
fn read_clipboard_text_utf16() -> Option<String> {
    const CF_UNICODETEXT: u32 = 13;
    const MAX_CODE_UNITS: usize = 4096;

    let mut opened = false;
    for attempt in 0..2 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            opened = true;
            break;
        }
        if attempt == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    if !opened {
        return None;
    }

    unsafe {
        let result = (|| -> Option<String> {
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            if handle.0.is_null() {
                return None;
            }
            let hglobal = HGLOBAL(handle.0);
            let byte_len = GlobalSize(hglobal);
            if byte_len < 2 {
                return None;
            }
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let max_units = (byte_len / 2).min(MAX_CODE_UNITS);
            let slice = std::slice::from_raw_parts(ptr, max_units);
            let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
            let text = String::from_utf16_lossy(&slice[..end]);
            let _ = GlobalUnlock(hglobal);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

/// Expand macro lazily and return `(clean_text, left_arrow_steps, used_cursor_marker)`.
/// Uses `expand_macro_with_cursor` so literal `"{cursor}"` inside `{clip}` is never stripped.
fn expand_macro_lazy(cfg: &AppConfig, candidate: &str) -> Option<(String, usize, bool)> {
    if !cfg.macros_enabled {
        return None;
    }
    let has_cursor = cfg.macro_has_cursor(candidate);
    let (expanded, left_steps) = if cfg.macro_uses_clipboard(candidate) {
        let clip = read_clipboard_text_utf16();
        let ctx = MacroContext {
            clipboard: clip.as_deref(),
        };
        cfg.expand_macro_with_cursor(candidate, &ctx)?
    } else {
        cfg.expand_macro_with_cursor(candidate, &MacroContext::default())?
    };
    Some((
        expanded.replace("\r\n", "\n").replace('\r', "\n"),
        left_steps,
        has_cursor,
    ))
}

fn push_vk_input(inputs: &mut Vec<INPUT>, vk: VIRTUAL_KEY, key_up: bool) {
    let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) as u16 };
    let mut flags = if key_up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    if vk == VK_LEFT {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    inputs.push(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: ULTIKEY_SYNTHETIC_EXTRA_INFO,
            },
        },
    });
}

fn push_unicode_input(inputs: &mut Vec<INPUT>, unit: u16) {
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

/// Compute minimal character-level suffix diff `(delete_chars, insert_tail)` to transform `prev`
/// into `next` without re-sending unchanged leading characters.
pub(crate) fn compute_char_diff<'a>(prev: &str, next: &'a str) -> (usize, &'a str) {
    let mut common_chars = 0usize;
    let mut common_bytes = 0usize;
    for (a, b) in prev.chars().zip(next.chars()) {
        if a != b {
            break;
        }
        common_chars += 1;
        common_bytes += b.len_utf8();
    }
    let delete_chars = prev.chars().count().saturating_sub(common_chars);
    (delete_chars, &next[common_bytes..])
}

/// Build an atomic `SendInput` batch (`VK_BACK` × `delete_chars` + `KEYEVENTF_UNICODE` × `insert_tail`)
/// tagged with `ULTIKEY_SYNTHETIC_EXTRA_INFO` for CUAS non-inline legacy windows.
pub(crate) fn build_cuas_inline_diff_events(prev: &str, next: &str) -> (Vec<INPUT>, usize) {
    let (del_chars, ins_tail) = compute_char_diff(prev, next);
    let mut inputs = Vec::with_capacity(del_chars * 2 + ins_tail.len() * 2);
    for _ in 0..del_chars {
        push_vk_input(&mut inputs, VK_BACK, false);
        push_vk_input(&mut inputs, VK_BACK, true);
    }
    for unit in ins_tail.encode_utf16() {
        push_unicode_input(&mut inputs, unit);
    }
    (inputs, del_chars)
}

/// Build an atomic `SendInput` batch for multi-line macros:
/// - Characters are sent as `KEYEVENTF_UNICODE` (bypassing `VK` decoding cleanly with zero recursion).
/// - Every `\n` is sent as `Shift + Enter` so web/Electron/Lexical/Discord/Slack/Zalo chat inputs
///   insert a real line break without submitting the form, while Notepad & Word also insert a clean line break.
pub(crate) fn build_multiline_sendinput_events(text: &str) -> Vec<INPUT> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut inputs = Vec::with_capacity(normalized.len() * 2 + 16);
    for (idx, line) in normalized.split('\n').enumerate() {
        if idx > 0 {
            push_vk_input(&mut inputs, VK_LSHIFT, false);
            push_vk_input(&mut inputs, VK_RETURN, false);
            push_vk_input(&mut inputs, VK_RETURN, true);
            push_vk_input(&mut inputs, VK_LSHIFT, true);
        }
        for unit in line.encode_utf16() {
            push_unicode_input(&mut inputs, unit);
        }
    }
    inputs
}

#[cfg(test)]
thread_local! {
    static TEST_CUAS_INPUT_CAPTURE: RefCell<Option<Vec<INPUT>>> = const { RefCell::new(None) };
    static TEST_FORCE_FLOATING_COMP_POPUP: RefCell<bool> = const { RefCell::new(false) };
    static TEST_EXTRA_FLOATING_POPUP_COUNT: RefCell<usize> = const { RefCell::new(0) };
    static TEST_FORCE_SHELL_RENAME: RefCell<bool> = const { RefCell::new(false) };
    static TEST_SHIFT_OVERRIDE: RefCell<Option<bool>> = const { RefCell::new(None) };
}

fn is_shell_rename_target_hwnd(hwnd: HWND) -> bool {
    #[cfg(test)]
    if TEST_FORCE_SHELL_RENAME.with(|c| *c.borrow()) && crate::edit_session::is_win32_edit_hwnd(hwnd)
    {
        return true;
    }
    is_shell_rename_edit_hwnd(hwnd)
}

fn process_has_visible_comp_popup() -> bool {
    #[cfg(test)]
    if TEST_FORCE_FLOATING_COMP_POPUP.with(|c| *c.borrow()) {
        return true;
    }
    has_visible_dedicated_comp_popup()
}

fn desktop_floating_ime_popup_count() -> usize {
    #[cfg(test)]
    let extra = TEST_EXTRA_FLOATING_POPUP_COUNT.with(|c| *c.borrow());
    #[cfg(not(test))]
    let extra = 0usize;
    count_visible_floating_ime_popups_global().saturating_add(extra)
}

fn dispatch_cuas_sendinput(inputs: &[INPUT]) -> bool {
    #[cfg(test)]
    {
        let captured = TEST_CUAS_INPUT_CAPTURE.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(buf) = slot.as_mut() {
                buf.extend_from_slice(inputs);
                true
            } else {
                false
            }
        });
        if captured {
            return true;
        }
    }
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    sent == inputs.len() as u32
}
fn send_multiline_via_sendinput(text: &str) -> bool {
    let inputs = build_multiline_sendinput_events(text);
    if inputs.is_empty() {
        return true;
    }
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    sent == inputs.len() as u32
}

/// Build a balanced down+up `SendInput` pair to forward `VK_RETURN` or `VK_TAB` strictly AFTER
/// `OnKeyDown` finishes `CommitAndEnd`. Because Windows `GetMessageW` always drains sent/posted
/// `WM_IME_COMPOSITION` / `WM_IME_ENDCOMPOSITION` messages before hardware input (`QS_KEY`),
/// CUAS hosts (such as File Explorer's inline New Folder / Rename `Edit` box) are guaranteed to
/// commit the underlined word before receiving `Enter` or `Tab`.
pub(crate) fn build_commit_trigger_sendinput_events(vk: VIRTUAL_KEY) -> [INPUT; 2] {
    let mut inputs = Vec::with_capacity(2);
    push_vk_input(&mut inputs, vk, false);
    push_vk_input(&mut inputs, vk, true);
    [inputs[0], inputs[1]]
}

fn forward_commit_trigger_key(vk: VIRTUAL_KEY, orig_lparam: LPARAM) {
    let inputs = build_commit_trigger_sendinput_events(vk);
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent == inputs.len() as u32 {
        return;
    }
    // AppContainer / UWP fallback where SendInput is blocked by UIPI: post FIFO to the thread's
    // own focused HWND so WM_KEYDOWN/WM_KEYUP land strictly after CommitAndEnd.
    let focus = unsafe { GetFocus() };
    if !focus.0.is_null() {
        let scan_bits = if (orig_lparam.0 & 0x00FF_0000) != 0 {
            orig_lparam.0 & 0x01FF_0000
        } else {
            let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) as isize };
            (scan & 0xFF) << 16
        };
        let down_lp = LPARAM(scan_bits | 1);
        let up_lp = LPARAM(scan_bits | 1 | (0xC000_0000_u32 as isize));
        unsafe {
            let _ = PostMessageW(Some(focus), WM_KEYDOWN, WPARAM(vk.0 as usize), down_lp);
            let _ = PostMessageW(Some(focus), WM_KEYUP, WPARAM(vk.0 as usize), up_lp);
        }
    }
}

/// Standalone modifier key-downs that must NEVER prematurely commit an active composition
/// (e.g., pressing `Shift` mid-word while typing `UltiKey` or `Việt`).
#[inline]
fn is_standalone_modifier_vk(vk: u16) -> bool {
    vk == VK_SHIFT.0
        || vk == VK_LSHIFT.0
        || vk == VK_RSHIFT.0
        || vk == VK_CONTROL.0
        || vk == VK_LCONTROL.0
        || vk == VK_RCONTROL.0
        || vk == VK_MENU.0
        || vk == VK_LMENU.0
        || vk == VK_RMENU.0
        || vk == VK_LWIN.0
        || vk == VK_RWIN.0
        || vk == VK_CAPITAL.0
}

/// Keys remapped by Windows legacy Vietnamese layout `KBDVNTC.DLL` (`0x042A`):
/// - Top row `0..9`, `-`, `=`, `[`, `]` (otherwise outputs `ăâêộ̀̉̃́đ₫ươ`)
/// - Numpad `.` (`VK_DECIMAL = 0x6E`, next to `0` and `Enter` — otherwise outputs `,`)
#[inline]
fn is_kbdvntc_remapped_vk(vk: u16) -> bool {
    (0x30..=0x39).contains(&vk)
        || vk == VK_DECIMAL.0
        || vk == VK_OEM_MINUS.0
        || vk == VK_OEM_PLUS.0
        || vk == VK_OEM_4.0
        || vk == VK_OEM_6.0
}

/// Pure deterministic US-QWERTY virtual-key decoder (independent of active Windows keyboard layout
/// and immune to `KBDVNTC.DLL` dead-key / number-row / numpad-decimal remapping).
pub(crate) fn vk_to_us_qwerty_with_state(vk: u16, shift: bool, caps: bool) -> Option<char> {
    if (0x41..=0x5A).contains(&vk) {
        let base = (vk as u8) as char; // 'A'..='Z'
        return Some(if shift ^ caps {
            base
        } else {
            base.to_ascii_lowercase()
        });
    }

    if (0x30..=0x39).contains(&vk) {
        const UNSHIFTED: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
        const SHIFTED: [char; 10] = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
        let idx = (vk - 0x30) as usize;
        return Some(if shift { SHIFTED[idx] } else { UNSHIFTED[idx] });
    }

    // Numpad decimal & arithmetic operators (shift/capslock invariant on US QWERTY)
    match vk {
        x if x == VK_DECIMAL.0 => return Some('.'),
        x if x == VK_MULTIPLY.0 => return Some('*'),
        x if x == VK_ADD.0 => return Some('+'),
        x if x == VK_SUBTRACT.0 => return Some('-'),
        x if x == VK_DIVIDE.0 => return Some('/'),
        _ => {}
    }

    let pair = match vk {
        x if x == VK_OEM_MINUS.0 => ('-', '_'),
        x if x == VK_OEM_PLUS.0 => ('=', '+'),
        x if x == VK_OEM_4.0 => ('[', '{'),
        x if x == VK_OEM_6.0 => (']', '}'),
        x if x == VK_OEM_5.0 => ('\\', '|'),
        x if x == VK_OEM_1.0 => (';', ':'),
        x if x == VK_OEM_7.0 => ('\'', '"'),
        x if x == VK_OEM_COMMA.0 => (',', '<'),
        x if x == VK_OEM_PERIOD.0 => ('.', '>'),
        x if x == VK_OEM_2.0 => ('/', '?'),
        x if x == VK_OEM_3.0 => ('`', '~'),
        _ => return None,
    };

    Some(if shift { pair.1 } else { pair.0 })
}

fn vk_to_us_qwerty(vk: u16) -> Option<char> {
    let (shift, caps) = unsafe {
        let s = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
        #[cfg(test)]
        let s = TEST_SHIFT_OVERRIDE.with(|cell| cell.borrow().unwrap_or(s));
        let c = (GetKeyState(VK_CAPITAL.0 as i32) as u16 & 0x0001) != 0;
        (s, c)
    };
    vk_to_us_qwerty_with_state(vk, shift, caps)
}

struct ServiceState {
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    thread_mgr_sink_cookie: u32,
    active_preserved_key: Option<TF_PRESERVEDKEY>,
    slot: Rc<RefCell<CompositionSlot>>,
    app_cfg: AppConfig,
    cfg_path: PathBuf,
    cfg_mtime: Option<SystemTime>,
    app_states_path: PathBuf,
    app_states_mtime: Option<SystemTime>,
    remembered_enabled: Option<bool>,
    last_cfg_check: Instant,
    last_toggle_at: Option<Instant>,
    host_exe: Option<String>,
    engine: TypingEngine,
    /// Active macro buffer (for keys starting with `;` such as `;vn`, `;tv`).
    macro_buf: String,
    /// Fallback guard for synthetic `VK_BACK` count if a hook/RDP strips `dwExtraInfo`.
    synthetic_backspaces_pending: usize,
    synthetic_backspaces_deadline: Option<Instant>,
}

impl ServiceState {
    fn compute_engine_config(&self) -> ultikey_core::EngineConfig {
        let mut eng_cfg = self.app_cfg.to_engine_config(self.host_exe.as_deref());
        if self.app_cfg.remember_app_state
            && let Some(mem) = self.remembered_enabled
        {
            eng_cfg.enabled = self.app_cfg.enabled && mem;
        }
        eng_cfg
    }
}

impl Default for ServiceState {
    fn default() -> Self {
        let cfg_path = AppConfig::default_path();
        let app_cfg = AppConfig::load_or_default(&cfg_path);
        let cfg_mtime = fs::metadata(&cfg_path).and_then(|m| m.modified()).ok();
        let app_states_path = default_app_states_path();
        let app_states_mtime = fs::metadata(&app_states_path)
            .and_then(|m| m.modified())
            .ok();
        let host_exe = detect_host_exe_lower();
        let remembered_enabled = if app_cfg.remember_app_state {
            host_exe
                .as_deref()
                .and_then(|exe| get_app_state(&app_states_path, exe))
        } else {
            None
        };
        let mut st = Self {
            thread_mgr: None,
            client_id: 0,
            thread_mgr_sink_cookie: TF_INVALID_COOKIE,
            active_preserved_key: None,
            slot: Rc::new(RefCell::new(CompositionSlot::new())),
            app_cfg,
            cfg_path,
            cfg_mtime,
            app_states_path,
            app_states_mtime,
            remembered_enabled,
            last_cfg_check: Instant::now(),
            last_toggle_at: None,
            host_exe,
            engine: TypingEngine::new(ultikey_core::EngineConfig::default()),
            macro_buf: String::new(),
            synthetic_backspaces_pending: 0,
            synthetic_backspaces_deadline: None,
        };
        st.engine.config = st.compute_engine_config();
        st
    }
}

#[implement(
    ITfTextInputProcessorEx,
    ITfTextInputProcessor,
    ITfThreadMgrEventSink,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfDisplayAttributeProvider
)]
pub struct UltiKeyTextService {
    state: RefCell<ServiceState>,
}

impl UltiKeyTextService {
    pub fn new() -> Self {
        crate::dll_add_ref();
        Self {
            state: RefCell::new(ServiceState::default()),
        }
    }

    fn sync_preserved_key_locked(st: &mut ServiceState) {
        let desired = hotkey_to_preserved_key(st.app_cfg.app_toggle_hotkey);
        let same = match (st.active_preserved_key, desired) {
            (Some(a), Some(b)) => a.uVKey == b.uVKey && a.uModifiers == b.uModifiers,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        let Some(tm) = st.thread_mgr.clone() else {
            return;
        };
        let Ok(key_mgr) = tm.cast::<ITfKeystrokeMgr>() else {
            return;
        };
        if let Some(old_pk) = st.active_preserved_key.take() {
            unsafe {
                let _ = key_mgr.UnpreserveKey(&GUID_PRESERVEDKEY_ALT_Z, &old_pk);
            }
        }
        if let Some(new_pk) = desired {
            let desc_w: Vec<u16> = format!(
                "UltiKey {} Toggle",
                st.app_cfg.app_toggle_hotkey.label()
            )
            .encode_utf16()
            .collect();
            let ok = unsafe {
                key_mgr
                    .PreserveKey(st.client_id, &GUID_PRESERVEDKEY_ALT_Z, &new_pk, &desc_w)
                    .is_ok()
            };
            if ok {
                st.active_preserved_key = Some(new_pk);
            }
        }
    }

    fn reload_config_if_changed(&self) {
        let should_check = self.state.borrow().last_cfg_check.elapsed() >= Duration::from_millis(100);
        if !should_check {
            return;
        }
        let mut st = self.state.borrow_mut();
        st.last_cfg_check = Instant::now();
        let mut dirty = false;

        let new_mtime = fs::metadata(&st.cfg_path).and_then(|m| m.modified()).ok();
        let mut cfg_reloaded = false;
        if new_mtime != st.cfg_mtime {
            // Use load_strict so a momentary mid-write read error never overwrites valid live config
            // with defaults or pins a stale mtime; retry cleanly on the next 100ms tick.
            if let Ok(loaded) = AppConfig::load_strict(&st.cfg_path) {
                st.cfg_mtime = new_mtime;
                st.app_cfg = loaded;
                cfg_reloaded = true;
                dirty = true;
            }
        }

        let new_app_mtime = fs::metadata(&st.app_states_path)
            .and_then(|m| m.modified())
            .ok();
        if new_app_mtime != st.app_states_mtime || cfg_reloaded {
            st.app_states_mtime = new_app_mtime;
            st.remembered_enabled = if st.app_cfg.remember_app_state {
                st.host_exe
                    .as_deref()
                    .and_then(|exe| get_app_state(&st.app_states_path, exe))
            } else {
                None
            };
            dirty = true;
        }

        if dirty {
            if !st.app_cfg.remember_app_state {
                st.remembered_enabled = None;
            }
            let eng_cfg = st.compute_engine_config();
            st.engine.config = eng_cfg;
            Self::sync_preserved_key_locked(&mut st);
            if st.app_cfg.debug_log {
                log_line(
                    LogLevel::Debug,
                    "ultikey-tsf",
                    st.host_exe.as_deref(),
                    &format!(
                        "Reloaded config: method={:?} tone={:?} enabled={} remembered={:?} hotkey={:?}",
                        st.engine.config.method,
                        st.engine.config.tone_style,
                        st.engine.config.enabled,
                        st.remembered_enabled,
                        st.app_cfg.app_toggle_hotkey
                    ),
                );
            }
        }
    }

    fn can_rehydrate_key(&self, ch: char) -> bool {
        let st = self.state.borrow();
        if ch.is_ascii_alphabetic() {
            return true;
        }
        st.engine.config.method == InputMethod::Vni && ch.is_ascii_digit()
    }
}

impl Drop for UltiKeyTextService {
    fn drop(&mut self) {
        crate::dll_release();
    }
}

impl UltiKeyTextService {

    fn is_modifier_down() -> bool {
        unsafe {
            (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0
                || (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0
                || (GetKeyState(VK_LWIN.0 as i32) as u16 & 0x8000) != 0
                || (GetKeyState(VK_RWIN.0 as i32) as u16 & 0x8000) != 0
        }
    }

    fn is_word_key(&self, ch: char) -> bool {
        let st = self.state.borrow();
        if !st.macro_buf.is_empty() {
            return ch.is_ascii_alphanumeric() || ch == '_' || ch == '-';
        }
        if st.engine.is_empty()
            && st.app_cfg.has_macro_prefix(ch)
            && !(st.engine.is_filename_mode() && is_windows_illegal_filename_char(ch))
            && (ch == ';' || !st.engine.is_in_code_context())
        {
            return true;
        }
        if ch.is_ascii_alphabetic() {
            return true;
        }
        if st.engine.config.method == InputMethod::Telex
            && st.engine.config.bracket_shortcuts
            && matches!(ch, '[' | ']' | '{' | '}')
        {
            return true;
        }
        // In VNI mode, digits 0..9 act as tone/diacritic keys ONLY when already composing a word
        if st.engine.config.method == InputMethod::Vni && !st.engine.is_empty() && ch.is_ascii_digit() {
            return true;
        }
        false
    }
}

impl UltiKeyTextService_Impl {
    fn run_edit(
        &self,
        context: &ITfContext,
        flags: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
        op: EditOp,
    ) -> Result<()> {
        let (client_id, slot, host_exe, debug) = {
            let st = self.state.borrow();
            (
                st.client_id,
                st.slot.clone(),
                st.host_exe.clone(),
                st.app_cfg.debug_log,
            )
        };
        let op_name = match &op {
            EditOp::UpdateComposition { .. } => "UpdateComposition",
            EditOp::CommitAndEnd { .. } => "CommitAndEnd",
            EditOp::EndCompositionOnly => "EndCompositionOnly",
            EditOp::InsertDirect { .. } => "InsertDirect",
            EditOp::CancelComposition { .. } => "CancelComposition",
            EditOp::ReadSurroundingWord { .. } => "ReadSurroundingWord",
            EditOp::ReplacePrevAndStartComposition { .. } => "ReplacePrevAndStartComposition",
        };
        let sink: ITfCompositionSink =
            ComObjectInterface::<ITfCompositionSink>::as_interface_ref(self).to_owned();
        let session = UltiKeyEditSession::create(context.clone(), sink, slot, op);
        let res = unsafe { context.RequestEditSession(client_id, &session, flags) }
            .and_then(|hr| hr.ok());
        if let Err(ref e) = res {
            log_line(
                LogLevel::Error,
                "ultikey-tsf",
                host_exe.as_deref(),
                &format!("RequestEditSession({op_name}) failed: {e}"),
            );
        } else if debug {
            log_line(
                LogLevel::Debug,
                "ultikey-tsf",
                host_exe.as_deref(),
                &format!("RequestEditSession({op_name}) ok"),
            );
        }
        res
    }

    fn is_context_writable(&self, context: &ITfContext) -> bool {
        match unsafe { context.GetStatus() } {
            Ok(status) => (status.dwDynamicFlags & TS_SD_READONLY) == 0,
            Err(_) => true,
        }
    }

    fn is_composing(&self) -> bool {
        let st = self.state.borrow();
        !st.engine.is_empty() || !st.macro_buf.is_empty()
    }

    fn pending_macro_is_multiline(&self) -> bool {
        let st = self.state.borrow();
        if !st.app_cfg.macros_enabled {
            return false;
        }
        if !st.macro_buf.is_empty() {
            return st.app_cfg.macro_is_multiline(&st.macro_buf);
        }
        if !st.engine.is_empty() {
            let cur = st.engine.current_text();
            let raw = st.engine.raw_string();
            return st.app_cfg.macro_is_multiline(&cur)
                || (!raw.is_empty() && raw != cur && st.app_cfg.macro_is_multiline(&raw));
        }
        false
    }

    fn pending_macro_has_cursor(&self) -> bool {
        let st = self.state.borrow();
        if !st.app_cfg.macros_enabled {
            return false;
        }
        if !st.macro_buf.is_empty() {
            return st.app_cfg.macro_has_cursor(&st.macro_buf);
        }
        if !st.engine.is_empty() {
            let cur = st.engine.current_text();
            let raw = st.engine.raw_string();
            return st.app_cfg.macro_has_cursor(&cur)
                || (!raw.is_empty() && raw != cur && st.app_cfg.macro_has_cursor(&raw));
        }
        false
    }

    /// Synchronize Shell folder/file rename mode (`filename_mode`) and proactively clear stale
    /// direct Win32 `Edit` composition state whenever the user relocated the caret or dragged a
    /// selection with the mouse (or switched to another `Edit` control via `Tab`).
    fn sync_shell_rename_and_caret_state(&self, context: Option<&ITfContext>) -> bool {
        let target_hwnd = context
            .map(resolve_target_hwnd)
            .unwrap_or_else(|| unsafe { GetFocus() });
        let in_shell_rename = is_shell_rename_target_hwnd(target_hwnd);

        let mut st = self.state.borrow_mut();
        st.engine.set_filename_mode(in_shell_rename);

        let caret_stale = {
            let slot = st.slot.borrow();
            if slot.composition.is_none()
                && !slot.direct_text.is_empty()
                && let Some(raw) = slot.direct_edit_hwnd
            {
                let hwnd = HWND(raw as *mut std::ffi::c_void);
                let focus = unsafe { GetFocus() };
                if !unsafe { IsWindow(Some(hwnd)) }.as_bool()
                    || (!focus.0.is_null() && focus != hwnd)
                {
                    true
                } else if let Some(want_caret) = slot.direct_edit_caret {
                    let (s, e) = win32_edit_get_sel(hwnd);
                    s != e || s != want_caret
                } else {
                    false
                }
            } else {
                false
            }
        };
        if caret_stale {
            st.engine.reset_all();
            st.macro_buf.clear();
            st.slot.borrow_mut().clear();
        }
        in_shell_rename
    }

    fn should_eat_key(&self, context: Option<&ITfContext>, wparam: WPARAM, _lparam: LPARAM) -> bool {
        self.reload_config_if_changed();
        let in_shell_rename = self.sync_shell_rename_and_caret_state(context);

        let vk = wparam.0 as u16;
        // Direct fallback for hosts (Chromium/Electron/custom Win32) that route modifier chords
        // through TestKeyDown/KeyDown instead of ITfKeystrokeMgr::PreserveKey -> OnPreservedKey.
        let toggle_hk = self.state.borrow().app_cfg.app_toggle_hotkey;
        if matches_app_toggle_hotkey(toggle_hk, vk) {
            return true;
        }

        if UltiKeyTextService::is_modifier_down() {
            return false;
        }

        if let Some(ctx) = context
            && !self.is_context_writable(ctx)
        {
            return false;
        }

        let (enabled, composing, can_esc_restore) = {
            let st = self.state.borrow();
            let comp = !st.engine.is_empty() || !st.macro_buf.is_empty();
            let esc_ok = st.app_cfg.esc_restore_raw
                && st.macro_buf.is_empty()
                && st.engine.has_transformation();
            (st.engine.config.enabled, comp, esc_ok)
        };

        // Inside Windows Explorer / File Dialog Rename boxes, never force-inject illegal filename
        // chars (`\ / : * ? " < > |`) via EM_REPLACESEL or CommitAndEnd — let Explorer display its
        // native balloon tip while keeping KBDVNTC `Shift+8` (`*`) shielded from emitting `Ơ`.
        if in_shell_rename
            && let Some(ch) = vk_to_us_qwerty(vk)
            && is_windows_illegal_filename_char(ch)
        {
            return is_kbdvntc_remapped_vk(vk);
        }

        // Always shield `0..9`, `-`, `=`, `[`, `]` (and shifted symbols) from legacy KBDVNTC `ăâêô` remapping
        if is_kbdvntc_remapped_vk(vk) {
            return true;
        }

        if !enabled {
            return false;
        }

        if vk == VK_ESCAPE.0 && composing && can_esc_restore {
            return true;
        }

        // Eat Backspace, Space, Enter, Tab, and Numpad 0..9 while composing so CommitAndEnd runs
        // inside OnKeyDown (never racing CUAS) before Explorer/Win32 Edit processes the trigger.
        if vk == VK_BACK.0
            || vk == VK_SPACE.0
            || vk == VK_RETURN.0
            || vk == VK_TAB.0
            || (0x60..=0x69).contains(&vk)
        {
            return composing;
        }

        if let Some(ch) = vk_to_us_qwerty(vk) {
            if self.is_word_key(ch) {
                return true;
            }
            // Eat printable punctuation while composing so `test.`, `data,`, `password:`, `;vn.`
            // atomically finalize/restore/expand and append the punctuation in one CommitAndEnd edit.
            if composing {
                return true;
            }
        }

        false
    }

    fn finalize_buffer_with_boundary(
        &self,
        boundary: Option<char>,
        allow_macro: bool,
    ) -> (String, usize, bool) {
        let mut st = self.state.borrow_mut();
        let filename_mode = st.engine.is_filename_mode();
        let sanitize_macro = |(text, left_steps, has_cursor): (String, usize, bool)| {
            if !filename_mode {
                return (text, left_steps, has_cursor);
            }
            let clean = sanitize_macro_for_filename(&text);
            let clamped = left_steps.min(clean.chars().count());
            (clean, clamped, has_cursor)
        };
        if !st.macro_buf.is_empty() {
            let raw = std::mem::take(&mut st.macro_buf);
            if allow_macro
                && let Some(expanded) = expand_macro_lazy(&st.app_cfg, &raw)
            {
                st.engine.reset_all();
                return sanitize_macro(expanded);
            }
            if let Some(b) = boundary {
                st.engine.commit_with_boundary(b);
            } else {
                st.engine.reset_all();
            }
            return (raw, 0, false);
        }
        let raw_before_commit = st.engine.raw_string();
        let pre_restore_cells = st.engine.unrestored_cells_text();
        let committed = match boundary {
            Some(b) => st.engine.commit_with_boundary(b),
            None => {
                let s = st.engine.commit();
                st.engine.reset_all();
                s
            }
        };
        if allow_macro {
            if let Some(expanded) = expand_macro_lazy(&st.app_cfg, &committed) {
                return sanitize_macro(expanded);
            }
            // Match consonantal `đ`-prefixed UniKey macros (`đc -> được`, `đk -> đăng ký`) even
            // when `auto_restore_english` reverted the unfinished consonant cluster to raw (`ddc`).
            if let Some(ref pre) = pre_restore_cells
                && pre != &committed
                && let Some(expanded) = expand_macro_lazy(&st.app_cfg, pre)
            {
                return sanitize_macro(expanded);
            }
            // Also check raw ASCII keystrokes so UniKey macros containing Telex triggers
            // (e.g. `tw:trung ương`, `dd:đại diện`, `as:as soon as`) expand reliably.
            if !raw_before_commit.is_empty()
                && raw_before_commit != committed
                && let Some(expanded) = expand_macro_lazy(&st.app_cfg, &raw_before_commit)
            {
                return sanitize_macro(expanded);
            }
        }
        (committed, 0, false)
    }

    /// Returns true if the current key event originated from UltiKey's own `SendInput`
    /// (`KEYEVENTF_UNICODE` -> `VK_PACKET`, or `dwExtraInfo == ULTIKEY_SYNTHETIC_EXTRA_INFO`,
    /// or bounded pending synthetic `VK_BACK` fallback). Must pass through untouched without
    /// committing or resetting the active composition.
    fn is_synthetic_key_event(&self, vk: u16, consume_fallback: bool) -> bool {
        if vk == VK_PACKET.0 {
            return true;
        }
        let extra = unsafe { GetMessageExtraInfo().0 as usize };
        if extra == ULTIKEY_SYNTHETIC_EXTRA_INFO {
            if vk == VK_BACK.0 && consume_fallback {
                let mut st = self.state.borrow_mut();
                st.synthetic_backspaces_pending = st.synthetic_backspaces_pending.saturating_sub(1);
                if st.synthetic_backspaces_pending == 0 {
                    st.synthetic_backspaces_deadline = None;
                }
            }
            return true;
        }
        if vk == VK_BACK.0 {
            let mut st = self.state.borrow_mut();
            if st.synthetic_backspaces_pending > 0
                && st
                    .synthetic_backspaces_deadline
                    .is_some_and(|deadline| Instant::now() <= deadline)
            {
                if consume_fallback {
                    st.synthetic_backspaces_pending -= 1;
                    if st.synthetic_backspaces_pending == 0 {
                        st.synthetic_backspaces_deadline = None;
                    }
                }
                return true;
            }
            st.synthetic_backspaces_pending = 0;
            st.synthetic_backspaces_deadline = None;
        }
        false
    }

    /// Returns true when `context` would spawn Windows' floating white green-arrow
    /// (`CiceroUIWndFrame` / `MSCTFIME Composition` / `TF_TRANSITORYEXTENSION_FLOATING`) box on
    /// `StartComposition`, so UltiKey should emit inline via `SendInput` instead.
    /// Strictly false for protected native inline controls (Win32 `Edit`, `RichEdit*`, Chromium,
    /// Firefox, Word, UWP) — must stay in lockstep with `abort_floating_comp_popup_if_present`.
    fn should_use_cuas_inline(&self, context: &ITfContext) -> bool {
        let focus = resolve_target_hwnd(context);
        if is_protected_inline_hwnd(focus) {
            return false;
        }
        let st = self.state.borrow();
        let slot = st.slot.borrow();
        if slot.cuas_inline_active
            && (slot.cuas_inline_hwnd.is_none() || slot.cuas_inline_hwnd == Some(focus.0 as isize))
        {
            return true;
        }
        if slot.is_known_floating_hwnd(focus) {
            return true;
        }
        drop(slot);
        drop(st);
        is_transitory_floating_context(context)
    }

    fn send_cuas_inline_diff(&self, prev: &str, next: &str) -> bool {
        let (inputs, del_chars) = build_cuas_inline_diff_events(prev, next);
        if inputs.is_empty() {
            return true;
        }
        if del_chars > 0 {
            let mut st = self.state.borrow_mut();
            st.synthetic_backspaces_pending =
                st.synthetic_backspaces_pending.saturating_add(del_chars);
            st.synthetic_backspaces_deadline = Some(Instant::now() + Duration::from_millis(300));
        }
        let ok = dispatch_cuas_sendinput(&inputs);
        if !ok {
            if del_chars > 0 {
                let mut st = self.state.borrow_mut();
                st.synthetic_backspaces_pending =
                    st.synthetic_backspaces_pending.saturating_sub(del_chars);
                if st.synthetic_backspaces_pending == 0 {
                    st.synthetic_backspaces_deadline = None;
                }
            }
            return false;
        }
        true
    }

    fn apply_cuas_inline_update(&self, context: &ITfContext, next_text: &str) -> bool {
        let focus = resolve_target_hwnd(context);
        let prev = {
            let st = self.state.borrow();
            let mut slot = st.slot.borrow_mut();
            if slot.cuas_inline_hwnd.is_some() && slot.cuas_inline_hwnd != Some(focus.0 as isize) {
                slot.cuas_inline_text.clear();
            }
            slot.cuas_inline_text.clone()
        };
        if !self.send_cuas_inline_diff(&prev, next_text) {
            return false;
        }
        let st = self.state.borrow();
        let mut slot = st.slot.borrow_mut();
        slot.composition = None;
        slot.direct_text.clear();
        slot.direct_edit_hwnd = None;
        slot.cuas_inline_text = next_text.to_string();
        slot.cuas_inline_active = true;
        slot.cuas_inline_hwnd = if focus.0.is_null() {
            None
        } else {
            Some(focus.0 as isize)
        };
        true
    }

    fn apply_cuas_inline_commit(&self, context: &ITfContext, final_text: &str) {
        let focus = resolve_target_hwnd(context);
        let (prev, pinned_hwnd) = {
            let st = self.state.borrow();
            let mut slot = st.slot.borrow_mut();
            slot.cuas_inline_active = false;
            (
                std::mem::take(&mut slot.cuas_inline_text),
                slot.cuas_inline_hwnd.take(),
            )
        };
        // Only emit diff when the original CUAS window still owns focus (never leak Backspace
        // into a different window if focus changed unexpectedly).
        if pinned_hwnd.is_none() || pinned_hwnd == Some(focus.0 as isize) {
            let _ = self.send_cuas_inline_diff(&prev, final_text);
        }
    }

    fn apply_cuas_inline_cancel(&self, context: &ITfContext) {
        let focus = resolve_target_hwnd(context);
        let (prev, pinned_hwnd) = {
            let st = self.state.borrow();
            let mut slot = st.slot.borrow_mut();
            slot.cuas_inline_active = false;
            (
                std::mem::take(&mut slot.cuas_inline_text),
                slot.cuas_inline_hwnd.take(),
            )
        };
        if !prev.is_empty() && (pinned_hwnd.is_none() || pinned_hwnd == Some(focus.0 as isize)) {
            let _ = self.send_cuas_inline_diff(&prev, "");
        }
    }

    /// Record the global visible IME popup baseline right before the first underlined edit of a
    /// word so both sync (post-`RequestEditSession`) and async (keystroke #2+) checks detect any
    /// newly popped `MSCTFIME Composition` / `DefaultCompositionWindow` / `CiceroUIWndFrame` / `IME`.
    fn capture_word_popup_baseline_if_needed(&self, underline: bool) -> Option<usize> {
        if !underline {
            return None;
        }
        let st = self.state.borrow();
        let mut slot = st.slot.borrow_mut();
        if slot.popups_before_word_start.is_none() {
            slot.popups_before_word_start = Some(desktop_floating_ime_popup_count());
        }
        slot.popups_before_word_start
    }

    /// Cancels an active TSF composition if Windows spawned a visible floating IME popup
    /// (`MSCTFIME Composition` / `DefaultCompositionWindow` / new `CiceroUIWndFrame`) and
    /// caches the focused HWND + window class so future keystrokes bypass `StartComposition`.
    /// Must NEVER trigger on protected native inline controls (`Edit`, `RichEdit*`, Chromium,
    /// Word, Firefox, UWP) — otherwise `should_use_cuas_inline == false` would ping-pong with
    /// this abort on every keystroke and duplicate the cumulative buffer (`FFaFacFace...`).
    fn abort_floating_comp_popup_if_present(&self, context: &ITfContext) -> bool {
        let (has_open_comp, popups_before) = {
            let st = self.state.borrow();
            let slot = st.slot.borrow();
            (slot.composition.is_some(), slot.popups_before_word_start)
        };
        if !has_open_comp {
            return false;
        }
        let focus = resolve_target_hwnd(context);
        if is_protected_inline_hwnd(focus) {
            return false;
        }
        let popups_now = popups_before.map(|_| desktop_floating_ime_popup_count());
        let detected = process_has_visible_comp_popup()
            || is_transitory_floating_context(context)
            || popups_before
                .zip(popups_now)
                .is_some_and(|(before, now)| now > before);
        if !detected {
            return false;
        }

        let _ = self.run_edit(
            context,
            TF_ES_SYNC | TF_ES_READWRITE,
            EditOp::CancelComposition {
                stale: Rc::new(RefCell::new(false)),
            },
        );
        let (debug, host_exe) = {
            let st = self.state.borrow();
            let mut slot = st.slot.borrow_mut();
            slot.composition = None;
            slot.direct_text.clear();
            slot.direct_edit_hwnd = None;
            slot.cuas_inline_text.clear();
            slot.cuas_inline_active = true;
            slot.popups_before_word_start = None;
            slot.cuas_inline_hwnd = if focus.0.is_null() {
                None
            } else {
                Some(focus.0 as isize)
            };
            slot.remember_floating_hwnd(focus);
            (st.app_cfg.debug_log, st.host_exe.clone())
        };
        if debug {
            let cls = hwnd_class_name(focus);
            log_line(
                LogLevel::Info,
                "ultikey-tsf",
                host_exe.as_deref(),
                &format!(
                    "Detected floating IME composition popup on hwnd={:?} class={cls:?} (before={popups_before:?}, now={popups_now:?}); switched to CUAS inline mode",
                    focus.0
                ),
            );
        }
        true
    }

    /// Commit finalized text cleanly across all Windows hosts:
    /// - CUAS non-inline legacy windows use char-diff `SendInput` (never opening floating popup).
    /// - Single-line text uses pure atomic TSF `CommitAndEnd`.
    /// - Multi-line text (`\n`) cleanly cancels the TSF composition first (eliminating CRLF/ACP desync
    ///   and rich-text `contenteditable`/Lexical rejection), then emits UTF-16 `KEYEVENTF_UNICODE` +
    ///   `Shift+Enter` line breaks via `SendInput`, with automatic pure-TSF fallback in strict sandboxes.
    fn commit_text_cleanly(
        &self,
        context: &ITfContext,
        clean_text: String,
        left_steps: usize,
        boundary_fallback: Option<char>,
    ) {
        let in_cuas_inline = !self.state.borrow().slot.borrow().cuas_inline_text.is_empty()
            || self.should_use_cuas_inline(context);

        if !clean_text.contains('\n') {
            if in_cuas_inline {
                self.apply_cuas_inline_commit(context, &clean_text);
                send_left_arrow_steps(left_steps);
                return;
            }
            let _ = self.run_edit(
                context,
                TF_ES_SYNC | TF_ES_READWRITE,
                EditOp::CommitAndEnd {
                    final_text: clean_text,
                    boundary_fallback,
                },
            );
            send_left_arrow_steps(left_steps);
            return;
        }

        let (debug, host_exe) = {
            let st = self.state.borrow();
            (st.app_cfg.debug_log, st.host_exe.clone())
        };
        if debug {
            log_line(
                LogLevel::Debug,
                "ultikey-tsf",
                host_exe.as_deref(),
                &format!(
                    "Committing multiline macro ({} lines, {} chars, left_steps={left_steps})",
                    clean_text.lines().count(),
                    clean_text.chars().count()
                ),
            );
        }

        if in_cuas_inline {
            self.apply_cuas_inline_cancel(context);
        } else {
            let _ = self.run_edit(
                context,
                TF_ES_SYNC | TF_ES_READWRITE,
                EditOp::CancelComposition {
                    stale: Rc::new(RefCell::new(false)),
                },
            );
        }

        if !send_multiline_via_sendinput(&clean_text) {
            let crlf = clean_text.replace("\r\n", "\n").replace('\n', "\r\n");
            let _ = self.run_edit(
                context,
                TF_ES_SYNC | TF_ES_READWRITE,
                EditOp::InsertDirect { text: crlf },
            );
        }
        send_left_arrow_steps(left_steps);
    }

    fn commit_if_composing(&self, context: &ITfContext, allow_macro: bool) {
        if !self.is_composing() {
            return;
        }
        let (final_text, left_steps, _) = self.finalize_buffer_with_boundary(None, allow_macro);
        self.commit_text_cleanly(context, final_text, left_steps, None);
    }

    /// Cleanly commit any active word and close any lingering `ITfComposition` on focus loss
    /// (mouse click outside an Explorer Rename box, dialog button click, or Alt+Tab to another app)
    /// without ever overwriting an already-committed range with empty text or sending `SendInput`
    /// into the newly focused window.
    fn finalize_context_on_blur(&self, context: &ITfContext) {
        if !self.state.borrow().slot.borrow().cuas_inline_text.is_empty() {
            // In CUAS inline mode the characters are already committed in the previous window;
            // NEVER emit SendInput on blur because focus has already moved elsewhere.
            let mut st = self.state.borrow_mut();
            st.engine.reset_all();
            st.macro_buf.clear();
            st.slot.borrow_mut().clear();
            return;
        }
        if self.is_composing() {
            self.commit_if_composing(context, false);
        }
        if self.state.borrow().slot.borrow().composition.is_some() {
            let _ = self.run_edit(
                context,
                TF_ES_SYNC | TF_ES_READWRITE,
                EditOp::EndCompositionOnly,
            );
        }
    }

    fn toggle_per_app_language(&self, context: Option<&ITfContext>) {
        // Debounce 200ms so hosts that fire BOTH OnPreservedKey and OnKeyDown never double-toggle.
        {
            let mut st = self.state.borrow_mut();
            if let Some(prev) = st.last_toggle_at
                && prev.elapsed() < Duration::from_millis(200)
            {
                return;
            }
            st.last_toggle_at = Some(Instant::now());
        }
        let resolved_ctx = context.cloned().or_else(|| {
            self.state
                .borrow()
                .thread_mgr
                .as_ref()
                .and_then(|tm| unsafe { tm.GetFocus().ok() })
                .and_then(|dm| unsafe { dm.GetTop().ok() })
        });
        if let Some(ref ctx) = resolved_ctx {
            self.finalize_context_on_blur(ctx);
        }
        let next_enabled = {
            let mut st = self.state.borrow_mut();
            if !st.app_cfg.enabled {
                st.engine.config.enabled = false;
                st.engine.reset_all();
                st.macro_buf.clear();
                st.slot.borrow_mut().clear();
                return;
            }
            let next_enabled = !st.engine.config.enabled;
            st.engine.config.enabled = next_enabled;
            st.engine.reset_all();
            st.macro_buf.clear();
            st.slot.borrow_mut().clear();
            if st.app_cfg.remember_app_state {
                st.remembered_enabled = Some(next_enabled);
                if let Some(exe) = st.host_exe.clone() {
                    let _ = set_app_state(&st.app_states_path, &exe, next_enabled);
                    st.app_states_mtime = fs::metadata(&st.app_states_path)
                        .and_then(|m| m.modified())
                        .ok();
                }
            }
            if st.app_cfg.debug_log {
                log_line(
                    LogLevel::Info,
                    "ultikey-tsf",
                    st.host_exe.as_deref(),
                    &format!(
                        "{} per-app toggle -> enabled={next_enabled} (remember={})",
                        st.app_cfg.app_toggle_hotkey.label(),
                        st.app_cfg.remember_app_state
                    ),
                );
            }
            next_enabled
        };
        notify_tray_ve_state(next_enabled, true);
    }

    fn handle_key_down(&self, context: &ITfContext, wparam: WPARAM, lparam: LPARAM) -> bool {
        self.reload_config_if_changed();
        let in_shell_rename = self.sync_shell_rename_and_caret_state(Some(context));

        let vk = wparam.0 as u16;
        let toggle_hk = self.state.borrow().app_cfg.app_toggle_hotkey;
        if matches_app_toggle_hotkey(toggle_hk, vk) {
            self.toggle_per_app_language(Some(context));
            return true;
        }

        if UltiKeyTextService::is_modifier_down() {
            self.commit_if_composing(context, false);
            return false;
        }

        if !self.is_context_writable(context) {
            return false;
        }

        // Shield `Shift+8` (`*`) in Shell Rename boxes from KBDVNTC `Ơ` without force-inserting `*`:
        // commit any active word cleanly and forward `VK_MULTIPLY` so Explorer shows its native tooltip.
        if in_shell_rename
            && let Some(ch) = vk_to_us_qwerty(vk)
            && is_windows_illegal_filename_char(ch)
        {
            if self.is_composing() {
                self.commit_if_composing(context, false);
            } else {
                self.state.borrow_mut().engine.reset_all();
            }
            if is_kbdvntc_remapped_vk(vk) {
                forward_commit_trigger_key(VK_MULTIPLY, LPARAM(0));
                return true;
            }
            return false;
        }

        let enabled = self.state.borrow().engine.config.enabled;

        // English mode: only intercept KBDVNTC-remapped keys (`0..9`, `-`, `=`, `[`, `]`, Numpad `.`) to guarantee clean US ASCII
        if !enabled {
            if is_kbdvntc_remapped_vk(vk)
                && let Some(ch) = vk_to_us_qwerty(vk)
            {
                if self.should_use_cuas_inline(context) {
                    return self.send_cuas_inline_diff("", &ch.to_string());
                }
                return self
                    .run_edit(
                        context,
                        TF_ES_SYNC | TF_ES_READWRITE,
                        EditOp::InsertDirect {
                            text: ch.to_string(),
                        },
                    )
                    .is_ok();
            }
            return false;
        }

        // 0. If Windows asynchronously popped up `MSCTFIME Composition` / `DefaultCompositionWindow`
        //    / `CiceroUIWndFrame` after the previous keystroke returned, abort that composition
        //    immediately and switch this window to CUAS inline mode with zero lost characters.
        if self.is_composing() {
            let _ = self.abort_floating_comp_popup_if_present(context);
        }

        // 0b. Esc during a transformed Vietnamese composition restores exact raw ASCII keystrokes
        if vk == VK_ESCAPE.0 && self.is_composing() {
            let restored = {
                let mut st = self.state.borrow_mut();
                if st.app_cfg.esc_restore_raw && st.macro_buf.is_empty() {
                    let raw = st.engine.restore_raw();
                    if raw.is_some() {
                        st.engine.reset_all();
                    }
                    raw
                } else {
                    None
                }
            };
            if let Some(raw_text) = restored {
                self.commit_text_cleanly(context, raw_text, 0, None);
                return true;
            }
            return false;
        }

        // 1. Backspace inside active composition or macro buffer
        if vk == VK_BACK.0 {
            if self.is_composing() {
                let next_text = {
                    let mut st = self.state.borrow_mut();
                    if !st.macro_buf.is_empty() {
                        st.macro_buf.pop();
                        st.macro_buf.clone()
                    } else {
                        st.engine.backspace().text
                    }
                };
                if next_text.is_empty() {
                    if !self.state.borrow().slot.borrow().cuas_inline_text.is_empty()
                        || self.should_use_cuas_inline(context)
                    {
                        self.apply_cuas_inline_cancel(context);
                        return true;
                    }
                    let stale = Rc::new(RefCell::new(false));
                    let _ = self.run_edit(
                        context,
                        TF_ES_SYNC | TF_ES_READWRITE,
                        EditOp::CancelComposition {
                            stale: stale.clone(),
                        },
                    );
                    if *stale.borrow() {
                        let mut st = self.state.borrow_mut();
                        st.engine.reset_all();
                        st.macro_buf.clear();
                        st.slot.borrow_mut().clear();
                        return false;
                    }
                } else {
                    if !self.state.borrow().slot.borrow().cuas_inline_text.is_empty()
                        || self.should_use_cuas_inline(context)
                    {
                        let _ = self.apply_cuas_inline_update(context, &next_text);
                        return true;
                    }
                    let underline =
                        self.state.borrow().app_cfg.composition_underline && !in_shell_rename;
                    let _ = self.capture_word_popup_baseline_if_needed(underline);
                    let stale = Rc::new(RefCell::new(false));
                    let _ = self.run_edit(
                        context,
                        TF_ES_SYNC | TF_ES_READWRITE,
                        EditOp::UpdateComposition {
                            text: next_text.clone(),
                            underline,
                            stale: stale.clone(),
                        },
                    );
                    if self.abort_floating_comp_popup_if_present(context) {
                        let _ = self.apply_cuas_inline_update(context, &next_text);
                        return true;
                    }
                    if *stale.borrow() {
                        // Caret moved away in no-underline mode: drop stale buffer and pass Backspace through
                        let mut st = self.state.borrow_mut();
                        st.engine.reset_all();
                        st.macro_buf.clear();
                        st.slot.borrow_mut().clear();
                        return false;
                    }
                }
                return true;
            }
            return false;
        }

        // 2. Space commits current word/macro + appends space cleanly
        //    (omit trailing space when a macro uses `{cursor}` so snippet carets land inside tags/parens cleanly)
        if vk == VK_SPACE.0 {
            if self.is_composing() {
                let (committed, left_steps, has_cursor) =
                    self.finalize_buffer_with_boundary(Some(' '), true);
                let out = if has_cursor {
                    committed
                } else {
                    format!("{committed} ")
                };
                self.commit_text_cleanly(
                    context,
                    out,
                    left_steps,
                    if has_cursor { None } else { Some(' ') },
                );
                return true;
            }
            self.state.borrow_mut().engine.commit_with_boundary(' ');
            return false;
        }

        // 2b. Enter & Tab while composing: always commit cleanly inside OnKeyDown first so CUAS
        //     hosts (e.g. File Explorer New Folder / Rename) flush GCS_RESULTSTR into the Edit
        //     buffer before seeing Enter/Tab. Re-emit the trigger key afterward unless a
        //     multi-line (including dynamic `{clip}` with newlines) or `{cursor}` macro swallows it.
        if self.is_composing() && (vk == VK_RETURN.0 || vk == VK_TAB.0) {
            let swallow_template =
                self.pending_macro_is_multiline() || self.pending_macro_has_cursor();
            let (committed, left_steps, has_cursor) =
                self.finalize_buffer_with_boundary(None, true);
            let swallow_expanded =
                swallow_template || has_cursor || left_steps > 0 || committed.contains('\n');
            self.commit_text_cleanly(context, committed, left_steps, None);
            if !swallow_expanded {
                forward_commit_trigger_key(VIRTUAL_KEY(vk), lparam);
            }
            return true;
        }

        // 2c. Numpad 0..9 while composing: commit atomically with the digit so CUAS never reorders
        //     the digit before the composition (`Thư 1mục` -> `Thư mục1`) and digit context stays accurate.
        if self.is_composing() && (0x60..=0x69).contains(&vk) {
            let digit = (b'0' + (vk - 0x60) as u8) as char;
            let (committed, _, _) = self.finalize_buffer_with_boundary(Some(digit), false);
            self.commit_text_cleanly(context, format!("{committed}{digit}"), 0, Some(digit));
            return true;
        }

        // 3. Printable US-QWERTY key (word/macro char OR guarded number-row/bracket key)
        if let Some(ch) = vk_to_us_qwerty(vk) {
            let focused_edit_has_sel = win32_edit_has_selection(unsafe { GetFocus() });
            let cuas_inline = self.should_use_cuas_inline(context);
            // Native TSF committed-word re-editing ("sửa dấu từ đã gõ") for both Telex & VNI:
            // when starting fresh right after an existing Vietnamese word (e.g. cursor moved
            // or Backspace deleted space after `hoa` / `duoc` / `mà`), re-hydrate it if `ch`
            // genuinely transforms the word (`hoa`+`f` -> `hoà`, VNI `hoa`+`1` -> `hoá`).
            if !cuas_inline
                && !self.is_composing()
                && !focused_edit_has_sel
                && self.can_rehydrate_key(ch)
            {
                let prev_slot = Rc::new(RefCell::new(None));
                let _ = self.run_edit(
                    context,
                    TF_ES_SYNC | TF_ES_READ,
                    EditOp::ReadSurroundingWord {
                        out: prev_slot.clone(),
                        filename_mode: in_shell_rename,
                    },
                );
                let prev_word = prev_slot.borrow_mut().take();
                if let Some(word) = prev_word {
                    let rehydrated = {
                        let mut st = self.state.borrow_mut();
                        st.engine.hydrate_and_push(&word, ch).map(|o| o.text)
                    };
                    if let Some(new_text) = rehydrated {
                        let underline =
                            self.state.borrow().app_cfg.composition_underline && !in_shell_rename;
                        let applied = Rc::new(RefCell::new(false));
                        let _ = self.run_edit(
                            context,
                            TF_ES_SYNC | TF_ES_READWRITE,
                            EditOp::ReplacePrevAndStartComposition {
                                replace_utf16_len: word.encode_utf16().count() as i32,
                                text: new_text,
                                underline,
                                applied: applied.clone(),
                            },
                        );
                        if *applied.borrow() {
                            return true;
                        }
                        // Host edit control refused ShiftStart -> reset and fall through cleanly
                        let mut st = self.state.borrow_mut();
                        st.engine.reset();
                        st.slot.borrow_mut().clear();
                    }
                }
            }

            if self.is_word_key(ch) {
                let was_composing = self.is_composing();
                let (rendered, underline) = {
                    let mut st = self.state.borrow_mut();
                    let ul = st.app_cfg.composition_underline && !in_shell_rename;
                    let text = if !st.macro_buf.is_empty()
                        || (st.engine.is_empty()
                            && st.app_cfg.has_macro_prefix(ch)
                            && !(in_shell_rename && is_windows_illegal_filename_char(ch))
                            && (ch == ';' || !st.engine.is_in_code_context()))
                    {
                        st.macro_buf.push(ch);
                        st.macro_buf.clone()
                    } else {
                        st.engine.push_char(ch).text
                    };
                    (text, ul)
                };
                if cuas_inline {
                    if !self.apply_cuas_inline_update(context, &rendered) {
                        let mut st = self.state.borrow_mut();
                        st.engine.reset();
                        st.macro_buf.clear();
                        st.slot.borrow_mut().clear();
                        return false;
                    }
                    return true;
                }
                // Only pre-clear Win32 Edit selections for underlined CUAS compositions; no-underline
                // direct mode replaces any selection in a single EM_REPLACESEL (preserving Ctrl+Z undo).
                if !was_composing && underline {
                    clear_focused_win32_edit_selection();
                }
                let _ = self.capture_word_popup_baseline_if_needed(underline);
                let stale = Rc::new(RefCell::new(false));
                if self
                    .run_edit(
                        context,
                        TF_ES_SYNC | TF_ES_READWRITE,
                        EditOp::UpdateComposition {
                            text: rendered.clone(),
                            underline,
                            stale: stale.clone(),
                        },
                    )
                    .is_err()
                {
                    let mut st = self.state.borrow_mut();
                    st.engine.reset();
                    st.macro_buf.clear();
                    st.slot.borrow_mut().clear();
                    return false;
                }
                if self.abort_floating_comp_popup_if_present(context) {
                    if !self.apply_cuas_inline_update(context, &rendered) {
                        let mut st = self.state.borrow_mut();
                        st.engine.reset();
                        st.macro_buf.clear();
                        st.slot.borrow_mut().clear();
                        return false;
                    }
                    return true;
                }
                if *stale.borrow() {
                    // Caret moved mid-word in no-underline mode (e.g. mouse click inside same control):
                    // reset stale word buffer, re-evaluate whether `ch` starts a new word (rejecting
                    // `-`/`_` from a stale macro_buf or VNI digits), and apply cleanly at the new caret.
                    {
                        let mut st = self.state.borrow_mut();
                        st.engine.reset_all();
                        st.macro_buf.clear();
                        st.slot.borrow_mut().clear();
                    }
                    if !self.is_word_key(ch) {
                        self.state.borrow_mut().engine.commit_with_boundary(ch);
                        return self
                            .run_edit(
                                context,
                                TF_ES_SYNC | TF_ES_READWRITE,
                                EditOp::InsertDirect {
                                    text: ch.to_string(),
                                },
                            )
                            .is_ok();
                    }
                    let fresh_rendered = {
                        let mut st = self.state.borrow_mut();
                        if st.app_cfg.has_macro_prefix(ch)
                            && !(in_shell_rename && is_windows_illegal_filename_char(ch))
                            && (ch == ';' || !st.engine.is_in_code_context())
                        {
                            st.macro_buf.push(ch);
                            st.macro_buf.clone()
                        } else {
                            st.engine.push_char(ch).text
                        }
                    };
                    if underline {
                        clear_focused_win32_edit_selection();
                    }
                    let _ = self.capture_word_popup_baseline_if_needed(underline);
                    let stale2 = Rc::new(RefCell::new(false));
                    if self
                        .run_edit(
                            context,
                            TF_ES_SYNC | TF_ES_READWRITE,
                            EditOp::UpdateComposition {
                                text: fresh_rendered.clone(),
                                underline,
                                stale: stale2,
                            },
                        )
                        .is_err()
                    {
                        let mut st = self.state.borrow_mut();
                        st.engine.reset();
                        st.macro_buf.clear();
                        st.slot.borrow_mut().clear();
                        return false;
                    }
                    if self.abort_floating_comp_popup_if_present(context)
                        && !self.apply_cuas_inline_update(context, &fresh_rendered)
                    {
                        let mut st = self.state.borrow_mut();
                        st.engine.reset();
                        st.macro_buf.clear();
                        st.slot.borrow_mut().clear();
                        return false;
                    }
                }
                return true;
            }

            if is_kbdvntc_remapped_vk(vk) || self.is_composing() {
                if self.is_composing() {
                    let allow_punct_macro = self.state.borrow().app_cfg.macro_on_punctuation;
                    let (committed, left_steps, has_cursor) =
                        self.finalize_buffer_with_boundary(Some(ch), allow_punct_macro);
                    let steps = if has_cursor { left_steps + 1 } else { 0 };
                    self.commit_text_cleanly(context, format!("{committed}{ch}"), steps, Some(ch));
                    return true;
                } else {
                    self.state.borrow_mut().engine.commit_with_boundary(ch);
                    if cuas_inline {
                        return self.send_cuas_inline_diff("", &ch.to_string());
                    }
                    return self
                        .run_edit(
                            context,
                            TF_ES_SYNC | TF_ES_READWRITE,
                            EditOp::InsertDirect {
                                text: ch.to_string(),
                            },
                        )
                        .is_ok();
                }
            }
        }

        // 4. Any other key (Enter, Esc, punctuation, arrows): commit cleanly and pass through
        if vk == VK_RETURN.0 || vk == VK_ESCAPE.0 || self.is_composing() {
            let allow_macro = vk == VK_RETURN.0 || vk == VK_TAB.0;
            self.commit_if_composing(context, allow_macro);
        }
        false
    }

    fn activate_internal(&self, ptim: Option<&ITfThreadMgr>, tid: u32) -> Result<()> {
        let Some(tm) = ptim else {
            return Ok(());
        };
        if self.state.borrow().thread_mgr.is_some() {
            let _ = self.deactivate_internal();
        }
        {
            let mut st = self.state.borrow_mut();
            st.thread_mgr = Some(tm.clone());
            st.client_id = tid;
            if st.slot.borrow().display_attr_atom.is_none() {
                st.slot.borrow_mut().display_attr_atom = register_display_attribute_atom();
            }
        }

        if let Ok(source) = tm.cast::<ITfSource>() {
            let sink: ITfThreadMgrEventSink =
                ComObjectInterface::<ITfThreadMgrEventSink>::as_interface_ref(self).to_owned();
            if let Ok(cookie) = unsafe { source.AdviseSink(&ITfThreadMgrEventSink::IID, &sink) } {
                self.state.borrow_mut().thread_mgr_sink_cookie = cookie;
            }
        }

        if let Ok(key_mgr) = tm.cast::<ITfKeystrokeMgr>() {
            let key_sink: ITfKeyEventSink =
                ComObjectInterface::<ITfKeyEventSink>::as_interface_ref(self).to_owned();
            unsafe {
                let _ = key_mgr.AdviseKeyEventSink(tid, &key_sink, true);
            }
        }

        self.reload_config_if_changed();
        let enabled_now = {
            let mut st = self.state.borrow_mut();
            UltiKeyTextService::sync_preserved_key_locked(&mut st);
            if st.app_cfg.debug_log {
                log_line(
                    LogLevel::Info,
                    "ultikey-tsf",
                    st.host_exe.as_deref(),
                    &format!(
                        "Activate tid={tid} enabled={} method={:?} hotkey={:?}",
                        st.engine.config.enabled,
                        st.engine.config.method,
                        st.app_cfg.app_toggle_hotkey
                    ),
                );
            }
            st.engine.config.enabled
        };
        notify_tray_ve_state(enabled_now, false);
        Ok(())
    }

    fn deactivate_internal(&self) -> Result<()> {
        // Close any active composition & clear GUID_PROP_ATTRIBUTE before tearing down the service
        // so switching layouts mid-word (Win+Space / Alt+Shift) never orphans an underlined span or
        // leaks a COM reference to `&self.sink`.
        let active_ctx = {
            let has_open = self.is_composing()
                || self.state.borrow().slot.borrow().composition.is_some();
            if has_open {
                self.state
                    .borrow()
                    .thread_mgr
                    .as_ref()
                    .and_then(|tm| unsafe { tm.GetFocus().ok() })
                    .and_then(|dm| unsafe { dm.GetTop().ok() })
            } else {
                None
            }
        };
        if let Some(ctx) = active_ctx {
            self.finalize_context_on_blur(&ctx);
        }

        let (tm_opt, tid, cookie, active_pk, host_exe, debug) = {
            let mut st = self.state.borrow_mut();
            st.engine.reset_all();
            st.macro_buf.clear();
            st.slot.borrow_mut().clear();
            let tm = st.thread_mgr.take();
            let tid = st.client_id;
            let cookie = st.thread_mgr_sink_cookie;
            st.thread_mgr_sink_cookie = TF_INVALID_COOKIE;
            let pk = st.active_preserved_key.take();
            (
                tm,
                tid,
                cookie,
                pk,
                st.host_exe.clone(),
                st.app_cfg.debug_log,
            )
        };
        if debug {
            log_line(
                LogLevel::Info,
                "ultikey-tsf",
                host_exe.as_deref(),
                &format!("Deactivate tid={tid}"),
            );
        }

        if let Some(tm) = tm_opt {
            if let Ok(key_mgr) = tm.cast::<ITfKeystrokeMgr>() {
                unsafe {
                    if let Some(pk) = active_pk {
                        let _ = key_mgr.UnpreserveKey(&GUID_PRESERVEDKEY_ALT_Z, &pk);
                    }
                    let _ = key_mgr.UnadviseKeyEventSink(tid);
                }
            }
            if cookie != TF_INVALID_COOKIE
                && let Ok(source) = tm.cast::<ITfSource>()
            {
                unsafe {
                    let _ = source.UnadviseSink(cookie);
                }
            }
        }
        Ok(())
    }
}

fn guard<F: FnOnce() -> Result<T>, T: Default>(op: &str, f: F) -> Result<T> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(res) => {
            if let Err(ref e) = res {
                log_line(
                    LogLevel::Error,
                    "ultikey-tsf",
                    None,
                    &format!("COM method {op} returned error: {e}"),
                );
            }
            res
        }
        Err(payload) => {
            log_line(
                LogLevel::Error,
                "ultikey-tsf",
                None,
                &format!("PANIC in COM method {op}: {}", extract_panic_message(&*payload)),
            );
            Ok(T::default())
        }
    }
}

impl ITfTextInputProcessor_Impl for UltiKeyTextService_Impl {
    fn Activate(&self, ptim: windows_core::Ref<'_, ITfThreadMgr>, tid: u32) -> Result<()> {
        guard("Activate", || self.activate_internal(ptim.as_ref(), tid))
    }

    fn Deactivate(&self) -> Result<()> {
        guard("Deactivate", || self.deactivate_internal())
    }
}

impl ITfTextInputProcessorEx_Impl for UltiKeyTextService_Impl {
    fn ActivateEx(
        &self,
        ptim: windows_core::Ref<'_, ITfThreadMgr>,
        tid: u32,
        _dwflags: u32,
    ) -> Result<()> {
        guard("ActivateEx", || self.activate_internal(ptim.as_ref(), tid))
    }
}

impl ITfThreadMgrEventSink_Impl for UltiKeyTextService_Impl {
    fn OnInitDocumentMgr(&self, _pdim: windows_core::Ref<'_, ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _pdim: windows_core::Ref<'_, ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnSetFocus(
        &self,
        _pdimfocus: windows_core::Ref<'_, ITfDocumentMgr>,
        pdimprevfocus: windows_core::Ref<'_, ITfDocumentMgr>,
    ) -> Result<()> {
        guard("ThreadMgr.OnSetFocus", || {
            let has_open_comp = self.is_composing()
                || self.state.borrow().slot.borrow().composition.is_some();
            if has_open_comp
                && let Some(prev_dim) = pdimprevfocus.as_ref()
                && let Ok(prev_ctx) = unsafe { prev_dim.GetTop() }
            {
                self.finalize_context_on_blur(&prev_ctx);
            }
            let mut st = self.state.borrow_mut();
            st.engine.reset_all();
            st.macro_buf.clear();
            st.slot.borrow_mut().clear();
            Ok(())
        })
    }

    fn OnPushContext(&self, _pic: windows_core::Ref<'_, ITfContext>) -> Result<()> {
        Ok(())
    }

    fn OnPopContext(&self, _pic: windows_core::Ref<'_, ITfContext>) -> Result<()> {
        Ok(())
    }
}

impl ITfKeyEventSink_Impl for UltiKeyTextService_Impl {
    fn OnSetFocus(&self, fforeground: BOOL) -> Result<()> {
        guard("KeyEvent.OnSetFocus", || {
            if !fforeground.as_bool() {
                let prev_ctx = {
                    let has_open = self.is_composing()
                        || self.state.borrow().slot.borrow().composition.is_some();
                    if has_open {
                        self.state
                            .borrow()
                            .thread_mgr
                            .as_ref()
                            .and_then(|tm| unsafe { tm.GetFocus().ok() })
                            .and_then(|dm| unsafe { dm.GetTop().ok() })
                    } else {
                        None
                    }
                };
                if let Some(ctx) = prev_ctx {
                    self.finalize_context_on_blur(&ctx);
                }
                let mut st = self.state.borrow_mut();
                st.engine.reset_all();
                st.macro_buf.clear();
                st.slot.borrow_mut().clear();
            } else {
                // Force immediate refresh on Alt+Tab focus gain so per-app memory / config edits apply immediately.
                if let Some(past) = Instant::now().checked_sub(Duration::from_secs(1)) {
                    self.state.borrow_mut().last_cfg_check = past;
                }
                self.reload_config_if_changed();
                let enabled_now = self.state.borrow().engine.config.enabled;
                notify_tray_ve_state(enabled_now, false);
            }
            Ok(())
        })
    }

    fn OnTestKeyDown(
        &self,
        pic: windows_core::Ref<'_, ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        guard("OnTestKeyDown", || {
            let vk = wparam.0 as u16;
            if self.is_synthetic_key_event(vk, true) {
                return Ok(BOOL(0));
            }
            let eat = self.should_eat_key(pic.as_ref(), wparam, lparam);
            if !eat && !is_standalone_modifier_vk(vk) {
                if self.is_composing() {
                    if let Some(ctx) = pic.as_ref() {
                        // Finalize active word before passing Enter/Tab/Arrows/Esc/Ctrl+* through.
                        // Only expand macros on Enter/Tab — NEVER on Esc, arrows, or Ctrl chords.
                        let allow_macro = !UltiKeyTextService::is_modifier_down()
                            && (vk == VK_RETURN.0 || vk == VK_TAB.0);
                        self.commit_if_composing(ctx, allow_macro);
                    }
                } else if !UltiKeyTextService::is_modifier_down() {
                    // Update cross-delimiter token context for non-eaten boundary keys
                    // (e.g., Space clears code passthrough; leading `/`, `\`, `:`, `.` sets it).
                    let mut st = self.state.borrow_mut();
                    if vk == VK_SPACE.0 {
                        st.engine.commit_with_boundary(' ');
                    } else if (0x60..=0x69).contains(&vk) {
                        // Numpad 0..9: update digit-attached context (`0xDEAD`, `100ms`) without eating the key.
                        let digit = (b'0' + (vk - 0x60) as u8) as char;
                        st.engine.commit_with_boundary(digit);
                    } else if let Some(ch) = vk_to_us_qwerty(vk) {
                        if st.engine.is_filename_mode() && is_windows_illegal_filename_char(ch) {
                            // Explorer rejects `\ / : * ? " < > |` with a balloon tip; never poison
                            // code_passthrough / after_colon_no_space for the next Vietnamese word.
                            st.engine.reset_all();
                        } else {
                            st.engine.commit_with_boundary(ch);
                        }
                    } else {
                        st.engine.reset_all();
                    }
                } else {
                    self.state.borrow_mut().engine.reset_all();
                }
            }
            Ok(BOOL::from(eat))
        })
    }

    fn OnTestKeyUp(
        &self,
        _pic: windows_core::Ref<'_, ITfContext>,
        _wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Result<BOOL> {
        Ok(BOOL(0))
    }

    fn OnKeyDown(
        &self,
        pic: windows_core::Ref<'_, ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        guard("OnKeyDown", || {
            if self.is_synthetic_key_event(wparam.0 as u16, true) {
                return Ok(BOOL(0));
            }
            let Some(ctx) = pic.as_ref() else {
                return Ok(BOOL(0));
            };
            Ok(BOOL::from(self.handle_key_down(ctx, wparam, lparam)))
        })
    }

    fn OnKeyUp(
        &self,
        _pic: windows_core::Ref<'_, ITfContext>,
        _wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Result<BOOL> {
        Ok(BOOL(0))
    }

    fn OnPreservedKey(
        &self,
        pic: windows_core::Ref<'_, ITfContext>,
        rguid: *const windows_core::GUID,
    ) -> Result<BOOL> {
        guard("OnPreservedKey", || {
            if !rguid.is_null() && unsafe { *rguid } == GUID_PRESERVEDKEY_ALT_Z {
                self.reload_config_if_changed();
                self.toggle_per_app_language(pic.as_ref());
                return Ok(BOOL(1));
            }
            Ok(BOOL(0))
        })
    }
}

impl ITfCompositionSink_Impl for UltiKeyTextService_Impl {
    fn OnCompositionTerminated(
        &self,
        _ecwrite: u32,
        _pcomposition: windows_core::Ref<'_, ITfComposition>,
    ) -> Result<()> {
        guard("OnCompositionTerminated", || {
            let mut st = self.state.borrow_mut();
            // Only reset if we actually own an open underlined composition; transient atomic
            // Start+EndComposition edits in no-underline mode never populate `slot.composition`.
            if st.slot.borrow().composition.is_some() {
                st.slot.borrow_mut().clear();
                st.engine.reset_all();
                st.macro_buf.clear();
            }
            Ok(())
        })
    }
}

impl ITfDisplayAttributeProvider_Impl for UltiKeyTextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(UltiKeyEnumDisplayAttributeInfo::create(0))
    }

    fn GetDisplayAttributeInfo(
        &self,
        guid: *const windows_core::GUID,
    ) -> Result<ITfDisplayAttributeInfo> {
        if guid.is_null() {
            return Err(E_INVALIDARG.into());
        }
        if unsafe { *guid } == GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT {
            return Ok(UltiKeyDisplayAttributeInfo::create());
        }
        Err(E_INVALIDARG.into())
    }
}

#[cfg(test)]
#[path = "app_compat_tests.rs"]
mod app_compat_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qwerty_decoder_handles_shift_capslock_and_symbols() {
        // Letters XOR Shift ^ CapsLock
        assert_eq!(vk_to_us_qwerty_with_state(b'A' as u16, false, false), Some('a'));
        assert_eq!(vk_to_us_qwerty_with_state(b'A' as u16, true, false), Some('A'));
        assert_eq!(vk_to_us_qwerty_with_state(b'A' as u16, false, true), Some('A'));
        assert_eq!(vk_to_us_qwerty_with_state(b'A' as u16, true, true), Some('a'));
        assert_eq!(vk_to_us_qwerty_with_state(b'Z' as u16, false, false), Some('z'));

        // Digits & shifted symbols (unaffected by CapsLock!)
        assert_eq!(vk_to_us_qwerty_with_state(b'1' as u16, false, true), Some('1'));
        assert_eq!(vk_to_us_qwerty_with_state(b'1' as u16, true, false), Some('!'));
        assert_eq!(vk_to_us_qwerty_with_state(b'2' as u16, true, false), Some('@'));
        assert_eq!(vk_to_us_qwerty_with_state(b'0' as u16, true, false), Some(')'));

        // OEM keys
        assert_eq!(vk_to_us_qwerty_with_state(VK_OEM_MINUS.0, false, false), Some('-'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_OEM_MINUS.0, true, false), Some('_'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_OEM_4.0, false, false), Some('['));
        assert_eq!(vk_to_us_qwerty_with_state(VK_OEM_4.0, true, false), Some('{'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_OEM_6.0, false, false), Some(']'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_OEM_6.0, true, false), Some('}'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_OEM_1.0, false, false), Some(';'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_OEM_1.0, true, false), Some(':'));
        // Numpad decimal (`.`) and arithmetic operators (Shift/CapsLock invariant)
        assert_eq!(vk_to_us_qwerty_with_state(VK_DECIMAL.0, false, false), Some('.'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_DECIMAL.0, true, false), Some('.'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_DECIMAL.0, false, true), Some('.'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_MULTIPLY.0, false, false), Some('*'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_ADD.0, false, false), Some('+'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_SUBTRACT.0, false, false), Some('-'));
        assert_eq!(vk_to_us_qwerty_with_state(VK_DIVIDE.0, false, false), Some('/'));
    }

    #[test]
    fn kbdvntc_shield_covers_number_row_brackets_and_numpad_decimal() {
        for vk in b'0'..=b'9' {
            assert!(is_kbdvntc_remapped_vk(vk as u16));
        }
        assert!(is_kbdvntc_remapped_vk(VK_DECIMAL.0));
        assert!(is_kbdvntc_remapped_vk(VK_OEM_MINUS.0));
        assert!(is_kbdvntc_remapped_vk(VK_OEM_PLUS.0));
        assert!(is_kbdvntc_remapped_vk(VK_OEM_4.0));
        assert!(is_kbdvntc_remapped_vk(VK_OEM_6.0));
        assert!(!is_kbdvntc_remapped_vk(b'A' as u16));
        assert!(!is_kbdvntc_remapped_vk(VK_SPACE.0));
        assert!(!is_kbdvntc_remapped_vk(VK_OEM_COMMA.0));
        assert!(!is_kbdvntc_remapped_vk(VK_OEM_PERIOD.0));
    }

    #[test]
    fn standalone_modifiers_never_commit_prematurely() {
        assert!(is_standalone_modifier_vk(VK_SHIFT.0));
        assert!(is_standalone_modifier_vk(VK_LSHIFT.0));
        assert!(is_standalone_modifier_vk(VK_CONTROL.0));
        assert!(is_standalone_modifier_vk(VK_MENU.0));
        assert!(is_standalone_modifier_vk(VK_CAPITAL.0));
        assert!(!is_standalone_modifier_vk(VK_RETURN.0));
        assert!(!is_standalone_modifier_vk(b'A' as u16));
    }

    pub(super) static TEST_COM_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn com_refcount_tracks_live_text_service_and_vni_rehydrate_and_macros() {
        let _guard = TEST_COM_LOCK.lock().unwrap();
        use windows::Win32::Foundation::{S_FALSE, S_OK};

        // COM DLL must refuse unload while any UltiKeyTextService is alive
        let svc = UltiKeyTextService::new();
        assert_eq!(crate::DllCanUnloadNow(), S_FALSE);

        // VNI digit re-hydration support
        assert!(svc.can_rehydrate_key('a'));
        svc.state.borrow_mut().engine.config.method = InputMethod::Vni;
        assert!(svc.can_rehydrate_key('1'));
        assert!(svc.can_rehydrate_key('7'));

        // Switch back to Telex and check UniKey macro with Telex trigger (`tw`) + Esc macro suppression
        {
            let mut st = svc.state.borrow_mut();
            st.engine.config.method = InputMethod::Telex;
            st.app_cfg.macros.insert("tw".into(), "trung ương".into());
            st.app_cfg.macros.insert(";vn".into(), "Việt Nam".into());
            st.engine.push_char('t');
            st.engine.push_char('w');
        }
        let svc_obj = windows_core::ComObject::new(svc);
        assert_eq!(
            svc_obj.finalize_buffer_with_boundary(Some(' '), true).0,
            "trung ương"
        );

        // Pressing Esc (`allow_macro = false`) on `;vn` must NOT expand to `Việt Nam`
        svc_obj.state.borrow_mut().macro_buf.push_str(";vn");
        assert_eq!(svc_obj.finalize_buffer_with_boundary(None, false).0, ";vn");

        // After dropping the COM object, DLL_REF_COUNT returns to 0 (S_OK)
        drop(svc_obj);
        assert_eq!(crate::DllCanUnloadNow(), S_OK);
    }

    #[test]
    fn all_recommended_macros_end_to_end_and_multiline_sendinput_layout() {
        let _guard = TEST_COM_LOCK.lock().unwrap();
        use ultikey_core::config::RECOMMENDED_MACROS;

        let svc = UltiKeyTextService::new();
        {
            let mut st = svc.state.borrow_mut();
            st.app_cfg = AppConfig::default();
            st.engine.config = st.app_cfg.to_engine_config(None);
        }
        let svc_obj = windows_core::ComObject::new(svc);

        // 1. Simulate typing EVERY single one of the 15 recommended single-line macros into macro_buf
        for &(key, _) in RECOMMENDED_MACROS {
            for ch in key.chars() {
                assert!(
                    svc_obj.is_word_key(ch),
                    "key {key}: char {ch:?} was rejected by is_word_key"
                );
                svc_obj.state.borrow_mut().macro_buf.push(ch);
            }

            assert!(
                !svc_obj.pending_macro_is_multiline(),
                "default macro {key} must stay single-line"
            );
            // Enter & Tab are eaten while composing so OnKeyDown commits cleanly before forwarding
            assert!(svc_obj.should_eat_key(None, WPARAM(VK_RETURN.0 as usize), LPARAM(0)));
            assert!(svc_obj.should_eat_key(None, WPARAM(VK_TAB.0 as usize), LPARAM(0)));
            assert!(svc_obj.should_eat_key(None, WPARAM(VK_SPACE.0 as usize), LPARAM(0)));

            let (out, left_steps, has_cursor) = svc_obj.finalize_buffer_with_boundary(Some(' '), true);
            assert_eq!(left_steps, 0);
            assert!(!has_cursor);
            assert_ne!(out, key, "macro {key} did not expand");
            assert!(
                !out.contains('{') && !out.contains('}'),
                "macro {key} left placeholder: {out}"
            );
            assert!(!out.contains('\n'), "default macro {key} unexpectedly had newline");
            assert!(!svc_obj.is_composing());
            // Once committed (not composing), forwarded Enter & Tab must pass straight through
            assert!(!svc_obj.should_eat_key(None, WPARAM(VK_RETURN.0 as usize), LPARAM(0)));
            assert!(!svc_obj.should_eat_key(None, WPARAM(VK_TAB.0 as usize), LPARAM(0)));
        }

        // 2. Verify custom multi-line macro still builds balanced SendInput events cleanly
        {
            let mut st = svc_obj.state.borrow_mut();
            st.app_cfg
                .macros
                .insert(";ml".into(), "Dòng 1\nDòng 2\nDòng 3".into());
            st.macro_buf.push_str(";ml");
        }
        assert!(svc_obj.pending_macro_is_multiline());
        assert!(svc_obj.should_eat_key(None, WPARAM(VK_RETURN.0 as usize), LPARAM(0)));
        assert!(svc_obj.should_eat_key(None, WPARAM(VK_TAB.0 as usize), LPARAM(0)));
        let (ml_text, _, _) = svc_obj.finalize_buffer_with_boundary(None, true);
        let events = build_multiline_sendinput_events(&format!("{ml_text} "));
        let non_newlines_utf16: usize = format!("{ml_text} ")
            .split('\n')
            .map(|l| l.encode_utf16().count())
            .sum();
        assert_eq!(events.len(), non_newlines_utf16 * 2 + 2 * 4);

        let mut shift_depth = 0i32;
        let mut return_presses = 0usize;
        let mut unicode_units: Vec<u16> = Vec::new();
        for ev in &events {
            let ki = unsafe { ev.Anonymous.ki };
            if ki.dwFlags.contains(KEYEVENTF_UNICODE) {
                assert_eq!(shift_depth, 0);
                if !ki.dwFlags.contains(KEYEVENTF_KEYUP) {
                    unicode_units.push(ki.wScan);
                }
            } else if ki.wVk == VK_LSHIFT {
                if ki.dwFlags.contains(KEYEVENTF_KEYUP) {
                    shift_depth -= 1;
                } else {
                    shift_depth += 1;
                }
            } else if ki.wVk == VK_RETURN && !ki.dwFlags.contains(KEYEVENTF_KEYUP) {
                assert_eq!(shift_depth, 1);
                return_presses += 1;
            }
        }
        assert_eq!(shift_depth, 0);
        assert_eq!(return_presses, 2);
        let reconstructed = String::from_utf16(&unicode_units).unwrap();
        assert_eq!(reconstructed, format!("{ml_text} ").replace('\n', ""));

        // 3. Verify URL passthrough guard: `/mail` must NOT trigger inside `https://example.com/mail`
        {
            let mut st = svc_obj.state.borrow_mut();
            st.app_cfg.macros.insert("/mail".into(), "EXPANDED".into());
            st.engine.commit_with_boundary('/'); // enters code_passthrough
            assert!(st.engine.is_code_passthrough());
        }
        assert!(!svc_obj.is_word_key('/'));

        // Reset via Space -> `/mail` DOES work cleanly at start of a normal word
        svc_obj.state.borrow_mut().engine.commit_with_boundary(' ');
        assert!(svc_obj.is_word_key('/'));

        // 4. Verify punctuation toggle (`macro_on_punctuation = false`)
        {
            let mut st = svc_obj.state.borrow_mut();
            st.app_cfg.macro_on_punctuation = false;
            st.macro_buf.push_str(";vn");
        }
        let allow_punct = svc_obj.state.borrow().app_cfg.macro_on_punctuation;
        assert_eq!(
            svc_obj.finalize_buffer_with_boundary(Some('.'), allow_punct).0,
            ";vn"
        );

        // 5. Verify `{cursor}` macro eats Tab & Enter cleanly and returns exact left_steps
        {
            let mut st = svc_obj.state.borrow_mut();
            st.app_cfg
                .macros
                .insert(";a".into(), "<a href=\"{cursor}\"></a>".into());
            st.macro_buf.push_str(";a");
        }
        assert!(svc_obj.pending_macro_has_cursor());
        assert!(svc_obj.should_eat_key(None, WPARAM(VK_TAB.0 as usize), LPARAM(0)));
        assert!(svc_obj.should_eat_key(None, WPARAM(VK_RETURN.0 as usize), LPARAM(0)));
        assert_eq!(
            svc_obj.finalize_buffer_with_boundary(None, true),
            ("<a href=\"\"></a>".to_string(), 6, true)
        );

        // 6. Verify VK_LEFT SendInput temporarily releases held Shift so caret moves without selecting text
        let left_with_shift = build_left_arrow_sendinput_events(3, true, false);
        assert_eq!(left_with_shift.len(), 8); // LShift up + 3*(Left down+up) + LShift down
        unsafe {
            let first = left_with_shift[0].Anonymous.ki;
            let arrow_down = left_with_shift[1].Anonymous.ki;
            let arrow_up = left_with_shift[2].Anonymous.ki;
            let last = left_with_shift[7].Anonymous.ki;
            assert_eq!(first.wVk, VK_LSHIFT);
            assert!(first.dwFlags.contains(KEYEVENTF_KEYUP));
            assert_eq!(arrow_down.wVk, VK_LEFT);
            assert!(arrow_down.dwFlags.contains(KEYEVENTF_EXTENDEDKEY));
            assert!(!arrow_down.dwFlags.contains(KEYEVENTF_KEYUP));
            assert_eq!(arrow_up.wVk, VK_LEFT);
            assert!(arrow_up.dwFlags.contains(KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP));
            assert_eq!(last.wVk, VK_LSHIFT);
            assert!(!last.dwFlags.contains(KEYEVENTF_KEYUP));
        }

        drop(svc_obj);
    }

    #[test]
    fn per_app_memory_and_esc_eat_behavior() {
        let _guard = TEST_COM_LOCK.lock().unwrap();
        let tmp_states = std::env::temp_dir().join(format!(
            "ultikey_tsf_app_mem_{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp_states);

        let svc = UltiKeyTextService::new();
        {
            let mut st = svc.state.borrow_mut();
            st.app_cfg = AppConfig::default();
            st.host_exe = Some("code.exe".to_string());
            st.app_states_path = tmp_states.clone();
            st.remembered_enabled = None;
            st.engine.config = st.compute_engine_config();
            // `code.exe` defaults to English via `english_apps`
            assert!(!st.engine.config.enabled);
        }
        let svc_obj = windows_core::ComObject::new(svc);

        // Simulate Alt+Z toggle inside `code.exe` -> enables Vietnamese and persists to app_states.json
        svc_obj.toggle_per_app_language(None);
        assert!(svc_obj.state.borrow().engine.config.enabled);
        assert_eq!(get_app_state(&tmp_states, "code.exe"), Some(true));

        // While typing transformed Vietnamese `vieetj` -> `việt`, Esc MUST be eaten to restore raw ASCII
        {
            let mut st = svc_obj.state.borrow_mut();
            for ch in "vieetj".chars() {
                st.engine.push_char(ch);
            }
            assert_eq!(st.engine.current_text(), "việt");
        }
        assert!(svc_obj.should_eat_key(None, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)));

        // While typing plain ASCII `hello` (no Vietnamese marks), Esc MUST pass through
        {
            let mut st = svc_obj.state.borrow_mut();
            st.engine.reset_all();
            for ch in "hello".chars() {
                st.engine.push_char(ch);
            }
        }
        assert!(!svc_obj.should_eat_key(None, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)));

        drop(svc_obj);
        let _ = fs::remove_file(&tmp_states);
    }

    #[test]
    fn hotkey_to_preserved_key_covers_all_variants() {
        let alt_z = hotkey_to_preserved_key(AppToggleHotkey::AltZ).unwrap();
        assert_eq!(alt_z.uVKey, 0x5A);
        assert_eq!(alt_z.uModifiers, TF_MOD_ALT);

        let ctrl_alt_z = hotkey_to_preserved_key(AppToggleHotkey::CtrlAltZ).unwrap();
        assert_eq!(ctrl_alt_z.uModifiers, TF_MOD_CONTROL | TF_MOD_ALT);

        let ctrl_shift_z = hotkey_to_preserved_key(AppToggleHotkey::CtrlShiftZ).unwrap();
        assert_eq!(ctrl_shift_z.uModifiers, TF_MOD_CONTROL | TF_MOD_SHIFT);

        assert!(hotkey_to_preserved_key(AppToggleHotkey::Disabled).is_none());

        assert!(matches_app_toggle_hotkey_with_state(
            AppToggleHotkey::AltZ,
            0x5A,
            false,
            true,
            false,
            false
        ));
        assert!(!matches_app_toggle_hotkey_with_state(
            AppToggleHotkey::AltZ,
            0x5A,
            true,
            true,
            false,
            false
        ));
        assert!(matches_app_toggle_hotkey_with_state(
            AppToggleHotkey::CtrlAltZ,
            0x5A,
            true,
            true,
            false,
            false
        ));
        assert!(matches_app_toggle_hotkey_with_state(
            AppToggleHotkey::CtrlShiftZ,
            0x5A,
            true,
            false,
            true,
            false
        ));
        assert!(!matches_app_toggle_hotkey_with_state(
            AppToggleHotkey::Disabled,
            0x5A,
            false,
            true,
            false,
            false
        ));
    }

    #[test]
    fn enter_and_tab_eat_while_composing_and_build_balanced_forward_inputs() {
        let _guard = TEST_COM_LOCK.lock().unwrap();
        let svc = UltiKeyTextService::new();
        {
            let mut st = svc.state.borrow_mut();
            st.app_cfg = AppConfig::default();
            st.engine.config = st.app_cfg.to_engine_config(None);
            for ch in "mucj".chars() {
                st.engine.push_char(ch);
            }
        }
        let svc_obj = windows_core::ComObject::new(svc);

        assert!(svc_obj.is_composing());
        assert!(svc_obj.should_eat_key(None, WPARAM(VK_RETURN.0 as usize), LPARAM(0)));
        assert!(svc_obj.should_eat_key(None, WPARAM(VK_TAB.0 as usize), LPARAM(0)));

        let (committed, left_steps, has_cursor) =
            svc_obj.finalize_buffer_with_boundary(None, true);
        assert_eq!(committed, "mục");
        assert_eq!(left_steps, 0);
        assert!(!has_cursor);
        assert!(!svc_obj.is_composing());

        // Forwarded Enter/Tab after commit must pass straight through without recursion.
        assert!(!svc_obj.should_eat_key(None, WPARAM(VK_RETURN.0 as usize), LPARAM(0)));
        assert!(!svc_obj.should_eat_key(None, WPARAM(VK_TAB.0 as usize), LPARAM(0)));

        for vk in [VK_RETURN, VK_TAB] {
            let evs = build_commit_trigger_sendinput_events(vk);
            unsafe {
                let down = evs[0].Anonymous.ki;
                let up = evs[1].Anonymous.ki;
                assert_eq!(down.wVk, vk);
                assert_eq!(up.wVk, vk);
                assert!(!down.dwFlags.contains(KEYEVENTF_KEYUP));
                assert!(up.dwFlags.contains(KEYEVENTF_KEYUP));
            }
        }

        drop(svc_obj);
    }

    #[test]
    fn clear_win32_edit_selection_removes_partial_and_full_highlight() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetWindowTextW, WINDOW_EX_STYLE, WS_OVERLAPPED,
        };
        const EM_SETSEL: u32 = 0x00B1;

        let cls: Vec<u16> = "Edit\0".encode_utf16().collect();
        let initial: Vec<u16> = "Zalo Alo\0".encode_utf16().collect();
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(cls.as_ptr()),
                PCWSTR(initial.as_ptr()),
                WS_OVERLAPPED,
                0,
                0,
                200,
                24,
                None,
                None,
                None,
                None,
            )
            .expect("Edit test control must be created");

            assert!(is_win32_edit_hwnd(hwnd));
            assert!(!win32_edit_has_selection(hwnd));
            assert!(!clear_win32_edit_selection_for_hwnd(hwnd));

            // 1. Highlight trailing word "Alo" (5..8) -> must clear cleanly to "Zalo "
            let _ = SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(5)), Some(LPARAM(8)));
            assert!(win32_edit_has_selection(hwnd));
            assert!(clear_win32_edit_selection_for_hwnd(hwnd));
            assert!(!win32_edit_has_selection(hwnd));
            let mut buf = [0u16; 32];
            let n = GetWindowTextW(hwnd, &mut buf) as usize;
            assert_eq!(String::from_utf16_lossy(&buf[..n]), "Zalo ");

            // 2. Highlight entire remaining name (F2 rename / Ctrl+A: 0..5) -> clears to ""
            let _ = SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(5)));
            assert!(win32_edit_has_selection(hwnd));
            assert!(clear_win32_edit_selection_for_hwnd(hwnd));
            assert!(!win32_edit_has_selection(hwnd));
            let n2 = GetWindowTextW(hwnd, &mut buf) as usize;
            assert_eq!(String::from_utf16_lossy(&buf[..n2]), "");

            let _ = DestroyWindow(hwnd);
        }
    }

    #[test]
    fn explorer_rename_f2_file_stem_readonly_and_non_edit_controls() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetWindowTextW, WINDOW_EX_STYLE, WINDOW_STYLE,
            WS_OVERLAPPED,
        };
        const EM_SETSEL: u32 = 0x00B1;

        let edit_cls: Vec<u16> = "Edit\0".encode_utf16().collect();
        let file_name: Vec<u16> = "báo cáo.docx\0".encode_utf16().collect();
        unsafe {
            // 1. Explorer F2 on a file selects ONLY the stem ("báo cáo", UTF-16 0..7), leaving ".docx"
            let edit_hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(edit_cls.as_ptr()),
                PCWSTR(file_name.as_ptr()),
                WS_OVERLAPPED,
                0,
                0,
                220,
                24,
                None,
                None,
                None,
                None,
            )
            .expect("Edit control must be created");
            let _ = SendMessageW(edit_hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(7)));
            assert!(win32_edit_has_selection(edit_hwnd));
            assert!(clear_win32_edit_selection_for_hwnd(edit_hwnd));
            let mut buf = [0u16; 64];
            let n = GetWindowTextW(edit_hwnd, &mut buf) as usize;
            assert_eq!(
                String::from_utf16_lossy(&buf[..n]),
                ".docx",
                "clearing F2 file stem must preserve extension untouched"
            );
            let _ = DestroyWindow(edit_hwnd);

            // 2. Read-only Edit (Explorer Properties -> Location box) must NEVER be modified
            let ro_text: Vec<u16> = "C:\\Users\\Demo\0".encode_utf16().collect();
            let ro_hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(edit_cls.as_ptr()),
                PCWSTR(ro_text.as_ptr()),
                WINDOW_STYLE(WS_OVERLAPPED.0 | ES_READONLY),
                0,
                0,
                220,
                24,
                None,
                None,
                None,
                None,
            )
            .expect("Read-only Edit must be created");
            let _ = SendMessageW(ro_hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(13)));
            assert!(!is_win32_edit_hwnd(ro_hwnd));
            assert!(!win32_edit_has_selection(ro_hwnd));
            assert!(!clear_win32_edit_selection_for_hwnd(ro_hwnd));
            let n_ro = GetWindowTextW(ro_hwnd, &mut buf) as usize;
            assert_eq!(String::from_utf16_lossy(&buf[..n_ro]), "C:\\Users\\Demo");
            let _ = DestroyWindow(ro_hwnd);

            // 3. Non-Edit Win32 control ("Static") must be ignored
            let static_cls: Vec<u16> = "Static\0".encode_utf16().collect();
            let st_hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(static_cls.as_ptr()),
                PCWSTR(ro_text.as_ptr()),
                WS_OVERLAPPED,
                0,
                0,
                100,
                20,
                None,
                None,
                None,
                None,
            )
            .expect("Static control must be created");
            assert!(!is_win32_edit_hwnd(st_hwnd));
            let _ = DestroyWindow(st_hwnd);
        }
    }

    #[test]
    fn explorer_rename_esc_f2_shift_and_kbdvntc_digits_behavior() {
        let _guard = TEST_COM_LOCK.lock().unwrap();
        const VK_F2_U16: u16 = 0x71;

        let svc = UltiKeyTextService::new();
        {
            let mut st = svc.state.borrow_mut();
            st.app_cfg = AppConfig::default();
            st.engine.config = st.app_cfg.to_engine_config(None);
        }
        let svc_obj = windows_core::ComObject::new(svc);

        // F2 (rename shortcut) is NEVER eaten, whether idle or composing
        assert!(!svc_obj.should_eat_key(None, WPARAM(VK_F2_U16 as usize), LPARAM(0)));

        // Digits & brackets (e.g. `2026-tài-liệu`, `[Nháp]`) are ALWAYS shielded from KBDVNTC
        for vk in [0x30u16, 0x32, 0x39, VK_OEM_MINUS.0, VK_OEM_PLUS.0, VK_OEM_4.0, VK_OEM_6.0] {
            assert!(
                svc_obj.should_eat_key(None, WPARAM(vk as usize), LPARAM(0)),
                "KBDVNTC key 0x{vk:X} must be eaten so Explorer never gets ăâêô instead of digits/symbols"
            );
        }

        // Shift mid-word ("Dự Án") is a standalone modifier and must never prematurely commit
        assert!(is_standalone_modifier_vk(VK_SHIFT.0));
        assert!(is_standalone_modifier_vk(VK_LSHIFT.0));
        assert!(is_standalone_modifier_vk(VK_RSHIFT.0));

        // Esc on untransformed ASCII ("Alo") must NOT be eaten -> immediately cancels Explorer rename
        {
            let mut st = svc_obj.state.borrow_mut();
            for ch in "Alo".chars() {
                st.engine.push_char(ch);
            }
        }
        assert!(svc_obj.is_composing());
        assert!(!svc_obj.should_eat_key(None, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)));
        assert!(!svc_obj.should_eat_key(None, WPARAM(VK_F2_U16 as usize), LPARAM(0)));

        // Esc on transformed Vietnamese ("mục") IS eaten once to restore raw ASCII ("mucj")
        {
            let mut st = svc_obj.state.borrow_mut();
            st.engine.reset_all();
            for ch in "mucj".chars() {
                st.engine.push_char(ch);
            }
            assert_eq!(st.engine.current_text(), "mục");
        }
        assert!(svc_obj.should_eat_key(None, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)));

        drop(svc_obj);
    }
}
