// Rust | crates/ultikey-gui/src/ui_kit.rs | Modern Windows 11 / Linear-style egui design system & custom controls

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Response, RichText, Sense,
    Shadow, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_titlebar: Color32,
    pub bg_canvas: Color32,
    pub bg_sidebar: Color32,
    pub bg_footer: Color32,
    pub bg_card: Color32,
    pub bg_input: Color32,
    pub bg_hover: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub vi_red: Color32,
    pub vi_red_soft: Color32,
    pub en_blue: Color32,
    pub ok_green: Color32,
    pub warn_amber: Color32,
    pub switch_off: Color32,
}

impl Palette {
    pub fn light_opaque() -> Self {
        Self {
            // Crisp pure-light surface for Windows 10 (where per-pixel alpha swapchain provides
            // 100% smooth GPU anti-aliased 5px corners without Win10 DWM's square BlurBehind bleed).
            bg_titlebar: Color32::from_rgb(246, 247, 250),
            bg_canvas: Color32::from_rgb(241, 243, 247),
            bg_sidebar: Color32::from_rgb(245, 246, 249),
            bg_footer: Color32::from_rgb(246, 247, 250),
            bg_card: Color32::from_rgb(255, 255, 255),
            bg_input: Color32::from_rgb(248, 249, 251),
            bg_hover: Color32::from_rgb(233, 236, 242),
            border: Color32::from_rgb(218, 222, 230),
            divider: Color32::from_rgb(228, 232, 238),
            text_primary: Color32::from_rgb(20, 22, 27),
            text_secondary: Color32::from_rgb(58, 62, 72),
            text_muted: Color32::from_rgb(86, 92, 104),
            accent: Color32::from_rgb(101, 111, 170),
            accent_soft: Color32::from_rgba_premultiplied(24, 27, 46, 44),
            vi_red: Color32::from_rgb(214, 34, 40),
            vi_red_soft: Color32::from_rgba_premultiplied(88, 22, 26, 48),
            en_blue: Color32::from_rgb(101, 111, 170),
            ok_green: Color32::from_rgb(101, 111, 170),
            warn_amber: Color32::from_rgb(180, 83, 9),
            switch_off: Color32::from_rgb(198, 204, 214),
        }
    }

    pub fn light() -> Self {
        Self {
            // Bright Light frosted glass using strict premultiplied RGBA (r,g,b <= a):
            // - Outer Canvas (A=196, ~77%) & Sidebar (A=200, ~78%) stay bright, crisp light glass
            // - Card (A=112) stacked on Canvas composites to A=222 (~87%, RGB=217 < 255), so
            //   cards glow brightly like frosted white glass while still showing real live blur inside.
            bg_titlebar: Color32::from_rgba_premultiplied(198, 200, 204, 204),
            bg_canvas: Color32::from_rgba_premultiplied(186, 189, 194, 196),
            bg_sidebar: Color32::from_rgba_premultiplied(194, 196, 200, 200),
            bg_footer: Color32::from_rgba_premultiplied(198, 200, 204, 204),
            bg_card: Color32::from_rgba_premultiplied(112, 112, 112, 112),
            bg_input: Color32::from_rgba_premultiplied(96, 99, 106, 108),
            bg_hover: Color32::from_rgba_premultiplied(134, 138, 146, 148),
            border: Color32::from_rgba_premultiplied(78, 84, 96, 92),
            divider: Color32::from_rgba_premultiplied(64, 70, 82, 58),
            text_primary: Color32::from_rgb(20, 22, 27),
            text_secondary: Color32::from_rgb(58, 62, 72),
            text_muted: Color32::from_rgb(86, 92, 104),
            accent: Color32::from_rgb(101, 111, 170),
            accent_soft: Color32::from_rgba_premultiplied(24, 27, 46, 52),
            vi_red: Color32::from_rgb(214, 34, 40),
            vi_red_soft: Color32::from_rgba_premultiplied(88, 22, 26, 90),
            en_blue: Color32::from_rgb(101, 111, 170),
            ok_green: Color32::from_rgb(101, 111, 170),
            warn_amber: Color32::from_rgb(180, 83, 9),
            switch_off: Color32::from_rgb(198, 204, 214),
        }
    }
}

pub fn apply_visuals(ctx: &egui::Context, p: &Palette) {
    let mut visuals = egui::Visuals::light();

    visuals.panel_fill = p.bg_canvas;
    visuals.window_fill = p.bg_card;
    visuals.extreme_bg_color = p.bg_input;
    visuals.faint_bg_color = p.bg_hover;
    visuals.override_text_color = Some(p.text_primary);
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = p.bg_input;
    visuals.widgets.inactive.weak_bg_fill = p.bg_input;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = p.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(4);

    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(28),
    };
    visuals.window_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(32),
    };

    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        let s = &mut style.spacing.scroll;
        s.floating = true;
        s.bar_width = 6.0;
        s.floating_width = 3.0;
        s.bar_outer_margin = 3.0;
        s.bar_inner_margin = 4.0;
        s.handle_min_length = 28.0;
        s.dormant_handle_opacity = 0.45;
        s.active_handle_opacity = 0.65;
        s.interact_handle_opacity = 0.92;
        s.dormant_background_opacity = 0.0;
        s.active_background_opacity = 0.0;
        s.interact_background_opacity = 0.25;
    });
}

/// Apply UltiKey's periwinkle-indigo (`#656FAA`) scrollbar palette to the outer `ui`
/// while restoring the original widget visuals inside the scrollable content closure.
pub fn themed_scroll_area<R>(
    ui: &mut Ui,
    p: &Palette,
    scroll: egui::ScrollArea,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    let saved_widgets = ui.visuals().widgets.clone();
    let saved_extreme_bg = ui.visuals().extreme_bg_color;
    {
        let vis = ui.visuals_mut();
        vis.extreme_bg_color = p.accent_soft;
        vis.widgets.inactive.fg_stroke.color = Color32::from_rgb(138, 146, 196);
        vis.widgets.hovered.fg_stroke.color = p.accent;
        vis.widgets.active.fg_stroke.color = Color32::from_rgb(78, 88, 146);
    }
    let out = scroll.show(ui, |ui| {
        let vis = ui.visuals_mut();
        vis.widgets = saved_widgets.clone();
        vis.extreme_bg_color = saved_extreme_bg;
        add_contents(ui)
    });
    let vis = ui.visuals_mut();
    vis.widgets = saved_widgets;
    vis.extreme_bg_color = saved_extreme_bg;
    out
}

