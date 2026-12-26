// Rust | crates/ultikey-gui/src/tabs/general.rs | General settings tab (input method, tone rules, smart engine toggles)

use crate::*;

impl UltiKeyApp {
    pub(crate) fn render_general_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        page_header(
            ui,
            p,
            NavIcon::General,
            "Tổng quan",
            "Bộ gõ tiếng Việt độc lập, hoạt động ở mọi ứng dụng.",
        );
        ui.add_space(12.0);

        // Card 1: Input method & tone style
        section_card_icon(ui, p, SectionIcon::Keyboard, "KIỂU GÕ & BỎ DẤU", |ui| {
            const SEG_W: f32 = 282.0;
            setting_row(
                ui,
                p,
                "Kiểu gõ tiếng Việt",
                "Telex đầy đủ · Simple Telex (không biến w lẻ thành ư) · VNI (phím số)",
                |ui| {
                    if segmented_control_width(
                        ui,
                        p,
                        &mut self.cfg.method,
                        &[
                            ("Telex", InputMethod::Telex),
                            ("Simple Telex", InputMethod::SimpleTelex),
                            ("VNI", InputMethod::Vni),
                        ],
                        Some(SEG_W),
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
                    if segmented_control_width(
                        ui,
                        p,
                        &mut self.cfg.tone_style,
                        &[
                            ("Kiểu mới (hoà)", ToneStyle::Modern),
                            ("Kiểu cũ (hòa)", ToneStyle::Classic),
                        ],
                        Some(SEG_W),
                    ) {
                        self.save_config("Đã đổi quy tắc bỏ dấu");
                    }
                },
            );
        });

        ui.add_space(12.0);

        // Card 2: Smart behavior & Windows startup
        section_card_icon(ui, p, SectionIcon::Sliders, "THÔNG MINH & HỆ THỐNG", |ui| {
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
                    RichText::new("Phím tắt chuyển Anh / Việt (V <-> E)")
                        .size(13.5)
                        .strong()
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Đổi ngay không cần Windows Win+Space (bấm icon khay hệ thống cũng đổi được)")
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.add_space(6.0);
                let hk_w = ui.available_width();
                if segmented_control_width(
                    ui,
                    p,
                    &mut self.cfg.app_toggle_hotkey,
                    &[
                        ("Win+Space", AppToggleHotkey::WinSpace),
                        ("Ctrl+Shift", AppToggleHotkey::CtrlShift),
                        ("Alt+Z", AppToggleHotkey::AltZ),
                        ("Ctrl+Alt+Z", AppToggleHotkey::CtrlAltZ),
                        ("Ctrl+Shift+Z", AppToggleHotkey::CtrlShiftZ),
                        ("Tắt", AppToggleHotkey::Disabled),
                    ],
                    Some(hk_w),
                ) {
                    self.save_config(&format!(
                        "Đã đổi phím tắt Anh/Việt: {}",
                        self.cfg.app_toggle_hotkey.label()
                    ));
                }
            });

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Tự động viết hoa đầu câu (Enter, . ! ?)",
                "Tự viết hoa chữ cái đầu tiên ngay sau khi xuống dòng hoặc kết thúc câu (. ! ?)",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.auto_capitalize_sentence, p).changed() {
                        self.save_config("Đã cập nhật tự viết hoa đầu câu");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Cho phép phụ âm f, j, w, z khi kiểm tra chính tả",
                "Cho phép bỏ dấu với phụ âm đầu f, j, w, z (vd: fá, jờ, wá [wwas / VNI], zô) mà không bị khôi phục",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.allow_fjzw_consonants, p).changed() {
                        self.save_config("Đã cập nhật phụ âm f, j, w, z");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Sửa lỗi dấu gợi ý trên Chrome / Edge / Firefox / Excel",
                "Ngăn nhân đôi ký tự khi bỏ dấu trên thanh địa chỉ trình duyệt hoặc ô tự hoàn thiện Excel",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.fix_autocomplete, p).changed() {
                        self.save_config("Đã cập nhật sửa lỗi dấu gợi ý trình duyệt / Excel");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Tự tắt tiếng Việt khi Layout bàn phím khác US",
                "Tự động nhường phím khi chuyển sang bố cục tiếng Nhật, Hàn, Pháp... (giữ US/VN hoạt động)",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.disable_on_non_us_layout, p).changed() {
                        self.save_config("Đã cập nhật tự tắt theo Layout bàn phím");
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Hiện ô nổi V / E khi chuyển ngôn ngữ",
                "Hiển thị thẻ nhỏ góc phải trong ~0.7 giây khi bật/tắt tiếng Việt (không cướp focus)",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.show_ve_osd, p).changed() {
                        self.save_config("Đã cập nhật hiển thị ô nổi V / E");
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

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                if self.is_elevated {
                    "Chạy quyền Admin lúc khởi động (đang chạy Admin)"
                } else {
                    "Chạy quyền Admin lúc khởi động (không hỏi UAC)"
                },
                "Cho phép gõ tiếng Việt & Ctrl+Alt+S trong Task Manager, PowerShell Admin, Regedit, game quyền Admin",
                |ui| {
                    if toggle_switch(ui, &mut self.admin_autostart_on, p).changed() {
                        match autostart::set_admin_autostart(self.admin_autostart_on) {
                            Ok(()) => {
                                self.cfg.run_as_admin = self.admin_autostart_on;
                                self.save_config(if self.admin_autostart_on {
                                    "Đã bật tự chạy quyền Admin (Task Scheduler /RL HIGHEST)"
                                } else {
                                    "Đã tắt tác vụ chạy quyền Admin"
                                });
                            }
                            Err(err) => {
                                self.admin_autostart_on = !self.admin_autostart_on;
                                self.status_msg = err;
                                self.status_ok = false;
                            }
                        }
                    }
                    if !self.is_elevated
                        && icon_action_button(
                            ui,
                            p,
                            None,
                            "Mở lại Admin",
                            ButtonTone::Secondary,
                        )
                        .clicked()
                    {
                        if autostart::relaunch_as_admin() {
                            self.force_quit.store(true, Ordering::SeqCst);
                            self.tray.shutdown();
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                        } else {
                            self.status_msg = "Đã hủy yêu cầu nâng quyền Admin (UAC)".to_string();
                            self.status_ok = false;
                        }
                    }
                },
            );

