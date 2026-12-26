use std::f32::consts::{PI, TAU};

use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Painter, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use egui::text::{LayoutJob, TextWrapping};
use keyseal_core::qr::QrMatrix;

use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Key,
    Passkey,
    Globe,
    Note,
    Clock,
    Lock,
    Star,
    Search,
    Copy,
    Eye,
    EyeOff,
    Trash,
    Edit,
    Shield,
    Check,
    Warning,
    Close,
    ChevronRight,
}

#[derive(Debug, Clone, Copy)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Soft,
    Danger,
}

pub fn button(ui: &mut Ui, text: &str, p: &Palette, kind: ButtonKind) -> Response {
    button_with(ui, text, p, kind, None, 34.0)
}

pub fn button_full(
    ui: &mut Ui,
    text: &str,
    p: &Palette,
    kind: ButtonKind,
    height: f32,
) -> Response {
    let width = ui.available_width();
    button_with(ui, text, p, kind, Some(width), height)
}

pub fn button_with(
    ui: &mut Ui,
    text: &str,
    p: &Palette,
    kind: ButtonKind,
    width: Option<f32>,
    height: f32,
) -> Response {
    let (base, hover, active, stroke, text_color) = match kind {
        ButtonKind::Primary => (
            p.accent,
            p.accent_hover,
            p.accent_hover,
            Stroke::NONE,
            p.on_accent,
        ),
        ButtonKind::Secondary => (
            p.card,
            p.card_alt,
            p.card_alt,
            Stroke::new(1.0, p.border),
            p.text,
        ),
        ButtonKind::Ghost => (
            Color32::TRANSPARENT,
            p.hover,
            p.hover,
            Stroke::NONE,
            p.text_secondary,
        ),
        ButtonKind::Soft => (
            p.accent_soft,
            p.accent_soft,
            p.accent_soft,
            Stroke::NONE,
            p.accent,
        ),
        ButtonKind::Danger => (
            p.danger,
            p.danger_hover,
            p.danger_hover,
            Stroke::NONE,
            Color32::WHITE,
        ),
    };
    let width = width.unwrap_or(0.0);
    let response = ui
        .scope(|ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.weak_bg_fill = base;
            widgets.inactive.bg_fill = base;
            widgets.inactive.bg_stroke = stroke;
            widgets.inactive.fg_stroke = Stroke::new(1.0, text_color);
            widgets.hovered.weak_bg_fill = hover;
            widgets.hovered.bg_fill = hover;
            widgets.hovered.bg_stroke = stroke;
            widgets.hovered.fg_stroke = Stroke::new(1.0, text_color);
            widgets.active.weak_bg_fill = active;
            widgets.active.bg_fill = active;
            widgets.active.bg_stroke = stroke;
            widgets.active.fg_stroke = Stroke::new(1.0, text_color);
            ui.add(
                egui::Button::new(RichText::new(text).size(13.5).color(text_color))
                    .min_size(Vec2::new(width, height))
                    .corner_radius(9.0),
            )
        })
        .inner;
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, p: &Palette) -> Response {
    icon_button_tinted(ui, icon, tooltip, p.text_secondary, false, p)
}

pub fn icon_button_tinted(
    ui: &mut Ui,
    icon: Icon,
    tooltip: &str,
    color: Color32,
    filled: bool,
    p: &Palette,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(8), p.hover);
    }
    paint_icon(painter, rect.center(), 16.0, icon, color, filled);
    response.on_hover_text(tooltip)
}

