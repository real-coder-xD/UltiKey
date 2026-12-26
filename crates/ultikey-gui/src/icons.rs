// Rust | crates/ultikey-gui/src/icons.rs | Crisp 32-bit ARGB tray (V/E) & window (U) icons

use eframe::egui::{self, ColorImage, IconData, TextureHandle, TextureOptions};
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

fn render_brand_icon(size: i32) -> Option<(HICON, Vec<u8>)> {
    let rgba = render_badge_rgba(size.max(1) as usize, "U", PALETTE_BRAND_U, 0.16);
    let hicon = rgba_to_hicon(size, &rgba)?;
    Some((hicon, rgba))
}

#[inline]
fn sd_box(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = (x1 - x0) * 0.5;
    let hy = (y1 - y0) * 0.5;
    let qx = (px - cx).abs() - hx;
    let qy = (py - cy).abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)
}

/// Signed distance (in pixel units at `size`) to a pixel-grid-snapped, razor-sharp solid `V` or `E`.
/// All horizontal/vertical edges snap to integer pixels at 16px so there is ZERO muddy blur or outline bleed.
#[inline]
fn sd_tray_letter_px(px: f32, py: f32, size: f32, vietnamese: bool) -> f32 {
    let sc = size / 16.0;
    if vietnamese {
        // Bold symmetric V matching E's 13px height (y = 2..15 at 16px) and heavy stroke weight.
        let top_y = (2.0 * sc).round();
        let bot_y = (15.0 * sc).round();
        let h = (bot_y - top_y).max(1.0);
        let t = ((py - top_y) / h).clamp(0.0, 1.0);
        let cx = size * 0.5;
        // Outer half-width tapers cleanly from 6.5 -> 1.7; bold horizontal leg width = 3.4px
        let outer_hw = (6.5 - 4.8 * t) * sc;
        let stroke_w = 3.4 * sc;
        let inner_hw = outer_hw - stroke_w;
        let dx = (px - cx).abs();

        let inv_cos = (1.0f32 + (4.8f32 / 13.0f32).powi(2)).sqrt();
        let d_outer = (dx - outer_hw) / inv_cos;
        let d_inner = (inner_hw - dx) / inv_cos;
        let d_legs = d_outer.max(d_inner);
        let d_caps = (top_y - py).max(py - bot_y);
        d_legs.max(d_caps)
    } else {
        // Exact integer pixel-grid bold E at 16px: x=2..14 (12px), y=2..15 (13px),
        // 4px stem, three 3px bold bars, two 2px crisp transparent cutouts (3+2+3+2+3 = 13).
        let x0 = (2.0 * sc).round();
        let x_stem = (6.0 * sc).round();
        let x_mid = (12.0 * sc).round();
        let x_right = (14.0 * sc).round();
        let y0 = (2.0 * sc).round();
        let y1 = (5.0 * sc).round();
        let y2 = (7.0 * sc).round();
        let y3 = (10.0 * sc).round();
        let y4 = (12.0 * sc).round();
        let y5 = (15.0 * sc).round();

        let d_stem = sd_box(px, py, x0, y0, x_stem, y5);
        let d_top = sd_box(px, py, x0, y0, x_right, y1);
        let d_mid = sd_box(px, py, x0, y2, x_mid, y3);
        let d_bot = sd_box(px, py, x0, y4, x_right, y5);
        d_stem.min(d_top).min(d_mid).min(d_bot)
    }
}

