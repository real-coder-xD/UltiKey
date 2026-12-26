// Rust | crates/ultikey-gui/src/snip.rs | Native Win+Shift+S-style screen snipping overlay matching UltiKey Settings light frosted monochrome theme (Ctrl+Alt+S)

use crate::{clipboard, file_dialog};
use std::cell::RefCell;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};
use ultikey_core::logger::{LogLevel, log_line};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC,
    DeleteObject, DrawTextW, EndPaint, FF_SWISS, FW_BOLD, FW_SEMIBOLD, GetDC, GetMonitorInfoW,
    HBITMAP, HDC, HGDIOBJ, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC, SRCCOPY, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE, VK_RETURN, VK_SHIFT,
    VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics,
    GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, GWL_EXSTYLE, HWND_TOPMOST, IDC_CROSS,
    IDC_HAND, IsIconic, IsWindowVisible, LoadCursorW, MSG, PostMessageW, PostQuitMessage,
    RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SW_SHOW, SWP_SHOWWINDOW, SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow,
    TranslateMessage, WM_APP, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows_core::{BOOL, PCWSTR};

const SNIP_OVERLAY_CLASS: &str = "UltiKeySnipOverlayClass";
const MIN_SNIP_EXTENT: i32 = 3;
const WM_APP_SNIP_KEY: u32 = WM_APP + 77;

// UltiKey Settings Light Frosted Indigo Theme tokens (BGRA order for 32-bpp DIBs)
const COL_GLASS_TINT: [u8; 4] = [250, 247, 245, 220];      // frosted light glass ~86%
const COL_BADGE_TINT: [u8; 4] = [250, 247, 245, 232];      // crisp light frosted badge ~91%
const COL_TRACK_BG: [u8; 4] = [234, 229, 225, 196];        // segmented track recessed fill
const COL_BORDER: [u8; 4] = [208, 200, 194, 225];          // subtle cool hairline border
const COL_DIVIDER: [u8; 4] = [212, 205, 199, 200];         // vertical hairline divider
const COL_ACCENT: [u8; 4] = [170, 111, 101, 255];          // Brand icon indigo RGB(101,111,170) #656FAA
const COL_HOVER: [u8; 4] = [228, 221, 215, 220];           // soft cool-gray hover
const COL_VI_RED: [u8; 4] = [40, 34, 214, 255];            // Palette::light().vi_red RGB(214,34,40)
const COL_TEXT_PRIMARY_REF: u32 = 0x001B_1614;             // COLORREF(0x00BBGGRR) for RGB(20,22,27)
const COL_TEXT_SECONDARY_REF: u32 = 0x0048_3E3A;           // COLORREF for RGB(58,62,72)
const COL_TEXT_WHITE_REF: u32 = 0x00FF_FFFF;

static SNIP_ACTIVE: AtomicBool = AtomicBool::new(false);
static SNIP_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn is_snip_active() -> bool {
    SNIP_ACTIVE.load(Ordering::SeqCst)
}

pub(crate) fn is_snip_control_vk(vk: u16) -> bool {
    vk == VK_ESCAPE.0
        || vk == VK_RETURN.0
        || vk == VK_SPACE.0
        || matches!(vk, 0x31..=0x33)
}