/// Smooth animated modern pill toggle switch (macOS / Windows 11 style).
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, p: &Palette) -> Response {
    let desired = vec2(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
        let radius = rect.height() * 0.5;
        let bg = Color32::from_rgb(
            lerp_u8(p.switch_off.r(), p.accent.r(), how_on),
            lerp_u8(p.switch_off.g(), p.accent.g(), how_on),
            lerp_u8(p.switch_off.b(), p.accent.b(), how_on),
        );
        ui.painter().rect_filled(rect, CornerRadius::same(radius as u8), bg);

        let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let center = pos2(knob_x, rect.center().y);
        // Subtle soft shadow underneath the toggle knob
        ui.painter().circle_filled(
            pos2(center.x, center.y + 1.0),
            radius - 2.6,
            Color32::from_black_alpha(38),
        );
        ui.painter().circle_filled(center, radius - 3.0, Color32::WHITE);
    }

    resp
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionIcon {
    Keyboard,
    Sliders,
    Bolt,
    Book,
    PlusBox,
    List,
    Memory,
    Code,
    Gamepad,
    Clipboard,
    Backup,
    Shield,
    Update,
}

fn paint_section_icon(painter: &egui::Painter, c: Pos2, icon: SectionIcon, color: Color32) {
    let st = Stroke::new(1.3_f32, color);
    let thin = Stroke::new(1.1_f32, color);
    match icon {
        SectionIcon::Keyboard => {
            let r = Rect::from_center_size(c, vec2(12.0, 8.6));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            for dx in [-3.2_f32, 0.0, 3.2] {
                painter.circle_filled(pos2(c.x + dx, c.y - 1.3), 0.9, color);
            }
            painter.line_segment([pos2(c.x - 3.0, c.y + 1.8), pos2(c.x + 3.0, c.y + 1.8)], thin);
        }
        SectionIcon::Sliders => {
            for (dy, kx) in [(-2.6_f32, -1.8_f32), (2.6_f32, 2.0_f32)] {
                painter.line_segment([pos2(c.x - 5.2, c.y + dy), pos2(c.x + 5.2, c.y + dy)], thin);
                painter.circle_filled(pos2(c.x + kx, c.y + dy), 1.8, color);
            }
        }
        SectionIcon::Bolt => {
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x + 0.8, c.y - 5.2),
                    pos2(c.x - 3.2, c.y + 0.4),
                    pos2(c.x + 0.4, c.y + 0.4),
                    pos2(c.x - 0.8, c.y + 5.2),
                    pos2(c.x + 3.4, c.y - 0.6),
                    pos2(c.x - 0.2, c.y - 0.6),
                    pos2(c.x + 0.8, c.y - 5.2),
                ],
                Stroke::new(1.2_f32, color),
            ));
        }
        SectionIcon::Book => {
            // Open book: center spine + left/right pages
            painter.line_segment([pos2(c.x, c.y - 3.4), pos2(c.x, c.y + 4.4)], thin);
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x, c.y - 3.4),
                    pos2(c.x - 5.0, c.y - 4.4),
                    pos2(c.x - 5.0, c.y + 3.4),
                    pos2(c.x, c.y + 4.4),
                    pos2(c.x + 5.0, c.y + 3.4),
                    pos2(c.x + 5.0, c.y - 4.4),
                    pos2(c.x, c.y - 3.4),
                ],
                st,
            ));
        }
        SectionIcon::PlusBox => {
            let r = Rect::from_center_size(c, vec2(10.6, 10.6));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment([pos2(c.x - 2.6, c.y), pos2(c.x + 2.6, c.y)], st);
            painter.line_segment([pos2(c.x, c.y - 2.6), pos2(c.x, c.y + 2.6)], st);
        }
        SectionIcon::List => {
            for dy in [-3.2_f32, 0.0, 3.2] {
                painter.circle_filled(pos2(c.x - 4.2, c.y + dy), 1.1, color);
                painter.line_segment([pos2(c.x - 1.4, c.y + dy), pos2(c.x + 5.0, c.y + dy)], st);
            }
        }
        SectionIcon::Memory => {
            // Crisp CPU / memory chip: center square + pins
            let r = Rect::from_center_size(c, vec2(7.0, 7.0));
            painter.rect_stroke(r, CornerRadius::same(1), st, StrokeKind::Inside);
            for d in [-1.6_f32, 1.6] {
                painter.line_segment([pos2(c.x + d, c.y - 5.4), pos2(c.x + d, c.y - 3.5)], thin);
                painter.line_segment([pos2(c.x + d, c.y + 3.5), pos2(c.x + d, c.y + 5.4)], thin);
                painter.line_segment([pos2(c.x - 5.4, c.y + d), pos2(c.x - 3.5, c.y + d)], thin);
                painter.line_segment([pos2(c.x + 3.5, c.y + d), pos2(c.x + 5.4, c.y + d)], thin);
            }
        }
        SectionIcon::Code => {
            // Crisp `< / >` code brackets
            painter.add(egui::Shape::line(
                vec![pos2(c.x - 2.2, c.y - 3.2), pos2(c.x - 5.2, c.y), pos2(c.x - 2.2, c.y + 3.2)],
                st,
            ));
            painter.add(egui::Shape::line(
                vec![pos2(c.x + 2.2, c.y - 3.2), pos2(c.x + 5.2, c.y), pos2(c.x + 2.2, c.y + 3.2)],
                st,
            ));
            painter.line_segment([pos2(c.x + 0.9, c.y - 4.0), pos2(c.x - 0.9, c.y + 4.0)], thin);
        }
        SectionIcon::Gamepad => {
            // Crisp controller shell + left D-pad + right buttons
            let r = Rect::from_center_size(c, vec2(12.2, 8.0));
            painter.rect_stroke(r, CornerRadius::same(3), st, StrokeKind::Inside);
            painter.line_segment([pos2(c.x - 3.8, c.y), pos2(c.x - 1.2, c.y)], thin);
            painter.line_segment([pos2(c.x - 2.5, c.y - 1.3), pos2(c.x - 2.5, c.y + 1.3)], thin);
            painter.circle_filled(pos2(c.x + 1.8, c.y + 0.8), 1.0, color);
            painter.circle_filled(pos2(c.x + 3.6, c.y - 0.8), 1.0, color);
        }
        SectionIcon::Clipboard => {
            let r = Rect::from_min_max(pos2(c.x - 4.2, c.y - 3.6), pos2(c.x + 4.2, c.y + 5.2));
            painter.rect_stroke(r, CornerRadius::same(1), st, StrokeKind::Inside);
            let clip = Rect::from_min_max(pos2(c.x - 2.0, c.y - 5.2), pos2(c.x + 2.0, c.y - 2.6));
            painter.rect_filled(clip, CornerRadius::same(1), color);
            painter.line_segment([pos2(c.x - 2.0, c.y + 0.4), pos2(c.x + 2.2, c.y + 0.4)], thin);
            painter.line_segment([pos2(c.x - 2.0, c.y + 2.6), pos2(c.x + 1.4, c.y + 2.6)], thin);
        }
        SectionIcon::Backup => {
            // Crisp archive / save tray box
            let r = Rect::from_center_size(c, vec2(10.6, 10.6));
            painter.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment([pos2(c.x - 5.0, c.y - 1.2), pos2(c.x + 5.0, c.y - 1.2)], thin);
            painter.line_segment([pos2(c.x - 1.8, c.y + 1.8), pos2(c.x + 1.8, c.y + 1.8)], st);
        }
        SectionIcon::Shield => {
            // Crisp health/doctor shield + checkmark
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x, c.y - 5.2),
                    pos2(c.x + 4.6, c.y - 3.2),
                    pos2(c.x + 4.0, c.y + 1.4),
                    pos2(c.x, c.y + 5.2),
                    pos2(c.x - 4.0, c.y + 1.4),
                    pos2(c.x - 4.6, c.y - 3.2),
                    pos2(c.x, c.y - 5.2),
                ],
                st,
            ));
            painter.add(egui::Shape::line(
                vec![pos2(c.x - 2.0, c.y + 0.2), pos2(c.x - 0.4, c.y + 1.8), pos2(c.x + 2.4, c.y - 1.4)],
                st,
            ));
        }
        SectionIcon::Update => {
            // Crisp upward arrow inside circle
            painter.circle_stroke(c, 5.2, st);
            painter.line_segment([pos2(c.x, c.y + 2.6), pos2(c.x, c.y - 2.4)], st);
            painter.add(egui::Shape::line(
                vec![pos2(c.x - 2.2, c.y - 0.4), pos2(c.x, c.y - 2.6), pos2(c.x + 2.2, c.y - 0.4)],
                st,
            ));
        }
    }
}

