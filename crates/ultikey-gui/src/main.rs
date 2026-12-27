// Rust | crates/ultikey-gui/src/main.rs | Modern Windows 11 UltiKey Control Panel (eframe + Native V/E Tray)
#![windows_subsystem = "windows"]

mod autostart;
mod clipboard;
mod file_dialog;
mod hook_engine;
mod icons;
mod osd;
mod snip;
mod tabs;
mod tray;
mod tray_flyout;
mod ui_kit;
mod updater;

use eframe::egui::{
    self, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, RichText, ScrollArea,
    Stroke, TextEdit, ViewportBuilder, ViewportCommand, vec2,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime};
use tray::{
    GUI_WINDOW_TITLE, TRAY_WINDOW_CLASS, TrayController, TrayUiCommand, WM_TRAY_SHOW_EXISTING,
    set_gui_needs_initial_center, spawn_tray,
};
use ui_kit::{
    ActionIcon, ButtonTone, NavIcon, Palette, SectionIcon, app_preset_chip, app_preset_chip_width,
    apply_visuals, card_divider, custom_white_titlebar, draw_brand_badge, icon_action_button,
    icon_action_button_width, keycap_badge, keycap_badge_width, nav_item, page_header,
    primary_button, section_card, section_card_icon, segmented_control_width, setting_row,
    split_row, status_dot, themed_scroll_area, toggle_switch, vector_arrow_right,
};
use ultikey_core::app_memory::{
    clear_app_states, default_app_states_path, load_app_states, remove_app_state, set_app_state,
};
use ultikey_core::config::{AppConfig, AppToggleHotkey, MacroContext, preview_macro_template};
use ultikey_core::converter::{
    LegacyEncoding, auto_legacy_to_unicode, convert_rtf_to_unicode, decode_cp1252_bytes,
    invert_case, nfd_to_nfc, strip_vietnamese_diacritics, tcvn3_to_unicode, to_title_case,
    unicode_to_tcvn3, unicode_to_vni_windows, vni_windows_to_unicode,
};
use ultikey_core::diagnostics::{CheckStatus, HealthCheck, run_tsf_doctor};
use ultikey_core::logger::{
    LogLevel, default_log_path, install_panic_hook, log_line, read_tail_lines,
};
use ultikey_core::{InputMethod, ToneStyle};
use updater::{CURRENT_VERSION, ReleaseInfo, check_latest_release};
use windows::Win32::Foundation::{
    COLORREF, CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, POINT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWM_BB_ENABLE, DWM_BLURBEHIND, DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE,
    DWMNCRP_DISABLED, DWMNCRP_ENABLED, DWMSBT_TRANSIENTWINDOW, DWMWA_BORDER_COLOR,
    DWMWA_CAPTION_COLOR, DWMWA_NCRENDERING_POLICY, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_TEXT_COLOR,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUNDSMALL,
    DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, DispatchMessageW, FindWindowW, GWL_STYLE, GetCursorPos,
    GetWindowLongPtrW, GetWindowThreadProcessId, ICON_BIG, ICON_SMALL, MSG, PM_REMOVE,
    PeekMessageW, PostMessageW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, TranslateMessage, WM_SETICON, WS_CAPTION,
    WS_SYSMENU,
};
use windows_core::PCWSTR;

const SINGLE_INSTANCE_MUTEX: &str = "Local\\UltiKeyModernControlPanelMutex";
const MAIN_WINDOW_W: f32 = 1064.0;
const MAIN_WINDOW_H: f32 = 680.0;
const WINDOW_CORNER_RADIUS: u8 = 5;

const PRESET_DEV_APPS: &[(&str, &str)] = &[
    ("VS Code", "code.exe"),
    ("Cursor", "cursor.exe"),
    ("Windows Terminal", "windowsterminal.exe"),
    ("PowerShell", "powershell.exe"),
    ("PowerShell 7", "pwsh.exe"),
    ("CMD", "cmd.exe"),
    ("Visual Studio", "devenv.exe"),
    ("IntelliJ IDEA", "idea64.exe"),
    ("Rider", "rider64.exe"),
    ("WezTerm", "wezterm-gui.exe"),
    ("Alacritty", "alacritty.exe"),
    ("Sublime Text", "sublime_text.exe"),
];

