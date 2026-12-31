//! Compact, accessible icon tiles shared by the editor side panels.
use super::*;
use crate::appearance;

#[derive(Clone, Copy)]
pub(super) enum Glyph {
    Rectangle,
    Oval,
    Polygon,
    UndoPoint,
    Lasso,
    All,
    Clear,
    Boundary,
    Pixels,
    Copy,
    Cut,
    Delete,
    Blur,
    Pixelate,
    Fill,
    Lock(bool),
    Remove,
    Align(bool),
    App(appearance::Icon),
    Stack,
    Group(bool),
    Order { front: bool, extreme: bool },
}

pub(super) fn help_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    // Keep a full-size tap target around a small, unframed mark beside the title.
    let (rect, help) = ui.allocate_exact_size(Vec2::splat(26.), Sense::click());
    let help = help.on_hover_cursor(CursorIcon::PointingHand);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&help));
    help.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), open, label)
    });
    let palette = appearance::palette(ui.ctx());
    let (fill, ink) = if open || help.hovered() || help.is_pointer_button_down_on() {
        (palette.highlight(), palette.on_highlight())
    } else {
        (palette.cream, palette.highlight())
    };
    let center = rect.center();
    let p = ui.painter();
    p.circle_filled(center, 8., fill);
    p.circle_filled(center - Vec2::new(0., 3.5), 1.15, ink);
    p.rect_filled(
        Rect::from_center_size(center + Vec2::new(0., 1.5), Vec2::new(2., 5.5)),
        1.,
        ink,
    );
    if help.has_focus() {
        p.circle_stroke(center, 10., Stroke::new(1.25_f32, palette.highlight()));
    }
    if open { help } else { help.hover_hint(label) }
}

pub(super) fn help_section(ui: &mut egui::Ui, title: &str, detail: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        ui.label(egui::RichText::new(title).size(12.).strong());
        ui.label(egui::RichText::new(detail).size(12.));
    });
}