/// Rounded elevated frosted card container with small semantic section icon + uppercase header.
pub fn section_card_icon(
    ui: &mut Ui,
    p: &Palette,
    icon: SectionIcon,
    title: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (ic_rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
        if ui.is_rect_visible(ic_rect) {
            paint_section_icon(ui.painter(), ic_rect.center(), icon, p.accent);
        }
        ui.label(
            RichText::new(title)
                .size(12.5)
                .strong()
                .color(p.text_secondary),
        );
    });
    ui.add_space(6.0);

    section_card(ui, p, None, add_contents);
}

/// Rounded elevated frosted card container with soft ambient drop shadow and 1px hairline border.
pub fn section_card(ui: &mut Ui, p: &Palette, title: Option<&str>, add_contents: impl FnOnce(&mut Ui)) {
    if let Some(t) = title {
        ui.add_space(4.0);
        ui.label(
            RichText::new(t)
                .size(12.5)
                .strong()
                .color(p.text_secondary),
        );
        ui.add_space(6.0);
    }

    egui::Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(5))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(26),
        })
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

/// Subtle horizontal hairline divider inside a card.
pub fn card_divider(ui: &mut Ui, p: &Palette) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.divider);
    ui.add_space(6.0);
}

/// Horizontal split row that measures `right`'s exact intrinsic width via `ui.min_rect().width()`
/// and strictly constrains `left` to `available_width - right_w - gap` so left labels wrap cleanly
/// with zero overlap at any window width (1064x680, 800x600, etc.).
pub fn split_row(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    fallback_right_w: f32,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui),
) {
    let gap = 14.0_f32;
    let total_w = ui.available_width();
    let id = ui.make_persistent_id(id_salt);
    let stored_right_w = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(id))
        .unwrap_or(fallback_right_w);
    let left_w = (total_w - stored_right_w - gap).max(140.0);

    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(left_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_width(left_w);
                left(ui);
            },
        );
        let measured_w = ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                right(ui);
                ui.min_rect().width()
            })
            .inner;
        if measured_w > 1.0 && (measured_w - stored_right_w).abs() > 1.0 {
            ui.ctx().data_mut(|d| d.insert_temp(id, measured_w));
            ui.ctx().request_repaint();
        }
    });
}

/// Horizontal setting row: title + subtitle on left (auto-wrapped to remaining width),
/// interactive control right-aligned with zero overlap at any window width.
pub fn setting_row(
    ui: &mut Ui,
    p: &Palette,
    title: &str,
    subtitle: &str,
    right_widget: impl FnOnce(&mut Ui),
) {
    split_row(
        ui,
        ("setting_row", title),
        56.0,
        |ui| {
            ui.label(RichText::new(title).size(13.5).strong().color(p.text_primary));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(11.5).color(p.text_muted));
            }
        },
        right_widget,
    );
}

