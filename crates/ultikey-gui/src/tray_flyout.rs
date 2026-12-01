// Rust | crates/ultikey-gui/src/tray_flyout.rs | Modern Windows 11-style monochrome tray flyout card (SDF AA + ClearType)

use crate::clipboard;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use ultikey_core::config::AppConfig;
use ultikey_core::converter::{tcvn3_to_unicode, vni_windows_to_unicode};
use ultikey_core::{InputMethod, ToneStyle};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMNCRP_ENABLED,
    DWMSBT_TRANSIENTWINDOW, DWMWA_NCRENDERING_POLICY, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt,
    CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FF_SWISS, FW_BOLD, FW_NORMAL,
    FW_SEMIBOLD, GetDC, GetDeviceCaps, GetMonitorInfoW, HGDIOBJ, InvalidateRect, LOGPIXELSX,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    ReleaseDC, SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DROPSHADOW, CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, IDC_ARROW,
    IDC_HAND, IsWindowVisible, LoadCursorW, RegisterClassW, SW_HIDE, SW_SHOW, SWP_SHOWWINDOW,
    SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow, WA_INACTIVE, WM_ACTIVATE,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WNDCLASSW,
    WS_CLIPSIBLINGS, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_core::{PCSTR, PCWSTR};

const FLYOUT_CLASS: &str = "UltiKeyModernTrayFlyoutClass";
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
const LOGICAL_W: f32 = 304.0;
const LOGICAL_H: f32 = 468.0;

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
    let w = (LOGICAL_W * scale).round() as i32;
    let h = (LOGICAL_H * scale).round() as i32;

    let hwnd = ensure_flyout_window(w, h, scale, shared_cfg, cfg_path, Arc::new(on_event));
    if hwnd.0.is_null() {
        return;
    }

    // Clamp cleanly to monitor work area so the flyout sits right above the tray without clipping.
    let (pos_x, pos_y) = compute_clamped_pos(anchor, w, h, (8.0 * scale).round() as i32);

    if let Ok(mut guard) = FLYOUT.lock()
        && let Some(st) = guard.as_mut()
    {
        sync_external_config(st);
        st.dpi_scale = scale;
        st.hover = None;
        st.tracking_mouse = false;
        st.toast = None;
    }

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            pos_x,
            pos_y,
            w,
            h,
            SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = InvalidateRect(Some(hwnd), None, false);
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
            style: CS_DROPSHADOW,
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
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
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

    // Crisp square outer corners (no rounding) + native DWM frosted blur & drop shadow matching main window
    apply_flyout_glass_backdrop(hwnd);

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

#[repr(C)]
struct FlyoutAccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct FlyoutWcaData {
    attrib: u32,
    pv_data: *mut std::ffi::c_void,
    cb_data: usize,
}

fn enable_flyout_win10_blur(hwnd: HWND) {
    type SetWcaFn = unsafe extern "system" fn(HWND, *mut FlyoutWcaData) -> i32;
    let user32_w = to_wide_null("user32.dll");
    unsafe {
        let Ok(hmod) = GetModuleHandleW(PCWSTR(user32_w.as_ptr())) else {
            return;
        };
        let Some(proc) = GetProcAddress(hmod, PCSTR(c"SetWindowCompositionAttribute".as_ptr().cast()))
        else {
            return;
        };
        let set_wca: SetWcaFn = std::mem::transmute(proc);
        let mut accent = FlyoutAccentPolicy {
            accent_state: 3, // ACCENT_ENABLE_BLURBEHIND
            accent_flags: 0,
            gradient_color: 0,
            animation_id: 0,
        };
        let mut data = FlyoutWcaData {
            attrib: 19, // WCA_ACCENT_POLICY
            pv_data: (&mut accent as *mut FlyoutAccentPolicy).cast(),
            cb_data: std::mem::size_of::<FlyoutAccentPolicy>(),
        };
        let _ = set_wca(hwnd, &mut data);
    }
}