/// Forward a snip control key (`Esc`, `Enter`, `Space`, `1`, `2`, `3`) straight to the active
/// overlay HWND from the low-level keyboard hook so keyboard shortcuts work reliably even if
/// Windows denied foreground focus transfer from the previous app.
pub fn dispatch_snip_key(vk: u16) -> bool {
    if !SNIP_ACTIVE.load(Ordering::SeqCst) || !is_snip_control_vk(vk) {
        return false;
    }
    let raw = SNIP_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return false;
    }
    unsafe {
        let _ = PostMessageW(
            Some(HWND(raw as *mut _)),
            WM_APP_SNIP_KEY,
            WPARAM(vk as usize),
            LPARAM(0),
        );
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnipMode {
    Rect,
    Window,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnipRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SnipRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub fn expand(&self, pad: i32, vw: i32, vh: i32) -> Self {
        Self {
            left: (self.left - pad).clamp(0, vw),
            top: (self.top - pad).clamp(0, vh),
            right: (self.right + pad).clamp(0, vw),
            bottom: (self.bottom + pad).clamp(0, vh),
        }
    }

    pub fn union(&self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn to_win_rect(self) -> RECT {
        RECT {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SnipOutcome {
    Copied { width: u32, height: u32 },
    SavedAndCopied { width: u32, height: u32, path: String },
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolbarBtn {
    RectMode,
    WindowMode,
    Fullscreen,
    ToggleSavePng,
    Cancel,
}

struct ToolbarLayout {
    scale: f32,
    bar: SnipRect,
    seg_track: SnipRect,
    div_x: i32,
    buttons: [(ToolbarBtn, SnipRect, &'static str); 5],
}

impl ToolbarLayout {
    fn for_monitor(mon: SnipRect, dpi_scale: f32) -> Self {
        let s = dpi_scale.clamp(1.0, 2.5);
        let px = |v: f32| (v * s).round() as i32;

        let pad_x = px(8.0);
        let pad_y = px(6.0);
        let seg_pad = px(3.0);
        let seg_gap = px(3.0);
        let btn_h = px(28.0);
        let div_gap = px(8.0);
        let right_gap = px(5.0);

        let w_rect = px(88.0);
        let w_win = px(74.0);
        let w_full = px(84.0);
        let w_save = px(78.0);
        let w_close = px(30.0);

        let seg_inner_w = w_rect + w_win + w_full + seg_gap * 2;
        let seg_w = seg_inner_w + seg_pad * 2;
        let seg_h = btn_h + seg_pad * 2;
        let bar_w = pad_x * 2 + seg_w + div_gap * 2 + 1 + w_save + right_gap + w_close;
        let bar_h = pad_y * 2 + seg_h;

        let bar_left = mon.left + ((mon.width() - bar_w) / 2).max(px(8.0));
        let bar_top = mon.top + px(16.0);
        let bar = SnipRect::new(bar_left, bar_top, bar_left + bar_w, bar_top + bar_h);

        let seg_left = bar_left + pad_x;
        let seg_top = bar_top + pad_y;
        let seg_track = SnipRect::new(seg_left, seg_top, seg_left + seg_w, seg_top + seg_h);

        let btn_y = seg_top + seg_pad;
        let mut x = seg_left + seg_pad;
        let r_rect = SnipRect::new(x, btn_y, x + w_rect, btn_y + btn_h);
        x += w_rect + seg_gap;
        let r_win = SnipRect::new(x, btn_y, x + w_win, btn_y + btn_h);
        x += w_win + seg_gap;
        let r_full = SnipRect::new(x, btn_y, x + w_full, btn_y + btn_h);

        let div_x = seg_track.right + div_gap;
        let save_x = div_x + 1 + div_gap;
        let r_save = SnipRect::new(save_x, btn_y, save_x + w_save, btn_y + btn_h);
        let close_x = r_save.right + right_gap;
        let r_close = SnipRect::new(close_x, btn_y, close_x + w_close, btn_y + btn_h);

        let buttons = [
            (ToolbarBtn::RectMode, r_rect, "Vùng chọn"),
            (ToolbarBtn::WindowMode, r_win, "Cửa sổ"),
            (ToolbarBtn::Fullscreen, r_full, "Toàn màn"),
            (ToolbarBtn::ToggleSavePng, r_save, "Lưu PNG"),
            (ToolbarBtn::Cancel, r_close, "✕"),
        ];
        Self {
            scale: s,
            bar,
            seg_track,
            div_x,
            buttons,
        }
    }

    fn hit_test(&self, x: i32, y: i32) -> Option<ToolbarBtn> {
        if !self.bar.contains(x, y) {
            return None;
        }
        for &(btn, rc, _) in &self.buttons {
            if rc.contains(x, y) {
                return Some(btn);
            }
        }
        None
    }
}

struct SnipSession {
    vw: i32,
    vh: i32,
    dpi_scale: f32,
    orig_bgra: Vec<u8>,
    dim_bgra: Vec<u8>,
    /// Pre-baked static frosted toolbar card (shadow + local blur + glass tint + track + divider)
    /// so hover/mode updates never recompute backdrop blur or SDF shadows.
    toolbar_patch_rc: SnipRect,
    toolbar_patch_bg: Vec<u8>,
    frame_dc: HDC,
    frame_bmp: HBITMAP,
    frame_old_bmp: HGDIOBJ,
    frame_bits: *mut u8,
    font_ui: HGDIOBJ,
    font_badge: HGDIOBJ,
    active_mon: SnipRect,
    toolbar: ToolbarLayout,
    windows: Vec<SnipRect>,
    mode: SnipMode,
    save_png: bool,
    dragging: bool,
    drag_start: (i32, i32),
    drag_cur: (i32, i32),
    hover_btn: Option<ToolbarBtn>,
    hover_win: Option<SnipRect>,
    /// Previously drawn dirty overlay region (selection + handles + badge) for O(area) restore.
    prev_sel_dirty: Option<SnipRect>,
    /// True if the floating toolbar is currently painted onto `frame_bits`.
    prev_toolbar_drawn: bool,
    /// Pending dirty region to repaint on the next `WM_PAINT`.
    needs_render: bool,
    chosen_rect: Option<SnipRect>,
    chosen_save_png: bool,
}

impl SnipSession {
    fn active_selection(&self) -> Option<SnipRect> {
        match self.mode {
            SnipMode::Rect if self.dragging => normalize_selection_rect(
                self.drag_start.0,
                self.drag_start.1,
                self.drag_cur.0,
                self.drag_cur.1,
                self.vw,
                self.vh,
            ),
            SnipMode::Window => self.hover_win,
            _ => None,
        }
    }

    fn compute_badge_rect(&self, rc: SnipRect) -> Option<SnipRect> {
        if rc.width() < MIN_SNIP_EXTENT || rc.height() < MIN_SNIP_EXTENT {
            return None;
        }
        let s = self.toolbar.scale;
        let bw = (98.0 * s).round() as i32;
        let bh = (24.0 * s).round() as i32;
        let margin = (8.0 * s).round() as i32;
        let bx = rc.left.clamp(margin, (self.vw - bw - margin).max(margin));
        let by = if rc.top >= bh + margin + 4 {
            rc.top - bh - margin
        } else if rc.bottom + bh + margin + 4 <= self.vh {
            rc.bottom + margin
        } else {
            rc.top + margin
        };
        Some(SnipRect::new(bx, by, bx + bw, by + bh))
    }

    /// Compute the bounding dirty rect for the current selection + corner handles + dimensions badge.
    fn compute_sel_dirty(&self, sel: Option<SnipRect>) -> Option<SnipRect> {
        let rc = sel?;
        let s = self.toolbar.scale;
        let handle_pad = ((6.0 * s).round() as i32) + 4;
        let mut dirty = rc.expand(handle_pad, self.vw, self.vh);
        if let Some(brc) = self.compute_badge_rect(rc) {
            let shadow_pad = (10.0 * s).round() as i32;
            dirty = dirty.union(brc.expand(shadow_pad, self.vw, self.vh));
        }
        Some(dirty)
    }

    /// Restore a sub-rectangle of `frame_bits` cleanly from `dim_bgra` in O(rect area).
    fn restore_dim_rect(dst: &mut [u8], dim: &[u8], vw: i32, rc: SnipRect) {
        if rc.width() <= 0 || rc.height() <= 0 {
            return;
        }
        let stride = (vw as usize) * 4;
        let row_bytes = (rc.width() as usize) * 4;
        let x_off = (rc.left as usize) * 4;
        for y in rc.top..rc.bottom {
            let off = (y as usize) * stride + x_off;
            dst[off..off + row_bytes].copy_from_slice(&dim[off..off + row_bytes]);
        }
    }

    /// Compute the exact Win32 dirty rectangle to invalidate before scheduling `WM_PAINT`.
    fn invalidate_delta(&mut self, hwnd: HWND, toolbar_changed: bool) {
        self.needs_render = true;
        let cur_sel_dirty = self.compute_sel_dirty(self.active_selection());
        let mut dirty: Option<SnipRect> = None;
        let merge = |acc: &mut Option<SnipRect>, r: SnipRect| {
            *acc = Some(match *acc {
                Some(prev) => prev.union(r),
                None => r,
            });
        };
        if let Some(prev) = self.prev_sel_dirty {
            merge(&mut dirty, prev);
        }
        if let Some(cur) = cur_sel_dirty {
            merge(&mut dirty, cur);
        }
        let show_toolbar = !self.dragging;
        let overlaps_toolbar = show_toolbar
            && dirty.is_some_and(|d| {
                let t = self.toolbar_patch_rc;
                d.left < t.right && d.right > t.left && d.top < t.bottom && d.bottom > t.top
            });
        if toolbar_changed || show_toolbar != self.prev_toolbar_drawn || overlaps_toolbar {
            merge(&mut dirty, self.toolbar_patch_rc);
        }
        if let Some(d) = dirty {
            let r = d.to_win_rect();
            unsafe {
                let _ = InvalidateRect(Some(hwnd), Some(&r), false);
            }
        }
    }

    fn render_frame(&mut self) {
        if !self.needs_render {
            return;
        }
        self.needs_render = false;

        let total_bytes = (self.vw as usize) * (self.vh as usize) * 4;
        let dst = unsafe { std::slice::from_raw_parts_mut(self.frame_bits, total_bytes) };

        // 1. Restore ONLY previously touched sub-rectangles from `dim_bgra` (never copy the whole 4K screen!)
        if let Some(prev) = self.prev_sel_dirty.take() {
            Self::restore_dim_rect(dst, &self.dim_bgra, self.vw, prev);
        }
        if self.prev_toolbar_drawn {
            Self::restore_dim_rect(dst, &self.dim_bgra, self.vw, self.toolbar_patch_rc);
            self.prev_toolbar_drawn = false;
        }

        let sel = self.active_selection();
        if let Some(rc) = sel {
            let stride = (self.vw as usize) * 4;
            let row_bytes = (rc.width() as usize) * 4;
            let x_off = (rc.left as usize) * 4;
            for y in rc.top..rc.bottom {
                let off = (y as usize) * stride + x_off;
                dst[off..off + row_bytes].copy_from_slice(&self.orig_bgra[off..off + row_bytes]);
            }

            // Crisp UltiKey indigo frame matching app theme (#656FAA + inner white contrast hairline)
            let white = [0xFFu8, 0xFF, 0xFF, 0xFF];
            if self.mode == SnipMode::Window {
                draw_rect_outline(dst, self.vw, self.vh, rc, 2, COL_ACCENT);
                draw_rect_outline(
                    dst,
                    self.vw,
                    self.vh,
                    SnipRect::new(rc.left + 2, rc.top + 2, rc.right - 2, rc.bottom - 2),
                    1,
                    white,
                );
            } else {
                draw_rect_outline(dst, self.vw, self.vh, rc, 2, COL_ACCENT);
                draw_rect_outline(
                    dst,
                    self.vw,
                    self.vh,
                    SnipRect::new(rc.left + 2, rc.top + 2, rc.right - 2, rc.bottom - 2),
                    1,
                    [255, 255, 255, 190],
                );
                let g = (6.0 * self.dpi_scale).round() as i32;
                if rc.width() >= g * 3 && rc.height() >= g * 3 {
                    let half = g / 2;
                    for (cx, cy) in [
                        (rc.left, rc.top),
                        (rc.right, rc.top),
                        (rc.left, rc.bottom),
                        (rc.right, rc.bottom),
                    ] {
                        let outer = SnipRect::new(cx - half - 1, cy - half - 1, cx + half + 1, cy + half + 1);
                        let inner = SnipRect::new(cx - half, cy - half, cx + half, cy + half);
                        fill_rect_solid(dst, self.vw, self.vh, outer, white);
                        fill_rect_solid(dst, self.vw, self.vh, inner, COL_ACCENT);
                    }
                }
            }
        }

        let s = self.toolbar.scale;

        // 2. Blit pre-baked frosted toolbar card (~15us!) + paint active/hovered buttons
        if !self.dragging {
            let prc = self.toolbar_patch_rc;
            let stride = (self.vw as usize) * 4;
            let pw = (prc.width() as usize) * 4;
            let x_off = (prc.left as usize) * 4;
            for row in 0..(prc.height() as usize) {
                let d_off = ((prc.top as usize) + row) * stride + x_off;
                let s_off = row * pw;
                dst[d_off..d_off + pw].copy_from_slice(&self.toolbar_patch_bg[s_off..s_off + pw]);
            }
            self.prev_toolbar_drawn = true;

            let btn_r = 3.0 * s;
            for &(btn, rc, _) in &self.toolbar.buttons {
                let active = matches!(
                    (btn, self.mode, self.save_png),
                    (ToolbarBtn::RectMode, SnipMode::Rect, _)
                        | (ToolbarBtn::WindowMode, SnipMode::Window, _)
                        | (ToolbarBtn::ToggleSavePng, _, true)
                );
                let hovered = self.hover_btn == Some(btn);
                if active {
                    fill_rounded_rect_aa(dst, self.vw, self.vh, rc, btn_r, COL_ACCENT);
                } else if hovered {
                    let col = if btn == ToolbarBtn::Cancel {
                        COL_VI_RED
                    } else {
                        COL_HOVER
                    };
                    fill_rounded_rect_aa(dst, self.vw, self.vh, rc, btn_r, col);
                } else if btn == ToolbarBtn::ToggleSavePng {
                    fill_rounded_rect_aa(dst, self.vw, self.vh, rc, btn_r, [242, 238, 235, 190]);
                    stroke_rounded_rect_aa(dst, self.vw, self.vh, rc, btn_r, COL_BORDER);
                }
            }
        }

        // 3. Frosted light dimensions badge (`1280 × 720`)
        let badge_rect = sel.and_then(|rc| {
            let brc = self.compute_badge_rect(rc)?;
            let br = 4.0 * s;
            let badge_blur = (4.0 * s).round().clamp(2.0, 6.0) as usize;
            draw_soft_shadow(
                dst,
                self.vw,
                self.vh,
                brc,
                br,
                (2.0 * s).round() as i32,
                (6.0 * s).round() as i32,
                34,
            );
            blur_backdrop_region(dst, self.vw, self.vh, brc, badge_blur);
            fill_rounded_rect_aa(dst, self.vw, self.vh, brc, br, COL_BADGE_TINT);
            stroke_rounded_rect_aa(dst, self.vw, self.vh, brc, br, COL_BORDER);
            Some((brc, format!("{} × {}", rc.width(), rc.height())))
        });

        self.prev_sel_dirty = self.compute_sel_dirty(sel);

        // 4. GDI ClearType text pass on top of the DIB
        unsafe {
            let _ = SetBkMode(self.frame_dc, TRANSPARENT);
            if !self.dragging {
                let prev_font = SelectObject(self.frame_dc, self.font_ui);
                for &(btn, rc, label) in &self.toolbar.buttons {
                    let active = matches!(
                        (btn, self.mode, self.save_png),
                        (ToolbarBtn::RectMode, SnipMode::Rect, _)
                            | (ToolbarBtn::WindowMode, SnipMode::Window, _)
                            | (ToolbarBtn::ToggleSavePng, _, true)
                    );
                    let hovered = self.hover_btn == Some(btn);
                    let text_col = if active || (hovered && btn == ToolbarBtn::Cancel) {
                        COL_TEXT_WHITE_REF
                    } else if hovered {
                        COL_TEXT_PRIMARY_REF
                    } else {
                        COL_TEXT_SECONDARY_REF
                    };
                    let _ = SetTextColor(self.frame_dc, COLORREF(text_col));
                    let mut text_w: Vec<u16> = label.encode_utf16().collect();
                    let mut r = RECT {
                        left: rc.left,
                        top: rc.top,
                        right: rc.right,
                        bottom: rc.bottom,
                    };
                    let _ = DrawTextW(
                        self.frame_dc,
                        &mut text_w,
                        &mut r,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                }
                let _ = SelectObject(self.frame_dc, prev_font);
            }

            if let Some((brc, dim_text)) = badge_rect {
                let prev_font = SelectObject(self.frame_dc, self.font_badge);
                let _ = SetTextColor(self.frame_dc, COLORREF(COL_TEXT_PRIMARY_REF));
                let mut text_w: Vec<u16> = dim_text.encode_utf16().collect();
                let mut r = RECT {
                    left: brc.left,
                    top: brc.top,
                    right: brc.right,
                    bottom: brc.bottom,
                };
                let _ = DrawTextW(
                    self.frame_dc,
                    &mut text_w,
                    &mut r,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                let _ = SelectObject(self.frame_dc, prev_font);
            }
        }
    }
}

impl Drop for SnipSession {
    fn drop(&mut self) {
        unsafe {
            if !self.frame_dc.0.is_null() {
                if !self.frame_old_bmp.0.is_null() {
                    let _ = SelectObject(self.frame_dc, self.frame_old_bmp);
                }
                let _ = DeleteDC(self.frame_dc);
            }
            if !self.frame_bmp.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.frame_bmp.0));
            }
            if !self.font_ui.0.is_null() {
                let _ = DeleteObject(self.font_ui);
            }
            if !self.font_badge.0.is_null() {
                let _ = DeleteObject(self.font_badge);
            }
        }
    }
}

thread_local! {
    static ACTIVE_SESSION: RefCell<Option<SnipSession>> = const { RefCell::new(None) };
}

#[inline]
fn blend_pixel(dst: &mut [u8], bgra: [u8; 4], alpha: u32) {
    if alpha == 0 {
        return;
    }
    if alpha >= 255 {
        dst[0] = bgra[0];
        dst[1] = bgra[1];
        dst[2] = bgra[2];
        dst[3] = 0xFF;
        return;
    }
    let inv = 255 - alpha;
    dst[0] = ((bgra[0] as u32 * alpha + dst[0] as u32 * inv + 127) / 255) as u8;
    dst[1] = ((bgra[1] as u32 * alpha + dst[1] as u32 * inv + 127) / 255) as u8;
    dst[2] = ((bgra[2] as u32 * alpha + dst[2] as u32 * inv + 127) / 255) as u8;
    dst[3] = 0xFF;
}

#[inline]
fn rounded_rect_sdf(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// Fast local 2-pass separable box blur behind frosted glass UI elements (acrylic/mica look).
fn blur_backdrop_region(buf: &mut [u8], vw: i32, vh: i32, rc: SnipRect, radius: usize) {
    if radius == 0 {
        return;
    }
    let l = rc.left.clamp(0, vw) as usize;
    let t = rc.top.clamp(0, vh) as usize;
    let r = rc.right.clamp(0, vw) as usize;
    let b = rc.bottom.clamp(0, vh) as usize;
    let w = r.saturating_sub(l);
    let h = b.saturating_sub(t);
    if w < 2 || h < 2 {
        return;
    }
    let stride = (vw as usize) * 4;
    let mut tmp = vec![0u8; w * h * 4];
    let rad = radius as isize;
    let win = (radius * 2 + 1) as u32;

    // Horizontal pass
    for y in 0..h {
        let src_row = (t + y) * stride;
        let dst_row = y * w * 4;
        let mut sb = 0u32;
        let mut sg = 0u32;
        let mut sr = 0u32;
        for dx in -rad..=rad {
            let sx = ((l as isize + dx).clamp(0, vw as isize - 1)) as usize;
            let off = src_row + sx * 4;
            sb += buf[off] as u32;
            sg += buf[off + 1] as u32;
            sr += buf[off + 2] as u32;
        }
        for x in 0..w {
            let doff = dst_row + x * 4;
            tmp[doff] = (sb / win) as u8;
            tmp[doff + 1] = (sg / win) as u8;
            tmp[doff + 2] = (sr / win) as u8;
            tmp[doff + 3] = 0xFF;

            let old_x = ((l as isize + x as isize - rad).clamp(0, vw as isize - 1)) as usize;
            let new_x = ((l as isize + x as isize + rad + 1).clamp(0, vw as isize - 1)) as usize;
            let o_off = src_row + old_x * 4;
            let n_off = src_row + new_x * 4;
            sb = sb + buf[n_off] as u32 - buf[o_off] as u32;
            sg = sg + buf[n_off + 1] as u32 - buf[o_off + 1] as u32;
            sr = sr + buf[n_off + 2] as u32 - buf[o_off + 2] as u32;
        }
    }

    // Vertical pass
    for x in 0..w {
        let mut sb = 0u32;
        let mut sg = 0u32;
        let mut sr = 0u32;
        for dy in -rad..=rad {
            let sy = (dy.clamp(0, h as isize - 1)) as usize;
            let off = (sy * w + x) * 4;
            sb += tmp[off] as u32;
            sg += tmp[off + 1] as u32;
            sr += tmp[off + 2] as u32;
        }
        for y in 0..h {
            let doff = (t + y) * stride + (l + x) * 4;
            buf[doff] = (sb / win) as u8;
            buf[doff + 1] = (sg / win) as u8;
            buf[doff + 2] = (sr / win) as u8;
            buf[doff + 3] = 0xFF;

            let old_y = ((y as isize - rad).clamp(0, h as isize - 1)) as usize;
            let new_y = ((y as isize + rad + 1).clamp(0, h as isize - 1)) as usize;
            let o_off = (old_y * w + x) * 4;
            let n_off = (new_y * w + x) * 4;
            sb = sb + tmp[n_off] as u32 - tmp[o_off] as u32;
            sg = sg + tmp[n_off + 1] as u32 - tmp[o_off + 1] as u32;
            sr = sr + tmp[n_off + 2] as u32 - tmp[o_off + 2] as u32;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_soft_shadow(
    buf: &mut [u8],
    vw: i32,
    vh: i32,
    rc: SnipRect,
    radius: f32,
    offset_y: i32,
    spread: i32,
    max_alpha: u32,
) {
    if spread <= 0 || max_alpha == 0 {
        return;
    }
    let l = (rc.left - spread).clamp(0, vw);
    let t = (rc.top + offset_y - spread).clamp(0, vh);
    let r = (rc.right + spread).clamp(0, vw);
    let b = (rc.bottom + offset_y + spread).clamp(0, vh);
    if l >= r || t >= b {
        return;
    }
    let cx = (rc.left + rc.right) as f32 * 0.5;
    let cy = (rc.top + rc.bottom) as f32 * 0.5 + offset_y as f32;
    let hx = rc.width() as f32 * 0.5;
    let hy = rc.height() as f32 * 0.5;
    let rad = radius.min(hx).min(hy);
    let sp = spread as f32;
    let stride = (vw as usize) * 4;

    for y in t..b {
        let py = y as f32 + 0.5;
        let row = (y as usize) * stride;
        for x in l..r {
            let px = x as f32 + 0.5;
            let d = rounded_rect_sdf(px, py, cx, cy, hx, hy, rad);
            if d < sp {
                let norm = (1.0 - (d.max(0.0) / sp)).clamp(0.0, 1.0);
                let falloff = norm * norm;
                let a = (max_alpha as f32 * falloff).round() as u32;
                if a > 0 {
                    let off = row + (x as usize) * 4;
                    blend_pixel(&mut buf[off..off + 4], [24, 18, 16, 255], a);
                }
            }
        }
    }
}

fn fill_rounded_rect_aa(buf: &mut [u8], vw: i32, vh: i32, rc: SnipRect, radius: f32, bgra: [u8; 4]) {
    let l = rc.left.clamp(0, vw);
    let t = rc.top.clamp(0, vh);
    let r = rc.right.clamp(0, vw);
    let b = rc.bottom.clamp(0, vh);
    if l >= r || t >= b {
        return;
    }
    let cx = (rc.left + rc.right) as f32 * 0.5;
    let cy = (rc.top + rc.bottom) as f32 * 0.5;
    let hx = rc.width() as f32 * 0.5;
    let hy = rc.height() as f32 * 0.5;
    let rad = radius.min(hx).min(hy);
    let base_a = bgra[3] as f32;
    let stride = (vw as usize) * 4;

    for y in t..b {
        let py = y as f32 + 0.5;
        let row = (y as usize) * stride;
        for x in l..r {
            let px = x as f32 + 0.5;
            let d = rounded_rect_sdf(px, py, cx, cy, hx, hy, rad);
            if d < 0.75 {
                let cov = (0.5 - d).clamp(0.0, 1.0);
                let a = (base_a * cov).round() as u32;
                let off = row + (x as usize) * 4;
                blend_pixel(&mut buf[off..off + 4], bgra, a);
            }
        }
    }
}

fn stroke_rounded_rect_aa(buf: &mut [u8], vw: i32, vh: i32, rc: SnipRect, radius: f32, bgra: [u8; 4]) {
    let l = rc.left.clamp(0, vw);
    let t = rc.top.clamp(0, vh);
    let r = rc.right.clamp(0, vw);
    let b = rc.bottom.clamp(0, vh);
    if l >= r || t >= b {
        return;
    }
    let cx = (rc.left + rc.right) as f32 * 0.5;
    let cy = (rc.top + rc.bottom) as f32 * 0.5;
    let hx = rc.width() as f32 * 0.5;
    let hy = rc.height() as f32 * 0.5;
    let rad = radius.min(hx).min(hy);
    let base_a = bgra[3] as f32;
    let stride = (vw as usize) * 4;

    for y in t..b {
        let py = y as f32 + 0.5;
        let row = (y as usize) * stride;
        for x in l..r {
            let px = x as f32 + 0.5;
            let d = rounded_rect_sdf(px, py, cx, cy, hx, hy, rad);
            let ring = (d + 0.5).abs();
            if ring < 1.0 {
                let cov = (1.0 - ring).clamp(0.0, 1.0);
                let a = (base_a * cov).round() as u32;
                let off = row + (x as usize) * 4;
                blend_pixel(&mut buf[off..off + 4], bgra, a);
            }
        }
    }
}

fn fill_rect_solid(buf: &mut [u8], vw: i32, vh: i32, rc: SnipRect, bgra: [u8; 4]) {
    let l = rc.left.clamp(0, vw);
    let t = rc.top.clamp(0, vh);
    let r = rc.right.clamp(0, vw);
    let b = rc.bottom.clamp(0, vh);
    if l >= r || t >= b {
        return;
    }
    let stride = (vw as usize) * 4;
    for y in t..b {
        let row = (y as usize) * stride;
        for x in l..r {
            let off = row + (x as usize) * 4;
            buf[off..off + 4].copy_from_slice(&bgra);
        }
    }
}

fn fill_rect_alpha(buf: &mut [u8], vw: i32, vh: i32, rc: SnipRect, bgra: [u8; 4]) {
    let l = rc.left.clamp(0, vw);
    let t = rc.top.clamp(0, vh);
    let r = rc.right.clamp(0, vw);
    let b = rc.bottom.clamp(0, vh);
    if l >= r || t >= b {
        return;
    }
    let a = bgra[3] as u32;
    let stride = (vw as usize) * 4;
    for y in t..b {
        let row = (y as usize) * stride;
        for x in l..r {
            let off = row + (x as usize) * 4;
            blend_pixel(&mut buf[off..off + 4], bgra, a);
        }
    }
}

fn draw_rect_outline(buf: &mut [u8], vw: i32, vh: i32, rc: SnipRect, thickness: i32, bgra: [u8; 4]) {
    if thickness <= 0 || rc.width() <= 0 || rc.height() <= 0 {
        return;
    }
    fill_rect_alpha(buf, vw, vh, SnipRect::new(rc.left, rc.top, rc.right, rc.top + thickness), bgra);
    fill_rect_alpha(buf, vw, vh, SnipRect::new(rc.left, rc.bottom - thickness, rc.right, rc.bottom), bgra);
    fill_rect_alpha(buf, vw, vh, SnipRect::new(rc.left, rc.top, rc.left + thickness, rc.bottom), bgra);
    fill_rect_alpha(buf, vw, vh, SnipRect::new(rc.right - thickness, rc.top, rc.right, rc.bottom), bgra);
}

/// Normalize drag start/end points into a clamped screen rectangle; returns `None` if smaller than `MIN_SNIP_EXTENT`.
pub fn normalize_selection_rect(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    vw: i32,
    vh: i32,
) -> Option<SnipRect> {
    if vw <= 0 || vh <= 0 {
        return None;
    }
    let left = x0.min(x1).clamp(0, vw);
    let right = x0.max(x1).clamp(0, vw);
    let top = y0.min(y1).clamp(0, vh);
    let bottom = y0.max(y1).clamp(0, vh);
    if right - left < MIN_SNIP_EXTENT || bottom - top < MIN_SNIP_EXTENT {
        return None;
    }
    Some(SnipRect::new(left, top, right, bottom))
}

/// Crop a top-down 32-bpp BGRA buffer to `rc`, guaranteeing `0xFF` alpha on every pixel.
pub fn crop_bgra_top_down(src: &[u8], src_w: i32, src_h: i32, rc: SnipRect) -> Option<(u32, u32, Vec<u8>)> {
    if src_w <= 0 || src_h <= 0 {
        return None;
    }
    let l = rc.left.clamp(0, src_w);
    let t = rc.top.clamp(0, src_h);
    let r = rc.right.clamp(0, src_w);
    let b = rc.bottom.clamp(0, src_h);
    let w = (r - l) as usize;
    let h = (b - t) as usize;
    if w == 0 || h == 0 {
        return None;
    }
    let src_stride = (src_w as usize) * 4;
    if src.len() < src_stride * (src_h as usize) {
        return None;
    }
    let mut out = vec![0u8; w * h * 4];
    let dst_stride = w * 4;
    let x_off = (l as usize) * 4;
    for row in 0..h {
        let s_off = ((t as usize) + row) * src_stride + x_off;
        let d_off = row * dst_stride;
        out[d_off..d_off + dst_stride].copy_from_slice(&src[s_off..s_off + dst_stride]);
        for px in out[d_off..d_off + dst_stride].chunks_exact_mut(4) {
            px[3] = 0xFF;
        }
    }
    Some((w as u32, h as u32, out))
}

/// Encode top-down 32-bpp BGRA pixels into a standard RGBA PNG byte buffer.
pub fn encode_bgra_to_png(width: u32, height: u32, bgra: &[u8]) -> Result<Vec<u8>, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "kích thước ảnh không hợp lệ".to_string())?;
    if width == 0 || height == 0 || bgra.len() < expected {
        return Err("dữ liệu ảnh trống hoặc sai kích thước".to_string());
    }
    let mut rgba = Vec::with_capacity(expected);
    for px in bgra[..expected].chunks_exact(4) {
        rgba.push(px[2]); // R
        rgba.push(px[1]); // G
        rgba.push(px[0]); // B
        rgba.push(0xFF);  // A
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

fn save_png_to_path(path: &Path, width: u32, height: u32, bgra: &[u8]) -> Result<(), String> {
    let bytes = encode_bgra_to_png(width, height, bgra)?;
    let file = File::create(path).map_err(|e| e.to_string())?;
    let mut writer = BufWriter::new(file);
    std::io::Write::write_all(&mut writer, &bytes).map_err(|e| e.to_string())
}

fn default_snip_filename() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("UltiKey_Snip_{secs}.png")
}

fn capture_virtual_desktop() -> Result<(i32, i32, i32, i32, Vec<u8>), String> {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return Err("không đọc được kích thước màn hình ảo".to_string());
        }

        let screen_dc = GetDC(None);
        if screen_dc.0.is_null() {
            return Err("GetDC(screen) thất bại".to_string());
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.0.is_null() {
            ReleaseDC(None, screen_dc);
            return Err("CreateCompatibleDC thất bại".to_string());
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: vw,
                biHeight: -vh, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
            return Err("CreateDIBSection thất bại".to_string());
        };
        let old = SelectObject(mem_dc, HGDIOBJ(hbmp.0));
        // On Windows 10/11 DWM, SRCCOPY already includes composed layered windows without
        // triggering CAPTUREBLT's synchronous 150-400ms DWM recomposition stall.
        let blt_ok = BitBlt(mem_dc, 0, 0, vw, vh, Some(screen_dc), vx, vy, SRCCOPY);

        let total = (vw as usize) * (vh as usize) * 4;
        let pixels = if blt_ok.is_ok() && !bits.is_null() {
            let slice = std::slice::from_raw_parts(bits as *const u8, total);
            let mut v = slice.to_vec();
            for px in v.chunks_exact_mut(4) {
                px[3] = 0xFF;
            }
            v
        } else {
            Vec::new()
        };

        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);

        if blt_ok.is_err() {
            return Err("BitBlt chụp màn hình thất bại".to_string());
        }
        Ok((vx, vy, vw, vh, pixels))
    }
}

fn snapshot_visible_windows(vx: i32, vy: i32, vw: i32, vh: i32) -> Vec<SnipRect> {
    struct Ctx {
        vx: i32,
        vy: i32,
        vw: i32,
        vh: i32,
        out: Vec<SnipRect>,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() || unsafe { IsIconic(hwnd) }.as_bool() {
            return BOOL(1);
        }
        let ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        if (ex & WS_EX_TOOLWINDOW.0) != 0 {
            return BOOL(1);
        }
        let mut cls_buf = [0u16; 48];
        let cls_len = unsafe { GetClassNameW(hwnd, &mut cls_buf) } as usize;
        if cls_len > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..cls_len]);
            if cls.eq_ignore_ascii_case("Progman") || cls.eq_ignore_ascii_case("WorkerW") {
                return BOOL(1);
            }
        }
        let mut cloaked: u32 = 0;
        let _ = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
        };
        if cloaked != 0 {
            return BOOL(1);
        }

        let mut rc = RECT::default();
        let got_dwm = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut rc as *mut RECT as *mut std::ffi::c_void,
                std::mem::size_of::<RECT>() as u32,
            )
        }
        .is_ok();
        if !got_dwm && unsafe { GetWindowRect(hwnd, &mut rc) }.is_err() {
            return BOOL(1);
        }
        let left = (rc.left - ctx.vx).clamp(0, ctx.vw);
        let top = (rc.top - ctx.vy).clamp(0, ctx.vh);
        let right = (rc.right - ctx.vx).clamp(0, ctx.vw);
        let bottom = (rc.bottom - ctx.vy).clamp(0, ctx.vh);
        if right - left >= 24 && bottom - top >= 24 {
            ctx.out.push(SnipRect::new(left, top, right, bottom));
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        vx,
        vy,
        vw,
        vh,
        out: Vec::with_capacity(32),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

fn active_monitor_local_rect_and_dpi(vx: i32, vy: i32, vw: i32, vh: i32) -> (SnipRect, f32) {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut dpi_x = 96u32;
            let mut dpi_y = 96u32;
            let scale = if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y)
                .is_ok()
                && dpi_x >= 96
            {
                (dpi_x as f32 / 96.0).clamp(1.0, 2.5)
            } else {
                1.0
            };
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let r = mi.rcMonitor;
                let left = (r.left - vx).clamp(0, vw);
                let top = (r.top - vy).clamp(0, vh);
                let right = (r.right - vx).clamp(0, vw);
                let bottom = (r.bottom - vy).clamp(0, vh);
                if right > left && bottom > top {
                    return (SnipRect::new(left, top, right, bottom), scale);
                }
            }
            return (SnipRect::new(0, 0, vw, vh), scale);
        }
    }
    (SnipRect::new(0, 0, vw, vh), 1.0)
}

fn create_ui_font(height: i32, weight: i32) -> HGDIOBJ {
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    unsafe {
        let hf = CreateFontW(
            height,
            0,
            0,
            0,
            weight,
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
        HGDIOBJ(hf.0)
    }
}

fn lparam_xy(lp: LPARAM) -> (i32, i32) {
    let x = (lp.0 & 0xFFFF) as i16 as i32;
    let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

fn is_shift_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 }
}

unsafe extern "system" fn snip_overlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_SETCURSOR => {
            let over_toolbar = ACTIVE_SESSION.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .is_some_and(|s| !s.dragging && s.hover_btn.is_some())
            });
            let cursor_id = if over_toolbar { IDC_HAND } else { IDC_CROSS };
            unsafe {
                if let Ok(hc) = LoadCursorW(None, cursor_id) {
                    let _ = SetCursor(Some(hc));
                }
            }
            LRESULT(1)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            ACTIVE_SESSION.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    s.render_frame();
                    let pr = ps.rcPaint;
                    let rw = (pr.right - pr.left).clamp(0, s.vw);
                    let rh = (pr.bottom - pr.top).clamp(0, s.vh);
                    if rw > 0 && rh > 0 {
                        unsafe {
                            let _ = BitBlt(
                                hdc,
                                pr.left,
                                pr.top,
                                rw,
                                rh,
                                Some(s.frame_dc),
                                pr.left,
                                pr.top,
                                SRCCOPY,
                            );
                        }
                    }
                }
            });
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_xy(lparam);
            ACTIVE_SESSION.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    if s.dragging {
                        if s.drag_cur != (x, y) {
                            s.drag_cur = (x, y);
                            s.invalidate_delta(hwnd, false);
                        }
                    } else {
                        let btn = s.toolbar.hit_test(x, y);
                        let mut tb_changed = false;
                        let mut sel_changed = false;
                        if btn != s.hover_btn {
                            s.hover_btn = btn;
                            tb_changed = true;
                        }
                        if s.mode == SnipMode::Window {
                            let next_win = if s.toolbar.bar.contains(x, y) {
                                None
                            } else {
                                s.windows.iter().copied().find(|r| r.contains(x, y))
                            };
                            if next_win != s.hover_win {
                                s.hover_win = next_win;
                                sel_changed = true;
                            }
                        }
                        if tb_changed || sel_changed {
                            s.invalidate_delta(hwnd, tb_changed);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            let mut should_close = false;
            let mut start_capture = false;
            ACTIVE_SESSION.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    if let Some(btn) = s.toolbar.hit_test(x, y) {
                        match btn {
                            ToolbarBtn::RectMode => {
                                s.mode = SnipMode::Rect;
                                s.hover_win = None;
                                s.invalidate_delta(hwnd, true);
                            }
                            ToolbarBtn::WindowMode => {
                                s.mode = SnipMode::Window;
                                s.invalidate_delta(hwnd, true);
                            }
                            ToolbarBtn::Fullscreen => {
                                s.chosen_rect = Some(s.active_mon);
                                s.chosen_save_png = s.save_png || is_shift_down();
                                should_close = true;
                            }
                            ToolbarBtn::ToggleSavePng => {
                                s.save_png = !s.save_png;
                                s.invalidate_delta(hwnd, true);
                            }
                            ToolbarBtn::Cancel => {
                                should_close = true;
                            }
                        }
                        return;
                    }
                    if s.toolbar.bar.contains(x, y) {
                        return;
                    }
                    match s.mode {
                        SnipMode::Rect => {
                            s.dragging = true;
                            s.drag_start = (x, y);
                            s.drag_cur = (x, y);
                            start_capture = true;
                            s.invalidate_delta(hwnd, true);
                        }
                        SnipMode::Window => {
                            let target = s
                                .windows
                                .iter()
                                .copied()
                                .find(|r| r.contains(x, y))
                                .unwrap_or(s.active_mon);
                            s.chosen_rect = Some(target);
                            s.chosen_save_png = s.save_png || is_shift_down();
                            should_close = true;
                        }
                    }
                }
            });
            if start_capture {
                unsafe {
                    let _ = SetCapture(hwnd);
                }
            }
            if should_close {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            let mut should_close = false;
            let mut was_dragging = false;
            ACTIVE_SESSION.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut()
                    && s.dragging
                {
                    was_dragging = true;
                    s.dragging = false;
                    s.drag_cur = (x, y);
                    if let Some(rc) = normalize_selection_rect(
                        s.drag_start.0,
                        s.drag_start.1,
                        x,
                        y,
                        s.vw,
                        s.vh,
                    ) {
                        s.chosen_rect = Some(rc);
                        s.chosen_save_png = s.save_png || is_shift_down();
                        should_close = true;
                    } else {
                        s.invalidate_delta(hwnd, true);
                    }
                }
            });
            if was_dragging {
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            if should_close {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            unsafe {
                let _ = ReleaseCapture();
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_APP_SNIP_KEY => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                unsafe {
                    let _ = ReleaseCapture();
                    let _ = DestroyWindow(hwnd);
                }
                return LRESULT(0);
            }
            if vk == VK_RETURN.0 || vk == VK_SPACE.0 {
                ACTIVE_SESSION.with(|cell| {
                    if let Some(s) = cell.borrow_mut().as_mut() {
                        s.chosen_rect = Some(s.active_mon);
                        s.chosen_save_png = s.save_png || is_shift_down();
                    }
                });
                unsafe {
                    let _ = ReleaseCapture();
                    let _ = DestroyWindow(hwnd);
                }
                return LRESULT(0);
            }
            let mut close = false;
            ACTIVE_SESSION.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut()
                    && !s.dragging
                {
                    match vk {
                        0x31 => {
                            s.mode = SnipMode::Rect;
                            s.hover_win = None;
                            s.invalidate_delta(hwnd, true);
                        }
                        0x32 => {
                            s.mode = SnipMode::Window;
                            s.invalidate_delta(hwnd, true);
                        }
                        0x33 => {
                            s.chosen_rect = Some(s.active_mon);
                            s.chosen_save_png = s.save_png || is_shift_down();
                            close = true;
                        }
                        _ => {}
                    }
                }
            });
            if close {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            SNIP_HWND.store(0, Ordering::SeqCst);
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn run_snip_session_blocking() -> SnipOutcome {
    let (vx, vy, vw, vh, orig_bgra) = match capture_virtual_desktop() {
        Ok(v) => v,
        Err(e) => return SnipOutcome::Failed(e),
    };

    // Cool-neutral dim backdrop (~55% brightness) built in one tight pass
    let mut dim_bgra = Vec::with_capacity(orig_bgra.len());
    for px in orig_bgra.chunks_exact(4) {
        dim_bgra.push(((px[0] as u32 * 142) >> 8) as u8);
        dim_bgra.push(((px[1] as u32 * 140) >> 8) as u8);
        dim_bgra.push(((px[2] as u32 * 138) >> 8) as u8);
        dim_bgra.push(0xFF);
    }

    let (active_mon, dpi_scale) = active_monitor_local_rect_and_dpi(vx, vy, vw, vh);
    let toolbar = ToolbarLayout::for_monitor(active_mon, dpi_scale);
    let windows = snapshot_visible_windows(vx, vy, vw, vh);

    let (frame_dc, frame_bmp, frame_old_bmp, frame_bits) = unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: vw,
                biHeight: -vh,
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
            ReleaseDC(None, screen_dc);
            return SnipOutcome::Failed("CreateDIBSection(frame) thất bại".to_string());
        };
        let old = SelectObject(mem_dc, HGDIOBJ(bmp.0));
        ReleaseDC(None, screen_dc);
        (mem_dc, bmp, old, bits as *mut u8)
    };

    // Initialize the DIB backing store from `dim_bgra` ONCE and pre-bake the static frosted
    // toolbar card (shadow + local blur + glass tint + track + divider) into a tiny patch buffer.
    let s = toolbar.scale;
    let shadow_spread = (12.0 * s).round() as i32;
    let shadow_off_y = (4.0 * s).round() as i32;
    let toolbar_patch_rc = SnipRect::new(
        (toolbar.bar.left - shadow_spread).clamp(0, vw),
        (toolbar.bar.top - shadow_spread).clamp(0, vh),
        (toolbar.bar.right + shadow_spread).clamp(0, vw),
        (toolbar.bar.bottom + shadow_off_y + shadow_spread).clamp(0, vh),
    );
    let toolbar_patch_bg = unsafe {
        let dst = std::slice::from_raw_parts_mut(frame_bits, dim_bgra.len());
        dst.copy_from_slice(&dim_bgra);

        let bar = toolbar.bar;
        let bar_r = 6.0 * s;
        let seg_r = 4.0 * s;
        let blur_rad = (8.0 * s).round().clamp(4.0, 14.0) as usize;
        draw_soft_shadow(dst, vw, vh, bar, bar_r, shadow_off_y, shadow_spread, 44);
        blur_backdrop_region(dst, vw, vh, bar, blur_rad);
        fill_rounded_rect_aa(dst, vw, vh, bar, bar_r, COL_GLASS_TINT);
        fill_rect_alpha(
            dst,
            vw,
            vh,
            SnipRect::new(
                bar.left + (bar_r as i32),
                bar.top + 1,
                bar.right - (bar_r as i32),
                bar.top + 2,
            ),
            [255, 255, 255, 160],
        );
        stroke_rounded_rect_aa(dst, vw, vh, bar, bar_r, COL_BORDER);
        fill_rounded_rect_aa(dst, vw, vh, toolbar.seg_track, seg_r, COL_TRACK_BG);
        stroke_rounded_rect_aa(
            dst,
            vw,
            vh,
            toolbar.seg_track,
            seg_r,
            [212, 206, 200, 180],
        );
        fill_rect_alpha(
            dst,
            vw,
            vh,
            SnipRect::new(
                toolbar.div_x,
                toolbar.seg_track.top + (4.0 * s).round() as i32,
                toolbar.div_x + 1,
                toolbar.seg_track.bottom - (4.0 * s).round() as i32,
            ),
            COL_DIVIDER,
        );

        let pw = (toolbar_patch_rc.width() as usize) * 4;
        let ph = toolbar_patch_rc.height() as usize;
        let stride = (vw as usize) * 4;
        let x_off = (toolbar_patch_rc.left as usize) * 4;
        let mut patch = vec![0u8; pw * ph];
        for row in 0..ph {
            let s_off = ((toolbar_patch_rc.top as usize) + row) * stride + x_off;
            let d_off = row * pw;
            patch[d_off..d_off + pw].copy_from_slice(&dst[s_off..s_off + pw]);
        }
        // Reset patch area back to clean dim_bgra so frame 0 renders identically via `render_frame`
        SnipSession::restore_dim_rect(dst, &dim_bgra, vw, toolbar_patch_rc);
        patch
    };

    let ui_font_h = -((13.5 * dpi_scale).round() as i32);
    let badge_font_h = -((12.5 * dpi_scale).round() as i32);

    let mut session = SnipSession {
        vw,
        vh,
        dpi_scale,
        orig_bgra,
        dim_bgra,
        toolbar_patch_rc,
        toolbar_patch_bg,
        frame_dc,
        frame_bmp,
        frame_old_bmp,
        frame_bits,
        font_ui: create_ui_font(ui_font_h, FW_SEMIBOLD.0 as i32),
        font_badge: create_ui_font(badge_font_h, FW_BOLD.0 as i32),
        active_mon,
        toolbar,
        windows,
        mode: SnipMode::Rect,
        save_png: false,
        dragging: false,
        drag_start: (0, 0),
        drag_cur: (0, 0),
        hover_btn: None,
        hover_win: None,
        prev_sel_dirty: None,
        prev_toolbar_drawn: false,
        needs_render: true,
        chosen_rect: None,
        chosen_save_png: false,
    };
    // Pre-render frame 0 before CreateWindowExW so the very first WM_PAINT is a single pure BitBlt.
    session.render_frame();

    ACTIVE_SESSION.with(|cell| *cell.borrow_mut() = Some(session));

    unsafe {
        let Ok(hmod) = GetModuleHandleW(None) else {
            ACTIVE_SESSION.with(|cell| *cell.borrow_mut() = None);
            return SnipOutcome::Failed("GetModuleHandleW thất bại".to_string());
        };
        let hinst: HINSTANCE = hmod.into();
        let cls_w: Vec<u16> = SNIP_OVERLAY_CLASS
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(snip_overlay_wndproc),
            hInstance: hinst,
            lpszClassName: PCWSTR(cls_w.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR::null(),
            WS_POPUP | WS_VISIBLE,
            vx,
            vy,
            vw,
            vh,
            None,
            None,
            Some(hinst),
            None,
        ) else {
            ACTIVE_SESSION.with(|cell| *cell.borrow_mut() = None);
            return SnipOutcome::Failed("CreateWindowExW(SnipOverlay) thất bại".to_string());
        };

        SNIP_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

        // Reliably acquire foreground & keyboard focus. Only AttachThreadInput when foreground
        // belongs to ANOTHER process (never attach to UltiKey's own GUI thread).
        let prev_fg = GetForegroundWindow();
        let mut fg_pid = 0u32;
        let fg_tid = if !prev_fg.0.is_null() {
            GetWindowThreadProcessId(prev_fg, Some(&mut fg_pid))
        } else {
            0
        };
        let cur_tid = GetCurrentThreadId();
        let same_process = fg_pid == GetCurrentProcessId();
        let attached = !same_process
            && fg_tid != 0
            && fg_tid != cur_tid
            && AttachThreadInput(cur_tid, fg_tid, true).as_bool();

        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), vx, vy, vw, vh, SWP_SHOWWINDOW);
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
        let _ = InvalidateRect(Some(hwnd), None, false);

        let mut msg = MSG::default();
        while windows::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        SNIP_HWND.store(0, Ordering::SeqCst);
    }

    let finished = ACTIVE_SESSION.with(|cell| cell.borrow_mut().take());
    let Some(s) = finished else {
        return SnipOutcome::Cancelled;
    };
    let Some(rect) = s.chosen_rect else {
        return SnipOutcome::Cancelled;
    };
    let Some((w, h, cropped)) = crop_bgra_top_down(&s.orig_bgra, s.vw, s.vh, rect) else {
        return SnipOutcome::Failed("Vùng chụp không hợp lệ".to_string());
    };
    if !clipboard::set_clipboard_image_bgra(w, h, &cropped) {
        return SnipOutcome::Failed("Không ghi được ảnh vào Clipboard".to_string());
    }

    if s.chosen_save_png {
        let default_name = default_snip_filename();
        if let Some(path) = file_dialog::pick_save_file(
            "Lưu ảnh chụp màn hình (PNG)",
            &default_name,
            "png",
            None,
            &[("PNG Image (*.png)", "*.png")],
        ) {
            if let Err(e) = save_png_to_path(&path, w, h, &cropped) {
                return SnipOutcome::Failed(format!("Đã copy Clipboard, nhưng lỗi lưu PNG: {e}"));
            }
            return SnipOutcome::SavedAndCopied {
                width: w,
                height: h,
                path: path.display().to_string(),
            };
        }
    }

    SnipOutcome::Copied {
        width: w,
        height: h,
    }
}