/// Segmented pill control with optional fixed outer width (divides width equally across options,
/// never stretches past `total_width`, and always lays out left-to-right even inside right-aligned rows).
pub fn segmented_control_width<T: PartialEq + Copy>(
    ui: &mut Ui,
    p: &Palette,
    current: &mut T,
    options: &[(&str, T)],
    total_width: Option<f32>,
) -> bool {
    let mut changed = false;
    let gap = 3.0_f32;
    let pad = 3.0_f32;
    let btn_h = 26.0_f32;
    let outer_h = btn_h + pad * 2.0;
    let n = options.len().max(1);
    let font = FontId::proportional(12.5);

    if let Some(tw) = total_width {
        let (outer_rect, _) = ui.allocate_exact_size(vec2(tw, outer_h), Sense::hover());
        if ui.is_rect_visible(outer_rect) {
            ui.painter()
                .rect_filled(outer_rect, CornerRadius::same(4), p.bg_input);
            ui.painter().rect_stroke(
                outer_rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, p.border),
                StrokeKind::Inside,
            );
        }
        let inner_w = (outer_rect.width() - pad * 2.0 - gap * (n as f32 - 1.0)).max(1.0);
        let seg_w = inner_w / (n as f32);
        let base_id = ui.make_persistent_id(options.first().map(|o| o.0).unwrap_or("seg"));

        for (i, &(label, val)) in options.iter().enumerate() {
            let x0 = outer_rect.left() + pad + (i as f32) * (seg_w + gap);
            let x1 = if i + 1 == n {
                outer_rect.right() - pad
            } else {
                x0 + seg_w
            };
            let seg_rect = Rect::from_min_max(
                pos2(x0, outer_rect.top() + pad),
                pos2(x1, outer_rect.bottom() - pad),
            );
            let resp = ui.interact(seg_rect, base_id.with(i), Sense::click());
            let active = *current == val;
            if ui.is_rect_visible(seg_rect) {
                if active {
                    let seg_shadow = Shadow {
                        offset: [0, 1],
                        blur: 5,
                        spread: 0,
                        color: Color32::from_black_alpha(26),
                    };
                    ui.painter()
                        .add(seg_shadow.as_shape(seg_rect, CornerRadius::same(3)));
                }
                let fill = if active {
                    p.accent
                } else if resp.hovered() {
                    p.bg_hover
                } else {
                    Color32::TRANSPARENT
                };
                if fill != Color32::TRANSPARENT {
                    ui.painter()
                        .rect_filled(seg_rect, CornerRadius::same(3), fill);
                }
                let text_col = if active { Color32::WHITE } else { p.text_secondary };
                ui.painter().text(
                    seg_rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    font.clone(),
                    text_col,
                );
            }
            if resp.clicked() && !active {
                *current = val;
                changed = true;
            }
        }
        return changed;
    }

    // Auto-width fallback (computes tight exact width so right-to-left parent never stretches it)
    let mut seg_widths = Vec::with_capacity(n);
    for &(label, _) in options {
        let g = ui
            .painter()
            .layout_no_wrap(label.to_string(), font.clone(), p.text_secondary);
        seg_widths.push((g.size().x + 18.0).max(48.0));
    }
    let tw = pad * 2.0 + seg_widths.iter().sum::<f32>() + gap * (n as f32 - 1.0);
    let (outer_rect, _) = ui.allocate_exact_size(vec2(tw, outer_h), Sense::hover());
    if ui.is_rect_visible(outer_rect) {
        ui.painter()
            .rect_filled(outer_rect, CornerRadius::same(4), p.bg_input);
        ui.painter().rect_stroke(
            outer_rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, p.border),
            StrokeKind::Inside,
        );
    }
    let base_id = ui.make_persistent_id(options.first().map(|o| o.0).unwrap_or("seg_auto"));
    let mut cursor_x = outer_rect.left() + pad;
    for (i, &(label, val)) in options.iter().enumerate() {
        let w = seg_widths[i];
        let seg_rect = Rect::from_min_max(
            pos2(cursor_x, outer_rect.top() + pad),
            pos2(cursor_x + w, outer_rect.bottom() - pad),
        );
        cursor_x += w + gap;
        let resp = ui.interact(seg_rect, base_id.with(i), Sense::click());
        let active = *current == val;
        if ui.is_rect_visible(seg_rect) {
            let fill = if active {
                p.accent
            } else if resp.hovered() {
                p.bg_hover
            } else {
                Color32::TRANSPARENT
            };
            if fill != Color32::TRANSPARENT {
                ui.painter()
                    .rect_filled(seg_rect, CornerRadius::same(3), fill);
            }
            let text_col = if active { Color32::WHITE } else { p.text_secondary };
            ui.painter().text(
                seg_rect.center(),
                Align2::CENTER_CENTER,
                label,
                font.clone(),
                text_col,
            );
        }
        if resp.clicked() && !active {
            *current = val;
            changed = true;
        }
    }
    changed
}

