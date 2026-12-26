// Rust | crates/ultikey-gui/src/tray_flyout.rs | Modern Windows 11-style monochrome tray flyout card (SDF AA + ClearType)

use crate::clipboard;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use ultikey_core::config::AppConfig;
use ultikey_core::converter::{tcvn3_to_unicode, vni_windows_to_unicode};
use ultikey_core::{InputMethod, ToneStyle};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BeginPaint,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FF_SWISS, FW_BOLD,
    FW_NORMAL, FW_SEMIBOLD, GetDC, GetDeviceCaps, GetMonitorInfoW, HGDIOBJ, LOGPIXELSX,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    ReleaseDC, ScreenToClient, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, HWND_TOPMOST, IDC_ARROW,
    IDC_HAND, IsWindowVisible, LoadCursorW, PostMessageW, RegisterClassW, SW_HIDE, SW_SHOW,
    SWP_SHOWWINDOW, SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WNDCLASSW, WS_CLIPSIBLINGS, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_core::PCWSTR;

const FLYOUT_CLASS: &str = "UltiKeyModernTrayFlyoutClass";
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
const WM_APP_FLYOUT_REPAINT: u32 = WM_APP + 11;
const LOGICAL_W: f32 = 304.0;
const LOGICAL_H: f32 = 468.0;
const SHADOW_PAD: f32 = 8.0;
const CARD_RADIUS: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyoutNavTarget {
    General,
    Macros,
    Tools,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlyoutEvent {
    ConfigChanged,
    StatusNote(&'static str),
    OpenTab(FlyoutNavTarget),
    ExitApp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitId {
    InfoBtn,
    MethodTelex,
    MethodSimpleTelex,
    MethodVni,
    ToneModern,
    ToneClassic,
    TileEnglish,
    TileQuickTelex,
    TileSmartApps,
    ActTcvn3,
    ActVniConv,
    ActMacros,
    ActLogs,
    DockSettings,
    DockDoctor,
    DockExit,
}

#[derive(Clone, Copy)]
struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl RectF {
    const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    fn right(&self) -> f32 {
        self.x + self.w
    }

    fn bottom(&self) -> f32 {
        self.y + self.h
    }

    fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }

    fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
}

struct Layout {
    info_btn: RectF,
    method_telex: RectF,
    method_simple_telex: RectF,
    method_vni: RectF,
    tone_modern: RectF,
    tone_classic: RectF,
    tile_english: RectF,
    tile_quick_telex: RectF,
    tile_smart_apps: RectF,
    act_tcvn3: RectF,
    act_vni_conv: RectF,
    act_macros: RectF,
    act_logs: RectF,
    dock_settings: RectF,
    dock_doctor: RectF,
    dock_exit: RectF,
}

impl Layout {
    fn compute() -> Self {
        let pad = 14.0;
        let inner_w = LOGICAL_W - pad * 2.0; // 276

        let tile_gap = 8.0;
        let tile_w = (inner_w - tile_gap * 2.0) / 3.0; // 86.67
        let tile_y = 204.0;
        let tile_h = 62.0;

        let act_y = 282.0;
        let act_h = 31.0;

        let dock_gap = 6.0;
        let dock_w = (inner_w - dock_gap * 2.0) / 3.0;
        let dock_y = 414.0;
        let dock_h = 44.0;

        Self {
            info_btn: RectF::new(LOGICAL_W - pad - 22.0, 14.0, 22.0, 22.0),
            method_telex: RectF::new(pad, 108.0, 74.0, 28.0),
            method_simple_telex: RectF::new(pad + 80.0, 108.0, 114.0, 28.0),
            method_vni: RectF::new(pad + 200.0, 108.0, 76.0, 28.0),
            tone_modern: RectF::new(pad, 162.0, 96.0, 28.0),
            tone_classic: RectF::new(pad + 104.0, 162.0, 92.0, 28.0),
            tile_english: RectF::new(pad, tile_y, tile_w, tile_h),
            tile_quick_telex: RectF::new(pad + tile_w + tile_gap, tile_y, tile_w, tile_h),
            tile_smart_apps: RectF::new(pad + (tile_w + tile_gap) * 2.0, tile_y, tile_w, tile_h),
            act_tcvn3: RectF::new(pad - 4.0, act_y, inner_w + 8.0, act_h),
            act_vni_conv: RectF::new(pad - 4.0, act_y + act_h, inner_w + 8.0, act_h),
            act_macros: RectF::new(pad - 4.0, act_y + act_h * 2.0, inner_w + 8.0, act_h),
            act_logs: RectF::new(pad - 4.0, act_y + act_h * 3.0, inner_w + 8.0, act_h),
            dock_settings: RectF::new(pad, dock_y, dock_w, dock_h),
            dock_doctor: RectF::new(pad + dock_w + dock_gap, dock_y, dock_w, dock_h),
            dock_exit: RectF::new(pad + (dock_w + dock_gap) * 2.0, dock_y, dock_w, dock_h),
        }
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<HitId> {
        let pairs = [
            (self.info_btn, HitId::InfoBtn),
            (self.method_telex, HitId::MethodTelex),
            (self.method_simple_telex, HitId::MethodSimpleTelex),
            (self.method_vni, HitId::MethodVni),
            (self.tone_modern, HitId::ToneModern),
            (self.tone_classic, HitId::ToneClassic),
            (self.tile_english, HitId::TileEnglish),
            (self.tile_quick_telex, HitId::TileQuickTelex),
            (self.tile_smart_apps, HitId::TileSmartApps),
            (self.act_tcvn3, HitId::ActTcvn3),
            (self.act_vni_conv, HitId::ActVniConv),
            (self.act_macros, HitId::ActMacros),
            (self.act_logs, HitId::ActLogs),
            (self.dock_settings, HitId::DockSettings),
            (self.dock_doctor, HitId::DockDoctor),
            (self.dock_exit, HitId::DockExit),
        ];
        for (r, id) in pairs {
            if r.contains(x, y) {
                return Some(id);
            }
        }
        None
    }
}

type EventCallback = Arc<dyn Fn(FlyoutEvent) + Send + Sync>;

struct FlyoutState {
    hwnd: HWND,
    dpi_scale: f32,
    hover: Option<HitId>,
    tracking_mouse: bool,
    last_hidden_at: Option<Instant>,
    toast: Option<(String, bool)>,
    cfg_path: PathBuf,
    cfg_mtime: Option<SystemTime>,
    shared_cfg: Arc<Mutex<AppConfig>>,
    on_event: EventCallback,
}

unsafe impl Send for FlyoutState {}

static FLYOUT: Mutex<Option<FlyoutState>> = Mutex::new(None);
static CLASS_REGISTERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn hotkey_badge_logical_width(label: &str) -> f32 {
    if label.len() >= 14 {
        104.0
    } else if label.len() >= 10 {
        88.0
    } else {
        66.0
    }
}

pub fn repaint_if_visible() {
    let hwnd = FLYOUT
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.hwnd));
    if let Some(h) = hwnd
        && !h.0.is_null()
        && unsafe { IsWindowVisible(h).as_bool() }
    {
        unsafe {
            let _ = PostMessageW(Some(h), WM_APP_FLYOUT_REPAINT, WPARAM(0), LPARAM(0));
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn monitor_dpi_scale(anchor: POINT) -> f32 {
    unsafe {
        let hmon = MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST);
        let mut dpi_x = 0u32;
        let mut dpi_y = 0u32;
        if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() && dpi_x >= 96
        {
            return (dpi_x as f32 / 96.0).clamp(1.0, 2.5);
        }
        let hdc = GetDC(None);
        let dpi = if !hdc.0.is_null() {
            let d = GetDeviceCaps(Some(hdc), LOGPIXELSX);
            let _ = ReleaseDC(None, hdc);
            d
        } else {
            96
        };
        (dpi as f32 / 96.0).clamp(1.0, 2.5)
    }
}

fn sync_external_config(st: &mut FlyoutState) {
    let disk_mtime = fs::metadata(&st.cfg_path).and_then(|m| m.modified()).ok();
    if disk_mtime != st.cfg_mtime
        && let Ok(loaded) = AppConfig::load_strict(&st.cfg_path)
    {
        st.cfg_mtime = disk_mtime;
        if let Ok(mut cfg) = st.shared_cfg.lock() {
            *cfg = loaded;
        }
    }
}

pub fn toggle_or_show(
    anchor: POINT,
    shared_cfg: Arc<Mutex<AppConfig>>,
    cfg_path: PathBuf,
    on_event: impl Fn(FlyoutEvent) + Send + Sync + 'static,
) {
    // Check current visibility/debounce and release the lock BEFORE calling any Win32 API
    // (ShowWindow synchronously sends WM_ACTIVATE -> flyout_wndproc -> FLYOUT.lock()).
    let existing = FLYOUT.lock().ok().and_then(|g| {
        g.as_ref().map(|st| (st.hwnd, st.last_hidden_at))
    });
    if let Some((existing_hwnd, last_hidden)) = existing {
        if unsafe { IsWindowVisible(existing_hwnd).as_bool() } {
            if let Ok(mut g) = FLYOUT.lock()
                && let Some(st) = g.as_mut()
            {
                st.last_hidden_at = Some(Instant::now());
                st.hover = None;
                st.tracking_mouse = false;
            }
            unsafe {
                let _ = ShowWindow(existing_hwnd, SW_HIDE);
            }
            return;
        }
        if let Some(t) = last_hidden
            && t.elapsed() < Duration::from_millis(180)
        {
            return;
        }
    }

    let scale = monitor_dpi_scale(anchor);
    let card_w = (LOGICAL_W * scale).round() as i32;
    let card_h = (LOGICAL_H * scale).round() as i32;
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let win_w = card_w + pad_px * 2;
    let win_h = card_h + pad_px * 2;

    let hwnd = ensure_flyout_window(win_w, win_h, scale, shared_cfg, cfg_path, Arc::new(on_event));
    if hwnd.0.is_null() {
        return;
    }

    // Clamp visible card cleanly to monitor work area so the flyout sits right above the tray without clipping.
    let (card_x, card_y) = compute_clamped_pos(anchor, card_w, card_h, (8.0 * scale).round() as i32);
    let pos_x = card_x - pad_px;
    let pos_y = card_y - pad_px;

    if let Ok(mut guard) = FLYOUT.lock()
        && let Some(st) = guard.as_mut()
    {
        sync_external_config(st);
        st.dpi_scale = scale;
        st.hover = None;
        st.tracking_mouse = false;
        st.toast = None;
    }

    render_flyout(hwnd, Some(POINT { x: pos_x, y: pos_y }));

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            pos_x,
            pos_y,
            win_w,
            win_h,
            SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn hide_flyout() {
    let hwnd = FLYOUT.lock().ok().and_then(|mut g| {
        g.as_mut().map(|s| {
            s.hover = None;
            s.tracking_mouse = false;
            s.hwnd
        })
    });
    if let Some(h) = hwnd {
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}

pub fn destroy_flyout() {
    let hwnd = FLYOUT
        .lock()
        .ok()
        .and_then(|mut g| g.take().map(|s| s.hwnd));
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}

fn compute_clamped_pos(anchor: POINT, w: i32, h: i32, margin: i32) -> (i32, i32) {
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = unsafe {
        let hmon = MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            mi.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            }
        }
    };

    // Prefer aligning right edge near cursor (or bottom-right work corner) and sitting just above cursor/taskbar
    let mut x = anchor.x - w + 24;
    let mut y = anchor.y - h - 10;

    if x + w > work.right - margin {
        x = work.right - w - margin;
    }
    if x < work.left + margin {
        x = work.left + margin;
    }
    if y + h > work.bottom - margin {
        y = work.bottom - h - margin;
    }
    if y < work.top + margin {
        y = work.top + margin;
    }
    (x, y)
}

fn ensure_flyout_window(
    w: i32,
    h: i32,
    scale: f32,
    shared_cfg: Arc<Mutex<AppConfig>>,
    cfg_path: PathBuf,
    on_event: EventCallback,
) -> HWND {
    if let Ok(mut guard) = FLYOUT.lock()
        && let Some(st) = guard.as_mut()
    {
        st.shared_cfg = shared_cfg;
        st.cfg_path = cfg_path;
        st.on_event = on_event;
        return st.hwnd;
    }

    let cls_w = to_wide_null(FLYOUT_CLASS);
    let Ok(hmod) = (unsafe { GetModuleHandleW(None) }) else {
        return HWND::default();
    };
    let hinstance: HINSTANCE = hmod.into();

    if !CLASS_REGISTERED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(flyout_wndproc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(cls_w.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }
    }

    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR::null(),
            WS_POPUP | WS_CLIPSIBLINGS,
            0,
            0,
            w,
            h,
            None,
            None,
            Some(hinstance),
            None,
        )
    }) else {
        return HWND::default();
    };

    let cfg_mtime = fs::metadata(&cfg_path).and_then(|m| m.modified()).ok();
    if let Ok(mut guard) = FLYOUT.lock() {
        *guard = Some(FlyoutState {
            hwnd,
            dpi_scale: scale,
            hover: None,
            tracking_mouse: false,
            last_hidden_at: None,
            toast: None,
            cfg_path,
            cfg_mtime,
            shared_cfg,
            on_event,
        });
    }

    hwnd
}

