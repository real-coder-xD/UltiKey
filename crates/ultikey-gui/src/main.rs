// Rust | crates/ultikey-gui/src/main.rs | Modern Windows 11 UltiKey Control Panel (eframe + Native V/E Tray)
#![windows_subsystem = "windows"]

mod autostart;
mod clipboard;
mod file_dialog;
mod icons;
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
    ActionIcon, ButtonTone, NavIcon, Palette, app_preset_chip, apply_visuals, card_divider,
    custom_white_titlebar, draw_brand_badge, icon_action_button, keycap_badge, nav_item,
    primary_button, section_card, segmented_control, setting_row, status_dot, toggle_switch,
    vector_arrow_right,
};
use ultikey_core::app_memory::{
    clear_app_states, default_app_states_path, load_app_states, remove_app_state, set_app_state,
};
use ultikey_core::config::{AppConfig, AppToggleHotkey, MacroContext, preview_macro_template};
use ultikey_core::converter::{
    LegacyEncoding, auto_legacy_to_unicode, convert_rtf_to_unicode, decode_cp1252_bytes,
    invert_case, nfd_to_nfc, strip_vietnamese_diacritics, tcvn3_to_unicode, to_title_case,
    unicode_to_tcvn3, unicode_to_vni_windows, viqr_to_unicode, vni_windows_to_unicode,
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
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetCursorPos, GetWindowThreadProcessId, ICON_BIG,
    ICON_SMALL, PostMessageW, WM_SETICON,
};
use windows_core::PCWSTR;

const SINGLE_INSTANCE_MUTEX: &str = "Local\\UltiKeyModernControlPanelMutex";
const MAIN_WINDOW_W: f32 = 960.0;
const MAIN_WINDOW_H: f32 = 580.0;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    // Native tray bridge
    tray: TrayController,
    tray_rx: mpsc::Receiver<TrayUiCommand>,
    force_quit: Arc<AtomicBool>,
    started_minimized_applied: bool,
    start_minimized: bool,
    titlebar_styled: bool,
}