const PRESET_GAME_APPS: &[(&str, &str)] = &[
    ("League of Legends", "league of legends.exe"),
    ("Valorant", "valorant-win64-shipping.exe"),
    ("CS2", "cs2.exe"),
    ("Dota 2", "dota2.exe"),
    ("Genshin Impact", "genshinimpact.exe"),
    ("Roblox", "robloxplayerbeta.exe"),
    ("Minecraft", "javaw.exe"),
    ("PUBG", "tslgame.exe"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum NavTab {
    General,
    Macros,
    SmartApps,
    Tools,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileDialogAction {
    ImportUnikeyMacro,
    ExportUnikeyMacro,
    ExportBackupJson,
    ImportBackupJson,
    ConvertTextOrRtfFile,
}

struct UltiKeyApp {
    cfg_path: PathBuf,
    cfg_mtime: Option<SystemTime>,
    last_cfg_poll: Instant,
    shared_cfg: Arc<Mutex<AppConfig>>,
    tray_cfg_dirty: Arc<AtomicBool>,
    cfg: AppConfig,
    autostart_on: bool,
    admin_autostart_on: bool,
    is_elevated: bool,
    active_tab: NavTab,
    // Macro tab inputs
    new_macro_key: String,
    new_macro_val: String,
    macro_filter: String,
    macro_guide_open: bool,
    // Smart Apps tab input + cached per-app memory (refreshed on mtime change, never 60fps disk read)
    new_app_exe: String,
    new_method_exe: String,
    new_method_val: InputMethod,
    app_states_path: PathBuf,
    app_states_mtime: Option<SystemTime>,
    learned_app_states: BTreeMap<String, bool>,
    // Custom Whitelist input
    new_ignore_word: String,
    // Live test box
    test_pad: String,
    // Tools tab preview / backup path / live TSF doctor
    tool_preview: String,
    backup_path_input: String,
    doctor_checks: Vec<HealthCheck>,
    // Non-blocking worker-thread file picker (prevents modal Win32 loop re-entrancy inside eframe::update)
    dialog_rx: Option<mpsc::Receiver<(FileDialogAction, Option<PathBuf>)>>,
    // Non-blocking screen snip outcome channel (for in-GUI "Chụp màn hình ngay" button)
    snip_rx: Option<mpsc::Receiver<snip::SnipOutcome>>,
    // Non-blocking GitHub Releases update checker
    update_repo_input: String,
    update_rx: Option<mpsc::Receiver<Result<ReleaseInfo, String>>>,
    update_checking: bool,
    update_result: Option<Result<ReleaseInfo, String>>,
    // Logs tab
    log_lines: Vec<String>,
    log_only_errors: bool,
    last_log_refresh: Instant,
    // Status toast
    status_msg: String,
    status_ok: bool,
    // Native tray bridge (tray & hook engine live in main() across Settings open/close cycles)
    tray: TrayController,
    tray_rx: Arc<Mutex<mpsc::Receiver<TrayUiCommand>>>,
    force_quit: Arc<AtomicBool>,
    gui_hwnd: Option<HWND>,
    titlebar_styled: bool,
    dwm_native_acrylic: bool,
    icon_tex_dpi_key: u32,
    app_icon_title_tex: Option<egui::TextureHandle>,
    app_icon_brand_tex: Option<egui::TextureHandle>,
}

fn nav_tab_from_flyout(tab: tray_flyout::FlyoutNavTarget) -> NavTab {
    match tab {
        tray_flyout::FlyoutNavTarget::General => NavTab::General,
        tray_flyout::FlyoutNavTarget::Macros => NavTab::Macros,
        tray_flyout::FlyoutNavTarget::Tools => NavTab::Tools,
        tray_flyout::FlyoutNavTarget::Logs => NavTab::Logs,
    }
}

struct SettingsSession {
    initial_tab: NavTab,
    initial_status: Option<String>,
    cfg_path: PathBuf,
    shared_cfg: Arc<Mutex<AppConfig>>,
    tray_cfg_dirty: Arc<AtomicBool>,
    force_quit: Arc<AtomicBool>,
    active_egui_ctx: Arc<Mutex<Option<egui::Context>>>,
    tray: TrayController,
    tray_rx: Arc<Mutex<mpsc::Receiver<TrayUiCommand>>>,
}

impl UltiKeyApp {
    fn new(cc: &eframe::CreationContext<'_>, session: SettingsSession) -> Self {
        cc.egui_ctx.set_theme(egui::ThemePreference::Light);
        load_windows_vietnamese_fonts(&cc.egui_ctx);
        if let Ok(mut slot) = session.active_egui_ctx.lock() {
            *slot = Some(cc.egui_ctx.clone());
        }

        let cfg = session
            .shared_cfg
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|_| AppConfig::load_or_default(&session.cfg_path));
        let cfg_mtime = fs::metadata(&session.cfg_path)
            .and_then(|m| m.modified())
            .ok();
        let app_states_path = default_app_states_path();
        let app_states_mtime = fs::metadata(&app_states_path)
            .and_then(|m| m.modified())
            .ok();
        let learned_app_states = load_app_states(&app_states_path);
        let autostart_on = autostart::is_autostart_enabled();
        let admin_autostart_on = autostart::is_admin_autostart_enabled();
        let is_elevated = autostart::is_current_process_elevated();

        let log_lines = read_tail_lines(&default_log_path(), 120);
        let update_repo_input = cfg.update_repo.clone();
        let doctor_checks = if session.initial_tab == NavTab::Tools {
            run_tsf_doctor()
        } else {
            Vec::new()
        };

        Self {
            cfg_path: session.cfg_path,
            cfg_mtime,
            last_cfg_poll: Instant::now(),
            shared_cfg: session.shared_cfg,
            tray_cfg_dirty: session.tray_cfg_dirty,
            cfg,
            autostart_on,
            admin_autostart_on,
            is_elevated,
            active_tab: session.initial_tab,
            new_macro_key: String::new(),
            new_macro_val: String::new(),
            macro_filter: String::new(),
            macro_guide_open: false,
            new_app_exe: String::new(),
            new_method_exe: String::new(),
            new_method_val: InputMethod::Vni,
            app_states_path,
            app_states_mtime,
            learned_app_states,
            new_ignore_word: String::new(),
            test_pad: String::new(),
            tool_preview: String::new(),
            backup_path_input: std::env::var("USERPROFILE")
                .map(|h| format!(r"{h}\Desktop\ultikey-backup.json"))
                .unwrap_or_else(|_| r"C:\ProgramData\UltiKey\ultikey-backup.json".to_string()),
            doctor_checks,
            dialog_rx: None,
            snip_rx: None,
            update_repo_input,
            update_rx: None,
            update_checking: false,
            update_result: None,
            log_lines,
            log_only_errors: false,
            last_log_refresh: Instant::now(),
            status_msg: session
                .initial_status
                .unwrap_or_else(|| "Sẵn sàng · Bộ gõ độc lập đang hoạt động".to_string()),
            status_ok: true,
            tray: session.tray,
            tray_rx: session.tray_rx,
            force_quit: session.force_quit,
            gui_hwnd: None,
            titlebar_styled: false,
            dwm_native_acrylic: false,
            icon_tex_dpi_key: 0,
            app_icon_title_tex: None,
            app_icon_brand_tex: None,
        }
    }

    fn refresh_learned_app_states(&mut self) {
        self.app_states_mtime = fs::metadata(&self.app_states_path)
            .and_then(|m| m.modified())
            .ok();
        self.learned_app_states = load_app_states(&self.app_states_path);
    }

    fn poll_external_config(&mut self) {
        if self.last_cfg_poll.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_cfg_poll = Instant::now();
        let disk_mtime = fs::metadata(&self.cfg_path).and_then(|m| m.modified()).ok();
        if disk_mtime != self.cfg_mtime
            && let Ok(loaded) = AppConfig::load_strict(&self.cfg_path)
        {
            self.cfg_mtime = disk_mtime;
            if loaded.update_repo != self.cfg.update_repo {
                self.update_repo_input = loaded.update_repo.clone();
            }
            self.cfg = loaded.clone();
            if let Ok(mut g) = self.shared_cfg.lock() {
                *g = loaded;
            }
            self.tray.notify_config_changed();
        }
        let app_mtime = fs::metadata(&self.app_states_path)
            .and_then(|m| m.modified())
            .ok();
        if app_mtime != self.app_states_mtime {
            self.app_states_mtime = app_mtime;
            self.learned_app_states = load_app_states(&self.app_states_path);
        }
    }

    fn pull_shared_config(&mut self) {
        if let Ok(g) = self.shared_cfg.lock() {
            if g.update_repo != self.cfg.update_repo {
                self.update_repo_input = g.update_repo.clone();
            }
            self.cfg = g.clone();
        }
    }

    fn save_config(&mut self, note: &str) {
        if let Ok(mut g) = self.shared_cfg.lock() {
            *g = self.cfg.clone();
        }
        match self.cfg.save(&self.cfg_path) {
            Ok(()) => {
                self.cfg_mtime = fs::metadata(&self.cfg_path).and_then(|m| m.modified()).ok();
                self.status_msg = note.to_string();
                self.status_ok = true;
            }
            Err(e) => {
                log_line(
                    LogLevel::Error,
                    "ultikey-gui",
                    None,
                    &format!("Failed to save {}: {e}", self.cfg_path.display()),
                );
                self.status_msg = "Không ghi được config.json (xem Nhật ký)".to_string();
                self.status_ok = false;
            }
        }
        self.tray.notify_config_changed();
    }

    fn refresh_logs(&mut self) {
        self.log_lines = read_tail_lines(&default_log_path(), 150);
        self.last_log_refresh = Instant::now();
    }

    fn open_log_notepad() {
        let path = default_log_path();
        if !path.exists() {
            log_line(
                LogLevel::Info,
                "ultikey-gui",
                None,
                "Initialized ultikey.log",
            );
        }
        let _ = Command::new("notepad.exe").arg(&path).spawn();
    }

    fn spawn_file_dialog(
        &mut self,
        ctx: &egui::Context,
        action: FileDialogAction,
        job: impl FnOnce() -> Option<PathBuf> + Send + 'static,
    ) {
        if self.dialog_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.dialog_rx = Some(rx);
        std::thread::spawn(move || {
            let res = job();
            let _ = tx.send((action, res));
            ctx_clone.request_repaint();
        });
    }

    fn poll_file_dialog(&mut self) {
        let finished = match self.dialog_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.dialog_rx = None;
                None
            }
            _ => None,
        };
        let Some((action, maybe_path)) = finished else {
            return;
        };
        self.dialog_rx = None;
        let Some(path) = maybe_path else {
            return;
        };

        match action {
            FileDialogAction::ImportUnikeyMacro => match read_text_auto_encoding(&path) {
                Ok(content) => {
                    let n = self.cfg.import_unikey_macro_text(&content);
                    if n > 0 {
                        self.save_config(&format!("Đã nhập {n} macro từ {}", path.display()));
                    } else {
                        self.status_msg =
                            "Không tìm thấy dòng key:value hợp lệ trong tệp".to_string();
                        self.status_ok = false;
                    }
                }
                Err(e) => {
                    self.status_msg = format!("Không đọc được tệp: {e}");
                    self.status_ok = false;
                }
            },
            FileDialogAction::ExportUnikeyMacro => {
                let text = self.cfg.export_unikey_macro_text();
                match fs::write(&path, text) {
                    Ok(()) => {
                        self.status_msg = format!(
                            "Đã xuất {} macro ra {}",
                            self.cfg.macros.len(),
                            path.display()
                        );
                        self.status_ok = true;
                    }
                    Err(e) => {
                        self.status_msg = format!("Lỗi xuất macro: {e}");
                        self.status_ok = false;
                    }
                }
            }
            FileDialogAction::ExportBackupJson => {
                self.backup_path_input = path.to_string_lossy().to_string();
                match self.cfg.save(&path) {
                    Ok(()) => {
                        self.status_msg = format!("Đã xuất sao lưu tại {}", path.display());
                        self.status_ok = true;
                    }
                    Err(e) => {
                        self.status_msg = format!("Lỗi xuất sao lưu: {e}");
                        self.status_ok = false;
                    }
                }
            }
            FileDialogAction::ImportBackupJson => {
                self.backup_path_input = path.to_string_lossy().to_string();
                match AppConfig::load_strict(&path) {
                    Ok(mut imported) => {
                        imported.enabled = true;
                        self.update_repo_input = imported.update_repo.clone();
                        self.cfg = imported;
                        self.save_config("Đã khôi phục cấu hình từ file sao lưu");
                    }
                    Err(_) => {
                        self.status_msg = "Không đọc được file JSON sao lưu hợp lệ".to_string();
                        self.status_ok = false;
                    }
                }
            }
            FileDialogAction::ConvertTextOrRtfFile => {
                let is_rtf = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("rtf"))
                    .unwrap_or(false);
                let out_path = {
                    let stem = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("converted");
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("txt");
                    path.with_file_name(format!("{stem}_unicode.{ext}"))
                };
                if is_rtf {
                    match fs::read(&path) {
                        Ok(bytes) => {
                            let raw_rtf = decode_text_bytes(&bytes);
                            let (enc, converted) = convert_rtf_to_unicode(&raw_rtf);
                            if enc == LegacyEncoding::AlreadyUnicode {
                                self.status_msg =
                                    "Tệp RTF đã là Unicode dựng sẵn (không cần chuyển)".to_string();
                                self.status_ok = true;
                            } else if let Err(e) = fs::write(&out_path, converted.as_bytes()) {
                                self.status_msg = format!("Không ghi được tệp RTF: {e}");
                                self.status_ok = false;
                            } else {
                                self.status_msg = format!(
                                    "Đã chuyển mã RTF -> Unicode tại {}",
                                    out_path.display()
                                );
                                self.status_ok = true;
                            }
                        }
                        Err(e) => {
                            self.status_msg = format!("Không đọc được tệp RTF: {e}");
                            self.status_ok = false;
                        }
                    }
                } else {
                    match read_text_auto_encoding(&path) {
                        Ok(src) => {
                            let (enc, converted) = auto_legacy_to_unicode(&src);
                            if enc == LegacyEncoding::AlreadyUnicode {
                                self.status_msg =
                                    "Tệp văn bản đã là Unicode dựng sẵn (không cần chuyển)"
                                        .to_string();
                                self.status_ok = true;
                            } else if let Err(e) = fs::write(&out_path, &converted) {
                                self.status_msg = format!("Không ghi được tệp kết quả: {e}");
                                self.status_ok = false;
                            } else {
                                self.tool_preview = converted.chars().take(400).collect();
                                self.status_msg = format!(
                                    "Đã chuyển mã tệp -> Unicode UTF-8 tại {}",
                                    out_path.display()
                                );
                                self.status_ok = true;
                            }
                        }
                        Err(e) => {
                            self.status_msg = format!("Không đọc được tệp: {e}");
                            self.status_ok = false;
                        }
                    }
                }
            }
        }
    }

    fn drain_tray_events(&mut self, ctx: &egui::Context) {
        if self.tray_cfg_dirty.swap(false, Ordering::SeqCst) {
            self.pull_shared_config();
        }
        let mut events = Vec::new();
        if let Ok(rx) = self.tray_rx.lock() {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            match ev {
                TrayUiCommand::ShowWindow => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    ctx.request_repaint_after(Duration::from_millis(60));
                }
                TrayUiCommand::StatusNote(note) => {
                    self.status_msg = note;
                    self.status_ok = true;
                }
                TrayUiCommand::OpenTab(tab) => {
                    self.active_tab = nav_tab_from_flyout(tab);
                    if self.active_tab == NavTab::Tools {
                        self.doctor_checks = run_tsf_doctor();
                    } else if self.active_tab == NavTab::Logs {
                        self.refresh_logs();
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayUiCommand::ExitApp => {
                    self.force_quit.store(true, Ordering::SeqCst);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    ctx.request_repaint();
                }
            }
        }
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.add_space(10.0);

        // Brand header
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            draw_brand_badge(ui, p, 36.0, self.app_icon_brand_tex.as_ref());
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("UltiKey")
                        .size(17.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("v0.2 · Standalone")
                        .size(11.0)
                        .color(p.text_muted),
                );
            });
        });

        ui.add_space(14.0);

        // Live V/E status pill (click directly or use toggle hotkey / tray icon — no Windows ENG/VIE switcher)
        let m = match self.cfg.method {
            InputMethod::Telex => "Telex",
            InputMethod::SimpleTelex => "Simple Telex",
            InputMethod::Vni => "VNI",
        };
        let is_vi = self.tray.is_vietnamese();
        let hotkey_lbl = self.cfg.app_toggle_hotkey.label();
        let pill = egui::Frame::new()
            .fill(p.bg_card)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(5))
            .shadow(egui::Shadow {
                offset: [0, 2],
                blur: 8,
                spread: 0,
                color: egui::Color32::from_black_alpha(15),
            })
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    status_dot(ui, if is_vi { p.accent } else { p.switch_off });
                    let status_label = if is_vi {
                        format!("Tiếng Việt · {m}")
                    } else {
                        "Tiếng Anh (E)".to_string()
                    };
                    ui.label(
                        RichText::new(status_label)
                            .size(12.5)
                            .strong()
                            .color(p.text_primary),
                    );
                });
                ui.label(
                    RichText::new(format!("Đổi V / E: {hotkey_lbl} · Tray"))
                        .size(11.0)
                        .color(p.text_secondary),
                );
            });
        if pill.response.interact(egui::Sense::click()).clicked() {
            self.tray.set_vietnamese(!is_vi);
            self.cfg.enabled = !is_vi;
            self.status_msg = if !is_vi {
                "Đã bật gõ tiếng Việt".to_string()
            } else {
                "Đã chuyển sang tiếng Anh".to_string()
            };
            self.status_ok = true;
        }

        ui.add_space(16.0);
        ui.label(
            RichText::new("ĐIỀU KHIỂN")
                .size(10.5)
                .strong()
                .color(p.text_muted),
        );
        ui.add_space(6.0);

        if nav_item(
            ui,
            p,
            NavIcon::General,
            "Tổng quan",
            self.active_tab == NavTab::General,
        )
        .clicked()
        {
            self.active_tab = NavTab::General;
        }
        if nav_item(
            ui,
            p,
            NavIcon::Macros,
            "Gõ tắt (Macro)",
            self.active_tab == NavTab::Macros,
        )
        .clicked()
        {
            self.active_tab = NavTab::Macros;
        }
        if nav_item(
            ui,
            p,
            NavIcon::Apps,
            "App thông minh",
            self.active_tab == NavTab::SmartApps,
        )
        .clicked()
        {
            self.active_tab = NavTab::SmartApps;
        }
        if nav_item(
            ui,
            p,
            NavIcon::Tools,
            "Công cụ & Sao lưu",
            self.active_tab == NavTab::Tools,
        )
        .clicked()
        {
            self.active_tab = NavTab::Tools;
            if self.doctor_checks.is_empty() {
                self.doctor_checks = run_tsf_doctor();
            }
        }
        if nav_item(
            ui,
            p,
            NavIcon::Logs,
            "Nhật ký & Lỗi",
            self.active_tab == NavTab::Logs,
        )
        .clicked()
        {
            self.active_tab = NavTab::Logs;
            self.refresh_logs();
        }

        // Bottom sidebar actions (equal 50/50 split filling full sidebar width)
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(6.0);
            let gap = 8.0;
            let btn_w = ((ui.available_width() - gap) * 0.5).floor().max(64.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if icon_action_button_width(
                    ui,
                    p,
                    Some(ActionIcon::HideTray),
                    "Ẩn",
                    ButtonTone::Secondary,
                    Some(btn_w),
                )
                .clicked()
                {
                    // Close the Settings viewport cleanly so eframe returns and idles at 0% CPU
                    // while the tray & hook engine remain active in the background.
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    ctx.request_repaint();
                }
                if icon_action_button_width(
                    ui,
                    p,
                    Some(ActionIcon::Power),
                    "Thoát",
                    ButtonTone::Danger,
                    Some(btn_w),
                )
                .clicked()
                {
                    self.force_quit.store(true, Ordering::SeqCst);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    ctx.request_repaint();
                }
            });
        });
    }
}