/// Render a razor-sharp solid colored `V` (crimson `#E02424`) / `E` (brand indigo `#656FAA`)
/// transparent-background tray icon — zero muddy outline, zero subpixel smudge on Light or Dark taskbars.
fn render_outlined_ve_rgba(size: usize, vietnamese: bool) -> Vec<u8> {
    let s = size.max(1) as f32;
    let col = if vietnamese {
        Rgb::from_u8(224, 36, 36) // #E02424 crisp crimson red V
    } else {
        Rgb::from_u8(101, 111, 170) // #656FAA brand icon indigo E
    };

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
                    if sd_tray_letter_px(px, py, s, vietnamese) <= 0.0 {
                        hits += 1.0;
                    }
                }
            }

            let alpha = (hits * INV_SUB).clamp(0.0, 1.0);
            if alpha <= 1e-4 {
                continue;
            }
            // Straight (unpremultiplied) pure RGB for CreateIconIndirect (zero dark edge contamination)
            let idx = (py_i * size + px_i) * 4;
            rgba[idx] = (col.0 * 255.0 + 0.5) as u8;
            rgba[idx + 1] = (col.1 * 255.0 + 0.5) as u8;
            rgba[idx + 2] = (col.2 * 255.0 + 0.5) as u8;
            rgba[idx + 3] = (alpha * 255.0 + 0.5) as u8;
        }
    }
    rgba
}

/// Render a minimalist outlined `V` / `E` system tray `HICON` (transparent background, pure white
/// interior, crisp 1px dark/indigo outline) matching the classic modern Windows tray style.
/// Caller owns the returned `HICON` and must free it with `DestroyIcon` on exit.
pub fn render_ve_tray_icon(vietnamese: bool) -> Option<HICON> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64);
    let rgba = render_outlined_ve_rgba(size as usize, vietnamese);
    rgba_to_hicon(size, &rgba)
}

const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icon.png");

/// Decode embedded `assets/icon.png` into straight 8-bit RGBA pixels `(width, height, rgba)`.
pub fn decode_app_icon_rgba() -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(APP_ICON_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in raw.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in raw.chunks_exact(2) {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return None,
    };
    Some((info.width, info.height, rgba))
}

