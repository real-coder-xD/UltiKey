// Rust | crates/ultikey-gui/src/tabs/general.rs | General settings tab (input method, tone rules, smart engine toggles)

use crate::*;

impl UltiKeyApp {
    pub(crate) fn render_general_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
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
                "Gạch chân từ đang gõ",
                "Hiển thị nét gạch chân dưới từ đang bỏ dấu (tắt để gõ trơn không gạch chân)",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.composition_underline, p).changed() {
                        self.save_config(if self.cfg.composition_underline {
                            "Đã bật gạch chân từ đang gõ"
                        } else {
                            "Đã tắt gạch chân từ đang gõ (gõ trơn)"
                        });
                    }
                },
            );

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
                            self.autostart_on = !self.autostart_on;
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
}