impl eframe::App for UltiKeyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Preserve full per-pixel alpha in the swapchain so Windows DWM blur-behind / Acrylic shines through
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.gui_hwnd.is_none() {
            let title_w = to_wide_null(GUI_WINDOW_TITLE);
            if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title_w.as_ptr())) } {
                self.gui_hwnd = Some(hwnd);
            }
        }
        if let Some(hwnd) = self.gui_hwnd {
            if !self.titlebar_styled {
                self.dwm_native_acrylic = apply_white_light_titlebar(hwnd);
                self.titlebar_styled = true;
                ctx.request_repaint_after(Duration::from_millis(60));
            } else {
                // winit's WindowFlags::apply_diff re-applies WS_CAPTION | WS_SYSMENU whenever
                // visibility/maximize state changes; re-strip immediately if restored.
                let strip_mask = WS_CAPTION.0 | WS_SYSMENU.0;
                let cur_style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
                if (cur_style & strip_mask) != 0 {
                    self.dwm_native_acrylic = apply_white_light_titlebar(hwnd);
                }
            }
        }

        // Closing [X] simply exits the on-demand Settings window; main() keeps UltiKey alive in tray.

        self.poll_external_config();
        self.drain_tray_events(ctx);
        self.poll_file_dialog();
        if let Some(rx) = &self.snip_rx {
            match rx.try_recv() {
                Ok(outcome) => {
                    match outcome {
                        snip::SnipOutcome::Copied { width, height } => {
                            self.status_msg = format!(
                                "Đã chụp màn hình ({width}×{height}) vào Clipboard — nhấn Ctrl+V để dán"
                            );
                            self.status_ok = true;
                        }
                        snip::SnipOutcome::SavedAndCopied {
                            width,
                            height,
                            path,
                        } => {
                            self.status_msg = format!(
                                "Đã chụp ({width}×{height}) và lưu tại {path}"
                            );
                            self.status_ok = true;
                        }
                        snip::SnipOutcome::Failed(msg) => {
                            self.status_msg = format!("Lỗi chụp màn hình: {msg}");
                            self.status_ok = false;
                        }
                        snip::SnipOutcome::Cancelled => {}
                    }
                    self.snip_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.snip_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        match self.update_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(res)) => {
                self.update_checking = false;
                match &res {
                    Ok(info) if info.is_newer => {
                        self.status_msg = format!("Có phiên bản mới: {}", info.tag);
                        self.status_ok = true;
                    }
                    Ok(info) => {
                        self.status_msg =
                            format!("UltiKey đang ở phiên bản mới nhất ({})", info.tag);
                        self.status_ok = true;
                    }
                    Err(e) => {
                        self.status_msg = e.clone();
                        self.status_ok = false;
                    }
                }
                self.update_result = Some(res);
                self.update_rx = None;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.update_checking = false;
                self.update_rx = None;
                self.status_msg = "Kiểm tra cập nhật bị gián đoạn".to_string();
                self.status_ok = false;
            }
            _ => {}
        }

        let ppp = ctx.pixels_per_point();
        let dpi_key = (ppp * 100.0).round() as u32;
        if self.icon_tex_dpi_key != dpi_key {
            self.icon_tex_dpi_key = dpi_key;
            let title_px = (18.0 * ppp).round().max(16.0) as u32;
            let brand_px = (36.0 * ppp).round().max(24.0) as u32;
            self.app_icon_title_tex =
                icons::load_app_icon_texture_sized(ctx, "ultikey_app_icon_title", title_px);
            self.app_icon_brand_tex =
                icons::load_app_icon_texture_sized(ctx, "ultikey_app_icon_brand", brand_px);
        }

        let p = if self.dwm_native_acrylic {
            Palette::light()
        } else {
            Palette::light_opaque()
        };
        apply_visuals(ctx, &p);

        let screen_rect = ctx.screen_rect();
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let corner_r = if is_maximized { 0 } else { WINDOW_CORNER_RADIUS };

        // Unified 5px rounded window backdrop + exact sidebar/footer fills painted FIRST in LayerId::background()
        // strictly bounded to `screen_rect` so no egui panel overflow can ever push SW/SE corners past the clip rect.
        const SIDEBAR_W: f32 = 214.0;
        const TITLEBAR_H: f32 = 34.0;
        const FOOTER_H: f32 = 32.0;
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        bg_painter.rect_filled(screen_rect, CornerRadius::same(corner_r), p.bg_canvas);
        let sidebar_bg_rect = egui::Rect::from_min_max(
            egui::pos2(screen_rect.left(), screen_rect.top() + TITLEBAR_H),
            egui::pos2(screen_rect.left() + SIDEBAR_W, screen_rect.bottom()),
        );
        bg_painter.rect_filled(
            sidebar_bg_rect,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: corner_r,
                se: 0,
            },
            p.bg_sidebar,
        );
        let footer_bg_rect = egui::Rect::from_min_max(
            egui::pos2(screen_rect.left() + SIDEBAR_W, screen_rect.bottom() - FOOTER_H),
            screen_rect.max,
        );
        bg_painter.rect_filled(
            footer_bg_rect,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: 0,
                se: corner_r,
            },
            p.bg_footer,
        );

        // Outer 1px rounded border (drawn before titlebar so hovered red Close [×] sits cleanly on top)
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("ultikey_outer_border"),
        ))
        .rect_stroke(
            screen_rect,
            CornerRadius::same(corner_r),
            Stroke::new(1.0_f32, p.border),
            egui::StrokeKind::Inside,
        );

        // Custom Light title bar (works identically on Windows 10 & Windows 11,
        // completely immune to Windows Accent Color / Dark Mode title bar override).
        egui::TopBottomPanel::top("ultikey_custom_titlebar")
            .exact_height(34.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if custom_white_titlebar(
                    ui,
                    ctx,
                    &p,
                    GUI_WINDOW_TITLE,
                    self.app_icon_title_tex.as_ref(),
                ) {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    ctx.request_repaint();
                }
            });

        // Edge resize handles for borderless window
        // (disabled when maximized and excluded over the top-right caption buttons so Close [x] always wins).
        if !is_maximized
            && let Some(pos) = ctx.input(|i| i.pointer.hover_pos())
        {
            let over_caption_buttons =
                pos.y <= screen_rect.top() + 34.0 && pos.x >= screen_rect.right() - 138.0;
            if !over_caption_buttons {
                let edge = 5.0;
                let right_edge =
                    if pos.y > screen_rect.top() + TITLEBAR_H && pos.y < screen_rect.bottom() - FOOTER_H {
                        3.0
                    } else {
                        edge
                    };
                let on_l = pos.x <= screen_rect.left() + edge;
                let on_r = pos.x >= screen_rect.right() - right_edge;
                let on_t = pos.y <= screen_rect.top() + edge;
                let on_b = pos.y >= screen_rect.bottom() - edge;
                let dir = match (on_l, on_r, on_t, on_b) {
                    (true, _, true, _) => Some((
                        egui::CursorIcon::ResizeNwSe,
                        egui::ResizeDirection::NorthWest,
                    )),
                    (_, true, true, _) => Some((
                        egui::CursorIcon::ResizeNeSw,
                        egui::ResizeDirection::NorthEast,
                    )),
                    (true, _, _, true) => Some((
                        egui::CursorIcon::ResizeNeSw,
                        egui::ResizeDirection::SouthWest,
                    )),
                    (_, true, _, true) => Some((
                        egui::CursorIcon::ResizeNwSe,
                        egui::ResizeDirection::SouthEast,
                    )),
                    (true, _, _, _) => Some((
                        egui::CursorIcon::ResizeHorizontal,
                        egui::ResizeDirection::West,
                    )),
                    (_, true, _, _) => Some((
                        egui::CursorIcon::ResizeHorizontal,
                        egui::ResizeDirection::East,
                    )),
                    (_, _, true, _) => Some((
                        egui::CursorIcon::ResizeVertical,
                        egui::ResizeDirection::North,
                    )),
                    (_, _, _, true) => Some((
                        egui::CursorIcon::ResizeVertical,
                        egui::ResizeDirection::South,
                    )),
                    _ => None,
                };
                if let Some((cursor, resize_dir)) = dir {
                    ctx.set_cursor_icon(cursor);
                    if ctx.input(|i| i.pointer.primary_pressed()) {
                        ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
                    }
                }
            }
        }

        // Left navigation sidebar (transparent Frame — rounded SW backdrop painted strictly inside screen_rect above)
        egui::SidePanel::left("ultikey_sidebar")
            .exact_width(SIDEBAR_W)
            .resizable(false)
            .show_separator_line(true)
            .frame(egui::Frame::NONE.inner_margin(Margin::symmetric(12, 10)))
            .show(ctx, |ui| {
                ui.set_max_width(SIDEBAR_W - 24.0);
                self.render_sidebar(ui, ctx, &p);
            });

        // Slim status footer bar (transparent Frame — rounded SE backdrop painted strictly inside screen_rect above)
        egui::TopBottomPanel::bottom("ultikey_footer")
            .exact_height(FOOTER_H)
            .show_separator_line(true)
            .frame(egui::Frame::NONE.inner_margin(Margin::symmetric(16, 4)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let dot_col = if self.status_ok { p.ok_green } else { p.vi_red };
                    status_dot(ui, dot_col);
                    ui.label(
                        RichText::new(&self.status_msg)
                            .size(11.5)
                            .color(p.text_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_action_button(
                            ui,
                            &p,
                            Some(ActionIcon::File),
                            "config.json",
                            ButtonTone::Subtle,
                        )
                        .clicked()
                        {
                            if !self.cfg_path.exists() {
                                let _ = self.cfg.save(&self.cfg_path);
                            }
                            let _ = Command::new("notepad.exe").arg(&self.cfg_path).spawn();
                        }
                    });
                });
            });

        // Main content workspace (zero outer margin so the vertical scrollbar sits flush
        // against the right window edge instead of floating over content cards; page padding
        // lives inside the ScrollArea).
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                themed_scroll_area(
                    ui,
                    &p,
                    ScrollArea::vertical()
                        .id_salt(("central_scroll", self.active_tab))
                        .auto_shrink([false, false]),
                    |ui| {
                        egui::Frame::NONE
                            .inner_margin(Margin::symmetric(24, 18))
                            .show(ui, |ui| {
                                match self.active_tab {
                                    NavTab::General => self.render_general_tab(ui, &p),
                                    NavTab::Macros => self.render_macros_tab(ui, &p),
                                    NavTab::SmartApps => self.render_smart_apps_tab(ui, &p),
                                    NavTab::Tools => self.render_tools_tab(ui, &p),
                                    NavTab::Logs => self.render_logs_tab(ui, &p),
                                }
                                ui.add_space(12.0);
                            });
                    },
                );
            });
    }
}

