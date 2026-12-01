// Rust | crates/ultikey-gui/src/icons.rs | 4x4 supersampled SDF 3D keycap icons for Tray (V/E) & Window (U)

use eframe::egui::IconData;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetSystemMetrics, HICON, ICONINFO, IMAGE_ICON,
    LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON,
};
use windows_core::PCWSTR;

/// Win32 `MAKEINTRESOURCEW(1)` — MUST be address `1` (never `std::ptr::dangling::<u16>()` which is `2`).
const ICON_RES_ID_1: PCWSTR = PCWSTR(std::ptr::without_provenance(1));

/// Load the embedded multi-resolution `#1` UltiKey "U" icon directly from `UltiKey.exe` PE resources
/// at the DPI-aware small (`SM_CXSMICON`) or regular (`SM_CXICON`) size, with an SDF fallback so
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
struct KeycapPalette {
    face_top: Rgb,
    face_bottom: Rgb,
    skirt: Rgb,
    rim_tint: Rgb,
    glyph: Rgb,
}

#[derive(Clone, Copy)]
enum KeycapGlyph {
    V,
    E,
    U,
}

/// Signed distance to an axis-aligned rounded rectangle centered at `(cx, cy)` with half-extents `(hx, hy)`.
#[inline]
fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

/// Signed distance to a closed 2D convex or simple polygon (negative inside, positive outside).
fn sd_polygon(px: f32, py: f32, verts: &[(f32, f32)]) -> f32 {
    let n = verts.len();
    let mut min_d2 = f32::INFINITY;
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (ax, ay) = verts[i];
        let (bx, by) = verts[j];
        let ex = bx - ax;
        let ey = by - ay;
        let wx = px - ax;
        let wy = py - ay;
        let denom = ex * ex + ey * ey;
        let t = if denom > 0.0 {
            ((wx * ex + wy * ey) / denom).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dx = wx - ex * t;
        let dy = wy - ey * t;
        min_d2 = min_d2.min(dx * dx + dy * dy);

        // Ray-cast parity check for interior sign
        let cond = (ay > py) != (by > py);
        if cond {
            let x_int = ax + (py - ay) * (bx - ax) / (by - ay);
            if px < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    let d = min_d2.sqrt();
    if inside { -d } else { d }
}

/// Signed distance to a line segment `a..b` with capsule radius `r`.
#[inline]
fn sd_capsule(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = bax * bax + bay * bay;
    let h = if denom > 0.0 {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (pax - bax * h).hypot(pay - bay * h) - r
}

/// Evaluate the signed distance to our pixel-grid-aligned geometric glyph inside the keycap top face.
/// Coordinates `px, py` are in pixel space; `(fx0, fy0, fx1, fy1)` is the top keycap face rectangle.
fn sd_glyph(glyph: KeycapGlyph, px: f32, py: f32, fx0: f32, fy0: f32, fx1: f32, fy1: f32) -> f32 {
    let fw = fx1 - fx0;
    let fh = fy1 - fy0;
    let cx = (fx0 + fx1) * 0.5;
    let cy = (fy0 + fy1) * 0.5;

    match glyph {
        KeycapGlyph::E => {
            // Snap stems and all 3 horizontal bars to exact integer pixel coordinates so E is
            // razor-sharp with identical crisp gaps at 16px, 20px, 24px, and 32px.
            let gw = (fw * 0.48).round().max(6.0);
            let gh = (fh * 0.68).round().max(8.0);
            let x0 = (cx - gw * 0.5).round();
            let y0 = (cy - gh * 0.5).round();
            let y1 = y0 + gh;

            let stem_w = (fw * 0.165).round().clamp(2.0, 9.0);
            let bar_h = (fh * 0.155).round().clamp(2.0, 8.0);
            let mid_x1 = (x0 + gw * 0.86).round().max(x0 + stem_w + 2.0);
            let mid_y0 = (y0 + (gh - bar_h) * 0.5).round();
            let r = if fh <= 20.0 { 0.0 } else { (bar_h * 0.14).min(1.0) };

            let d_stem = sd_rounded_box(
                px,
                py,
                x0 + stem_w * 0.5,
                y0 + gh * 0.5,
                stem_w * 0.5,
                gh * 0.5,
                r,
            );
            let d_top = sd_rounded_box(
                px,
                py,
                x0 + gw * 0.5,
                y0 + bar_h * 0.5,
                gw * 0.5,
                bar_h * 0.5,
                r,
            );
            let d_mid = sd_rounded_box(
                px,
                py,
                (x0 + mid_x1) * 0.5,
                mid_y0 + bar_h * 0.5,
                (mid_x1 - x0) * 0.5,
                bar_h * 0.5,
                r,
            );
            let d_bot = sd_rounded_box(
                px,
                py,
                x0 + gw * 0.5,
                y1 - bar_h * 0.5,
                gw * 0.5,
                bar_h * 0.5,
                r,
            );
            d_stem.min(d_top).min(d_mid).min(d_bot)
        }
        KeycapGlyph::V => {
            // Bold geometric V with flat horizontal top terminals and crisp flat bottom vertex.
            let gw = fw * 0.60;
            let gh = fh * 0.66;
            let y_top = (cy - gh * 0.5).round();
            let y_bot = (y_top + gh).round();
            let x_l = cx - gw * 0.5;
            let x_r = cx + gw * 0.5;
            let stroke = (fw * 0.185).clamp(2.3, 11.0);
            let apex_half = stroke * 0.52;

            let left_leg = [
                (x_l, y_top),
                (x_l + stroke, y_top),
                (cx + apex_half * 0.12, y_bot),
                (cx - apex_half, y_bot),
            ];
            let right_leg = [
                (x_r - stroke, y_top),
                (x_r, y_top),
                (cx + apex_half, y_bot),
                (cx - apex_half * 0.12, y_bot),
            ];
            sd_polygon(px, py, &left_leg).min(sd_polygon(px, py, &right_leg))
        }
        KeycapGlyph::U => {
            // Bold geometric U matching UltiKey brand keycap.
            let r_half_w = fw * 0.21;
            let y_top = cy - fh * 0.29;
            let y_arc_c = cy + fh * 0.08;
            let stroke_r = (fw * 0.075).clamp(1.1, 5.2);

            let d_left = sd_capsule(px, py, cx - r_half_w, y_top, cx - r_half_w, y_arc_c, stroke_r);
            let d_right = sd_capsule(px, py, cx + r_half_w, y_top, cx + r_half_w, y_arc_c, stroke_r);
            let d_arc = if py >= y_arc_c {
                ((px - cx).hypot(py - y_arc_c) - r_half_w).abs() - stroke_r
            } else {
                f32::INFINITY
            };
            d_left.min(d_right).min(d_arc)
        }
    }
}

/// Composite a straight-alpha source over a premultiplied accumulator `(r, g, b, a)`.
#[inline]
fn over_premul(dst: &mut [f32; 4], src_rgb: Rgb, src_a: f32) {
    let a = src_a.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = src_rgb.0 * a + dst[0] * inv;
    dst[1] = src_rgb.1 * a + dst[1] * inv;
    dst[2] = src_rgb.2 * a + dst[2] * inv;
    dst[3] = a + dst[3] * inv;
}

/// Render a 4x4 supersampled 3D tactile keycap badge into straight-alpha RGBA bytes (`size * size * 4`).
fn rasterize_keycap_rgba(
    size: usize,
    glyph: KeycapGlyph,
    pal: KeycapPalette,
) -> Vec<u8> {
    let s = size as f32;
    // Snap outer bounds to exact pixel grid so straight sides never develop a half-pixel halo
    // while the 4 rounded corners stay silky-smooth via 4x4 supersampling.
    let pad = if size <= 20 { 0.0 } else { (s * 0.04).round().clamp(1.0, 2.0) };
    let ox0 = pad;
    let oy0 = pad;
    let ox1 = s - pad;
    let oy1 = s - pad;
    let ow = ox1 - ox0;
    let oh = oy1 - oy0;
    let ocx = (ox0 + ox1) * 0.5;
    let ocy = (oy0 + oy1) * 0.5;
    let outer_r = (ow * 0.25).clamp(3.0, 16.0);

    // Tactile 3D mechanical keycap skirt along the bottom edge (snapped to clean pixel height)
    let skirt = (oh * 0.125).round().clamp(2.0, 7.0);
    let fx0 = ox0;
    let fy0 = oy0;
    let fx1 = ox1;
    let fy1 = oy1 - skirt;
    let fh = fy1 - fy0;
    let fcx = (fx0 + fx1) * 0.5;
    let fcy = (fy0 + fy1) * 0.5;
    let face_r = (outer_r * 0.92).clamp(2.4, 15.0);

    let shadow_dy = (s * 0.035).clamp(0.45, 2.0);
    let border_w = (s * 0.045).clamp(0.75, 2.0);

    // 4x4 stratified subpixel offsets inside each pixel
    const SUB: usize = 4;
    const INV_SUB_COUNT: f32 = 1.0 / ((SUB * SUB) as f32);

    let mut rgba = vec![0u8; size * size * 4];
    for py_i in 0..size {
        for px_i in 0..size {
            let mut acc = [0.0f32; 4]; // premultiplied sum across 16 subsamples
            for sy in 0..SUB {
                let py = py_i as f32 + (sy as f32 + 0.5) / (SUB as f32);
                for sx in 0..SUB {
                    let px = px_i as f32 + (sx as f32 + 0.5) / (SUB as f32);

                    let d_outer = sd_rounded_box(px, py, ocx, ocy, ow * 0.5, oh * 0.5, outer_r);
                    if d_outer > 0.0 {
                        continue;
                    }

                    let mut sample = [0.0f32; 4];

                    // 1. Keycap skirt (darker bottom bevel base)
                    over_premul(&mut sample, pal.skirt, 1.0);

                    // 2. Keycap top face with subtle vertical gradient + inner top specular edge
                    let d_face = sd_rounded_box(px, py, fcx, fcy, ow * 0.5, fh * 0.5, face_r);
                    if d_face <= 0.0 {
                        let grad_t = ((py - fy0) / fh.max(1.0)).clamp(0.0, 1.0);
                        let mut face_col = pal.face_top.lerp(pal.face_bottom, grad_t);

                        // Subtle top-edge specular sheen (tactile keycap catch-light)
                        if d_face > -border_w * 1.45 && py < fcy {
                            let rim_t = (1.0 - (py - fy0) / (fh * 0.38).max(1.0)).clamp(0.0, 1.0);
                            let edge_t = (1.0 - (-d_face) / (border_w * 1.45)).clamp(0.0, 1.0);
                            face_col = face_col.lerp(pal.rim_tint, rim_t * edge_t * 0.32);
                        }
                        over_premul(&mut sample, face_col, 1.0);

                        // 3. Soft drop shadow beneath glyph for crisp depth
                        if sd_glyph(glyph, px, py - shadow_dy, fx0, fy0, fx1, fy1) <= 0.0 {
                            over_premul(&mut sample, Rgb(0.0, 0.0, 0.0), 0.24);
                        }

                        // 4. Crisp vector glyph (exact hard test per 4x4 subsample -> razor-sharp AA)
                        if sd_glyph(glyph, px, py, fx0, fy0, fx1, fy1) <= 0.0 {
                            over_premul(&mut sample, pal.glyph, 1.0);
                        }
                    }

                    // 5. Hairline outer dark stroke so badge pops cleanly on pure-white Light taskbars
                    if d_outer > -border_w {
                        let edge_cov = (1.0 - (-d_outer) / border_w).clamp(0.0, 1.0);
                        over_premul(&mut sample, Rgb(0.0, 0.0, 0.0), edge_cov * 0.18);
                    }

                    acc[0] += sample[0];
                    acc[1] += sample[1];
                    acc[2] += sample[2];
                    acc[3] += sample[3];
                }
            }

            let a = (acc[3] * INV_SUB_COUNT).clamp(0.0, 1.0);
            let idx = (py_i * size + px_i) * 4;
            if a > 1e-4 {
                // Unpremultiply to straight RGBA (required by egui IconData and Win32 32-bpp HICON)
                let inv_a = INV_SUB_COUNT / a;
                let r = (acc[0] * inv_a).clamp(0.0, 1.0);
                let g = (acc[1] * inv_a).clamp(0.0, 1.0);
                let b = (acc[2] * inv_a).clamp(0.0, 1.0);
                rgba[idx] = (r * 255.0 + 0.5) as u8;
                rgba[idx + 1] = (g * 255.0 + 0.5) as u8;
                rgba[idx + 2] = (b * 255.0 + 0.5) as u8;
                rgba[idx + 3] = (a * 255.0 + 0.5) as u8;
            }
        }
    }
    rgba
}

/// Convert straight-alpha RGBA bytes into a native Win32 32-bit ARGB `HICON` with smooth per-pixel
/// translucency (zero ClearType fringes, zero jagged 1-bit corners).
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
                biHeight: -size, // top-down DIB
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
                let r = rgba[i * 4] as u32;
                let g = rgba[i * 4 + 1] as u32;
                let b = rgba[i * 4 + 2] as u32;
                let a = rgba[i * 4 + 3] as u32;
                *px = if a == 0 {
                    0
                } else {
                    (a << 24) | (r << 16) | (g << 8) | b
                };
            }
        }

        // 1-bpp WORD-aligned AND mask: 0 wherever alpha > 0 so smooth anti-aliased edge pixels
        // are preserved by Windows' 32-bpp ARGB icon compositor; 1 only on fully transparent pixels.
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

fn render_keycap_icon(
    size: i32,
    glyph: KeycapGlyph,
    pal: KeycapPalette,
) -> Option<(HICON, Vec<u8>)> {
    let rgba = rasterize_keycap_rgba(size.max(1) as usize, glyph, pal);
    let hicon = rgba_to_hicon(size, &rgba)?;
    Some((hicon, rgba))
}

const PALETTE_BRAND_U: KeycapPalette = KeycapPalette {
    face_top: Rgb::from_u8(46, 50, 58),
    face_bottom: Rgb::from_u8(26, 29, 34),
    skirt: Rgb::from_u8(14, 16, 20),
    rim_tint: Rgb::from_u8(255, 255, 255),
    glyph: Rgb::from_u8(255, 255, 255),
};

const PALETTE_VI: KeycapPalette = KeycapPalette {
    face_top: Rgb::from_u8(240, 68, 68),    // #F04444 warm crimson
    face_bottom: Rgb::from_u8(212, 34, 34), // #D42222 deep crimson
    skirt: Rgb::from_u8(145, 20, 24),       // #911418 3D bottom lip
    rim_tint: Rgb::from_u8(255, 232, 232),
    glyph: Rgb::from_u8(255, 255, 255),
};

const PALETTE_EN: KeycapPalette = KeycapPalette {
    face_top: Rgb::from_u8(62, 134, 248),   // #3E86F8 crisp cobalt
    face_bottom: Rgb::from_u8(34, 96, 224), // #2260E0 deep cobalt
    skirt: Rgb::from_u8(22, 60, 152),       // #163C98 3D bottom lip
    rim_tint: Rgb::from_u8(230, 242, 255),
    glyph: Rgb::from_u8(255, 255, 255),
};

fn render_brand_icon(size: i32) -> Option<(HICON, Vec<u8>)> {
    render_keycap_icon(size, KeycapGlyph::U, PALETTE_BRAND_U)
}

/// Render a sharp 4x4-supersampled 3D keycap `HICON` for live Vietnamese (red `V`) vs English
/// (blue `E`) system tray feedback with smooth 32-bit alpha edges on both Light & Dark taskbars.
/// Caller owns the returned `HICON` and must free it with `DestroyIcon` on exit.
pub fn render_ve_tray_icon(vietnamese: bool) -> Option<HICON> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64);
    if vietnamese {
        render_keycap_icon(size, KeycapGlyph::V, PALETTE_VI).map(|(h, _)| h)
    } else {
        render_keycap_icon(size, KeycapGlyph::E, PALETTE_EN).map(|(h, _)| h)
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
        assert!(opaque_pixels > 500, "expected opaque keycap pixels, got {opaque_pixels}");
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

        // Verify both 16px and 24px V/E keycaps render crisp white glyphs with zero ClearType color fringe
        for sz in [16usize, 20, 24, 32] {
            let v_rgba = rasterize_keycap_rgba(sz, KeycapGlyph::V, PALETTE_VI);
            let e_rgba = rasterize_keycap_rgba(sz, KeycapGlyph::E, PALETTE_EN);
            let v_white = v_rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] == 255 && px[0] > 235 && px[1] > 235 && px[2] > 235)
                .count();
            let e_white = e_rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] == 255 && px[0] > 235 && px[1] > 235 && px[2] > 235)
                .count();
            assert!(v_white >= 12, "V glyph too thin at {sz}px ({v_white} white px)");
            assert!(e_white >= 12, "E glyph too thin at {sz}px ({e_white} white px)");
        }

        unsafe {
            let _ = DestroyIcon(vi);
            let _ = DestroyIcon(en);
        }
    }
}