impl UltiKeyApp {
    fn new(cc: &eframe::CreationContext<'_>, start_minimized: bool) -> Self {
        cc.egui_ctx.set_theme(egui::ThemePreference::Light);
        load_windows_vietnamese_fonts(&cc.egui_ctx);

        let cfg_path = AppConfig::default_path();
        let mut cfg = AppConfig::load_or_default(&cfg_path);
        // Ensure TSF profile is always active when Windows is switched to VIE (UltiKey);
        // ENG <-> VIE switching is owned cleanly by Windows Win+Space.
        if !cfg.enabled {
            cfg.enabled = true;
            let _ = cfg.save(&cfg_path);
        }
        let cfg_mtime = fs::metadata(&cfg_path).and_then(|m| m.modified()).ok();
        let app_states_path = default_app_states_path();
        let app_states_mtime = fs::metadata(&app_states_path)
            .and_then(|m| m.modified())
            .ok();
        let learned_app_states = load_app_states(&app_states_path);
        let shared_cfg = Arc::new(Mutex::new(cfg.clone()));
        let tray_cfg_dirty = Arc::new(AtomicBool::new(false));
        let force_quit = Arc::new(AtomicBool::new(false));
        let autostart_on = autostart::is_autostart_enabled();

        let (tray, tray_rx) = spawn_tray(
            shared_cfg.clone(),
            tray_cfg_dirty.clone(),
            force_quit.clone(),
            cfg_path.clone(),
            cc.egui_ctx.clone(),
        );

        let log_lines = read_tail_lines(&default_log_path(), 120);
        let update_repo_input = cfg.update_repo.clone();

        Self {
            cfg_path,
            cfg_mtime,
            last_cfg_poll: Instant::now(),
            shared_cfg,
            tray_cfg_dirty,
            cfg,
            autostart_on,
            active_tab: NavTab::General,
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
            doctor_checks: Vec::new(),
            dialog_rx: None,
            update_repo_input,
            update_rx: None,
            update_checking: false,
            update_result: None,
            log_lines,
            log_only_errors: false,
            last_log_refresh: Instant::now(),
            status_msg: "Sẵn sàng · Windows TSF đang hoạt động".to_string(),
            status_ok: true,
            tray,
            tray_rx,
            force_quit,
            started_minimized_applied: false,
            start_minimized,
            titlebar_styled: false,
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
            self.update_repo_input = loaded.update_repo.clone();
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
            self.cfg = g.clone();
            self.update_repo_input = self.cfg.update_repo.clone();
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
        while let Ok(ev) = self.tray_rx.try_recv() {
            match ev {
                TrayUiCommand::ShowWindow => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayUiCommand::StatusNote(note) => {
                    self.status_msg = note;
                    self.status_ok = true;
                }
                TrayUiCommand::OpenTab(tab) => {
                    match tab {
                        tray_flyout::FlyoutNavTarget::General => {
                            self.active_tab = NavTab::General;
                        }
                        tray_flyout::FlyoutNavTarget::Macros => {
                            self.active_tab = NavTab::Macros;
                        }
                        tray_flyout::FlyoutNavTarget::Tools => {
                            self.active_tab = NavTab::Tools;
                            self.doctor_checks = run_tsf_doctor();
                        }
                        tray_flyout::FlyoutNavTarget::Logs => {
                            self.active_tab = NavTab::Logs;
                            self.refresh_logs();
                        }
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                TrayUiCommand::ExitApp => {
                    self.force_quit.store(true, Ordering::SeqCst);
                    self.tray.shutdown();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.add_space(10.0);

        // Brand header
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            draw_brand_badge(ui, p, 36.0);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("UltiKey")
                        .size(17.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("v0.2 · TSF Native")
                        .size(11.0)
                        .color(p.text_muted),
                );
            });
        });

        ui.add_space(14.0);

        // Clean read-only Windows TSF status pill (no conflicting V/E language toggle)
        let m = match self.cfg.method {
            InputMethod::Telex => "Telex",
            InputMethod::SimpleTelex => "Simple Telex",
            InputMethod::Vni => "VNI",
        };
        egui::Frame::new()
            .fill(p.accent_soft)
            .stroke(Stroke::new(1.0_f32, p.accent.linear_multiply(0.45)))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    status_dot(ui, if self.cfg.enabled { p.ok_green } else { p.warn_amber });
                    let status_label = if self.cfg.enabled {
                        format!("TSF · {m}")
                    } else {
                        "TSF · Tạm tắt".to_string()
                    };
                    ui.label(
                        RichText::new(status_label)
                            .size(12.5)
                            .strong()
                            .color(p.text_primary),
                    );
                });
                ui.label(
                    RichText::new("Đổi Anh / Việt: Win + Space")
                        .size(11.0)
                        .color(p.text_secondary),
                );
            });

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

        // Bottom sidebar actions
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if icon_action_button(
                    ui,
                    p,
                    Some(ActionIcon::HideTray),
                    "Ẩn",
                    ButtonTone::Secondary,
                )
                .clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                }
                if icon_action_button(ui, p, Some(ActionIcon::Power), "Thoát", ButtonTone::Danger)
                    .clicked()
                {
                    self.force_quit.store(true, Ordering::SeqCst);
                    self.tray.shutdown();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            });
        });
    }

    fn render_general_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            RichText::new("Tổng quan")
                .size(20.0)
                .strong()
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(
                "Cấu hình bộ gõ Windows TSF nguyên sinh — đồng bộ tự động tới mọi ứng dụng.",
            )
            .size(12.5)
            .color(p.text_secondary),
        );
        ui.add_space(12.0);

        // Card 1: Input method & tone style
        section_card(ui, p, Some("KIỂU GÕ & BỎ DẤU"), |ui| {
            setting_row(
                ui,
                p,
                "Kiểu gõ tiếng Việt",
                "Telex đầy đủ · Simple Telex (không biến w lẻ thành ư) · VNI (phím số)",
                |ui| {
                    if segmented_control(
                        ui,
                        p,
                        &mut self.cfg.method,
                        &[
                            ("Telex", InputMethod::Telex),
                            ("Simple Telex", InputMethod::SimpleTelex),
                            ("VNI", InputMethod::Vni),
                        ],
                    ) {
                        self.save_config("Đã đổi kiểu gõ");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Quy tắc đặt dấu thanh",
                "Áp dụng cho nhóm nguyên âm oa, oe, uy",
                |ui| {
                    if segmented_control(
                        ui,
                        p,
                        &mut self.cfg.tone_style,
                        &[
                            ("Kiểu mới (hoà)", ToneStyle::Modern),
                            ("Kiểu cũ (hòa)", ToneStyle::Classic),
                        ],
                    ) {
                        self.save_config("Đã đổi quy tắc bỏ dấu");
                    }
                },
            );
        });

        ui.add_space(12.0);

        // Card 2: Smart behavior & Windows startup
        section_card(ui, p, Some("THÔNG MINH & HỆ THỐNG"), |ui| {
            setting_row(
                ui,
                p,
                "Tự khôi phục từ tiếng Anh sai ngữ âm",
                "Tự động trả nguyên bản các từ như world, software, windows, struct...",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.auto_restore_english, p).changed() {
                        self.save_config("Đã cập nhật tự khôi phục tiếng Anh");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Từ điển tiếng Anh & lập trình",
                "Bảo vệ >5.000 từ kỹ thuật + hậu tố hay đụng Telex (test, loop, password, diff...)",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.english_dict_override, p).changed() {
                        self.save_config("Đã cập nhật từ điển tiếng Anh");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Gõ nhanh phụ âm đầu (Quick Telex)",
                "cc -> ch, gg -> gi, kk -> kh, nn -> ng, qq -> qu, pp -> ph, tt -> th",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.quick_telex, p).changed() {
                        self.save_config("Đã cập nhật Gõ nhanh phụ âm (Quick Telex)");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Phím tắt nguyên âm [ -> ư, ] -> ơ",
                "Telex mở rộng: [ ra ư, ] ra ơ, { ra Ư, } ra Ơ (nhấn 2 lần để hoàn tác)",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.bracket_shortcuts, p).changed() {
                        self.save_config("Đã cập nhật phím tắt [ / ]");
                    }
                },
            );

            card_divider(ui, p);

            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Phím tắt chuyển Anh/Việt riêng theo App")
                        .size(13.5)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Đổi phím nếu Alt+Z trùng Word Wrap (VS Code) hoặc NVIDIA Overlay")
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.add_space(6.0);
                if segmented_control(
                    ui,
                    p,
                    &mut self.cfg.app_toggle_hotkey,
                    &[
                        ("Alt+Z", AppToggleHotkey::AltZ),
                        ("Ctrl+Alt+Z", AppToggleHotkey::CtrlAltZ),
                        ("Ctrl+Shift+Z", AppToggleHotkey::CtrlShiftZ),
                        ("Tắt", AppToggleHotkey::Disabled),
                    ],
                ) {
                    self.save_config(&format!(
                        "Đã đổi phím tắt theo App: {}",
                        self.cfg.app_toggle_hotkey.label()
                    ));
                }
            });

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Phím Esc hoàn tác từ đang gõ về ASCII gốc",
                "Ví dụ: đang gõ 'việt', nhấn Esc trả ngay về 'vieetj' (không ảnh hưởng khi từ không có dấu)",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.esc_restore_raw, p).changed() {
                        self.save_config("Đã cập nhật phím Esc hoàn tác từ gốc");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Tự chuyển tiếng Anh theo ứng dụng",
                "Tự tắt tiếng Việt khi mở Terminal, PowerShell, VS Code, Cursor...",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.smart_app_switch, p).changed() {
                        self.save_config("Đã cập nhật chế độ theo App");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Khởi động UltiKey cùng Windows",
                "Tự mở sẵn biểu tượng V/E dưới khay hệ thống khi đăng nhập",
                |ui| {
                    if toggle_switch(ui, &mut self.autostart_on, p).changed() {
                        if autostart::set_autostart(self.autostart_on) {
                            self.status_msg = if self.autostart_on {
                                "Đã bật khởi động cùng Windows".to_string()
                            } else {
                                "Đã tắt khởi động cùng Windows".to_string()
                            };
                            self.status_ok = true;
                        } else {
                            log_line(
                                LogLevel::Error,
                                "ultikey-gui",
                                None,
                                "Failed to update HKCU Run",
                            );
                            self.status_msg = "Không cập nhật được Registry khởi động".to_string();
                            self.status_ok = false;
                        }
                    }
                },
            );
        });

        ui.add_space(12.0);

        // Card 3: Hotkey + quick typing sandbox
        section_card(ui, p, Some("PHÍM TẮT & GÕ THỬ NHANH"), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Đổi ngôn ngữ hệ thống (ENG / VIE):")
                        .size(12.5)
                        .color(p.text_secondary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    keycap_badge(ui, p, "Win + Space");
                });
            });
            ui.add_space(8.0);
            ui.add(
                TextEdit::singleline(&mut self.test_pad)
                    .hint_text("Gõ thử tiếng Việt, 123, hoặc ;vn rồi bấm Space tại đây...")
                    .desired_width(ui.available_width())
                    .margin(Margin::symmetric(10, 8)),
            );
        });

        ui.add_space(12.0);

        // Card 4: User Custom Ignore Whitelist
        section_card(
            ui,
            p,
            Some("TỪ ĐIỂN BỎ QUA CÁ NHÂN (WHITELIST)"),
            |ui| {
                ui.label(
                RichText::new("Các tên riêng, thương hiệu hoặc mã dự án không bao giờ bị bỏ dấu tiếng Việt.")
                    .size(12.0)
                    .color(p.text_secondary),
            );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 96.0).max(150.0);
                    let enter = ui
                        .add(
                            TextEdit::singleline(&mut self.new_ignore_word)
                                .hint_text("vd: ultikey, shopee, figma, telegram")
                                .desired_width(w)
                                .margin(Margin::symmetric(10, 7)),
                        )
                        .lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if primary_button(ui, p, "Thêm").clicked() || enter {
                        let word = self.new_ignore_word.trim().to_ascii_lowercase();
                        if !word.is_empty()
                            && !self
                                .cfg
                                .custom_ignore_words
                                .iter()
                                .any(|x| x.eq_ignore_ascii_case(&word))
                        {
                            self.cfg.custom_ignore_words.push(word);
                            self.new_ignore_word.clear();
                            self.save_config("Đã thêm vào từ điển bỏ qua cá nhân");
                        }
                    }
                });

                if !self.cfg.custom_ignore_words.is_empty() {
                    ui.add_space(8.0);
                    let mut remove_idx: Option<usize> = None;
                    let words = self.cfg.custom_ignore_words.clone();
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        for (i, w) in words.iter().enumerate() {
                            if app_preset_chip(ui, p, w, true).clicked() {
                                remove_idx = Some(i);
                            }
                        }
                    });
                    if let Some(i) = remove_idx {
                        self.cfg.custom_ignore_words.remove(i);
                        self.save_config("Đã gỡ từ khỏi danh sách bỏ qua");
                    }
                }
            },
        );
    }

    fn render_macros_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Gõ tắt (Macro v2)")
                        .size(20.0)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new(
                        "Hỗ trợ tiền tố (; / @ #), giữ HOA/thường, nhiều dòng (\\n), múi giờ thật và biến {clip}, {date}, {time}, {user}.",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_action_button(
                    ui,
                    p,
                    Some(ActionIcon::External),
                    "Xuất (.txt)",
                    ButtonTone::Secondary,
                )
                .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.spawn_file_dialog(&ctx, FileDialogAction::ExportUnikeyMacro, || {
                        file_dialog::pick_save_file(
                            "Xuất bảng gõ tắt UniKey / UltiKey",
                            "ultikey-macros.txt",
                            "txt",
                            None,
                            &[("UniKey Macro (*.txt)", "*.txt"), ("Tất cả tệp (*.*)", "*.*")],
                        )
                    });
                }
                if icon_action_button(
                    ui,
                    p,
                    Some(ActionIcon::External),
                    "Nhập UniKey (.txt)",
                    ButtonTone::Secondary,
                )
                .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.spawn_file_dialog(&ctx, FileDialogAction::ImportUnikeyMacro, || {
                        file_dialog::pick_open_file(
                            "Chọn file gõ tắt UniKey / EVKey (ukmacro.txt)",
                            None,
                            &[("UniKey Macro (*.txt)", "*.txt"), ("Tất cả tệp (*.*)", "*.*")],
                        )
                    });
                }
            });
        });
        ui.add_space(12.0);

        // Macro v2 behavior toggles
        section_card(ui, p, Some("CÀI ĐẶT GÕ TẮT"), |ui| {
            let mut changed = false;
            setting_row(
                ui,
                p,
                "Bật gõ tắt (Macro)",
                "Tự động thay thế từ khóa gõ tắt khi bấm Space, Enter hoặc Tab",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.macros_enabled, p).changed() {
                        changed = true;
                    }
                },
            );
            card_divider(ui, p);
            setting_row(
                ui,
                p,
                "Bung gõ tắt khi gõ dấu câu (. , : ; ! ?)",
                "Tắt tùy chọn này nếu bạn chỉ muốn bung macro khi bấm Space, Enter hoặc Tab",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.macro_on_punctuation, p).changed() {
                        changed = true;
                    }
                },
            );
            if changed {
                self.save_config("Đã cập nhật cài đặt gõ tắt");
            }
        });
        ui.add_space(12.0);

        // Collapsible quick-reference guide + 1-click sample presets
        section_card(ui, p, Some("HƯỚNG DẪN DÙNG MACRO V2"), |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Bảng biến động, quy tắc gõ & mẫu có sẵn")
                            .size(13.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(
                        RichText::new(
                            "Xem danh sách biến ({clip}, {date}, {time}, ...) và nạp nhanh mẫu chữ ký / link chỉ bằng 1 lần bấm.",
                        )
                        .size(11.5)
                        .color(p.text_muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.macro_guide_open {
                        "Thu gọn"
                    } else {
                        "Xem hướng dẫn"
                    };
                    if icon_action_button(ui, p, None, label, ButtonTone::Secondary).clicked() {
                        self.macro_guide_open = !self.macro_guide_open;
                    }
                });
            });

            if self.macro_guide_open {
                ui.add_space(10.0);
                card_divider(ui, p);

                ui.label(
                    RichText::new("1. Quy tắc kích hoạt")
                        .size(12.5)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(4.0);
                for rule in [
                    "• Tiền tố hỗ trợ: ;  /  @  # (ví dụ ;sig, /mail, @addr) hoặc từ thường (vd: vn).",
                    "• Phím bung: Space, Enter, Tab (và dấu câu . , : ; ! ? khi công tắc phía trên đang bật).",
                    "• Tự giữ HOA/thường: ;vn -> Việt Nam · ;Vn -> Việt Nam · ;VN -> VIỆT NAM (không đổi hoa URL trong {clip}).",
                    "• Lưu nhanh trong ô nhập bên dưới: nhấn Ctrl + Enter.",
                ] {
                    ui.label(RichText::new(rule).size(12.0).color(p.text_secondary));
                }

                ui.add_space(10.0);
                card_divider(ui, p);

                ui.label(
                    RichText::new("2. Bảng biến động (lấy theo múi giờ Windows thật)")
                        .size(12.5)
                        .strong()
                        .color(p.text_primary),
                );
                ui.add_space(6.0);

                let sample_ctx = MacroContext {
                    clipboard: Some("https://example.com"),
                };
                egui::Grid::new("macro_v2_vars_grid")
                    .num_columns(3)
                    .spacing([14.0, 5.0])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Biến").size(11.5).strong().color(p.text_muted));
                        ui.label(RichText::new("Ý nghĩa").size(11.5).strong().color(p.text_muted));
                        ui.label(RichText::new("Ví dụ kết quả").size(11.5).strong().color(p.text_muted));
                        ui.end_row();

                        for &(tok, desc, sample_tpl) in &[
                            ("{clip}", "Chèn nội dung đang copy trong Clipboard", "{clip}"),
                            ("{date}", "Ngày hiện tại (DD/MM/YYYY)", "{date}"),
                            ("{iso_date}", "Ngày chuẩn quốc tế (YYYY-MM-DD)", "{iso_date}"),
                            ("{time}", "Giờ:Phút hiện tại (HH:MM)", "{time}"),
                            ("{time_sec}", "Giờ:Phút:Giây (HH:MM:SS)", "{time_sec}"),
                            ("{datetime}", "Ngày + Giờ (DD/MM/YYYY HH:MM)", "{datetime}"),
                            ("{year} / {month} / {day}", "Năm / Tháng / Ngày riêng lẻ", "{year}-{month}-{day}"),
                            ("{user}", "Tên tài khoản Windows hiện tại", "{user}"),
                            ("{cursor}", "Đặt vị trí con trỏ sau khi bung macro", "[]({cursor})"),
                            (r"\n  /  \t", "Xuống dòng / Ký tự Tab (hoặc nhấn Enter trực tiếp)", r"Dòng 1 \n Dòng 2"),
                        ] {
                            ui.label(RichText::new(tok).monospace().size(11.5).color(p.text_primary));
                            ui.label(RichText::new(desc).size(11.5).color(p.text_secondary));
                            let rendered = if tok.starts_with('\\') {
                                sample_tpl.to_string()
                            } else {
                                preview_macro_template(sample_tpl, &sample_ctx)
                            };
                            ui.label(RichText::new(rendered).monospace().size(11.5).color(p.text_muted));
                            ui.end_row();
                        }
                    });

                ui.add_space(10.0);
                card_divider(ui, p);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("3. Bộ mẫu hay gặp")
                            .size(12.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, p, "Nạp bộ mẫu hay gặp").clicked() {
                            let added = self.cfg.add_recommended_macros();
                            if added > 0 {
                                self.save_config(&format!("Đã thêm {added} macro hay gặp"));
                            } else {
                                self.status_msg = "Tất cả macro hay gặp đã có trong danh sách".to_string();
                                self.status_ok = true;
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    for &(btn_label, key, val) in &[
                        (";now — Ngày giờ hiện tại", ";now", "{datetime}"),
                        (";date — Ngày hôm nay", ";date", "{date}"),
                        (";todo — Đầu việc kèm ngày", ";todo", "- [ ] ({date})"),
                        (";tks — Câu cảm ơn nhanh", ";tks", "Cảm ơn bạn rất nhiều!"),
                    ] {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(btn_label).size(11.5).color(p.text_primary),
                                )
                                .fill(p.bg_input)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .on_hover_text("Bấm để nạp mẫu này vào ô sửa bên dưới (hoặc bấm nút xanh ở trên để lưu trọn bộ)")
                            .clicked()
                        {
                            self.new_macro_key = key.to_string();
                            self.new_macro_val = val.to_string();
                            self.status_msg = format!("Đã nạp mẫu {key} — chỉnh lại rồi bấm Lưu");
                            self.status_ok = true;
                        }
                    }
                });
            }
        });
        ui.add_space(12.0);

        // Add / edit multi-line macro card
        section_card(ui, p, Some("THÊM HOẶC CẬP NHẬT"), |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.new_macro_key)
                        .hint_text(";sig / /mail")
                        .desired_width(130.0)
                        .margin(Margin::symmetric(10, 7)),
                );
                vector_arrow_right(ui, p.text_muted);
                ui.label(
                    RichText::new("Nhập nội dung bên dưới (Enter để xuống dòng, Ctrl+Enter để lưu)")
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ctrl_enter =
                        ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter));
                    if primary_button(ui, p, "Lưu").clicked() || ctrl_enter {
                        let k = self.new_macro_key.trim().to_string();
                        let v = self.new_macro_val.trim_end_matches(['\r', '\n']).to_string();
                        if k.chars().any(char::is_whitespace) {
                            self.status_msg =
                                "Từ khóa gõ tắt không được chứa khoảng trắng (vd: ;vn, /mail)"
                                    .to_string();
                            self.status_ok = false;
                        } else if !k.is_empty() && !v.trim().is_empty() {
                            // Remove any case-insensitive duplicate key so `;VN` never shadows `;vn`
                            let k_lower = k.to_lowercase();
                            let dup_keys: Vec<String> = self
                                .cfg
                                .macros
                                .keys()
                                .filter(|existing| {
                                    *existing != &k && existing.to_lowercase() == k_lower
                                })
                                .cloned()
                                .collect();
                            for dup in dup_keys {
                                self.cfg.macros.remove(&dup);
                            }
                            self.cfg.macros.insert(k, v);
                            self.new_macro_key.clear();
                            self.new_macro_val.clear();
                            self.save_config("Đã lưu macro");
                        }
                    }
                });
            });

            ui.add_space(6.0);
            ui.add(
                TextEdit::multiline(&mut self.new_macro_val)
                    .hint_text(
                        "Ví dụ:\nTrân trọng,\n{user}\nNgày {date} · Link: {clip}",
                    )
                    .desired_rows(3)
                    .desired_width(ui.available_width())
                    .margin(Margin::symmetric(10, 8)),
            );

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                ui.label(RichText::new("Chèn biến:").size(11.5).color(p.text_muted));
                for &(token, tip) in &[
                    ("{clip}", "Chèn nội dung đang copy trong Clipboard"),
                    ("{date}", "Ngày hiện tại theo múi giờ Windows (DD/MM/YYYY)"),
                    ("{time}", "Giờ:Phút hiện tại (HH:MM)"),
                    ("{time_sec}", "Giờ:Phút:Giây hiện tại (HH:MM:SS)"),
                    ("{datetime}", "Ngày và giờ (DD/MM/YYYY HH:MM)"),
                    ("{iso_date}", "Ngày chuẩn ISO (YYYY-MM-DD)"),
                    ("{user}", "Tên tài khoản Windows hiện tại"),
                    ("{cursor}", "Đặt vị trí con trỏ sau khi bung macro (vd: []({cursor}))"),
                    (r"\n", "Chèn ký tự xuống dòng"),
                ] {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(token)
                                    .monospace()
                                    .size(11.0)
                                    .color(p.text_secondary),
                            )
                            .fill(p.bg_input)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(4)),
                        )
                        .on_hover_text(tip)
                        .clicked()
                    {
                        if token == r"\n" {
                            self.new_macro_val.push('\n');
                        } else {
                            self.new_macro_val.push_str(token);
                        }
                    }
                }
            });

            if !self.new_macro_val.trim().is_empty() {
                let preview_ctx = MacroContext {
                    clipboard: Some("<nội dung clipboard>"),
                };
                let preview = preview_macro_template(&self.new_macro_val, &preview_ctx);
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(p.bg_input)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Xem trước kết quả:")
                                .size(11.0)
                                .strong()
                                .color(p.text_muted),
                        );
                        ui.label(RichText::new(preview).size(12.0).color(p.text_primary));
                    });
            }
        });

        ui.add_space(12.0);

        // Filter & list card
        section_card(ui, p, Some("DANH SÁCH GÕ TẮT"), |ui| {
            ui.add(
                TextEdit::singleline(&mut self.macro_filter)
                    .hint_text("Tìm kiếm macro...")
                    .desired_width(ui.available_width())
                    .margin(Margin::symmetric(10, 6)),
            );
            ui.add_space(8.0);

            let filter = self.macro_filter.trim().to_lowercase();
            let items: Vec<(String, String)> = self
                .cfg
                .macros
                .iter()
                .filter(|(k, v)| {
                    filter.is_empty()
                        || k.to_lowercase().contains(&filter)
                        || v.to_lowercase().contains(&filter)
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();

            if items.is_empty() {
                ui.label(
                    RichText::new("Chưa có macro nào khớp.")
                        .size(12.5)
                        .color(p.text_muted),
                );
            } else {
                let mut to_delete: Option<String> = None;
                let mut to_edit: Option<(String, String)> = None;

                for (idx, (k, v)) in items.iter().enumerate() {
                    if idx > 0 {
                        card_divider(ui, p);
                    }
                    let summary = v.replace("\r\n", "\n").replace('\n', " | ");
                    ui.horizontal(|ui| {
                        keycap_badge(ui, p, k);
                        vector_arrow_right(ui, p.text_muted);
                        let max_text_w = (ui.available_width() - 156.0).max(80.0);
                        ui.add_sized(
                            [max_text_w, 20.0],
                            egui::Label::new(
                                RichText::new(&summary).size(13.0).color(p.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(v);

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_action_button(
                                ui,
                                p,
                                Some(ActionIcon::Trash),
                                "Xóa",
                                ButtonTone::Danger,
                            )
                            .clicked()
                            {
                                to_delete = Some(k.clone());
                            }
                            if icon_action_button(
                                ui,
                                p,
                                Some(ActionIcon::Edit),
                                "Sửa",
                                ButtonTone::Secondary,
                            )
                            .clicked()
                            {
                                to_edit = Some((k.clone(), v.clone()));
                            }
                        });
                    });
                }

                if let Some((k, v)) = to_edit {
                    self.new_macro_key = k;
                    self.new_macro_val = v;
                }
                if let Some(k) = to_delete {
                    self.cfg.macros.remove(&k);
                    self.save_config("Đã xóa macro");
                }
            }
        });
    }

    fn render_smart_apps_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            RichText::new("App thông minh")
                .size(20.0)
                .strong()
                .color(p.text_primary),
        );
        ui.label(
            RichText::new("Tự động nhớ trạng thái Anh/Việt theo từng ứng dụng (Alt+Z) và cấu hình danh sách app cố định.")
                .size(12.5)
                .color(p.text_secondary),
        );
        ui.add_space(12.0);

        // Auto Per-App V/E Memory card
        let hk_label = self.cfg.app_toggle_hotkey.label();
        let mem_title = format!("TỰ ĐỘNG NHỚ NGÔN NGỮ THEO TỪNG APP ({})", hk_label.to_uppercase());
        let mem_sub = format!(
            "Bấm {hk_label} trong bất kỳ ứng dụng nào để chuyển Việt/Anh riêng — tự động nhớ khi Alt+Tab hoặc mở lại"
        );
        section_card(
            ui,
            p,
            Some(&mem_title),
            |ui| {
                setting_row(
                    ui,
                    p,
                    "Tự nhớ trạng thái Anh / Việt cho từng ứng dụng",
                    &mem_sub,
                    |ui| {
                        if toggle_switch(ui, &mut self.cfg.remember_app_state, p).changed() {
                            self.save_config(if self.cfg.remember_app_state {
                                "Đã bật tự nhớ Anh/Việt theo từng App"
                            } else {
                                "Đã tắt tự nhớ Anh/Việt theo từng App"
                            });
                        }
                    },
                );

                let learned: Vec<(String, bool)> = self
                    .learned_app_states
                    .iter()
                    .map(|(k, &v)| (k.clone(), v))
                    .collect();
                let mut clear_all = false;
                let mut toggle_exe: Option<(String, bool)> = None;
                let mut forget_exe: Option<String> = None;

                if !learned.is_empty() {
                    ui.add_space(6.0);
                    card_divider(ui, p);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Đã ghi nhớ {} ứng dụng:", learned.len()))
                                .size(12.0)
                                .strong()
                                .color(p.text_secondary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_action_button(
                                ui,
                                p,
                                Some(ActionIcon::Trash),
                                "Xóa bộ nhớ đã học",
                                ButtonTone::Danger,
                            )
                            .clicked()
                            {
                                clear_all = true;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    for (i, (exe, is_vi)) in learned.iter().enumerate() {
                        if i > 0 {
                            card_divider(ui, p);
                        }
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(exe)
                                    .monospace()
                                    .size(12.5)
                                    .color(p.text_primary),
                            );
                            vector_arrow_right(ui, p.text_muted);
                            keycap_badge(ui, p, if *is_vi { "Việt (V)" } else { "Anh (E)" });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_action_button(
                                    ui,
                                    p,
                                    Some(ActionIcon::Trash),
                                    "Quên",
                                    ButtonTone::Danger,
                                )
                                .clicked()
                                {
                                    forget_exe = Some(exe.clone());
                                }
                                if icon_action_button(
                                    ui,
                                    p,
                                    Some(ActionIcon::Refresh),
                                    if *is_vi { "Đổi -> Anh" } else { "Đổi -> Việt" },
                                    ButtonTone::Secondary,
                                )
                                .clicked()
                                {
                                    toggle_exe = Some((exe.clone(), !*is_vi));
                                }
                            });
                        });
                    }
                }

                if clear_all {
                    let _ = clear_app_states(&self.app_states_path);
                    self.refresh_learned_app_states();
                    self.status_msg =
                        "Đã xóa toàn bộ trạng thái Anh/Việt đã học theo App".to_string();
                    self.status_ok = true;
                } else if let Some(exe) = forget_exe {
                    let _ = remove_app_state(&self.app_states_path, &exe);
                    self.refresh_learned_app_states();
                    self.status_msg = format!("Đã quên trạng thái đã học của {exe}");
                    self.status_ok = true;
                } else if let Some((exe, next_vi)) = toggle_exe {
                    let _ = set_app_state(&self.app_states_path, &exe, next_vi);
                    self.refresh_learned_app_states();
                    self.status_msg = format!(
                        "Đã đổi {exe} sang {}",
                        if next_vi { "Việt (V)" } else { "Anh (E)" }
                    );
                    self.status_ok = true;
                }
            },
        );
        ui.add_space(12.0);

        // Quick preset toggle chips (custom vector checkmarks, zero missing font glyphs)
        section_card(ui, p, Some("CHỌN NHANH CÔNG CỤ LẬP TRÌNH"), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for &(label, exe) in PRESET_DEV_APPS {
                    let active = self
                        .cfg
                        .english_apps
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(exe));
                    if app_preset_chip(ui, p, label, active).clicked() {
                        if active {
                            self.cfg
                                .english_apps
                                .retain(|a| !a.eq_ignore_ascii_case(exe));
                            self.save_config(&format!("Đã gỡ {exe}"));
                        } else {
                            self.cfg.english_apps.push(exe.to_string());
                            self.save_config(&format!("Đã thêm {exe}"));
                        }
                    }
                }
            });
        });

        ui.add_space(12.0);

        section_card(
            ui,
            p,
            Some("CHỌN NHANH GAME (TRÁNH DÍNH DẤU PHÍM WASD)"),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for &(label, exe) in PRESET_GAME_APPS {
                        let active = self
                            .cfg
                            .english_apps
                            .iter()
                            .any(|a| a.eq_ignore_ascii_case(exe));
                        if app_preset_chip(ui, p, label, active).clicked() {
                            if active {
                                self.cfg
                                    .english_apps
                                    .retain(|a| !a.eq_ignore_ascii_case(exe));
                                self.save_config(&format!("Đã gỡ {exe}"));
                            } else {
                                self.cfg.english_apps.push(exe.to_string());
                                self.save_config(&format!("Đã thêm {exe}"));
                            }
                        }
                    }
                });
            },
        );

        ui.add_space(12.0);

        // Custom exe add + active list
        section_card(
            ui,
            p,
            Some("THÊM TIẾN TRÌNH TÙY CHỈNH (.EXE)"),
            |ui| {
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 96.0).max(160.0);
                    let enter = ui
                        .add(
                            TextEdit::singleline(&mut self.new_app_exe)
                                .hint_text("vd: zed.exe, mintty.exe, nvim-qt.exe")
                                .desired_width(w)
                                .margin(Margin::symmetric(10, 7)),
                        )
                        .lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    if primary_button(ui, p, "Thêm").clicked() || enter {
                        let exe = self.new_app_exe.trim().to_ascii_lowercase();
                        if !exe.is_empty()
                            && !self
                                .cfg
                                .english_apps
                                .iter()
                                .any(|a| a.eq_ignore_ascii_case(&exe))
                        {
                            self.cfg.english_apps.push(exe);
                            self.new_app_exe.clear();
                            self.save_config("Đã thêm ứng dụng");
                        }
                    }
                });

                ui.add_space(10.0);
                let mut remove_idx: Option<usize> = None;
                let apps = self.cfg.english_apps.clone();
                for (i, app) in apps.iter().enumerate() {
                    if i > 0 {
                        card_divider(ui, p);
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(app)
                                .monospace()
                                .size(12.5)
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_action_button(
                                ui,
                                p,
                                Some(ActionIcon::Trash),
                                "Gỡ",
                                ButtonTone::Danger,
                            )
                            .clicked()
                            {
                                remove_idx = Some(i);
                            }
                        });
                    });
                }
                if let Some(i) = remove_idx {
                    self.cfg.english_apps.remove(i);
                    self.save_config("Đã gỡ ứng dụng");
                }
            },
        );

        ui.add_space(12.0);

        // Per-app input method override (Telex / VNI per .exe)
        section_card(
            ui,
            p,
            Some("KIỂU GÕ RIÊNG THEO ỨNG DỤNG (TELEX / VNI)"),
            |ui| {
                ui.label(
                RichText::new("Ví dụ: dùng Telex toàn máy nhưng riêng ứng dụng cũ dùng VNI (hoặc ngược lại).")
                    .size(12.0)
                    .color(p.text_secondary),
            );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 274.0).max(140.0);
                    let enter = ui
                        .add(
                            TextEdit::singleline(&mut self.new_method_exe)
                                .hint_text("vd: notepad.exe, winword.exe")
                                .desired_width(w)
                                .margin(Margin::symmetric(10, 7)),
                        )
                        .lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    segmented_control(
                        ui,
                        p,
                        &mut self.new_method_val,
                        &[
                            ("Telex", InputMethod::Telex),
                            ("Simple", InputMethod::SimpleTelex),
                            ("VNI", InputMethod::Vni),
                        ],
                    );

                    if primary_button(ui, p, "Lưu").clicked() || enter {
                        let exe = self.new_method_exe.trim().to_ascii_lowercase();
                        if !exe.is_empty() {
                            self.cfg.app_methods.insert(exe, self.new_method_val);
                            self.new_method_exe.clear();
                            self.save_config("Đã lưu kiểu gõ riêng cho ứng dụng");
                        }
                    }
                });

                if !self.cfg.app_methods.is_empty() {
                    ui.add_space(10.0);
                    let mut remove_key: Option<String> = None;
                    let entries: Vec<(String, InputMethod)> = self
                        .cfg
                        .app_methods
                        .iter()
                        .map(|(k, &v)| (k.clone(), v))
                        .collect();
                    for (i, (exe, method)) in entries.iter().enumerate() {
                        if i > 0 {
                            card_divider(ui, p);
                        }
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(exe)
                                    .monospace()
                                    .size(12.5)
                                    .color(p.text_primary),
                            );
                            vector_arrow_right(ui, p.text_muted);
                            keycap_badge(
                                ui,
                                p,
                                match method {
                                    InputMethod::Telex => "Telex",
                                    InputMethod::SimpleTelex => "Simple Telex",
                                    InputMethod::Vni => "VNI",
                                },
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_action_button(
                                        ui,
                                        p,
                                        Some(ActionIcon::Trash),
                                        "Gỡ",
                                        ButtonTone::Danger,
                                    )
                                    .clicked()
                                    {
                                        remove_key = Some(exe.clone());
                                    }
                                },
                            );
                        });
                    }
                    if let Some(k) = remove_key {
                        self.cfg.app_methods.remove(&k);
                        self.save_config("Đã gỡ kiểu gõ riêng");
                    }
                }
            },
        );
    }

    fn apply_clipboard_transform(&mut self, label: &str, f: impl FnOnce(&str) -> String) {
        let Some(src) = clipboard::get_clipboard_text().filter(|s| !s.is_empty()) else {
            self.status_msg = "Clipboard đang trống hoặc không chứa văn bản".to_string();
            self.status_ok = false;
            return;
        };
        let converted = f(&src);
        if converted == src {
            self.tool_preview = converted.chars().take(400).collect();
            self.status_msg = format!("Clipboard không có ký tự thay đổi khi {label}");
            self.status_ok = true;
            return;
        }
        if clipboard::set_clipboard_text(&converted) {
            self.tool_preview = converted.chars().take(400).collect();
            self.status_msg = format!("Đã {label} vào Clipboard — nhấn Ctrl+V để dán");
            self.status_ok = true;
        } else {
            self.status_msg = "Không ghi được vào Clipboard".to_string();
            self.status_ok = false;
        }
    }

    fn render_tools_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            RichText::new("Công cụ & Sao lưu")
                .size(20.0)
                .strong()
                .color(p.text_primary),
        );
        ui.label(
            RichText::new("Chuyển mã tiếng Việt trên Clipboard (TCVN3, VNI-Windows), sửa CapsLock và sao lưu cấu hình.")
                .size(12.5)
                .color(p.text_secondary),
        );
        ui.add_space(12.0);

        section_card(
            ui,
            p,
            Some("PHÍM TẮT TOÀN CỤC (HOẠT ĐỘNG Ở MỌI ỨNG DỤNG)"),
            |ui| {
                setting_row(
                    ui,
                    p,
                    "Bật phím tắt toàn cục (Ctrl+Shift+F6..F9)",
                    "Chuyển mã Clipboard hoặc đổi Telex/VNI ngay từ Word, Zalo, Chrome mà không cần mở UltiKey",
                    |ui| {
                        if toggle_switch(ui, &mut self.cfg.global_hotkeys, p).changed() {
                            self.save_config(if self.cfg.global_hotkeys {
                                "Đã bật phím tắt toàn cục (Ctrl+Shift+F6..F9)"
                            } else {
                                "Đã tắt phím tắt toàn cục"
                            });
                        }
                    },
                );
                ui.add_space(6.0);
                card_divider(ui, p);
                egui::Grid::new("global_hotkeys_grid")
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        for &(shortcut, desc) in &[
                            (
                                "Ctrl + Shift + F6",
                                "Tự động sửa font lỗi Clipboard (Unicode tổ hợp NFD / TCVN3 / VNI -> Unicode NFC)",
                            ),
                            ("Ctrl + Shift + F7", "Bỏ dấu tiếng Việt trên Clipboard"),
                            ("Ctrl + Shift + F8", "Đảo chữ HOA / thường trên Clipboard (sửa lỗi CapsLock)"),
                            ("Ctrl + Shift + F9", "Đổi nhanh kiểu gõ Telex -> Simple Telex -> VNI"),
                        ] {
                            keycap_badge(ui, p, shortcut);
                            ui.label(RichText::new(desc).size(12.0).color(p.text_secondary));
                            ui.end_row();
                        }
                    });
            },
        );

        ui.add_space(12.0);

        section_card(
            ui,
            p,
            Some("CHUYỂN MÃ & XỬ LÝ CLIPBOARD (1 CLICK)"),
            |ui| {
                ui.label(
                    RichText::new(
                        "Copy đoạn văn bản (Ctrl+C), bấm nút bên dưới rồi dán lại (Ctrl+V).",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "Tự động sửa font (NFD / TCVN3 / VNI)",
                        ButtonTone::Primary,
                    )
                    .clicked()
                    {
                        if let Some(src) = clipboard::get_clipboard_text().filter(|s| !s.is_empty())
                        {
                            let (enc, converted) = auto_legacy_to_unicode(&src);
                            match enc {
                                LegacyEncoding::UnicodeNfd
                                | LegacyEncoding::Tcvn3
                                | LegacyEncoding::VniWindows => {
                                    let tag = match enc {
                                        LegacyEncoding::UnicodeNfd => "Unicode tổ hợp (NFD)",
                                        LegacyEncoding::Tcvn3 => "TCVN3",
                                        LegacyEncoding::VniWindows => "VNI-Windows",
                                        LegacyEncoding::AlreadyUnicode => "Unicode",
                                    };
                                    if clipboard::set_clipboard_text(&converted) {
                                        self.tool_preview = converted.chars().take(400).collect();
                                        self.status_msg = format!(
                                            "Đã tự động chuyển {tag} -> Unicode NFC vào Clipboard — bấm Ctrl+V để dán"
                                        );
                                        self.status_ok = true;
                                    } else {
                                        self.status_msg =
                                            "Không ghi được vào Clipboard".to_string();
                                        self.status_ok = false;
                                    }
                                }
                                LegacyEncoding::AlreadyUnicode => {
                                    self.tool_preview = converted.chars().take(400).collect();
                                    self.status_msg =
                                        "Văn bản trong Clipboard đã là Unicode dựng sẵn chuẩn"
                                            .to_string();
                                    self.status_ok = true;
                                }
                            }
                        } else {
                            self.status_msg =
                                "Clipboard đang trống hoặc không chứa văn bản".to_string();
                            self.status_ok = false;
                        }
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "Unicode tổ hợp (NFD) -> dựng sẵn (NFC)",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        self.apply_clipboard_transform(
                            "chuẩn hóa Unicode NFD -> NFC",
                            nfd_to_nfc,
                        );
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "TCVN3 (ABC) -> Unicode",
                        ButtonTone::Primary,
                    )
                    .clicked()
                    {
                        self.apply_clipboard_transform("chuyển TCVN3 -> Unicode", tcvn3_to_unicode);
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "VNI-Windows -> Unicode",
                        ButtonTone::Primary,
                    )
                    .clicked()
                    {
                        self.apply_clipboard_transform(
                            "chuyển VNI-Windows -> Unicode",
                            vni_windows_to_unicode,
                        );
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "VIQR -> Unicode",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        self.apply_clipboard_transform("chuyển VIQR -> Unicode", viqr_to_unicode);
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "Unicode -> TCVN3",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        self.apply_clipboard_transform(
                            "chuyển Unicode -> TCVN3 (.VnTime)",
                            unicode_to_tcvn3,
                        );
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "Unicode -> VNI",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        self.apply_clipboard_transform(
                            "chuyển Unicode -> VNI-Windows",
                            unicode_to_vni_windows,
                        );
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::External),
                        "Chuyển mã file (.txt / .rtf)...",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        let ctx = ui.ctx().clone();
                        self.spawn_file_dialog(&ctx, FileDialogAction::ConvertTextOrRtfFile, || {
                            file_dialog::pick_open_file(
                                "Chọn tệp .txt hoặc .rtf cần chuyển mã sang Unicode",
                                None,
                                &[
                                    ("Văn bản & RTF (*.txt;*.rtf)", "*.txt;*.rtf"),
                                    ("Tất cả tệp (*.*)", "*.*"),
                                ],
                            )
                        });
                    }
                    if icon_action_button(ui, p, None, "Bỏ dấu tiếng Việt", ButtonTone::Secondary)
                        .clicked()
                    {
                        self.apply_clipboard_transform(
                            "bỏ dấu tiếng Việt",
                            strip_vietnamese_diacritics,
                        );
                    }
                    if icon_action_button(
                        ui,
                        p,
                        None,
                        "Sửa lỗi CapsLock (Đảo HOA/thường)",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        self.apply_clipboard_transform("đảo HOA/thường", invert_case);
                    }
                    if icon_action_button(ui, p, None, "Viết Hoa Đầu Từ", ButtonTone::Secondary)
                        .clicked()
                    {
                        self.apply_clipboard_transform("chuyển Viết Hoa Đầu Từ", to_title_case);
                    }
                    if icon_action_button(ui, p, None, "CHỮ IN HOA", ButtonTone::Secondary)
                        .clicked()
                    {
                        self.apply_clipboard_transform("chuyển IN HOA", |s| s.to_uppercase());
                    }
                    if icon_action_button(ui, p, None, "chữ thường", ButtonTone::Secondary)
                        .clicked()
                    {
                        self.apply_clipboard_transform("chuyển chữ thường", |s| {
                            s.to_lowercase()
                        });
                    }
                });

                if !self.tool_preview.is_empty() {
                    ui.add_space(10.0);
                    card_divider(ui, p);
                    ui.label(
                        RichText::new("Kết quả mới nhất trong Clipboard:")
                            .size(11.5)
                            .strong()
                            .color(p.text_muted),
                    );
                    ui.add_space(4.0);
                    egui::Frame::new()
                        .fill(p.bg_input)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(&self.tool_preview)
                                    .size(12.5)
                                    .color(p.text_primary),
                            );
                        });
                }
            },
        );

        ui.add_space(12.0);

        section_card(
            ui,
            p,
            Some("SAO LƯU & KHÔI PHỤC CẤU HÌNH (JSON)"),
            |ui| {
                ui.label(
                RichText::new("Xuất/nhập toàn bộ Macro, danh sách App thông minh và kiểu gõ riêng theo ứng dụng.")
                    .size(12.0)
                    .color(p.text_secondary),
            );
                ui.add_space(6.0);
                ui.add(
                    TextEdit::singleline(&mut self.backup_path_input)
                        .hint_text(r"C:\Users\...\Desktop\ultikey-backup.json")
                        .desired_width(ui.available_width())
                        .margin(Margin::symmetric(10, 7)),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::External),
                        "Xuất cấu hình (.json)...",
                        ButtonTone::Primary,
                    )
                    .clicked()
                    {
                        let ctx = ui.ctx().clone();
                        let hint_path = PathBuf::from(self.backup_path_input.trim());
                        let init_dir = hint_path.parent().map(|d| d.to_path_buf());
                        let default_name = hint_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .filter(|s| !s.is_empty())
                            .unwrap_or("ultikey-backup.json")
                            .to_string();
                        self.spawn_file_dialog(&ctx, FileDialogAction::ExportBackupJson, move || {
                            file_dialog::pick_save_file(
                                "Lưu bản sao lưu cấu hình UltiKey",
                                &default_name,
                                "json",
                                init_dir.as_deref(),
                                &[
                                    ("UltiKey Config (*.json)", "*.json"),
                                    ("Tất cả tệp (*.*)", "*.*"),
                                ],
                            )
                        });
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "Nhập từ file (.json)...",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        let ctx = ui.ctx().clone();
                        let hint_path = PathBuf::from(self.backup_path_input.trim());
                        let init_dir = if hint_path.is_dir() {
                            Some(hint_path)
                        } else {
                            hint_path.parent().map(|d| d.to_path_buf())
                        };
                        self.spawn_file_dialog(&ctx, FileDialogAction::ImportBackupJson, move || {
                            file_dialog::pick_open_file(
                                "Chọn tệp sao lưu cấu hình UltiKey",
                                init_dir.as_deref(),
                                &[
                                    ("UltiKey Config (*.json)", "*.json"),
                                    ("Tất cả tệp (*.*)", "*.*"),
                                ],
                            )
                        });
                    }
                });
            },
        );

        ui.add_space(12.0);

        // Live Windows TSF Health Doctor
        section_card(
            ui,
            p,
            Some("KIỂM TRA SỨC KHỎE WINDOWS TSF (DOCTOR)"),
            |ui| {
                ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Kiểm tra DLL 64-bit, 32-bit WoW64, đăng ký COM CLSID, cấu hình và log lỗi.")
                        .size(12.0)
                        .color(p.text_secondary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_action_button(ui, p, Some(ActionIcon::Refresh), "Quét lại", ButtonTone::Secondary)
                        .clicked()
                    {
                        self.doctor_checks = run_tsf_doctor();
                        self.status_msg = "Đã hoàn tất kiểm tra sức khỏe TSF".to_string();
                        self.status_ok = true;
                    }
                });
            });

                if self.doctor_checks.is_empty() {
                    self.doctor_checks = run_tsf_doctor();
                }

                ui.add_space(6.0);
                for (i, chk) in self.doctor_checks.iter().enumerate() {
                    if i > 0 {
                        card_divider(ui, p);
                    }
                    let col = match chk.status {
                        CheckStatus::Ok => p.ok_green,
                        CheckStatus::Warn => p.warn_amber,
                        CheckStatus::Error => p.vi_red,
                    };
                    ui.horizontal(|ui| {
                        status_dot(ui, col);
                        ui.label(
                            RichText::new(&chk.name)
                                .size(12.5)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new(&chk.detail)
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                    });
                }
            },
        );

        ui.add_space(12.0);

        // GitHub Releases Update Checker
        section_card(
            ui,
            p,
            Some("CẬP NHẬT PHIÊN BẢN (GITHUB RELEASES)"),
            |ui| {
                let mut trigger_check = false;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Phiên bản hiện tại: v{CURRENT_VERSION}"))
                            .size(12.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn_label = if self.update_checking {
                            "Đang kiểm tra..."
                        } else {
                            "Kiểm tra cập nhật"
                        };
                        if icon_action_button(
                            ui,
                            p,
                            Some(ActionIcon::Refresh),
                            btn_label,
                            ButtonTone::Primary,
                        )
                        .clicked()
                            && !self.update_checking
                        {
                            trigger_check = true;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("GitHub Repo:")
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    let w = (ui.available_width() - 8.0).max(160.0);
                    let resp = ui.add(
                        TextEdit::singleline(&mut self.update_repo_input)
                            .hint_text("owner/UltiKey (vd: tenban/UltiKey)")
                            .desired_width(w)
                            .margin(Margin::symmetric(10, 6)),
                    );
                    let enter_pressed =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if resp.lost_focus() {
                        let trimmed = self.update_repo_input.trim().to_string();
                        self.update_repo_input = trimmed.clone();
                        if self.cfg.update_repo != trimmed {
                            self.cfg.update_repo = trimmed;
                            self.save_config("Đã lưu địa chỉ GitHub Repo");
                        }
                    }
                    if enter_pressed && !self.update_checking {
                        trigger_check = true;
                    }
                });

                if trigger_check {
                    let repo = self.update_repo_input.trim().to_string();
                    self.update_repo_input = repo.clone();
                    if self.cfg.update_repo != repo {
                        self.cfg.update_repo = repo.clone();
                        self.save_config("Đang kiểm tra bản phát hành mới trên GitHub...");
                    } else if !repo.is_empty() {
                        self.status_msg =
                            "Đang kiểm tra bản phát hành mới trên GitHub...".to_string();
                        self.status_ok = true;
                    }
                    self.update_checking = true;
                    self.update_result = None;
                    let (tx, rx) = mpsc::channel();
                    let ctx_clone = ui.ctx().clone();
                    self.update_rx = Some(rx);
                    std::thread::spawn(move || {
                        let res = check_latest_release(&repo);
                        let _ = tx.send(res);
                        ctx_clone.request_repaint();
                    });
                }

                if let Some(res) = &self.update_result {
                    ui.add_space(8.0);
                    card_divider(ui, p);
                    match res {
                        Ok(info) if info.is_newer => {
                            let dl_url = info.html_url.clone();
                            ui.horizontal(|ui| {
                                status_dot(ui, p.ok_green);
                                ui.label(
                                    RichText::new(format!(
                                        "Đã có bản mới {} (hiện tại v{CURRENT_VERSION})",
                                        info.tag
                                    ))
                                    .size(12.5)
                                    .strong()
                                    .color(p.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_action_button(
                                            ui,
                                            p,
                                            Some(ActionIcon::External),
                                            "Mở trang tải về",
                                            ButtonTone::Secondary,
                                        )
                                        .clicked()
                                        {
                                            let _ = Command::new("explorer.exe").arg(&dl_url).spawn();
                                        }
                                    },
                                );
                            });
                        }
                        Ok(info) => {
                            ui.horizontal(|ui| {
                                status_dot(ui, p.ok_green);
                                ui.label(
                                    RichText::new(format!(
                                        "Bạn đang dùng phiên bản mới nhất ({}).",
                                        info.tag
                                    ))
                                    .size(12.0)
                                    .color(p.text_secondary),
                                );
                            });
                        }
                        Err(err) => {
                            ui.horizontal(|ui| {
                                status_dot(ui, p.warn_amber);
                                ui.label(RichText::new(err).size(12.0).color(p.text_secondary));
                            });
                        }
                    }
                }
            },
        );
    }

    fn render_logs_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.last_log_refresh.elapsed() >= Duration::from_secs(2) {
            self.refresh_logs();
        }

        ui.label(
            RichText::new("Nhật ký & Gỡ lỗi")
                .size(20.0)
                .strong()
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(format!(
                "Tệp log xoay vòng tự động (1 MB): {}",
                default_log_path().display()
            ))
            .size(12.0)
            .color(p.text_secondary),
        );
        ui.add_space(12.0);

        section_card(ui, p, None, |ui| {
            setting_row(
                ui,
                p,
                "Ghi Debug Log chi tiết",
                "Lỗi & crash luôn được ghi tự động kể cả khi tắt mục này",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.debug_log, p).changed() {
                        log_line(
                            LogLevel::Info,
                            "ultikey-gui",
                            None,
                            &format!("Debug logging set to {}", self.cfg.debug_log),
                        );
                        self.save_config("Đã cập nhật Debug Log");
                        self.refresh_logs();
                    }
                },
            );

            card_divider(ui, p);

            ui.horizontal(|ui| {
                ui.checkbox(&mut self.log_only_errors, "Chỉ hiện ERROR / WARN");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Trash),
                        "Xóa log",
                        ButtonTone::Danger,
                    )
                    .clicked()
                    {
                        let _ = fs::write(default_log_path(), "");
                        self.refresh_logs();
                        self.status_msg = "Đã dọn sạch ultikey.log".to_string();
                        self.status_ok = true;
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::External),
                        "Notepad",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        Self::open_log_notepad();
                    }
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "Làm mới",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        self.refresh_logs();
                    }
                });
            });
        });

        ui.add_space(10.0);

        // Terminal-style log viewer card
        egui::Frame::new()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ScrollArea::vertical()
                    .max_height(250.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let filtered: Vec<&String> = self
                            .log_lines
                            .iter()
                            .filter(|l| {
                                !self.log_only_errors
                                    || l.contains("[ERROR]")
                                    || l.contains("[WARN")
                            })
                            .collect();

                        if filtered.is_empty() {
                            ui.label(
                                RichText::new("Chưa có bản ghi lỗi nào — hệ thống đang chạy sạch.")
                                    .monospace()
                                    .size(12.0)
                                    .color(p.text_muted),
                            );
                        } else {
                            for line in filtered {
                                let col = if line.contains("[ERROR]") {
                                    p.vi_red
                                } else if line.contains("[WARN") {
                                    p.warn_amber
                                } else if line.contains("[INFO") {
                                    p.en_blue
                                } else {
                                    p.text_secondary
                                };
                                ui.label(RichText::new(line).monospace().size(11.5).color(col));
                            }
                        }
                    });
            });
    }
}