pub fn link_button(ui: &mut Ui, text: &str, p: &Palette) -> Response {
    let response = ui.add(
        egui::Button::new(RichText::new(text).size(12.5).color(p.accent))
            .frame(false)
            .corner_radius(6.0),
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn text_field(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    password: bool,
    p: &Palette,
) -> Response {
    let width = ui.available_width();
    text_field_width(ui, value, hint, password, p, width)
}

pub fn text_field_width(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    password: bool,
    p: &Palette,
    width: f32,
) -> Response {
    let width = width.max(60.0);
    let frame = Frame::new()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(12, 7));
    frame
        .show(ui, |ui| {
            ui.set_width((width - 24.0).max(24.0));
            ui.add(
                TextEdit::singleline(value)
                    .hint_text(RichText::new(hint).color(p.text_tertiary))
                    .password(password)
                    .frame(Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .text_color(p.text),
            )
        })
        .inner
}

pub fn text_area(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    rows: usize,
    p: &Palette,
) -> Response {
    let width = ui.available_width();
    let frame = Frame::new()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(12, 8));
    frame
        .show(ui, |ui| {
            ui.set_width((width - 24.0).max(24.0));
            ui.add(
                TextEdit::multiline(value)
                    .hint_text(RichText::new(hint).color(p.text_tertiary))
                    .desired_rows(rows)
                    .frame(Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .text_color(p.text),
            )
        })
        .inner
}

pub fn search_field(ui: &mut Ui, value: &mut String, p: &Palette) -> Response {
    let width = ui.available_width();
    let frame = Frame::new()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(10, 6));
    frame
        .show(ui, |ui| {
            ui.set_width((width - 20.0).max(24.0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                paint_icon(
                    ui.painter(),
                    rect.center(),
                    15.0,
                    Icon::Search,
                    p.text_tertiary,
                    false,
                );
                ui.add(
                    TextEdit::singleline(value)
                        .hint_text(RichText::new(crate::i18n::tr("搜索")).color(p.text_tertiary))
                        .frame(Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .text_color(p.text),
                )
            })
            .inner
        })
        .inner
}

pub fn toggle(ui: &mut Ui, value: &mut bool, p: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::click());
    let mut response = response.on_hover_cursor(CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool(response.id.with("switch"), *value);
    let fill = mix(p.text_tertiary, p.success, t);
    ui.painter().rect_filled(rect, CornerRadius::same(12), fill);
    let cx = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    ui.painter()
        .circle_filled(egui::pos2(cx, rect.center().y), 9.0, Color32::WHITE);
    response
}

pub fn card_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(14.0)
        .inner_margin(Margin::same(16))
}

pub fn modal_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(18.0)
        .inner_margin(Margin::same(24))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 32,
            spread: 0,
            color: p.shadow,
        })
}

pub fn error_banner(ui: &mut Ui, message: &str, p: &Palette) {
    Frame::new()
        .fill(p.danger_soft)
        .corner_radius(9.0)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 20.0).max(20.0));
            ui.label(
                RichText::new(crate::i18n::tr_owned(message.to_string()))
                    .size(12.5)
                    .color(p.danger),
            );
        });
}

pub fn info_banner(ui: &mut Ui, message: &str, p: &Palette) {
    Frame::new()
        .fill(p.accent_soft)
        .corner_radius(9.0)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 20.0).max(20.0));
            ui.label(RichText::new(message).size(12.5).color(p.accent));
        });
}

pub fn success_banner(ui: &mut Ui, message: &str, p: &Palette) {
    Frame::new()
        .fill(p.success_soft)
        .corner_radius(9.0)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 20.0).max(20.0));
            ui.label(RichText::new(message).size(12.5).color(p.success));
        });
}

pub fn divider(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.separator);
}

pub fn field_label(ui: &mut Ui, text: &str, p: &Palette) {
    ui.label(RichText::new(text).size(12.0).color(p.text_secondary));
}

pub fn section_label(ui: &mut Ui, text: &str, p: &Palette) {
    ui.label(RichText::new(text).size(11.5).color(p.text_tertiary));
}

pub fn paint_badge(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    painter.rect_filled(rect, CornerRadius::same((rect.width() * 0.28) as u8), color);
    paint_icon(
        painter,
        rect.center(),
        rect.width() * 0.48,
        icon,
        Color32::WHITE,
        false,
    );
}

pub fn paint_ring(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    fraction: f32,
    track: Color32,
    color: Color32,
    thickness: f32,
) {
    painter.circle_stroke(center, radius, Stroke::new(thickness, track));
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction <= 0.001 {
        return;
    }
    let steps = ((fraction * 72.0).ceil() as usize).max(2);
    let mut points = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let angle = -PI / 2.0 + TAU * fraction * (i as f32 / steps as f32);
        points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius);
    }
    painter.add(Shape::line(points, Stroke::new(thickness, color)));
}

pub fn paint_qr(painter: &Painter, rect: Rect, matrix: &QrMatrix) {
    let side = rect.width().min(rect.height());
    let qr_rect = Rect::from_center_size(rect.center(), Vec2::splat(side));
    painter.rect_filled(qr_rect, CornerRadius::same(12), Color32::WHITE);
    let padding = 10.0;
    let inner_side = side - padding * 2.0;
    let total = matrix.total_width() as f32;
    let cell = inner_side / total;
    let origin = qr_rect.min + Vec2::splat(padding);
    let dark = Color32::from_rgb(20, 20, 24);
    for y in 0..matrix.total_width() {
        for x in 0..matrix.total_width() {
            if matrix.is_dark(x, y) {
                let module = Rect::from_min_size(
                    origin + Vec2::new(x as f32 * cell, y as f32 * cell),
                    Vec2::splat(cell + 0.15),
                );
                painter.rect_filled(module, 0.0, dark);
            }
        }
    }
}