/// Primary accent action button with crisp vector plus icon.
pub fn primary_button(ui: &mut Ui, p: &Palette, label: &str) -> Response {
    icon_action_button(ui, p, Some(ActionIcon::Plus), label, ButtonTone::Primary)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionIcon {
    Plus,
    Trash,
    Edit,
    Refresh,
    External,
    Export,
    Import,
    Capture,
    File,
    HideTray,
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    Primary,
    Secondary,
    Danger,
    Subtle,
}

fn paint_action_icon(painter: &egui::Painter, c: Pos2, icon: ActionIcon, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    match icon {
        ActionIcon::Plus => {
            painter.line_segment([pos2(c.x - 4.0, c.y), pos2(c.x + 4.0, c.y)], s);
            painter.line_segment([pos2(c.x, c.y - 4.0), pos2(c.x, c.y + 4.0)], s);
        }
        ActionIcon::Trash => {
            // Crisp trash can: lid + handle + body
            painter.line_segment([pos2(c.x - 4.5, c.y - 3.2), pos2(c.x + 4.5, c.y - 3.2)], s);
            painter.line_segment([pos2(c.x - 1.8, c.y - 5.0), pos2(c.x + 1.8, c.y - 5.0)], s);
            let body = Rect::from_min_max(pos2(c.x - 3.4, c.y - 2.6), pos2(c.x + 3.4, c.y + 4.8));
            painter.rect_stroke(body, CornerRadius::same(1), s, StrokeKind::Inside);
            painter.line_segment([pos2(c.x - 1.2, c.y - 0.6), pos2(c.x - 1.2, c.y + 2.8)], Stroke::new(1.2_f32, color));
            painter.line_segment([pos2(c.x + 1.2, c.y - 0.6), pos2(c.x + 1.2, c.y + 2.8)], Stroke::new(1.2_f32, color));
        }
        ActionIcon::Edit => {
            // Crisp diagonal pencil stroke + tip
            painter.line_segment([pos2(c.x - 3.8, c.y + 3.8), pos2(c.x + 3.6, c.y - 3.6)], Stroke::new(1.7_f32, color));
            painter.line_segment([pos2(c.x - 4.5, c.y + 4.5), pos2(c.x - 2.0, c.y + 4.2)], Stroke::new(1.2_f32, color));
            painter.line_segment([pos2(c.x + 1.6, c.y - 4.2), pos2(c.x + 4.2, c.y - 1.6)], Stroke::new(1.3_f32, color));
        }
        ActionIcon::Refresh => {
            // Crisp 270-degree circular arc + arrowhead
            let r = 4.3_f32;
            let mut pts = Vec::with_capacity(14);
            for i in 0..=12 {
                let ang = -0.35 + (i as f32 / 12.0) * 4.5;
                pts.push(pos2(c.x + r * ang.cos(), c.y + r * ang.sin()));
            }
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment([pos2(c.x + 4.2, c.y - 4.2), pos2(c.x + 4.2, c.y - 1.0)], s);
            painter.line_segment([pos2(c.x + 1.2, c.y - 1.4), pos2(c.x + 4.2, c.y - 1.0)], s);
        }
        ActionIcon::External => {
            // Crisp open-corner box + diagonal arrow out (no overlapping corner lines)
            let thin = Stroke::new(1.3_f32, color);
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x - 0.5, c.y - 3.6),
                    pos2(c.x - 4.4, c.y - 3.6),
                    pos2(c.x - 4.4, c.y + 4.4),
                    pos2(c.x + 3.6, c.y + 4.4),
                    pos2(c.x + 3.6, c.y + 0.5),
                ],
                thin,
            ));
            painter.line_segment([pos2(c.x - 0.6, c.y + 0.6), pos2(c.x + 4.4, c.y - 4.4)], thin);
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x + 1.4, c.y - 4.4),
                    pos2(c.x + 4.4, c.y - 4.4),
                    pos2(c.x + 4.4, c.y - 1.4),
                ],
                thin,
            ));
        }
        ActionIcon::Export => {
            // Crisp upload/export icon: upward arrow out of U-tray
            let st = Stroke::new(1.4_f32, color);
            painter.line_segment([pos2(c.x, c.y + 1.4), pos2(c.x, c.y - 4.6)], st);
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x - 2.9, c.y - 1.8),
                    pos2(c.x, c.y - 4.7),
                    pos2(c.x + 2.9, c.y - 1.8),
                ],
                st,
            ));
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x - 4.6, c.y + 1.4),
                    pos2(c.x - 4.6, c.y + 4.4),
                    pos2(c.x + 4.6, c.y + 4.4),
                    pos2(c.x + 4.6, c.y + 1.4),
                ],
                st,
            ));
        }
        ActionIcon::Import => {
            // Crisp download/import icon: downward arrow into U-tray
            let st = Stroke::new(1.4_f32, color);
            painter.line_segment([pos2(c.x, c.y - 4.6), pos2(c.x, c.y + 1.4)], st);
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x - 2.9, c.y - 1.3),
                    pos2(c.x, c.y + 1.6),
                    pos2(c.x + 2.9, c.y - 1.3),
                ],
                st,
            ));
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x - 4.6, c.y + 1.4),
                    pos2(c.x - 4.6, c.y + 4.4),
                    pos2(c.x + 4.6, c.y + 4.4),
                    pos2(c.x + 4.6, c.y + 1.4),
                ],
                st,
            ));
        }
        ActionIcon::Capture => {
            // Crisp screen-capture viewfinder: 4 corner brackets + center focus dot
            let st = Stroke::new(1.4_f32, color);
            let r = 4.6_f32;
            let arm = 2.4_f32;
            // Top-left
            painter.add(egui::Shape::line(
                vec![pos2(c.x - r, c.y - r + arm), pos2(c.x - r, c.y - r), pos2(c.x - r + arm, c.y - r)],
                st,
            ));
            // Top-right
            painter.add(egui::Shape::line(
                vec![pos2(c.x + r - arm, c.y - r), pos2(c.x + r, c.y - r), pos2(c.x + r, c.y - r + arm)],
                st,
            ));
            // Bottom-right
            painter.add(egui::Shape::line(
                vec![pos2(c.x + r, c.y + r - arm), pos2(c.x + r, c.y + r), pos2(c.x + r - arm, c.y + r)],
                st,
            ));
            // Bottom-left
            painter.add(egui::Shape::line(
                vec![pos2(c.x - r + arm, c.y + r), pos2(c.x - r, c.y + r), pos2(c.x - r, c.y + r - arm)],
                st,
            ));
            painter.circle_filled(c, 1.7, color);
        }
        ActionIcon::File => {
            // Crisp folded-corner document icon (for config.json)
            let pts = vec![
                pos2(c.x - 3.8, c.y - 5.0),
                pos2(c.x + 1.2, c.y - 5.0),
                pos2(c.x + 4.0, c.y - 2.2),
                pos2(c.x + 4.0, c.y + 5.0),
                pos2(c.x - 3.8, c.y + 5.0),
                pos2(c.x - 3.8, c.y - 5.0),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.3_f32, color)));
            // Folded corner crease
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x + 1.2, c.y - 5.0),
                    pos2(c.x + 1.2, c.y - 2.2),
                    pos2(c.x + 4.0, c.y - 2.2),
                ],
                Stroke::new(1.1_f32, color),
            ));
            // Two subtle text lines inside document
            let thin = Stroke::new(1.1_f32, color);
            painter.line_segment([pos2(c.x - 1.8, c.y + 0.4), pos2(c.x + 2.0, c.y + 0.4)], thin);
            painter.line_segment([pos2(c.x - 1.8, c.y + 2.7), pos2(c.x + 1.2, c.y + 2.7)], thin);
        }
        ActionIcon::HideTray => {
            // Downward arrow into tray bar
            painter.line_segment([pos2(c.x, c.y - 4.5), pos2(c.x, c.y + 1.5)], s);
            painter.line_segment([pos2(c.x - 3.0, c.y - 1.2), pos2(c.x, c.y + 1.8)], s);
            painter.line_segment([pos2(c.x + 3.0, c.y - 1.2), pos2(c.x, c.y + 1.8)], s);
            painter.line_segment([pos2(c.x - 4.5, c.y + 4.2), pos2(c.x + 4.5, c.y + 4.2)], s);
        }
        ActionIcon::Power => {
            // Classic power symbol (vertical stem + lower arc)
            painter.line_segment([pos2(c.x, c.y - 5.0), pos2(c.x, c.y - 0.5)], s);
            let r = 4.2_f32;
            let mut pts = Vec::with_capacity(14);
            for i in 0..=12 {
                let ang = -0.85 + (i as f32 / 12.0) * 4.85;
                pts.push(pos2(c.x + r * ang.cos(), c.y + 0.5 + r * ang.sin()));
            }
            painter.add(egui::Shape::line(pts, s));
        }
    }
}

/// Modern button with crisp vector icon (zero text-glyph icons).
pub fn icon_action_button(
    ui: &mut Ui,
    p: &Palette,
    icon: Option<ActionIcon>,
    label: &str,
    tone: ButtonTone,
) -> Response {
    icon_action_button_width(ui, p, icon, label, tone, None)
}

