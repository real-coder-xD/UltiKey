// Rust | crates/ultikey-gui/src/tray/switcher.rs | Silent Windows language switch chords & popup cloaking

use super::*;

/// Windows native input-language switch chords:
/// - `LeftAltShift` / `LeftCtrlShift` switch silently with ZERO right-side Windows flyout popup
///   when configured in `HKCU\Keyboard Layout\Toggle`.
/// - `WinSpace` is the universal Windows 10/11 default when `Language Hotkey` is unset or `"3"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SwitchChord {
    LeftAltShift,
    LeftCtrlShift,
    WinSpace,
}

pub(super) fn parse_toggle_language_hotkey(raw: Option<&str>) -> SwitchChord {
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
pub(super) fn ensure_silent_language_hotkey() {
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
            use windows::Win32::UI::WindowsAndMessaging::{
                SMTO_ABORTIFHUNG, SPIF_SENDCHANGE, SYSTEM_PARAMETERS_INFO_ACTION,
                SendMessageTimeoutW, SystemParametersInfoW,
            };
            const SPI_SETLANGTOGGLE: SYSTEM_PARAMETERS_INFO_ACTION =
                SYSTEM_PARAMETERS_INFO_ACTION(0x005B);
            let _ = RegCloseKey(hkey);
            // Notify win32k to immediately reload `gfsLangToggle` in the live session (without logoff)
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

pub(super) fn detect_silent_windows_switch_chord() -> SwitchChord {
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
pub(super) fn build_switch_chord_inputs(chord: SwitchChord) -> [INPUT; 4] {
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
pub(super) fn build_win_space_inputs() -> [INPUT; 4] {
    build_switch_chord_inputs(SwitchChord::WinSpace)
}

/// Check whether the user is currently holding any modifier key (`Ctrl`/`Alt`/`Shift`/`Win`)
/// so synthetic switch chords never collide with an in-progress user chord.
pub(super) fn are_modifier_keys_held() -> bool {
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
pub(super) static SWITCHER_UNCLOAK_EXTENSIONS: AtomicU32 = AtomicU32::new(0);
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
    let mut rc = RECT::default();
    if unsafe { GetWindowRect(h, &mut rc) }.is_err() {
        return;
    }
    if rc.left <= -30000 {
        return;
    }
    // Preserve the original on-screen coordinates the first time; always re-park if InputSwitch.dll
    // moved the popup back on-screen during EVENT_OBJECT_SHOW.
    if entry.moved_from.is_none() {
        entry.moved_from = Some((rc.left, rc.top));
    }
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
pub(super) fn release_switcher_suppression(force: bool) -> bool {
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
pub(super) fn send_switch_chord_async_ex(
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
pub(super) fn send_win_space_async_ex(pre_delay_ms: u64, notify_hwnd: Option<HWND>) -> bool {
    send_switch_chord_async_ex(SwitchChord::WinSpace, pre_delay_ms, notify_hwnd)
}

#[cfg(test)]
pub(super) fn send_win_space_async() -> bool {
    send_win_space_async_ex(0, None)
}
