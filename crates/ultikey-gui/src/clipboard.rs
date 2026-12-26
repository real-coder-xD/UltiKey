// Rust | crates/ultikey-gui/src/clipboard.rs | Zero-dependency native Win32 CF_UNICODETEXT clipboard helper

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER};
use windows::Win32::System::DataExchange::{
    CloseClipboard, CountClipboardFormats, EmptyClipboard, GetClipboardData,
    IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};

const CF_BITMAP: u32 = 2;
const CF_METAFILEPICT: u32 = 3;
const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const CF_ENHMETAFILE: u32 = 14;
const CF_HDROP: u32 = 15;
const CF_DIBV5: u32 = 17;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardMacroSnapshot {
    Empty,
    PlainText(String),
    PreserveNonText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClipboardMacroKind {
    Empty,
    PlainText,
    PreserveNonText,
}

pub(crate) fn classify_clipboard_for_macro(
    format_count: i32,
    has_unicode_text: bool,
    has_non_text_payload: bool,
) -> ClipboardMacroKind {
    if format_count <= 0 {
        ClipboardMacroKind::Empty
    } else if has_non_text_payload || !has_unicode_text {
        ClipboardMacroKind::PreserveNonText
    } else {
        ClipboardMacroKind::PlainText
    }
}

/// Inspect the current Clipboard safely before a fast macro paste:
/// - `Empty`: Clipboard has 0 formats (caller must clear it after paste).
/// - `PlainText(s)`: Clipboard holds text with no image/file formats (safe to restore `s`).
/// - `PreserveNonText`: Clipboard holds an image (`CF_DIB`/`CF_BITMAP`), copied files (`CF_HDROP`),
///   other binary payload, or is locked — caller MUST fall back to `SendInput` instead of overwriting.
pub fn inspect_clipboard_for_macro_paste() -> ClipboardMacroSnapshot {
    if !open_clipboard_with_retry() {
        return ClipboardMacroSnapshot::PreserveNonText;
    }
    unsafe {
        let count = CountClipboardFormats();
        let has_unicode = IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok();
        let has_non_text = [
            CF_DIB,
            CF_DIBV5,
            CF_BITMAP,
            CF_HDROP,
            CF_ENHMETAFILE,
            CF_METAFILEPICT,
        ]
        .iter()
        .any(|&fmt| IsClipboardFormatAvailable(fmt).is_ok());

        let snapshot = match classify_clipboard_for_macro(count, has_unicode, has_non_text) {
            ClipboardMacroKind::Empty => ClipboardMacroSnapshot::Empty,
            ClipboardMacroKind::PreserveNonText => ClipboardMacroSnapshot::PreserveNonText,
            ClipboardMacroKind::PlainText => {
                let text = (|| -> Option<String> {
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
                    let s = String::from_utf16_lossy(&raw_slice[..len]);
                    let _ = GlobalUnlock(hglobal);
                    Some(s)
                })();
                match text {
                    Some(s) => ClipboardMacroSnapshot::PlainText(s),
                    None => ClipboardMacroSnapshot::PreserveNonText,
                }
            }
        };
        let _ = CloseClipboard();
        snapshot
    }
}

pub fn clear_clipboard() -> bool {
    if !open_clipboard_with_retry() {
        return false;
    }
    unsafe {
        let ok = EmptyClipboard().is_ok();
        let _ = CloseClipboard();
        ok
    }
}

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

/// Build a standard bottom-up 32-bpp `BI_RGB` `CF_DIB` payload from top-down BGRA pixels
/// (universally accepted by Paint, Chrome, Zalo, Discord, Word, Telegram, Slack, PowerPoint).
pub fn build_cf_dib_bottom_up(width: u32, height: u32, bgra_top_down: &[u8]) -> Option<Vec<u8>> {
    let row_bytes = (width as usize).checked_mul(4)?;
    let pixel_bytes = row_bytes.checked_mul(height as usize)?;
    if width == 0 || height == 0 || bgra_top_down.len() < pixel_bytes {
        return None;
    }
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width as i32,
        biHeight: height as i32, // positive = bottom-up DIB for maximum app compatibility
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: pixel_bytes as u32,
        ..Default::default()
    };
    let hdr_bytes = std::mem::size_of::<BITMAPINFOHEADER>();
    let mut out = vec![0u8; hdr_bytes + pixel_bytes];
    unsafe {
        std::ptr::copy_nonoverlapping(
            &header as *const BITMAPINFOHEADER as *const u8,
            out.as_mut_ptr(),
            hdr_bytes,
        );
    }
    for y in 0..(height as usize) {
        let src_row = (height as usize - 1 - y) * row_bytes;
        let dst_row = hdr_bytes + y * row_bytes;
        out[dst_row..dst_row + row_bytes]
            .copy_from_slice(&bgra_top_down[src_row..src_row + row_bytes]);
        for px in out[dst_row..dst_row + row_bytes].chunks_exact_mut(4) {
            px[3] = 0xFF;
        }
    }
    Some(out)
}