impl eframe::App for UltiKeyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.titlebar_styled {
            let title_w = to_wide_null(GUI_WINDOW_TITLE);
            if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title_w.as_ptr())) } {
                apply_white_light_titlebar(hwnd);
                self.titlebar_styled = true;
            }
        }

        if self.start_minimized && !self.started_minimized_applied {
            self.started_minimized_applied = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        // Intercept window [X] button -> minimize to System Tray unless Quit was explicitly clicked
        if ctx.input(|i| i.viewport().close_requested()) && !self.force_quit.load(Ordering::SeqCst)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        self.poll_external_config();
        self.drain_tray_events(ctx);
        self.poll_file_dialog();
        if let Some(rx) = &self.update_rx
            && let Ok(res) = rx.try_recv()
        {
            self.update_checking = false;
            match &res {
                Ok(info) if info.is_newer => {
                    self.status_msg = format!("Có phiên bản mới: {}", info.tag);
                    self.status_ok = true;
                }
                Ok(info) => {
                    self.status_msg = format!("UltiKey đang ở phiên bản mới nhất ({})", info.tag);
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

        let p = Palette::light();
        apply_visuals(ctx, &p);

        // Custom pure-white Light title bar (works identically on Windows 10 & Windows 11,
        // completely immune to Windows Accent Color / Dark Mode title bar override).
        egui::TopBottomPanel::top("ultikey_custom_titlebar")
            .exact_height(34.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(egui::Color32::WHITE))
            .show(ctx, |ui| {
                if custom_white_titlebar(ui, ctx, &p, GUI_WINDOW_TITLE) {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                }
            });

        // Subtle outer 1px window border + edge resize handles for borderless window
        // (disabled when maximized and excluded over the top-right caption buttons so Close [x] always wins).
        let screen_rect = ctx.screen_rect();
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if !is_maximized
            && let Some(pos) = ctx.input(|i| i.pointer.hover_pos())
        {
            let over_caption_buttons =
                pos.y <= screen_rect.top() + 34.0 && pos.x >= screen_rect.right() - 138.0;
            if !over_caption_buttons {
                let edge = 5.0;
                let on_l = pos.x <= screen_rect.left() + edge;
                let on_r = pos.x >= screen_rect.right() - edge;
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
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("ultikey_outer_border"),
        ))
        .rect_stroke(
            screen_rect,
            0.0,
            Stroke::new(1.0_f32, p.border),
            egui::StrokeKind::Inside,
        );

        // Left navigation sidebar (single 1px right separator line; no 4-sided frame stroke doubling outer/titlebar border)
        egui::SidePanel::left("ultikey_sidebar")
            .exact_width(196.0)
            .resizable(false)
            .show_separator_line(true)
            .frame(
                egui::Frame::new()
                    .fill(p.bg_sidebar)
                    .inner_margin(Margin::symmetric(12, 10)),
            )
            .show(ctx, |ui| {
                self.render_sidebar(ui, ctx, &p);
            });

        // Slim status footer bar (single 1px top separator line; no 4-sided frame stroke doubling outer/sidebar border)
        egui::TopBottomPanel::bottom("ultikey_footer")
            .exact_height(32.0)
            .show_separator_line(true)
            .frame(
                egui::Frame::new()
                    .fill(p.bg_sidebar)
                    .inner_margin(Margin::symmetric(16, 6)),
            )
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
                            Some(ActionIcon::External),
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

        // Main content workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg_canvas)
                    .inner_margin(Margin::symmetric(24, 18)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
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

/// Lock Windows 11 DWM title bar to crisp pure-white Light theme (`#FFFFFF`) with dark text,
/// regardless of Windows Dark Mode or focus state.
fn apply_white_light_titlebar(hwnd: HWND) {
    let dark_mode: i32 = 0;
    let caption_white = COLORREF(0x00FF_FFFF); // RGB(255, 255, 255)
    let text_slate = COLORREF(0x002A_170F); // RGB(15, 23, 42)
    let border_hairline = COLORREF(0x00F0_E8E2); // RGB(226, 232, 240)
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
    // Bind the embedded multi-res PE #1 "U" icon asynchronously via PostMessageW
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

    set_gui_needs_initial_center(start_minimized);

    let mut viewport = ViewportBuilder::default()
        .with_title(GUI_WINDOW_TITLE)
        .with_decorations(false)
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
        ..Default::default()
    };

    if let Err(e) = eframe::run_native(
        "UltiKey",
        options,
        Box::new(move |cc| Ok(Box::new(UltiKeyApp::new(cc, start_minimized)))),
    ) {
        log_line(
            LogLevel::Error,
            "ultikey-gui",
            None,
            &format!("eframe::run_native failed: {e}"),
        );
    }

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
}