            card_divider(ui, p);

            setting_row(
                ui,
                p,
                "Khôi phục thiết lập mặc định",
                "Đưa toàn bộ tùy chọn gõ, phím tắt và danh sách về cấu hình gốc của UltiKey",
                |ui| {
                    if icon_action_button(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "Thiết lập mặc định",
                        ButtonTone::Secondary,
                    )
                    .clicked()
                    {
                        self.cfg = AppConfig::default();
                        self.update_repo_input.clear();
                        self.save_config("Đã khôi phục toàn bộ thiết lập mặc định");
                    }
                },
            );
        });

        ui.add_space(12.0);

        // Card 3: Hotkey + quick typing sandbox
        section_card_icon(ui, p, SectionIcon::Bolt, "PHÍM TẮT & GÕ THỬ NHANH", |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Đổi tiếng Việt / tiếng Anh nhanh:")
                        .size(12.5)
                        .color(p.text_secondary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    keycap_badge(ui, p, self.cfg.app_toggle_hotkey.label());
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
        section_card_icon(
            ui,
            p,
            SectionIcon::Book,
            "TỪ ĐIỂN BỎ QUA CÁ NHÂN (WHITELIST)",
            |ui| {
                ui.label(
                RichText::new("Các tên riêng, thương hiệu hoặc mã dự án không bao giờ bị bỏ dấu tiếng Việt.")
                    .size(12.0)
                    .color(p.text_secondary),
            );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 120.0).max(150.0);
                    let enter = ui
                        .add(
                            TextEdit::singleline(&mut self.new_ignore_word)
                                .hint_text("vd: ultikey, shopee, figma, telegram")
                                .desired_width(w)
                                .margin(Margin::symmetric(10, 7)),
                        )
                        .lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