// ============================================================================
// Pure-Rust Anti-Aliased SDF 2D Canvas on 32-bit BGRA DIBSection
// ============================================================================

struct Canvas<'a> {
    pixels: &'a mut [u32],
    w: i32,
    h: i32,
    scale: f32,
    ox: f32,
    oy: f32,
}

#[derive(Clone, Copy)]
struct Rgb(u8, u8, u8);

impl Rgb {
    fn colorref(self) -> COLORREF {
        COLORREF((self.0 as u32) | ((self.1 as u32) << 8) | ((self.2 as u32) << 16))
    }
}

impl<'a> Canvas<'a> {
    fn clear(&mut self, c: Rgb) {
        let v = 0xFF00_0000 | ((c.0 as u32) << 16) | ((c.1 as u32) << 8) | (c.2 as u32);
        self.pixels.fill(v);
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, c: Rgb, alpha: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || alpha <= 0.001 {
            return;
        }
        let idx = (y * self.w + x) as usize;
        let a = alpha.clamp(0.0, 1.0);
        if a >= 0.999 {
            self.pixels[idx] =
                0xFF00_0000 | ((c.0 as u32) << 16) | ((c.1 as u32) << 8) | (c.2 as u32);
            return;
        }
        let dst = self.pixels[idx];
        let dr = ((dst >> 16) & 0xFF) as f32;
        let dg = ((dst >> 8) & 0xFF) as f32;
        let db = (dst & 0xFF) as f32;
        let inv = 1.0 - a;
        let r = (c.0 as f32 * a + dr * inv).round() as u32;
        let g = (c.1 as f32 * a + dg * inv).round() as u32;
        let b = (c.2 as f32 * a + db * inv).round() as u32;
        self.pixels[idx] = 0xFF00_0000 | (r << 16) | (g << 8) | b;
    }

