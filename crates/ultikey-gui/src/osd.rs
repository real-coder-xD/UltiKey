// Rust | crates/ultikey-gui/src/osd.rs | Click-through floating V / E OSD pill (UpdateLayeredWindow + smooth fade, zero focus steal)

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FF_SWISS, FW_BOLD, FW_SEMIBOLD, GetDC,
    GetDeviceCaps, GetMonitorInfoW, HBITMAP, HGDIOBJ, LOGPIXELSX, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromWindow, OUT_DEFAULT_PRECIS, ReleaseDC, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, HWND_TOPMOST, KillTimer,
    RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetTimer, SetWindowPos, ShowWindow,
    ULW_ALPHA, UpdateLayeredWindow, WM_DESTROY, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows_core::PCWSTR;

const OSD_CLASS: &str = "UltiKeyFloatingVeOsdClass";
const TIMER_FADE_ID: usize = 1;
const TIMER_TICK_MS: u32 = 16;
const OSD_HOLD_MS: u32 = 520;
const OSD_FADE_MS: u32 = 220;
const OSD_LOGICAL_W: f32 = 132.0;
const OSD_LOGICAL_H: f32 = 42.0;
const OSD_MARGIN_LOGICAL: f32 = 18.0;

struct OsdState {
    hwnd: HWND,
    elapsed_ms: u32,
}

unsafe impl Send for OsdState {}

static OSD_STATE: Mutex<Option<OsdState>> = Mutex::new(None);
static OSD_CLASS_REG: AtomicBool = AtomicBool::new(false);

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Smooth ease-out alpha curve in `[0, 255]` for the OSD lifecycle (`hold` then `fade`).
pub(crate) fn compute_osd_alpha(elapsed_ms: u32) -> u8 {
    if elapsed_ms <= OSD_HOLD_MS {
        return 248;
    }
    let fade_elapsed = elapsed_ms - OSD_HOLD_MS;
    if fade_elapsed >= OSD_FADE_MS {
        return 0;
    }
    let t = (fade_elapsed as f32) / (OSD_FADE_MS as f32);
    let eased = (1.0 - t) * (1.0 - t);
    (248.0 * eased).round().clamp(0.0, 248.0) as u8
}

/// Compute top-left position `(x, y)` anchored cleanly inside the bottom-right corner of `work_rect`.
pub(crate) fn compute_osd_position(
    work_left: i32,
    work_top: i32,
    work_right: i32,
    work_bottom: i32,
    w: i32,
    h: i32,
    margin: i32,
) -> (i32, i32) {
    let x = (work_right - w - margin).max(work_left + margin);
    let y = (work_bottom - h - margin).max(work_top + margin);
    (x, y)
}

/// Signed distance to a rounded rectangle centered at `(cx, cy)` with half-extents `(hx, hy)` and corner radius `r`.
#[inline]
fn rounded_box_sdf(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

#[inline]
fn smooth_cov(dist: f32) -> f32 {
    (0.5 - dist).clamp(0.0, 1.0)
}

#[inline]
fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn ensure_osd_window() -> Option<HWND> {
    if let Ok(g) = OSD_STATE.lock()
        && let Some(st) = g.as_ref()
        && !st.hwnd.0.is_null()
    {
        return Some(st.hwnd);
    }

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls_w = to_wide_null(OSD_CLASS);
        if !OSD_CLASS_REG.swap(true, Ordering::SeqCst) {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(osd_wndproc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(cls_w.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);
        }

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_NOACTIVATE
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(hinst.into()),
            None,
        )
        .ok()?;

        if let Ok(mut g) = OSD_STATE.lock() {
            *g = Some(OsdState {
                hwnd,
                elapsed_ms: 0,
            });
        }
        Some(hwnd)
    }
}

fn active_monitor_rect_and_scale() -> (RECT, f32) {
    unsafe {
        let fg = GetForegroundWindow();
        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let work = if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            mi.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            }
        };

        let mut dpi_x = 0u32;
        let mut dpi_y = 0u32;
        let scale = if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok()
            && dpi_x >= 96
        {
            (dpi_x as f32 / 96.0).clamp(1.0, 2.5)
        } else {
            let hdc = GetDC(None);
            let dpi = if !hdc.0.is_null() {
                let d = GetDeviceCaps(Some(hdc), LOGPIXELSX);
                let _ = ReleaseDC(None, hdc);
                d
            } else {
                96
            };
            (dpi as f32 / 96.0).clamp(1.0, 2.5)
        };

        (work, scale)
    }
}