pub(super) fn tile(
    ui: &mut egui::Ui,
    label: &str,
    glyph: Glyph,
    size: Vec2,
    selected: bool,
    caption: bool,
) -> egui::Response {
    let response = ui.add_sized(size, egui::Button::new("").frame(false));
    response.widget_info(|| {
        if matches!(
            glyph,
            Glyph::Rectangle
                | Glyph::Oval
                | Glyph::Polygon
                | Glyph::Lasso
                | Glyph::Boundary
                | Glyph::Pixels
                | Glyph::Lock(_)
        ) {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                ui.is_enabled(),
                match glyph {
                    Glyph::Lock(value) => value,
                    _ => selected,
                },
                label,
            )
        } else {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
        }
    });
    let r = response.rect;
    let fill = if selected {
        crate::appearance::palette(ui.ctx()).ink
    } else if response.hovered() {
        crate::appearance::palette(ui.ctx()).cream
    } else {
        appearance::palette(ui.ctx()).paper
    };
    let color = if selected {
        Color32::WHITE
    } else {
        crate::appearance::palette(ui.ctx()).ink
    };
    let p = ui.painter();
    p.rect(
        r,
        6.,
        fill,
        Stroke::new(
            if response.has_focus() { 2. } else { 1_f32 },
            if selected || response.has_focus() {
                crate::appearance::palette(ui.ctx()).accent
            } else {
                crate::appearance::palette(ui.ctx()).border
            },
        ),
        StrokeKind::Inside,
    );
    if selected {
        appearance::satin(p, r, 6., true, response.is_pointer_button_down_on());
    }
    let center = if caption {
        egui::pos2(r.center().x, r.top() + (r.height() - 16.) * 0.5)
    } else {
        r.center()
    };
    paint_glyph(
        p,
        center,
        glyph,
        color,
        if size.y > 50. { 28. } else { 19. },
    );
    if caption {
        p.text(
            r.center_bottom() - Vec2::new(0., 7.),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional(11.),
            if selected {
                Color32::WHITE
            } else {
                crate::appearance::palette(ui.ctx()).ink
            },
        );
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub(super) fn paint_glyph(p: &egui::Painter, c: Pos2, glyph: Glyph, color: Color32, size: f32) {
    let r = Rect::from_center_size(c, Vec2::splat(size));
    let at = |x, y| r.min + Vec2::new(x * size, y * size);
    let s = Stroke::new(1.6_f32, color);
    let marquee = |rect: Rect| {
        let points = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
            rect.left_top(),
        ];
        p.extend(egui::Shape::dashed_line(&points, s, 3., 2.5));
    };
    match glyph {
        Glyph::Align(horizontal) => {
            let offset = |x, y| {
                c + (if horizontal {
                    Vec2::new(x, y)
                } else {
                    Vec2::new(y, x)
                }) * size
            };
            p.line_segment(
                [offset(-0.46, 0.), offset(0.46, 0.)],
                Stroke::new(1.2_f32, color.gamma_multiply(0.48)),
            );
            p.line_segment([offset(-0.32, -0.17), offset(0.32, 0.17)], s);
            p.circle_filled(c, 2.1, color);
        }
        Glyph::Rectangle | Glyph::All | Glyph::Clear => {
            let frame = r.shrink2(Vec2::new(1., 3.));
            marquee(frame);
            if matches!(glyph, Glyph::All) {
                p.rect_filled(frame.shrink(4.), 1., color.gamma_multiply(0.28));
            } else if matches!(glyph, Glyph::Clear) {
                p.line_segment([at(0.25, 0.25), at(0.75, 0.75)], s);
                p.line_segment([at(0.75, 0.25), at(0.25, 0.75)], s);
            }
        }
        Glyph::Oval => {
            let radius = Vec2::new(0.45, 0.31) * size;
            let path: Vec<_> = (0..=48)
                .map(|i| c + radius * Vec2::angled(std::f32::consts::TAU * i as f32 / 48.))
                .collect();
            p.extend(egui::Shape::dashed_line(&path, s, 3., 2.));
        }
        Glyph::UndoPoint => {
            // The dot is the last vertex. Curve back from it toward the previous one.
            let tip = at(0.08, 0.32);
            p.line(vec![at(0.33, 0.07), tip, at(0.33, 0.57)], s);
            p.line_segment([tip, at(0.6, 0.32)], s);
            p.add(egui::epaint::CubicBezierShape::from_points_stroke(
                [at(0.6, 0.32), at(1.04, 0.32), at(1.04, 0.84), at(0.6, 0.84)],
                false,
                Color32::TRANSPARENT,
                s,
            ));
            p.line_segment([at(0.6, 0.84), at(0.34, 0.84)], s);
            p.circle_filled(at(0.34, 0.84), size * 0.13, color);
        }
        Glyph::Polygon => {
            let points = vec![
                at(0.04, 0.36),
                at(0.5, 0.05),
                at(0.95, 0.38),
                at(0.79, 0.91),
                at(0.22, 0.82),
            ];
            p.add(egui::Shape::closed_line(points.clone(), s));
            for v in points {
                p.circle_filled(v, 2.1, color);
            }
        }
        Glyph::Lasso => {
            let points: Vec<_> = (0..=40)
                .map(|i| {
                    let a = i as f32 / 40. * std::f32::consts::TAU;
                    c + Vec2::new(
                        a.cos() * size * 0.48,
                        a.sin() * size * (0.3 + 0.07 * (a * 3.).sin()),
                    )
                })
                .collect();
            p.extend(egui::Shape::dashed_line(&points, s, 3., 2.));
            p.line(
                vec![at(0.25, 0.72), at(0.12, 0.94), at(0.3, 1.), at(0.38, 0.84)],
                s,
            );
        }
        Glyph::Boundary | Glyph::Pixels => {
            let base = Rect::from_min_max(at(0., 0.12), at(0.68, 0.8));
            p.rect_filled(base, 2., color.gamma_multiply(0.16));
            let moved = base.translate(Vec2::new(size * 0.24, -size * 0.1));
            if matches!(glyph, Glyph::Pixels) {
                p.rect_filled(moved, 2., color.gamma_multiply(0.48));
            }
            marquee(moved);
            p.arrow(at(0.2, 0.95), Vec2::new(size * 0.72, 0.), s);
        }
        Glyph::Copy => appearance::icon(p, c, appearance::Icon::Copy, color, size * 0.8),
        Glyph::Delete => {
            paint_checkerboard(p, r.shrink(1.));
            appearance::icon(p, c, appearance::Icon::Trash, color, size * 0.8);
        }
        Glyph::Cut => {
            p.circle_stroke(at(0.22, 0.76), size * 0.17, s);
            p.circle_stroke(at(0.78, 0.76), size * 0.17, s);
            p.line_segment([at(0.31, 0.63), at(0.87, 0.04)], s);
            p.line_segment([at(0.69, 0.63), at(0.13, 0.04)], s);
        }
        Glyph::Blur => {
            for ring in (1..=4).rev() {
                p.circle_filled(
                    c,
                    size * ring as f32 / 8.,
                    color.gamma_multiply(0.08 + 0.025 * (5 - ring) as f32),
                );
            }
            p.circle_filled(c, size * 0.1, color);
        }
        Glyph::Pixelate => {
            for y in 0..3 {
                for x in 0..3 {
                    let cell = Rect::from_min_size(
                        at(x as f32 / 3., y as f32 / 3.),
                        Vec2::splat(size / 3. - 1.5),
                    );
                    p.rect_filled(
                        cell,
                        1.,
                        color.gamma_multiply(0.3 + ((x + y) % 3) as f32 * 0.3),
                    );
                }
            }
        }
        Glyph::Fill => paint_tool_icon(p, c, Tool::Fill, color),
        Glyph::Lock(locked) => {
            p.rect_stroke(
                Rect::from_min_max(at(0.15, 0.44), at(0.85, 0.96)),
                2.,
                s,
                StrokeKind::Inside,
            );
            let offset = if locked { 0. } else { 0.23 };
            p.line(
                vec![
                    at(0.3, 0.44),
                    at(0.3, 0.2),
                    at(0.4, 0.07),
                    at(0.6, 0.07),
                    at(0.7, 0.2),
                    at(0.7, 0.44 - offset),
                ],
                s,
            );
            p.circle_filled(at(0.5, 0.7), size * 0.06, color);
        }
        Glyph::Remove => appearance::icon(p, c, appearance::Icon::Remove, color, size),
        Glyph::App(kind) => appearance::icon(p, c, kind, color, size),
        Glyph::Stack => {
            for dy in [0.2, 0., -0.2] {
                p.line(
                    vec![at(0.05, 0.48 + dy), at(0.5, 0.7 + dy), at(0.95, 0.48 + dy)],
                    s,
                );
            }
            p.line(vec![at(0.05, 0.28), at(0.5, 0.06), at(0.95, 0.28)], s);
        }
        Glyph::Group(ungroup) => {
            for (x, y) in [(0.05, 0.05), (0.42, 0.42)] {
                p.rect_stroke(
                    Rect::from_min_size(at(x, y), Vec2::splat(size * 0.5)),
                    1.,
                    s,
                    StrokeKind::Inside,
                );
            }
            if ungroup {
                p.line_segment([at(0., 1.), at(1., 0.)], s);
            }
        }
        Glyph::Order { front, extreme } => {
            let destination = match (front, extreme) {
                (true, true) => 0,
                (true, false) => 1,
                (false, false) => 2,
                (false, true) => 3,
            };
            let accent = appearance::satin_ink(p.ctx(), appearance::TileTone::Blue);
            for row in 0..4 {
                let y = 0.15 + row as f32 * 0.20;
                let stroke = if row == destination {
                    Stroke::new(2.1_f32, accent)
                } else {
                    Stroke::new(1.25_f32, color.gamma_multiply(0.60))
                };
                p.line(vec![at(0.01, y), at(0.26, y + 0.09), at(0.51, y)], stroke);
            }
            let tip = 0.15 + destination as f32 * 0.20;
            let direction = if front { -1. } else { 1. };
            let distance = if extreme { 0.46 } else { 0.31 };
            p.arrow(
                at(0.79, tip - direction * distance),
                Vec2::new(0., direction * distance * size),
                Stroke::new(1.55_f32, color),
            );
        }
    }
}