/// Modern button with optional fixed width (centers icon + label cleanly when fixed width is given).
pub fn icon_action_button_width(
    ui: &mut Ui,
    p: &Palette,
    icon: Option<ActionIcon>,
    label: &str,
    tone: ButtonTone,
    fixed_width: Option<f32>,
) -> Response {
    let text_col = match tone {
        ButtonTone::Primary => Color32::WHITE,
        ButtonTone::Secondary => p.text_primary,
        ButtonTone::Danger => p.vi_red,
        ButtonTone::Subtle => p.text_secondary,
    };
    let font = FontId::proportional(12.3);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, text_col);
    let icon_pad = if icon.is_some() { 18.0 } else { 0.0 };
    let h = if matches!(tone, ButtonTone::Subtle) { 24.0 } else { 29.0 };
    let min_w = if matches!(tone, ButtonTone::Subtle) { 52.0 } else { 88.0 };
    let content_w = icon_pad + galley.size().x;
    let w = fixed_width.unwrap_or_else(|| (12.0 + content_w + 12.0).max(min_w));
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());

    if ui.is_rect_visible(rect) {
        let (fill, stroke) = match tone {
            ButtonTone::Primary => {
                let (f, s) = if resp.hovered() {
                    (Color32::from_rgb(75, 88, 150), Color32::from_rgb(62, 74, 130))
                } else {
                    (p.accent, Color32::from_rgb(75, 88, 150))
                };
                (f, Stroke::new(1.0_f32, s))
            }
            ButtonTone::Secondary => {
                let f = if resp.hovered() { p.bg_hover } else { p.bg_input };
                let s = if resp.hovered() { p.accent } else { p.border };
                (f, Stroke::new(1.0_f32, s))
            }
            ButtonTone::Danger => {
                let (f, s) = if resp.hovered() {
                    (
                        Color32::from_rgba_premultiplied(116, 24, 28, 120),
                        p.vi_red,
                    )
                } else {
                    (p.vi_red_soft, Color32::from_rgb(240, 178, 182))
                };
                (f, Stroke::new(1.0_f32, s))
            }
            ButtonTone::Subtle => {
                let f = if resp.hovered() { p.bg_hover } else { Color32::TRANSPARENT };
                (f, Stroke::NONE)
            }
        };

        if matches!(
            tone,
            ButtonTone::Primary | ButtonTone::Secondary | ButtonTone::Danger
        ) {
            let (blur, alpha) = match tone {
                ButtonTone::Primary => (6, 28),
                ButtonTone::Danger => (4, 18),
                _ => (4, 14),
            };
            let btn_shadow = Shadow {
                offset: [0, 1],
                blur,
                spread: 0,
                color: Color32::from_black_alpha(alpha),
            };
            ui.painter()
                .add(btn_shadow.as_shape(rect, CornerRadius::same(4)));
        }
        ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
        if stroke != Stroke::NONE {
            ui.painter()
                .rect_stroke(rect, CornerRadius::same(4), stroke, StrokeKind::Inside);
        }

        let inner_clip = rect.shrink2(vec2(4.0, 1.0));
        let clipped = ui.painter().with_clip_rect(inner_clip);
        let start_x = (rect.center().x - content_w * 0.5).max(rect.left() + 8.0);
        let text_x = if let Some(ic) = icon {
            paint_action_icon(&clipped, pos2(start_x + 5.0, rect.center().y), ic, text_col);
            start_x + icon_pad
        } else {
            start_x
        };
        clipped.galley(
            pos2(text_x, rect.center().y - galley.size().y * 0.5),
            galley,
            Color32::TRANSPARENT,
        );
    }

    resp
}

/// Crisp vector live status dot with true-premultiplied feathered glow (zero neon halo over glass).
pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let c = rect.center();
        let premul = |a: u8| {
            let a_u32 = a as u32;
            Color32::from_rgba_premultiplied(
                ((color.r() as u32 * a_u32 + 127) / 255) as u8,
                ((color.g() as u32 * a_u32 + 127) / 255) as u8,
                ((color.b() as u32 * a_u32 + 127) / 255) as u8,
                a,
            )
        };
        // Two-step soft feathered halo (r,g,b <= a so it blends subtly on frosted glass)
        ui.painter().circle_filled(c, 5.4, premul(20));
        ui.painter().circle_filled(c, 4.2, premul(36));
        ui.painter().circle_filled(c, 3.1, color);
        // Subtle top-left specular gleam for jewel-like depth
        ui.painter().circle_filled(
            pos2(c.x - 0.85, c.y - 0.85),
            0.95,
            Color32::from_rgba_premultiplied(88, 88, 88, 92),
        );
    }
}

/// Crisp vector right arrow (`->`) for macro mappings.
pub fn vector_arrow_right(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16.0, 14.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let c = rect.center();
        let s = Stroke::new(1.4_f32, color);
        ui.painter().line_segment([pos2(c.x - 5.5, c.y), pos2(c.x + 5.0, c.y)], s);
        ui.painter().line_segment([pos2(c.x + 2.0, c.y - 3.0), pos2(c.x + 5.2, c.y)], s);
        ui.painter().line_segment([pos2(c.x + 2.0, c.y + 3.0), pos2(c.x + 5.2, c.y)], s);
    }
}

/// Small keyboard shortcut keycap pill (e.g., `Alt + Z`).
pub fn keycap_badge(ui: &mut Ui, p: &Palette, text: &str) {
    egui::Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .monospace()
                    .size(11.5)
                    .strong()
                    .color(p.text_primary),
            );
        });
}

/// Fixed-width keyboard shortcut keycap pill (centered monospace text for aligned shortcut tables).
pub fn keycap_badge_width(ui: &mut Ui, p: &Palette, text: &str, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(3), p.bg_input);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(3),
            Stroke::new(1.0_f32, p.border),
            StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::monospace(11.5),
            p.text_primary,
        );
    }
}

