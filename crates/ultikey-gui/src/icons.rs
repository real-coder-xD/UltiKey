// Rust | crates/ultikey-gui/src/icons.rs | Branded UltiKey "U" keycap icon for Tray & eframe Window

use eframe::egui::IconData;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateBitmap,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteDC,
    DeleteObject, DrawTextW, FF_SWISS, FW_BOLD, GetDC, HGDIOBJ, OUT_DEFAULT_PRECIS,
    PS_SOLID, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetSystemMetrics, HICON, ICONINFO, IMAGE_ICON,
    LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON,
};
use windows_core::PCWSTR;

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Win32 `MAKEINTRESOURCEW(1)` — MUST be address `1` (never `std::ptr::dangling::<u16>()` which is `2`).
const ICON_RES_ID_1: PCWSTR = PCWSTR(std::ptr::without_provenance(1));

/// Load the embedded multi-resolution `#1` UltiKey "U" icon directly from `UltiKey.exe` PE resources
/// at the DPI-aware small (`SM_CXSMICON`) or regular (`SM_CXICON`) size, with a GDI fallback so
/// callers never receive a null `HICON`.
pub fn load_embedded_icon(small: bool) -> Option<HICON> {
    unsafe {
        if let Ok(hmod) = GetModuleHandleW(None) {
            let (cx, cy) = if small {
                (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON))
            } else {
                (GetSystemMetrics(SM_CXICON), GetSystemMetrics(SM_CYICON))
            };
            if cx > 0
                && cy > 0
                && let Ok(handle) = LoadImageW(
                    Some(hmod.into()),
                    ICON_RES_ID_1,
                    IMAGE_ICON,
                    cx,
                    cy,
                    LR_SHARED,
                )
                && !handle.0.is_null()
            {
                return Some(HICON(handle.0));
            }
            if let Ok(handle) = LoadImageW(
                Some(hmod.into()),
                ICON_RES_ID_1,
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE | LR_SHARED,
            ) && !handle.0.is_null()
            {
                return Some(HICON(handle.0));
            }
        }
    }
    render_brand_icon(if small { 32 } else { 48 }).map(|(h, _)| h)
}

/// Load the small system tray icon matching the `.exe` embedded `#1` icon 1-to-1.
pub fn load_embedded_tray_icon() -> Option<HICON> {
    load_embedded_icon(true)
}