pub fn layout_elided(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::text::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping {
        max_width: max_width.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    painter.layout_job(job)
}

pub fn paint_text(
    painter: &Painter,
    top_left: Pos2,
    max_width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let galley = layout_elided(painter, text, font, color, max_width);
    painter.galley(top_left, galley, color);
}

pub fn paint_text_right(
    painter: &Painter,
    top_right: Pos2,
    max_width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let galley = layout_elided(painter, text, font, color, max_width);
    let pos = Pos2::new(top_right.x - galley.size().x, top_right.y);
    painter.galley(pos, galley, color);
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

pub fn paint_icon(
    painter: &Painter,
    center: Pos2,
    size: f32,
    icon: Icon,
    color: Color32,
    filled: bool,
) {
    let s = size * 0.5;
    let width = (size * 0.09).clamp(1.25, 2.4);
    let stroke = Stroke::new(width, color);
    let p = |x: f32, y: f32| center + Vec2::new(x * s, y * s);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| p(x, y)).collect(),
            stroke,
        ));
    };
    match icon {
        Icon::Key => {
            painter.circle_stroke(p(-0.42, 0.0), 0.30 * s, stroke);
            line(&[(-0.12, 0.0), (0.82, 0.0)]);
            line(&[(0.48, 0.0), (0.48, 0.36)]);
            line(&[(0.72, 0.0), (0.72, 0.28)]);
        }
        Icon::Passkey => {
            painter.circle_stroke(p(0.0, -0.36), 0.30 * s, stroke);
            let mut pts = Vec::new();
            for i in 0..=16 {
                let t = PI + PI * (i as f32 / 16.0);
                pts.push(p(0.62 * t.cos(), 0.72 + 0.58 * t.sin()));
            }
            painter.add(Shape::line(pts, stroke));
        }
        Icon::Globe => {
            painter.circle_stroke(center, 0.8 * s, stroke);
            line(&[(-0.8, 0.0), (0.8, 0.0)]);
            let mut pts = Vec::new();
            for i in 0..=28 {
                let t = TAU * (i as f32 / 28.0);
                pts.push(p(0.38 * t.cos(), 0.8 * t.sin()));
            }
            painter.add(Shape::closed_line(pts, stroke));
        }
        Icon::Note => {
            let rect = Rect::from_min_max(p(-0.62, -0.8), p(0.62, 0.8));
            painter.rect_stroke(rect, CornerRadius::same(4), stroke, StrokeKind::Middle);
            line(&[(-0.34, -0.32), (0.34, -0.32)]);
            line(&[(-0.34, 0.0), (0.34, 0.0)]);
            line(&[(-0.34, 0.32), (0.14, 0.32)]);
        }
        Icon::Clock => {
            painter.circle_stroke(center, 0.78 * s, stroke);
            line(&[(0.0, 0.0), (0.0, -0.46)]);
            line(&[(0.0, 0.0), (0.38, 0.2)]);
        }
        Icon::Lock => {
            let rect = Rect::from_min_max(p(-0.62, -0.08), p(0.62, 0.78));
            painter.rect_stroke(rect, CornerRadius::same(4), stroke, StrokeKind::Middle);
            let mut pts = Vec::new();
            for i in 0..=18 {
                let t = PI + PI * (i as f32 / 18.0);
                pts.push(p(0.38 * t.cos(), -0.18 + 0.4 * t.sin()));
            }
            pts.insert(0, p(-0.38, 0.0));
            pts.push(p(0.38, 0.0));
            painter.add(Shape::line(pts, stroke));
            painter.circle_filled(p(0.0, 0.34), 0.09 * s + 2.0, color);
            line(&[(0.0, 0.38), (0.0, 0.58)]);
        }
        Icon::Star => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let radius = if i % 2 == 0 { 0.86 } else { 0.38 };
                let angle = -PI / 2.0 + i as f32 * PI / 5.0;
                pts.push(p(radius * angle.cos(), radius * angle.sin()));
            }
            if filled {
                painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
            } else {
                painter.add(Shape::closed_line(pts, Stroke::new(width * 0.9, color)));
            }
        }
        Icon::Search => {
            painter.circle_stroke(p(-0.12, -0.12), 0.52 * s, stroke);
            line(&[(0.28, 0.28), (0.82, 0.82)]);
        }
        Icon::Copy => {
            let back = Rect::from_min_max(p(-0.72, -0.72), p(0.18, 0.28));
            let front = Rect::from_min_max(p(-0.18, -0.28), p(0.72, 0.72));
            painter.rect_stroke(back, CornerRadius::same(3), stroke, StrokeKind::Middle);
            painter.rect_stroke(front, CornerRadius::same(3), stroke, StrokeKind::Middle);
        }
        Icon::Eye | Icon::EyeOff => {
            let mut upper = Vec::new();
            let mut lower = Vec::new();
            for i in 0..=20 {
                let x = -0.86 + 1.72 * (i as f32 / 20.0);
                let y = -0.58 * (1.0 - x * x);
                upper.push(p(x, y));
                lower.push(p(x, -y));
            }
            painter.add(Shape::line(upper, Stroke::new(width * 0.9, color)));
            painter.add(Shape::line(lower, Stroke::new(width * 0.9, color)));
            painter.circle_filled(center, 0.24 * s, color);
            if matches!(icon, Icon::EyeOff) {
                line(&[(-0.72, 0.72), (0.72, -0.72)]);
            }
        }
        Icon::Trash => {
            line(&[(-0.72, -0.52), (0.72, -0.52)]);
            line(&[(-0.22, -0.52), (-0.16, -0.76), (0.16, -0.76), (0.22, -0.52)]);
            line(&[(-0.52, -0.34), (-0.42, 0.76), (0.42, 0.76), (0.52, -0.34)]);
            line(&[(-0.16, -0.12), (-0.12, 0.52)]);
            line(&[(0.16, -0.12), (0.12, 0.52)]);
        }
        Icon::Edit => {
            line(&[
                (-0.72, 0.64),
                (-0.62, 0.18),
                (0.48, -0.78),
                (0.78, -0.46),
                (-0.28, 0.56),
                (-0.72, 0.64),
            ]);
            line(&[(0.26, -0.58), (0.56, -0.26)]);
        }
        Icon::Shield => {
            let pts = [
                (0.0, -0.86),
                (0.72, -0.56),
                (0.66, 0.16),
                (0.36, 0.62),
                (0.0, 0.88),
                (-0.36, 0.62),
                (-0.66, 0.16),
                (-0.72, -0.56),
            ];
            painter.add(Shape::closed_line(
                pts.iter().map(|&(x, y)| p(x, y)).collect(),
                stroke,
            ));
            line(&[(-0.28, 0.02), (-0.05, 0.26), (0.34, -0.22)]);
        }
        Icon::Check => {
            line(&[(-0.72, 0.04), (-0.2, 0.56), (0.78, -0.58)]);
        }
        Icon::Warning => {
            line(&[(0.0, -0.82), (0.86, 0.72), (-0.86, 0.72), (0.0, -0.82)]);
            line(&[(0.0, -0.28), (0.0, 0.24)]);
            painter.circle_filled(p(0.0, 0.48), width * 0.72, color);
        }
        Icon::Close => {
            line(&[(-0.62, -0.62), (0.62, 0.62)]);
            line(&[(-0.62, 0.62), (0.62, -0.62)]);
        }
        Icon::ChevronRight => {
            line(&[(-0.3, -0.6), (0.34, 0.0), (-0.3, 0.6)]);
        }
    }
}

