// Rust | crates/ultikey-gui/src/clipboard.rs | Zero-dependency native Win32 CF_UNICODETEXT clipboard helper

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};

const CF_UNICODETEXT: u32 = 13;

fn open_clipboard_with_retry() -> bool {
    for attempt in 0..4 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return true;
        }
        if attempt < 3 {
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    false
}

pub fn get_clipboard_text() -> Option<String> {
    if !open_clipboard_with_retry() {
        return None;
    }
    unsafe {
        let result = (|| -> Option<String> {
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            if handle.0.is_null() {
                return None;
            }
            let hglobal = HGLOBAL(handle.0);
            let max_u16 = GlobalSize(hglobal) / std::mem::size_of::<u16>();
            if max_u16 == 0 {
                return None;
            }
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let raw_slice = std::slice::from_raw_parts(ptr, max_u16);
            let len = raw_slice.iter().position(|&c| c == 0).unwrap_or(max_u16);
            let text = String::from_utf16_lossy(&raw_slice[..len]);
            let _ = GlobalUnlock(hglobal);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

pub fn set_clipboard_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    if !open_clipboard_with_retry() {
        return false;
    }
    unsafe {
        let ok = (|| -> bool {
            if EmptyClipboard().is_err() {
                return false;
            }
            let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
                return false;
            };
            let dst = GlobalLock(hmem) as *mut u16;
            if dst.is_null() {
                let _ = GlobalFree(Some(hmem));
                return false;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
            let _ = GlobalUnlock(hmem);
            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0))).is_ok() {
                true
            } else {
                // On SetClipboardData failure, caller still owns `hmem` and must free it.
                let _ = GlobalFree(Some(hmem));
                false
            }
        })();
        let _ = CloseClipboard();
        ok
    }
}
