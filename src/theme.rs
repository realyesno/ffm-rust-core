use crate::model::{FlagKind, ThemeId};
use eframe::egui::{self, Color32, Margin, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

#[derive(Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub info: Color32,
}

impl Palette {
    pub fn for_theme(theme: ThemeId) -> Self {
        match theme {
            ThemeId::Emerald => Self {
                is_dark: true,
                bg: Color32::from_rgb(12, 16, 20),
                sidebar: Color32::from_rgb(16, 21, 26),
                surface: Color32::from_rgb(22, 28, 35),
                surface_alt: Color32::from_rgb(30, 38, 47),
                border: Color32::from_rgb(41, 52, 64),
                text: Color32::from_rgb(233, 238, 243),
                muted: Color32::from_rgb(138, 152, 166),
                accent: Color32::from_rgb(0, 212, 170),
                accent_text: Color32::from_rgb(8, 24, 20),
                accent_soft: Color32::from_rgb(18, 52, 48),
                danger: Color32::from_rgb(239, 108, 118),
                warn: Color32::from_rgb(245, 190, 92),
                info: Color32::from_rgb(98, 178, 245),
            },
            ThemeId::Midnight => Self {
                is_dark: true,
                bg: Color32::from_rgb(11, 15, 25),
                sidebar: Color32::from_rgb(15, 21, 35),
                surface: Color32::from_rgb(22, 30, 48),
                surface_alt: Color32::from_rgb(30, 41, 65),
                border: Color32::from_rgb(44, 59, 89),
                text: Color32::from_rgb(232, 238, 248),
                muted: Color32::from_rgb(138, 155, 185),
                accent: Color32::from_rgb(96, 165, 250),
                accent_text: Color32::from_rgb(10, 18, 36),
                accent_soft: Color32::from_rgb(24, 46, 79),
                danger: Color32::from_rgb(248, 113, 113),
                warn: Color32::from_rgb(251, 191, 36),
                info: Color32::from_rgb(56, 189, 248),
            },
            ThemeId::Obsidian => Self {
                is_dark: true,
                bg: Color32::from_rgb(10, 10, 12),
                sidebar: Color32::from_rgb(16, 16, 19),
                surface: Color32::from_rgb(23, 23, 27),
                surface_alt: Color32::from_rgb(33, 33, 39),
                border: Color32::from_rgb(50, 50, 58),
                text: Color32::from_rgb(242, 242, 245),
                muted: Color32::from_rgb(150, 150, 160),
                accent: Color32::from_rgb(228, 228, 235),
                accent_text: Color32::from_rgb(14, 14, 18),
                accent_soft: Color32::from_rgb(44, 44, 52),
                danger: Color32::from_rgb(235, 105, 105),
                warn: Color32::from_rgb(235, 195, 105),
                info: Color32::from_rgb(135, 185, 240),
            },
            ThemeId::WhiteMatrix => Self {
                is_dark: false,
                bg: Color32::from_rgb(244, 247, 246),
                sidebar: Color32::from_rgb(234, 240, 238),
                surface: Color32::from_rgb(255, 255, 255),
                surface_alt: Color32::from_rgb(238, 243, 241),
                border: Color32::from_rgb(208, 220, 215),
                text: Color32::from_rgb(20, 32, 28),
                muted: Color32::from_rgb(92, 112, 104),
                accent: Color32::from_rgb(12, 158, 118),
                accent_text: Color32::from_rgb(255, 255, 255),
                accent_soft: Color32::from_rgb(217, 245, 235),
                danger: Color32::from_rgb(205, 58, 70),
                warn: Color32::from_rgb(194, 128, 12),
                info: Color32::from_rgb(32, 116, 200),
            },
            ThemeId::RosePine => Self {
                is_dark: true,
                bg: Color32::from_rgb(25, 23, 36),
                sidebar: Color32::from_rgb(31, 29, 46),
                surface: Color32::from_rgb(38, 35, 58),
                surface_alt: Color32::from_rgb(50, 46, 74),
                border: Color32::from_rgb(68, 63, 98),
                text: Color32::from_rgb(224, 222, 244),
                muted: Color32::from_rgb(144, 140, 170),
                accent: Color32::from_rgb(235, 188, 186),
                accent_text: Color32::from_rgb(25, 23, 36),
                accent_soft: Color32::from_rgb(64, 48, 62),
                danger: Color32::from_rgb(235, 111, 146),
                warn: Color32::from_rgb(246, 193, 119),
                info: Color32::from_rgb(156, 207, 216),
            },
        }
    }

