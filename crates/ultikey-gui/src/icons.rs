// Rust | crates/ultikey-gui/src/icons.rs | Crisp 32-bit ARGB tray (V/E) & window (U) icons

use eframe::egui::IconData;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateBitmap,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, DT_CENTER, DT_NOCLIP, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject,
    DrawTextW, FF_SWISS, FW_BOLD, GetDC, HGDIOBJ, OUT_DEFAULT_PRECIS, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT,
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
/// at the DPI-aware small (`SM_CXSMICON`) or regular (`SM_CXICON`) size, with a clean fallback so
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

#[derive(Clone, Copy)]
struct Rgb(f32, f32, f32);

impl Rgb {
    const fn from_u8(r: u8, g: u8, b: u8) -> Self {
        Self(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }

    #[inline]
    fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self(
            self.0 + (other.0 - self.0) * t,
            self.1 + (other.1 - self.1) * t,
            self.2 + (other.2 - self.2) * t,
        )
    }
}

#[derive(Clone, Copy)]
struct BadgePalette {
    top: Rgb,
    bottom: Rgb,
    glyph: Rgb,
}

#[inline]
fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Rasterize a single letter (`"V"`, `"E"`, `"U"`) with native TrueType-hinted `Segoe UI` Bold
/// using pure grayscale anti-aliasing (`ANTIALIASED_QUALITY`, zero ClearType RGB subpixel fringes)
/// into a `[0.0, 1.0]` coverage mask of size `size * size`.
fn render_glyph_alpha_mask(size: usize, glyph: &str) -> Vec<f32> {
    let mut mask = vec![0.0f32; size * size];
    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.0.is_null() {
            let _ = ReleaseDC(None, screen_dc);
            return mask;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return mask;
        };

        let old_bmp = SelectObject(mem_dc, HGDIOBJ(bmp.0));
        if !bits.is_null() {
            std::ptr::write_bytes(bits as *mut u8, 0, size * size * 4);
        }

        let face = to_wide_null("Segoe UI");
        let font_h = -((size as f32 * 0.76).round() as i32);
        let font = CreateFontW(
            font_h,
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
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let old_font = SelectObject(mem_dc, HGDIOBJ(font.0));
        SetBkMode(mem_dc, TRANSPARENT);
        SetTextColor(mem_dc, COLORREF(0x00FF_FFFF));

        let mut rc = RECT {
            left: 0,
            top: 0,
            right: size as i32,
            bottom: size as i32,
        };
        let mut txt: Vec<u16> = glyph.encode_utf16().collect();
        DrawTextW(
            mem_dc,
            &mut txt,
            &mut rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP,
        );

        if !bits.is_null() {
            let pixels = std::slice::from_raw_parts(bits as *const u32, size * size);
            for (dst, &px) in mask.iter_mut().zip(pixels.iter()) {
                // Pure grayscale channel from white-on-black ANTIALIASED_QUALITY render
                let g = ((px >> 8) & 0xFF) as f32 / 255.0;
                *dst = g.powf(0.85);
            }
        }

        SelectObject(mem_dc, old_font);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
    }
    mask
}

/// Composite a clean badge (`1px` breathing margin at `16px`) with native TrueType-hinted
/// grayscale `Segoe UI` Bold typography into straight-alpha RGBA bytes.
/// `corner_ratio` sets subtle rounding relative to badge width (`0.0` = sharp square, `0.15` = subtle 2.1px at 16px).
fn render_badge_rgba(size: usize, glyph: &str, pal: BadgePalette, corner_ratio: f32) -> Vec<u8> {
    let s = size as f32;
    // Proper 1px optical breathing margin at 16px (14x14 badge) matching native Windows taskbar icons
    let pad = (s / 16.0).round().clamp(1.0, 4.0);
    let ox0 = pad;
    let oy0 = pad;
    let ox1 = s - pad;
    let oy1 = s - pad;
    let ow = ox1 - ox0;
    let oh = oy1 - oy0;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let radius = if corner_ratio > 0.0 {
        (ow * corner_ratio).clamp(2.0, 10.0)
    } else {
        0.0
    };

    let glyph_mask = render_glyph_alpha_mask(size, glyph);

    const SUB: usize = 4;
    const INV_SUB: f32 = 1.0 / ((SUB * SUB) as f32);

    let mut rgba = vec![0u8; size * size * 4];
    for py_i in 0..size {
        for px_i in 0..size {
            let mut hits = 0.0f32;
            for sy in 0..SUB {
                let py = py_i as f32 + (sy as f32 + 0.5) / (SUB as f32);
                for sx in 0..SUB {
                    let px = px_i as f32 + (sx as f32 + 0.5) / (SUB as f32);
                    if sd_rounded_box(px, py, cx, cy, ow * 0.5, oh * 0.5, radius) <= 0.0 {
                        hits += 1.0;
                    }
                }
            }
            let badge_a = (hits * INV_SUB).clamp(0.0, 1.0);
            if badge_a <= 1e-4 {
                continue;
            }

            let t_y = ((py_i as f32 + 0.5 - oy0) / oh.max(1.0)).clamp(0.0, 1.0);
            let bg = pal.top.lerp(pal.bottom, t_y);
            let ga = glyph_mask[py_i * size + px_i];
            let col = bg.lerp(pal.glyph, ga);

            let idx = (py_i * size + px_i) * 4;
            rgba[idx] = (col.0 * 255.0 + 0.5) as u8;
            rgba[idx + 1] = (col.1 * 255.0 + 0.5) as u8;
            rgba[idx + 2] = (col.2 * 255.0 + 0.5) as u8;
            rgba[idx + 3] = (badge_a * 255.0 + 0.5) as u8;
        }
    }
    rgba
}

