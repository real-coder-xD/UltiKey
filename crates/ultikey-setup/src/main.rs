// Rust | crates/ultikey-setup/src/main.rs | Anti-aliased 5px Rounded Layered Installer GUI (UltiKeySetup.exe)
#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use ultikey_setup::installer::{INSTALL_DIR, InstallOptions, perform_install, perform_uninstall};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, FF_SWISS, FW_BOLD, FW_NORMAL,
    FW_SEMIBOLD, GetDC, GetDeviceCaps, HBITMAP, HFONT, HGDIOBJ, LOGPIXELSY, OUT_DEFAULT_PRECIS,
    ReleaseDC, ScreenToClient, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DI_NORMAL, DefWindowProcW, DestroyWindow, DispatchMessageW, DrawIconEx,
    GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowRect, HICON, HTCLIENT, HTCAPTION,
    HTTRANSPARENT, ICON_BIG, ICON_SMALL, IDC_ARROW, IDC_HAND, IMAGE_ICON, LR_DEFAULTSIZE,
    LR_SHARED, LoadCursorW, LoadImageW, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_MINIMIZE, SW_SHOW, SendMessageW, SetCursor,
    SetForegroundWindow, ShowWindow, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WM_APP,
    WM_CLOSE, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCLBUTTONDOWN, WM_NCHITTEST, WM_SETCURSOR, WM_SETICON, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_TOPMOST, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};
use windows_core::PCWSTR;

const WINDOW_CLASS: &str = "UltiKeySetupWizardLayeredClass";
const WINDOW_TITLE: &str = "Cài đặt UltiKey v0.2 — Bộ gõ tiếng Việt";
const WM_SETUP_PROGRESS: u32 = WM_APP + 10;
const WM_SETUP_DONE: u32 = WM_APP + 11;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

const CARD_W: f32 = 500.0;
const CARD_H: f32 = 384.0;
const SHADOW_PAD: f32 = 10.0;
const CANVAS_W: f32 = CARD_W + SHADOW_PAD * 2.0;
const CANVAS_H: f32 = CARD_H + SHADOW_PAD * 2.0;
const CORNER_RADIUS: f32 = 5.0;
const TITLEBAR_H: f32 = 36.0;

enum WorkerMsg {
    Progress(u32, String),
    Done {
        is_install: bool,
        result: Result<String, String>,
    },
}

static WORKER_QUEUE: Mutex<Vec<WorkerMsg>> = Mutex::new(Vec::new());
static SETUP_BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitId {
    TitleBar,
    BtnMin,
    BtnClose,
    ChkShortcuts,
    ChkAutostart,
    ChkLaunch,
    BtnInstall,
    BtnUninstall,
    BtnCloseFooter,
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
}

struct Layout {
    card: RectF,
    titlebar: RectF,
    btn_min: RectF,
    btn_close: RectF,
    chk_shortcuts: RectF,
    chk_autostart: RectF,
    chk_launch: RectF,
    progress: RectF,
    status: RectF,
    btn_install: RectF,
    btn_uninstall: RectF,
    btn_close_footer: RectF,
}

impl Layout {
    fn compute() -> Self {
        let ox = SHADOW_PAD;
        let oy = SHADOW_PAD;
        let pad_x = 24.0;
        let inner_w = CARD_W - pad_x * 2.0; // 452
        Self {
            card: RectF::new(ox, oy, CARD_W, CARD_H),
            titlebar: RectF::new(ox, oy, CARD_W, TITLEBAR_H),
            btn_min: RectF::new(ox + CARD_W - 88.0, oy, 44.0, TITLEBAR_H),
            btn_close: RectF::new(ox + CARD_W - 44.0, oy, 44.0, TITLEBAR_H),
            chk_shortcuts: RectF::new(ox + pad_x, oy + 162.0, inner_w, 26.0),
            chk_autostart: RectF::new(ox + pad_x, oy + 192.0, inner_w, 26.0),
            chk_launch: RectF::new(ox + pad_x, oy + 222.0, inner_w, 26.0),
            progress: RectF::new(ox + pad_x, oy + 264.0, inner_w, 10.0),
            status: RectF::new(ox + pad_x, oy + 284.0, inner_w, 34.0),
            btn_install: RectF::new(ox + pad_x, oy + 328.0, 160.0, 36.0),
            btn_uninstall: RectF::new(ox + pad_x + 172.0, oy + 328.0, 120.0, 36.0),
            btn_close_footer: RectF::new(ox + CARD_W - pad_x - 96.0, oy + 328.0, 96.0, 36.0),
        }
    }

    fn hit_test(&self, lx: f32, ly: f32) -> Option<HitId> {
        if self.btn_close.contains(lx, ly) {
            return Some(HitId::BtnClose);
        }
        if self.btn_min.contains(lx, ly) {
            return Some(HitId::BtnMin);
        }
        if self.titlebar.contains(lx, ly) {
            return Some(HitId::TitleBar);
        }
        if self.chk_shortcuts.contains(lx, ly) {
            return Some(HitId::ChkShortcuts);
        }
        if self.chk_autostart.contains(lx, ly) {
            return Some(HitId::ChkAutostart);
        }
        if self.chk_launch.contains(lx, ly) {
            return Some(HitId::ChkLaunch);
        }
        if self.btn_install.contains(lx, ly) {
            return Some(HitId::BtnInstall);
        }
        if self.btn_uninstall.contains(lx, ly) {
            return Some(HitId::BtnUninstall);
        }
        if self.btn_close_footer.contains(lx, ly) {
            return Some(HitId::BtnCloseFooter);
        }
        None
    }
}

struct SetupUi {
    hwnd: HWND,
    dpi_scale: f32,
    already_installed: bool,
    chk_shortcuts: bool,
    chk_autostart: bool,
    chk_launch: bool,
    progress_pct: u32,
    status_text: String,
    hover: Option<HitId>,
    pressed: Option<HitId>,
    tracking_mouse: bool,
    icon_small: Option<HICON>,
    font_caption: HFONT,
    font_title: HFONT,
    font_regular: HFONT,
    font_bold: HFONT,
}