    /// Anti-aliased filled + optional stroked rounded rectangle using exact rounded-box SDF.
    fn round_rect(&mut self, r: RectF, radius: f32, fill: Option<Rgb>, stroke: Option<(Rgb, f32)>) {
        let s = self.scale;
        let x0 = (r.x + self.ox) * s;
        let y0 = (r.y + self.oy) * s;
        let x1 = (r.right() + self.ox) * s;
        let y1 = (r.bottom() + self.oy) * s;
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hw = (x1 - x0) * 0.5;
        let hh = (y1 - y0) * 0.5;
        let rad = (radius * s).min(hw).min(hh);
        let sw = stroke.map(|(_, w)| w * s).unwrap_or(0.0);

        let min_x = (x0 - 2.0).floor().max(0.0) as i32;
        let max_x = (x1 + 2.0).ceil().min((self.w - 1) as f32) as i32;
        let min_y = (y0 - 2.0).floor().max(0.0) as i32;
        let max_y = (y1 + 2.0).ceil().min((self.h - 1) as f32) as i32;

        for py in min_y..=max_y {
            let dy = (py as f32 + 0.5 - cy).abs() - (hh - rad);
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx).abs() - (hw - rad);
                let out_d = (dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - rad;
                let fill_cov = (0.5 - out_d).clamp(0.0, 1.0);
                if fill_cov <= 0.0 {
                    continue;
                }
                if let Some(fc) = fill {
                    self.blend_px(px, py, fc, fill_cov);
                }
                if let Some((sc, _)) = stroke {
                    // Inner stroke: from out_d = -sw to out_d = 0
                    let inner_cov = (0.5 - (out_d + sw)).clamp(0.0, 1.0);
                    let ring_cov = (fill_cov - inner_cov).clamp(0.0, 1.0);
                    if ring_cov > 0.0 {
                        self.blend_px(px, py, sc, ring_cov);
                    }
                }
            }
        }
    }

    fn circle(&mut self, cx_l: f32, cy_l: f32, r_l: f32, fill: Option<Rgb>, stroke: Option<(Rgb, f32)>) {
        let s = self.scale;
        let cx = (cx_l + self.ox) * s;
        let cy = (cy_l + self.oy) * s;
        let r = r_l * s;
        let sw = stroke.map(|(_, w)| w * s).unwrap_or(0.0);

        let min_x = (cx - r - 2.0).floor().max(0.0) as i32;
        let max_x = (cx + r + 2.0).ceil().min((self.w - 1) as f32) as i32;
        let min_y = (cy - r - 2.0).floor().max(0.0) as i32;
        let max_y = (cy + r + 2.0).ceil().min((self.h - 1) as f32) as i32;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let d = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                if let Some(fc) = fill {
                    self.blend_px(px, py, fc, cov);
                }
                if let Some((sc, _)) = stroke {
                    let inner = (0.5 - (d + sw)).clamp(0.0, 1.0);
                    let ring = (cov - inner).clamp(0.0, 1.0);
                    if ring > 0.0 {
                        self.blend_px(px, py, sc, ring);
                    }
                }
            }
        }
    }

    /// Anti-aliased line segment with rounded caps via capsule SDF.
    fn line(&mut self, x0_l: f32, y0_l: f32, x1_l: f32, y1_l: f32, width_l: f32, c: Rgb) {
        let s = self.scale;
        let x0 = (x0_l + self.ox) * s;
        let y0 = (y0_l + self.oy) * s;
        let x1 = (x1_l + self.ox) * s;
        let y1 = (y1_l + self.oy) * s;
        let hr = (width_l * s) * 0.5;

        let min_x = (x0.min(x1) - hr - 2.0).floor().max(0.0) as i32;
        let max_x = (x0.max(x1) + hr + 2.0).ceil().min((self.w - 1) as f32) as i32;
        let min_y = (y0.min(y1) - hr - 2.0).floor().max(0.0) as i32;
        let max_y = (y0.max(y1) + hr + 2.0).ceil().min((self.h - 1) as f32) as i32;

        let vx = x1 - x0;
        let vy = y1 - y0;
        let len2 = (vx * vx + vy * vy).max(1e-5);

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let wx = px as f32 + 0.5 - x0;
                let wy = py as f32 + 0.5 - y0;
                let t = ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0);
                let dist = (wx - vx * t).hypot(wy - vy * t) - hr;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(px, py, c, cov);
                }
            }
        }
    }

    fn hline(&mut self, x0_l: f32, x1_l: f32, y_l: f32, c: Rgb) {
        let s = self.scale;
        let y = ((y_l + self.oy) * s).round() as i32;
        let x0 = ((x0_l + self.ox) * s).round().max(0.0) as i32;
        let x1 = ((x1_l + self.ox) * s).round().min((self.w - 1) as f32) as i32;
        for x in x0..=x1 {
            self.blend_px(x, y, c, 1.0);
        }
    }

    /// Alpha-composite an unmultiplied RGBA image (exact physical pixels) onto the canvas.
    fn blit_rgba(&mut self, dst_x: i32, dst_y: i32, src_w: i32, src_h: i32, rgba: &[u8]) {
        for sy in 0..src_h {
            let py = dst_y + sy;
            if py < 0 || py >= self.h {
                continue;
            }
            for sx in 0..src_w {
                let px = dst_x + sx;
                if px < 0 || px >= self.w {
                    continue;
                }
                let off = ((sy * src_w + sx) * 4) as usize;
                if off + 3 >= rgba.len() {
                    continue;
                }
                let a = rgba[off + 3];
                if a == 0 {
                    continue;
                }
                self.blend_px(
                    px,
                    py,
                    Rgb(rgba[off], rgba[off + 1], rgba[off + 2]),
                    a as f32 / 255.0,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, w: f32, c: Rgb) {
        let steps = 16;
        let mut prev_x = cx + r * a0.cos();
        let mut prev_y = cy + r * a0.sin();
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let a = a0 + (a1 - a0) * t;
            let nx = cx + r * a.cos();
            let ny = cy + r * a.sin();
            self.line(prev_x, prev_y, nx, ny, w, c);
            prev_x = nx;
            prev_y = ny;
        }
    }
}

// Crisp geometric vector icons matching the monochrome style
fn icon_book(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    c.round_rect(RectF::new(cx - 6.0, cy - 7.0, 12.0, 14.0), 2.0, None, Some((col, 1.4)));
    c.line(cx - 2.5, cy - 3.0, cx + 3.0, cy - 3.0, 1.2, col);
    c.line(cx - 2.5, cy + 0.5, cx + 3.0, cy + 0.5, 1.2, col);
    c.line(cx - 2.5, cy + 3.8, cx + 1.5, cy + 3.8, 1.2, col);
}

fn icon_fast_keys(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    // Crisp rounded keycap with fast-forward double chevron (>>) for Quick Telex
    c.round_rect(RectF::new(cx - 7.5, cy - 5.8, 15.0, 11.6), 2.5, None, Some((col, 1.4)));
    // Left chevron '>'
    c.line(cx - 3.6, cy - 2.6, cx - 0.8, cy, 1.35, col);
    c.line(cx - 0.8, cy, cx - 3.6, cy + 2.6, 1.35, col);
    // Right chevron '>'
    c.line(cx + 0.6, cy - 2.6, cx + 3.4, cy, 1.35, col);
    c.line(cx + 3.4, cy, cx + 0.6, cy + 2.6, 1.35, col);
}

fn icon_apps(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    c.round_rect(RectF::new(cx - 7.0, cy - 5.5, 14.0, 11.0), 2.0, None, Some((col, 1.4)));
    c.line(cx - 6.0, cy - 1.5, cx + 6.0, cy - 1.5, 1.2, col);
    c.line(cx - 3.5, cy + 2.2, cx + 3.5, cy + 2.2, 1.2, col);
}

fn icon_convert(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    // Crisp horizontal swap arrows (→ on top, ← on bottom) — Lucide ArrowLeftRight style
    // Top right-pointing arrow
    let y1 = cy - 2.6;
    c.line(cx - 5.5, y1, cx + 5.2, y1, 1.3, col);
    c.line(cx + 2.6, y1 - 2.5, cx + 5.4, y1, 1.3, col);
    c.line(cx + 2.6, y1 + 2.5, cx + 5.4, y1, 1.3, col);
    // Bottom left-pointing arrow
    let y2 = cy + 2.8;
    c.line(cx + 5.5, y2, cx - 5.2, y2, 1.3, col);
    c.line(cx - 2.6, y2 - 2.5, cx - 5.4, y2, 1.3, col);
    c.line(cx - 2.6, y2 + 2.5, cx - 5.4, y2, 1.3, col);
}

fn icon_clipboard(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    c.round_rect(RectF::new(cx - 5.0, cy - 5.5, 10.0, 12.0), 1.8, None, Some((col, 1.3)));
    c.round_rect(RectF::new(cx - 2.5, cy - 7.2, 5.0, 2.6), 1.0, Some(col), None);
    c.line(cx - 2.4, cy - 0.5, cx + 2.4, cy - 0.5, 1.15, col);
    c.line(cx - 2.4, cy + 2.8, cx + 2.4, cy + 2.8, 1.15, col);
}

fn icon_macro(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    // Crisp "A" + spark dot representing quick expansion
    c.line(cx - 5.5, cy + 5.0, cx - 1.5, cy - 5.2, 1.4, col);
    c.line(cx - 1.5, cy - 5.2, cx + 2.5, cy + 5.0, 1.4, col);
    c.line(cx - 3.8, cy + 1.5, cx + 0.8, cy + 1.5, 1.25, col);
    c.line(cx + 4.0, cy - 4.5, cx + 4.0, cy - 0.5, 1.25, col);
    c.line(cx + 2.0, cy - 2.5, cx + 6.0, cy - 2.5, 1.25, col);
}

fn icon_logs(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    c.round_rect(RectF::new(cx - 5.8, cy - 6.0, 11.6, 12.0), 2.0, None, Some((col, 1.3)));
    c.line(cx - 3.0, cy - 2.5, cx + 3.0, cy - 2.5, 1.2, col);
    c.line(cx - 3.0, cy + 0.2, cx + 3.0, cy + 0.2, 1.2, col);
    c.line(cx - 3.0, cy + 2.9, cx + 1.2, cy + 2.9, 1.2, col);
}

fn icon_gear(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    c.circle(cx, cy, 4.2, None, Some((col, 1.4)));
    c.circle(cx, cy, 1.6, None, Some((col, 1.1)));
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        c.line(
            cx + 4.3 * a.cos(),
            cy + 4.3 * a.sin(),
            cx + 6.4 * a.cos(),
            cy + 6.4 * a.sin(),
            1.5,
            col,
        );
    }
}

