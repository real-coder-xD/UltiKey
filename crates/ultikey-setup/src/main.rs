// Rust | crates/ultikey-setup/src/main.rs | Native Windows 11 Light Installer GUI (UltiKeySetup.exe)
#![windows_subsystem = "windows"]

use ultikey_setup::installer::{INSTALL_DIR, InstallOptions, perform_install, perform_uninstall};
use std::cell::RefCell;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DEFAULT_PITCH, DeleteObject, FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, GetDC, GetDeviceCaps,
    HBRUSH, HFONT, HGDIOBJ, LOGPIXELSY, OUT_DEFAULT_PRECIS, ReleaseDC, SetBkMode, SetTextColor,
    TRANSPARENT, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
    PBM_SETPOS, PBM_SETRANGE32,
};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON, CreateWindowExW, DefWindowProcW,
    DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, HICON, HMENU, ICON_BIG,
    ICON_SMALL, IDC_ARROW, IDYES, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadCursorW, LoadImageW,
    MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_TOPMOST, MB_YESNO, MSG, MessageBoxW,
    PostMessageW, PostQuitMessage, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOW,
    SendMessageW, SetWindowTextW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DESTROY, WM_SETFONT, WM_SETICON, WNDCLASSW,
    WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows_core::PCWSTR;

const WINDOW_CLASS: &str = "UltiKeySetupWizardClass";
const WINDOW_TITLE: &str = "Cài đặt UltiKey v0.2 — Bộ gõ tiếng Việt (Windows TSF)";
const WM_SETUP_PROGRESS: u32 = WM_APP + 10;
const WM_SETUP_DONE: u32 = WM_APP + 11;

enum WorkerMsg {
    Progress(u32, String),
    Done {
        is_install: bool,
        result: Result<String, String>,
    },
}

static WORKER_QUEUE: Mutex<Vec<WorkerMsg>> = Mutex::new(Vec::new());
static SETUP_BUSY: AtomicBool = AtomicBool::new(false);

const ID_CHK_SHORTCUTS: usize = 101;
const ID_CHK_AUTOSTART: usize = 102;
const ID_CHK_LAUNCH: usize = 103;
const ID_PROGRESS: usize = 104;
const ID_LBL_STATUS: usize = 105;
const ID_CHK_RESTART_EXPLORER: usize = 106;
const ID_BTN_INSTALL: usize = 201;
const ID_BTN_UNINSTALL: usize = 202;
const ID_BTN_CLOSE: usize = 203;

struct SetupUi {
    hwnd: HWND,
    chk_shortcuts: HWND,
    chk_autostart: HWND,
    chk_launch: HWND,
    chk_restart_explorer: HWND,
    progress: HWND,
    lbl_status: HWND,
    btn_install: HWND,
    btn_uninstall: HWND,
    btn_close: HWND,
    font_title: HFONT,
    font_regular: HFONT,
    font_bold: HFONT,
    bg_brush: HBRUSH,
}

thread_local! {
    static UI: RefCell<Option<SetupUi>> = const { RefCell::new(None) };
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn s(px: i32, dpi: i32) -> i32 {
    (px * dpi + 48) / 96
}

fn get_dpi() -> i32 {
    unsafe {
        let dc = GetDC(None);
        let dpi = GetDeviceCaps(Some(dc), LOGPIXELSY);
        let _ = ReleaseDC(None, dc);
        if dpi > 0 { dpi } else { 96 }
    }
}

fn set_text(hwnd: HWND, txt: &str) {
    let w = to_wide_null(txt);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr()));
    }
}

fn set_checked(hwnd: HWND, checked: bool) {
    unsafe {
        SendMessageW(
            hwnd,
            BM_SETCHECK,
            Some(WPARAM(if checked { 1 } else { 0 })),
            Some(LPARAM(0)),
        );
    }
}