/// A compact selectable row used by the sidebar.
pub fn sidebar_row(
    ui: &mut Ui,
    label: &str,
    icon: Icon,
    count: Option<usize>,
    selected: bool,
    p: &Palette,
) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(9), p.selected);
    } else if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(9), p.hover);
    }
    let icon_color = if selected { p.accent } else { p.text_secondary };
    paint_icon(
        painter,
        egui::pos2(rect.left() + 18.0, rect.center().y),
        17.0,
        icon,
        icon_color,
        false,
    );
    let text_color = if selected { p.text } else { p.text_secondary };
    paint_text(
        painter,
        egui::pos2(rect.left() + 38.0, rect.center().y - 9.0),
        rect.width() - 76.0,
        label,
        FontId::proportional(14.0),
        text_color,
    );
    if let Some(count) = count {
        let font = FontId::proportional(12.0);
        paint_text_right(
            painter,
            egui::pos2(rect.right() - 12.0, rect.center().y - 8.0),
            36.0,
            &count.to_string(),
            font,
            p.text_tertiary,
        );
    }
    response
}

/// Paints a rounded selectable list row background and returns the allocated
/// space, leaving text/badges to the caller.
pub fn list_row_shell(ui: &mut Ui, height: f32, selected: bool, p: &Palette) -> (Rect, Response) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    if selected {
        painter.rect_filled(
            rect.shrink2(Vec2::new(6.0, 2.0)),
            CornerRadius::same(12),
            p.selected,
        );
    } else if response.hovered() {
        painter.rect_filled(
            rect.shrink2(Vec2::new(6.0, 2.0)),
            CornerRadius::same(12),
            p.hover,
        );
    }
    (rect, response)
}

/// Wrapper for a label + full-width control in modal forms.
pub fn form_row<R>(ui: &mut Ui, label: &str, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        field_label(ui, label, p);
        add(ui)
    })
    .inner
}