fn icon_shield(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    c.line(cx, cy - 6.5, cx + 5.5, cy - 4.2, 1.4, col);
    c.line(cx + 5.5, cy - 4.2, cx + 4.8, cy + 1.5, 1.4, col);
    c.line(cx + 4.8, cy + 1.5, cx, cy + 6.5, 1.4, col);
    c.line(cx, cy + 6.5, cx - 4.8, cy + 1.5, 1.4, col);
    c.line(cx - 4.8, cy + 1.5, cx - 5.5, cy - 4.2, 1.4, col);
    c.line(cx - 5.5, cy - 4.2, cx, cy - 6.5, 1.4, col);
    c.line(cx - 2.2, cy + 0.2, cx - 0.4, cy + 2.2, 1.35, col);
    c.line(cx - 0.4, cy + 2.2, cx + 2.8, cy - 1.8, 1.35, col);
}

fn icon_power(c: &mut Canvas<'_>, cx: f32, cy: f32, col: Rgb) {
    c.line(cx, cy - 6.5, cx, cy - 0.8, 1.5, col);
    c.arc(cx, cy + 0.5, 5.2, -0.82, 3.96, 1.5, col);
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    hdc: windows::Win32::Graphics::Gdi::HDC,
    scale: f32,
    r: RectF,
    text: &str,
    size_px: f32,
    weight: i32,
    col: Rgb,
    flags: u32,
) {
    unsafe {
        let face = to_wide_null("Segoe UI");
        let font = CreateFontW(
            -(size_px * scale).round() as i32,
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
        let old = SelectObject(hdc, HGDIOBJ(font.0));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, col.colorref());
        let mut rc = RECT {
            left: ((r.x + SHADOW_PAD) * scale).round() as i32,
            top: ((r.y + SHADOW_PAD) * scale).round() as i32,
            right: ((r.right() + SHADOW_PAD) * scale).round() as i32,
            bottom: ((r.bottom() + SHADOW_PAD) * scale).round() as i32,
        };
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(
            hdc,
            &mut wide,
            &mut rc,
            windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(flags | DT_NOPREFIX.0),
        );
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
}

#[inline]
fn rounded_box_sdf(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, rad: f32) -> f32 {
    let dx = (px - cx).abs() - (hw - rad);
    let dy = (py - cy).abs() - (hh - rad);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - rad
}

fn render_flyout(hwnd: HWND, dst_pos: Option<POINT>) {
    let (scale, hover, toast, cfg) = {
        let Ok(guard) = FLYOUT.lock() else {
            return;
        };
        let Some(st) = guard.as_ref() else {
            return;
        };
        let cfg = st.shared_cfg.lock().map(|g| g.clone()).unwrap_or_default();
        (st.dpi_scale, st.hover, st.toast.clone(), cfg)
    };

    let card_w = (LOGICAL_W * scale).round() as i32;
    let card_h = (LOGICAL_H * scale).round() as i32;
    let pad_px = (SHADOW_PAD * scale).round() as i32;
    let w = card_w + pad_px * 2;
    let h = card_h + pad_px * 2;
    let layout = Layout::compute();

    // Brand Light + Periwinkle Indigo (#656FAA) palette matching UltiKey Control Panel (ui_kit::Palette::light_opaque)
    let bg_card = Rgb(241, 243, 247);
    let surface_white = Rgb(255, 255, 255);
    let surface_hover = Rgb(233, 236, 242);
    let border_col = Rgb(218, 222, 230);
    let divider_col = Rgb(228, 232, 238);
    let active_dark = Rgb(101, 111, 170);
    let active_dark_hover = Rgb(84, 94, 152);
    let text_primary = Rgb(20, 22, 27);
    let text_secondary = Rgb(58, 62, 72);
    let text_muted = Rgb(86, 92, 104);
    let ok_green = Rgb(101, 111, 170);
    let switch_off = Rgb(198, 204, 214);
    let danger_red = Rgb(214, 34, 40);
    let danger_bg = Rgb(253, 242, 243);
    let danger_bg_hover = Rgb(254, 226, 226);
    let danger_border = Rgb(245, 185, 188);

    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        if mem_dc.0.is_null() {
            let _ = ReleaseDC(None, screen_dc);
            return;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            return;
        };
        let old_bmp = SelectObject(mem_dc, HGDIOBJ(dib.0));

        if !bits.is_null() {
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
            let mut cv = Canvas {
                pixels,
                w,
                h,
                scale,
                ox: SHADOW_PAD,
                oy: SHADOW_PAD,
            };
            cv.clear(bg_card);

            // 1. Header: Real embedded brand icon (assets/icon.png) + "UltiKey" + "v0.2" + (i)
            let icon_px = (24.0 * scale).round().clamp(16.0, 96.0) as u32;
            let icon_x = ((14.0 + SHADOW_PAD) * scale).round() as i32;
            let icon_y = ((13.0 + SHADOW_PAD) * scale).round() as i32;
            let mut drew_brand_png = false;
            if let Some(rgba) = crate::icons::app_icon_rgba_sized(icon_px) {
                cv.blit_rgba(icon_x, icon_y, icon_px as i32, icon_px as i32, &rgba);
                drew_brand_png = true;
            }
            if !drew_brand_png {
                let badge = RectF::new(14.0, 13.0, 24.0, 24.0);
                cv.round_rect(badge, 5.0, Some(active_dark), None);
            }
            let info_hover = hover == Some(HitId::InfoBtn);
            cv.circle(
                layout.info_btn.cx(),
                layout.info_btn.cy(),
                9.0,
                if info_hover { Some(surface_hover) } else { None },
                Some((if info_hover { active_dark } else { text_muted }, 1.15)),
            );

            // 2. Status bar strip (live per-app V/E indicator + toggle hotkey badge or Clipboard toast)
            let is_vi = crate::hook_engine::current_ve_is_vi();
            let hk_label = cfg.app_toggle_hotkey.label();
            let badge_w = hotkey_badge_logical_width(hk_label);
            let strip = RectF::new(14.0, 48.0, LOGICAL_W - 28.0, 28.0);
            cv.round_rect(strip, 5.0, Some(surface_white), Some((border_col, 1.0)));
            let dot_col = match &toast {
                Some((_, false)) => danger_red,
                Some((_, true)) => ok_green,
                None if !is_vi => switch_off,
                None => ok_green,
            };
            cv.circle(26.0, strip.cy(), 3.6, Some(dot_col), None);
            if toast.is_none() {
                let badge_ws = RectF::new(strip.right() - badge_w - 6.0, strip.y + 4.0, badge_w, 20.0);
                cv.round_rect(badge_ws, 4.0, Some(bg_card), Some((border_col, 1.0)));
            }

            cv.hline(14.0, LOGICAL_W - 14.0, 84.0, divider_col);

            // 3. Section: KIỂU GÕ (Telex / Simple Telex / VNI)
            let draw_pill = |cv: &mut Canvas<'_>, r: RectF, active: bool, hovered: bool| {
                let (fill, stroke) = if active {
                    (if hovered { active_dark_hover } else { active_dark }, None)
                } else {
                    (
                        if hovered { surface_hover } else { surface_white },
                        Some((border_col, 1.0)),
                    )
                };
                cv.round_rect(r, 4.0, Some(fill), stroke);
            };
            draw_pill(
                &mut cv,
                layout.method_telex,
                cfg.method == InputMethod::Telex,
                hover == Some(HitId::MethodTelex),
            );
            draw_pill(
                &mut cv,
                layout.method_simple_telex,
                cfg.method == InputMethod::SimpleTelex,
                hover == Some(HitId::MethodSimpleTelex),
            );
            draw_pill(
                &mut cv,
                layout.method_vni,
                cfg.method == InputMethod::Vni,
                hover == Some(HitId::MethodVni),
            );

            // 4. Section: BỎ DẤU (Kiểu mới / Kiểu cũ pills)
            draw_pill(
                &mut cv,
                layout.tone_modern,
                cfg.tone_style == ToneStyle::Modern,
                hover == Some(HitId::ToneModern),
            );
            draw_pill(
                &mut cv,
                layout.tone_classic,
                cfg.tone_style == ToneStyle::Classic,
                hover == Some(HitId::ToneClassic),
            );

            // 5. Three tactile feature toggle tiles
            let draw_tile = |cv: &mut Canvas<'_>, r: RectF, active: bool, hovered: bool| {
                let (fill, stroke) = if active {
                    (if hovered { active_dark_hover } else { active_dark }, None)
                } else {
                    (
                        if hovered { surface_hover } else { surface_white },
                        Some((border_col, 1.0)),
                    )
                };
                cv.round_rect(r, 4.0, Some(fill), stroke);
            };
            draw_tile(
                &mut cv,
                layout.tile_english,
                cfg.auto_restore_english,
                hover == Some(HitId::TileEnglish),
            );
            icon_book(
                &mut cv,
                layout.tile_english.cx(),
                layout.tile_english.y + 22.0,
                if cfg.auto_restore_english { surface_white } else { text_primary },
            );

            draw_tile(
                &mut cv,
                layout.tile_quick_telex,
                cfg.quick_telex,
                hover == Some(HitId::TileQuickTelex),
            );
            icon_fast_keys(
                &mut cv,
                layout.tile_quick_telex.cx(),
                layout.tile_quick_telex.y + 22.0,
                if cfg.quick_telex { surface_white } else { text_primary },
            );

            draw_tile(
                &mut cv,
                layout.tile_smart_apps,
                cfg.smart_app_switch,
                hover == Some(HitId::TileSmartApps),
            );
            icon_apps(
                &mut cv,
                layout.tile_smart_apps.cx(),
                layout.tile_smart_apps.y + 22.0,
                if cfg.smart_app_switch { surface_white } else { text_primary },
            );

            cv.hline(14.0, LOGICAL_W - 14.0, 275.0, divider_col);

            // 6. Action list rows
            let rows = [
                (layout.act_tcvn3, HitId::ActTcvn3),
                (layout.act_vni_conv, HitId::ActVniConv),
                (layout.act_macros, HitId::ActMacros),
                (layout.act_logs, HitId::ActLogs),
            ];
            for (r, id) in rows {
                if hover == Some(id) {
                    cv.round_rect(r, 4.0, Some(surface_hover), None);
                }
            }
            icon_convert(&mut cv, 28.0, layout.act_tcvn3.cy(), active_dark);
            icon_clipboard(&mut cv, 28.0, layout.act_vni_conv.cy(), active_dark);
            icon_macro(&mut cv, 28.0, layout.act_macros.cy(), active_dark);
            icon_logs(&mut cv, 28.0, layout.act_logs.cy(), active_dark);

            cv.hline(14.0, LOGICAL_W - 14.0, 408.0, divider_col);

            // 7. Bottom 3-column dock
            cv.round_rect(
                layout.dock_settings,
                4.0,
                Some(if hover == Some(HitId::DockSettings) {
                    surface_hover
                } else {
                    surface_white
                }),
                Some((border_col, 1.0)),
            );
            icon_gear(
                &mut cv,
                layout.dock_settings.cx(),
                layout.dock_settings.y + 15.0,
                if hover == Some(HitId::DockSettings) { active_dark } else { text_secondary },
            );

            cv.round_rect(
                layout.dock_doctor,
                4.0,
                Some(if hover == Some(HitId::DockDoctor) {
                    surface_hover
                } else {
                    surface_white
                }),
                Some((border_col, 1.0)),
            );
            icon_shield(
                &mut cv,
                layout.dock_doctor.cx(),
                layout.dock_doctor.y + 15.0,
                if hover == Some(HitId::DockDoctor) { active_dark } else { text_secondary },
            );

            cv.round_rect(
                layout.dock_exit,
                4.0,
                Some(if hover == Some(HitId::DockExit) {
                    danger_bg_hover
                } else {
                    danger_bg
                }),
                Some((danger_border, 1.0)),
            );
            icon_power(&mut cv, layout.dock_exit.cx(), layout.dock_exit.y + 15.0, danger_red);
        }

        // Now paint all razor-sharp ClearType text on top of the AA DIB
        let center_f = (DT_CENTER | DT_VCENTER | DT_SINGLELINE).0;
        let left_f = (DT_LEFT | DT_VCENTER | DT_SINGLELINE).0;
        let right_f = (DT_RIGHT | DT_VCENTER | DT_SINGLELINE).0;

        // Header text (brand PNG already contains the crisp white "U")
        draw_text(mem_dc, scale, RectF::new(46.0, 12.0, 140.0, 26.0), "UltiKey", 16.0, FW_BOLD.0 as i32, text_primary, left_f);
        draw_text(mem_dc, scale, RectF::new(200.0, 14.0, 62.0, 22.0), "v0.2", 12.0, FW_NORMAL.0 as i32, text_muted, right_f);
        draw_text(
            mem_dc,
            scale,
            layout.info_btn,
            "i",
            12.0,
            FW_SEMIBOLD.0 as i32,
            if hover == Some(HitId::InfoBtn) { active_dark } else { text_muted },
            center_f,
        );

        // Status strip text
        let strip = RectF::new(14.0, 48.0, LOGICAL_W - 28.0, 28.0);
        if let Some((msg, ok)) = &toast {
            draw_text(
                mem_dc,
                scale,
                RectF::new(36.0, strip.y, strip.w - 26.0, strip.h),
                msg,
                12.0,
                FW_SEMIBOLD.0 as i32,
                if *ok { text_primary } else { danger_red },
                left_f,
            );
        } else {
            let is_vi = crate::hook_engine::current_ve_is_vi();
            let hk_label = cfg.app_toggle_hotkey.label();
            let badge_w = hotkey_badge_logical_width(hk_label);
            let badge_x = strip.right() - badge_w - 6.0;
            let status_txt = if is_vi {
                "Bộ gõ · Tiếng Việt (V)"
            } else {
                "Bộ gõ · Tiếng Anh (E)"
            };
            let status_w = (badge_x - 36.0 - 4.0).max(80.0);
            draw_text(
                mem_dc,
                scale,
                RectF::new(36.0, strip.y, status_w, strip.h),
                status_txt,
                11.5,
                FW_SEMIBOLD.0 as i32,
                if is_vi { text_primary } else { text_secondary },
                left_f,
            );
            let badge_font_sz = if hk_label.len() >= 14 { 10.5 } else { 11.0 };
            draw_text(
                mem_dc,
                scale,
                RectF::new(badge_x, strip.y + 4.0, badge_w, 20.0),
                hk_label,
                badge_font_sz,
                FW_SEMIBOLD.0 as i32,
                text_secondary,
                center_f,
            );
        }

        // KIỂU GÕ section
        draw_text(mem_dc, scale, RectF::new(14.0, 88.0, 120.0, 16.0), "KIỂU GÕ", 11.0, FW_BOLD.0 as i32, text_muted, left_f);
        let method_hint = match cfg.method {
            InputMethod::Telex => "Gõ kiểu Telex",
            InputMethod::SimpleTelex => "Simple Telex",
            InputMethod::Vni => "Gõ kiểu VNI",
        };
        draw_text(mem_dc, scale, RectF::new(140.0, 88.0, LOGICAL_W - 154.0, 16.0), method_hint, 11.5, FW_NORMAL.0 as i32, text_muted, right_f);
        draw_text(
            mem_dc,
            scale,
            layout.method_telex,
            "Telex",
            12.5,
            FW_SEMIBOLD.0 as i32,
            if cfg.method == InputMethod::Telex { surface_white } else { text_primary },
            center_f,
        );
        draw_text(
            mem_dc,
            scale,
            layout.method_simple_telex,
            "Simple Telex",
            12.0,
            FW_SEMIBOLD.0 as i32,
            if cfg.method == InputMethod::SimpleTelex { surface_white } else { text_primary },
            center_f,
        );
        draw_text(
            mem_dc,
            scale,
            layout.method_vni,
            "VNI",
            12.5,
            FW_SEMIBOLD.0 as i32,
            if cfg.method == InputMethod::Vni { surface_white } else { text_primary },
            center_f,
        );

        // QUY TẮC BỎ DẤU section
        draw_text(mem_dc, scale, RectF::new(14.0, 142.0, 140.0, 16.0), "QUY TẮC BỎ DẤU", 11.0, FW_BOLD.0 as i32, text_muted, left_f);
        let tone_hint = match cfg.tone_style {
            ToneStyle::Modern => "hoà, thuý",
            ToneStyle::Classic => "hòa, thúy",
        };
        draw_text(mem_dc, scale, RectF::new(160.0, 142.0, LOGICAL_W - 174.0, 16.0), tone_hint, 11.5, FW_NORMAL.0 as i32, text_muted, right_f);
        draw_text(
            mem_dc,
            scale,
            layout.tone_modern,
            "Kiểu mới",
            12.5,
            FW_SEMIBOLD.0 as i32,
            if cfg.tone_style == ToneStyle::Modern { surface_white } else { text_primary },
            center_f,
        );
        draw_text(
            mem_dc,
            scale,
            layout.tone_classic,
            "Kiểu cũ",
            12.5,
            FW_SEMIBOLD.0 as i32,
            if cfg.tone_style == ToneStyle::Classic { surface_white } else { text_primary },
            center_f,
        );

        // 3 Feature tile labels
        draw_text(
            mem_dc,
            scale,
            RectF::new(layout.tile_english.x, layout.tile_english.y + 37.0, layout.tile_english.w, 20.0),
            "Tiếng Anh",
            11.5,
            FW_SEMIBOLD.0 as i32,
            if cfg.auto_restore_english { surface_white } else { text_primary },
            center_f,
        );
        draw_text(
            mem_dc,
            scale,
            RectF::new(layout.tile_quick_telex.x, layout.tile_quick_telex.y + 37.0, layout.tile_quick_telex.w, 20.0),
            "Quick Telex",
            11.5,
            FW_SEMIBOLD.0 as i32,
            if cfg.quick_telex { surface_white } else { text_primary },
            center_f,
        );
        draw_text(
            mem_dc,
            scale,
            RectF::new(layout.tile_smart_apps.x, layout.tile_smart_apps.y + 37.0, layout.tile_smart_apps.w, 20.0),
            "Theo app",
            11.5,
            FW_SEMIBOLD.0 as i32,
            if cfg.smart_app_switch { surface_white } else { text_primary },
            center_f,
        );

        // Action list labels
        let act_labels = [
            (layout.act_tcvn3, "Chuyển mã TCVN3 -> Unicode"),
            (layout.act_vni_conv, "Chuyển mã VNI -> Unicode"),
            (layout.act_macros, "Bảng gõ tắt (Macro)..."),
            (layout.act_logs, "Nhật ký & Gỡ lỗi..."),
        ];
        for (r, txt) in act_labels {
            draw_text(
                mem_dc,
                scale,
                RectF::new(46.0, r.y, r.w - 42.0, r.h),
                txt,
                12.5,
                FW_NORMAL.0 as i32,
                text_primary,
                left_f,
            );
        }

        // Bottom dock labels
        draw_text(
            mem_dc,
            scale,
            RectF::new(layout.dock_settings.x, layout.dock_settings.y + 25.0, layout.dock_settings.w, 16.0),
            "Cài đặt",
            11.5,
            FW_NORMAL.0 as i32,
            text_secondary,
            center_f,
        );
        draw_text(
            mem_dc,
            scale,
            RectF::new(layout.dock_doctor.x, layout.dock_doctor.y + 25.0, layout.dock_doctor.w, 16.0),
            "Kiểm tra",
            11.5,
            FW_NORMAL.0 as i32,
            text_secondary,
            center_f,
        );
        draw_text(
            mem_dc,
            scale,
            RectF::new(layout.dock_exit.x, layout.dock_exit.y + 25.0, layout.dock_exit.w, 16.0),
            "Thoát",
            11.5,
            FW_SEMIBOLD.0 as i32,
            danger_red,
            center_f,
        );

        // Per-pixel smooth 5px rounded-corner mask + 1px inner border + soft drop shadow + premultiply
        // (also repairs GDI DrawTextW zeroed alpha bytes across the entire card interior).
        if !bits.is_null() {
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
            let cx = pad_px as f32 + card_w as f32 * 0.5;
            let cy = pad_px as f32 + card_h as f32 * 0.5;
            let hw = card_w as f32 * 0.5;
            let hh = card_h as f32 * 0.5;
            let rad = (CARD_RADIUS * scale).min(hw).min(hh);
            let border_w = 1.0 * scale;
            let shad_cy = cy + 2.0 * scale;
            let shad_spread = (6.0 * scale).max(1.0);
            let shad_max = 0.16_f32;

            for py in 0..h {
                let fy = py as f32 + 0.5;
                let row_off = (py * w) as usize;
                for px in 0..w {
                    let fx = px as f32 + 0.5;
                    let idx = row_off + px as usize;
                    let d_card = rounded_box_sdf(fx, fy, cx, cy, hw, hh, rad);
                    let card_cov = (0.5 - d_card).clamp(0.0, 1.0);

                    if card_cov >= 0.999 && d_card <= -border_w - 0.5 {
                        // Fast path: fully opaque interior pixel (restore alpha = 0xFF after GDI text)
                        pixels[idx] |= 0xFF00_0000;
                        continue;
                    }

                    let (mut r, mut g, mut b) = if card_cov > 0.001 {
                        let dst = pixels[idx];
                        let mut cr = ((dst >> 16) & 0xFF) as f32;
                        let mut cg = ((dst >> 8) & 0xFF) as f32;
                        let mut cb = (dst & 0xFF) as f32;
                        let inner_cov = (0.5 - (d_card + border_w)).clamp(0.0, 1.0);
                        let ring = (1.0 - inner_cov).clamp(0.0, 1.0);
                        if ring > 0.001 {
                            let inv = 1.0 - ring;
                            cr = border_col.0 as f32 * ring + cr * inv;
                            cg = border_col.1 as f32 * ring + cg * inv;
                            cb = border_col.2 as f32 * ring + cb * inv;
                        }
                        (cr, cg, cb)
                    } else {
                        (0.0, 0.0, 0.0)
                    };

                    let shad_a = if card_cov >= 0.999 {
                        0.0
                    } else {
                        let d_shad = rounded_box_sdf(fx, fy, cx, shad_cy, hw, hh, rad);
                        if d_shad <= 0.0 {
                            shad_max
                        } else {
                            let t = (1.0 - (d_shad / shad_spread).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                            shad_max * t * t
                        }
                    };

                    let out_a = (card_cov + shad_a * (1.0 - card_cov)).clamp(0.0, 1.0);
                    if out_a <= 0.001 {
                        pixels[idx] = 0;
                    } else {
                        r = (r * card_cov).round().clamp(0.0, 255.0);
                        g = (g * card_cov).round().clamp(0.0, 255.0);
                        b = (b * card_cov).round().clamp(0.0, 255.0);
                        let pa = (out_a * 255.0).round().clamp(0.0, 255.0) as u32;
                        pixels[idx] =
                            (pa << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                    }
                }
            }
        }

        let pt_src = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            hwnd,
            Some(screen_dc),
            dst_pos.as_ref().map(|p| p as *const POINT),
            Some(&sz),
            Some(mem_dc),
            Some(&pt_src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );

        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
    }
}