fn apply_flyout_glass_backdrop(hwnd: HWND) {
    let dark_mode: i32 = 0;
    let nc_policy: u32 = DWMNCRP_ENABLED.0 as u32;
    let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
    let backdrop_acrylic: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW;
    let sheet_of_glass = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&nc_policy as *const u32).cast(),
            std::mem::size_of_val(&nc_policy) as u32,
        );
        let _ = DwmExtendFrameIntoClientArea(hwnd, &sheet_of_glass);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_mode as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner_pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of_val(&corner_pref) as u32,
        );
        let win11_ok = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop_acrylic as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
            std::mem::size_of_val(&backdrop_acrylic) as u32,
        )
        .is_ok();
        if !win11_ok {
            enable_flyout_win10_blur(hwnd);
        }
    }
}

// ============================================================================
// Pure-Rust Anti-Aliased SDF 2D Canvas on 32-bit BGRA DIBSection
// ============================================================================

struct Canvas<'a> {
    pixels: &'a mut [u32],
    alphas: &'a mut [u8],
    w: i32,
    h: i32,
    scale: f32,
}

#[derive(Clone, Copy)]
struct Rgb(u8, u8, u8);

impl<'a> Canvas<'a> {
    fn clear_glass(&mut self, c: Rgb, alpha: u8) {
        let v = 0xFF00_0000 | ((c.0 as u32) << 16) | ((c.1 as u32) << 8) | (c.2 as u32);
        self.pixels.fill(v);
        self.alphas.fill(alpha);
    }

