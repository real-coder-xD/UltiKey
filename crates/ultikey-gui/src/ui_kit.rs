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
            accent: Color32::from_rgb(58, 62, 70),
            accent_soft: Color32::from_rgba_premultiplied(32, 36, 44, 42),
            vi_red: Color32::from_rgb(214, 34, 40),
            vi_red_soft: Color32::from_rgba_premultiplied(88, 22, 26, 90),
            en_blue: Color32::from_rgb(72, 76, 86),
            ok_green: Color32::from_rgb(22, 163, 74),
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

/// Horizontal setting row: title + subtitle on left, interactive control right-aligned.
pub fn setting_row(
    ui: &mut Ui,
    p: &Palette,
    title: &str,
    subtitle: &str,
    right_widget: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(13.5).strong().color(p.text_primary));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(11.5).color(p.text_muted));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            right_widget(ui);
        });
    });
}

/// Segmented pill control (e.g., Telex | VNI or Kiểu mới | Kiểu cũ).
pub fn segmented_control<T: PartialEq + Copy>(
    ui: &mut Ui,
    p: &Palette,
    current: &mut T,
    options: &[(&str, T)],
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for &(label, val) in options {
                    let active = *current == val;
                    let fill = if active { p.accent } else { Color32::TRANSPARENT };
                    let text_col = if active { Color32::WHITE } else { p.text_secondary };
                    let btn = egui::Button::new(RichText::new(label).size(12.5).strong().color(text_col))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(3))
                        .min_size(vec2(48.0, 26.0));
                    if ui.add(btn).clicked() && !active {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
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
            // Box + diagonal arrow out
            let box_r = Rect::from_min_max(pos2(c.x - 4.5, c.y - 2.0), pos2(c.x + 2.0, c.y + 4.5));
            painter.rect_stroke(box_r, CornerRadius::same(1), s, StrokeKind::Inside);
            painter.line_segment([pos2(c.x - 0.5, c.y + 0.5), pos2(c.x + 4.5, c.y - 4.5)], s);
            painter.line_segment([pos2(c.x + 1.5, c.y - 4.5), pos2(c.x + 4.5, c.y - 4.5)], s);
            painter.line_segment([pos2(c.x + 4.5, c.y - 4.5), pos2(c.x + 4.5, c.y - 1.5)], s);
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
    let w = (12.0 + icon_pad + galley.size().x + 12.0).max(52.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());

    if ui.is_rect_visible(rect) {
        let (fill, stroke) = match tone {
            ButtonTone::Primary => {
                let f = if resp.hovered() {
                    Color32::from_rgb(46, 49, 54)
                } else {
                    p.accent
                };
                (f, Stroke::NONE)
            }
            ButtonTone::Secondary => {
                let f = if resp.hovered() { p.bg_hover } else { p.bg_input };
                let s = if resp.hovered() { p.accent } else { p.border };
                (f, Stroke::new(1.0_f32, s))
            }
            ButtonTone::Danger => {
                let f = if resp.hovered() {
                    Color32::from_rgba_premultiplied(116, 24, 28, 120)
                } else {
                    p.vi_red_soft
                };
                (f, Stroke::NONE)
            }
            ButtonTone::Subtle => {
                let f = if resp.hovered() { p.bg_hover } else { Color32::TRANSPARENT };
                (f, Stroke::NONE)
            }
        };

        if matches!(tone, ButtonTone::Primary | ButtonTone::Secondary) {
            let btn_shadow = Shadow {
                offset: [0, 1],
                blur: if matches!(tone, ButtonTone::Primary) { 6 } else { 4 },
                spread: 0,
                color: Color32::from_black_alpha(if matches!(tone, ButtonTone::Primary) { 28 } else { 14 }),
            };
            ui.painter()
                .add(btn_shadow.as_shape(rect, CornerRadius::same(4)));
        }
        ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
        if stroke != Stroke::NONE {
            ui.painter()
                .rect_stroke(rect, CornerRadius::same(4), stroke, StrokeKind::Inside);
        }

        let mut text_x = rect.left() + 12.0;
        if let Some(ic) = icon {
            paint_action_icon(ui.painter(), pos2(rect.left() + 16.0, rect.center().y), ic, text_col);
            text_x = rect.left() + 28.0;
        }
        ui.painter().galley(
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

/// Custom frameless pure-white Light title bar (immune to Windows 10 ColorPrevalence / Dark Mode).
/// Returns `true` if the user clicked the Close (`×`) button (hide to tray).
pub fn custom_white_titlebar(ui: &mut Ui, ctx: &egui::Context, p: &Palette, title: &str) -> bool {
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

    // Paint translucent frosted titlebar background + bottom hairline divider
    ui.painter().rect_filled(full_rect, 0.0, p.bg_titlebar);
    ui.painter().line_segment(
        [
            pos2(full_rect.left(), full_rect.bottom() - 0.5),
            pos2(full_rect.right(), full_rect.bottom() - 0.5),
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

    // Left branded mini "U" icon (18x18, borderless monochrome charcoal/white) + crisp title text
    let icon_rect = Rect::from_center_size(
        pos2(full_rect.left() + 20.0, full_rect.center().y),
        vec2(18.0, 18.0),
    );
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
    let close_rect = Rect::from_min_size(
        pos2(full_rect.right() - btn_w, full_rect.top()),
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
        ui.painter().rect_filled(front, 0.0, if max_resp.hovered() { p.bg_hover } else { Color32::WHITE });
        ui.painter().rect_stroke(front, 0.0, max_stroke, StrokeKind::Inside);
    } else {
        let sq = Rect::from_center_size(xc, vec2(9.5, 9.5));
        ui.painter().rect_stroke(sq, 0.0, max_stroke, StrokeKind::Inside);
    }
    if max_resp.clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
    }

    let close_resp = ui.interact(close_rect, ui.id().with("tb_close"), Sense::click());
    let close_bg = if close_resp.hovered() {
        Color32::from_rgb(232, 17, 35)
    } else {
        Color32::TRANSPARENT
    };
    let close_fg = if close_resp.hovered() {
        Color32::WHITE
    } else {
        p.text_secondary
    };
    if close_bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(close_rect, 0.0, close_bg);
    }
    let cc = close_rect.center();
    let cs = Stroke::new(1.25_f32, close_fg);
    ui.painter().line_segment([pos2(cc.x - 4.8, cc.y - 4.8), pos2(cc.x + 4.8, cc.y + 4.8)], cs);
    ui.painter().line_segment([pos2(cc.x + 4.8, cc.y - 4.8), pos2(cc.x - 4.8, cc.y + 4.8)], cs);
    if close_resp.clicked() {
        close_clicked = true;
    }

    close_clicked
}

/// Custom painted borderless monochrome UltiKey "U" keycap mark (black/gray/white).
pub fn draw_brand_badge(ui: &mut Ui, _p: &Palette, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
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
                Color32::from_rgba_premultiplied(104, 104, 104, 104),
            );
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, p.border),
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
    let font = FontId::proportional(12.2);
    let text_galley = ui.painter().layout_no_wrap(
        label.to_string(),
        font,
        if active { p.text_primary } else { p.text_secondary },
    );
    let w = 26.0 + text_galley.size().x + 12.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let fill = if active {
            p.accent_soft
        } else if resp.hovered() {
            p.bg_hover
        } else {
            p.bg_input
        };
        let stroke_col = if active || resp.hovered() { p.accent } else { p.border };
        if active {
            let chip_shadow = Shadow {
                offset: [0, 1],
                blur: 5,
                spread: 0,
                color: Color32::from_black_alpha(16),
            };
            ui.painter()
                .add(chip_shadow.as_shape(rect, CornerRadius::same(4)));
        }
        ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, stroke_col),
            StrokeKind::Inside,
        );

        let cx = rect.left() + 14.0;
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

        ui.painter().galley(
            pos2(rect.left() + 25.0, rect.center().y - text_galley.size().y * 0.5),
            text_galley,
            Color32::TRANSPARENT,
        );
    }

    resp
}