fn handle_click(hwnd: HWND, id: HitId) {
    let mut should_hide = false;
    let mut repaint = false;
    let mut pending_events: Vec<FlyoutEvent> = Vec::new();
    let mut callback: Option<EventCallback> = None;

    // Mutate state & collect events inside a short lock scope; release FLYOUT before ANY Win32/callback call
    // to prevent re-entrant Mutex deadlock when callbacks trigger WM_ACTIVATE or WM_DESTROY.
    if let Ok(mut guard) = FLYOUT.lock()
        && let Some(st) = guard.as_mut()
    {
        sync_external_config(st);
        callback = Some(st.on_event.clone());
        let mut mutate_cfg = |f: &dyn Fn(&mut AppConfig), note: &'static str| {
            let mut saved = false;
            if let Ok(mut cfg) = st.shared_cfg.lock() {
                let prev = cfg.clone();
                f(&mut cfg);
                if cfg.save(&st.cfg_path).is_ok() {
                    st.cfg_mtime = fs::metadata(&st.cfg_path).and_then(|m| m.modified()).ok();
                    saved = true;
                } else {
                    *cfg = prev;
                }
            }
            if saved {
                pending_events.push(FlyoutEvent::ConfigChanged);
                pending_events.push(FlyoutEvent::StatusNote(note));
            } else {
                pending_events.push(FlyoutEvent::StatusNote(
                    "Không lưu được config.json (kiểm tra quyền ghi)",
                ));
            }
        };

            match id {
                HitId::MethodTelex => {
                    mutate_cfg(&|c| c.method = InputMethod::Telex, "Đã chuyển kiểu gõ: Telex");
                    st.toast = None;
                    repaint = true;
                }
                HitId::MethodSimpleTelex => {
                    mutate_cfg(
                        &|c| c.method = InputMethod::SimpleTelex,
                        "Đã chuyển kiểu gõ: Simple Telex",
                    );
                    st.toast = None;
                    repaint = true;
                }
                HitId::MethodVni => {
                    mutate_cfg(&|c| c.method = InputMethod::Vni, "Đã chuyển kiểu gõ: VNI");
                    st.toast = None;
                    repaint = true;
                }
                HitId::ToneModern => {
                    mutate_cfg(&|c| c.tone_style = ToneStyle::Modern, "Bỏ dấu kiểu mới (hoà)");
                    st.toast = None;
                    repaint = true;
                }
                HitId::ToneClassic => {
                    mutate_cfg(&|c| c.tone_style = ToneStyle::Classic, "Bỏ dấu kiểu cũ (hòa)");
                    st.toast = None;
                    repaint = true;
                }
                HitId::TileEnglish => {
                    mutate_cfg(
                        &|c| c.auto_restore_english = !c.auto_restore_english,
                        "Đã cập nhật tự khôi phục tiếng Anh",
                    );
                    st.toast = None;
                    repaint = true;
                }
                HitId::TileQuickTelex => {
                    mutate_cfg(
                        &|c| c.quick_telex = !c.quick_telex,
                        "Đã cập nhật Quick Telex",
                    );
                    st.toast = None;
                    repaint = true;
                }
                HitId::TileSmartApps => {
                    mutate_cfg(
                        &|c| c.smart_app_switch = !c.smart_app_switch,
                        "Đã cập nhật chế độ theo App",
                    );
                    st.toast = None;
                    repaint = true;
                }
                HitId::ActTcvn3 => {
                    if let Some(src) = clipboard::get_clipboard_text().filter(|s| !s.is_empty()) {
                        let out = tcvn3_to_unicode(&src);
                        if out == src {
                            st.toast = Some(("Không có ký tự TCVN3 cần chuyển".to_string(), true));
                        } else if clipboard::set_clipboard_text(&out) {
                            st.toast = Some(("Đã chuyển TCVN3 -> Unicode!".to_string(), true));
                            pending_events.push(FlyoutEvent::StatusNote(
                                "Đã chuyển TCVN3 -> Unicode vào Clipboard",
                            ));
                        } else {
                            st.toast = Some(("Không ghi được vào Clipboard".to_string(), false));
                        }
                    } else {
                        st.toast = Some(("Clipboard đang trống".to_string(), false));
                    }
                    repaint = true;
                }
                HitId::ActVniConv => {
                    if let Some(src) = clipboard::get_clipboard_text().filter(|s| !s.is_empty()) {
                        let out = vni_windows_to_unicode(&src);
                        if out == src {
                            st.toast = Some(("Không có ký tự VNI cần chuyển".to_string(), true));
                        } else if clipboard::set_clipboard_text(&out) {
                            st.toast = Some(("Đã chuyển VNI -> Unicode!".to_string(), true));
                            pending_events.push(FlyoutEvent::StatusNote(
                                "Đã chuyển VNI -> Unicode vào Clipboard",
                            ));
                        } else {
                            st.toast = Some(("Không ghi được vào Clipboard".to_string(), false));
                        }
                    } else {
                        st.toast = Some(("Clipboard đang trống".to_string(), false));
                    }
                    repaint = true;
                }
                HitId::InfoBtn | HitId::DockDoctor => {
                    should_hide = true;
                    pending_events.push(FlyoutEvent::OpenTab(FlyoutNavTarget::Tools));
                }
                HitId::ActMacros => {
                    should_hide = true;
                    pending_events.push(FlyoutEvent::OpenTab(FlyoutNavTarget::Macros));
                }
                HitId::ActLogs => {
                    should_hide = true;
                    pending_events.push(FlyoutEvent::OpenTab(FlyoutNavTarget::Logs));
                }
                HitId::DockSettings => {
                    should_hide = true;
                    pending_events.push(FlyoutEvent::OpenTab(FlyoutNavTarget::General));
                }
            HitId::DockExit => {
                should_hide = true;
                pending_events.push(FlyoutEvent::ExitApp);
            }
        }
    }

    // Invoke navigation/window-opening callbacks BEFORE hiding the flyout so UltiKey retains
    // foreground ownership when transferring focus to the main Settings window.
    if let Some(cb) = callback {
        for ev in pending_events {
            cb(ev);
        }
    }

    if should_hide {
        if let Ok(mut guard) = FLYOUT.lock()
            && let Some(st) = guard.as_mut()
        {
            st.hover = None;
            st.tracking_mouse = false;
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    } else if repaint {
        render_flyout(hwnd, None);
    }
}