/// Fallback / window icon renderer: Borderless monochrome graphite-black keycap with bold white glyph.
fn render_keycap_icon(
    size: i32,
    glyph: &str,
    bg_color: COLORREF,
    border_color: COLORREF,
    text_color: COLORREF,
) -> Option<(HICON, Vec<u8>)> {
    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.0.is_null() {
            let _ = ReleaseDC(None, screen_dc);
            return None;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(color_bmp) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return None;
        };

        let old_bmp = SelectObject(mem_dc, HGDIOBJ(color_bmp.0));
        if !bits.is_null() {
            std::ptr::write_bytes(bits as *mut u8, 0, (size * size * 4) as usize);
        }

        let brush = CreateSolidBrush(bg_color);
        let pen = CreatePen(PS_SOLID, 1, border_color);
        let old_brush = SelectObject(mem_dc, HGDIOBJ(brush.0));
        let old_pen = SelectObject(mem_dc, HGDIOBJ(pen.0));
        let _ = RoundRect(mem_dc, 1, 1, size - 1, size - 1, size / 6, size / 6);

        let face = to_wide_null("Segoe UI");
        let font = CreateFontW(
            -(size * 24 / 32),
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let old_font = SelectObject(mem_dc, HGDIOBJ(font.0));
        SetBkMode(mem_dc, TRANSPARENT);
        SetTextColor(mem_dc, text_color);

        let mut rc = RECT {
            left: 0,
            top: 0,
            right: size,
            bottom: size,
        };
        let mut txt: Vec<u16> = glyph.encode_utf16().collect();
        DrawTextW(mem_dc, &mut txt, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        let mut rgba = vec![0u8; (size * size * 4) as usize];
        if !bits.is_null() {
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
            for (i, px) in pixels.iter_mut().enumerate() {
                if *px != 0 {
                    *px |= 0xFF00_0000;
                    let b = (*px & 0xFF) as u8;
                    let g = ((*px >> 8) & 0xFF) as u8;
                    let r = ((*px >> 16) & 0xFF) as u8;
                    rgba[i * 4] = r;
                    rgba[i * 4 + 1] = g;
                    rgba[i * 4 + 2] = b;
                    rgba[i * 4 + 3] = 255;
                }
            }
        }

        // Build an explicit 1-bpp WORD-aligned AND mask (0 = opaque pixel, 1 = transparent)
        // so CreateBitmap never contains uninitialized memory that hides the fallback icon.
        let mask_stride = (((size + 15) / 16) * 2) as usize;
        let mut mask_bits = vec![0xFFu8; mask_stride * size as usize];
        for y in 0..(size as usize) {
            for x in 0..(size as usize) {
                if rgba[(y * size as usize + x) * 4 + 3] != 0 {
                    mask_bits[y * mask_stride + (x / 8)] &= !(0x80u8 >> (x % 8));
                }
            }
        }
        let mask_bmp = CreateBitmap(size, size, 1, 1, Some(mask_bits.as_ptr().cast()));
        let icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let hicon = CreateIconIndirect(&icon_info).ok();

        SelectObject(mem_dc, old_font);
        SelectObject(mem_dc, old_pen);
        SelectObject(mem_dc, old_brush);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteObject(HGDIOBJ(pen.0));
        let _ = DeleteObject(HGDIOBJ(brush.0));
        let _ = DeleteObject(HGDIOBJ(color_bmp.0));
        let _ = DeleteObject(HGDIOBJ(mask_bmp.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        hicon.map(|ic| (ic, rgba))
    }
}

fn render_brand_icon(size: i32) -> Option<(HICON, Vec<u8>)> {
    let bg = COLORREF(0x0024201E); // Graphite-black RGB(30, 32, 36)
    render_keycap_icon(size, "U", bg, bg, COLORREF(0x00FFFFFF))
}

/// Render a classic high-contrast owned `HICON` for live Vietnamese (red `V`) vs English (blue `E`)
/// system tray feedback matching UniKey/EVKey visual conventions on both Light & Dark taskbars.
/// Caller owns the returned `HICON` and must free it with `DestroyIcon` on exit.
pub fn render_ve_tray_icon(vietnamese: bool) -> Option<HICON> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64);
    if vietnamese {
        // Classic Vietnamese crimson-red badge (RGB 220,38,38) + crisp white "V"
        render_keycap_icon(
            size,
            "V",
            COLORREF(0x0026_26DC),
            COLORREF(0x001C_1CB9),
            COLORREF(0x00FF_FFFF),
        )
        .map(|(h, _)| h)
    } else {
        // Classic English royal-blue badge (RGB 37,99,235) + crisp white "E"
        render_keycap_icon(
            size,
            "E",
            COLORREF(0x00EB_6325),
            COLORREF(0x00D8_4E1D),
            COLORREF(0x00FF_FFFF),
        )
        .map(|(h, _)| h)
    }
}

pub fn create_window_icon() -> Option<IconData> {
    let (hicon, rgba) = render_brand_icon(64)?;
    unsafe {
        let _ = DestroyIcon(hicon);
    }
    Some(IconData {
        rgba,
        width: 64,
        height: 64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::GetIconInfo;

    #[test]
    fn icon_resource_id_is_makeintresource_1() {
        assert_eq!(ICON_RES_ID_1.0 as usize, 1);
    }

    #[test]
    fn render_brand_icon_produces_valid_hicon_and_opaque_rgba() {
        let (hicon, rgba) = render_brand_icon(32).expect("fallback icon must render");
        assert!(!hicon.0.is_null());
        assert_eq!(rgba.len(), 32 * 32 * 4);
        let opaque_pixels = rgba.as_chunks::<4>().0.iter().filter(|px| px[3] == 255).count();
        assert!(opaque_pixels > 500, "expected opaque keycap pixels, got {opaque_pixels}");

        unsafe {
            let mut info = ICONINFO::default();
            assert!(GetIconInfo(hicon, &mut info).is_ok());
            assert!(info.fIcon.as_bool());
            if !info.hbmColor.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
            }
            if !info.hbmMask.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
            }
            let _ = DestroyIcon(hicon);
        }
    }

    #[test]
    fn load_embedded_tray_icon_always_returns_valid_icon() {
        let hicon = load_embedded_tray_icon().expect("tray icon loader must never return None");
        assert!(!hicon.0.is_null());
    }

    #[test]
    fn render_ve_tray_icon_produces_valid_v_and_e_hicons() {
        let vi = render_ve_tray_icon(true).expect("V icon must render");
        let en = render_ve_tray_icon(false).expect("E icon must render");
        assert!(!vi.0.is_null());
        assert!(!en.0.is_null());
        assert_ne!(vi.0, en.0);
        unsafe {
            let _ = DestroyIcon(vi);
            let _ = DestroyIcon(en);
        }
    }
}