/// High-quality exact area-integrating downsampler in premultiplied RGBA space.
/// Eliminates OpenGL non-mipmapped `512 -> 36 / 18` bilinear aliasing (jaggies) completely.
fn downsample_rgba_area(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let dw = dw.max(1);
    let dh = dh.max(1);
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    let scale_x = sw as f64 / dw as f64;
    let scale_y = sh as f64 / dh as f64;

    for dy in 0..dh {
        let sy0 = dy as f64 * scale_y;
        let sy1 = (dy + 1) as f64 * scale_y;
        let iy0 = sy0.floor() as u32;
        let iy1 = (sy1.ceil() as u32).min(sh);
        for dx in 0..dw {
            let sx0 = dx as f64 * scale_x;
            let sx1 = (dx + 1) as f64 * scale_x;
            let ix0 = sx0.floor() as u32;
            let ix1 = (sx1.ceil() as u32).min(sw);

            let mut acc_r = 0.0f64;
            let mut acc_g = 0.0f64;
            let mut acc_b = 0.0f64;
            let mut acc_a = 0.0f64;
            let mut total_w = 0.0f64;

            for sy in iy0..iy1 {
                let wy = (sy1.min((sy + 1) as f64) - sy0.max(sy as f64)).max(0.0);
                if wy <= 0.0 {
                    continue;
                }
                let row_off = (sy * sw) as usize;
                for sx in ix0..ix1 {
                    let wx = (sx1.min((sx + 1) as f64) - sx0.max(sx as f64)).max(0.0);
                    let w = wx * wy;
                    if w <= 0.0 {
                        continue;
                    }
                    let idx = (row_off + sx as usize) * 4;
                    let a = src[idx + 3] as f64 / 255.0;
                    acc_r += (src[idx] as f64) * a * w;
                    acc_g += (src[idx + 1] as f64) * a * w;
                    acc_b += (src[idx + 2] as f64) * a * w;
                    acc_a += a * w;
                    total_w += w;
                }
            }

            let dst_idx = ((dy * dw + dx) * 4) as usize;
            if total_w > 0.0 && acc_a > 1e-6 {
                let avg_a = (acc_a / total_w).clamp(0.0, 1.0);
                out[dst_idx] = (acc_r / acc_a).round().clamp(0.0, 255.0) as u8;
                out[dst_idx + 1] = (acc_g / acc_a).round().clamp(0.0, 255.0) as u8;
                out[dst_idx + 2] = (acc_b / acc_a).round().clamp(0.0, 255.0) as u8;
                out[dst_idx + 3] = (avg_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Decode and area-downsample `assets/icon.png` into unmultiplied RGBA at exact physical pixel size.
pub fn app_icon_rgba_sized(px_size: u32) -> Option<Vec<u8>> {
    let (w, h, rgba) = decode_app_icon_rgba()?;
    let sz = px_size.clamp(16, 256);
    Some(downsample_rgba_area(&rgba, w, h, sz, sz))
}

/// Upload a razor-smooth area-filtered `assets/icon.png` texture at exact physical pixel size `px_size`.
pub fn load_app_icon_texture_sized(
    ctx: &egui::Context,
    name: &str,
    px_size: u32,
) -> Option<TextureHandle> {
    let sz = px_size.clamp(16, 256);
    let smooth = app_icon_rgba_sized(sz)?;
    let img = ColorImage::from_rgba_unmultiplied([sz as usize, sz as usize], &smooth);
    Some(ctx.load_texture(name, img, TextureOptions::LINEAR))
}

pub fn create_window_icon() -> Option<IconData> {
    if let Some((w, h, rgba)) = decode_app_icon_rgba() {
        let smooth = downsample_rgba_area(&rgba, w, h, 64, 64);
        return Some(IconData {
            rgba: smooth,
            width: 64,
            height: 64,
        });
    }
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
            let v_rgba = render_outlined_ve_rgba(sz, true);
            let e_rgba = render_outlined_ve_rgba(sz, false);
            // Transparent outer corners (no solid square box)
            assert_eq!(v_rgba[3], 0, "V top-left corner must be transparent at {sz}px");
            assert_eq!(e_rgba[3], 0, "E top-left corner must be transparent at {sz}px");
            let v_red_fill = v_rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] == 255 && px[0] == 224 && px[1] == 36 && px[2] == 36)
                .count();
            let e_indigo_fill = e_rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] == 255 && px[0] == 101 && px[1] == 111 && px[2] == 170)
                .count();
            // E cutout between top and middle bars (y=5..7, x=10 at 16px) must be 100% clean transparent
            let e_cutout_idx = ((6 * sz / 16) * sz + (10 * sz / 16)) * 4;
            assert_eq!(e_rgba[e_cutout_idx + 3], 0, "E inner cutout must be clean transparent at {sz}px");
            assert!(v_red_fill >= 48, "V bold crimson glyph too thin at {sz}px ({v_red_fill})");
            assert!(e_indigo_fill >= 90, "E bold indigo glyph too thin at {sz}px ({e_indigo_fill})");
        }

        unsafe {
            let _ = DestroyIcon(vi);
            let _ = DestroyIcon(en);
        }
    }

    #[test]
    fn embedded_app_icon_decodes_and_area_downsamples_smoothly() {
        let (w, h, rgba) = decode_app_icon_rgba().expect("assets/icon.png must decode");
        assert_eq!((w, h), (512, 512));
        assert_eq!(rgba.len(), (w * h * 4) as usize);

        // Identity downsample preserves bytes exactly
        assert_eq!(downsample_rgba_area(&rgba, w, h, w, h), rgba);

        // Exact physical sizes (18px titlebar, 36px sidebar, 64px window icon) have smooth AA corners
        for sz in [18u32, 36, 64] {
            let ds = downsample_rgba_area(&rgba, w, h, sz, sz);
            assert_eq!(ds.len(), (sz * sz * 4) as usize);
            let opaque = ds.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count();
            let transparent = ds.as_chunks::<4>().0.iter().filter(|p| p[3] == 0).count();
            let aa = ds
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 0 && p[3] < 255)
                .count();
            assert!(opaque > (sz * sz / 2) as usize, "missing opaque body at {sz}px");
            assert!(aa >= 8, "expected smooth anti-aliased corner pixels at {sz}px, got {aa}");
            if sz >= 36 {
                assert!(transparent >= 4, "expected transparent rounded corners at {sz}px");
            }
        }

        let win_icon = create_window_icon().expect("window icon must build from assets/icon.png");
        assert_eq!((win_icon.width, win_icon.height), (64, 64));
        assert_eq!(win_icon.rgba.len(), 64 * 64 * 4);
    }
}