unsafe extern "system" fn flyout_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            unsafe {
                let _ = BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_APP_FLYOUT_REPAINT => {
            render_flyout(hwnd, None);
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                if let Ok(mut guard) = FLYOUT.lock()
                    && let Some(st) = guard.as_mut()
                {
                    st.last_hidden_at = Some(Instant::now());
                    st.hover = None;
                    st.tracking_mouse = false;
                }
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 == VK_ESCAPE.0 as usize {
                if let Ok(mut guard) = FLYOUT.lock()
                    && let Some(st) = guard.as_mut()
                {
                    st.last_hidden_at = Some(Instant::now());
                    st.hover = None;
                    st.tracking_mouse = false;
                }
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let raw_x = (lparam.0 & 0xFFFF) as i16 as f32;
            let raw_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let mut need_repaint = false;
            let mut need_track = false;
            if let Ok(mut guard) = FLYOUT.lock()
                && let Some(st) = guard.as_mut()
            {
                let lx = raw_x / st.dpi_scale - SHADOW_PAD;
                let ly = raw_y / st.dpi_scale - SHADOW_PAD;
                let new_hover = Layout::compute().hit_test(lx, ly);
                if new_hover != st.hover {
                    st.hover = new_hover;
                    need_repaint = true;
                }
                if !st.tracking_mouse {
                    st.tracking_mouse = true;
                    need_track = true;
                }
            }
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut tme);
                }
            }
            if need_repaint {
                render_flyout(hwnd, None);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            let mut changed = false;
            if let Ok(mut guard) = FLYOUT.lock()
                && let Some(st) = guard.as_mut()
            {
                st.tracking_mouse = false;
                if st.hover.is_some() {
                    st.hover = None;
                    changed = true;
                }
            }
            if changed {
                render_flyout(hwnd, None);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            // Compute live hit-test from current cursor position (WM_SETCURSOR arrives before WM_MOUSEMOVE)
            let is_interactive = unsafe {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() && ScreenToClient(hwnd, &mut pt).as_bool() {
                    FLYOUT
                        .lock()
                        .ok()
                        .and_then(|g| {
                            g.as_ref().and_then(|s| {
                                Layout::compute().hit_test(
                                    pt.x as f32 / s.dpi_scale - SHADOW_PAD,
                                    pt.y as f32 / s.dpi_scale - SHADOW_PAD,
                                )
                            })
                        })
                        .is_some()
                } else {
                    false
                }
            };
            unsafe {
                let id = if is_interactive { IDC_HAND } else { IDC_ARROW };
                if let Ok(cur) = LoadCursorW(None, id) {
                    SetCursor(Some(cur));
                }
            }
            LRESULT(1)
        }
        WM_LBUTTONUP => {
            let raw_x = (lparam.0 & 0xFFFF) as i16 as f32;
            let raw_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let hit = FLYOUT.lock().ok().and_then(|g| {
                g.as_ref().and_then(|st| {
                    Layout::compute().hit_test(
                        raw_x / st.dpi_scale - SHADOW_PAD,
                        raw_y / st.dpi_scale - SHADOW_PAD,
                    )
                })
            });
            if let Some(id) = hit {
                handle_click(hwnd, id);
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
    fn hotkey_badge_width_fits_longest_shortcut_without_clipping() {
        assert_eq!(hotkey_badge_logical_width("Alt + Z"), 66.0);
        assert_eq!(hotkey_badge_logical_width("Win + Space"), 88.0);
        assert_eq!(hotkey_badge_logical_width("Ctrl + Shift"), 88.0);
        assert_eq!(hotkey_badge_logical_width("Ctrl + Alt + Z"), 104.0);
        assert_eq!(hotkey_badge_logical_width("Ctrl + Shift + Z"), 104.0);
    }
}