/// Custom frameless pure-white Light title bar (immune to Windows 10 ColorPrevalence / Dark Mode).
/// Returns `true` if the user clicked the Close (`×`) button (hide to tray).
pub fn custom_white_titlebar(
    ui: &mut Ui,
    ctx: &egui::Context,
    p: &Palette,
    title: &str,
    icon_tex: Option<&egui::TextureHandle>,
) -> bool {
    let mut close_clicked = false;
    let bar_h = 34.0;
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    let (full_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), bar_h), Sense::hover());
    let btn_w = 46.0;
    let right_controls_w = btn_w * 3.0;
    let drag_rect = Rect::from_min_max(
        full_rect.min,
        pos2((full_rect.right() - right_controls_w).max(full_rect.left()), full_rect.bottom()),
    );

    let close_rect = Rect::from_min_size(
        pos2(full_rect.right() - btn_w, full_rect.top()),
        vec2(btn_w, bar_h),
    );
    let close_resp = ui.interact(close_rect, ui.id().with("tb_close"), Sense::click());
    let close_hovered = close_resp.hovered();

    // Paint translucent frosted titlebar background (5px top corners when unmaximized) + bottom hairline divider.
    // When Close [×] is hovered, stop the light fill at `close_rect.left()` so zero white pixels
    // bleed behind the red anti-aliased 5px corner.
    let top_r = if is_maximized { 0 } else { 5 };
    let bg_rect = if close_hovered {
        Rect::from_min_max(full_rect.min, pos2(close_rect.left(), full_rect.bottom()))
    } else {
        full_rect
    };
    ui.painter().rect_filled(
        bg_rect,
        CornerRadius {
            nw: top_r,
            ne: if close_hovered { 0 } else { top_r },
            sw: 0,
            se: 0,
        },
        p.bg_titlebar,
    );
    ui.painter().line_segment(
        [
            pos2(full_rect.left(), full_rect.bottom() - 0.5),
            pos2(
                if close_hovered { close_rect.left() } else { full_rect.right() },
                full_rect.bottom() - 0.5,
            ),
        ],
        Stroke::new(1.0_f32, p.border),
    );

    // Drag & double-click maximize interaction on title strip
    let drag_resp = ui.interact(drag_rect, ui.id().with("titlebar_drag"), Sense::click_and_drag());
    if drag_resp.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if drag_resp.double_clicked_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
    }

    // Left branded mini app icon (18x18 from assets/icon.png) + crisp title text
    let icon_rect = Rect::from_center_size(
        pos2(full_rect.left() + 20.0, full_rect.center().y),
        vec2(18.0, 18.0),
    );
    if let Some(tex) = icon_tex {
        ui.painter().image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter().rect_filled(
            icon_rect,
            CornerRadius::same(3),
            Color32::from_rgb(28, 30, 34),
        );
        ui.painter().text(
            icon_rect.center(),
            Align2::CENTER_CENTER,
            "U",
            FontId::proportional(11.5),
            Color32::WHITE,
        );
    }
    ui.painter().text(
        pos2(icon_rect.right() + 9.0, full_rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.5),
        Color32::from_rgb(51, 65, 85),
    );

    // Right native-style caption buttons: Minimize (—), Maximize/Restore (□), Close (×)
    let min_rect = Rect::from_min_size(
        pos2(full_rect.right() - btn_w * 3.0, full_rect.top()),
        vec2(btn_w, bar_h),
    );
    let max_rect = Rect::from_min_size(
        pos2(full_rect.right() - btn_w * 2.0, full_rect.top()),
        vec2(btn_w, bar_h),
    );

    let min_resp = ui.interact(min_rect, ui.id().with("tb_min"), Sense::click());
    if min_resp.hovered() {
        ui.painter().rect_filled(min_rect, 0.0, p.bg_hover);
    }
    let mc = min_rect.center();
    ui.painter().line_segment(
        [pos2(mc.x - 5.0, mc.y), pos2(mc.x + 5.0, mc.y)],
        Stroke::new(1.2_f32, p.text_secondary),
    );
    if min_resp.clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    let max_resp = ui.interact(max_rect, ui.id().with("tb_max"), Sense::click());
    if max_resp.hovered() {
        ui.painter().rect_filled(max_rect, 0.0, p.bg_hover);
    }
    let xc = max_rect.center();
    let max_stroke = Stroke::new(1.15_f32, p.text_secondary);
    if is_maximized {
        let back = Rect::from_center_size(pos2(xc.x + 1.2, xc.y - 1.2), vec2(8.0, 8.0));
        let front = Rect::from_center_size(pos2(xc.x - 1.2, xc.y + 1.2), vec2(8.0, 8.0));
        ui.painter().rect_stroke(back, 0.0, max_stroke, StrokeKind::Inside);
        ui.painter().rect_filled(front, 0.0, if max_resp.hovered() { p.bg_hover } else { p.bg_titlebar });
        ui.painter().rect_stroke(front, 0.0, max_stroke, StrokeKind::Inside);
    } else {
        let sq = Rect::from_center_size(xc, vec2(9.5, 9.5));
        ui.painter().rect_stroke(sq, 0.0, max_stroke, StrokeKind::Inside);
    }
    if max_resp.clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
    }

    let close_fg = if close_hovered {
        Color32::WHITE
    } else {
        p.text_secondary
    };
    let close_painter = if close_hovered {
        // Paint hovered Close [×] into the same Foreground layer AFTER `ultikey_outer_border`
        // so the red 5px corner sits flush on top with zero gray border or pink fringe.
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("ultikey_outer_border"),
        ))
    } else {
        ui.painter().clone()
    };
    if close_hovered {
        close_painter.rect_filled(
            close_rect,
            CornerRadius {
                nw: 0,
                ne: top_r,
                sw: 0,
                se: 0,
            },
            Color32::from_rgb(232, 17, 35),
        );
    }
    let cc = close_rect.center();
    let cs = Stroke::new(1.25_f32, close_fg);
    close_painter.line_segment([pos2(cc.x - 4.8, cc.y - 4.8), pos2(cc.x + 4.8, cc.y + 4.8)], cs);
    close_painter.line_segment([pos2(cc.x + 4.8, cc.y - 4.8), pos2(cc.x - 4.8, cc.y + 4.8)], cs);
    if close_resp.clicked() {
        close_clicked = true;
    }

    close_clicked
}

/// Render the UltiKey sidebar brand icon directly from `assets/icon.png` (with vector fallback).
pub fn draw_brand_badge(
    ui: &mut Ui,
    _p: &Palette,
    size: f32,
    icon_tex: Option<&egui::TextureHandle>,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        if let Some(tex) = icon_tex {
            ui.painter().image(
                tex.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            return resp;
        }
        let cr = (size * 0.09).round() as u8;
        // Outer dark graphite body (borderless)
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(cr),
            Color32::from_rgb(44, 46, 50),
        );
        // Inner recessed obsidian keycap face
        let inset = (size * 0.10).max(1.5);
        let inner = rect.shrink(inset);
        let inner_cr = ((size - inset * 2.0) * 0.06).round() as u8;
        ui.painter().rect_filled(
            inner,
            CornerRadius::same(inner_cr),
            Color32::from_rgb(20, 22, 26),
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "U",
            FontId::proportional(size * 0.60),
            Color32::WHITE,
        );
    }
    resp
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavIcon {
    General,
    Macros,
    Apps,
    Tools,
    Logs,
}