/// Convert straight-alpha RGBA bytes into a native Win32 32-bit ARGB `HICON`.
/// `CreateIconIndirect` expects straight (unpremultiplied) BGRA and premultiplies internally;
/// pre-multiplying beforehand would darken anti-aliased corners on Light taskbars.
fn rgba_to_hicon(size: i32, rgba: &[u8]) -> Option<HICON> {
    if size <= 0 || rgba.len() != (size as usize) * (size as usize) * 4 {
        return None;
    }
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

        if !bits.is_null() {
            let dst = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
            for (i, px) in dst.iter_mut().enumerate() {
                let a = rgba[i * 4 + 3] as u32;
                if a == 0 {
                    *px = 0;
                } else {
                    let r = rgba[i * 4] as u32;
                    let g = rgba[i * 4 + 1] as u32;
                    let b = rgba[i * 4 + 2] as u32;
                    *px = (a << 24) | (r << 16) | (g << 8) | b;
                }
            }
        }

        // All-zero monochrome mask for 32-bpp ARGB icons so Explorer uses the full 8-bit alpha channel.
        let mask_stride = (((size + 15) / 16) * 2) as usize;
        let mut mask_bits = vec![0xFFu8; mask_stride * size as usize];
        for y in 0..(size as usize) {
            for x in 0..(size as usize) {
                if rgba[(y * size as usize + x) * 4 + 3] > 0 {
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

        let _ = DeleteObject(HGDIOBJ(color_bmp.0));
        let _ = DeleteObject(HGDIOBJ(mask_bmp.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        hicon
    }
}

const PALETTE_BRAND_U: BadgePalette = BadgePalette {
    top: Rgb::from_u8(38, 41, 48),
    bottom: Rgb::from_u8(22, 24, 29),
    glyph: Rgb::from_u8(255, 255, 255),
};

const PALETTE_VI: BadgePalette = BadgePalette {
    top: Rgb::from_u8(229, 46, 56),    // #E52E38 crisp crimson red
    bottom: Rgb::from_u8(198, 28, 38), // #C61C26 subtle depth
    glyph: Rgb::from_u8(255, 255, 255),
};

const PALETTE_EN: BadgePalette = BadgePalette {
    top: Rgb::from_u8(46, 118, 245),   // #2E76F5 crisp modern blue
    bottom: Rgb::from_u8(29, 88, 214), // #1D58D6 subtle depth
    glyph: Rgb::from_u8(255, 255, 255),
};

fn render_brand_icon(size: i32) -> Option<(HICON, Vec<u8>)> {
    let rgba = render_badge_rgba(size.max(1) as usize, "U", PALETTE_BRAND_U, 0.16);
    let hicon = rgba_to_hicon(size, &rgba)?;
    Some((hicon, rgba))
}

/// Render a crisp subtly-rounded `V` (red) / `E` (blue) system tray `HICON` with 1px breathing
/// margin and native TrueType-hinted grayscale `Segoe UI` Bold typography.
/// Caller owns the returned `HICON` and must free it with `DestroyIcon` on exit.
pub fn render_ve_tray_icon(vietnamese: bool) -> Option<HICON> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64);
    let (glyph, pal) = if vietnamese {
        ("V", PALETTE_VI)
    } else {
        ("E", PALETTE_EN)
    };
    let rgba = render_badge_rgba(size as usize, glyph, pal, 0.15);
    rgba_to_hicon(size, &rgba)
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
    fn render_brand_icon_produces_valid_hicon_and_smooth_alpha_rgba() {
        let (hicon, rgba) = render_brand_icon(32).expect("fallback icon must render");
        assert!(!hicon.0.is_null());
        assert_eq!(rgba.len(), 32 * 32 * 4);
        let opaque_pixels = rgba.as_chunks::<4>().0.iter().filter(|px| px[3] == 255).count();
        let aa_pixels = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 0 && px[3] < 255)
            .count();
        assert!(opaque_pixels > 500, "expected opaque badge pixels, got {opaque_pixels}");
        assert!(aa_pixels > 8, "expected smooth anti-aliased corner pixels, got {aa_pixels}");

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

        for sz in [16usize, 20, 24, 32] {
            let v_rgba = render_badge_rgba(sz, "V", PALETTE_VI, 0.15);
            let e_rgba = render_badge_rgba(sz, "E", PALETTE_EN, 0.15);
            let v_bright = v_rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] == 255 && px[0] > 210 && px[1] > 180 && px[2] > 180)
                .count();
            let e_bright = e_rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] == 255 && px[0] > 180 && px[1] > 180 && px[2] > 210)
                .count();
            assert!(v_bright >= 10, "V glyph missing at {sz}px ({v_bright} bright px)");
            assert!(e_bright >= 10, "E glyph missing at {sz}px ({e_bright} bright px)");
        }

        unsafe {
            let _ = DestroyIcon(vi);
            let _ = DestroyIcon(en);
        }
    }
}