/// Show (or refresh) the floating click-through `V / E` OSD pill on the active monitor.
/// Must be called from a thread with a Win32 message loop (the UltiKey tray thread).
pub fn show_ve_osd(is_vi: bool) {
    let Some(hwnd) = ensure_osd_window() else {
        return;
    };
    let (work, scale) = active_monitor_rect_and_scale();
    let w = (OSD_LOGICAL_W * scale).round() as i32;
    let h = (OSD_LOGICAL_H * scale).round() as i32;
    let margin = (OSD_MARGIN_LOGICAL * scale).round() as i32;
    let (x, y) = compute_osd_position(work.left, work.top, work.right, work.bottom, w, h, margin);

    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(hbmp): Result<HBITMAP, _> =
            CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return;
        };
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return;
        }
        let old_bmp = SelectObject(mem_dc, HGDIOBJ(hbmp.0));
        let px_count = (w as usize) * (h as usize);
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, px_count * 4);
        let mut alpha_mask = vec![0u8; px_count];

        // Palette matching UltiKey light theme + crisp crimson V / cobalt E badge
        let bg_rgb = (248u8, 250u8, 252u8);
        let border_rgb = (206u8, 214u8, 224u8);
        let badge_rgb = if is_vi {
            (214u8, 34u8, 40u8) // Crimson V
        } else {
            (101u8, 111u8, 170u8) // Brand icon indigo E (#656FAA)
        };

        let wf = w as f32;
        let hf = h as f32;
        let radius = 8.0 * scale;
        let border_w = 1.0 * scale;

        let badge_pad = 7.0 * scale;
        let badge_sz = hf - badge_pad * 2.0;
        let badge_cx = badge_pad + badge_sz * 0.5;
        let badge_cy = hf * 0.5;
        let badge_r = 5.5 * scale;

        for py in 0..h {
            let fy = py as f32 + 0.5;
            for px in 0..w {
                let fx = px as f32 + 0.5;
                let idx = (py as usize) * (w as usize) + (px as usize);
                let off = idx * 4;

                let d_outer = rounded_box_sdf(fx, fy, wf * 0.5, hf * 0.5, wf * 0.5 - 0.5, hf * 0.5 - 0.5, radius);
                let cov_outer = smooth_cov(d_outer);
                if cov_outer <= 0.001 {
                    pixels[off..off + 4].fill(0);
                    alpha_mask[idx] = 0;
                    continue;
                }

                let d_inner = d_outer + border_w;
                let cov_inner = smooth_cov(d_inner);
                let mut r = lerp_u8(border_rgb.0, bg_rgb.0, cov_inner);
                let mut g = lerp_u8(border_rgb.1, bg_rgb.1, cov_inner);
                let mut b = lerp_u8(border_rgb.2, bg_rgb.2, cov_inner);

                let d_badge = rounded_box_sdf(
                    fx,
                    fy,
                    badge_cx,
                    badge_cy,
                    badge_sz * 0.5,
                    badge_sz * 0.5,
                    badge_r,
                );
                let cov_badge = smooth_cov(d_badge);
                if cov_badge > 0.001 {
                    r = lerp_u8(r, badge_rgb.0, cov_badge);
                    g = lerp_u8(g, badge_rgb.1, cov_badge);
                    b = lerp_u8(b, badge_rgb.2, cov_badge);
                }

                // Store unpremultiplied while GDI draws text on top; premultiply right after.
                pixels[off] = b;
                pixels[off + 1] = g;
                pixels[off + 2] = r;
                pixels[off + 3] = 255;
                alpha_mask[idx] = (cov_outer * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }

        // Draw crisp badge glyph ("V" / "E") and label ("Tiếng Việt" / "Tiếng Anh")
        let _ = SetBkMode(mem_dc, TRANSPARENT);
        let font_name = to_wide_null("Segoe UI");

        let badge_font = CreateFontW(
            -(15.0 * scale).round() as i32,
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
            PCWSTR(font_name.as_ptr()),
        );
        let old_font = SelectObject(mem_dc, HGDIOBJ(badge_font.0));
        let _ = SetTextColor(mem_dc, COLORREF(0x00FF_FFFF));
        let mut badge_rc = RECT {
            left: badge_pad.round() as i32,
            top: badge_pad.round() as i32,
            right: (badge_pad + badge_sz).round() as i32,
            bottom: (badge_pad + badge_sz).round() as i32,
        };
        let mut glyph_w: Vec<u16> = (if is_vi { "V" } else { "E" }).encode_utf16().collect();
        let _ = DrawTextW(
            mem_dc,
            &mut glyph_w,
            &mut badge_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        let label_font = CreateFontW(
            -(13.5 * scale).round() as i32,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(font_name.as_ptr()),
        );
        let _ = SelectObject(mem_dc, HGDIOBJ(label_font.0));
        // Dark slate text (BGR = 0x2A2018 -> RGB 24, 32, 42)
        let _ = SetTextColor(mem_dc, COLORREF(0x002A_2018));
        let mut label_rc = RECT {
            left: (badge_pad + badge_sz + 9.0 * scale).round() as i32,
            top: 0,
            right: w - (8.0 * scale).round() as i32,
            bottom: h,
        };
        let mut label_w: Vec<u16> = (if is_vi { "Tiếng Việt" } else { "Tiếng Anh" })
            .encode_utf16()
            .collect();
        let _ = DrawTextW(
            mem_dc,
            &mut label_w,
            &mut label_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        let _ = SelectObject(mem_dc, old_font);
        let _ = DeleteObject(HGDIOBJ(badge_font.0));
        let _ = DeleteObject(HGDIOBJ(label_font.0));

        // Restore SDF alpha mask and premultiply RGB for UpdateLayeredWindow(AC_SRC_ALPHA)
        for (idx, &a) in alpha_mask.iter().enumerate() {
            let off = idx * 4;
            if a == 0 {
                pixels[off..off + 4].fill(0);
            } else if a == 255 {
                pixels[off + 3] = 255;
            } else {
                let af = a as u32;
                pixels[off] = ((pixels[off] as u32 * af + 127) / 255) as u8;
                pixels[off + 1] = ((pixels[off + 1] as u32 * af + 127) / 255) as u8;
                pixels[off + 2] = ((pixels[off + 2] as u32 * af + 127) / 255) as u8;
                pixels[off + 3] = a;
            }
        }

        let pt_dst = POINT { x, y };
        let pt_src = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: compute_osd_alpha(0),
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        let _ = UpdateLayeredWindow(
            hwnd,
            Some(screen_dc),
            Some(&pt_dst),
            Some(&sz),
            Some(mem_dc),
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );

        let _ = SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );

        if let Ok(mut g) = OSD_STATE.lock()
            && let Some(st) = g.as_mut()
        {
            st.elapsed_ms = 0;
        }
        let _ = SetTimer(Some(hwnd), TIMER_FADE_ID, TIMER_TICK_MS, None);
    }
}

pub fn destroy_osd() {
    if let Ok(mut g) = OSD_STATE.lock()
        && let Some(st) = g.take()
        && !st.hwnd.0.is_null()
    {
        unsafe {
            let _ = KillTimer(Some(st.hwnd), TIMER_FADE_ID);
            let _ = DestroyWindow(st.hwnd);
        }
    }
}

unsafe extern "system" fn osd_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_FADE_ID => {
            let next_elapsed = if let Ok(mut g) = OSD_STATE.lock()
                && let Some(st) = g.as_mut()
            {
                st.elapsed_ms = st.elapsed_ms.saturating_add(TIMER_TICK_MS);
                st.elapsed_ms
            } else {
                OSD_HOLD_MS + OSD_FADE_MS
            };
            let alpha = compute_osd_alpha(next_elapsed);
            if alpha == 0 {
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_FADE_ID);
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            } else {
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: alpha,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                unsafe {
                    let _ = UpdateLayeredWindow(
                        hwnd,
                        None,
                        None,
                        None,
                        None,
                        None,
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    );
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_FADE_ID);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osd_alpha_holds_then_fades_monotonically_to_zero() {
        assert_eq!(compute_osd_alpha(0), 248);
        assert_eq!(compute_osd_alpha(OSD_HOLD_MS), 248);
        let mid = compute_osd_alpha(OSD_HOLD_MS + OSD_FADE_MS / 2);
        assert!(mid > 0 && mid < 248, "mid fade alpha was {mid}");
        assert_eq!(compute_osd_alpha(OSD_HOLD_MS + OSD_FADE_MS), 0);
        assert_eq!(compute_osd_alpha(OSD_HOLD_MS + OSD_FADE_MS + 500), 0);

        // Strictly non-increasing across the fade window
        let mut prev = compute_osd_alpha(0);
        for t in (0..=(OSD_HOLD_MS + OSD_FADE_MS)).step_by(16) {
            let cur = compute_osd_alpha(t);
            assert!(cur <= prev, "alpha rose at t={t}: {cur} > {prev}");
            prev = cur;
        }
    }

    #[test]
    fn osd_position_stays_inside_work_area_on_primary_and_negative_monitors() {
        assert_eq!(
            compute_osd_position(0, 0, 1920, 1040, 132, 42, 18),
            (1770, 980)
        );
        // Secondary monitor to the left of primary (negative coordinates)
        assert_eq!(
            compute_osd_position(-1920, 0, 0, 1040, 132, 42, 18),
            (-150, 980)
        );
        // Tiny work area clamps safely to left/top + margin
        assert_eq!(compute_osd_position(100, 100, 180, 140, 132, 42, 18), (118, 118));
    }
}
