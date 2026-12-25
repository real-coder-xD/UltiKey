// Rust | crates/ultikey-tsf/src/edit_session.rs | Minimal zero-overhead TSF ITfEditSession + Win32 Edit CUAS support

use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::TextServices::{
    GUID_COMPARTMENT_TRANSITORYEXTENSION, GUID_COMPARTMENT_TRANSITORYEXTENSION_DOCUMENTMANAGER,
    GUID_COMPARTMENT_TRANSITORYEXTENSION_PARENT, GUID_PROP_ATTRIBUTE,
    INSERT_TEXT_AT_SELECTION_FLAGS, ITfCompartmentMgr, ITfComposition, ITfCompositionSink,
    ITfContext, ITfContextComposition, ITfEditSession, ITfEditSession_Impl, ITfInsertAtSelection,
    ITfRange, TF_AE_NONE, TF_ANCHOR_END, TF_DEFAULT_SELECTION, TF_IAS_QUERYONLY, TF_SELECTION,
    TF_SELECTIONSTYLE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, FindWindowExW, GA_PARENT, GA_ROOT, GWL_STYLE, GetAncestor, GetClassNameW,
    GetDesktopWindow, GetParent, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsChild, IsWindow, IsWindowVisible, SendMessageW,
};
use windows_core::{BOOL, Interface, PCWSTR, Result, implement};

const EM_GETSEL: u32 = 0x00B0;
const EM_SETSEL: u32 = 0x00B1;
const EM_LINEINDEX: u32 = 0x00BB;
const EM_REPLACESEL: u32 = 0x00C2;
const EM_GETLINE: u32 = 0x00C4;
const EM_LINEFROMCHAR: u32 = 0x00C9;
const ES_PASSWORD: u32 = 0x0020;
const ES_READONLY: u32 = 0x0800;

/// Maximum UTF-16 buffer read via `EM_GETLINE` in O(1) per keystroke.
const WIN32_EDIT_LINE_CAP: usize = 4096;
/// Safety cap for full-text fallback when editing a single line longer than `WIN32_EDIT_LINE_CAP`.
const WIN32_EDIT_FULL_CAP: usize = 262_144;

pub(crate) fn hwnd_class_name(hwnd: HWND) -> String {
    if hwnd.0.is_null() {
        return String::new();
    }
    let mut cls = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut cls) } as usize;
    String::from_utf16_lossy(&cls[..len])
}

/// Matches Windows' built-in floating default IME composition windows created by `msctf.dll` / `user32.dll`:
/// - `"MSCTFIME Composition"`: the classic white box with dotted grip + sunken text + green arrow
/// - `"DefaultCompositionWindow"`: fallback default IME composition window
/// - `"CiceroUIWndFrame"` / `"MSCTFIME UI"` / `"IME"`: TSF Transitory Extension / IME UI frames
pub(crate) fn is_floating_ime_window_class(cls: &str) -> bool {
    cls.eq_ignore_ascii_case("MSCTFIME Composition")
        || cls.eq_ignore_ascii_case("DefaultCompositionWindow")
        || cls.eq_ignore_ascii_case("CiceroUIWndFrame")
        || cls.eq_ignore_ascii_case("MSCTFIME UI")
        || cls.eq_ignore_ascii_case("IME")
}

/// Strictly matches ONLY dedicated floating composition popups (`"MSCTFIME Composition"` and
/// `"DefaultCompositionWindow"`), which are NEVER used by the Windows Language Bar.
pub(crate) fn is_dedicated_comp_popup_class(cls: &str) -> bool {
    cls.eq_ignore_ascii_case("MSCTFIME Composition")
        || cls.eq_ignore_ascii_case("DefaultCompositionWindow")
}

/// Resolve the focused HWND for floating-popup tracking: prefers `GetFocus()`, falling back to
/// `context.GetActiveView()?.GetWnd()`.
pub(crate) fn resolve_target_hwnd(context: &ITfContext) -> HWND {
    let focus = unsafe { GetFocus() };
    if !focus.0.is_null() {
        return focus;
    }
    unsafe { context.GetActiveView().ok().and_then(|v| v.GetWnd().ok()) }.unwrap_or_default()
}

pub(crate) fn is_native_inline_protected_class(cls: &str) -> bool {
    let lower = cls.to_ascii_lowercase();
    lower == "edit"
        || lower.starts_with("richedit")
        || lower.starts_with("chrome_widgetwin")
        || lower == "mozillawindowclass"
        || lower == "_wwg"
        || lower == "windows.ui.core.corewindow"
        || lower == "applicationframewindow"
}

/// Returns true if `hwnd` is a known native inline-IME control (`Edit`, `RichEdit*`, Chromium,
/// Firefox, Word, UWP) that must NEVER be hijacked into the CUAS `SendInput` fallback.
pub(crate) fn is_protected_inline_hwnd(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    if is_win32_edit_hwnd(hwnd) || is_richedit_hwnd(hwnd) {
        return true;
    }
    let cls = hwnd_class_name(hwnd);
    is_native_inline_protected_class(&cls)
}

fn hwnd_or_ancestor_is_floating_ime(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    if is_floating_ime_window_class(&hwnd_class_name(hwnd)) {
        return true;
    }
    if let Ok(parent) = unsafe { GetParent(hwnd) }
        && !parent.0.is_null()
        && is_floating_ime_window_class(&hwnd_class_name(parent))
    {
        return true;
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    !root.0.is_null() && root != hwnd && is_floating_ime_window_class(&hwnd_class_name(root))
}

fn is_visible_nonzero_window(hwnd: HWND) -> bool {
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return false;
    }
    let mut rc = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok() && rc.right > rc.left && rc.bottom > rc.top
}

const CLS_MSCTFIME_COMP: &[u16] = &[
    b'M' as u16, b'S' as u16, b'C' as u16, b'T' as u16, b'F' as u16, b'I' as u16, b'M' as u16,
    b'E' as u16, b' ' as u16, b'C' as u16, b'o' as u16, b'm' as u16, b'p' as u16, b'o' as u16,
    b's' as u16, b'i' as u16, b't' as u16, b'i' as u16, b'o' as u16, b'n' as u16, 0,
];
const CLS_DEFAULT_COMP: &[u16] = &[
    b'D' as u16, b'e' as u16, b'f' as u16, b'a' as u16, b'u' as u16, b'l' as u16, b't' as u16,
    b'C' as u16, b'o' as u16, b'm' as u16, b'p' as u16, b'o' as u16, b's' as u16, b'i' as u16,
    b't' as u16, b'i' as u16, b'o' as u16, b'n' as u16, b'W' as u16, b'i' as u16, b'n' as u16,
    b'd' as u16, b'o' as u16, b'w' as u16, 0,
];
const CLS_CICERO_FRAME: &[u16] = &[
    b'C' as u16, b'i' as u16, b'c' as u16, b'e' as u16, b'r' as u16, b'o' as u16, b'U' as u16,
    b'I' as u16, b'W' as u16, b'n' as u16, b'd' as u16, b'F' as u16, b'r' as u16, b'a' as u16,
    b'm' as u16, b'e' as u16, 0,
];
const CLS_MSCTFIME_UI: &[u16] = &[
    b'M' as u16, b'S' as u16, b'C' as u16, b'T' as u16, b'F' as u16, b'I' as u16, b'M' as u16,
    b'E' as u16, b' ' as u16, b'U' as u16, b'I' as u16, 0,
];

fn hwnd_belongs_to_current_process(hwnd: HWND) -> bool {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid == unsafe { GetCurrentProcessId() }
}

