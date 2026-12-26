// Rust | crates/ultikey-gui/src/tabs/macros.rs | Macro v2 editor, UniKey import/export, and snippet preview tab

use crate::*;

impl UltiKeyApp {
    pub(crate) fn render_macros_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        split_row(
            ui,
            "macros_header_row",
            296.0,
            |ui| {
                page_header(
                    ui,
                    p,
                    NavIcon::Macros,
                    "Gõ tắt (Macro v2)",
                    "Hỗ trợ ; / @ #, giữ HOA/thường, nhiều dòng và biến động ({clip}, {date}...).",
                );
            },
            |ui| {
                if icon_action_button_width(
                    ui,
                    p,
                    Some(ActionIcon::Export),
                    "Xuất (.txt)",
                    ButtonTone::Secondary,
                    Some(124.0),
                )
                .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.spawn_file_dialog(&ctx, FileDialogAction::ExportUnikeyMacro, || {
                        file_dialog::pick_save_file(
                            "Xuất bảng gõ tắt UltiKey",
                            "ultikey-macros.txt",
                            "txt",
                            None,
                            &[("Bảng gõ tắt (*.txt)", "*.txt"), ("Tất cả tệp (*.*)", "*.*")],
                        )
                    });
                }
                if icon_action_button_width(
                    ui,
                    p,
                    Some(ActionIcon::Import),
                    "Nhập (.txt)",
                    ButtonTone::Secondary,
                    Some(124.0),
                )
                .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.spawn_file_dialog(&ctx, FileDialogAction::ImportUnikeyMacro, || {
                        file_dialog::pick_open_file(
                            "Chọn tệp bảng gõ tắt (.txt)",
                            None,
                            &[("Bảng gõ tắt (*.txt)", "*.txt"), ("Tất cả tệp (*.*)", "*.*")],
                        )
                    });
                }
            },
        );
        ui.add_space(12.0);

        // Macro v2 behavior toggles
        section_card_icon(ui, p, SectionIcon::Sliders, "CÀI ĐẶT GÕ TẮT", |ui| {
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
            card_divider(ui, p);
            setting_row(
                ui,
                p,
                "Vẫn cho phép gõ tắt khi tắt tiếng Việt (chế độ E)",
                "Cho phép bung ;vn, ;date, ;sig... ngay cả khi đang gõ tiếng Anh",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.macros_in_english, p).changed() {
                        changed = true;
                    }
                },
            );
            card_divider(ui, p);
            setting_row(
                ui,
                p,
                "Dán gõ tắt dài / nhiều dòng qua Clipboard (nhanh)",
                "Bung tức thì các đoạn gõ tắt dài (>=20 ký tự hoặc nhiều dòng) và tự khôi phục Clipboard cũ",
                |ui| {
                    if toggle_switch(ui, &mut self.cfg.macro_paste_clipboard, p).changed() {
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
        section_card_icon(ui, p, SectionIcon::Book, "HƯỚNG DẪN DÙNG MACRO V2", |ui| {
            split_row(
                ui,
                "macros_guide_header_row",
                124.0,
                |ui| {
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
                },
                |ui| {
                    let label = if self.macro_guide_open {
                        "Thu gọn"
                    } else {
                        "Xem hướng dẫn"
                    };
                    if icon_action_button_width(
                        ui,
                        p,
                        None,
                        label,
                        ButtonTone::Secondary,
                        Some(120.0),
                    )
                    .clicked()
                    {
                        self.macro_guide_open = !self.macro_guide_open;
                    }
                },
            );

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
                let max_col_w = ((ui.available_width() - 28.0) * 0.42).max(130.0);
                egui::Grid::new("macro_v2_vars_grid")
                    .num_columns(3)
                    .max_col_width(max_col_w)
                    .spacing([12.0, 5.0])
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
                        if icon_action_button(ui, p, None, btn_label, ButtonTone::Secondary)
                            .on_hover_text("Bấm để nạp mẫu này vào ô sửa bên dưới (hoặc bấm nút ở trên để lưu trọn bộ)")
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
        section_card_icon(ui, p, SectionIcon::PlusBox, "THÊM HOẶC CẬP NHẬT", |ui| {
            let mut save_clicked = false;
            split_row(
                ui,
                "macros_add_header_row",
                96.0,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.new_macro_key)
                                .hint_text(";sig / /mail")
                                .desired_width(130.0)
                                .margin(Margin::symmetric(10, 7)),
                        );
                        vector_arrow_right(ui, p.text_muted);
                        ui.label(
                            RichText::new(
                                "Nhập nội dung bên dưới (Enter xuống dòng, Ctrl+Enter lưu)",
                            )
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    });
                },
                |ui| {
                    let ctrl_enter =
                        ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter));
                    if primary_button(ui, p, "Lưu").clicked() || ctrl_enter {
                        save_clicked = true;
                    }
                },
            );
            if save_clicked {
                let k = self.new_macro_key.trim().to_string();
                let v = self.new_macro_val.trim_end_matches(['\r', '\n']).to_string();
                if k.chars().any(char::is_whitespace) {
                    self.status_msg =
                        "Từ khóa gõ tắt không được chứa khoảng trắng (vd: ;vn, /mail)".to_string();
                    self.status_ok = false;
                } else if !k.is_empty() && !v.trim().is_empty() {
                    // Remove any case-insensitive duplicate key so `;VN` never shadows `;vn`
                    let k_lower = k.to_lowercase();
                    let dup_keys: Vec<String> = self
                        .cfg
                        .macros
                        .keys()
                        .filter(|existing| *existing != &k && existing.to_lowercase() == k_lower)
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
                    let font = egui::FontId::monospace(11.0);
                    let galley = ui
                        .painter()
                        .layout_no_wrap(token.to_string(), font, p.text_secondary);
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(galley.size().x + 14.0, 22.0), egui::Sense::click());
                    if ui.is_rect_visible(rect) {
                        let sh = egui::Shadow {
                            offset: [0, 1],
                            blur: 3,
                            spread: 0,
                            color: egui::Color32::from_black_alpha(12),
                        };
                        ui.painter().add(sh.as_shape(rect, CornerRadius::same(4)));
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(4),
                            if resp.hovered() { p.bg_hover } else { p.bg_input },
                        );
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(4),
                            Stroke::new(1.0_f32, if resp.hovered() { p.accent } else { p.border }),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().galley(
                            egui::pos2(
                                rect.center().x - galley.size().x * 0.5,
                                rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            egui::Color32::TRANSPARENT,
                        );
                    }
                    if resp.on_hover_text(tip).clicked() {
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
        section_card_icon(ui, p, SectionIcon::List, "DANH SÁCH GÕ TẮT", |ui| {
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
                        keycap_badge_width(ui, p, k, 80.0);
                        vector_arrow_right(ui, p.text_muted);
                        let max_text_w = (ui.available_width() - 196.0).max(80.0);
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
}