/// Load native Windows Segoe UI & Consolas fonts so all Vietnamese Unicode glyphs render sharply.
fn load_windows_vietnamese_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    for path in [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ] {
        if let Ok(bytes) = fs::read(path) {
            fonts.font_data.insert(
                "win_ui".to_owned(),
                std::sync::Arc::new(FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "win_ui".to_owned());
            break;
        }
    }

    if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts.font_data.insert(
            "win_mono".to_owned(),
            std::sync::Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "win_mono".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Configure window chrome & smooth anti-aliased 5px rounded corners:
/// - Windows 11 22H2+: native Acrylic backdrop (`DWMSBT_TRANSIENTWINDOW`) + smooth DWM corner rounding (`DWMWCP_ROUNDSMALL`).
/// - Windows 10: keeps winit's per-pixel alpha transparent OpenGL surface (zero 1-bit `SetWindowRgn` jaggies,
///   zero square `ACCENT_ENABLE_BLURBEHIND` corner bleed, `DWMNCRP_DISABLED` to prevent square DWM shadow).
///
/// Returns `true` when Windows 11 native Acrylic + DWM rounding is active.
fn apply_white_light_titlebar(hwnd: HWND) -> bool {
    let dark_mode: i32 = 0;
    let caption_white = COLORREF(0x00FF_FFFF); // RGB(255, 255, 255)
    let text_slate = COLORREF(0x002A_170F); // RGB(15, 23, 42)
    let border_hairline = COLORREF(0x00F0_E8E2); // RGB(226, 232, 240)
    let nc_enabled: u32 = DWMNCRP_ENABLED.0 as u32;
    let nc_disabled: u32 = DWMNCRP_DISABLED.0 as u32;
    let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUNDSMALL;
    let backdrop_acrylic: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW;
    let sheet_of_glass = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    let win11_acrylic = unsafe {
        // Strip WS_CAPTION | WS_SYSMENU (kept by winit for WM_NCCALCSIZE frameless mode) so DWM
        // never paints ghost native white `— □ ×` caption buttons behind our custom titlebar.
        let strip_mask = WS_CAPTION.0 | WS_SYSMENU.0;
        let win_style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        if (win_style as u32 & strip_mask) != 0 {
            let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, win_style & !(strip_mask as isize));
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_mode as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let dwm_round_ok = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner_pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of_val(&corner_pref) as u32,
        )
        .is_ok();
        let win11_backdrop_ok = dwm_round_ok
            && DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&backdrop_acrylic as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
                std::mem::size_of_val(&backdrop_acrylic) as u32,
            )
            .is_ok();

        if win11_backdrop_ok {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY,
                (&nc_enabled as *const u32).cast(),
                std::mem::size_of_val(&nc_enabled) as u32,
            );
            let clear_bb = DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE,
                fEnable: false.into(),
                ..Default::default()
            };
            let _ = DwmEnableBlurBehindWindow(hwnd, &clear_bb);
            let _ = DwmExtendFrameIntoClientArea(hwnd, &sheet_of_glass);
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
        } else {
            // Windows 10: disable DWM non-client frame/shadow so winit's transparent per-pixel
            // alpha swapchain renders 100% smooth GPU anti-aliased 5px corners with zero jaggies.
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY,
                (&nc_disabled as *const u32).cast(),
                std::mem::size_of_val(&nc_disabled) as u32,
            );
        }
        win11_backdrop_ok
    };
    // Bind the embedded multi-res PE #1 app icon asynchronously via PostMessageW
    // (avoids synchronous SendMessageW re-entry into winit's WndProc during eframe::update).
    if let Some(hicon_sm) = icons::load_embedded_icon(true) {
        unsafe {
            let _ = PostMessageW(
                Some(hwnd),
                WM_SETICON,
                WPARAM(ICON_SMALL as usize),
                LPARAM(hicon_sm.0 as isize),
            );
        }
    }
    if let Some(hicon_big) = icons::load_embedded_icon(false) {
        unsafe {
            let _ = PostMessageW(
                Some(hwnd),
                WM_SETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(hicon_big.0 as isize),
            );
        }
    }
    win11_acrylic
}

