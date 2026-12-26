// Rust | crates/ultikey-gui/src/tabs/tools.rs | Encoding converter, JSON backup/restore, TSF Doctor & update checker

use crate::*;

impl UltiKeyApp {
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

    pub(crate) fn render_tools_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        page_header(
            ui,
            p,
            NavIcon::Tools,
            "Công cụ & Sao lưu",
            "Chuyển mã Clipboard (TCVN3, VNI), chụp màn hình và sao lưu cấu hình.",
        );
        ui.add_space(12.0);

        section_card_icon(
            ui,
            p,
            SectionIcon::Bolt,
            "PHÍM TẮT TOÀN CỤC (HOẠT ĐỘNG Ở MỌI ỨNG DỤNG)",
            |ui| {
                setting_row(
                    ui,
                    p,
                    "Bật phím tắt toàn cục (Ctrl+Shift+F6..F9 & Ctrl+Alt+S)",
                    "Chụp ảnh màn hình kiểu Win+Shift+S, chuyển mã Clipboard hoặc đổi Telex/VNI từ mọi ứng dụng",
                    |ui| {
                        if toggle_switch(ui, &mut self.cfg.global_hotkeys, p).changed() {
                            self.save_config(if self.cfg.global_hotkeys {
                                "Đã bật phím tắt toàn cục (Ctrl+Shift+F6..F9 & Ctrl+Alt+S)"
                            } else {
                                "Đã tắt phím tắt toàn cục"
                            });
                        }
                    },
                );
                ui.add_space(6.0);
                card_divider(ui, p);
                let desc_max_w = (ui.available_width() - 138.0 - 14.0).max(160.0);
                for (idx, &(shortcut, desc)) in [
                    (
                        "Ctrl + Alt + S",
                        "Chụp màn hình nhanh (vùng chọn / cửa sổ / toàn màn -> Clipboard; giữ Shift hoặc bật Lưu PNG để xuất file)",
                    ),
                    (
                        "Ctrl + Shift + F6",
                        "Tự động sửa font lỗi Clipboard (Unicode tổ hợp NFD / TCVN3 / VNI -> Unicode NFC)",
                    ),
                    (
                        "Ctrl + Shift + F7",
                        "Bỏ dấu tiếng Việt trên Clipboard (vd: Tiếng Việt -> Tieng Viet)",
                    ),
                    (
                        "Ctrl + Shift + F8",
                        "Đảo chữ HOA / thường trên Clipboard (sửa lỗi CapsLock)",
                    ),
                    (
                        "Ctrl + Shift + F9",
                        "Đổi nhanh kiểu gõ (Telex -> Simple Telex -> VNI)",
                    ),
                ]
                .iter()
                .enumerate()
                {
                    if idx > 0 {
                        ui.add_space(6.0);
                    }
                    ui.horizontal_top(|ui| {
                        keycap_badge_width(ui, p, shortcut, 138.0);
                        ui.add_space(6.0);
                        ui.allocate_ui_with_layout(
                            vec2(desc_max_w, 22.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.add_space(3.0);
                                ui.set_max_width(desc_max_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(desc).size(12.0).color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                            },
                        );
                    });
                }
                ui.add_space(8.0);
                if icon_action_button(
                    ui,
                    p,
                    Some(ActionIcon::Capture),
                    "Chụp màn hình ngay (Ctrl + Alt + S)",
                    ButtonTone::Primary,
                )
                .clicked()
                {
                    let (tx, rx) = mpsc::channel();
                    let ctx = ui.ctx().clone();
                    if snip::spawn_snip_overlay(move |outcome| {
                        let _ = tx.send(outcome);
                        ctx.request_repaint();
                    }) {
                        self.snip_rx = Some(rx);
                    }
                }
            },
        );

        ui.add_space(12.0);

        section_card_icon(
            ui,
            p,
            SectionIcon::Clipboard,
            "CHUYỂN MÃ & XỬ LÝ CLIPBOARD (1 CLICK)",
            |ui| {
                ui.label(
                    RichText::new(
                        "Copy đoạn văn bản (Ctrl+C), bấm nút bên dưới rồi dán lại (Ctrl+V).",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
                ui.add_space(8.0);
                let avail_w = ui.available_width();
                let gap = 8.0_f32;
                let col_w = ((avail_w - gap * 2.0) / 3.0).floor().max(160.0);

                // Uniform 3x4 equal-width grid (12 practical clipboard & file tools, zero VIQR clutter)
                egui::Grid::new("clipboard_tools_3x4_grid")
                    .num_columns(3)
                    .spacing([gap, gap])
                    .show(ui, |ui| {
                        // Row 1: Primary 1-click legacy -> Unicode repairs
                        if icon_action_button_width(
                            ui,
                            p,
                            Some(ActionIcon::Refresh),
                            "Tự động sửa font (NFD/TCVN3/VNI)",
                            ButtonTone::Primary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            if let Some(src) =
                                clipboard::get_clipboard_text().filter(|s| !s.is_empty())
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
                                            self.tool_preview =
                                                converted.chars().take(400).collect();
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
                        if icon_action_button_width(
                            ui,
                            p,
                            Some(ActionIcon::Refresh),
                            "TCVN3 (ABC) -> Unicode",
                            ButtonTone::Primary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform(
                                "chuyển TCVN3 -> Unicode",
                                tcvn3_to_unicode,
                            );
                        }
                        if icon_action_button_width(
                            ui,
                            p,
                            Some(ActionIcon::Refresh),
                            "VNI-Windows -> Unicode",
                            ButtonTone::Primary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform(
                                "chuyển VNI-Windows -> Unicode",
                                vni_windows_to_unicode,
                            );
                        }
                        ui.end_row();

                        // Row 2: Secondary encoding transforms
                        if icon_action_button_width(
                            ui,
                            p,
                            Some(ActionIcon::Refresh),
                            "Unicode NFD -> NFC",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform(
                                "chuẩn hóa Unicode NFD -> NFC",
                                nfd_to_nfc,
                            );
                        }
                        if icon_action_button_width(
                            ui,
                            p,
                            Some(ActionIcon::Refresh),
                            "Unicode -> TCVN3",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform(
                                "chuyển Unicode -> TCVN3 (.VnTime)",
                                unicode_to_tcvn3,
                            );
                        }
                        if icon_action_button_width(
                            ui,
                            p,
                            Some(ActionIcon::Refresh),
                            "Unicode -> VNI",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform(
                                "chuyển Unicode -> VNI-Windows",
                                unicode_to_vni_windows,
                            );
                        }
                        ui.end_row();

                        // Row 3
                        if icon_action_button_width(
                            ui,
                            p,
                            None,
                            "Bỏ dấu tiếng Việt",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform(
                                "bỏ dấu tiếng Việt",
                                strip_vietnamese_diacritics,
                            );
                        }
                        if icon_action_button_width(
                            ui,
                            p,
                            None,
                            "Đảo HOA / thường (CapsLock)",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform("đảo HOA/thường", invert_case);
                        }
                        if icon_action_button_width(
                            ui,
                            p,
                            Some(ActionIcon::File),
                            "Chuyển mã file (.txt / .rtf)...",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            let ctx = ui.ctx().clone();
                            self.spawn_file_dialog(
                                &ctx,
                                FileDialogAction::ConvertTextOrRtfFile,
                                || {
                                    file_dialog::pick_open_file(
                                        "Chọn tệp .txt hoặc .rtf cần chuyển mã sang Unicode",
                                        None,
                                        &[
                                            ("Văn bản & RTF (*.txt;*.rtf)", "*.txt;*.rtf"),
                                            ("Tất cả tệp (*.*)", "*.*"),
                                        ],
                                    )
                                },
                            );
                        }
                        ui.end_row();

                        // Row 4
                        if icon_action_button_width(
                            ui,
                            p,
                            None,
                            "Viết Hoa Đầu Từ",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform("chuyển Viết Hoa Đầu Từ", to_title_case);
                        }
                        if icon_action_button_width(
                            ui,
                            p,
                            None,
                            "CHỮ IN HOA",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform("chuyển IN HOA", |s| s.to_uppercase());
                        }
                        if icon_action_button_width(
                            ui,
                            p,
                            None,
                            "chữ thường",
                            ButtonTone::Secondary,
                            Some(col_w),
                        )
                        .clicked()
                        {
                            self.apply_clipboard_transform("chuyển chữ thường", |s| {
                                s.to_lowercase()
                            });
                        }
                        ui.end_row();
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

        section_card_icon(
            ui,
            p,
            SectionIcon::Backup,
            "SAO LƯU & KHÔI PHỤC CẤU HÌNH (JSON)",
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
                    if icon_action_button_width(
                        ui,
                        p,
                        Some(ActionIcon::Export),
                        "Xuất cấu hình (.json)...",
                        ButtonTone::Primary,
                        Some(186.0),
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
                    if icon_action_button_width(
                        ui,
                        p,
                        Some(ActionIcon::Import),
                        "Nhập từ file (.json)...",
                        ButtonTone::Secondary,
                        Some(186.0),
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

        // System & Hook Engine Health Doctor
        section_card_icon(
            ui,
            p,
            SectionIcon::Shield,
            "KIỂM TRA SỨC KHỎE HỆ THỐNG (DOCTOR)",
            |ui| {
                ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Kiểm tra bộ gõ độc lập, cấu hình, dọn TSF cũ và log lỗi.")
                        .size(12.0)
                        .color(p.text_secondary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_action_button(ui, p, Some(ActionIcon::Refresh), "Quét lại", ButtonTone::Secondary)
                        .clicked()
                    {
                        self.doctor_checks = run_tsf_doctor();
                        self.status_msg = "Đã hoàn tất kiểm tra hệ thống".to_string();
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
        section_card_icon(
            ui,
            p,
            SectionIcon::Update,
            "CẬP NHẬT PHIÊN BẢN (GITHUB RELEASES)",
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
                                        if dl_url.starts_with("https://") {
                                            let _ = Command::new("explorer.exe").arg(&dl_url).spawn();
                                        } else {
                                            self.status_msg =
                                                "Liên kết tải về không hợp lệ (chỉ cho phép HTTPS)"
                                                    .to_string();
                                            self.status_ok = false;
                                        }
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
}