fn paint_nav_icon(painter: &egui::Painter, center: Pos2, icon: NavIcon, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    match icon {
        NavIcon::General => {
            // Crisp 2x2 rounded grid (Dashboard / Settings icon)
            let gap = 2.0;
            let sz = 5.2;
            let ox = center.x - sz - gap * 0.5;
            let oy = center.y - sz - gap * 0.5;
            for (dx, dy) in [(0.0, 0.0), (sz + gap, 0.0), (0.0, sz + gap), (sz + gap, sz + gap)] {
                let r = Rect::from_min_size(pos2(ox + dx, oy + dy), vec2(sz, sz));
                painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Inside);
            }
        }
        NavIcon::Macros => {
            // Crisp text-shorthand expansion icon: geometric "A" + expansion lines
            painter.line_segment(
                [pos2(center.x - 6.0, center.y + 4.8), pos2(center.x - 2.6, center.y - 4.8)],
                stroke,
            );
            painter.line_segment(
                [pos2(center.x - 2.6, center.y - 4.8), pos2(center.x + 0.8, center.y + 4.8)],
                stroke,
            );
            painter.line_segment(
                [pos2(center.x - 4.8, center.y + 1.6), pos2(center.x - 0.4, center.y + 1.6)],
                Stroke::new(1.3_f32, color),
            );
            // Expansion lines on right
            painter.line_segment(
                [pos2(center.x + 2.2, center.y - 2.8), pos2(center.x + 6.4, center.y - 2.8)],
                Stroke::new(1.35_f32, color),
            );
            painter.line_segment(
                [pos2(center.x + 2.2, center.y + 0.4), pos2(center.x + 6.4, center.y + 0.4)],
                Stroke::new(1.35_f32, color),
            );
            painter.line_segment(
                [pos2(center.x + 2.2, center.y + 3.6), pos2(center.x + 5.0, center.y + 3.6)],
                Stroke::new(1.35_f32, color),
            );
        }
        NavIcon::Apps => {
            // Crisp desktop app window frame with titlebar divider
            let r = Rect::from_center_size(center, vec2(13.0, 11.0));
            painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment(
                [pos2(r.left() + 1.0, r.top() + 3.8), pos2(r.right() - 1.0, r.top() + 3.8)],
                stroke,
            );
        }
        NavIcon::Tools => {
            // Crisp 3-track slider / utility icon (zero text glyphs)
            for (dy, knob_dx) in [(-4.0_f32, -2.0_f32), (0.0, 2.5), (4.0, -1.0)] {
                painter.line_segment(
                    [pos2(center.x - 6.0, center.y + dy), pos2(center.x + 6.0, center.y + dy)],
                    Stroke::new(1.3_f32, color),
                );
                painter.circle_filled(pos2(center.x + knob_dx, center.y + dy), 2.1, color);
            }
        }
        NavIcon::Logs => {
            // Crisp terminal / log lines inside frame
            let r = Rect::from_center_size(center, vec2(12.0, 13.0));
            painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Inside);
            for dy in [-2.6, 0.2, 3.0] {
                let right = if dy > 2.0 { r.right() - 4.2 } else { r.right() - 2.6 };
                painter.line_segment(
                    [pos2(r.left() + 2.6, center.y + dy), pos2(right, center.y + dy)],
                    Stroke::new(1.3_f32, color),
                );
            }
        }
    }
}

/// Page header with single-line inline vector icon beside the title, and full-width subtitle below.
pub fn page_header(ui: &mut Ui, p: &Palette, icon: NavIcon, title: &str, subtitle: &str) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (ic_rect, _) = ui.allocate_exact_size(vec2(18.0, 22.0), Sense::hover());
            if ui.is_rect_visible(ic_rect) {
                paint_nav_icon(ui.painter(), pos2(ic_rect.center().x, ic_rect.center().y + 1.0), icon, p.accent);
            }
            ui.label(
                RichText::new(title)
                    .size(20.0)
                    .strong()
                    .color(p.text_primary),
            );
        });
        if !subtitle.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(subtitle).size(12.2).color(p.text_secondary),
                )
                .wrap(),
            );
        }
    });
}

/// Sidebar navigation pill item with crisp vector icon (zero missing font glyphs).
pub fn nav_item(ui: &mut Ui, p: &Palette, icon: NavIcon, label: &str, active: bool) -> Response {
    let desired = vec2(ui.available_width(), 36.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        if active {
            let nav_shadow = Shadow {
                offset: [0, 1],
                blur: 6,
                spread: 0,
                color: Color32::from_black_alpha(16),
            };
            ui.painter()
                .add(nav_shadow.as_shape(rect, CornerRadius::same(4)));
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(4),
                p.accent_soft,
            );
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, p.accent),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(4), p.bg_hover);
        }

        if active {
            let bar = Rect::from_min_size(
                pos2(rect.left() + 2.0, rect.top() + 8.0),
                vec2(3.0, rect.height() - 16.0),
            );
            ui.painter().rect_filled(bar, CornerRadius::same(2), p.accent);
        }

        let col = if active { p.text_primary } else { p.text_secondary };
        let icon_col = if active { p.accent } else { p.text_muted };
        paint_nav_icon(ui.painter(), pos2(rect.left() + 20.0, rect.center().y), icon, icon_col);
        ui.painter().text(
            pos2(rect.left() + 38.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.5),
            col,
        );
    }

    resp
}

/// Crisp selectable pill chip with vector checkmark (active) or plus sign (inactive).
pub fn app_preset_chip(ui: &mut Ui, p: &Palette, label: &str, active: bool) -> Response {
    app_preset_chip_width(ui, p, label, active, None)
}

/// Fixed-width selectable pill chip for aligned equal-column preset grids.
/// Automatically scales text slightly and clips strictly inside inner padding so text never overflows borders.
pub fn app_preset_chip_width(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    active: bool,
    fixed_width: Option<f32>,
) -> Response {
    let text_col = if active { p.text_primary } else { p.text_secondary };
    let mut text_galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(12.2), text_col);
    let w = fixed_width.unwrap_or_else(|| 26.0 + text_galley.size().x + 12.0);
    let max_text_w = (w - 32.0).max(20.0);
    if text_galley.size().x > max_text_w {
        text_galley = ui
            .painter()
            .layout_no_wrap(label.to_string(), FontId::proportional(11.0), text_col);
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 29.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let fill = if active {
            p.accent_soft
        } else if resp.hovered() {
            p.bg_hover
        } else {
            p.bg_input
        };
        let stroke_col = if active || resp.hovered() { p.accent } else { p.border };
        let chip_shadow = Shadow {
            offset: [0, 1],
            blur: if active { 5 } else { 3 },
            spread: 0,
            color: Color32::from_black_alpha(if active { 18 } else { 10 }),
        };
        ui.painter()
            .add(chip_shadow.as_shape(rect, CornerRadius::same(4)));
        ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, stroke_col),
            StrokeKind::Inside,
        );

        let cx = rect.left() + 13.0;
        let cy = rect.center().y;
        if active {
            // Crisp vector checkmark
            let ck = Stroke::new(1.7_f32, p.accent);
            ui.painter().line_segment([pos2(cx - 3.5, cy), pos2(cx - 1.0, cy + 2.8)], ck);
            ui.painter().line_segment([pos2(cx - 1.0, cy + 2.8), pos2(cx + 4.0, cy - 3.0)], ck);
        } else {
            // Crisp vector plus
            let pl = Stroke::new(1.4_f32, p.text_muted);
            ui.painter().line_segment([pos2(cx - 3.5, cy), pos2(cx + 3.5, cy)], pl);
            ui.painter().line_segment([pos2(cx, cy - 3.5), pos2(cx, cy + 3.5)], pl);
        }

        let text_clip = Rect::from_min_max(
            pos2(rect.left() + 24.0, rect.top() + 2.0),
            pos2(rect.right() - 6.0, rect.bottom() - 2.0),
        );
        ui.painter().with_clip_rect(text_clip).galley(
            pos2(rect.left() + 24.0, rect.center().y - text_galley.size().y * 0.5),
            text_galley,
            Color32::TRANSPARENT,
        );
    }

    resp
}