fn is_checked(hwnd: HWND) -> bool {
    unsafe { SendMessageW(hwnd, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))).0 == 1 }
}

fn show_msg(parent: Option<HWND>, title: &str, body: &str, is_error: bool) {
    let t = to_wide_null(title);
    let b = to_wide_null(body);
    let mut flags = MB_OK | if is_error { MB_ICONERROR } else { MB_ICONINFORMATION };
    if parent.is_none() {
        flags |= MB_TOPMOST;
    }
    unsafe {
        MessageBoxW(parent, PCWSTR(b.as_ptr()), PCWSTR(t.as_ptr()), flags);
    }
}

#[allow(clippy::too_many_arguments)]
fn create_ctrl(
    parent: HWND,
    hinstance: HINSTANCE,
    class: &str,
    text: &str,
    style: WINDOW_STYLE,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    font: HFONT,
) -> HWND {
    let cls_w = to_wide_null(class);
    let txt_w = to_wide_null(text);
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(txt_w.as_ptr()),
            style,
            x,
            y,
            w,
            h,
            Some(parent),
            Some(HMENU(id as *mut _)),
            Some(hinstance),
            None,
        )
        .unwrap_or_default()
    };
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    }
    hwnd
}

fn build_ui(hwnd: HWND, hinstance: HINSTANCE) -> SetupUi {
    let dpi = get_dpi();
    let face = to_wide_null("Segoe UI");

    let (font_title, font_regular, font_bold, bg_brush) = unsafe {
        let ft = CreateFontW(
            -s(22, dpi),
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
        let fr = CreateFontW(
            -s(14, dpi),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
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
        let fb = CreateFontW(
            -s(14, dpi),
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
            PCWSTR(face.as_ptr()),
        );
        let br = CreateSolidBrush(COLORREF(0x00FFFFFF));
        (ft, fr, fb, br)
    };

    // Set embedded UltiKey icon on title bar
    unsafe {
        if let Ok(h) = LoadImageW(
            Some(hinstance),
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        ) {
            let ic = HICON(h.0);
            SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(ic.0 as isize)));
            SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(ic.0 as isize)));
        }
    }

    let already_installed = Path::new(INSTALL_DIR).join("ultikey_tsf.dll").exists();

    create_ctrl(
        hwnd,
        hinstance,
        "STATIC",
        "UltiKey v0.2 Setup",
        WS_CHILD | WS_VISIBLE,
        s(24, dpi),
        s(18, dpi),
        s(420, dpi),
        s(30, dpi),
        0,
        font_title,
    );

    create_ctrl(
        hwnd,
        hinstance,
        "STATIC",
        "Bộ gõ tiếng Việt thuần Windows TSF (Telex / VNI, tự khôi phục tiếng Anh, 0 daemon).",
        WS_CHILD | WS_VISIBLE,
        s(24, dpi),
        s(52, dpi),
        s(440, dpi),
        s(36, dpi),
        0,
        font_regular,
    );

    create_ctrl(
        hwnd,
        hinstance,
        "STATIC",
        &format!("Thư mục cài đặt: {INSTALL_DIR}"),
        WS_CHILD | WS_VISIBLE,
        s(24, dpi),
        s(94, dpi),
        s(440, dpi),
        s(20, dpi),
        0,
        font_bold,
    );

    let chk_shortcuts = create_ctrl(
        hwnd,
        hinstance,
        "BUTTON",
        "Tạo lối tắt UltiKey trên Desktop và Start Menu",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        s(24, dpi),
        s(126, dpi),
        s(420, dpi),
        s(24, dpi),
        ID_CHK_SHORTCUTS,
        font_regular,
    );
    let chk_autostart = create_ctrl(
        hwnd,
        hinstance,
        "BUTTON",
        "Khởi động UltiKey cùng Windows (ẩn sẵn dưới khay hệ thống)",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        s(24, dpi),
        s(154, dpi),
        s(420, dpi),
        s(24, dpi),
        ID_CHK_AUTOSTART,
        font_regular,
    );
    let chk_launch = create_ctrl(
        hwnd,
        hinstance,
        "BUTTON",
        "Mở bảng điều khiển UltiKey ngay sau khi cài xong",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        s(24, dpi),
        s(182, dpi),
        s(420, dpi),
        s(24, dpi),
        ID_CHK_LAUNCH,
        font_regular,
    );
    let chk_restart_explorer = create_ctrl(
        hwnd,
        hinstance,
        "BUTTON",
        "Khởi động lại Windows Explorer khi nâng cấp (nạp ngay DLL mới)",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        s(24, dpi),
        s(210, dpi),
        s(440, dpi),
        s(24, dpi),
        ID_CHK_RESTART_EXPLORER,
        font_regular,
    );

    set_checked(chk_shortcuts, true);
    set_checked(chk_autostart, true);
    set_checked(chk_launch, true);
    set_checked(chk_restart_explorer, already_installed);

    let progress = create_ctrl(
        hwnd,
        hinstance,
        "msctls_progress32",
        "",
        WS_CHILD | WS_VISIBLE,
        s(24, dpi),
        s(250, dpi),
        s(436, dpi),
        s(16, dpi),
        ID_PROGRESS,
        font_regular,
    );
    unsafe {
        SendMessageW(progress, PBM_SETRANGE32, Some(WPARAM(0)), Some(LPARAM(100)));
    }

    let lbl_status = create_ctrl(
        hwnd,
        hinstance,
        "STATIC",
        if already_installed {
            "Phát hiện UltiKey đã cài — bấm Cài đặt / Cập nhật để nâng cấp bản mới."
        } else {
            "Sẵn sàng cài đặt UltiKey lên máy tính của bạn."
        },
        WS_CHILD | WS_VISIBLE,
        s(24, dpi),
        s(274, dpi),
        s(436, dpi),
        s(22, dpi),
        ID_LBL_STATUS,
        font_regular,
    );

    let btn_install = create_ctrl(
        hwnd,
        hinstance,
        "BUTTON",
        if already_installed { "Cập nhật UltiKey" } else { "Cài đặt UltiKey" },
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        s(24, dpi),
        s(312, dpi),
        s(150, dpi),
        s(34, dpi),
        ID_BTN_INSTALL,
        font_bold,
    );

    let btn_uninstall = create_ctrl(
        hwnd,
        hinstance,
        "BUTTON",
        "Gỡ cài đặt",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        s(186, dpi),
        s(312, dpi),
        s(120, dpi),
        s(34, dpi),
        ID_BTN_UNINSTALL,
        font_regular,
    );

    let btn_close = create_ctrl(
        hwnd,
        hinstance,
        "BUTTON",
        "Đóng",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
        s(370, dpi),
        s(312, dpi),
        s(90, dpi),
        s(34, dpi),
        ID_BTN_CLOSE,
        font_regular,
    );

    SetupUi {
        hwnd,
        chk_shortcuts,
        chk_autostart,
        chk_launch,
        chk_restart_explorer,
        progress,
        lbl_status,
        btn_install,
        btn_uninstall,
        btn_close,
        font_title,
        font_regular,
        font_bold,
        bg_brush,
    }
}