    pub fn kind_color(self, kind: FlagKind) -> Color32 {
        match kind {
            FlagKind::Bool => self.accent,
            FlagKind::Int => self.info,
            FlagKind::Float => self.warn,
            FlagKind::String => {
                if self.is_dark {
                    Color32::from_rgb(196, 160, 245)
                } else {
                    Color32::from_rgb(120, 72, 190)
                }
            }
        }
    }
}

pub fn apply_style(ctx: &egui::Context, p: Palette) {
    let mut style = (*ctx.style()).clone();
    style.visuals = if p.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    style.spacing.item_spacing = Vec2::new(8.0, 7.0);
    style.spacing.button_padding = Vec2::new(11.0, 6.0);
    style.spacing.window_margin = Margin::same(12.0);
    style.spacing.interact_size = Vec2::new(36.0, 28.0);

    style.visuals.panel_fill = p.bg;
    style.visuals.window_fill = p.surface;
    style.visuals.extreme_bg_color = if p.is_dark {
        Color32::from_rgb(
            p.bg.r().saturating_sub(4),
            p.bg.g().saturating_sub(4),
            p.bg.b().saturating_sub(4),
        )
    } else {
        Color32::from_rgb(252, 253, 253)
    };
    style.visuals.faint_bg_color = p.surface_alt;
    style.visuals.override_text_color = Some(p.text);
    style.visuals.window_rounding = Rounding::same(10.0);
    style.visuals.window_stroke = Stroke::new(1.0, p.border);
    style.visuals.menu_rounding = Rounding::same(8.0);

    style.visuals.widgets.noninteractive.bg_fill = p.surface;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    style.visuals.widgets.noninteractive.rounding = Rounding::same(7.0);

    style.visuals.widgets.inactive.bg_fill = p.surface_alt;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    style.visuals.widgets.inactive.rounding = Rounding::same(7.0);

    style.visuals.widgets.hovered.bg_fill = p.accent_soft;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    style.visuals.widgets.hovered.rounding = Rounding::same(7.0);

    style.visuals.widgets.active.bg_fill = p.accent;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.5, p.accent_text);
    style.visuals.widgets.active.rounding = Rounding::same(7.0);

    style.visuals.selection.bg_fill = p.accent_soft;
    style.visuals.selection.stroke = Stroke::new(1.0, p.accent);

    ctx.set_style(style);
}

pub fn card_frame(p: Palette) -> egui::Frame {
    egui::Frame::none()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(14.0))
}

pub fn accent_button(label: &str, p: Palette) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(p.accent_text).strong())
        .fill(p.accent)
        .stroke(Stroke::new(1.0, p.accent))
        .rounding(Rounding::same(7.0))
}

pub fn ghost_button(label: &str, p: Palette) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(p.text))
        .fill(p.surface_alt)
        .stroke(Stroke::new(1.0, p.border))
        .rounding(Rounding::same(7.0))
}

pub fn danger_button(label: &str, p: Palette) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(p.danger))
        .fill(p.surface_alt)
        .stroke(Stroke::new(1.0, p.border))
        .rounding(Rounding::same(7.0))
}

pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, p: Palette) -> egui::Response {
    let desired = Vec2::new(34.0, 19.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool(response.id, *on);
        let bg = if *on { p.accent } else { p.surface_alt };
        let border = if response.hovered() {
            p.accent
        } else if *on {
            p.accent
        } else {
            p.border
        };
        let radius = rect.height() * 0.5;
        ui.painter().rect_filled(rect, Rounding::same(radius), bg);
        ui.painter()
            .rect_stroke(rect, Rounding::same(radius), Stroke::new(1.0, border));
        let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let knob_color = if *on { p.accent_text } else { p.muted };
        ui.painter()
            .circle_filled(Pos2::new(circle_x, rect.center().y), radius - 3.2, knob_color);
    }
    response
}

pub fn kind_badge(ui: &mut egui::Ui, kind: FlagKind, p: Palette) {
    let color = p.kind_color(kind);
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32);
    egui::Frame::none()
        .fill(bg)
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 90),
        ))
        .rounding(Rounding::same(5.0))
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(kind.label()).size(9.5).strong().color(color));
        });
}

#[derive(Clone, Copy)]
pub enum NavIcon {
    Flags,
    Search,
    Presets,
    Paste,
    History,
    Settings,
}