pub fn set_clipboard_image_bgra(width: u32, height: u32, bgra_top_down: &[u8]) -> bool {
    let Some(dib) = build_cf_dib_bottom_up(width, height, bgra_top_down) else {
        return false;
    };
    if !open_clipboard_with_retry() {
        return false;
    }
    unsafe {
        let ok = (|| -> bool {
            if EmptyClipboard().is_err() {
                return false;
            }
            let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, dib.len()) else {
                return false;
            };
            let dst = GlobalLock(hmem) as *mut u8;
            if dst.is_null() {
                let _ = GlobalFree(Some(hmem));
                return false;
            }
            std::ptr::copy_nonoverlapping(dib.as_ptr(), dst, dib.len());
            let _ = GlobalUnlock(hmem);
            if SetClipboardData(CF_DIB, Some(HANDLE(hmem.0))).is_ok() {
                true
            } else {
                let _ = GlobalFree(Some(hmem));
                false
            }
        })();
        let _ = CloseClipboard();
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_cf_dib_bottom_up_flips_rows_and_sets_header() {
        // 2x2 top-down BGRA: top row blue (255,0,0,0), bottom row red (0,0,255,0)
        let top_down = [
            255u8, 0, 0, 0, 255, 0, 0, 0,
            0, 0, 255, 0, 0, 0, 255, 0,
        ];
        let dib = build_cf_dib_bottom_up(2, 2, &top_down).expect("valid DIB");
        let hdr_size = std::mem::size_of::<BITMAPINFOHEADER>();
        assert_eq!(hdr_size, 40);
        assert_eq!(dib.len(), 40 + 16);
        let hdr = unsafe { std::ptr::read_unaligned(dib.as_ptr() as *const BITMAPINFOHEADER) };
        assert_eq!(hdr.biWidth, 2);
        assert_eq!(hdr.biHeight, 2);
        assert_eq!(hdr.biBitCount, 32);
        // Bottom-up: first stored row is original bottom row (red) with opaque alpha
        assert_eq!(&dib[40..44], &[0, 0, 255, 255]);
        // Second stored row is original top row (blue) with opaque alpha
        assert_eq!(&dib[48..52], &[255, 0, 0, 255]);
    }

    #[test]
    fn classify_clipboard_for_macro_protects_images_files_and_empty_clipboard() {
        assert_eq!(
            classify_clipboard_for_macro(0, false, false),
            ClipboardMacroKind::Empty
        );
        assert_eq!(
            classify_clipboard_for_macro(2, true, false),
            ClipboardMacroKind::PlainText
        );
        // Screenshot (CF_DIB) or Explorer file (CF_HDROP) must never be overwritten by macro paste
        assert_eq!(
            classify_clipboard_for_macro(1, false, true),
            ClipboardMacroKind::PreserveNonText
        );
        assert_eq!(
            classify_clipboard_for_macro(3, true, true),
            ClipboardMacroKind::PreserveNonText
        );
        // Unknown non-Unicode binary format
        assert_eq!(
            classify_clipboard_for_macro(1, false, false),
            ClipboardMacroKind::PreserveNonText
        );
    }
}