/// Checks whether Windows is currently displaying ANY dedicated floating default composition box
/// belonging to the active session (`CiceroUIWndFrame` titled `"DefaultCompositionWindow"`,
/// or `"MSCTFIME Composition"` / `"DefaultCompositionWindow"` owned by the current process).
/// Never triggers on background `MSCTFIME UI` / `IME` helper windows or another app's stale UI.
pub(crate) fn has_visible_dedicated_comp_popup() -> bool {
    // 1. `CiceroUIWndFrame` titled `"DefaultCompositionWindow"` (exact Windows green-arrow popup)
    let mut prev: Option<HWND> = None;
    while let Ok(hwnd) = unsafe {
        FindWindowExW(
            None,
            prev,
            PCWSTR(CLS_CICERO_FRAME.as_ptr()),
            PCWSTR(CLS_DEFAULT_COMP.as_ptr()),
        )
    } {
        if hwnd.0.is_null() {
            break;
        }
        prev = Some(hwnd);
        if is_visible_nonzero_window(hwnd) {
            return true;
        }
    }

    // 2. Class `"MSCTFIME Composition"` or `"DefaultCompositionWindow"` in the current process
    for cls in [CLS_MSCTFIME_COMP, CLS_DEFAULT_COMP] {
        let mut prev: Option<HWND> = None;
        while let Ok(hwnd) =
            unsafe { FindWindowExW(None, prev, PCWSTR(cls.as_ptr()), PCWSTR::null()) }
        {
            if hwnd.0.is_null() {
                break;
            }
            prev = Some(hwnd);
            if hwnd_belongs_to_current_process(hwnd) && is_visible_nonzero_window(hwnd) {
                return true;
            }
        }
    }
    // 3. Nested children inside our process's `MSCTFIME UI` / `CiceroUIWndFrame` containers
    unsafe extern "system" fn child_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if is_visible_nonzero_window(hwnd) {
            let cls = hwnd_class_name(hwnd);
            if is_dedicated_comp_popup_class(&cls) {
                unsafe {
                    *(lparam.0 as *mut bool) = true;
                }
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    for container in [CLS_MSCTFIME_UI, CLS_CICERO_FRAME] {
        let mut prev: Option<HWND> = None;
        while let Ok(hwnd) =
            unsafe { FindWindowExW(None, prev, PCWSTR(container.as_ptr()), PCWSTR::null()) }
        {
            if hwnd.0.is_null() {
                break;
            }
            prev = Some(hwnd);
            if !hwnd_belongs_to_current_process(hwnd) {
                continue;
            }
            let mut found = false;
            unsafe {
                let _ = EnumChildWindows(
                    Some(hwnd),
                    Some(child_proc),
                    LPARAM(&mut found as *mut bool as isize),
                );
            }
            if found {
                return true;
            }
        }
    }
    false
}

/// Counts visible non-zero-size floating composition frames (`MSCTFIME Composition`,
/// `DefaultCompositionWindow`, `CiceroUIWndFrame`) in the current process.
/// Deliberately excludes background helper classes (`MSCTFIME UI`, `IME`) and unrelated processes
/// so inline Win32 `Edit` / File Explorer Rename / Notepad never false-trigger.
pub(crate) fn count_visible_floating_ime_popups_global() -> usize {
    let mut count = 0usize;
    for cls in [CLS_MSCTFIME_COMP, CLS_DEFAULT_COMP, CLS_CICERO_FRAME] {
        let mut prev: Option<HWND> = None;
        while let Ok(hwnd) =
            unsafe { FindWindowExW(None, prev, PCWSTR(cls.as_ptr()), PCWSTR::null()) }
        {
            if hwnd.0.is_null() {
                break;
            }
            prev = Some(hwnd);
            if hwnd_belongs_to_current_process(hwnd) && is_visible_nonzero_window(hwnd) {
                count += 1;
            }
        }
    }
    count
}

/// Detects whether `context` belongs to a Windows TSF Transitory Extension floating popup
/// (`TF_TRANSITORYEXTENSION_FLOATING` / `ATSELECTION` / `CiceroUIWndFrame` / `MSCTFIME UI`).
/// Strictly false for native TSF hosts (Chrome, Edge, VS Code, Electron, Word, RichEdit,
/// Win11 Notepad) and classic inline Win32 `Edit` controls (Win10 Notepad, Explorer).
pub(crate) fn is_transitory_floating_context(context: &ITfContext) -> bool {
    if let Ok(dm) = unsafe { context.GetDocumentMgr() }
        && let Ok(mgr) = dm.cast::<ITfCompartmentMgr>()
    {
        if let Ok(comp) = unsafe { mgr.GetCompartment(&GUID_COMPARTMENT_TRANSITORYEXTENSION) }
            && let Ok(var) = unsafe { comp.GetValue() }
            && i32::try_from(&var).is_ok_and(|v| v != 0)
        {
            return true;
        }
        if let Ok(comp) =
            unsafe { mgr.GetCompartment(&GUID_COMPARTMENT_TRANSITORYEXTENSION_PARENT) }
            && let Ok(var) = unsafe { comp.GetValue() }
            && !var.is_empty()
        {
            return true;
        }
        if let Ok(comp) =
            unsafe { mgr.GetCompartment(&GUID_COMPARTMENT_TRANSITORYEXTENSION_DOCUMENTMANAGER) }
            && let Ok(var) = unsafe { comp.GetValue() }
            && !var.is_empty()
        {
            return true;
        }
    }
    if let Ok(view) = unsafe { context.GetActiveView() }
        && let Ok(vh) = unsafe { view.GetWnd() }
        && hwnd_or_ancestor_is_floating_ime(vh)
    {
        return true;
    }
    false
}

pub(crate) fn is_win32_edit_hwnd(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let cls = hwnd_class_name(hwnd);
    if !cls.eq_ignore_ascii_case("Edit") {
        return false;
    }
    // Never mistake the internal Edit box of Windows' floating `CiceroUIWndFrame` / `MSCTFIME UI`
    // popup for a real host Win32 Edit control (Notepad/Explorer).
    if hwnd_or_ancestor_is_floating_ime(hwnd) {
        return false;
    }
    // Never treat read-only Win32 Edit controls (e.g. Explorer Properties Location box) as editable.
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    (style & ES_READONLY) == 0
}

/// Classify whether an ancestor class chain (starting from immediate parent upward) belongs to a
/// Windows File Explorer / Desktop / Common File Dialog inline folder/file rename `Edit` control.
/// Strictly excludes Explorer Address Bar, Explorer Search Box, Save As File-name ComboBox, and Notepad.
pub(crate) fn classify_shell_rename_ancestors(ancestors: &[&str]) -> bool {
    if ancestors.is_empty() {
        return false;
    }
    for &cls in ancestors {
        if cls.eq_ignore_ascii_case("ComboBox")
            || cls.eq_ignore_ascii_case("ComboBoxEx32")
            || cls.eq_ignore_ascii_case("Address Band Root")
            || cls.eq_ignore_ascii_case("SearchEditBoxWrapperClass")
            || cls.eq_ignore_ascii_case("Search Box")
            || cls.eq_ignore_ascii_case("UniversalSearchBand")
        {
            return false;
        }
    }
    let parent = ancestors[0];
    if parent.eq_ignore_ascii_case("UIRenameEdit") {
        return true;
    }
    if ancestors
        .iter()
        .any(|c| c.eq_ignore_ascii_case("SHELLDLL_DefView"))
    {
        return true;
    }
    if parent.eq_ignore_ascii_case("SysTreeView32")
        && ancestors
            .iter()
            .any(|c| c.eq_ignore_ascii_case("NamespaceTreeControl"))
    {
        return true;
    }
    false
}

/// Returns true if `hwnd` is a Windows Shell inline folder/file rename `Edit` control:
/// - File Explorer folder view & Open/Save As dialog (`Edit` -> `DirectUIHWND` -> `SHELLDLL_DefView`)
/// - Desktop icon rename (`Edit` -> `SysListView32` -> `SHELLDLL_DefView`)
/// - File Explorer / File Dialog Navigation Pane (`Edit` -> `SysTreeView32` -> `NamespaceTreeControl`)
pub(crate) fn is_shell_rename_edit_hwnd(hwnd: HWND) -> bool {
    if !is_win32_edit_hwnd(hwnd) {
        return false;
    }
    let desktop = unsafe { GetDesktopWindow() };
    let mut chain: Vec<String> = Vec::with_capacity(6);
    let mut cur = hwnd;
    for _ in 0..6 {
        let next = unsafe { GetAncestor(cur, GA_PARENT) };
        if next.0.is_null() || next == cur || next == desktop {
            break;
        }
        let cls = hwnd_class_name(next);
        if cls.is_empty() {
            break;
        }
        chain.push(cls);
        cur = next;
    }
    let refs: Vec<&str> = chain.iter().map(String::as_str).collect();
    classify_shell_rename_ancestors(&refs)
}

/// Characters forbidden by Windows NTFS/FAT/Shell in folder and file names.
#[inline]
pub(crate) fn is_windows_illegal_filename_char(ch: char) -> bool {
    matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

/// Sanitize macro expansion text (e.g. `;date` -> `25/12/2026`, `;time` -> `19:09`, multi-line
/// snippets) so it produces a valid single-line Windows folder/file name.
pub(crate) fn sanitize_macro_for_filename(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '/' | ':' => out.push('-'),
            '\r' | '\n' => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            '\\' | '*' | '?' | '"' | '<' | '>' | '|' => {}
            _ => out.push(ch),
        }
    }
    out.trim_end().to_string()
}

pub(crate) fn is_richedit_hwnd(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let cls = hwnd_class_name(hwnd);
    cls.to_ascii_lowercase().starts_with("richedit")
}

pub(crate) fn is_win32_edit_password(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    (style & ES_PASSWORD) != 0
}

pub(crate) fn win32_edit_get_sel(hwnd: HWND) -> (u32, u32) {
    let mut start: u32 = 0;
    let mut end: u32 = 0;
    unsafe {
        let _ = SendMessageW(
            hwnd,
            EM_GETSEL,
            Some(WPARAM(&mut start as *mut u32 as usize)),
            Some(LPARAM(&mut end as *mut u32 as isize)),
        );
    }
    (start, end)
}

pub(crate) fn win32_edit_has_selection(hwnd: HWND) -> bool {
    if !is_win32_edit_hwnd(hwnd) {
        return false;
    }
    let (start, end) = win32_edit_get_sel(hwnd);
    start != end
}

/// Clear any active blue highlight selection in a classic Win32 `Edit` control (e.g. File
/// Explorer F2 rename, New Folder, Save As dialog) BEFORE CUAS starts an IME composition.
/// Under CUAS (`msctf.dll`), `ITextStoreACP` does not expose pre-existing `Edit` text, so
/// starting a composition over a highlighted word can otherwise keep the old text selected next
/// to the new composition (`Zalo [Alo]Alo`).
pub(crate) fn clear_win32_edit_selection_for_hwnd(hwnd: HWND) -> bool {
    if !win32_edit_has_selection(hwnd) {
        return false;
    }
    const EMPTY_WIDE: [u16; 1] = [0];
    unsafe {
        let _ = SendMessageW(
            hwnd,
            EM_REPLACESEL,
            Some(WPARAM(1)), // canUndo = TRUE
            Some(LPARAM(EMPTY_WIDE.as_ptr() as isize)),
        );
    }
    true
}

pub(crate) fn clear_focused_win32_edit_selection() -> bool {
    let focus = unsafe { GetFocus() };
    clear_win32_edit_selection_for_hwnd(focus)
}

/// Read up to `max_u16` UTF-16 code units immediately before a collapsed caret in a classic
/// Win32 `Edit` control (Windows 10 Notepad, Explorer Rename/Address/Search/Save As/Run).
/// Returns `None` if the selection is non-empty or the control cannot be queried safely.
pub(crate) fn win32_edit_text_before_caret(hwnd: HWND, max_u16: usize) -> Option<Vec<u16>> {
    if !is_win32_edit_hwnd(hwnd) {
        return None;
    }
    let (start, end) = win32_edit_get_sel(hwnd);
    if start != end {
        return None;
    }
    let caret = start as usize;
    if caret == 0 || max_u16 == 0 {
        return Some(Vec::new());
    }

    // O(1) current-line query via EM_LINEFROMCHAR + EM_LINEINDEX + EM_GETLINE so large
    // multi-megabyte Notepad files never copy the full buffer on each keystroke.
    let line = unsafe {
        SendMessageW(
            hwnd,
            EM_LINEFROMCHAR,
            Some(WPARAM(caret)),
            Some(LPARAM(0)),
        )
        .0
    };
    if line >= 0 {
        let line_start = unsafe {
            SendMessageW(
                hwnd,
                EM_LINEINDEX,
                Some(WPARAM(line as usize)),
                Some(LPARAM(0)),
            )
            .0
        };
        if line_start >= 0 && (line_start as usize) <= caret {
            let col = caret - (line_start as usize);
            if col == 0 {
                return Some(Vec::new());
            }
            if col <= WIN32_EDIT_LINE_CAP {
                let mut line_buf = vec![0u16; WIN32_EDIT_LINE_CAP];
                line_buf[0] = WIN32_EDIT_LINE_CAP as u16;
                let copied = unsafe {
                    SendMessageW(
                        hwnd,
                        EM_GETLINE,
                        Some(WPARAM(line as usize)),
                        Some(LPARAM(line_buf.as_mut_ptr() as isize)),
                    )
                    .0
                } as usize;
                let avail = copied.min(line_buf.len());
                if col <= avail {
                    let from = col.saturating_sub(max_u16);
                    return Some(line_buf[from..col].to_vec());
                }
            }
        }
    }

    // Fallback for single lines exceeding WIN32_EDIT_LINE_CAP (bounded to avoid huge allocations)
    let total_len = unsafe { GetWindowTextLengthW(hwnd) };
    if total_len <= 0 || (total_len as usize) > WIN32_EDIT_FULL_CAP {
        return None;
    }
    let mut full = vec![0u16; (total_len as usize) + 1];
    let got = unsafe { GetWindowTextW(hwnd, &mut full) } as usize;
    if caret > got {
        return None;
    }
    let from = caret.saturating_sub(max_u16);
    Some(full[from..caret].to_vec())
}

/// Read the single character immediately AFTER a collapsed caret in a classic Win32 `Edit`
/// control (used to guard against mid-word re-hydration like `da|ta` + `s` -> `dáta`).
pub(crate) fn win32_edit_char_after_caret(hwnd: HWND) -> Option<char> {
    if !is_win32_edit_hwnd(hwnd) {
        return None;
    }
    let (start, end) = win32_edit_get_sel(hwnd);
    if start != end {
        return None;
    }
    let caret = start as usize;

    let line = unsafe {
        SendMessageW(
            hwnd,
            EM_LINEFROMCHAR,
            Some(WPARAM(caret)),
            Some(LPARAM(0)),
        )
        .0
    };
    if line >= 0 {
        let line_start = unsafe {
            SendMessageW(
                hwnd,
                EM_LINEINDEX,
                Some(WPARAM(line as usize)),
                Some(LPARAM(0)),
            )
            .0
        };
        if line_start >= 0 && (line_start as usize) <= caret {
            let col = caret - (line_start as usize);
            if col < WIN32_EDIT_LINE_CAP {
                let mut line_buf = vec![0u16; WIN32_EDIT_LINE_CAP];
                line_buf[0] = WIN32_EDIT_LINE_CAP as u16;
                let copied = unsafe {
                    SendMessageW(
                        hwnd,
                        EM_GETLINE,
                        Some(WPARAM(line as usize)),
                        Some(LPARAM(line_buf.as_mut_ptr() as isize)),
                    )
                    .0
                } as usize;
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

    let total_len = unsafe { GetWindowTextLengthW(hwnd) };
    if total_len <= 0 || (total_len as usize) > WIN32_EDIT_FULL_CAP || caret >= (total_len as usize)
    {
        return None;
    }
    let mut full = vec![0u16; (total_len as usize) + 1];
    let got = unsafe { GetWindowTextW(hwnd, &mut full) } as usize;
    if caret >= got {
        return None;
    }
    let take = (got - caret).min(2);
    char::decode_utf16(full[caret..caret + take].iter().copied())
        .next()
        .and_then(std::result::Result::ok)
}

/// Atomically replace `delete_utf16_len` UTF-16 code units before the caret in a classic Win32
/// `Edit` control with `insert_u16` (zero underline, zero CUAS `ITextStoreACP` store limitation,
/// full Ctrl+Z undo support).
pub(crate) fn win32_edit_replace_suffix(
    hwnd: HWND,
    delete_utf16_len: i32,
    insert_u16: &[u16],
    clear_sel_before_insert: bool,
) -> bool {
    if !is_win32_edit_hwnd(hwnd) {
        return false;
    }
    let (start, end) = win32_edit_get_sel(hwnd);
    if delete_utf16_len <= 0 {
        if insert_u16.is_empty() {
            return true;
        }
        if !clear_sel_before_insert && start != end {
            // Preserve non-collapsed selection check unless caller explicitly wants replacement
            let _ = unsafe {
                SendMessageW(
                    hwnd,
                    EM_SETSEL,
                    Some(WPARAM(end as usize)),
                    Some(LPARAM(end as isize)),
                )
            };
        }
        let mut nul_term = Vec::with_capacity(insert_u16.len() + 1);
        nul_term.extend_from_slice(insert_u16);
        nul_term.push(0);
        unsafe {
            let _ = SendMessageW(
                hwnd,
                EM_REPLACESEL,
                Some(WPARAM(1)), // canUndo = TRUE
                Some(LPARAM(nul_term.as_ptr() as isize)),
            );
        }
        return true;
    }

    let del = delete_utf16_len as u32;
    if start != end || start < del {
        return false;
    }
    let sel_start = start - del;
    let mut nul_term = Vec::with_capacity(insert_u16.len() + 1);
    nul_term.extend_from_slice(insert_u16);
    nul_term.push(0);
    unsafe {
        let _ = SendMessageW(
            hwnd,
            EM_SETSEL,
            Some(WPARAM(sel_start as usize)),
            Some(LPARAM(start as isize)),
        );
        let _ = SendMessageW(
            hwnd,
            EM_REPLACESEL,
            Some(WPARAM(1)), // canUndo = TRUE
            Some(LPARAM(nul_term.as_ptr() as isize)),
        );
    }
    true
}

/// Resolve the classic Win32 `"Edit"` `HWND` backing `context`, if any.
/// Prefers `recorded` (captured when `direct_text` started) so blur commits never touch a newly
/// focused control, then verifies `context.GetActiveView()?.GetWnd()` against `GetFocus()`.
fn resolve_context_win32_edit_hwnd(context: &ITfContext, recorded: Option<isize>) -> Option<HWND> {
    if let Some(raw) = recorded {
        let hwnd = HWND(raw as *mut std::ffi::c_void);
        if unsafe { IsWindow(Some(hwnd)) }.as_bool() && is_win32_edit_hwnd(hwnd) {
            return Some(hwnd);
        }
        return None;
    }

    let view_hwnd = unsafe { context.GetActiveView().ok().and_then(|v| v.GetWnd().ok()) };
    if let Some(vh) = view_hwnd
        && !vh.0.is_null()
        && unsafe { IsWindow(Some(vh)) }.as_bool()
    {
        if is_win32_edit_hwnd(vh) {
            // During rapid Explorer Tab-to-next-folder rename, the previous Edit HWND may briefly
            // remain alive while focus has already moved to the newly created sibling Edit HWND.
            let focus = unsafe { GetFocus() };
            if !focus.0.is_null() && focus != vh && is_win32_edit_hwnd(focus) {
                return Some(focus);
            }
            return Some(vh);
        }
        let focus = unsafe { GetFocus() };
        if is_win32_edit_hwnd(focus) {
            if unsafe { IsChild(vh, focus) }.as_bool() {
                return Some(focus);
            }
            let vh_cls = hwnd_class_name(vh);
            if !is_native_inline_protected_class(&vh_cls) {
                let r1 = unsafe { GetAncestor(vh, GA_ROOT) };
                let r2 = unsafe { GetAncestor(focus, GA_ROOT) };
                if !r1.0.is_null() && r1 == r2 {
                    return Some(focus);
                }
            }
        }
        // Context explicitly belongs to a non-Edit HWND (e.g. RICHEDIT50W, Chrome, Word)
        return None;
    }

    let focus = unsafe { GetFocus() };
    if is_win32_edit_hwnd(focus) {
        return Some(focus);
    }
    None
}

pub struct CompositionSlot {
    pub composition: Option<ITfComposition>,
    /// Tracks text already committed directly in no-underline mode for minimal UTF-16 diff edits.
    pub direct_text: String,
    /// When no-underline edits target a classic Win32 `Edit` control (Notepad/Explorer CUAS),
    /// pins the exact HWND so blur commits never modify a newly focused control.
    pub direct_edit_hwnd: Option<isize>,
    /// Exact UTF-16 caret offset in `direct_edit_hwnd` right after the last direct edit.
    /// Detects mouse-click cursor relocation immediately — even between identical words (`mục mục`).
    pub direct_edit_caret: Option<u32>,
    /// Tracks text currently emitted via CUAS inline `SendInput` fallback on non-inline legacy
    /// windows (eliminates Windows' floating white green-arrow `MSCTFIME Composition` popup).
    pub cuas_inline_text: String,
    /// True while the current in-flight word is pinned to CUAS inline mode (even if `cuas_inline_text`
    /// is momentarily empty right after cancelling an asynchronously spawned floating popup).
    pub cuas_inline_active: bool,
    /// Pins the focused HWND that owns `cuas_inline_text` so blur never sends keys to another app.
    pub cuas_inline_hwnd: Option<isize>,
    /// Bounded cache of non-Edit HWNDs on this thread observed spawning a floating IME popup on
    /// `StartComposition`, so subsequent keystrokes/words bypass TSF composition immediately.
    pub floating_popup_hwnds: Vec<isize>,
    /// Bounded cache of non-native window classes in this process observed spawning a floating
    /// `MSCTFIME Composition` popup (e.g. `Qt5QWindowIcon`, `SunAwtFrame`), preventing even a
    /// 1-frame flash on new dialogs of the same app.
    pub floating_popup_classes: Vec<String>,
    /// Global visible IME popup baseline recorded right before keystroke #1 opened an
    /// `ITfComposition`, persisted across keystrokes of that word so async popups shown between
    /// keystroke #1 and #2 (`CiceroUIWndFrame` / `MSCTFIME Composition`) are caught immediately.
    pub popups_before_word_start: Option<usize>,
    /// Cached TSF `TfGuidAtom` for `GUID_ULTIKEY_DISPLAY_ATTRIBUTE_INPUT` (solid underline).
    pub display_attr_atom: Option<u32>,
}

impl CompositionSlot {
    pub fn new() -> Self {
        Self {
            composition: None,
            direct_text: String::new(),
            direct_edit_hwnd: None,
            direct_edit_caret: None,
            cuas_inline_text: String::new(),
            cuas_inline_active: false,
            cuas_inline_hwnd: None,
            floating_popup_hwnds: Vec::new(),
            floating_popup_classes: Vec::new(),
            popups_before_word_start: None,
            display_attr_atom: None,
        }
    }

    pub fn clear(&mut self) {
        self.composition = None;
        self.direct_text.clear();
        self.direct_edit_hwnd = None;
        self.direct_edit_caret = None;
        self.cuas_inline_text.clear();
        self.cuas_inline_active = false;
        self.cuas_inline_hwnd = None;
        self.popups_before_word_start = None;
    }

    pub fn is_known_floating_hwnd(&self, hwnd: HWND) -> bool {
        if hwnd.0.is_null() {
            return false;
        }
        if self.floating_popup_hwnds.contains(&(hwnd.0 as isize)) {
            return true;
        }
        if !self.floating_popup_classes.is_empty() {
            let cls = hwnd_class_name(hwnd);
            if !cls.is_empty()
                && !is_native_inline_protected_class(&cls)
                && self
                    .floating_popup_classes
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(&cls))
            {
                return true;
            }
        }
        false
    }

    pub fn remember_floating_hwnd(&mut self, hwnd: HWND) {
        if hwnd.0.is_null() || is_win32_edit_hwnd(hwnd) || is_richedit_hwnd(hwnd) {
            return;
        }
        let cls = hwnd_class_name(hwnd);
        if is_native_inline_protected_class(&cls) {
            return;
        }
        let raw = hwnd.0 as isize;
        if !self.floating_popup_hwnds.contains(&raw) {
            if self.floating_popup_hwnds.len() >= 16 {
                self.floating_popup_hwnds.remove(0);
            }
            self.floating_popup_hwnds.push(raw);
        }
        if !cls.is_empty()
            && !self
                .floating_popup_classes
                .iter()
                .any(|c| c.eq_ignore_ascii_case(&cls))
        {
            if self.floating_popup_classes.len() >= 8 {
                self.floating_popup_classes.remove(0);
            }
            self.floating_popup_classes.push(cls);
        }
    }
}

pub enum EditOp {
    UpdateComposition {
        text: String,
        underline: bool,
        stale: Rc<RefCell<bool>>,
    },
    CommitAndEnd {
        final_text: String,
        /// Optional trailing boundary character (e.g. `' '`, `'.'`) to still emit at a relocated
        /// caret if `direct_text` became stale mid-word in no-underline mode.
        boundary_fallback: Option<char>,
    },
    EndCompositionOnly,
    InsertDirect {
        text: String,
    },
    CancelComposition {
        stale: Rc<RefCell<bool>>,
    },
    ReadSurroundingWord {
        out: Rc<RefCell<Option<String>>>,
        filename_mode: bool,
    },
    ReplacePrevAndStartComposition {
        replace_utf16_len: i32,
        text: String,
        underline: bool,
        applied: Rc<RefCell<bool>>,
    },
}

#[implement(ITfEditSession)]
pub struct UltiKeyEditSession {
    context: ITfContext,
    sink: ITfCompositionSink,
    slot: Rc<RefCell<CompositionSlot>>,
    op: EditOp,
}

impl UltiKeyEditSession {
    pub fn create(
        context: ITfContext,
        sink: ITfCompositionSink,
        slot: Rc<RefCell<CompositionSlot>>,
        op: EditOp,
    ) -> ITfEditSession {
        Self {
            context,
            sink,
            slot,
            op,
        }
        .into()
    }
}

impl ITfEditSession_Impl for UltiKeyEditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        match &self.op {
            EditOp::UpdateComposition {
                text,
                underline,
                stale,
            } => self.do_update_composition(ec, text, *underline, stale),
            EditOp::CommitAndEnd {
                final_text,
                boundary_fallback,
            } => self.do_commit_and_end(ec, final_text, *boundary_fallback),
            EditOp::EndCompositionOnly => self.do_end_composition_only(ec),
            EditOp::InsertDirect { text } => self.do_insert_direct(ec, text),
            EditOp::CancelComposition { stale } => self.do_cancel_composition(ec, stale),
            EditOp::ReadSurroundingWord { out, filename_mode } => {
                self.do_read_surrounding_word(ec, out, *filename_mode)
            }
            EditOp::ReplacePrevAndStartComposition {
                replace_utf16_len,
                text,
                underline,
                applied,
            } => self.do_replace_prev_and_start(ec, *replace_utf16_len, text, *underline, applied),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionClearState {
    /// Selection was non-empty and has been explicitly deleted + collapsed.
    ClearedNonEmpty,
    /// Selection was queried and confirmed already empty (safe to use `TF_IAS_QUERYONLY`).
    AlreadyEmpty,
    /// Host did not return a readable selection (fall back to zero-flag `InsertTextAtSelection`).
    Unknown,
}

impl UltiKeyEditSession_Impl {
    fn clear_non_empty_selection(&self, ec: u32) -> SelectionClearState {
        let mut sels = [TF_SELECTION {
            range: std::mem::ManuallyDrop::new(None),
            style: TF_SELECTIONSTYLE {
                ase: TF_AE_NONE,
                fInterimChar: BOOL(0),
            },
        }];
        let mut fetched = 0u32;
        let res = unsafe {
            self.context
                .GetSelection(ec, TF_DEFAULT_SELECTION, &mut sels, &mut fetched)
        };
        let range_opt = unsafe { std::mem::ManuallyDrop::take(&mut sels[0].range) };
        if res.is_err() || fetched == 0 {
            return SelectionClearState::Unknown;
        }
        let Some(sel_range) = range_opt else {
            return SelectionClearState::Unknown;
        };
        let Ok(empty_flag) = (unsafe { sel_range.IsEmpty(ec) }) else {
            return SelectionClearState::Unknown;
        };
        if empty_flag.as_bool() {
            return SelectionClearState::AlreadyEmpty;
        }
        unsafe {
            let _ = sel_range.SetText(ec, 0, &[]);
        }
        let _ = self.set_caret_at_range_end(ec, &sel_range);
        SelectionClearState::ClearedNonEmpty
    }

    fn ensure_composition(&self, ec: u32) -> Result<ITfComposition> {
        if let Some(comp) = self.slot.borrow().composition.clone() {
            return Ok(comp);
        }

        // Delete any active selection (e.g. F2 rename, Ctrl+A, mouse highlight) before opening
        // a composition. When selection is already empty (normal typing), keep `TF_IAS_QUERYONLY`
        // so Chrome/Word/Excel/Notion never receive a spurious empty document mutation per word.
        let sel_state = self.clear_non_empty_selection(ec);

        let insert_at_sel: ITfInsertAtSelection = self.context.cast()?;
        let range = unsafe {
            match sel_state {
                SelectionClearState::AlreadyEmpty => {
                    insert_at_sel.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])?
                }
                SelectionClearState::ClearedNonEmpty | SelectionClearState::Unknown => {
                    insert_at_sel
                        .InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &[])
                        .or_else(|_| {
                            insert_at_sel.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])
                        })?
                }
            }
        };
        let ctx_comp: ITfContextComposition = self.context.cast()?;
        let comp = unsafe { ctx_comp.StartComposition(ec, &range, &self.sink)? };

        self.slot.borrow_mut().composition = Some(comp.clone());
        Ok(comp)
    }

    fn apply_composition_underline_attr(&self, ec: u32, range: &ITfRange) {
        let Some(atom) = self.slot.borrow().display_attr_atom else {
            return;
        };
        if let Ok(prop) = unsafe { self.context.GetProperty(&GUID_PROP_ATTRIBUTE) } {
            let var = VARIANT::from(atom as i32);
            unsafe {
                let _ = prop.SetValue(ec, range, &var);
            }
        }
    }

    fn clear_composition_underline_attr(&self, ec: u32, range: &ITfRange) {
        if let Ok(prop) = unsafe { self.context.GetProperty(&GUID_PROP_ATTRIBUTE) } {
            unsafe {
                let _ = prop.Clear(ec, range);
            }
        }
    }

    fn set_caret_at_range_end(&self, ec: u32, range: &ITfRange) -> Result<()> {
        let caret_range = unsafe { range.Clone()? };
        unsafe {
            caret_range.Collapse(ec, TF_ANCHOR_END)?;
            let mut sels = [TF_SELECTION {
                range: std::mem::ManuallyDrop::new(Some(caret_range)),
                style: TF_SELECTIONSTYLE {
                    ase: TF_AE_NONE,
                    fInterimChar: BOOL(0),
                },
            }];
            let res = self.context.SetSelection(ec, &sels);
            std::mem::ManuallyDrop::drop(&mut sels[0].range);
            res
        }
    }

    /// Verify that the text immediately preceding the collapsed caret still matches `expected`
    /// in no-underline mode (detects mid-word mouse clicks within the same control so we never
    /// overwrite unrelated text at a relocated cursor).
    fn verify_direct_caret_matches(
        &self,
        ec: u32,
        expected: &str,
        win32_edit: Option<HWND>,
        expected_caret: Option<u32>,
    ) -> bool {
        if expected.is_empty() {
            return true;
        }
        let expected_u16: Vec<u16> = expected.encode_utf16().collect();

        if let Some(hwnd) = win32_edit {
            if let Some(want) = expected_caret {
                let (s, e) = win32_edit_get_sel(hwnd);
                if s != e || s != want {
                    return false;
                }
            }
            return win32_edit_text_before_caret(hwnd, expected_u16.len())
                .is_some_and(|got| got == expected_u16);
        }

        let Ok(Some(caret)) = self.get_collapsed_caret_range(ec) else {
            return false;
        };
        let Ok(probe) = (unsafe { caret.Clone() }) else {
            return true;
        };
        let want_shift = -(expected_u16.len() as i32);
        let mut shifted = 0i32;
        if unsafe { probe.ShiftStart(ec, want_shift, &mut shifted, std::ptr::null()) }.is_err()
            || shifted != want_shift
        {
            return false;
        }
        let mut buf = vec![0u16; expected_u16.len() + 2];
        let mut got = 0u32;
        if unsafe { probe.GetText(ec, 0, &mut buf, &mut got) }.is_ok() {
            return &buf[..got as usize] == expected_u16.as_slice();
        }
        true
    }

    /// Atomically replace `delete_utf16_len` UTF-16 code units before the caret with `insert_u16`
    /// and leave NO open `ITfComposition` (zero underline in Chrome, Electron, Word, Notepad, Explorer).
    fn do_replace_suffix_atomic(
        &self,
        ec: u32,
        delete_utf16_len: i32,
        insert_u16: &[u16],
        clear_sel_before_insert: bool,
        win32_edit: Option<HWND>,
    ) -> Result<bool> {
        // Classic Win32 `Edit` (Windows 10 Notepad, File Explorer Rename/Address/Search/Save As):
        // CUAS does not expose committed text in `ITextStoreACP`, so edit the `Edit` buffer
        // directly and atomically via EM_SETSEL + EM_REPLACESEL with zero underline.
        if let Some(hwnd) = win32_edit {
            return Ok(win32_edit_replace_suffix(
                hwnd,
                delete_utf16_len,
                insert_u16,
                clear_sel_before_insert,
            ));
        }

        if delete_utf16_len <= 0 {
            if insert_u16.is_empty() {
                return Ok(true);
            }
            if clear_sel_before_insert {
                self.clear_non_empty_selection(ec);
            }
            let insert_at_sel: ITfInsertAtSelection = self.context.cast()?;
            let range = unsafe {
                insert_at_sel.InsertTextAtSelection(
                    ec,
                    INSERT_TEXT_AT_SELECTION_FLAGS(0),
                    insert_u16,
                )?
            };
            self.set_caret_at_range_end(ec, &range)?;
            return Ok(true);
        }

        let Some(caret) = self.get_collapsed_caret_range(ec)? else {
            return Ok(false);
        };
        let word_range = unsafe { caret.Clone()? };
        let mut shifted = 0i32;
        if unsafe { word_range.ShiftStart(ec, -delete_utf16_len, &mut shifted, std::ptr::null()) }
            .is_err()
            || shifted != -delete_utf16_len
        {
            return Ok(false);
        }

        // Prefer atomic StartComposition + SetText + EndComposition so Chromium/Electron/React/
        // Lexical/Word emit clean single-transaction composition updates with zero lingering underline;
        // fall back to direct `word_range.SetText` if a host rejects starting composition on a range.
        if let Ok(ctx_comp) = self.context.cast::<ITfContextComposition>()
            && let Ok(comp) = unsafe { ctx_comp.StartComposition(ec, &word_range, &self.sink) }
        {
            let apply_res = (|| -> Result<()> {
                let comp_range = unsafe { comp.GetRange()? };
                unsafe {
                    comp_range.SetText(ec, 0, insert_u16)?;
                }
                self.set_caret_at_range_end(ec, &comp_range)
            })();
            let end_res = unsafe { comp.EndComposition(ec) };
            apply_res?;
            end_res?;
            return Ok(true);
        }

        unsafe {
            word_range.SetText(ec, 0, insert_u16)?;
        }
        self.set_caret_at_range_end(ec, &word_range)?;
        Ok(true)
    }

    fn do_update_composition(
        &self,
        ec: u32,
        text: &str,
        underline: bool,
        stale: &Rc<RefCell<bool>>,
    ) -> Result<()> {
        let (has_open_comp, has_direct_word) = {
            let slot = self.slot.borrow();
            (slot.composition.is_some(), !slot.direct_text.is_empty())
        };
        // Keep an in-flight word on the mode it started with (underlined or direct) so toggling
        // `composition_underline` mid-word never orphans a composition or duplicates `direct_text`.
        if (underline && !has_direct_word) || has_open_comp {
            {
                let mut slot = self.slot.borrow_mut();
                slot.direct_text.clear();
                slot.direct_edit_hwnd = None;
                slot.direct_edit_caret = None;
            }
            let comp = self.ensure_composition(ec)?;
            let range = unsafe { comp.GetRange()? };
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe {
                range.SetText(ec, 0, &wide)?;
            }
            self.apply_composition_underline_attr(ec, &range);
            return self.set_caret_at_range_end(ec, &range);
        }

        let (prev, recorded_hwnd, expected_caret) = {
            let slot = self.slot.borrow();
            (
                slot.direct_text.clone(),
                slot.direct_edit_hwnd,
                slot.direct_edit_caret,
            )
        };
        if let Some(raw) = recorded_hwnd {
            let focus = unsafe { GetFocus() };
            if !focus.0.is_null() && focus.0 as isize != raw {
                self.slot.borrow_mut().clear();
                *stale.borrow_mut() = true;
                return Ok(());
            }
        }
        let win32_edit = resolve_context_win32_edit_hwnd(&self.context, recorded_hwnd);
        if !prev.is_empty()
            && !self.verify_direct_caret_matches(ec, &prev, win32_edit, expected_caret)
        {
            self.slot.borrow_mut().clear();
            *stale.borrow_mut() = true;
            return Ok(());
        }
        let (del_len, ins_u16) = compute_utf16_diff(&prev, text);
        let ok = self.do_replace_suffix_atomic(ec, del_len, &ins_u16, prev.is_empty(), win32_edit)?;
        if ok {
            let mut slot = self.slot.borrow_mut();
            slot.direct_text = text.to_string();
            slot.direct_edit_hwnd = win32_edit.map(|h| h.0 as isize);
            slot.direct_edit_caret = win32_edit.map(|h| win32_edit_get_sel(h).0);
        } else {
            self.slot.borrow_mut().clear();
            *stale.borrow_mut() = true;
        }
        Ok(())
    }

    fn do_commit_and_end(
        &self,
        ec: u32,
        final_text: &str,
        boundary_fallback: Option<char>,
    ) -> Result<()> {
        let (comp_opt, prev_direct, recorded_hwnd, expected_caret) = {
            let mut slot = self.slot.borrow_mut();
            slot.popups_before_word_start = None;
            (
                slot.composition.take(),
                std::mem::take(&mut slot.direct_text),
                slot.direct_edit_hwnd.take(),
                slot.direct_edit_caret.take(),
            )
        };
        if let Some(comp) = comp_opt {
            let apply_res = (|| -> Result<()> {
                let range = unsafe { comp.GetRange()? };
                let wide: Vec<u16> = final_text.encode_utf16().collect();
                unsafe {
                    range.SetText(ec, 0, &wide)?;
                }
                self.clear_composition_underline_attr(ec, &range);
                self.set_caret_at_range_end(ec, &range)
            })();
            // Always end the composition even if SetText/SetSelection failed so no orphaned
            // open composition ever lingers in the host document.
            let end_res = unsafe { comp.EndComposition(ec) };
            apply_res?;
            end_res?;
        } else if !prev_direct.is_empty() {
            let win32_edit = resolve_context_win32_edit_hwnd(&self.context, recorded_hwnd);
            let (del_len, ins_u16) = compute_utf16_diff(&prev_direct, final_text);
            if del_len == 0 && ins_u16.is_empty() {
                return Ok(());
            }
            if !self.verify_direct_caret_matches(ec, &prev_direct, win32_edit, expected_caret) {
                // Caret moved mid-word or user dragged a selection: never overwrite unrelated
                // text or inject prefix-macro tails, and replace any active selection cleanly
                // when emitting an eaten boundary key (Space/punctuation).
                if let Some(ch) = boundary_fallback {
                    let mut buf = [0u16; 2];
                    let b_u16 = ch.encode_utf16(&mut buf);
                    let cur_edit = resolve_context_win32_edit_hwnd(&self.context, None);
                    let _ = self.do_replace_suffix_atomic(ec, 0, b_u16, true, cur_edit)?;
                }
                return Ok(());
            }
            let _ = self.do_replace_suffix_atomic(ec, del_len, &ins_u16, false, win32_edit)?;
        } else if !final_text.is_empty() {
            // Fallback if host cleared/dropped the composition handle so Space/punctuation & text are never lost.
            self.do_insert_direct(ec, final_text)?;
        }
        Ok(())
    }

    /// Close an open composition handle without altering its already-committed text range.
    fn do_end_composition_only(&self, ec: u32) -> Result<()> {
        let comp_opt = {
            let mut slot = self.slot.borrow_mut();
            slot.direct_text.clear();
            slot.direct_edit_hwnd = None;
            slot.direct_edit_caret = None;
            slot.popups_before_word_start = None;
            slot.composition.take()
        };
        if let Some(comp) = comp_opt {
            if let Ok(range) = unsafe { comp.GetRange() } {
                self.clear_composition_underline_attr(ec, &range);
            }
            unsafe {
                comp.EndComposition(ec)?;
            }
        }
        Ok(())
    }

    fn do_insert_direct(&self, ec: u32, text: &str) -> Result<()> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        if let Some(hwnd) = resolve_context_win32_edit_hwnd(&self.context, None)
            && win32_edit_replace_suffix(hwnd, 0, &wide, true)
        {
            return Ok(());
        }
        self.clear_non_empty_selection(ec);
        let insert_at_sel: ITfInsertAtSelection = self.context.cast()?;
        let range = unsafe {
            insert_at_sel.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &wide)?
        };
        self.set_caret_at_range_end(ec, &range)
    }

    fn do_cancel_composition(&self, ec: u32, stale: &Rc<RefCell<bool>>) -> Result<()> {
        let (comp_opt, prev_direct, recorded_hwnd, expected_caret) = {
            let mut slot = self.slot.borrow_mut();
            slot.popups_before_word_start = None;
            (
                slot.composition.take(),
                std::mem::take(&mut slot.direct_text),
                slot.direct_edit_hwnd.take(),
                slot.direct_edit_caret.take(),
            )
        };
        if let Some(comp) = comp_opt {
            if let Ok(range) = unsafe { comp.GetRange() } {
                self.clear_composition_underline_attr(ec, &range);
                unsafe {
                    let _ = range.SetText(ec, 0, &[]);
                }
            }
            unsafe {
                let _ = comp.EndComposition(ec);
            }
        } else if !prev_direct.is_empty() {
            let win32_edit = resolve_context_win32_edit_hwnd(&self.context, recorded_hwnd);
            if self.verify_direct_caret_matches(ec, &prev_direct, win32_edit, expected_caret) {
                let del_len = prev_direct.encode_utf16().count() as i32;
                let _ = self.do_replace_suffix_atomic(ec, del_len, &[], false, win32_edit);
            } else {
                *stale.borrow_mut() = true;
            }
        }
        Ok(())
    }

    fn get_collapsed_caret_range(&self, ec: u32) -> Result<Option<ITfRange>> {
        let mut sels = [TF_SELECTION {
            range: std::mem::ManuallyDrop::new(None),
            style: TF_SELECTIONSTYLE {
                ase: TF_AE_NONE,
                fInterimChar: BOOL(0),
            },
        }];
        let mut fetched = 0u32;
        let res = unsafe {
            self.context
                .GetSelection(ec, TF_DEFAULT_SELECTION, &mut sels, &mut fetched)
        };
        let range_opt = unsafe { std::mem::ManuallyDrop::take(&mut sels[0].range) };
        if res.is_err() || fetched == 0 {
            return Ok(None);
        }
        let Some(range) = range_opt else {
            return Ok(None);
        };
        let empty = unsafe { range.IsEmpty(ec).unwrap_or(BOOL(0)).as_bool() };
        if !empty {
            return Ok(None);
        }
        Ok(Some(range))
    }

    fn do_read_surrounding_word(
        &self,
        ec: u32,
        out: &Rc<RefCell<Option<String>>>,
        filename_mode: bool,
    ) -> Result<()> {
        // For classic Win32 `Edit` controls (Windows 10 Notepad, Explorer Rename/Address/Search),
        // read directly from the real Win32 `Edit` buffer instead of CUAS's transient `ITextStoreACP`
        // cache (which never exposes committed Edit text and may retain stale post-commit text at ACP 0).
        if let Some(hwnd) = resolve_context_win32_edit_hwnd(&self.context, None) {
            if !is_win32_edit_password(hwnd)
                && !win32_edit_char_after_caret(hwnd).is_some_and(char::is_alphabetic)
                && let Some(u16s) = win32_edit_text_before_caret(hwnd, 16)
                && !u16s.is_empty()
            {
                let s = String::from_utf16_lossy(&u16s);
                if let Some(word) = extract_rehydratable_word_with_mode(&s, filename_mode) {
                    *out.borrow_mut() = Some(word);
                }
            }
            return Ok(());
        }

        if let Some(caret) = self.get_collapsed_caret_range(ec)? {
            // Never re-hydrate when the caret sits in the middle of a word (`da|ta`, `te|st`, `Th|ư`).
            let after = unsafe { caret.Clone()? };
            let mut shifted_after = 0i32;
            if unsafe { after.ShiftEnd(ec, 2, &mut shifted_after, std::ptr::null()) }.is_ok()
                && shifted_after > 0
            {
                let mut abuf = [0u16; 2];
                let mut agot = 0u32;
                if unsafe { after.GetText(ec, 0, &mut abuf, &mut agot) }.is_ok()
                    && agot > 0
                    && char::decode_utf16(abuf[..agot as usize].iter().copied())
                        .next()
                        .and_then(std::result::Result::ok)
                        .is_some_and(char::is_alphabetic)
                {
                    return Ok(());
                }
            }

            let probe = unsafe { caret.Clone()? };
            let mut shifted = 0i32;
            if unsafe { probe.ShiftStart(ec, -10, &mut shifted, std::ptr::null()) }.is_ok()
                && shifted < 0
            {
                let mut buf = [0u16; 16];
                let mut got = 0u32;
                if unsafe { probe.GetText(ec, 0, &mut buf, &mut got) }.is_ok() && got > 0 {
                    let s = String::from_utf16_lossy(&buf[..got as usize]);
                    if let Some(word) = extract_rehydratable_word_with_mode(&s, filename_mode) {
                        *out.borrow_mut() = Some(word);
                    }
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    fn do_replace_prev_and_start(
        &self,
        ec: u32,
        replace_utf16_len: i32,
        text: &str,
        underline: bool,
        applied: &Rc<RefCell<bool>>,
    ) -> Result<()> {
        if replace_utf16_len <= 0 {
            return Ok(());
        }

        let win32_edit = resolve_context_win32_edit_hwnd(&self.context, None);
        let wide: Vec<u16> = text.encode_utf16().collect();

        // Direct atomic Win32 `Edit` re-hydration for no-underline mode (Notepad / Explorer CUAS)
        if !underline
            && let Some(hwnd) = win32_edit
        {
            if win32_edit_replace_suffix(hwnd, replace_utf16_len, &wide, false) {
                let mut slot = self.slot.borrow_mut();
                slot.composition = None;
                slot.direct_text = text.to_string();
                slot.direct_edit_hwnd = Some(hwnd.0 as isize);
                slot.direct_edit_caret = Some(win32_edit_get_sel(hwnd).0);
                *applied.borrow_mut() = true;
            }
            return Ok(());
        }

        let tsf_word_range = (|| -> Option<ITfRange> {
            let caret = self.get_collapsed_caret_range(ec).ok()??;
            let word_range = unsafe { caret.Clone().ok()? };
            let mut shifted = 0i32;
            unsafe {
                word_range
                    .ShiftStart(ec, -replace_utf16_len, &mut shifted, std::ptr::null())
                    .ok()?;
            }
            if shifted == -replace_utf16_len {
                Some(word_range)
            } else {
                None
            }
        })();

        let Some(word_range) = tsf_word_range else {
            // CUAS Win32 `Edit` fallback for underline=true re-hydration: remove old committed word
            // via EM_SETSEL + EM_REPLACESEL, then start a normal underlined TSF composition.
            if underline
                && let Some(hwnd) = win32_edit
                && win32_edit_replace_suffix(hwnd, replace_utf16_len, &[], false)
            {
                let comp = self.ensure_composition(ec)?;
                let range = unsafe { comp.GetRange()? };
                unsafe {
                    range.SetText(ec, 0, &wide)?;
                }
                self.apply_composition_underline_attr(ec, &range);
                self.set_caret_at_range_end(ec, &range)?;
                *applied.borrow_mut() = true;
            }
            return Ok(());
        };

        let ctx_comp: ITfContextComposition = self.context.cast()?;
        let comp = unsafe { ctx_comp.StartComposition(ec, &word_range, &self.sink)? };

        let apply_res = (|| -> Result<()> {
            let comp_range = unsafe { comp.GetRange()? };
            unsafe {
                comp_range.SetText(ec, 0, &wide)?;
            }
            if underline {
                self.apply_composition_underline_attr(ec, &comp_range);
            }
            self.set_caret_at_range_end(ec, &comp_range)
        })();

        if let Err(e) = apply_res {
            unsafe {
                let _ = comp.EndComposition(ec);
            }
            return Err(e);
        }

        if underline {
            let mut slot = self.slot.borrow_mut();
            slot.composition = Some(comp);
            slot.direct_text.clear();
            slot.direct_edit_hwnd = None;
            slot.direct_edit_caret = None;
        } else {
            unsafe {
                comp.EndComposition(ec)?;
            }
            let mut slot = self.slot.borrow_mut();
            slot.composition = None;
            slot.direct_text = text.to_string();
            slot.direct_edit_hwnd = None;
            slot.direct_edit_caret = None;
        }
        *applied.borrow_mut() = true;
        Ok(())
    }
}

/// Compute minimal UTF-16 suffix replacement `(delete_utf16_len, insert_utf16)` to transform
/// `prev` into `next` without touching unchanged leading characters.
pub(crate) fn compute_utf16_diff(prev: &str, next: &str) -> (i32, Vec<u16>) {
    let prev_u16: Vec<u16> = prev.encode_utf16().collect();
    let next_u16: Vec<u16> = next.encode_utf16().collect();
    let mut common = prev_u16
        .iter()
        .zip(next_u16.iter())
        .take_while(|(a, b)| a == b)
        .count();
    // Never split a UTF-16 surrogate pair when two astral chars share the same high surrogate
    // (e.g. `😀` [0xD83D, 0xDE00] vs `😂` [0xD83D, 0xDE02]).
    if common > 0 && (0xD800..=0xDBFF).contains(&prev_u16[common - 1]) {
        common -= 1;
    }
    let delete_len = (prev_u16.len() - common) as i32;
    (delete_len, next_u16[common..].to_vec())
}

/// Extract a trailing alphabetic Vietnamese word right before the caret for re-hydration,
/// rejecting tokens attached to code/identifier/URL/path/email/numeric connectors
/// (`foo_ban`, `file.doc`, `https://site/ban`, `user@ban`, `std::con`, `v2ban`).
/// When `filename_mode` is true (Shell folder/file rename), `_`, leading `@`, and `digit + '.'`
/// (`Thư_muc`, `@tai`, `01.bao`) are allowed as word boundaries while file extensions (`file.doc`)
/// remain protected.
pub(crate) fn extract_rehydratable_word_with_mode(
    surrounding: &str,
    filename_mode: bool,
) -> Option<String> {
    let chars: Vec<char> = surrounding.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut start = chars.len();
    while start > 0 && chars[start - 1].is_alphabetic() {
        start -= 1;
    }
    if start == chars.len() {
        return None;
    }
    if start > 0 {
        let prev = chars[start - 1];
        if prev.is_ascii_digit() || matches!(prev, '/' | '\\' | ':') {
            return None;
        }
        if prev == '_' && !filename_mode {
            return None;
        }
        if prev == '@' {
            let leading_at = start == 1 || chars[start - 2].is_whitespace();
            if !(filename_mode && leading_at) {
                return None;
            }
        }
        if prev == '.' {
            let after_digit_dot = filename_mode && start >= 2 && chars[start - 2].is_ascii_digit();
            if !after_digit_dot {
                return None;
            }
        }
    }
    Some(chars[start..].iter().collect())
}

#[cfg(test)]
pub(crate) fn extract_rehydratable_word(surrounding: &str) -> Option<String> {
    extract_rehydratable_word_with_mode(surrounding, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_rehydratable_word_guards_code_url_path_and_digit_connectors() {
        assert_eq!(extract_rehydratable_word("hoa").as_deref(), Some("hoa"));
        assert_eq!(extract_rehydratable_word("xin hoa").as_deref(), Some("hoa"));
        assert_eq!(extract_rehydratable_word("(hoa").as_deref(), Some("hoa"));
        assert_eq!(extract_rehydratable_word("—mà").as_deref(), Some("mà"));

        // Must NEVER re-hydrate identifiers, paths, URLs, emails, or digit-attached tokens
        for blocked in [
            "foo_ban",
            "file.doc",
            "https://site/ban",
            r"C:\Users\ban",
            "user@ban",
            "std::con",
            "v2ban",
            "hoa ",
            "",
        ] {
            assert_eq!(
                extract_rehydratable_word(blocked),
                None,
                "unexpectedly allowed re-hydration on {blocked:?}"
            );
        }
    }

    #[test]
    fn compute_utf16_diff_minimizes_edits_for_no_underline_typing() {
        let u16s = |s: &str| s.encode_utf16().collect::<Vec<u16>>();

        // Pure append: zero deletions, inserts only the new trailing character
        assert_eq!(compute_utf16_diff("", "t"), (0, u16s("t")));
        assert_eq!(compute_utf16_diff("tiê", "tiên"), (0, u16s("n")));
        assert_eq!(compute_utf16_diff("tiếng", "tiếng "), (0, u16s(" ")));

        // Identical commit (Enter/Tab/blur): pure no-op
        assert_eq!(compute_utf16_diff("tiếng", "tiếng"), (0, vec![]));

        // Diacritic replacement: replaces only the changed suffix (`êng` -> `ếng`), keeps `ti` untouched
        assert_eq!(compute_utf16_diff("tiêng", "tiếng"), (3, u16s("ếng")));

        // Backspace: deletes only the last character
        assert_eq!(compute_utf16_diff("tiếng", "tiến"), (1, vec![]));

        // English auto-restore on commit (`têlêx` -> `telex `)
        assert_eq!(compute_utf16_diff("têlêx", "telex "), (4, u16s("elex ")));

        // Non-BMP emoji/surrogate pair (2 UTF-16 code units) handled accurately — including
        // two emojis sharing the exact same high surrogate (`0xD83D`: `😀` vs `😂`).
        assert_eq!(compute_utf16_diff("a😀", "a🎉"), (2, u16s("🎉")));
        assert_eq!(compute_utf16_diff("a😀", "a😂"), (2, u16s("😂")));
    }

    #[test]
    fn shell_rename_classifier_macro_sanitizer_and_filename_rehydration() {
        // Positive: Desktop, Explorer Folder View, UIProperty/UIRenameEdit, Nav Pane, Open/Save dialog
        for chain in [
            &["SysListView32", "SHELLDLL_DefView", "Progman"][..],
            &["DirectUIHWND", "SHELLDLL_DefView", "CtrlNotifySink", "CabinetWClass"][..],
            &["UIProperty", "DirectUIHWND", "SHELLDLL_DefView"][..],
            &["UIRenameEdit", "DirectUIHWND"][..],
            &["SysTreeView32", "NamespaceTreeControl", "DirectUIHWND"][..],
            &["DirectUIHWND", "SHELLDLL_DefView", "DUIViewWndClassName", "#32770"][..],
        ] {
            assert!(
                classify_shell_rename_ancestors(chain),
                "expected shell rename for {chain:?}"
            );
        }

        // Negative: Address Bar, Search Box, Save As File Name ComboBox, Notepad, Run dialog
        for chain in [
            &["ComboBox", "Address Band Root", "ReBarWindow32"][..],
            &["DirectUIHWND", "SearchEditBoxWrapperClass", "Search Box", "UniversalSearchBand"][..],
            &["ComboBox", "DUIViewWndClassName", "#32770"][..],
            &["Notepad"][..],
            &["ComboBox", "#32770"][..],
            &[][..],
        ] {
            assert!(
                !classify_shell_rename_ancestors(chain),
                "unexpected shell rename match for {chain:?}"
            );
        }

        // Macro filename sanitization
        assert_eq!(sanitize_macro_for_filename("25/12/2026"), "25-12-2026");
        assert_eq!(sanitize_macro_for_filename("19:09"), "19-09");
        assert_eq!(
            sanitize_macro_for_filename("25/12/2026 19:09"),
            "25-12-2026 19-09"
        );
        assert_eq!(
            sanitize_macro_for_filename("Dòng 1\nDòng 2: *?\"<>|"),
            "Dòng 1 Dòng 2-"
        );

        // Filename-mode re-hydration allows `_`, leading `@`, and `digit + '.'` while blocking `.ext`
        assert_eq!(
            extract_rehydratable_word_with_mode("Thư_muc", true).as_deref(),
            Some("muc")
        );
        assert_eq!(
            extract_rehydratable_word_with_mode("01.bao", true).as_deref(),
            Some("bao")
        );
        assert_eq!(
            extract_rehydratable_word_with_mode("@tai", true).as_deref(),
            Some("tai")
        );
        assert_eq!(extract_rehydratable_word_with_mode("file.doc", true), None);
        assert_eq!(extract_rehydratable_word_with_mode("user@ban", true), None);
        assert_eq!(extract_rehydratable_word_with_mode("v2ban", true), None);
    }
}