pub fn draw_nav_icon(painter: &egui::Painter, rect: Rect, icon: NavIcon, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.6, color);
    match icon {
        NavIcon::Flags => {
            let x = c.x - 4.0;
            painter.line_segment([Pos2::new(x, c.y + 6.5), Pos2::new(x, c.y - 6.0)], s);
            let pts = vec![
                Pos2::new(x, c.y - 5.5),
                Pos2::new(x + 9.0, c.y - 2.5),
                Pos2::new(x, c.y + 1.0),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        NavIcon::Search => {
            let cc = Pos2::new(c.x - 1.5, c.y - 1.5);
            painter.circle_stroke(cc, 4.6, s);
            painter.line_segment([Pos2::new(cc.x + 3.4, cc.y + 3.4), Pos2::new(c.x + 5.8, c.y + 5.8)], s);
        }
        NavIcon::Presets => {
            let r1 = Rect::from_center_size(Pos2::new(c.x, c.y - 3.5), Vec2::new(11.0, 3.2));
            let r2 = Rect::from_center_size(Pos2::new(c.x, c.y + 0.8), Vec2::new(11.0, 3.2));
            let r3 = Rect::from_center_size(Pos2::new(c.x, c.y + 5.1), Vec2::new(11.0, 3.2));
            painter.rect_stroke(r1, Rounding::same(1.0), s);
            painter.rect_stroke(r2, Rounding::same(1.0), s);
            painter.rect_stroke(r3, Rounding::same(1.0), s);
        }
        NavIcon::Paste => {
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + 1.0), Vec2::new(10.0, 11.0));
            painter.rect_stroke(body, Rounding::same(1.5), s);
            let clip = Rect::from_center_size(Pos2::new(c.x, c.y - 4.8), Vec2::new(5.4, 3.0));
            painter.rect_filled(clip, Rounding::same(1.0), color);
            painter.line_segment([Pos2::new(c.x - 2.8, c.y + 0.8), Pos2::new(c.x + 2.8, c.y + 0.8)], s);
            painter.line_segment([Pos2::new(c.x - 2.8, c.y + 3.8), Pos2::new(c.x + 1.6, c.y + 3.8)], s);
        }
        NavIcon::History => {
            painter.circle_stroke(c, 5.8, s);
            painter.line_segment([c, Pos2::new(c.x, c.y - 3.5)], s);
            painter.line_segment([c, Pos2::new(c.x + 3.0, c.y + 1.2)], s);
        }
        NavIcon::Settings => {
            painter.circle_stroke(c, 3.3, s);
            for i in 0..6 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_3;
                let p1 = Pos2::new(c.x + angle.cos() * 4.2, c.y + angle.sin() * 4.2);
                let p2 = Pos2::new(c.x + angle.cos() * 6.4, c.y + angle.sin() * 6.4);
                painter.line_segment([p1, p2], s);
            }
        }
    }
}

pub fn nav_button(
    ui: &mut egui::Ui,
    icon: NavIcon,
    label: &str,
    badge: Option<String>,
    selected: bool,
    p: Palette,
) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 36.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if selected {
            p.accent_soft
        } else if response.hovered() {
            p.surface_alt
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
        if selected {
            let bar = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.top() + 8.0),
                Pos2::new(rect.left() + 4.0, rect.bottom() - 8.0),
            );
            ui.painter().rect_filled(bar, Rounding::same(2.0), p.accent);
        }
        let icon_color = if selected { p.accent } else { p.muted };
        let icon_rect = Rect::from_center_size(Pos2::new(rect.left() + 20.0, rect.center().y), Vec2::splat(16.0));
        draw_nav_icon(ui.painter(), icon_rect, icon, icon_color);

        let text_color = if selected { p.text } else { p.muted };
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(13.0),
            text_color,
        );
        ui.painter().galley(
            Pos2::new(rect.left() + 36.0, rect.center().y - galley.size().y * 0.5),
            galley,
            text_color,
        );

        if let Some(b) = badge {
            let b_galley = ui.painter().layout_no_wrap(
                b,
                egui::FontId::proportional(10.0),
                if selected { p.accent } else { p.muted },
            );
            let bw = (b_galley.size().x + 10.0).max(20.0);
            let b_rect = Rect::from_center_size(
                Pos2::new(rect.right() - 8.0 - bw * 0.5, rect.center().y),
                Vec2::new(bw, 17.0),
            );
            ui.painter().rect_filled(
                b_rect,
                Rounding::same(5.0),
                if selected { p.surface } else { p.surface_alt },
            );
            ui.painter().galley(
                Pos2::new(
                    b_rect.center().x - b_galley.size().x * 0.5,
                    b_rect.center().y - b_galley.size().y * 0.5,
                ),
                b_galley,
                if selected { p.accent } else { p.muted },
            );
        }
    }
    response
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str, p: Palette) {
    ui.label(egui::RichText::new(title).size(22.0).strong().color(p.text));
    ui.add_space(2.0);
    ui.label(egui::RichText::new(subtitle).size(12.5).color(p.muted));
    ui.add_space(12.0);
}