/// Compute the centered logical top-left position for a window of size `(logical_w, logical_h)`
/// inside the active monitor's taskbar-excluded work area (`rcWork`).
fn centered_work_area_position(logical_w: f32, logical_h: f32) -> Option<[f32; 2]> {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return None;
        }
        let mut dpi_x: u32 = 96;
        let mut dpi_y: u32 = 96;
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let scale = (dpi_x as f32 / 96.0).max(1.0);
        let work = mi.rcWork;
        let work_w = (work.right - work.left) as f32 / scale;
        let work_h = (work.bottom - work.top) as f32 / scale;
        let work_x = work.left as f32 / scale;
        let work_y = work.top as f32 / scale;
        let x = work_x + ((work_w - logical_w) * 0.5).max(0.0);
        let y = work_y + ((work_h - logical_h) * 0.5).max(0.0);
        Some([x.round(), y.round()])
    }
}

fn main() {
    install_panic_hook("ultikey-gui");
    let start_minimized = std::env::args().any(|a| a == "--minimized");

    // Single-instance guard: notify existing tray window to restore GUI if already running
    let mutex_w = to_wide_null(SINGLE_INSTANCE_MUTEX);
    let mutex_handle = unsafe { CreateMutexW(None, true, PCWSTR(mutex_w.as_ptr())).ok() };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !start_minimized {
            let tray_cls_w = to_wide_null(TRAY_WINDOW_CLASS);
            if let Ok(existing) =
                unsafe { FindWindowW(PCWSTR(tray_cls_w.as_ptr()), PCWSTR::null()) }
            {
                unsafe {
                    let mut existing_pid = 0u32;
                    GetWindowThreadProcessId(existing, Some(&mut existing_pid));
                    if existing_pid != 0 {
                        let _ = AllowSetForegroundWindow(existing_pid);
                    }
                    let _ =
                        PostMessageW(Some(existing), WM_TRAY_SHOW_EXISTING, WPARAM(0), LPARAM(0));
                }
            }
        }
        if let Some(h) = mutex_handle {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
        return;
    }

    log_line(
        LogLevel::Info,
        "ultikey-gui",
        None,
        "Launching modern UltiKey GUI",
    );

    set_gui_needs_initial_center(false);

    let cfg_path = AppConfig::default_path();
    let initial_cfg = AppConfig::load_or_default(&cfg_path);
    let shared_cfg = Arc::new(Mutex::new(initial_cfg));
    let tray_cfg_dirty = Arc::new(AtomicBool::new(false));
    let force_quit = Arc::new(AtomicBool::new(false));
    let active_egui_ctx: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));

    let (tray, tray_rx) = spawn_tray(
        shared_cfg.clone(),
        tray_cfg_dirty.clone(),
        force_quit.clone(),
        cfg_path.clone(),
        active_egui_ctx.clone(),
    );
    let tray_rx = Arc::new(Mutex::new(tray_rx));

    let mut pending_tab: Option<NavTab> = if start_minimized {
        None
    } else {
        Some(NavTab::General)
    };
    let mut pending_status: Option<String> = None;

    loop {
        if force_quit.load(Ordering::SeqCst) {
            break;
        }

        if let Some(initial_tab) = pending_tab.take() {
            let mut viewport = ViewportBuilder::default()
                .with_title(GUI_WINDOW_TITLE)
                .with_decorations(false)
                .with_transparent(true)
                .with_inner_size([MAIN_WINDOW_W, MAIN_WINDOW_H])
                .with_min_inner_size([800.0, 470.0])
                .with_resizable(true);

            if let Some(pos) = centered_work_area_position(MAIN_WINDOW_W, MAIN_WINDOW_H) {
                viewport = viewport.with_position(pos);
            }

            if let Some(icon) = icons::create_window_icon() {
                viewport = viewport.with_icon(std::sync::Arc::new(icon));
            }

            let options = eframe::NativeOptions {
                viewport,
                centered: true,
                persist_window: false,
                run_and_return: true,
                ..Default::default()
            };

            let session = SettingsSession {
                initial_tab,
                initial_status: pending_status.take(),
                cfg_path: cfg_path.clone(),
                shared_cfg: shared_cfg.clone(),
                tray_cfg_dirty: tray_cfg_dirty.clone(),
                force_quit: force_quit.clone(),
                active_egui_ctx: active_egui_ctx.clone(),
                tray: tray.clone(),
                tray_rx: tray_rx.clone(),
            };

            if let Err(e) = eframe::run_native(
                "UltiKey",
                options,
                Box::new(move |cc| Ok(Box::new(UltiKeyApp::new(cc, session)))),
            ) {
                log_line(
                    LogLevel::Error,
                    "ultikey-gui",
                    None,
                    &format!("eframe::run_native failed: {e}"),
                );
            }

            if let Ok(mut slot) = active_egui_ctx.lock() {
                *slot = None;
            }
            // winit's `Window::drop` posts `Winit::DestroyMsg` to this thread's Win32 message queue;
            // drain it immediately so the closed Settings HWND is destroyed before we sleep on tray_rx.
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if force_quit.load(Ordering::SeqCst) {
                break;
            }
            // Drain any events queued while Settings was closing
            if let Ok(rx) = tray_rx.lock() {
                while let Ok(ev) = rx.try_recv() {
                    match ev {
                        TrayUiCommand::ShowWindow => pending_tab = Some(NavTab::General),
                        TrayUiCommand::OpenTab(tab) => {
                            pending_tab = Some(nav_tab_from_flyout(tab));
                        }
                        TrayUiCommand::StatusNote(note) => pending_status = Some(note),
                        TrayUiCommand::ExitApp => force_quit.store(true, Ordering::SeqCst),
                    }
                }
            }
            continue;
        }

        // Settings window is closed: sleep 100% idle on OS condvar (0.00% CPU, zero OpenGL/winit spin)
        let next = tray_rx.lock().ok().and_then(|rx| rx.recv().ok());
        match next {
            Some(TrayUiCommand::ShowWindow) => pending_tab = Some(NavTab::General),
            Some(TrayUiCommand::OpenTab(tab)) => pending_tab = Some(nav_tab_from_flyout(tab)),
            Some(TrayUiCommand::StatusNote(note)) => pending_status = Some(note),
            Some(TrayUiCommand::ExitApp) | None => break,
        }
    }

    tray.shutdown();

    if let Some(h) = mutex_handle {
        unsafe {
            let _ = CloseHandle(h);
        }
    }
}