    #[inline]
    fn blend_px_alpha(&mut self, x: i32, y: i32, c: Rgb, cov: f32, target_alpha: u8) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || cov <= 0.001 {
            return;
        }
        let idx = (y * self.w + x) as usize;
        let a = cov.clamp(0.0, 1.0);
        let cur_a = self.alphas[idx] as f32;
        let next_a = cur_a + (target_alpha as f32 - cur_a) * a;
        self.alphas[idx] = next_a.round().clamp(0.0, 255.0) as u8;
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

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, c: Rgb, alpha: f32) {
        self.blend_px_alpha(x, y, c, alpha, 255);
    }

    /// Soft elevation drop shadow beneath cards, pills, and tiles (matches main Settings window).
    fn soft_shadow(&mut self, r: RectF, radius: f32, offset_y: f32, blur: f32, max_alpha: f32) {
        let s = self.scale;
        let x0 = r.x * s;
        let y0 = (r.y + offset_y) * s;
        let x1 = r.right() * s;
        let y1 = (r.bottom() + offset_y) * s;
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hw = (x1 - x0) * 0.5;
        let hh = (y1 - y0) * 0.5;
        let rad = (radius * s).min(hw).min(hh);
        let blur_px = (blur * s).max(1.0);

        let min_x = (x0 - blur_px).floor().max(0.0) as i32;
        let max_x = (x1 + blur_px).ceil().min((self.w - 1) as f32) as i32;
        let min_y = (y0 - blur_px).floor().max(0.0) as i32;
        let max_y = (y1 + blur_px).ceil().min((self.h - 1) as f32) as i32;

        for py in min_y..=max_y {
            let dy = (py as f32 + 0.5 - cy).abs() - (hh - rad);
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx).abs() - (hw - rad);
                let out_d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - rad;
                if out_d >= blur_px {
                    continue;
                }
                let t = (1.0 - (out_d.max(0.0) / blur_px)).clamp(0.0, 1.0);
                let sh_a = t * t * max_alpha;
                if sh_a <= 0.002 {
                    continue;
                }
                let idx = (py * self.w + px) as usize;
                let dst = self.pixels[idx];
                let inv = 1.0 - sh_a;
                let dr = (((dst >> 16) & 0xFF) as f32 * inv).round() as u32;
                let dg = (((dst >> 8) & 0xFF) as f32 * inv).round() as u32;
                let db = ((dst & 0xFF) as f32 * inv).round() as u32;
                self.pixels[idx] = 0xFF00_0000 | (dr << 16) | (dg << 8) | db;
                let cur_a = self.alphas[idx] as f32;
                self.alphas[idx] = (cur_a + (255.0 - cur_a) * sh_a * 0.5).round().min(255.0) as u8;
            }
        }
    }

    /// Anti-aliased filled + optional stroked rounded rectangle using exact rounded-box SDF.
    fn round_rect(&mut self, r: RectF, radius: f32, fill: Option<Rgb>, stroke: Option<(Rgb, f32)>) {
        self.round_rect_alpha(r, radius, fill, 255, stroke);
    }

    fn round_rect_alpha(
        &mut self,
        r: RectF,
        radius: f32,
        fill: Option<Rgb>,
        fill_alpha: u8,
        stroke: Option<(Rgb, f32)>,
    ) {
        let s = self.scale;
        let x0 = r.x * s;
        let y0 = r.y * s;
        let x1 = r.right() * s;
        let y1 = r.bottom() * s;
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
                    self.blend_px_alpha(px, py, fc, fill_cov, fill_alpha);
                }
                if let Some((sc, _)) = stroke {
                    // Inner stroke: from out_d = -sw to out_d = 0
                    let inner_cov = (0.5 - (out_d + sw)).clamp(0.0, 1.0);
                    let ring_cov = (fill_cov - inner_cov).clamp(0.0, 1.0);
                    if ring_cov > 0.0 {
                        self.blend_px_alpha(px, py, sc, ring_cov, 232);
                    }
                }
            }
        }
    }

    fn circle(&mut self, cx_l: f32, cy_l: f32, r_l: f32, fill: Option<Rgb>, stroke: Option<(Rgb, f32)>) {
        let s = self.scale;
        let cx = cx_l * s;
        let cy = cy_l * s;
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
        let x0 = x0_l * s;
        let y0 = y0_l * s;
        let x1 = x1_l * s;
        let y1 = y1_l * s;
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
        let y = (y_l * s).round() as i32;
        let x0 = (x0_l * s).round().max(0.0) as i32;
        let x1 = (x1_l * s).round().min((self.w - 1) as f32) as i32;
        for x in x0..=x1 {
            self.blend_px(x, y, c, 1.0);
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

/// Render razor-sharp antialiased Windows Segoe UI text onto a black scratch DIB and composite
/// each pixel onto `(pixels, alphas)` with exact Porter-Duff `src_over` premultiplied alpha
/// (completely eliminates bright GDI alpha halos on translucent DWM glass).
#[allow(clippy::too_many_arguments)]
fn draw_text_glass(
    mask_dc: windows::Win32::Graphics::Gdi::HDC,
    mask_pixels: &mut [u32],
    dst_pixels: &mut [u32],
    dst_alphas: &mut [u8],
    w: i32,
    h: i32,
    scale: f32,
    r: RectF,
    text: &str,
    size_px: f32,
    weight: i32,
    col: Rgb,
    flags: u32,
) {
    let x0 = (r.x * scale).floor().max(0.0) as i32;
    let y0 = (r.y * scale).floor().max(0.0) as i32;
    let x1 = (r.right() * scale).ceil().min(w as f32) as i32;
    let y1 = (r.bottom() * scale).ceil().min(h as f32) as i32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    // Clear only the label's bounding rectangle in the scratch mask to pure black
    for py in y0..y1 {
        let row = (py * w) as usize;
        mask_pixels[row + x0 as usize..row + x1 as usize].fill(0);
    }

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
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let old = SelectObject(mask_dc, HGDIOBJ(font.0));
        SetBkMode(mask_dc, TRANSPARENT);
        SetTextColor(mask_dc, COLORREF(0x00FF_FFFF));
        let mut rc = RECT {
            left: x0,
            top: y0,
            right: x1,
            bottom: y1,
        };
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(
            mask_dc,
            &mut wide,
            &mut rc,
            windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(flags | DT_NOPREFIX.0),
        );
        SelectObject(mask_dc, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }

    // Exact Porter-Duff src_over in premultiplied space (dst_pixels currently holds straight RGB + dst_alphas)
    let sr = col.0 as f32;
    let sg = col.1 as f32;
    let sb = col.2 as f32;
    for py in y0..y1 {
        let row = (py * w) as usize;
        for px in x0..x1 {
            let idx = row + px as usize;
            let cov_u8 = (mask_pixels[idx] >> 8) & 0xFF;
            if cov_u8 == 0 {
                continue;
            }
            let cov = cov_u8 as f32 / 255.0;
            let inv = 1.0 - cov;

            let da = dst_alphas[idx] as f32 / 255.0;
            let dp = dst_pixels[idx];
            let dr = ((dp >> 16) & 0xFF) as f32;
            let dg = ((dp >> 8) & 0xFF) as f32;
            let db = (dp & 0xFF) as f32;

            let out_a = (cov + da * inv).clamp(0.0, 1.0);
            if out_a <= 1e-4 {
                continue;
            }
            let out_r = ((sr * cov + dr * da * inv) / out_a).round().clamp(0.0, 255.0) as u32;
            let out_g = ((sg * cov + dg * da * inv) / out_a).round().clamp(0.0, 255.0) as u32;
            let out_b = ((sb * cov + db * da * inv) / out_a).round().clamp(0.0, 255.0) as u32;
            dst_pixels[idx] = 0xFF00_0000 | (out_r << 16) | (out_g << 8) | out_b;
            dst_alphas[idx] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn paint_flyout(hwnd: HWND) {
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

    let w = (LOGICAL_W * scale).round() as i32;
    let h = (LOGICAL_H * scale).round() as i32;
    let layout = Layout::compute();

    // Frosted monochrome palette matched 1-to-1 with UltiKey Control Panel
    let bg_card = Rgb(244, 246, 250);
    let surface_white = Rgb(255, 255, 255);
    let surface_hover = Rgb(232, 235, 241);
    let border_col = Rgb(192, 198, 210);
    let divider_col = Rgb(196, 202, 214);
    let active_dark = Rgb(44, 48, 56);
    let active_dark_hover = Rgb(30, 33, 39);
    let text_primary = Rgb(20, 22, 27);
    let text_secondary = Rgb(58, 62, 72);
    let text_muted = Rgb(86, 92, 104);
    let ok_green = Rgb(22, 163, 74);
    let danger_red = Rgb(214, 34, 40);
    let danger_bg = Rgb(246, 228, 230);
    let danger_bg_hover = Rgb(252, 214, 218);

    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.0.is_null() {
            return;
        }

        let mem_dc = CreateCompatibleDC(Some(hdc));
        if mem_dc.0.is_null() {
            let _ = EndPaint(hwnd, &ps);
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
            let _ = EndPaint(hwnd, &ps);
            return;
        };
        let old_bmp = SelectObject(mem_dc, HGDIOBJ(dib.0));

        let mut alpha_buf = vec![198u8; (w * h) as usize];
        if !bits.is_null() {
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
            let mut cv = Canvas {
                pixels,
                alphas: &mut alpha_buf,
                w,
                h,
                scale,
            };
            // Bright frosted-glass base (~78% alpha) matching main Settings window
            cv.clear_glass(bg_card, 198);

            // Crisp square outer 1px border (zero outer rounding)
            cv.round_rect_alpha(
                RectF::new(0.5, 0.5, LOGICAL_W - 1.0, LOGICAL_H - 1.0),
                0.0,
                None,
                198,
                Some((Rgb(158, 164, 176), 1.0)),
            );

            // 1. Header: Monochrome borderless U badge + "UltiKey" + "v0.2" + (i)
            let badge = RectF::new(14.0, 13.0, 24.0, 24.0);
            cv.soft_shadow(badge, 3.0, 1.5, 4.0, 0.14);
            cv.round_rect_alpha(badge, 3.0, Some(Rgb(44, 46, 50)), 255, None);
            cv.round_rect_alpha(
                RectF::new(16.5, 15.5, 19.0, 19.0),
                2.0,
                Some(Rgb(20, 22, 26)),
                255,
                None,
            );
            let info_hover = hover == Some(HitId::InfoBtn);
            cv.circle(
                layout.info_btn.cx(),
                layout.info_btn.cy(),
                9.0,
                if info_hover { Some(surface_hover) } else { None },
                Some((text_muted, 1.15)),
            );

            // 2. Status bar strip (frosted white ~87% alpha + soft drop shadow)
            let strip = RectF::new(14.0, 48.0, LOGICAL_W - 28.0, 28.0);
            cv.soft_shadow(strip, 4.0, 1.5, 5.0, 0.10);
            cv.round_rect_alpha(strip, 4.0, Some(surface_white), 222, Some((border_col, 1.0)));
            let dot_col = match &toast {
                Some((_, false)) => danger_red,
                Some((_, true)) => ok_green,
                None if !cfg.enabled => danger_red,
                None => ok_green,
            };
            cv.circle(26.0, strip.cy(), 3.6, Some(dot_col), None);
            if toast.is_none() {
                let badge_ws = RectF::new(strip.right() - 88.0, strip.y + 4.0, 82.0, 20.0);
                cv.round_rect_alpha(badge_ws, 3.0, Some(bg_card), 216, Some((border_col, 1.0)));
            }

            cv.hline(14.0, LOGICAL_W - 14.0, 84.0, divider_col);

            // 3. Section: KIỂU GÕ (Telex / Simple Telex / VNI)
            let draw_pill = |cv: &mut Canvas<'_>, r: RectF, active: bool, hovered: bool| {
                cv.soft_shadow(r, 4.0, 1.5, 5.0, if active { 0.16 } else { 0.08 });
                let (fill, fill_a, stroke) = if active {
                    (if hovered { active_dark_hover } else { active_dark }, 252, None)
                } else {
                    (
                        if hovered { surface_hover } else { surface_white },
                        222,
                        Some((border_col, 1.0)),
                    )
                };
                cv.round_rect_alpha(r, 4.0, Some(fill), fill_a, stroke);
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
                cv.soft_shadow(r, 4.0, 2.0, 6.0, if active { 0.18 } else { 0.09 });
                let (fill, fill_a, stroke) = if active {
                    (if hovered { active_dark_hover } else { active_dark }, 252, None)
                } else {
                    (
                        if hovered { surface_hover } else { surface_white },
                        222,
                        Some((border_col, 1.0)),
                    )
                };
                cv.round_rect_alpha(r, 4.0, Some(fill), fill_a, stroke);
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
                    cv.round_rect_alpha(r, 4.0, Some(surface_hover), 220, None);
                }
            }
            icon_convert(&mut cv, 28.0, layout.act_tcvn3.cy(), text_secondary);
            icon_clipboard(&mut cv, 28.0, layout.act_vni_conv.cy(), text_secondary);
            icon_macro(&mut cv, 28.0, layout.act_macros.cy(), text_secondary);
            icon_logs(&mut cv, 28.0, layout.act_logs.cy(), text_secondary);

            cv.hline(14.0, LOGICAL_W - 14.0, 408.0, divider_col);

            // 7. Bottom 3-column dock
            if hover == Some(HitId::DockSettings) {
                cv.round_rect_alpha(layout.dock_settings, 4.0, Some(surface_hover), 220, None);
            }
            icon_gear(&mut cv, layout.dock_settings.cx(), layout.dock_settings.y + 15.0, text_secondary);

            if hover == Some(HitId::DockDoctor) {
                cv.round_rect_alpha(layout.dock_doctor, 4.0, Some(surface_hover), 220, None);
            }
            icon_shield(&mut cv, layout.dock_doctor.cx(), layout.dock_doctor.y + 15.0, text_secondary);

            cv.round_rect_alpha(
                layout.dock_exit,
                4.0,
                Some(if hover == Some(HitId::DockExit) {
                    danger_bg_hover
                } else {
                    danger_bg
                }),
                220,
                None,
            );
            icon_power(&mut cv, layout.dock_exit.cx(), layout.dock_exit.y + 15.0, danger_red);
        }

        // Composite all razor-sharp Segoe UI text through a grayscale coverage mask with exact
        // Porter-Duff src_over alpha (zero bright halos on frosted glass), then premultiply for DWM.
        let mask_dc = CreateCompatibleDC(Some(hdc));
        let mut mask_bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let mask_dib = if !mask_dc.0.is_null() {
            CreateDIBSection(Some(mask_dc), &bmi, DIB_RGB_COLORS, &mut mask_bits, None, 0).ok()
        } else {
            None
        };
        if !bits.is_null()
            && let Some(mdib) = mask_dib
            && !mask_bits.is_null()
        {
            let old_mask = SelectObject(mask_dc, HGDIOBJ(mdib.0));
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
            let mask_px = std::slice::from_raw_parts_mut(mask_bits as *mut u32, (w * h) as usize);

            let mut draw_text = |r: RectF, text: &str, size_px: f32, weight: i32, col: Rgb, flags: u32| {
                draw_text_glass(
                    mask_dc,
                    mask_px,
                    pixels,
                    &mut alpha_buf,
                    w,
                    h,
                    scale,
                    r,
                    text,
                    size_px,
                    weight,
                    col,
                    flags,
                );
            };

            let center_f = (DT_CENTER | DT_VCENTER | DT_SINGLELINE).0;
            let left_f = (DT_LEFT | DT_VCENTER | DT_SINGLELINE).0;
            let right_f = (DT_RIGHT | DT_VCENTER | DT_SINGLELINE).0;

            // Header text
            draw_text(RectF::new(14.0, 12.0, 24.0, 25.0), "U", 14.0, FW_BOLD.0 as i32, surface_white, center_f);
            draw_text(RectF::new(46.0, 12.0, 140.0, 26.0), "UltiKey", 16.0, FW_BOLD.0 as i32, text_primary, left_f);
            draw_text(RectF::new(200.0, 14.0, 62.0, 22.0), "v0.2", 12.0, FW_NORMAL.0 as i32, text_muted, right_f);
            draw_text(layout.info_btn, "i", 12.0, FW_SEMIBOLD.0 as i32, text_muted, center_f);

            // Status strip text
            let strip = RectF::new(14.0, 48.0, LOGICAL_W - 28.0, 28.0);
            if let Some((msg, ok)) = &toast {
                draw_text(
                    RectF::new(36.0, strip.y, strip.w - 26.0, strip.h),
                    msg,
                    12.0,
                    FW_SEMIBOLD.0 as i32,
                    if *ok { text_primary } else { danger_red },
                    left_f,
                );
            } else {
                let status_txt = if cfg.enabled {
                    "Windows TSF · Sẵn sàng"
                } else {
                    "Windows TSF · Đang tạm tắt"
                };
                draw_text(
                    RectF::new(36.0, strip.y, 156.0, strip.h),
                    status_txt,
                    12.0,
                    FW_SEMIBOLD.0 as i32,
                    if cfg.enabled { text_primary } else { danger_red },
                    left_f,
                );
                draw_text(
                    RectF::new(strip.right() - 88.0, strip.y + 4.0, 82.0, 20.0),
                    "Win + Space",
                    11.0,
                    FW_SEMIBOLD.0 as i32,
                    text_secondary,
                    center_f,
                );
            }

            // KIỂU GÕ section
            draw_text(RectF::new(14.0, 88.0, 120.0, 16.0), "KIỂU GÕ", 11.0, FW_BOLD.0 as i32, text_muted, left_f);
            let method_hint = match cfg.method {
                InputMethod::Telex => "Gõ kiểu Telex",
                InputMethod::SimpleTelex => "Simple Telex",
                InputMethod::Vni => "Gõ kiểu VNI",
            };
            draw_text(RectF::new(140.0, 88.0, LOGICAL_W - 154.0, 16.0), method_hint, 11.5, FW_NORMAL.0 as i32, text_muted, right_f);
            draw_text(
                layout.method_telex,
                "Telex",
                12.5,
                FW_SEMIBOLD.0 as i32,
                if cfg.method == InputMethod::Telex { surface_white } else { text_primary },
                center_f,
            );
            draw_text(
                layout.method_simple_telex,
                "Simple Telex",
                12.0,
                FW_SEMIBOLD.0 as i32,
                if cfg.method == InputMethod::SimpleTelex { surface_white } else { text_primary },
                center_f,
            );
            draw_text(
                layout.method_vni,
                "VNI",
                12.5,
                FW_SEMIBOLD.0 as i32,
                if cfg.method == InputMethod::Vni { surface_white } else { text_primary },
                center_f,
            );

            // QUY TẮC BỎ DẤU section
            draw_text(RectF::new(14.0, 142.0, 140.0, 16.0), "QUY TẮC BỎ DẤU", 11.0, FW_BOLD.0 as i32, text_muted, left_f);
            let tone_hint = match cfg.tone_style {
                ToneStyle::Modern => "hoà, thuý",
                ToneStyle::Classic => "hòa, thúy",
            };
            draw_text(RectF::new(160.0, 142.0, LOGICAL_W - 174.0, 16.0), tone_hint, 11.5, FW_NORMAL.0 as i32, text_muted, right_f);
            draw_text(
                layout.tone_modern,
                "Kiểu mới",
                12.5,
                FW_SEMIBOLD.0 as i32,
                if cfg.tone_style == ToneStyle::Modern { surface_white } else { text_primary },
                center_f,
            );
            draw_text(
                layout.tone_classic,
                "Kiểu cũ",
                12.5,
                FW_SEMIBOLD.0 as i32,
                if cfg.tone_style == ToneStyle::Classic { surface_white } else { text_primary },
                center_f,
            );

            // 3 Feature tile labels
            draw_text(
                RectF::new(layout.tile_english.x, layout.tile_english.y + 37.0, layout.tile_english.w, 20.0),
                "Tiếng Anh",
                11.5,
                FW_SEMIBOLD.0 as i32,
                if cfg.auto_restore_english { surface_white } else { text_primary },
                center_f,
            );
            draw_text(
                RectF::new(layout.tile_quick_telex.x, layout.tile_quick_telex.y + 37.0, layout.tile_quick_telex.w, 20.0),
                "Quick Telex",
                11.5,
                FW_SEMIBOLD.0 as i32,
                if cfg.quick_telex { surface_white } else { text_primary },
                center_f,
            );
            draw_text(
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
                RectF::new(layout.dock_settings.x, layout.dock_settings.y + 25.0, layout.dock_settings.w, 16.0),
                "Cài đặt",
                11.5,
                FW_NORMAL.0 as i32,
                text_secondary,
                center_f,
            );
            draw_text(
                RectF::new(layout.dock_doctor.x, layout.dock_doctor.y + 25.0, layout.dock_doctor.w, 16.0),
                "TSF Doctor",
                11.5,
                FW_NORMAL.0 as i32,
                text_secondary,
                center_f,
            );
            draw_text(
                RectF::new(layout.dock_exit.x, layout.dock_exit.y + 25.0, layout.dock_exit.w, 16.0),
                "Thoát",
                11.5,
                FW_SEMIBOLD.0 as i32,
                danger_red,
                center_f,
            );

            SelectObject(mask_dc, old_mask);
            let _ = DeleteObject(HGDIOBJ(mdib.0));
        }
        if !mask_dc.0.is_null() {
            let _ = DeleteDC(mask_dc);
        }

        // Premultiply RGB by alpha for Windows DWM 32-bit glass composition
        if !bits.is_null() {
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
            for (px, &a_u8) in pixels.iter_mut().zip(alpha_buf.iter()) {
                let p = *px;
                let a = a_u8 as u32;
                let r = (p >> 16) & 0xFF;
                let g = (p >> 8) & 0xFF;
                let b = p & 0xFF;
                let pr = (r * a + 127) / 255;
                let pg = (g * a + 127) / 255;
                let pb = (b * a + 127) / 255;
                *px = (a << 24) | (pr << 16) | (pg << 8) | pb;
            }
        }

        let _ = BitBlt(hdc, 0, 0, w, h, Some(mem_dc), 0, 0, SRCCOPY);

        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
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
            if let Ok(mut cfg) = st.shared_cfg.lock() {
                f(&mut cfg);
                if cfg.save(&st.cfg_path).is_ok() {
                    st.cfg_mtime = fs::metadata(&st.cfg_path).and_then(|m| m.modified()).ok();
                }
            }
            pending_events.push(FlyoutEvent::ConfigChanged);
            pending_events.push(FlyoutEvent::StatusNote(note));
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
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    if let Some(cb) = callback {
        for ev in pending_events {
            cb(ev);
        }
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
            paint_flyout(hwnd);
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
                let lx = raw_x / st.dpi_scale;
                let ly = raw_y / st.dpi_scale;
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
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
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
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let is_interactive = FLYOUT
                .lock()
                .ok()
                .and_then(|g| g.as_ref().and_then(|s| s.hover))
                .is_some();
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
                g.as_ref()
                    .and_then(|st| Layout::compute().hit_test(raw_x / st.dpi_scale, raw_y / st.dpi_scale))
            });
            if let Some(id) = hit {
                handle_click(hwnd, id);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
