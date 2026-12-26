// Rust | crates/ultikey-gui/src/tabs/smart_apps.rs | Smart Apps auto-English list, per-app method, and learned V/E memory

use crate::*;

impl UltiKeyApp {
    pub(crate) fn render_smart_apps_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let hk_label = self.cfg.app_toggle_hotkey.label();
        let apps_sub = format!("Nhớ Anh/Việt theo app ({hk_label}) và cấu hình kiểu gõ riêng.");
        page_header(ui, p, NavIcon::Apps, "App thông minh", &apps_sub);
        ui.add_space(12.0);

        // Auto Per-App V/E Memory card
        let mem_title = format!("TỰ ĐỘNG NHỚ NGÔN NGỮ THEO TỪNG APP ({})", hk_label.to_uppercase());
        let mem_sub = format!(
            "Bấm {hk_label} trong bất kỳ ứng dụng nào để chuyển Việt/Anh riêng — tự động nhớ khi Alt+Tab hoặc mở lại"
        );
        section_card_icon(
            ui,
            p,
            SectionIcon::Memory,
            &mem_title,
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
                            if icon_action_button_width(
                                ui,
                                p,
                                Some(ActionIcon::Trash),
                                "Xóa bộ nhớ đã học",
                                ButtonTone::Danger,
                                Some(220.0),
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
                            ui.allocate_ui_with_layout(
                                vec2(176.0, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_width(176.0);
                                    ui.set_max_width(176.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(exe)
                                                .monospace()
                                                .size(12.5)
                                                .color(p.text_primary),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            vector_arrow_right(ui, p.text_muted);
                            keycap_badge_width(
                                ui,
                                p,
                                if *is_vi { "Việt (V)" } else { "Anh (E)" },
                                78.0,
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if icon_action_button_width(
                                    ui,
                                    p,
                                    Some(ActionIcon::Trash),
                                    "Quên",
                                    ButtonTone::Danger,
                                    Some(106.0),
                                )
                                .clicked()
                                {
                                    forget_exe = Some(exe.clone());
                                }
                                if icon_action_button_width(
                                    ui,
                                    p,
                                    Some(ActionIcon::Refresh),
                                    if *is_vi { "Đổi -> Anh" } else { "Đổi -> Việt" },
                                    ButtonTone::Secondary,
                                    Some(106.0),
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
                    match clear_app_states(&self.app_states_path) {
                        Ok(()) => {
                            self.refresh_learned_app_states();
                            self.tray.notify_config_changed();
                            self.status_msg =
                                "Đã xóa toàn bộ trạng thái Anh/Việt đã học theo App".to_string();
                            self.status_ok = true;
                        }
                        Err(e) => {
                            self.status_msg = format!("Không xóa được app_states.json: {e}");
                            self.status_ok = false;
                        }
                    }
                } else if let Some(exe) = forget_exe {
                    match remove_app_state(&self.app_states_path, &exe) {
                        Ok(()) => {
                            self.refresh_learned_app_states();
                            self.tray.notify_config_changed();
                            self.status_msg = format!("Đã quên trạng thái đã học của {exe}");
                            self.status_ok = true;
                        }
                        Err(e) => {
                            self.status_msg = format!("Không cập nhật được app_states.json: {e}");
                            self.status_ok = false;
                        }
                    }
                } else if let Some((exe, next_vi)) = toggle_exe {
                    match set_app_state(&self.app_states_path, &exe, next_vi) {
                        Ok(()) => {
                            self.refresh_learned_app_states();
                            self.tray.notify_config_changed();
                            self.status_msg = format!(
                                "Đã đổi {exe} sang {}",
                                if next_vi { "Việt (V)" } else { "Anh (E)" }
                            );
                            self.status_ok = true;
                        }
                        Err(e) => {
                            self.status_msg = format!("Không lưu được app_states.json: {e}");
                            self.status_ok = false;
                        }
                    }
                }
            },
        );
        ui.add_space(12.0);

        // Quick preset toggle chips — responsive equal-width grid (4 cols at default 1064px, 3 cols at 800px)
        section_card_icon(ui, p, SectionIcon::Code, "CHỌN NHANH CÔNG CỤ LẬP TRÌNH", |ui| {
            let gap = 8.0_f32;
            let avail_w = ui.available_width();
            let cols: usize = if avail_w >= 620.0 {
                4
            } else if avail_w >= 430.0 {
                3
            } else {
                2
            };
            let col_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
                .floor()
                .max(120.0);
            egui::Grid::new(("preset_dev_apps_grid", cols))
                .num_columns(cols)
                .spacing([gap, gap])
                .show(ui, |ui| {
                    for (idx, &(label, exe)) in PRESET_DEV_APPS.iter().enumerate() {
                        let active = self
                            .cfg
                            .english_apps
                            .iter()
                            .any(|a| a.eq_ignore_ascii_case(exe));
                        if app_preset_chip_width(ui, p, label, active, Some(col_w)).clicked() {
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
                        if (idx + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
        });

        ui.add_space(12.0);

        // Quick game preset toggle chips — responsive equal-width grid (4 cols at default 1064px, 3 cols at 800px)
        section_card_icon(
            ui,
            p,
            SectionIcon::Gamepad,
            "CHỌN NHANH GAME (TRÁNH DÍNH DẤU PHÍM WASD)",
            |ui| {
                let gap = 8.0_f32;
                let avail_w = ui.available_width();
                let cols: usize = if avail_w >= 620.0 {
                    4
                } else if avail_w >= 430.0 {
                    3
                } else {
                    2
                };
                let col_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
                    .floor()
                    .max(120.0);
                egui::Grid::new(("preset_game_apps_grid", cols))
                    .num_columns(cols)
                    .spacing([gap, gap])
                    .show(ui, |ui| {
                        for (idx, &(label, exe)) in PRESET_GAME_APPS.iter().enumerate() {
                            let active = self
                                .cfg
                                .english_apps
                                .iter()
                                .any(|a| a.eq_ignore_ascii_case(exe));
                            if app_preset_chip_width(ui, p, label, active, Some(col_w)).clicked() {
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
                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            },
        );

        ui.add_space(12.0);

        // Custom exe add + active list
        section_card_icon(
            ui,
            p,
            SectionIcon::PlusBox,
            "THÊM TIẾN TRÌNH TÙY CHỈNH (.EXE)",
            |ui| {
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 120.0).max(160.0);
                    let enter = ui
                        .add(
                            TextEdit::singleline(&mut self.new_app_exe)
                                .hint_text("vd: zed.exe, mintty.exe, nvim-qt.exe")
                                .desired_width(w)
                                .margin(Margin::symmetric(10, 7)),
                        )
                        .lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                });

                ui.add_space(10.0);
                let mut remove_idx: Option<usize> = None;
                let apps = self.cfg.english_apps.clone();
                if !apps.is_empty() {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(176.0, 16.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(176.0);
                                ui.set_max_width(176.0);
                                ui.label(
                                    RichText::new("TIẾN TRÌNH (.EXE)")
                                        .size(10.5)
                                        .strong()
                                        .color(p.text_muted),
                                );
                            },
                        );
                        ui.add_space(22.0);
                        ui.allocate_ui_with_layout(
                            vec2(94.0, 16.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(94.0);
                                ui.set_max_width(94.0);
                                ui.label(
                                    RichText::new("PHÂN LOẠI")
                                        .size(10.5)
                                        .strong()
                                        .color(p.text_muted),
                                );
                            },
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("ỨNG DỤNG")
                                .size(10.5)
                                .strong()
                                .color(p.text_muted),
                        );
                    });
                    card_divider(ui, p);
                }
                for (i, app) in apps.iter().enumerate() {
                    if i > 0 {
                        card_divider(ui, p);
                    }
                    let (category, friendly) =
                        if let Some(&(label, _)) = PRESET_DEV_APPS
                            .iter()
                            .find(|(_, e)| e.eq_ignore_ascii_case(app))
                        {
                            ("Lập trình", label)
                        } else if let Some(&(label, _)) = PRESET_GAME_APPS
                            .iter()
                            .find(|(_, e)| e.eq_ignore_ascii_case(app))
                        {
                            ("Game", label)
                        } else {
                            ("Tùy chỉnh", "Tự tắt tiếng Việt (E)")
                        };
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(176.0, 22.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(176.0);
                                ui.set_max_width(176.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(app)
                                            .monospace()
                                            .size(12.5)
                                            .color(p.text_primary),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                        vector_arrow_right(ui, p.text_muted);
                        keycap_badge_width(ui, p, category, 94.0);
                        ui.add_space(8.0);
                        let desc_w = (ui.available_width() - 104.0).max(60.0);
                        ui.allocate_ui_with_layout(
                            vec2(desc_w, 22.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_max_width(desc_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(friendly)
                                            .size(12.2)
                                            .color(p.text_secondary),
                                    )
                                    .truncate(),
                                );
                            },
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
        section_card_icon(
            ui,
            p,
            SectionIcon::Keyboard,
            "KIỂU GÕ RIÊNG THEO ỨNG DỤNG (TELEX / VNI)",
            |ui| {
                ui.label(
                RichText::new("Ví dụ: dùng Telex toàn máy nhưng riêng ứng dụng cũ dùng VNI (hoặc ngược lại).")
                    .size(12.0)
                    .color(p.text_secondary),
            );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 332.0).max(140.0);
                    let enter = ui
                        .add(
                            TextEdit::singleline(&mut self.new_method_exe)
                                .hint_text("vd: notepad.exe, winword.exe")
                                .desired_width(w)
                                .margin(Margin::symmetric(10, 7)),
                        )
                        .lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if primary_button(ui, p, "Lưu").clicked() || enter {
                            let exe = self.new_method_exe.trim().to_ascii_lowercase();
                            if !exe.is_empty() {
                                self.cfg.app_methods.insert(exe, self.new_method_val);
                                self.new_method_exe.clear();
                                self.save_config("Đã lưu kiểu gõ riêng cho ứng dụng");
                            }
                        }
                        segmented_control_width(
                            ui,
                            p,
                            &mut self.new_method_val,
                            &[
                                ("Telex", InputMethod::Telex),
                                ("Simple", InputMethod::SimpleTelex),
                                ("VNI", InputMethod::Vni),
                            ],
                            Some(200.0),
                        );
                    });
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
                            ui.allocate_ui_with_layout(
                                vec2(176.0, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_width(176.0);
                                    ui.set_max_width(176.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(exe)
                                                .monospace()
                                                .size(12.5)
                                                .color(p.text_primary),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            vector_arrow_right(ui, p.text_muted);
                            keycap_badge_width(
                                ui,
                                p,
                                match method {
                                    InputMethod::Telex => "Telex",
                                    InputMethod::SimpleTelex => "Simple Telex",
                                    InputMethod::Vni => "VNI",
                                },
                                98.0,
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
}
