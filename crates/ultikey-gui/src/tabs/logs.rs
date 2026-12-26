// Rust | crates/ultikey-gui/src/tabs/logs.rs | Live diagnostic log viewer tab

use crate::*;

impl UltiKeyApp {
    pub(crate) fn render_logs_tab(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.last_log_refresh.elapsed() >= Duration::from_secs(2) {
            self.refresh_logs();
        }
        ui.ctx().request_repaint_after(Duration::from_secs(2));

        let logs_sub = format!(
            "Tệp log xoay vòng tự động (1 MB): {}",
            default_log_path().display()
        );
        page_header(ui, p, NavIcon::Logs, "Nhật ký & Gỡ lỗi", &logs_sub);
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
                    if icon_action_button_width(
                        ui,
                        p,
                        Some(ActionIcon::Trash),
                        "Xóa log",
                        ButtonTone::Danger,
                        Some(96.0),
                    )
                    .clicked()
                    {
                        match fs::write(default_log_path(), "") {
                            Ok(()) => {
                                self.refresh_logs();
                                self.status_msg = "Đã dọn sạch ultikey.log".to_string();
                                self.status_ok = true;
                            }
                            Err(e) => {
                                self.status_msg = format!("Không xóa được ultikey.log: {e}");
                                self.status_ok = false;
                            }
                        }
                    }
                    if icon_action_button_width(
                        ui,
                        p,
                        Some(ActionIcon::File),
                        "Notepad",
                        ButtonTone::Secondary,
                        Some(96.0),
                    )
                    .clicked()
                    {
                        Self::open_log_notepad();
                    }
                    if icon_action_button_width(
                        ui,
                        p,
                        Some(ActionIcon::Refresh),
                        "Làm mới",
                        ButtonTone::Secondary,
                        Some(96.0),
                    )
                    .clicked()
                    {
                        self.refresh_logs();
                    }
                });
            });
        });

        ui.add_space(10.0);

        // Terminal-style log viewer card (fills 100% available width & remaining vertical height)
        let log_h = (ui.available_height() - 36.0).max(280.0);
        egui::Frame::new()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                let inner_w = ui.available_width();
                ui.set_width(inner_w);
                crate::ui_kit::themed_scroll_area(
                    ui,
                    p,
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .min_scrolled_height(log_h)
                        .max_height(log_h)
                        .stick_to_bottom(true),
                    |ui| {
                        ui.set_width(ui.available_width());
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