fn handle_command(cmd_id: usize) {
    // Copy HWND handles and drop `UI` borrow BEFORE any `DestroyWindow` / `MessageBoxW`
    // so synchronous `WM_DESTROY` (`UI.borrow_mut()`) can never panic.
    let handles = UI.with(|cell| {
        cell.borrow().as_ref().map(|u| {
            (
                u.hwnd,
                u.chk_shortcuts,
                u.chk_autostart,
                u.chk_launch,
                u.chk_restart_explorer,
                u.progress,
                u.lbl_status,
                u.btn_install,
                u.btn_uninstall,
                u.btn_close,
            )
        })
    });
    let Some((
        hwnd,
        chk_shortcuts,
        chk_autostart,
        chk_launch,
        chk_restart_explorer,
        progress,
        lbl_status,
        btn_install,
        btn_uninstall,
        btn_close,
    )) = handles
    else {
        return;
    };

    match cmd_id {
        ID_BTN_CLOSE => {
            if SETUP_BUSY.load(Ordering::SeqCst) {
                return;
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        ID_BTN_INSTALL => {
            if SETUP_BUSY.swap(true, Ordering::SeqCst) {
                return;
            }
            let opts = InstallOptions {
                create_shortcuts: is_checked(chk_shortcuts),
                autostart: is_checked(chk_autostart),
                launch_after: is_checked(chk_launch),
                restart_explorer_on_upgrade: is_checked(chk_restart_explorer),
            };
            unsafe {
                let _ = EnableWindow(chk_shortcuts, false);
                let _ = EnableWindow(chk_autostart, false);
                let _ = EnableWindow(chk_launch, false);
                let _ = EnableWindow(chk_restart_explorer, false);
                let _ = EnableWindow(btn_install, false);
                let _ = EnableWindow(btn_uninstall, false);
                let _ = EnableWindow(btn_close, false);
            }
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
        ID_BTN_UNINSTALL => {
            if SETUP_BUSY.load(Ordering::SeqCst) {
                return;
            }
            let t = to_wide_null("Xác nhận gỡ cài đặt");
            let b = to_wide_null("Bạn có muốn gỡ bộ gõ UltiKey khỏi Windows không?");
            let ans = unsafe {
                MessageBoxW(
                    Some(hwnd),
                    PCWSTR(b.as_ptr()),
                    PCWSTR(t.as_ptr()),
                    MB_YESNO | MB_ICONINFORMATION,
                )
            };
            if ans != IDYES {
                return;
            }
            if SETUP_BUSY.swap(true, Ordering::SeqCst) {
                return;
            }
            unsafe {
                let _ = EnableWindow(chk_shortcuts, false);
                let _ = EnableWindow(chk_autostart, false);
                let _ = EnableWindow(chk_launch, false);
                let _ = EnableWindow(chk_restart_explorer, false);
                let _ = EnableWindow(btn_install, false);
                let _ = EnableWindow(btn_uninstall, false);
                let _ = EnableWindow(btn_close, false);
            }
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
        _ => {}
    }
    let _ = (progress, lbl_status);
}

fn drain_worker_messages() {
    let msgs: Vec<WorkerMsg> = WORKER_QUEUE
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default();
    if msgs.is_empty() {
        return;
    }
    let handles = UI.with(|cell| {
        cell.borrow().as_ref().map(|u| {
            (
                u.hwnd,
                u.chk_shortcuts,
                u.chk_autostart,
                u.chk_launch,
                u.chk_restart_explorer,
                u.progress,
                u.lbl_status,
                u.btn_install,
                u.btn_uninstall,
                u.btn_close,
            )
        })
    });
    let Some((
        hwnd,
        chk_shortcuts,
        chk_autostart,
        chk_launch,
        chk_restart_explorer,
        progress,
        lbl_status,
        btn_install,
        btn_uninstall,
        btn_close,
    )) = handles
    else {
        return;
    };

    for m in msgs {
        match m {
            WorkerMsg::Progress(pct, msg) => {
                unsafe {
                    SendMessageW(
                        progress,
                        PBM_SETPOS,
                        Some(WPARAM(pct as usize)),
                        Some(LPARAM(0)),
                    );
                }
                set_text(lbl_status, &msg);
                unsafe {
                    let _ = UpdateWindow(hwnd);
                }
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
                        unsafe {
                            let _ = EnableWindow(chk_shortcuts, true);
                            let _ = EnableWindow(chk_autostart, true);
                            let _ = EnableWindow(chk_launch, true);
                            let _ = EnableWindow(chk_restart_explorer, true);
                            let _ = EnableWindow(btn_install, true);
                            let _ = EnableWindow(btn_uninstall, true);
                            let _ = EnableWindow(btn_close, true);
                        }
                        if is_install {
                            set_text(lbl_status, "Cài đặt thất bại.");
                            show_msg(Some(hwnd), "Lỗi cài đặt UltiKey", &e, true);
                        } else {
                            set_text(lbl_status, "Gỡ cài đặt thất bại.");
                            show_msg(Some(hwnd), "Lỗi gỡ cài đặt", &e, true);
                        }
                    }
                }
            }
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => {
            if SETUP_BUSY.load(Ordering::SeqCst) {
                return LRESULT(0);
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            handle_command(wparam.0 & 0xFFFF);
            LRESULT(0)
        }
        WM_SETUP_PROGRESS | WM_SETUP_DONE => {
            drain_worker_messages();
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            unsafe {
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLORREF(0x002A170F));
            }
            let br = UI.with(|cell| cell.borrow().as_ref().map(|u| u.bg_brush.0 as isize).unwrap_or(0));
            if br != 0 {
                LRESULT(br)
            } else {
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
        WM_DESTROY => {
            UI.with(|cell| {
                if let Some(u) = cell.borrow_mut().take() {
                    unsafe {
                        let _ = DeleteObject(HGDIOBJ(u.font_title.0));
                        let _ = DeleteObject(HGDIOBJ(u.font_regular.0));
                        let _ = DeleteObject(HGDIOBJ(u.font_bold.0));
                        let _ = DeleteObject(HGDIOBJ(u.bg_brush.0));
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
    if args.iter().any(|a| a.eq_ignore_ascii_case("/install") || a.eq_ignore_ascii_case("--install")) {
        if let Err(e) = perform_install(&InstallOptions::default(), |_, _| {}) {
            eprintln!("UltiKey silent install failed: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|a| a.eq_ignore_ascii_case("/uninstall") || a.eq_ignore_ascii_case("--uninstall")) {
        if let Err(e) = perform_uninstall(|_, _| {}) {
            eprintln!("UltiKey silent uninstall failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    let icc = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_PROGRESS_CLASS,
    };
    unsafe {
        let _ = InitCommonControlsEx(&icc);
    }

    let dpi = get_dpi();
    let win_w = s(500, dpi);
    let win_h = s(404, dpi);
    let sx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let sy = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let x = ((sx - win_w) / 2).max(40);
    let y = ((sy - win_h) / 2).max(40);

    let Ok(hmod) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let hinstance: HINSTANCE = hmod.into();
    let cls_w = to_wide_null(WINDOW_CLASS);
    let title_w = to_wide_null(WINDOW_TITLE);
    let bg = unsafe { CreateSolidBrush(COLORREF(0x00FFFFFF)) };

    let wc = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: hinstance,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: bg,
        lpszClassName: PCWSTR(cls_w.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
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
        unsafe {
            let _ = DeleteObject(HGDIOBJ(bg.0));
        }
        return;
    };

    let ui = build_ui(hwnd, hinstance);
    UI.with(|cell| *cell.borrow_mut() = Some(ui));

    // Lock Windows 11 DWM title bar to crisp pure-white Light theme matching UltiKey.exe
    let dark_mode: i32 = 0;
    let caption_white = COLORREF(0x00FF_FFFF);
    let text_slate = COLORREF(0x002A_170F);
    let border_hairline = COLORREF(0x00F0_E8E2);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_mode as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&caption_white as *const COLORREF).cast(),
            std::mem::size_of::<COLORREF>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            (&text_slate as *const COLORREF).cast(),
            std::mem::size_of::<COLORREF>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border_hairline as *const COLORREF).cast(),
            std::mem::size_of::<COLORREF>() as u32,
        );
    }

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = DeleteObject(HGDIOBJ(bg.0));
    }
}