/// Decode UTF-8 (with or without BOM), native Windows/UniKey UTF-16 LE/BE, or legacy Windows-1252
/// ANSI text files (preserving TCVN3 / VNI-Windows bytes `0xA1..=0xFE` instead of replacing with U+FFFD).
fn decode_text_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (chunks, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = chunks.iter().map(|&c| u16::from_le_bytes(c)).collect();
        String::from_utf16_lossy(&units)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let (chunks, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = chunks.iter().map(|&c| u16::from_be_bytes(c)).collect();
        String::from_utf16_lossy(&units)
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        match std::str::from_utf8(&bytes[3..]) {
            Ok(s) => s.to_string(),
            Err(_) => decode_cp1252_bytes(&bytes[3..]),
        }
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => s.to_string(),
            Err(_) => decode_cp1252_bytes(bytes),
        }
    }
}

fn read_text_auto_encoding(path: &std::path::Path) -> std::io::Result<String> {
    let bytes = fs::read(path)?;
    Ok(decode_text_bytes(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_text_bytes_supports_unikey_utf16le_utf16be_and_utf8_bom() {
        let sample = ";DO NOT DELETE\n;vn:Việt Nam\n";
        let mut le = vec![0xFFu8, 0xFE];
        for u in sample.encode_utf16() {
            le.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_text_bytes(&le), sample);

        let mut be = vec![0xFEu8, 0xFF];
        for u in sample.encode_utf16() {
            be.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(decode_text_bytes(&be), sample);

        let mut utf8_bom = vec![0xEFu8, 0xBB, 0xBF];
        utf8_bom.extend_from_slice(sample.as_bytes());
        assert_eq!(decode_text_bytes(&utf8_bom), sample);

        // Legacy ANSI (Windows-1252) TCVN3 bytes (invalid UTF-8) MUST decode losslessly for conversion
        let ansi_tcvn3: &[u8] = b"Ti\xD5ng Vi\xD6t \xA7\xD1p \x93OK\x94";
        let decoded = decode_text_bytes(ansi_tcvn3);
        assert_eq!(
            auto_legacy_to_unicode(&decoded),
            (LegacyEncoding::Tcvn3, "Tiếng Việt Đẹp “OK”".to_string())
        );
    }

    #[test]
    fn frameless_glass_chrome_eliminates_dwm_caption_buttons() {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_BUTTON_BOUNDS, DwmGetWindowAttribute};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
        };

        let cls = to_wide_null("STATIC");
        let title = to_wide_null("UltiKeyCaptionBoundsTest");
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                400,
                300,
                None,
                None,
                None,
                None,
            )
            .expect("must create test window");

            apply_white_light_titlebar(hwnd);

            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            assert_eq!(style & WS_CAPTION.0, 0, "WS_CAPTION must be stripped");
            assert_eq!(style & WS_SYSMENU.0, 0, "WS_SYSMENU must be stripped");

            let mut rc = RECT::default();
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_BUTTON_BOUNDS,
                (&mut rc as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
            {
                assert_eq!(
                    rc.right - rc.left,
                    0,
                    "DWM must report zero-width caption buttons (no ghost — □ ×), got {rc:?}"
                );
            }
            let _ = DestroyWindow(hwnd);
        }
    }
}