/// Launch the interactive Win+Shift+S-style screen snipping overlay on a dedicated background
/// thread (non-blocking for tray and GUI threads; ignores overlapping triggers while active).
pub fn spawn_snip_overlay<F>(on_done: F) -> bool
where
    F: FnOnce(SnipOutcome) + Send + 'static,
{
    if SNIP_ACTIVE
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return false;
    }
    let spawned = thread::Builder::new()
        .name("ultikey-snip".to_string())
        .spawn(move || {
            let outcome = std::panic::catch_unwind(run_snip_session_blocking).unwrap_or_else(|_| {
                log_line(LogLevel::Error, "ultikey-gui", None, "Panic inside snip overlay");
                SnipOutcome::Failed("Lỗi nội bộ khi chụp màn hình".to_string())
            });
            SNIP_HWND.store(0, Ordering::SeqCst);
            SNIP_ACTIVE.store(false, Ordering::SeqCst);
            on_done(outcome);
        });
    if spawned.is_err() {
        SNIP_ACTIVE.store(false, Ordering::SeqCst);
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snip_control_vk_matches_exact_overlay_keys() {
        assert!(is_snip_control_vk(VK_ESCAPE.0));
        assert!(is_snip_control_vk(VK_RETURN.0));
        assert!(is_snip_control_vk(VK_SPACE.0));
        assert!(is_snip_control_vk(0x31));
        assert!(is_snip_control_vk(0x32));
        assert!(is_snip_control_vk(0x33));
        assert!(!is_snip_control_vk(0x34));
        assert!(!is_snip_control_vk(b'A' as u16));
        assert!(!is_snip_control_vk(VK_SHIFT.0));
    }

    #[test]
    fn normalize_selection_rect_handles_all_drag_directions_and_clamping() {
        assert_eq!(
            normalize_selection_rect(200, 150, 50, 20, 1920, 1080),
            Some(SnipRect::new(50, 20, 200, 150))
        );
        assert_eq!(
            normalize_selection_rect(-20, -10, 2500, 1200, 1920, 1080),
            Some(SnipRect::new(0, 0, 1920, 1080))
        );
        // Tiny accidental clicks (< 3px) must be ignored
        assert_eq!(normalize_selection_rect(100, 100, 101, 102, 1920, 1080), None);
    }

    #[test]
    fn crop_and_png_encode_preserve_exact_pixels_and_opaque_alpha() {
        // 4x3 test image with distinct BGRA pixels (including alpha=0 to verify forced 0xFF)
        let mut src = vec![0u8; 4 * 3 * 4];
        for y in 0..3 {
            for x in 0..4 {
                let off = (y * 4 + x) * 4;
                src[off] = (x * 40) as u8;     // B
                src[off + 1] = (y * 60) as u8; // G
                src[off + 2] = 200;            // R
                src[off + 3] = 0;              // A (must be normalized to 255)
            }
        }
        let (w, h, cropped) =
            crop_bgra_top_down(&src, 4, 3, SnipRect::new(1, 1, 3, 3)).expect("valid crop");
        assert_eq!((w, h), (2, 2));
        // Top-left of crop is (1,1): B=40, G=60, R=200, A=255
        assert_eq!(&cropped[0..4], &[40, 60, 200, 255]);
        // Bottom-right of crop is (2,2): B=80, G=120, R=200, A=255
        assert_eq!(&cropped[12..16], &[80, 120, 200, 255]);

        let png_bytes = encode_bgra_to_png(w, h, &cropped).expect("PNG encode");
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let decoder = png::Decoder::new(std::io::Cursor::new(&png_bytes));
        let mut reader = decoder.read_info().expect("PNG decode");
        assert_eq!(reader.info().width, 2);
        assert_eq!(reader.info().height, 2);
        let mut decoded = vec![0u8; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut decoded).expect("PNG frame");
        assert_eq!(&decoded[0..4], &[200, 60, 40, 255]); // RGBA!
        assert_eq!(&decoded[info.buffer_size() - 4..info.buffer_size()], &[200, 120, 80, 255]);
    }

    #[test]
    fn toolbar_layout_centers_on_monitor_and_hits_all_buttons() {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let layout = ToolbarLayout::for_monitor(SnipRect::new(0, 0, 1920, 1080), scale);
            assert!(layout.bar.left > 400 && layout.bar.right < 1520);
            for &(btn, rc, _) in &layout.buttons {
                assert_eq!(
                    layout.hit_test((rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2),
                    Some(btn)
                );
            }
            assert_eq!(layout.hit_test(0, 0), None);
        }
    }
}