thread_local! {
    static UI: RefCell<Option<SetupUi>> = const { RefCell::new(None) };
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_dpi_scale() -> f32 {
    unsafe {
        let dc = GetDC(None);
        let dpi = GetDeviceCaps(Some(dc), LOGPIXELSY);
        let _ = ReleaseDC(None, dc);
        let d = if dpi > 0 { dpi } else { 96 };
        (d as f32 / 96.0).clamp(1.0, 2.5)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialogKind {
    Success,
    Error,
    ConfirmUninstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DlgHit {
    TitleBar,
    BtnClose,
    BtnPrimary,
    BtnSecondary,
}

struct ThemedDialogState {
    hwnd: HWND,
    dpi_scale: f32,
    title: String,
    body: String,
    kind: DialogKind,
    hover: Option<DlgHit>,
    pressed: Option<DlgHit>,
    tracking: bool,
    accepted: bool,
    closed: bool,
    icon_small: Option<HICON>,
    font_caption: HFONT,
    font_body: HFONT,
    font_bold: HFONT,
}

thread_local! {
    static DLG_STATE: RefCell<Option<ThemedDialogState>> = const { RefCell::new(None) };
}

static DLG_CLASS_REG: AtomicBool = AtomicBool::new(false);
const DLG_CLASS: &str = "UltiKeySetupThemedDialogClass";
const DLG_CARD_W: f32 = 436.0;
const DLG_CARD_H: f32 = 196.0;
const DLG_CANVAS_W: f32 = DLG_CARD_W + SHADOW_PAD * 2.0;
const DLG_CANVAS_H: f32 = DLG_CARD_H + SHADOW_PAD * 2.0;

struct DlgLayout {
    card: RectF,
    titlebar: RectF,
    btn_close: RectF,
    badge_cx: f32,
    badge_cy: f32,
    body_rect: RectF,
    btn_primary: RectF,
    btn_secondary: Option<RectF>,
}

impl DlgLayout {
    fn compute(kind: DialogKind) -> Self {
        let ox = SHADOW_PAD;
        let oy = SHADOW_PAD;
        let btn_y = oy + DLG_CARD_H - 50.0;
        let (btn_primary, btn_secondary) = match kind {
            DialogKind::ConfirmUninstall => (
                RectF::new(ox + DLG_CARD_W - 22.0 - 112.0, btn_y, 112.0, 34.0),
                Some(RectF::new(
                    ox + DLG_CARD_W - 22.0 - 112.0 - 10.0 - 92.0,
                    btn_y,
                    92.0,
                    34.0,
                )),
            ),
            DialogKind::Success | DialogKind::Error => (
                RectF::new(ox + DLG_CARD_W - 22.0 - 104.0, btn_y, 104.0, 34.0),
                None,
            ),
        };
        Self {
            card: RectF::new(ox, oy, DLG_CARD_W, DLG_CARD_H),
            titlebar: RectF::new(ox, oy, DLG_CARD_W, TITLEBAR_H),
            btn_close: RectF::new(ox + DLG_CARD_W - 44.0, oy, 44.0, TITLEBAR_H),
            badge_cx: ox + 42.0,
            badge_cy: oy + 84.0,
            body_rect: RectF::new(ox + 74.0, oy + 56.0, DLG_CARD_W - 96.0, 74.0),
            btn_primary,
            btn_secondary,
        }
    }

    fn hit_test(&self, lx: f32, ly: f32) -> Option<DlgHit> {
        if self.btn_close.contains(lx, ly) {
            return Some(DlgHit::BtnClose);
        }
        if self.titlebar.contains(lx, ly) {
            return Some(DlgHit::TitleBar);
        }
        if self.btn_primary.contains(lx, ly) {
            return Some(DlgHit::BtnPrimary);
        }
        if let Some(sec) = self.btn_secondary
            && sec.contains(lx, ly)
        {
            return Some(DlgHit::BtnSecondary);
        }
        None
    }
}

fn draw_circle_aa(
    pixels: &mut [u8],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    r: f32,
    rgb: (u8, u8, u8),
) {
    let x0 = (cx - r - 2.0).floor().max(0.0) as i32;
    let y0 = (cy - r - 2.0).floor().max(0.0) as i32;
    let x1 = (cx + r + 2.0).ceil().min(w as f32) as i32;
    let y1 = (cy + r + 2.0).ceil().min(h as f32) as i32;
    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let d = (fx - cx).hypot(fy - cy) - r;
            let cov = smooth_cov(d);
            if cov > 0.001 {
                let off = ((py as usize) * (w as usize) + (px as usize)) * 4;
                blend_rgb(&mut pixels[off..off + 4], rgb, cov);
            }
        }
    }
}

fn render_themed_dialog(d: &ThemedDialogState) {
    let scale = d.dpi_scale;
    let w = (DLG_CANVAS_W * scale).round() as i32;
    let h = (DLG_CANVAS_H * scale).round() as i32;
    let layout = DlgLayout::compute(d.kind);

    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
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

        let card_cx = (layout.card.x + layout.card.w * 0.5) * scale;
        let card_cy = (layout.card.y + layout.card.h * 0.5) * scale;
        let card_hx = layout.card.w * 0.5 * scale - 0.5;
        let card_hy = layout.card.h * 0.5 * scale - 0.5;
        let card_r = CORNER_RADIUS * scale;
        let border_w = 1.0 * scale;
        let title_bottom_y = (layout.card.y + TITLEBAR_H) * scale;
        let footer_top_y = (layout.card.y + DLG_CARD_H - 60.0) * scale;
        let close_x0 = layout.btn_close.x * scale;

        let close_hot = d.hover == Some(DlgHit::BtnClose);
        let close_down = d.pressed == Some(DlgHit::BtnClose);
        let close_rgb = if close_down {
            (196u8, 16u8, 30u8)
        } else {
            (232u8, 17u8, 35u8)
        };
        let bg_body = (255u8, 255u8, 255u8);
        let bg_title = (248u8, 250u8, 252u8);
        let bg_footer = (246u8, 247u8, 250u8);
        let border_rgb = (206u8, 214u8, 224u8);
        let divider_rgb = (228u8, 234u8, 240u8);

        for py in 0..h {
            let fy = py as f32 + 0.5;
            for px in 0..w {
                let fx = px as f32 + 0.5;
                let idx = (py as usize) * (w as usize) + (px as usize);
                let off = idx * 4;

                let d_card = rounded_box_sdf(fx, fy, card_cx, card_cy, card_hx, card_hy, card_r);
                let cov_card = smooth_cov(d_card);

                let d_sh = rounded_box_sdf(
                    fx,
                    fy,
                    card_cx,
                    card_cy + 2.0 * scale,
                    card_hx,
                    card_hy,
                    card_r,
                );
                let sh_radius = 7.5 * scale;

                if cov_card <= 0.001 {
                    if d_sh < sh_radius {
                        let t = (1.0 - d_sh.max(0.0) / sh_radius).clamp(0.0, 1.0);
                        let sa = (t * t * 48.0).round().clamp(0.0, 48.0) as u8;
                        pixels[off] = 18;
                        pixels[off + 1] = 15;
                        pixels[off + 2] = 12;
                        pixels[off + 3] = 255;
                        alpha_mask[idx] = sa;
                    } else {
                        pixels[off..off + 4].fill(0);
                        alpha_mask[idx] = 0;
                    }
                    continue;
                }

                let in_title = fy < title_bottom_y;
                let in_footer = fy >= footer_top_y;
                let in_close = in_title && fx >= close_x0;

                let (r, g, b) = if in_close && close_hot {
                    close_rgb
                } else {
                    let base = if in_title {
                        bg_title
                    } else if in_footer {
                        bg_footer
                    } else {
                        bg_body
                    };
                    let inner_cov = smooth_cov(d_card + border_w);
                    let mut rr = (border_rgb.0 as f32 + (base.0 as f32 - border_rgb.0 as f32) * inner_cov)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    let mut gg = (border_rgb.1 as f32 + (base.1 as f32 - border_rgb.1 as f32) * inner_cov)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    let mut bb = (border_rgb.2 as f32 + (base.2 as f32 - border_rgb.2 as f32) * inner_cov)
                        .round()
                        .clamp(0.0, 255.0) as u8;

                    if inner_cov > 0.5
                        && ((fy - title_bottom_y).abs() <= 0.55 * scale
                            || (fy - footer_top_y).abs() <= 0.55 * scale)
                    {
                        rr = divider_rgb.0;
                        gg = divider_rgb.1;
                        bb = divider_rgb.2;
                    }
                    (rr, gg, bb)
                };

                let sh_alpha = if d_sh < sh_radius {
                    let t = (1.0 - d_sh.max(0.0) / sh_radius).clamp(0.0, 1.0);
                    t * t * (48.0 / 255.0)
                } else {
                    0.0
                };
                let out_a = cov_card + sh_alpha * (1.0 - cov_card);
                let weight = if out_a > 1e-4 { cov_card / out_a } else { 1.0 };
                pixels[off] = (18.0 * (1.0 - weight) + b as f32 * weight).round().clamp(0.0, 255.0) as u8;
                pixels[off + 1] = (15.0 * (1.0 - weight) + g as f32 * weight).round().clamp(0.0, 255.0) as u8;
                pixels[off + 2] = (12.0 * (1.0 - weight) + r as f32 * weight).round().clamp(0.0, 255.0) as u8;
                pixels[off + 3] = 255;
                alpha_mask[idx] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }

        // Close [×] glyph
        let cls_cx = (layout.btn_close.x + layout.btn_close.w * 0.5) * scale;
        let cls_cy = (layout.btn_close.y + layout.btn_close.h * 0.5) * scale;
        let cls_half = 4.6 * scale;
        let cls_col = if close_hot { (255, 255, 255) } else { (51, 65, 85) };
        draw_line_aa(pixels, w, h, cls_cx - cls_half, cls_cy - cls_half, cls_cx + cls_half, cls_cy + cls_half, 1.3 * scale, cls_col);
        draw_line_aa(pixels, w, h, cls_cx + cls_half, cls_cy - cls_half, cls_cx - cls_half, cls_cy + cls_half, 1.3 * scale, cls_col);

        // Status circular badge matching brand indigo (#656FAA) or crimson (#D62228)
        let bcx = layout.badge_cx * scale;
        let bcy = layout.badge_cy * scale;
        let br = 17.5 * scale;
        match d.kind {
            DialogKind::Success => {
                draw_circle_aa(pixels, w, h, bcx, bcy, br, (101, 111, 170));
                draw_line_aa(pixels, w, h, bcx - 6.8 * scale, bcy + 0.5 * scale, bcx - 1.8 * scale, bcy + 5.6 * scale, 2.2 * scale, (255, 255, 255));
                draw_line_aa(pixels, w, h, bcx - 1.8 * scale, bcy + 5.6 * scale, bcx + 7.2 * scale, bcy - 5.2 * scale, 2.2 * scale, (255, 255, 255));
            }
            DialogKind::Error => {
                draw_circle_aa(pixels, w, h, bcx, bcy, br, (214, 34, 40));
                draw_line_aa(pixels, w, h, bcx, bcy - 7.0 * scale, bcx, bcy + 2.2 * scale, 2.4 * scale, (255, 255, 255));
                draw_circle_aa(pixels, w, h, bcx, bcy + 6.8 * scale, 1.6 * scale, (255, 255, 255));
            }
            DialogKind::ConfirmUninstall => {
                draw_circle_aa(pixels, w, h, bcx, bcy, br, (101, 111, 170));
                draw_line_aa(pixels, w, h, bcx, bcy - 7.0 * scale, bcx, bcy + 2.2 * scale, 2.4 * scale, (255, 255, 255));
                draw_circle_aa(pixels, w, h, bcx, bcy + 6.8 * scale, 1.6 * scale, (255, 255, 255));
            }
        }

        // Primary & optional Secondary buttons
        let (pri_fill, pri_border) = match d.kind {
            DialogKind::ConfirmUninstall | DialogKind::Error => {
                if d.pressed == Some(DlgHit::BtnPrimary) {
                    ((172, 24, 30), (144, 18, 24))
                } else if d.hover == Some(DlgHit::BtnPrimary) {
                    ((192, 28, 34), (160, 22, 28))
                } else {
                    ((214, 34, 40), (176, 26, 32))
                }
            }
            DialogKind::Success => {
                if d.pressed == Some(DlgHit::BtnPrimary) {
                    ((62, 74, 130), (48, 58, 108))
                } else if d.hover == Some(DlgHit::BtnPrimary) {
                    ((75, 88, 150), (62, 74, 130))
                } else {
                    ((101, 111, 170), (75, 88, 150))
                }
            }
        };
        draw_rounded_rect_shadow(pixels, w, h, layout.btn_primary, scale, 5.0, 1.5, 5.0, 0.14);
        draw_rounded_rect(pixels, w, h, layout.btn_primary, scale, 5.0, pri_fill, Some(pri_border));

        if let Some(sec_r) = layout.btn_secondary {
            let (fill, border) = if d.pressed == Some(DlgHit::BtnSecondary) {
                ((226, 232, 240), (168, 180, 196))
            } else if d.hover == Some(DlgHit::BtnSecondary) {
                ((241, 245, 249), (180, 192, 206))
            } else {
                ((255, 255, 255), (206, 214, 224))
            };
            draw_rounded_rect_shadow(pixels, w, h, sec_r, scale, 5.0, 1.0, 3.5, 0.08);
            draw_rounded_rect(pixels, w, h, sec_r, scale, 5.0, fill, Some(border));
        }

        // Titlebar embedded icon
        if let Some(ic) = d.icon_small {
            let ix = ((layout.card.x + 12.0) * scale).round() as i32;
            let iy = ((layout.card.y + (TITLEBAR_H - 18.0) * 0.5) * scale).round() as i32;
            let isz = (18.0 * scale).round() as i32;
            let _ = DrawIconEx(mem_dc, ix, iy, ic, isz, isz, 0, None, DI_NORMAL);
        }

        let _ = SetBkMode(mem_dc, TRANSPARENT);
        draw_text_rect(
            mem_dc,
            d.font_caption,
            0x003B_291E,
            RectF::new(layout.card.x + 36.0, layout.card.y, DLG_CARD_W - 88.0, TITLEBAR_H),
            scale,
            &d.title,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_text_rect(
            mem_dc,
            d.font_body,
            0x002A_170F,
            layout.body_rect,
            scale,
            &d.body,
            DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
        );
        let pri_text = match d.kind {
            DialogKind::Success => "Hoàn tất",
            DialogKind::Error => "Đóng",
            DialogKind::ConfirmUninstall => "Gỡ cài đặt",
        };
        draw_text_rect(
            mem_dc,
            d.font_bold,
            0x00FF_FFFF,
            layout.btn_primary,
            scale,
            pri_text,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        if let Some(sec_r) = layout.btn_secondary {
            draw_text_rect(
                mem_dc,
                d.font_body,
                0x002A_170F,
                sec_r,
                scale,
                "Hủy",
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }

        // Re-apply SDF alpha mask + premultiply RGB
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

        let mut wr = RECT::default();
        let _ = GetWindowRect(d.hwnd, &mut wr);
        let pt_dst = POINT { x: wr.left, y: wr.top };
        let pt_src = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let _ = UpdateLayeredWindow(
            d.hwnd,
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
    }
}

fn repaint_dialog() {
    DLG_STATE.with(|c| {
        if let Some(d) = c.borrow().as_ref() {
            render_themed_dialog(d);
        }
    });
}

unsafe extern "system" fn dlg_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let (scale, kind) = DLG_STATE.with(|c| {
                c.borrow()
                    .as_ref()
                    .map(|d| (d.dpi_scale, d.kind))
                    .unwrap_or((1.0, DialogKind::Success))
            });
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
            if DlgLayout::compute(kind)
                .card
                .contains(pt.x as f32 / scale, pt.y as f32 / scale)
            {
                LRESULT(HTCLIENT as isize)
            } else {
                LRESULT(HTTRANSPARENT as isize)
            }
        }
        WM_SETCURSOR => {
            let is_hand = DLG_STATE.with(|c| {
                let Some((scale, kind)) = c.borrow().as_ref().map(|d| (d.dpi_scale, d.kind)) else {
                    return false;
                };
                let mut pt = POINT::default();
                let _ = unsafe { GetCursorPos(&mut pt) };
                let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
                matches!(
                    DlgLayout::compute(kind).hit_test(pt.x as f32 / scale, pt.y as f32 / scale),
                    Some(DlgHit::BtnClose | DlgHit::BtnPrimary | DlgHit::BtnSecondary)
                )
            });
            unsafe {
                if let Ok(cur) = LoadCursorW(None, if is_hand { IDC_HAND } else { IDC_ARROW }) {
                    SetCursor(Some(cur));
                }
            }
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let mut changed = false;
            DLG_STATE.with(|c| {
                if let Some(d) = c.borrow_mut().as_mut() {
                    if !d.tracking {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = unsafe { TrackMouseEvent(&mut tme) };
                        d.tracking = true;
                    }
                    let (lx, ly) = client_logical_point(lparam, d.dpi_scale);
                    let hit = DlgLayout::compute(d.kind).hit_test(lx, ly);
                    if hit != d.hover {
                        d.hover = hit;
                        changed = true;
                    }
                }
            });
            if changed {
                repaint_dialog();
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            let mut changed = false;
            DLG_STATE.with(|c| {
                if let Some(d) = c.borrow_mut().as_mut() {
                    d.tracking = false;
                    if d.hover.is_some() || d.pressed.is_some() {
                        d.hover = None;
                        d.pressed = None;
                        changed = true;
                    }
                }
            });
            if changed {
                repaint_dialog();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let hit = DLG_STATE.with(|c| {
                c.borrow_mut().as_mut().and_then(|d| {
                    let (lx, ly) = client_logical_point(lparam, d.dpi_scale);
                    let h = DlgLayout::compute(d.kind).hit_test(lx, ly);
                    if h != Some(DlgHit::TitleBar) {
                        d.pressed = h;
                    }
                    h
                })
            });
            if hit == Some(DlgHit::TitleBar) {
                unsafe {
                    let _ = ReleaseCapture();
                    SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        Some(WPARAM(HTCAPTION as usize)),
                        Some(LPARAM(0)),
                    );
                }
            } else if hit.is_some() {
                repaint_dialog();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let act = DLG_STATE.with(|c| {
                c.borrow_mut().as_mut().and_then(|d| {
                    let prev = d.pressed.take();
                    let (lx, ly) = client_logical_point(lparam, d.dpi_scale);
                    let cur = DlgLayout::compute(d.kind).hit_test(lx, ly);
                    if prev.is_some() && prev == cur {
                        cur
                    } else {
                        None
                    }
                })
            });
            repaint_dialog();
            match act {
                Some(DlgHit::BtnPrimary) => {
                    DLG_STATE.with(|c| {
                        if let Some(d) = c.borrow_mut().as_mut() {
                            d.accepted = true;
                            d.closed = true;
                        }
                    });
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                Some(DlgHit::BtnSecondary | DlgHit::BtnClose) => {
                    DLG_STATE.with(|c| {
                        if let Some(d) = c.borrow_mut().as_mut() {
                            d.accepted = false;
                            d.closed = true;
                        }
                    });
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_RETURN.0 || vk == VK_ESCAPE.0 {
                DLG_STATE.with(|c| {
                    if let Some(d) = c.borrow_mut().as_mut() {
                        d.accepted = vk == VK_RETURN.0;
                        d.closed = true;
                    }
                });
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            DLG_STATE.with(|c| {
                if let Some(d) = c.borrow_mut().as_mut() {
                    d.closed = true;
                }
            });
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Show a modal 5px anti-aliased rounded layered dialog matching UltiKey's brand indigo theme.
/// Returns `true` if the user clicked the primary action button (or pressed Enter).
fn show_themed_dialog(parent: Option<HWND>, title: &str, body: &str, kind: DialogKind) -> bool {
    let Ok(hmod) = (unsafe { GetModuleHandleW(None) }) else {
        return false;
    };
    let hinst: HINSTANCE = hmod.into();
    let cls_w = to_wide_null(DLG_CLASS);
    if !DLG_CLASS_REG.swap(true, Ordering::SeqCst) {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(dlg_wndproc),
            hInstance: hinst,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
            lpszClassName: PCWSTR(cls_w.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }
    }

    let scale = get_dpi_scale();
    let w = (DLG_CANVAS_W * scale).round() as i32;
    let h = (DLG_CANVAS_H * scale).round() as i32;

    let (x, y) = if let Some(p) = parent {
        let mut pr = RECT::default();
        if unsafe { GetWindowRect(p, &mut pr) }.is_ok() {
            (
                pr.left + ((pr.right - pr.left) - w) / 2,
                pr.top + ((pr.bottom - pr.top) - h) / 2,
            )
        } else {
            let sx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
            let sy = unsafe { GetSystemMetrics(SM_CYSCREEN) };
            ((sx - w) / 2, (sy - h) / 2)
        }
    } else {
        let sx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let sy = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        ((sx - w) / 2, (sy - h) / 2)
    };

    let title_w = to_wide_null(title);
    let ex_style = if parent.is_none() {
        WS_EX_LAYERED | WS_EX_TOPMOST
    } else {
        WS_EX_LAYERED
    };
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP | WS_SYSMENU,
            x.max(16),
            y.max(16),
            w,
            h,
            parent,
            None,
            Some(hinst),
            None,
        )
    }) else {
        return false;
    };

    let icon_px = (18.0 * scale).round() as i32;
    let icon_small = unsafe {
        LoadImageW(
            Some(hinst),
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            icon_px,
            icon_px,
            LR_SHARED,
        )
        .ok()
        .map(|hh| HICON(hh.0))
    };

    let state = ThemedDialogState {
        hwnd,
        dpi_scale: scale,
        title: title.to_string(),
        body: body.to_string(),
        kind,
        hover: None,
        pressed: None,
        tracking: false,
        accepted: false,
        closed: false,
        icon_small,
        font_caption: make_font(12.5, FW_NORMAL.0 as i32, scale),
        font_body: make_font(13.5, FW_NORMAL.0 as i32, scale),
        font_bold: make_font(13.5, FW_SEMIBOLD.0 as i32, scale),
    };
    render_themed_dialog(&state);
    DLG_STATE.with(|c| *c.borrow_mut() = Some(state));

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut msg = MSG::default();
        while DLG_STATE.with(|c| c.borrow().as_ref().is_some_and(|d| !d.closed))
            && GetMessageW(&mut msg, None, 0, 0).0 > 0
        {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    DLG_STATE.with(|c| {
        if let Some(d) = c.borrow_mut().take() {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(d.font_caption.0));
                let _ = DeleteObject(HGDIOBJ(d.font_body.0));
                let _ = DeleteObject(HGDIOBJ(d.font_bold.0));
            }
            d.accepted
        } else {
            false
        }
    })
}

fn show_msg(parent: Option<HWND>, title: &str, body: &str, is_error: bool) {
    let kind = if is_error {
        DialogKind::Error
    } else {
        DialogKind::Success
    };
    let _ = show_themed_dialog(parent, title, body, kind);
}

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
fn segment_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 1e-6 {
        ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = px - (ax + vx * t);
    let dy = py - (ay + vy * t);
    (dx * dx + dy * dy).sqrt()
}

#[inline]
fn blend_rgb(dst: &mut [u8], rgb: (u8, u8, u8), cov: f32) {
    let a = cov.clamp(0.0, 1.0);
    if a <= 0.001 {
        return;
    }
    let inv = 1.0 - a;
    dst[0] = (dst[0] as f32 * inv + rgb.2 as f32 * a).round().clamp(0.0, 255.0) as u8;
    dst[1] = (dst[1] as f32 * inv + rgb.1 as f32 * a).round().clamp(0.0, 255.0) as u8;
    dst[2] = (dst[2] as f32 * inv + rgb.0 as f32 * a).round().clamp(0.0, 255.0) as u8;
}

#[allow(clippy::too_many_arguments)]
fn draw_rounded_rect_shadow(
    pixels: &mut [u8],
    w: i32,
    h: i32,
    r: RectF,
    scale: f32,
    radius_l: f32,
    dy_l: f32,
    blur_l: f32,
    peak_alpha: f32,
) {
    let blur = blur_l * scale;
    let dy = dy_l * scale;
    let x0 = ((r.x * scale) - blur).floor().max(0.0) as i32;
    let y0 = ((r.y * scale) + dy - blur).floor().max(0.0) as i32;
    let x1 = (((r.x + r.w) * scale) + blur).ceil().min(w as f32) as i32;
    let y1 = (((r.y + r.h) * scale) + dy + blur).ceil().min(h as f32) as i32;
    let cx = (r.x + r.w * 0.5) * scale;
    let cy = (r.y + r.h * 0.5) * scale + dy;
    let hx = r.w * 0.5 * scale - 0.5;
    let hy = r.h * 0.5 * scale - 0.5;
    let rad = (radius_l * scale).min(hx).min(hy).max(0.5);

    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let d = rounded_box_sdf(fx, fy, cx, cy, hx, hy, rad);
            if d < blur {
                let t = (1.0 - d.max(0.0) / blur).clamp(0.0, 1.0);
                let a = t * t * peak_alpha;
                if a > 0.002 {
                    let off = ((py as usize) * (w as usize) + (px as usize)) * 4;
                    blend_rgb(&mut pixels[off..off + 4], (15, 20, 32), a);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_rounded_rect(
    pixels: &mut [u8],
    w: i32,
    h: i32,
    r: RectF,
    scale: f32,
    radius_l: f32,
    fill: (u8, u8, u8),
    border: Option<(u8, u8, u8)>,
) {
    let x0 = (r.x * scale).floor().max(0.0) as i32;
    let y0 = (r.y * scale).floor().max(0.0) as i32;
    let x1 = ((r.x + r.w) * scale).ceil().min(w as f32) as i32;
    let y1 = ((r.y + r.h) * scale).ceil().min(h as f32) as i32;
    let cx = (r.x + r.w * 0.5) * scale;
    let cy = (r.y + r.h * 0.5) * scale;
    let hx = r.w * 0.5 * scale - 0.5;
    let hy = r.h * 0.5 * scale - 0.5;
    let rad = (radius_l * scale).min(hx).min(hy).max(0.5);
    let bw = 1.0 * scale;

    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let d = rounded_box_sdf(fx, fy, cx, cy, hx, hy, rad);
            let cov = smooth_cov(d);
            if cov <= 0.001 {
                continue;
            }
            let off = ((py as usize) * (w as usize) + (px as usize)) * 4;
            if let Some(bc) = border {
                let inner_cov = smooth_cov(d + bw);
                let mr = (bc.0 as f32 + (fill.0 as f32 - bc.0 as f32) * inner_cov)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let mg = (bc.1 as f32 + (fill.1 as f32 - bc.1 as f32) * inner_cov)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let mb = (bc.2 as f32 + (fill.2 as f32 - bc.2 as f32) * inner_cov)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                blend_rgb(&mut pixels[off..off + 4], (mr, mg, mb), cov);
            } else {
                blend_rgb(&mut pixels[off..off + 4], fill, cov);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_line_aa(
    pixels: &mut [u8],
    w: i32,
    h: i32,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    thickness: f32,
    rgb: (u8, u8, u8),
) {
    let pad = thickness + 2.0;
    let x0 = (ax.min(bx) - pad).floor().max(0.0) as i32;
    let y0 = (ay.min(by) - pad).floor().max(0.0) as i32;
    let x1 = (ax.max(bx) + pad).ceil().min(w as f32) as i32;
    let y1 = (ay.max(by) + pad).ceil().min(h as f32) as i32;
    let half = thickness * 0.5;
    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let d = segment_dist(fx, fy, ax, ay, bx, by) - half;
            let cov = smooth_cov(d);
            if cov > 0.001 {
                let off = ((py as usize) * (w as usize) + (px as usize)) * 4;
                blend_rgb(&mut pixels[off..off + 4], rgb, cov);
            }
        }
    }
}

fn draw_text_rect(
    dc: windows::Win32::Graphics::Gdi::HDC,
    font: HFONT,
    color_bgr: u32,
    r: RectF,
    scale: f32,
    text: &str,
    flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut rc = RECT {
        left: (r.x * scale).round() as i32,
        top: (r.y * scale).round() as i32,
        right: ((r.x + r.w) * scale).round() as i32,
        bottom: ((r.y + r.h) * scale).round() as i32,
    };
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let _ = SetTextColor(dc, COLORREF(color_bgr));
        let _ = DrawTextW(dc, &mut wide, &mut rc, flags);
        let _ = SelectObject(dc, old);
    }
}

fn make_font(px: f32, weight: i32, scale: f32) -> HFONT {
    let face = to_wide_null("Segoe UI");
    unsafe {
        CreateFontW(
            -(px * scale).round() as i32,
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
        )
    }
}

fn build_ui(hwnd: HWND, hinstance: HINSTANCE) -> SetupUi {
    let scale = get_dpi_scale();
    let already_installed = Path::new(INSTALL_DIR).join("UltiKey.exe").exists();

    let icon_px = (18.0 * scale).round() as i32;
    let icon_small = unsafe {
        LoadImageW(
            Some(hinstance),
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            icon_px,
            icon_px,
            LR_SHARED,
        )
        .ok()
        .map(|h| HICON(h.0))
    };

    unsafe {
        if let Ok(h_big) = LoadImageW(
            Some(hinstance),
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        ) {
            let ic = HICON(h_big.0);
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(ic.0 as isize)),
            );
        }
        if let Some(ic_s) = icon_small {
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(ic_s.0 as isize)),
            );
        }
    }

    SetupUi {
        hwnd,
        dpi_scale: scale,
        already_installed,
        chk_shortcuts: true,
        chk_autostart: true,
        chk_launch: true,
        progress_pct: 0,
        status_text: if already_installed {
            "Đã cài UltiKey — bấm Cập nhật để nâng cấp bản mới.".to_string()
        } else {
            "Sẵn sàng cài đặt UltiKey lên máy tính của bạn.".to_string()
        },
        hover: None,
        pressed: None,
        tracking_mouse: false,
        icon_small,
        font_caption: make_font(12.5, FW_NORMAL.0 as i32, scale),
        font_title: make_font(21.0, FW_BOLD.0 as i32, scale),
        font_regular: make_font(13.5, FW_NORMAL.0 as i32, scale),
        font_bold: make_font(13.5, FW_SEMIBOLD.0 as i32, scale),
    }
}

fn render_layered(u: &SetupUi) {
    let scale = u.dpi_scale;
    let w = (CANVAS_W * scale).round() as i32;
    let h = (CANVAS_H * scale).round() as i32;
    let layout = Layout::compute();
    let busy = SETUP_BUSY.load(Ordering::SeqCst);

    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down 32bpp BGRA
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

        // Card SDF geometry (5px crisp anti-aliased rounded corners + soft outer shadow)
        let card_cx = (layout.card.x + layout.card.w * 0.5) * scale;
        let card_cy = (layout.card.y + layout.card.h * 0.5) * scale;
        let card_hx = layout.card.w * 0.5 * scale - 0.5;
        let card_hy = layout.card.h * 0.5 * scale - 0.5;
        let card_r = CORNER_RADIUS * scale;
        let border_w = 1.0 * scale;
        let title_bottom_y = (layout.card.y + TITLEBAR_H) * scale;
        let close_x0 = layout.btn_close.x * scale;
        let min_x0 = layout.btn_min.x * scale;

        let close_hot = u.hover == Some(HitId::BtnClose) && !busy;
        let close_down = u.pressed == Some(HitId::BtnClose) && !busy;
        let min_hot = u.hover == Some(HitId::BtnMin);

        let bg_body = (255u8, 255u8, 255u8);
        let bg_title = (248u8, 250u8, 252u8);
        let border_rgb = (206u8, 214u8, 224u8);
        let divider_rgb = (228u8, 234u8, 240u8);
        let close_rgb = if close_down {
            (196u8, 16u8, 30u8)
        } else {
            (232u8, 17u8, 35u8)
        };
        let min_hover_rgb = (232u8, 238u8, 245u8);

        // Pass 1: SDF outer card + soft rounded shadow + titlebar + clipped close/min hover fills
        for py in 0..h {
            let fy = py as f32 + 0.5;
            for px in 0..w {
                let fx = px as f32 + 0.5;
                let idx = (py as usize) * (w as usize) + (px as usize);
                let off = idx * 4;

                let d_card = rounded_box_sdf(fx, fy, card_cx, card_cy, card_hx, card_hy, card_r);
                let cov_card = smooth_cov(d_card);

                if cov_card <= 0.001 {
                    // Pure outer drop shadow (smooth continuous SDF falloff from card edge, zero gap/band)
                    let d_sh = rounded_box_sdf(
                        fx,
                        fy,
                        card_cx,
                        card_cy + 2.0 * scale,
                        card_hx,
                        card_hy,
                        card_r,
                    );
                    let sh_radius = 7.5 * scale;
                    if d_sh < sh_radius {
                        let t = (1.0 - d_sh.max(0.0) / sh_radius).clamp(0.0, 1.0);
                        let sa = (t * t * 48.0).round().clamp(0.0, 48.0) as u8;
                        pixels[off] = 18;
                        pixels[off + 1] = 15;
                        pixels[off + 2] = 12;
                        pixels[off + 3] = 255;
                        alpha_mask[idx] = sa;
                    } else {
                        pixels[off..off + 4].fill(0);
                        alpha_mask[idx] = 0;
                    }
                    continue;
                }

                // Determine interior surface color
                let in_title = fy < title_bottom_y;
                let in_close = in_title && fx >= close_x0;
                let in_min = in_title && fx >= min_x0 && fx < close_x0;

                let (r, g, b) = if in_close && close_hot {
                    // Close hover fills right to the 5px rounded corner with ZERO gray border bleed
                    close_rgb
                } else {
                    let base = if in_min && min_hot {
                        min_hover_rgb
                    } else if in_title {
                        bg_title
                    } else {
                        bg_body
                    };
                    let inner_cov = smooth_cov(d_card + border_w);
                    let mut rr = (border_rgb.0 as f32 + (base.0 as f32 - border_rgb.0 as f32) * inner_cov)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    let mut gg = (border_rgb.1 as f32 + (base.1 as f32 - border_rgb.1 as f32) * inner_cov)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    let mut bb = (border_rgb.2 as f32 + (base.2 as f32 - border_rgb.2 as f32) * inner_cov)
                        .round()
                        .clamp(0.0, 255.0) as u8;

                    // Crisp 1px divider below titlebar (strictly inside border)
                    if inner_cov > 0.5 && (fy - title_bottom_y).abs() <= 0.55 * scale {
                        rr = divider_rgb.0;
                        gg = divider_rgb.1;
                        bb = divider_rgb.2;
                    }
                    (rr, gg, bb)
                };

                // Blend outer edge pixel smoothly against the underlying shadow alpha
                let d_sh = rounded_box_sdf(
                    fx,
                    fy,
                    card_cx,
                    card_cy + 2.0 * scale,
                    card_hx,
                    card_hy,
                    card_r,
                );
                let sh_alpha = if d_sh < 7.5 * scale {
                    let t = (1.0 - d_sh.max(0.0) / (7.5 * scale)).clamp(0.0, 1.0);
                    t * t * (48.0 / 255.0)
                } else {
                    0.0
                };
                let out_a = cov_card + sh_alpha * (1.0 - cov_card);
                let weight = if out_a > 1e-4 { cov_card / out_a } else { 1.0 };
                let fr = (12.0 * (1.0 - weight) + r as f32 * weight).round().clamp(0.0, 255.0) as u8;
                let fg = (15.0 * (1.0 - weight) + g as f32 * weight).round().clamp(0.0, 255.0) as u8;
                let fb = (18.0 * (1.0 - weight) + b as f32 * weight).round().clamp(0.0, 255.0) as u8;

                pixels[off] = fb;
                pixels[off + 1] = fg;
                pixels[off + 2] = fr;
                pixels[off + 3] = 255;
                alpha_mask[idx] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }

        // Pass 2: Titlebar vector glyphs (Minimize `—` and Close `×`)
        let min_cx = (layout.btn_min.x + layout.btn_min.w * 0.5) * scale;
        let min_cy = (layout.btn_min.y + layout.btn_min.h * 0.5) * scale;
        draw_line_aa(
            pixels,
            w,
            h,
            min_cx - 5.0 * scale,
            min_cy,
            min_cx + 5.0 * scale,
            min_cy,
            1.25 * scale,
            (51, 65, 85),
        );

        let cls_cx = (layout.btn_close.x + layout.btn_close.w * 0.5) * scale;
        let cls_cy = (layout.btn_close.y + layout.btn_close.h * 0.5) * scale;
        let cls_half = 4.6 * scale;
        let cls_col = if close_hot {
            (255, 255, 255)
        } else if busy {
            (180, 190, 202)
        } else {
            (51, 65, 85)
        };
        draw_line_aa(
            pixels,
            w,
            h,
            cls_cx - cls_half,
            cls_cy - cls_half,
            cls_cx + cls_half,
            cls_cy + cls_half,
            1.3 * scale,
            cls_col,
        );
        draw_line_aa(
            pixels,
            w,
            h,
            cls_cx + cls_half,
            cls_cy - cls_half,
            cls_cx - cls_half,
            cls_cy + cls_half,
            1.3 * scale,
            cls_col,
        );

        // Pass 3: Checkboxes (modern rounded SDF squares + vector checkmarks)
        for (rect, checked, hit) in [
            (layout.chk_shortcuts, u.chk_shortcuts, HitId::ChkShortcuts),
            (layout.chk_autostart, u.chk_autostart, HitId::ChkAutostart),
            (layout.chk_launch, u.chk_launch, HitId::ChkLaunch),
        ] {
            let box_r = RectF::new(rect.x, rect.y + 4.0, 17.0, 17.0);
            let hovered = u.hover == Some(hit) && !busy;
            if checked {
                let fill = if busy {
                    (168, 175, 214)
                } else if hovered {
                    (75, 88, 150)
                } else {
                    (101, 111, 170)
                };
                draw_rounded_rect(pixels, w, h, box_r, scale, 3.5, fill, None);
                let x0 = (box_r.x + 4.2) * scale;
                let y0 = (box_r.y + 8.8) * scale;
                let xm = (box_r.x + 7.2) * scale;
                let ym = (box_r.y + 12.0) * scale;
                let x1 = (box_r.x + 12.8) * scale;
                let y1 = (box_r.y + 5.6) * scale;
                draw_line_aa(pixels, w, h, x0, y0, xm, ym, 1.8 * scale, (255, 255, 255));
                draw_line_aa(pixels, w, h, xm, ym, x1, y1, 1.8 * scale, (255, 255, 255));
            } else {
                let border = if hovered {
                    (101, 111, 170)
                } else {
                    (184, 196, 210)
                };
                let fill = if hovered {
                    (243, 244, 252)
                } else {
                    (255, 255, 255)
                };
                draw_rounded_rect(pixels, w, h, box_r, scale, 3.5, fill, Some(border));
            }
        }

        // Pass 4: Rounded Progress Bar
        draw_rounded_rect(
            pixels,
            w,
            h,
            layout.progress,
            scale,
            4.5,
            (228, 234, 242),
            None,
        );
        if u.progress_pct > 0 {
            let frac = (u.progress_pct.min(100) as f32) / 100.0;
            let fill_w = (layout.progress.w * frac).max(10.0).min(layout.progress.w);
            let fill_r = RectF::new(layout.progress.x, layout.progress.y, fill_w, layout.progress.h);
            draw_rounded_rect(pixels, w, h, fill_r, scale, 4.5, (101, 111, 170), None);
        }

        // Pass 5: Footer Buttons (Primary + Secondary)
        let (inst_fill, inst_border) = if busy {
            ((168, 175, 214), (144, 152, 196))
        } else if u.pressed == Some(HitId::BtnInstall) {
            ((62, 74, 130), (48, 58, 108))
        } else if u.hover == Some(HitId::BtnInstall) {
            ((75, 88, 150), (62, 74, 130))
        } else {
            ((101, 111, 170), (75, 88, 150))
        };
        draw_rounded_rect_shadow(pixels, w, h, layout.btn_install, scale, 5.0, 1.5, 5.0, 0.14);
        draw_rounded_rect(pixels, w, h, layout.btn_install, scale, 5.0, inst_fill, Some(inst_border));

        for (rect, hit) in [
            (layout.btn_uninstall, HitId::BtnUninstall),
            (layout.btn_close_footer, HitId::BtnCloseFooter),
        ] {
            let (fill, border) = if busy {
                ((248, 250, 252), (226, 232, 240))
            } else if u.pressed == Some(hit) {
                ((226, 232, 240), (168, 180, 196))
            } else if u.hover == Some(hit) {
                ((241, 245, 249), (180, 192, 206))
            } else {
                ((250, 251, 253), (206, 214, 224))
            };
            draw_rounded_rect_shadow(pixels, w, h, rect, scale, 5.0, 1.0, 3.5, 0.08);
            draw_rounded_rect(pixels, w, h, rect, scale, 5.0, fill, Some(border));
        }

        // Pass 6: Embedded App Icon + Crisp ClearType Text (strictly inside opaque interior)
        if let Some(ic) = u.icon_small {
            let ix = ((layout.card.x + 12.0) * scale).round() as i32;
            let iy = ((layout.card.y + (TITLEBAR_H - 18.0) * 0.5) * scale).round() as i32;
            let isz = (18.0 * scale).round() as i32;
            let _ = DrawIconEx(mem_dc, ix, iy, ic, isz, isz, 0, None, DI_NORMAL);
        }

        let _ = SetBkMode(mem_dc, TRANSPARENT);
        let ox = layout.card.x;
        let oy = layout.card.y;

        // Titlebar caption
        draw_text_rect(
            mem_dc,
            u.font_caption,
            0x003B_291E, // dark slate
            RectF::new(ox + 36.0, oy, CARD_W - 130.0, TITLEBAR_H),
            scale,
            WINDOW_TITLE,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Main heading & description
        draw_text_rect(
            mem_dc,
            u.font_title,
            0x002A_170F,
            RectF::new(ox + 24.0, oy + 52.0, CARD_W - 48.0, 30.0),
            scale,
            "UltiKey v0.2 Setup",
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_text_rect(
            mem_dc,
            u.font_regular,
            0x0069_5547,
            RectF::new(ox + 24.0, oy + 86.0, CARD_W - 48.0, 38.0),
            scale,
            "Bộ gõ tiếng Việt độc lập (Telex / VNI, tự khôi phục tiếng Anh, không cần Windows ENG/VIE).",
            DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
        );
        draw_text_rect(
            mem_dc,
            u.font_bold,
            0x002A_170F,
            RectF::new(ox + 24.0, oy + 130.0, CARD_W - 48.0, 22.0),
            scale,
            &format!("Thư mục cài đặt: {INSTALL_DIR}"),
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Checkbox labels
        let chk_text_col = if busy { 0x00A8_9888 } else { 0x002A_170F };
        for (rect, label) in [
            (
                layout.chk_shortcuts,
                "Tạo lối tắt UltiKey trên Desktop và Start Menu",
            ),
            (
                layout.chk_autostart,
                "Khởi động UltiKey cùng Windows (ẩn sẵn dưới khay hệ thống)",
            ),
            (
                layout.chk_launch,
                "Mở bảng điều khiển UltiKey ngay sau khi cài xong",
            ),
        ] {
            draw_text_rect(
                mem_dc,
                u.font_regular,
                chk_text_col,
                RectF::new(rect.x + 25.0, rect.y, rect.w - 25.0, rect.h),
                scale,
                label,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }

        // Status text
        draw_text_rect(
            mem_dc,
            u.font_regular,
            0x0055_4133,
            layout.status,
            scale,
            &u.status_text,
            DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
        );

        // Button captions
        let inst_label = if u.already_installed {
            "Cập nhật UltiKey"
        } else {
            "Cài đặt UltiKey"
        };
        draw_text_rect(
            mem_dc,
            u.font_bold,
            0x00FF_FFFF,
            layout.btn_install,
            scale,
            inst_label,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        let sec_col = if busy { 0x00B0_A394 } else { 0x002A_170F };
        draw_text_rect(
            mem_dc,
            u.font_regular,
            sec_col,
            layout.btn_uninstall,
            scale,
            "Gỡ cài đặt",
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_text_rect(
            mem_dc,
            u.font_regular,
            sec_col,
            layout.btn_close_footer,
            scale,
            "Đóng",
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Pass 7: Re-apply SDF alpha mask + premultiply RGB for crystal-clear UpdateLayeredWindow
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

        let mut wr = RECT::default();
        let _ = GetWindowRect(u.hwnd, &mut wr);
        let pt_dst = POINT {
            x: wr.left,
            y: wr.top,
        };
        let pt_src = POINT { x: 0, y: 0 };
        let sz = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        let _ = UpdateLayeredWindow(
            u.hwnd,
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
    }
}

fn repaint() {
    UI.with(|cell| {
        if let Some(u) = cell.borrow().as_ref() {
            render_layered(u);
        }
    });
}

fn trigger_install() {
    if SETUP_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let snapshot = UI.with(|cell| {
        cell.borrow().as_ref().map(|u| {
            (
                u.hwnd,
                InstallOptions {
                    create_shortcuts: u.chk_shortcuts,
                    autostart: u.chk_autostart,
                    launch_after: u.chk_launch,
                    ..Default::default()
                },
            )
        })
    });
    let Some((hwnd, opts)) = snapshot else {
        SETUP_BUSY.store(false, Ordering::SeqCst);
        return;
    };
    repaint();
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let res = perform_install(&opts, |pct, msg| {
            if let Ok(mut q) = WORKER_QUEUE.lock() {
                q.push(WorkerMsg::Progress(pct, msg.to_string()));
            }
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut _)),
                    WM_SETUP_PROGRESS,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
        if let Ok(mut q) = WORKER_QUEUE.lock() {
            q.push(WorkerMsg::Done {
                is_install: true,
                result: res,
            });
        }
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_SETUP_DONE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    });
}

fn trigger_uninstall() {
    if SETUP_BUSY.load(Ordering::SeqCst) {
        return;
    }
    let hwnd = UI.with(|cell| cell.borrow().as_ref().map(|u| u.hwnd));
    let Some(hwnd) = hwnd else {
        return;
    };
    if !show_themed_dialog(
        Some(hwnd),
        "Xác nhận gỡ cài đặt",
        "Bạn có muốn gỡ bộ gõ UltiKey khỏi Windows không?\n(Tệp cấu hình cá nhân trong C:\\ProgramData\\UltiKey sẽ được giữ lại.)",
        DialogKind::ConfirmUninstall,
    ) {
        return;
    }
    if SETUP_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    repaint();
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let res = perform_uninstall(|pct, msg| {
            if let Ok(mut q) = WORKER_QUEUE.lock() {
                q.push(WorkerMsg::Progress(pct, msg.to_string()));
            }
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd_raw as *mut _)),
                    WM_SETUP_PROGRESS,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
        if let Ok(mut q) = WORKER_QUEUE.lock() {
            q.push(WorkerMsg::Done {
                is_install: false,
                result: res,
            });
        }
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_SETUP_DONE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    });
}

fn trigger_close() {
    if SETUP_BUSY.load(Ordering::SeqCst) {
        return;
    }
    if let Some(hwnd) = UI.with(|cell| cell.borrow().as_ref().map(|u| u.hwnd)) {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }
}

fn drain_worker_messages() {
    let msgs: Vec<WorkerMsg> = WORKER_QUEUE
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default();
    if msgs.is_empty() {
        return;
    }
    let hwnd = UI.with(|cell| cell.borrow().as_ref().map(|u| u.hwnd));
    let Some(hwnd) = hwnd else {
        return;
    };

    for m in msgs {
        match m {
            WorkerMsg::Progress(pct, msg) => {
                UI.with(|cell| {
                    if let Some(u) = cell.borrow_mut().as_mut() {
                        u.progress_pct = pct;
                        u.status_text = msg;
                    }
                });
                repaint();
            }
            WorkerMsg::Done { is_install, result } => {
                SETUP_BUSY.store(false, Ordering::SeqCst);
                match result {
                    Ok(summary) => {
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                        show_msg(None, "UltiKey Setup", &summary, false);
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                        return;
                    }
                    Err(e) => {
                        UI.with(|cell| {
                            if let Some(u) = cell.borrow_mut().as_mut() {
                                u.status_text = if is_install {
                                    "Cài đặt thất bại.".to_string()
                                } else {
                                    "Gỡ cài đặt thất bại.".to_string()
                                };
                            }
                        });
                        repaint();
                        show_msg(
                            Some(hwnd),
                            if is_install {
                                "Lỗi cài đặt UltiKey"
                            } else {
                                "Lỗi gỡ cài đặt"
                            },
                            &e,
                            true,
                        );
                    }
                }
            }
        }
    }
}

fn client_logical_point(lparam: LPARAM, scale: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    (x / scale, y / scale)
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let scale = UI.with(|c| c.borrow().as_ref().map(|u| u.dpi_scale).unwrap_or(1.0));
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
            let layout = Layout::compute();
            if layout.card.contains(pt.x as f32 / scale, pt.y as f32 / scale) {
                LRESULT(HTCLIENT as isize)
            } else {
                LRESULT(HTTRANSPARENT as isize)
            }
        }
        WM_SETCURSOR => {
            let is_hand = UI.with(|cell| {
                let Some(u) = cell.borrow().as_ref().map(|u| (u.dpi_scale, u.hover)) else {
                    return false;
                };
                let busy = SETUP_BUSY.load(Ordering::SeqCst);
                let mut pt = POINT::default();
                let _ = unsafe { GetCursorPos(&mut pt) };
                let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
                let hit = Layout::compute().hit_test(pt.x as f32 / u.0, pt.y as f32 / u.0);
                let _ = u.1;
                match hit {
                    Some(HitId::BtnMin) => true,
                    Some(
                        HitId::BtnClose
                        | HitId::ChkShortcuts
                        | HitId::ChkAutostart
                        | HitId::ChkLaunch
                        | HitId::BtnInstall
                        | HitId::BtnUninstall
                        | HitId::BtnCloseFooter,
                    ) => !busy,
                    _ => false,
                }
            });
            unsafe {
                let id = if is_hand { IDC_HAND } else { IDC_ARROW };
                if let Ok(cur) = LoadCursorW(None, id) {
                    SetCursor(Some(cur));
                }
            }
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let mut changed = false;
            UI.with(|cell| {
                if let Some(u) = cell.borrow_mut().as_mut() {
                    if !u.tracking_mouse {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = unsafe { TrackMouseEvent(&mut tme) };
                        u.tracking_mouse = true;
                    }
                    let (lx, ly) = client_logical_point(lparam, u.dpi_scale);
                    let hit = Layout::compute().hit_test(lx, ly);
                    if hit != u.hover {
                        u.hover = hit;
                        changed = true;
                    }
                }
            });
            if changed {
                repaint();
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            let mut changed = false;
            UI.with(|cell| {
                if let Some(u) = cell.borrow_mut().as_mut() {
                    u.tracking_mouse = false;
                    if u.hover.is_some() || u.pressed.is_some() {
                        u.hover = None;
                        u.pressed = None;
                        changed = true;
                    }
                }
            });
            if changed {
                repaint();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let hit = UI.with(|cell| {
                cell.borrow_mut().as_mut().and_then(|u| {
                    let (lx, ly) = client_logical_point(lparam, u.dpi_scale);
                    let h = Layout::compute().hit_test(lx, ly);
                    if h != Some(HitId::TitleBar) {
                        u.pressed = h;
                    }
                    h
                })
            });
            if hit == Some(HitId::TitleBar) {
                unsafe {
                    let _ = ReleaseCapture();
                    SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        Some(WPARAM(HTCAPTION as usize)),
                        Some(LPARAM(0)),
                    );
                }
            } else if hit.is_some() {
                repaint();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let action = UI.with(|cell| {
                cell.borrow_mut().as_mut().and_then(|u| {
                    let prev = u.pressed.take();
                    let (lx, ly) = client_logical_point(lparam, u.dpi_scale);
                    let cur = Layout::compute().hit_test(lx, ly);
                    if prev.is_some() && prev == cur {
                        let busy = SETUP_BUSY.load(Ordering::SeqCst);
                        match cur {
                            Some(HitId::ChkShortcuts) if !busy => {
                                u.chk_shortcuts = !u.chk_shortcuts;
                                None
                            }
                            Some(HitId::ChkAutostart) if !busy => {
                                u.chk_autostart = !u.chk_autostart;
                                None
                            }
                            Some(HitId::ChkLaunch) if !busy => {
                                u.chk_launch = !u.chk_launch;
                                None
                            }
                            _ => cur,
                        }
                    } else {
                        None
                    }
                })
            });
            repaint();
            match action {
                Some(HitId::BtnMin) => unsafe {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                },
                Some(HitId::BtnClose | HitId::BtnCloseFooter) => trigger_close(),
                Some(HitId::BtnInstall) => trigger_install(),
                Some(HitId::BtnUninstall) => trigger_uninstall(),
                _ => {}
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                trigger_close();
            } else if vk == VK_RETURN.0 {
                trigger_install();
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            trigger_close();
            LRESULT(0)
        }
        WM_SETUP_PROGRESS | WM_SETUP_DONE => {
            drain_worker_messages();
            LRESULT(0)
        }
        WM_DESTROY => {
            UI.with(|cell| {
                if let Some(u) = cell.borrow_mut().take() {
                    unsafe {
                        let _ = DeleteObject(HGDIOBJ(u.font_caption.0));
                        let _ = DeleteObject(HGDIOBJ(u.font_title.0));
                        let _ = DeleteObject(HGDIOBJ(u.font_regular.0));
                        let _ = DeleteObject(HGDIOBJ(u.font_bold.0));
                    }
                }
            });
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn main() {
    // Support silent CLI installation / uninstallation too (propagate non-zero exit code on error)
    let args: Vec<String> = std::env::args().collect();
    if args
        .iter()
        .any(|a| a.eq_ignore_ascii_case("/install") || a.eq_ignore_ascii_case("--install"))
    {
        if let Err(e) = perform_install(&InstallOptions::default(), |_, _| {}) {
            eprintln!("UltiKey silent install failed: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args
        .iter()
        .any(|a| a.eq_ignore_ascii_case("/uninstall") || a.eq_ignore_ascii_case("--uninstall"))
    {
        if let Err(e) = perform_uninstall(|_, _| {}) {
            eprintln!("UltiKey silent uninstall failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    let scale = get_dpi_scale();
    let win_w = (CANVAS_W * scale).round() as i32;
    let win_h = (CANVAS_H * scale).round() as i32;
    let sx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let sy = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let x = ((sx - win_w) / 2).max(20);
    let y = ((sy - win_h) / 2).max(20);

    let Ok(hmod) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let hinstance: HINSTANCE = hmod.into();
    let cls_w = to_wide_null(WINDOW_CLASS);
    let title_w = to_wide_null(WINDOW_TITLE);

    let wc = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: hinstance,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: PCWSTR(cls_w.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_LAYERED,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            x,
            y,
            win_w,
            win_h,
            None,
            None,
            Some(hinstance),
            None,
        )
    }) else {
        return;
    };

    let ui = build_ui(hwnd, hinstance);
    render_layered(&ui);
    UI.with(|cell| *cell.borrow_mut() = Some(ui));

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
