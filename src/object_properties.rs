//! Compact contextual controls, shared by the inspector and on-canvas toolbar.
use super::*;
use crate::arrow_style::{Endpoint, Pattern};
use crate::text_style::Alignment;

fn property_button_menu<R>(
    ui: &mut egui::Ui,
    button: egui::Button<'_>,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let content = popup_input(ui.is_enabled(), ui.opacity(), content);
    let config = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let (response, inner) = if egui::containers::menu::is_in_menu(ui) {
        egui::containers::menu::SubMenuButton::from_button(button)
            .config(config)
            .ui(ui, content)
    } else {
        egui::containers::menu::MenuButton::from_button(button)
            .config(config)
            .ui(ui, content)
    };
    egui::InnerResponse::new(inner.map(|r| r.inner), response)
}
// Popups are independent egui Areas and do not inherit their anchor's input
// lock or opacity. Keep an already-open property menu safe during background work.
fn popup_input<R>(
    enabled: bool,
    opacity: f32,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> impl FnOnce(&mut egui::Ui) -> R {
    move |ui| {
        crate::appearance::input_scope(ui, enabled, true, |ui| {
            ui.set_opacity(opacity);
            content(ui)
        })
        .inner
    }
}

fn property_menu<R>(
    ui: &mut egui::Ui,
    label: impl Into<egui::WidgetText>,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    property_button_menu(ui, egui::Button::new(label.into()), content)
}

const COLORS: [(&str, [u8; 3]); 8] = [
    ("Red", [230, 66, 55]),
    ("Blue", [35, 112, 225]),
    ("Teal", [0, 137, 146]),
    ("Amber", [246, 172, 36]),
    ("Violet", [127, 82, 209]),
    ("Pink", [220, 66, 137]),
    ("Ink", [29, 41, 56]),
    ("White", [255; 3]),
];

pub(super) fn palette(ui: &mut egui::Ui, color: &mut [u8; 4]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let custom_color = !egui::containers::menu::is_in_menu(ui);
        let custom_width = if custom_color {
            ui.spacing().interact_size.x
        } else {
            0.
        };
        let gaps = (COLORS.len() - 1 + usize::from(custom_color)) as f32;
        // Keep every swatch and the custom picker usable in a narrow inspector.
        ui.spacing_mut().item_spacing.x =
            ((ui.available_width() - COLORS.len() as f32 * 23. - custom_width) / gaps)
                .clamp(0., 4.);
        for (name, rgb) in COLORS {
            let selected = color[..3] == rgb;
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(23.), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    selected,
                    name,
                )
            });
            ui.painter().circle_filled(
                rect.center(),
                8.,
                Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
            );
            ui.painter().circle_stroke(
                rect.center(),
                if selected { 10.5 } else { 8. },
                Stroke::new(
                    1_f32,
                    if selected {
                        crate::appearance::palette(ui.ctx()).accent
                    } else {
                        Color32::from_gray(205)
                    },
                ),
            );
            if response.hover_hint(name).clicked() {
                color[..3].copy_from_slice(&rgb);
                crate::color_picker::remember(ui.ctx(), rgb);
                changed = true;
            }
        }
        if custom_color {
            changed |= crate::color_picker::button(ui, color)
                .hover_hint("Custom color")
                .changed();
        }
    });
    changed
}

pub(super) fn slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    label: &str,
    suffix: &str,
) -> bool {
    ui.push_id(label, |ui| {
        if label.len() > 15 {
            ui.label(label);
            ui.spacing_mut().slider_width = (ui.available_width() - 78.).clamp(64., 170.);
            crate::appearance::value_slider(ui, value, range, label, suffix).changed()
        } else {
            ui.horizontal(|ui| {
                ui.add_sized([66., 24.], egui::Label::new(label));
                ui.spacing_mut().slider_width = (ui.available_width() - 70.).clamp(60., 170.);
                crate::appearance::value_slider(ui, value, range, label, suffix).changed()
            })
            .inner
        }
    })
    .inner
}

fn color_menu(ui: &mut egui::Ui, color: &mut [u8; 4], label: &str) -> bool {
    let mut changed = false;
    ui.push_id(label, |ui| {
        property_menu(
            ui,
            egui::RichText::new("■ ▾")
                .color(Color32::from_rgb(color[0], color[1], color[2]))
                .size(18.),
            |ui| {
                ui.label(label);
                changed |= palette(ui, color);
            },
        )
        .response
        .hover_hint(label);
    });
    changed
}

fn opacity(ui: &mut egui::Ui, color: &mut [u8; 4]) -> bool {
    let mut value = color[3] as f32 / 255. * 100.;
    if slider(ui, &mut value, 0.0..=100.0, "Opacity", "%") {
        color[3] = (value * 2.55).round() as u8;
        true
    } else {
        false
    }
}

fn paint_endpoint(ui: &egui::Ui, rect: Rect, cap: Endpoint, start: bool) {
    let color = ui.visuals().text_color();
    let p = ui.painter();
    let center = rect.center();
    let left = Pos2::new(rect.left() + 4., center.y);
    let right = Pos2::new(rect.right() - 4., center.y);
    p.line_segment([left, right], Stroke::new(2_f32, color));
    let tip = if start { left } else { right };
    let dir = if start { -1. } else { 1. };
    let base = tip - Vec2::new(dir * 9., 0.);
    let top = base + Vec2::new(0., -4.5);
    let bottom = base + Vec2::new(0., 4.5);
    match cap {
        Endpoint::None => {}
        Endpoint::Triangle => {
            p.add(egui::Shape::convex_polygon(
                vec![tip, top, bottom],
                color,
                Stroke::NONE,
            ));
        }
        Endpoint::Open => {
            p.add(egui::Shape::line(
                vec![top, tip, bottom],
                Stroke::new(2_f32, color),
            ));
        }
        Endpoint::Circle => {
            p.circle_filled(tip - Vec2::new(dir * 4., 0.), 4.5, color);
        }
        Endpoint::Diamond => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    tip,
                    tip - Vec2::new(dir * 5., -4.5),
                    tip - Vec2::new(dir * 10., 0.),
                    tip - Vec2::new(dir * 5., 4.5),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Endpoint::Bar => {
            p.line_segment(
                [tip + Vec2::new(0., -5.), tip + Vec2::new(0., 5.)],
                Stroke::new(2.5_f32, color),
            );
        }
    }
}

fn paint_pattern(ui: &egui::Ui, rect: Rect, pattern: Pattern) {
    let color = ui.visuals().text_color();
    let start = Pos2::new(rect.left() + 3., rect.center().y);
    for (lo, hi) in pattern.spans((rect.width() - 6.).max(0.), 1.5) {
        if hi - lo < 0.1 {
            ui.painter()
                .circle_filled(start + Vec2::new(lo, 0.), 1.25, color);
        } else {
            ui.painter().line_segment(
                [start + Vec2::new(lo, 0.), start + Vec2::new(hi, 0.)],
                Stroke::new(2.5_f32, color),
            );
        }
    }
}

fn pattern_choices(ui: &mut egui::Ui, value: &mut Pattern) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for pattern in Pattern::ALL {
            let response = ui.add(
                egui::Button::new("")
                    .selected(*value == pattern)
                    .min_size(Vec2::new(43., 28.)),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    *value == pattern,
                    pattern.name(),
                )
            });
            paint_pattern(ui, response.rect.shrink(3.), pattern);
            if response.hover_hint(pattern.name()).clicked() {
                changed |= *value != pattern;
                *value = pattern;
            }
        }
    });
    changed
}

#[path = "shape_fill_controls.rs"]
mod shape_fill_controls;

fn pattern_menu(ui: &mut egui::Ui, value: &mut Pattern) -> bool {
    let mut changed = false;
    let response = property_button_menu(
        ui,
        egui::Button::new(
            egui::RichText::new(value.name())
                .size(1.)
                .color(Color32::TRANSPARENT),
        )
        .min_size(Vec2::new(77., 26.)),
        |ui| {
            changed |= pattern_choices(ui, value);
        },
    )
    .response;
    paint_pattern(
        ui,
        Rect::from_min_max(
            response.rect.min + Vec2::new(2., 0.),
            response.rect.max - Vec2::new(23., 0.),
        ),
        *value,
    );
    ui.painter().add(egui::Shape::line(
        vec![
            response.rect.right_center() + Vec2::new(-15., -2.),
            response.rect.right_center() + Vec2::new(-11., 2.),
            response.rect.right_center() + Vec2::new(-7., -2.),
        ],
        Stroke::new(1.5_f32, ui.visuals().text_color()),
    ));
    response.hover_hint("Line style");
    changed
}

fn endpoint_menu(ui: &mut egui::Ui, value: &mut Endpoint, start: bool) -> bool {
    let mut changed = false;
    let response = ui
        .push_id(if start { "line-start" } else { "line-end" }, |ui| {
            property_button_menu(
                ui,
                egui::Button::new(
                    egui::RichText::new(value.name())
                        .size(1.)
                        .color(Color32::TRANSPARENT),
                )
                .min_size(Vec2::new(65., 26.)),
                |ui| {
                    ui.set_min_width(150.);
                    for cap in Endpoint::ALL {
                        let response = ui.selectable_value(value, cap, cap.name());
                        changed |= response.changed();
                        let icon = Rect::from_min_max(
                            Pos2::new(response.rect.right() - 50., response.rect.top()),
                            response.rect.right_bottom(),
                        );
                        paint_endpoint(ui, icon, cap, start);
                    }
                },
            )
            .response
        })
        .inner;
    paint_endpoint(
        ui,
        Rect::from_min_max(
            response.rect.min + Vec2::new(2., 0.),
            response.rect.max - Vec2::new(23., 0.),
        ),
        *value,
        start,
    );
    ui.painter().add(egui::Shape::line(
        vec![
            response.rect.right_center() + Vec2::new(-15., -2.),
            response.rect.right_center() + Vec2::new(-11., 2.),
            response.rect.right_center() + Vec2::new(-7., -2.),
        ],
        Stroke::new(1.5_f32, ui.visuals().text_color()),
    ));
    response.hover_hint(if start {
        "Start endpoint"
    } else {
        "End endpoint"
    });
    changed
}

fn endpoint_choices(ui: &mut egui::Ui, value: &mut Endpoint, start: bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for cap in Endpoint::ALL {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(35., 26.), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    *value == cap,
                    cap.name(),
                )
            });
            if *value == cap || response.hovered() {
                ui.painter().rect_filled(
                    rect,
                    4,
                    if *value == cap {
                        ui.visuals().selection.bg_fill
                    } else {
                        ui.visuals().faint_bg_color
                    },
                );
            }
            paint_endpoint(ui, rect.shrink(3.), cap, start);
            if response.hover_hint(cap.name()).clicked() {
                *value = cap;
                changed = true;
            }
        }
    });
    changed
}
fn arrow_presets(ui: &mut egui::Ui, arrow: &mut crate::arrow_style::ArrowStyle) -> bool {
    let mut changed = false;
    ui.label("Start");
    changed |= endpoint_choices(ui, &mut arrow.start, true);
    ui.label("Line");
    changed |= pattern_choices(ui, &mut arrow.pattern);
    ui.label("End");
    changed |= endpoint_choices(ui, &mut arrow.end, false);
    changed
}

fn route_button(ui: &mut egui::Ui, label: &str, selected: bool, enabled: bool, icon: u8) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(40., 28.), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                label,
            )
        });
        if selected || response.hovered() {
            ui.painter().rect_filled(
                rect,
                4.,
                if selected {
                    ui.visuals().selection.bg_fill
                } else {
                    ui.visuals().faint_bg_color
                },
            );
        }
        let color = ui.visuals().text_color();
        let stroke = Stroke::new(1.7_f32, color);
        let center = rect.center();
        let p = |x, y| center + Vec2::new(x, y);
        let arrowhead = |tip: Pos2, d: f32| {
            ui.painter()
                .line_segment([tip + Vec2::new(-d * 4., -4.), tip], stroke);
            ui.painter()
                .line_segment([tip + Vec2::new(-d * 4., 4.), tip], stroke);
        };
        match icon {
            0..=2 => {
                ui.painter().line_segment([p(-12., 0.), p(12., 0.)], stroke);
                if icon >= 1 {
                    arrowhead(p(12., 0.), 1.);
                }
                if icon == 2 {
                    arrowhead(p(-12., 0.), -1.);
                }
            }
            3 => {
                ui.painter().add(egui::Shape::line(
                    vec![p(-12., -6.), p(0., -6.), p(0., 6.), p(12., 6.)],
                    stroke,
                ));
                arrowhead(p(12., 6.), 1.);
            }
            4 => {
                ui.painter().add(egui::Shape::line(
                    vec![p(-11., -5.), p(-4., -9.), p(4., -2.), p(11., -5.)],
                    Stroke::new(1_f32, ui.visuals().weak_text_color()),
                ));
                ui.painter().line_segment([p(-12., 5.), p(12., 5.)], stroke);
            }
            _ => {
                ui.painter().circle_stroke(p(-6., 0.), 5., stroke);
                ui.painter().circle_stroke(p(6., 0.), 5., stroke);
                ui.painter()
                    .line_segment([p(-4., 8.), p(4., -8.)], Stroke::new(2_f32, color));
            }
        }
        response.hover_hint(label).clicked()
    })
    .inner
}
fn routes(ui: &mut egui::Ui, arrow: &mut crate::arrow_style::ArrowStyle) -> bool {
    let before = arrow.clone();
    ui.label("Routes");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        if route_button(
            ui,
            "Line",
            arrow.start == Endpoint::None && arrow.end == Endpoint::None,
            true,
            0,
        ) {
            arrow.start = Endpoint::None;
            arrow.end = Endpoint::None;
        }
        if route_button(
            ui,
            "Arrow",
            arrow.start == Endpoint::None && arrow.end == Endpoint::Triangle,
            true,
            1,
        ) {
            arrow.start = Endpoint::None;
            arrow.end = Endpoint::Triangle;
        }
        if route_button(
            ui,
            "Double arrow",
            arrow.start == Endpoint::Triangle && arrow.end == Endpoint::Triangle,
            true,
            2,
        ) {
            arrow.start = Endpoint::Triangle;
            arrow.end = Endpoint::Triangle;
        }
        if route_button(ui, "Elbow route", arrow.elbow, true, 3) {
            arrow.elbow = !arrow.elbow;
        }
        if route_button(
            ui,
            "Straighten",
            false,
            arrow.curve.is_some() || arrow.elbow,
            4,
        ) {
            arrow.curve = None;
            arrow.elbow = false;
        }
    });
    if arrow.connection.is_some() && route_button(ui, "Detach both endpoints", false, true, 5) {
        arrow.connection = None;
    }
    *arrow != before
}

fn arrow_controls(ui: &mut egui::Ui, arrow: &mut crate::arrow_style::ArrowStyle) -> bool {
    let mut changed = false;
    changed |= routes(ui, arrow);
    if egui::containers::menu::is_in_menu(ui) {
        changed |= arrow_presets(ui, arrow);
    } else {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label("Start");
                changed |= endpoint_menu(ui, &mut arrow.start, true);
            });
            ui.vertical(|ui| {
                ui.label("Line");
                changed |= pattern_menu(ui, &mut arrow.pattern);
            });
            ui.vertical(|ui| {
                ui.label("End");
                changed |= endpoint_menu(ui, &mut arrow.end, false);
            });
        });
    }
    ui.add_enabled_ui(arrow.start != Endpoint::None, |ui| {
        changed |= slider(ui, &mut arrow.start_size, 1.0..=8.0, "Start size", "×");
    });
    ui.add_enabled_ui(arrow.end != Endpoint::None, |ui| {
        changed |= slider(ui, &mut arrow.end_size, 1.0..=8.0, "End size", "×");
    });
    changed
}

pub(super) fn text_controls(
    ui: &mut egui::Ui,
    style: &mut crate::text_style::TextStyle,
    size: &mut f32,
) -> bool {
    let before = style.clone();
    style.font_face_picker(ui);
    let size_changed = slider(
        ui,
        size,
        1.0..=crate::document::MAX_FONT_SIZE,
        "Font size",
        " px",
    );
    ui.horizontal(|ui| {
        style.emphasis_buttons(ui);
        ui.separator();
        ui.selectable_value(&mut style.alignment, Alignment::Left, "Left");
        ui.selectable_value(&mut style.alignment, Alignment::Center, "Center");
        ui.selectable_value(&mut style.alignment, Alignment::Right, "Right");
    });
    size_changed || *style != before
}

// The canvas bar is a shortcut strip, not a second inspector.
pub(super) fn quick_button(
    ui: &mut egui::Ui,
    label: &str,
    paint: impl FnOnce(&egui::Ui, Rect),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    crate::appearance::satin_button(
        ui,
        rect,
        &response,
        open,
        crate::appearance::satin_ink(ui.ctx(), crate::appearance::TileTone::Slate),
    );
    paint(ui, rect.shrink(4.));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint(label)
}

pub(super) fn quick_glyph(
    ui: &mut egui::Ui,
    label: &str,
    glyph: inspector_widgets::Glyph,
) -> egui::Response {
    quick_button(ui, label, |ui, rect| {
        inspector_widgets::paint_glyph(
            ui.painter(),
            rect.center(),
            glyph,
            ui.visuals().text_color(),
            17.,
        );
    })
}

pub(super) fn quick_frame(ui: &egui::Ui) -> egui::Frame {
    let p = crate::appearance::palette(ui.ctx());
    egui::Frame::popup(ui.style())
        .fill(p.surface)
        .corner_radius(11)
        .inner_margin(4)
        .stroke(Stroke::new(1_f32, p.border.lerp_to_gamma(p.muted, 0.12)))
        .shadow(crate::appearance::floating_shadow(p))
}

#[derive(Clone, Copy)]
struct QuickProperties {
    selection: Rect,
    viewport: Rect,
    bar: Rect,
}
const LINE_WIDTH_CONTROL_MAX: f32 = 96.;
const QUICK_POPUP_SPACING: f32 = 3.;

impl QuickProperties {
    fn popup(
        self,
        ui: &egui::Ui,
        response: &egui::Response,
        size: Vec2,
        content: impl FnOnce(&mut egui::Ui),
    ) {
        self.show_popup(
            ui,
            response,
            egui::Popup::from_toggle_button_response(response),
            size,
            content,
        );
    }

    fn show_popup(
        self,
        ui: &egui::Ui,
        response: &egui::Response,
        popup: egui::Popup<'_>,
        size: Vec2,
        content: impl FnOnce(&mut egui::Ui),
    ) {
        let size = popup.get_expected_size().unwrap_or(size);
        let position =
            quick_popup_position(response.rect, self.bar, self.selection, self.viewport, size);
        // Keep a width slider still while the stroke changes the object's
        // bounds. Refit menus that grow, e.g. when a gradient reveals stops.
        let id = popup.get_id().with("position");
        let remember_position = response.clicked() || !popup.is_open();
        let position = ui.ctx().data_mut(|data| {
            if !remember_position
                && let Some((previous, old_size)) = data.get_temp::<(Pos2, Vec2)>(id)
                && old_size == size
            {
                return previous;
            }
            data.insert_temp(id, (position, size));
            position
        });
        show_quick_popup(
            ui,
            popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
            position,
            size.x,
            content,
        );
    }
}

fn show_quick_popup(
    ui: &egui::Ui,
    popup: egui::Popup<'_>,
    position: Pos2,
    width: f32,
    content: impl FnOnce(&mut egui::Ui),
) {
    popup
        .at_position(position)
        .align(egui::emath::RectAlign::BOTTOM_START)
        .align_alternatives(&[])
        .width(width)
        .layout(egui::Layout::top_down(egui::Align::Min))
        .frame(quick_frame(ui))
        .show(popup_input(ui.is_enabled(), ui.opacity(), |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(QUICK_POPUP_SPACING);
            content(ui);
        }));
}

fn overlap_area(a: Rect, b: Rect) -> f32 {
    let overlap = a.intersect(b);
    overlap.width().max(0.) * overlap.height().max(0.)
}

fn fitted_rect(position: Pos2, size: Vec2, viewport: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(
            position.x.clamp(
                viewport.left(),
                (viewport.right() - size.x).max(viewport.left()),
            ),
            position.y.clamp(
                viewport.top(),
                (viewport.bottom() - size.y).max(viewport.top()),
            ),
        ),
        size,
    )
}

fn quick_popup_position(
    anchor: Rect,
    bar: Rect,
    selection: Rect,
    viewport: Rect,
    size: Vec2,
) -> Pos2 {
    let viewport = viewport.shrink(6.);
    let gap = 8.;
    let x = anchor.center().x - size.x * 0.5;
    let y = anchor.center().y - size.y * 0.5;
    let candidates = [
        Pos2::new(x, bar.top() - size.y - gap),
        Pos2::new(x, bar.bottom() + gap),
        Pos2::new(bar.right() + gap, y),
        Pos2::new(bar.left() - size.x - gap, y),
        Pos2::new(selection.right() + gap, y),
        Pos2::new(selection.left() - size.x - gap, y),
        Pos2::new(x, selection.top() - size.y - gap),
        Pos2::new(x, selection.bottom() + gap),
    ];
    candidates
        .into_iter()
        .map(|p| fitted_rect(p, size, viewport))
        .min_by(|a, b| {
            // Avoid the drawing and the shortcut strip before considering travel distance.
            let score = |r: Rect| {
                (overlap_area(r, selection.expand(6.)) + overlap_area(r, bar.expand(3.))) * 10000.
                    + r.center().distance_sq(anchor.center())
            };
            score(*a).total_cmp(&score(*b))
        })
        .unwrap()
        .min
}

fn layer_order_position(anchor: Rect, placement: QuickProperties, size: Vec2) -> Pos2 {
    let viewport = placement.viewport.shrink(6.);
    let x = anchor.center().x - size.x * 0.5;
    [
        placement.bar.top() - size.y - 3.,
        placement.bar.bottom() + 3.,
    ]
    .into_iter()
    .filter(|&y| y >= viewport.top() && y + size.y <= viewport.bottom())
    .map(|y| fitted_rect(Pos2::new(x, y), size, viewport))
    .min_by(|a, b| {
        overlap_area(*a, placement.selection).total_cmp(&overlap_area(*b, placement.selection))
    })
    .map_or_else(
        || {
            quick_popup_position(
                anchor,
                placement.bar,
                placement.selection,
                placement.viewport,
                size,
            )
        },
        |rect| rect.min,
    )
}

impl EditorState {
    /// Rotation belongs to this object, never to its quick style or the next drawing.
    pub(super) fn object_rotation_control(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        let Some(index) = self.selected else { return };
        let Some(a) = document.annotations.get(index) else {
            return;
        };
        if !a.kind.supports_rotation()
            || self.selected_indices(document).len() != 1
            || !self.can_edit_selection(document)
        {
            return;
        }
        let arrow = a.kind == AnnotationKind::Arrow;
        if arrow && a.arrow.connection.is_some() {
            if ui
                .button("Detach endpoints to rotate")
                .hover_hint(
                    "Release the arrow from its connected objects. Undo restores the links.",
                )
                .clicked()
            {
                self.arrow.connection = None;
                self.apply_inspector(document, history);
            }
            return;
        }
        let mut view = a.view_3d;
        let mut degrees = a.shape_angle as f32 / 1000.;
        let mut reset = false;
        let is_3d = a.kind.is_3d();
        ui.push_id("object-rotation", |ui| {
            let mut control = |ui: &mut egui::Ui, label: &str, hint: &str, angle: &mut f32| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.add_sized([48., 24.], egui::Label::new(label));
                    ui.spacing_mut().slider_width = (ui.available_width() - 114.).clamp(50., 170.);
                    crate::appearance::value_slider(ui, angle, -180.0..=180.0, hint, "°");
                    if label == "Rotate"
                        && crate::appearance::icon_button(
                            ui,
                            if arrow {
                                "Reset arrow rotation"
                            } else {
                                "Reset shape rotation"
                            },
                            DialogIcon::Refresh,
                        )
                        .clicked()
                    {
                        reset = true;
                    }
                });
            };
            control(
                ui,
                "Rotate",
                if arrow { "Arrow angle" } else { "Shape angle" },
                &mut degrees,
            );
            if is_3d {
                let mut tilt = f32::from(view.tilt);
                let mut turn = f32::from(view.turn);
                control(ui, "Tilt", "Tilt up or down", &mut tilt);
                control(ui, "Turn", "Turn left or right", &mut turn);
                view.tilt = tilt.round() as i16;
                view.turn = turn.round() as i16;
            }
        });
        if reset {
            degrees = 0.;
            view.turn = 0;
            view.tilt = 0;
        }
        let next = crate::rotation::degrees(degrees);
        if a.shape_angle != next || a.view_3d != view {
            let before = document.edit_state();
            document.annotations[index].shape_angle = next;
            document.annotations[index].view_3d = view;
            crate::connectors::sync(document);
            self.record_properties(before, document, history);
            ui.ctx().request_repaint();
        }
    }

    fn layer_order_button(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        placement: QuickProperties,
    ) {
        use inspector_widgets::Glyph;
        let response = quick_glyph(ui, "Layer order", Glyph::Stack);
        let popup = egui::Popup::from_response(&response).open_memory(None);
        let open = popup.is_open();
        let pointer = ui.ctx().pointer_hover_pos();
        let hovered =
            (open || response.hovered()) && pointer.is_some_and(|p| response.rect.contains(p));
        let clicked = response.clicked();
        let time = ui.input(|i| i.time);
        let near_menu = open
            && pointer.is_some_and(|p| {
                ui.ctx()
                    .memory(|memory| memory.area_rect(popup.get_id()))
                    .is_some_and(|menu| menu.union(response.rect).expand(5.).contains(p))
            });
        let hover_state = response.id.with("layer-order-hover");
        let (entered, clicked_closed, pinned, hover_deadline) = ui.ctx().data_mut(|data| {
            let (last_hovered, last_pinned, last_deadline) = data
                .get_temp::<(bool, bool, f64)>(hover_state)
                .unwrap_or_default();
            let clicked_closed = open && last_pinned && clicked;
            let pinned = !clicked_closed && (clicked || (open && last_pinned));
            let deadline = if hovered || near_menu {
                time + 0.25
            } else {
                last_deadline
            };
            data.insert_temp(hover_state, (hovered, pinned, deadline));
            (hovered && !last_hovered, clicked_closed, pinned, deadline)
        });
        let pointer_left = open && !pinned && !hovered && !near_menu;
        // Allow a brief detour between the trigger and the larger targets.
        if pointer_left && time < hover_deadline {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(hover_deadline - time));
        }
        let command =
            if !response.enabled() || clicked_closed || (pointer_left && time >= hover_deadline) {
                Some(false)
            } else if clicked || entered {
                Some(true)
            } else {
                None
            };
        let size = Vec2::new(207., 116.);
        let close_behavior = if clicked {
            egui::PopupCloseBehavior::IgnoreClicks
        } else {
            egui::PopupCloseBehavior::CloseOnClickOutside
        };
        // Place the list immediately above or below its own trigger, using the
        // toolbar's stable position while this popup is active.
        show_quick_popup(
            ui,
            popup
                .open_memory(command.map(egui::SetOpenCommand::Bool))
                .close_behavior(close_behavior),
            layer_order_position(response.rect, placement, size),
            size.x,
            |ui| {
                if let Some(index) = self.selected {
                    let count = document.annotations.len();
                    if let Some((front, extreme)) =
                        annotation_layers::layer_order_grid(ui, index, count)
                    {
                        self.reorder_layer(document, history, front, extreme);
                    }
                    if let Some(position) = self.selected {
                        ui.small(format!("{} of {count} from front", count - position));
                    }
                }
            },
        );
    }

    fn object_actions_buttons(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        placement: QuickProperties,
    ) {
        self.layer_order_button(ui, document, history, placement);
        let grouped = self
            .selected
            .is_some_and(|i| document.annotations[i].group_id.is_some());
        // egui remembers the popup size, which changes when Ungroup is available.
        ui.push_id(grouped, |ui| {
            let more = quick_button(ui, "Object actions", |ui, rect| {
                for x in [-5., 0., 5.] {
                    ui.painter().circle_filled(
                        rect.center() + Vec2::new(x, 0.),
                        1.25,
                        ui.visuals().text_color(),
                    );
                }
            });
            let count = if grouped { 4. } else { 3. };
            let width = count * more.rect.width() + (count - 1.) * QUICK_POPUP_SPACING;
            let size = Vec2::new(width, more.rect.height()) + quick_frame(ui).total_margin().sum();
            placement.popup(ui, &more, size, |ui| {
                self.compact_object_actions(ui, document, history, grouped);
            });
        });
    }

    fn quick_drawing_controls(
        &mut self,
        ui: &mut egui::Ui,
        kind: AnnotationKind,
        placement: QuickProperties,
    ) -> bool {
        let mut changed = false;
        let color = Color32::from_rgb(self.color[0], self.color[1], self.color[2]);
        if kind.is_shape() {
            let response = quick_button(ui, "Border color", |ui, r| {
                shape_fill_controls::border_icon(ui, r, self.color);
            });
            placement.popup(ui, &response, Vec2::new(254., 110.), |ui| {
                ui.set_width(244.);
                changed |= self.shape_border_controls(ui, true);
            });
        } else {
            let response = quick_button(ui, "Color", |ui, r| {
                ui.painter().rect_filled(r.shrink(2.), 4, color);
                ui.painter().rect_stroke(
                    r.shrink(2.),
                    4,
                    Stroke::new(0.7_f32, crate::appearance::palette(ui.ctx()).border),
                    StrokeKind::Inside,
                );
            });
            placement.popup(ui, &response, Vec2::new(138., 72.), |ui| {
                for row in COLORS.chunks(4) {
                    ui.horizontal(|ui| {
                        for &(name, rgb) in row {
                            let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                            let r = quick_button(ui, name, |ui, r| {
                                ui.painter().circle_filled(r.center(), 8., color);
                            });
                            if r.clicked() {
                                self.color[..3].copy_from_slice(&rgb);
                                crate::color_picker::remember(ui.ctx(), rgb);
                                changed = true;
                                ui.close();
                            }
                        }
                    });
                }
            });
        }
        let response = quick_button(ui, "Stroke weight", |ui, r| {
            for (offset, width) in [(-6., 1.), (0., 2_f32), (6., 3.5)] {
                ui.painter().line_segment(
                    [
                        r.left_center() + Vec2::new(2., offset),
                        r.right_center() + Vec2::new(-2., offset),
                    ],
                    Stroke::new(width, ui.visuals().text_color()),
                );
            }
        });
        placement.popup(ui, &response, Vec2::new(52., 168.), |ui| {
            ui.set_width(44.);
            ui.vertical_centered(|ui| {
                ui.small(format!(
                    "{} px",
                    egui::emath::format_with_decimals_in_range(self.stroke_width as f64, 0..=1)
                ));
                ui.spacing_mut().slider_width = 132.;
                let maximum = self.stroke_width.max(LINE_WIDTH_CONTROL_MAX);
                let response = ui
                    .scope(|ui| {
                        ui.spacing_mut().interact_size.y = 22.;
                        ui.set_opacity(0.);
                        ui.add(
                            egui::Slider::new(&mut self.stroke_width, 0.1..=maximum)
                                .vertical()
                                .show_value(false)
                                .logarithmic(true)
                                .handle_shape(egui::style::HandleShape::Circle),
                        )
                    })
                    .inner;
                response.widget_info(|| {
                    egui::WidgetInfo::slider(
                        ui.is_enabled(),
                        self.stroke_width as f64,
                        "Stroke weight",
                    )
                });
                let rect = response.rect;
                let inset = rect.width() / 2.5;
                let top = rect.top() + inset;
                let bottom = rect.bottom() - inset;
                let fraction = (self.stroke_width / 0.1).ln() / (maximum / 0.1).ln();
                let center = Pos2::new(rect.center().x, egui::lerp(bottom..=top, fraction));
                let colors = crate::appearance::palette(ui.ctx());
                let painter = ui.painter();
                painter.line_segment(
                    [Pos2::new(center.x, top), Pos2::new(center.x, bottom)],
                    Stroke::new(3_f32, colors.border),
                );
                painter.line_segment(
                    [center, Pos2::new(center.x, bottom)],
                    Stroke::new(3_f32, colors.accent),
                );
                painter.circle_filled(center, 6., colors.paper);
                painter.circle_stroke(center, 6., Stroke::new(1.5_f32, colors.accent));
                changed |= response.hover_hint("Stroke weight").changed();
            });
        });
        if kind == AnnotationKind::Freehand {
            return changed;
        }
        let response = quick_button(ui, "Line style", |ui, r| {
            paint_pattern(ui, r, self.arrow.pattern)
        });
        placement.popup(ui, &response, Vec2::new(66., 170.), |ui| {
            for pattern in Pattern::ALL {
                let (r, response) = ui.allocate_exact_size(Vec2::new(50., 28.), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        ui.is_enabled(),
                        self.arrow.pattern == pattern,
                        pattern.name(),
                    )
                });
                if response.hovered() || self.arrow.pattern == pattern {
                    ui.painter()
                        .rect_filled(r, 4, crate::appearance::palette(ui.ctx()).cream);
                }
                paint_pattern(ui, r.shrink(4.), pattern);
                if response.hover_hint(pattern.name()).clicked() {
                    changed |= self.arrow.pattern != pattern;
                    self.arrow.pattern = pattern;
                    ui.close();
                }
            }
        });
        if kind == AnnotationKind::Arrow {
            for start in [true, false] {
                let value = if start {
                    &mut self.arrow.start
                } else {
                    &mut self.arrow.end
                };
                let response = quick_button(
                    ui,
                    if start {
                        "Start endpoint"
                    } else {
                        "End endpoint"
                    },
                    |ui, r| paint_endpoint(ui, r, *value, start),
                );
                placement.popup(ui, &response, Vec2::new(106., 72.), |ui| {
                    for row in Endpoint::ALL.chunks(3) {
                        ui.horizontal(|ui| {
                            for &cap in row {
                                let label = format!(
                                    "{}: {}",
                                    if start { "Start" } else { "End" },
                                    cap.name()
                                );
                                let response = quick_button(ui, &label, |ui, r| {
                                    if *value == cap {
                                        ui.painter().rect_filled(
                                            r.expand(3.),
                                            4,
                                            crate::appearance::palette(ui.ctx()).cream,
                                        );
                                    }
                                    paint_endpoint(ui, r, cap, start);
                                });
                                if response.clicked() {
                                    changed |= *value != cap;
                                    *value = cap;
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            }
        } else if kind.is_shape() {
            changed |= self.quick_fill(ui, placement);
        }
        changed
    }
}

impl EditorState {
    pub(super) fn record_properties(
        &mut self,
        before: EditState,
        document: &Document,
        history: &mut EditHistory,
    ) {
        if self.property_interacting {
            if self.property_before.is_none() {
                self.property_before = Some(before);
            }
        } else {
            history.commit(self.property_before.take().unwrap_or(before), document);
        }
    }

    pub(super) fn finish_properties(&mut self, document: &Document, history: &mut EditHistory) {
        if let Some(before) = self.property_before.take() {
            history.commit(before, document);
        }
    }

    pub(super) fn object_controls(&mut self, ui: &mut egui::Ui, kind: AnnotationKind) -> bool {
        let mut changed = false;
        if kind.is_effect() {
            ui.horizontal(|ui| {
                ui.weak(if kind == AnnotationKind::Blur {
                    "Blur"
                } else {
                    "Pixelate"
                });
            });
            return slider(
                ui,
                &mut self.effect_size,
                2..=crate::document::MAX_EFFECT_SIZE,
                if kind == AnnotationKind::Blur {
                    "Blur strength"
                } else {
                    "Block size"
                },
                " px",
            );
        }
        if kind.is_shape() {
            ui.label("Border");
            changed |= self.shape_border_controls(ui, false);
        } else {
            ui.label(
                if matches!(kind, AnnotationKind::Step | AnnotationKind::Callout) {
                    "Fill color"
                } else {
                    "Color"
                },
            );
            changed |= palette(ui, &mut self.color);
            changed |= opacity(ui, &mut self.color);
        }
        if kind == AnnotationKind::Arrow || kind.is_shape() || kind == AnnotationKind::Freehand {
            let maximum = self.stroke_width.max(LINE_WIDTH_CONTROL_MAX);
            changed |= slider(ui, &mut self.stroke_width, 0.1..=maximum, "Width", " px");
            if kind == AnnotationKind::Freehand {
                ui.horizontal(|ui| {
                    for width in [1., 2., 4., 8., 12., 24.] {
                        if ui
                            .selectable_label(self.stroke_width == width, format!("{width:.0}"))
                            .hover_hint(format!("{width:.0} px"))
                            .clicked()
                        {
                            self.stroke_width = width;
                            changed = true;
                        }
                    }
                });
            }
        }
        if kind == AnnotationKind::Arrow {
            changed |= arrow_controls(ui, &mut self.arrow);
        }
        if kind.is_shape() {
            ui.label("Line");
            changed |= pattern_choices(ui, &mut self.arrow.pattern);
            ui.label("Fill");
            changed |= self.shape_fill_controls(ui, false);
        }

        if kind == AnnotationKind::Callout {
            ui.label("Callout shape");
            changed |= crate::callout_style::picker(ui, &mut self.callout_style);
        }
        if matches!(kind, AnnotationKind::Callout | AnnotationKind::Step) {
            ui.label("Text color");
            changed |= palette(ui, &mut self.text_color);
        }
        if kind == AnnotationKind::Step {
            if self.selected.is_none() {
                ui.small("Numbers advance automatically with each click.");
            }
            ui.add_enabled_ui(self.selected.is_some(), |ui| {
                ui.horizontal(|ui| {
                    ui.label("Number");
                    if ui
                        .add_enabled(self.step_number > 1, egui::Button::new("−"))
                        .clicked()
                    {
                        self.step_number -= 1;
                        changed = true;
                    }
                    if egui::containers::menu::is_in_menu(ui) {
                        ui.label(self.step_number.to_string());
                    } else {
                        egui::ComboBox::from_id_salt("step-number")
                            .width(60.)
                            .selected_text(self.step_number.to_string())
                            .show_ui(ui, |ui| {
                                for n in 1..=30 {
                                    changed |= ui
                                        .selectable_value(&mut self.step_number, n, n.to_string())
                                        .changed();
                                }
                            });
                    }
                    if ui
                        .add_enabled(
                            self.step_number < crate::document::MAX_STEP_NUMBER,
                            egui::Button::new("+"),
                        )
                        .clicked()
                    {
                        self.step_number += 1;
                        changed = true;
                    }
                });
            });
            let maximum = self.step_diameter.max(512.);
            changed |= slider(
                ui,
                &mut self.step_diameter,
                1.0..=maximum,
                "Diameter",
                " px",
            );
        }
        if matches!(kind, AnnotationKind::Text | AnnotationKind::Callout) {
            changed |= text_controls(ui, &mut self.text_style, &mut self.font_size);
            if kind == AnnotationKind::Text {
                changed |= text_path_ui::controls(ui, &mut self.text_style);
            }
        }
        changed
    }

    pub(super) fn select_same_kind(&mut self, document: &Document, kind: AnnotationKind) {
        // Hidden/locked objects stay out of a style-editing selection.
        let indices: Vec<_> = document
            .annotations
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (a.kind == kind && a.visible() && !a.locked()).then_some(i))
            .collect();
        self.tool = Tool::Select;
        self.deselect_pixels();
        self.set_selection(indices, document);
    }

    pub(super) fn selection_footer(&mut self, ui: &mut egui::Ui, document: &Document) {
        if let Some(kind) = self.style_kind(document) {
            let count = document
                .annotations
                .iter()
                .filter(|a| a.kind == kind && a.visible() && !a.locked())
                .count();
            if ui
                .add_enabled(
                    count > 0,
                    egui::Button::new(format!(
                        "Select all {} ({count})",
                        quick_styles::kind_name(kind)
                    ))
                    .min_size(Vec2::new(ui.available_width(), 26.)),
                )
                .clicked()
            {
                self.select_same_kind(document, kind);
            }
        }
    }

    pub(super) fn floating_properties(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        origin: Pos2,
        scale: f32,
        viewport: Rect,
    ) {
        if self.precision_active()
            || self.tool == Tool::Eraser
            || self.gesture.is_some()
            || self.area_drag.is_some()
            || self.has_dialog()
            || self.crop.is_some()
        {
            return;
        }
        let indices = self.selected_indices(document);
        if indices.is_empty()
            || !self.can_edit_selection(document)
            || indices.iter().any(|&i| !document.annotations[i].visible())
        {
            return;
        }
        let Some(index) = self.selected else {
            return;
        };
        let kind = document.annotations[index].kind;
        if kind.is_area_edit() || kind == AnnotationKind::LocalAdjust {
            return;
        }
        let mut bounds = Rect::NOTHING;
        for &i in &indices {
            bounds = bounds.union(mapped_bounds(
                render::annotation_bounds(&document.annotations[i]),
                document,
            ));
        }
        let screen = Rect::from_min_max(
            origin + bounds.min.to_vec2() * scale,
            origin + bounds.max.to_vec2() * scale,
        );
        if !screen.intersects(viewport) {
            return;
        }
        let quick = indices.len() == 1
            && (kind == AnnotationKind::Arrow
                || kind.is_shape()
                || kind == AnnotationKind::Freehand);
        let bar_id = egui::Id::new("selected-object-properties")
            .with(kind as u8)
            .with(indices.len());
        let initial_size = if quick {
            Vec2::new(
                if kind == AnnotationKind::Arrow {
                    296.
                } else if kind.is_shape() {
                    264.
                } else {
                    168.
                },
                38.,
            )
        } else if indices.len() > 1 {
            Vec2::new(150., 38.)
        } else {
            Vec2::new(398., 40.)
        };
        let previous = ui.ctx().memory(|m| m.area_rect(bar_id));
        let size = previous.map_or(initial_size, |r| r.size());
        let popup_open = egui::Popup::is_any_open(ui.ctx());
        let place_in = |available: Rect| {
            previous
                .filter(|r| popup_open && available.contains_rect(*r))
                .map_or_else(|| floating_position(screen, available, size), |r| r.min)
        };
        let desired = place_in(viewport);
        // Find the nearest space for the shortcuts and their popups around the
        // movable inspector, leaving the image geometry untouched.
        let (viewport, position) = if self.inspector.preferences.expanded
            && !self.inspector.preferences.pinned
            && let Some(overlay) = ui
                .ctx()
                .memory(|m| m.area_rect(egui::Id::new(super::inspector_panel::OVERLAY_ID)))
            && viewport.intersects(overlay)
        {
            let blocked = overlay.expand(6.).intersect(viewport);
            let spaces = [
                Rect::from_min_max(viewport.min, egui::pos2(blocked.left(), viewport.bottom())),
                Rect::from_min_max(egui::pos2(blocked.right(), viewport.top()), viewport.max),
                Rect::from_min_max(viewport.min, egui::pos2(viewport.right(), blocked.top())),
                Rect::from_min_max(egui::pos2(viewport.left(), blocked.bottom()), viewport.max),
            ];
            let score = |position: Pos2| {
                (
                    overlap_area(Rect::from_min_size(position, size), screen.expand(6.)),
                    position.distance_sq(desired),
                )
            };
            let Some(placement) = spaces
                .into_iter()
                .filter(|r| r.width() >= size.x + 16. && r.height() >= size.y + 16.)
                .map(|r| (r, place_in(r)))
                .min_by(|(_, a), (_, b)| {
                    let (overlap_a, distance_a) = score(*a);
                    let (overlap_b, distance_b) = score(*b);
                    overlap_a
                        .total_cmp(&overlap_b)
                        .then_with(|| distance_a.total_cmp(&distance_b))
                })
            else {
                return;
            };
            placement
        } else {
            (viewport, desired)
        };
        let placement = QuickProperties {
            selection: screen,
            viewport,
            bar: Rect::from_min_size(position, size),
        };
        let mut changed = false;
        let enabled = ui.is_enabled();
        let workspace_opacity = ui.opacity();
        egui::Area::new(bar_id)
            .enabled(enabled)
            .default_size(initial_size)
            .order(egui::Order::Foreground)
            .fixed_pos(position)
            .movable(false)
            .show(ui.ctx(), |ui| {
                // Keep the retained quick controls visually stable during a
                // background input lock, without letting their Area accept edits.
                ui.set_opacity(workspace_opacity);
                quick_frame(ui).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = if quick { 2. } else { 4. };
                    ui.spacing_mut().button_padding = Vec2::new(6., 5.);
                    ui.spacing_mut().interact_size.y = 26.;
                    ui.horizontal(|ui| {
                        let styles_open = self.inspector.is(InspectorPanel::Styles)
                            && self.inspector.preferences.expanded;
                        let (rect, styles) =
                            ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
                        styles.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::Button,
                                ui.is_enabled(),
                                styles_open,
                                "Open Styles",
                            )
                        });
                        let ink = crate::appearance::satin_button(
                            ui,
                            rect,
                            &styles,
                            styles_open,
                            crate::appearance::satin_ink(
                                ui.ctx(),
                                crate::appearance::TileTone::Slate,
                            ),
                        );
                        for (y, offset) in [(-3., -2.5), (3., 2.5)] {
                            let center = rect.center() + Vec2::new(0., y);
                            ui.painter().line_segment(
                                [center - Vec2::new(6., 0.), center + Vec2::new(6., 0.)],
                                Stroke::new(1.15_f32, ink),
                            );
                            ui.painter()
                                .circle_filled(center + Vec2::new(offset, 0.), 1.7, ink);
                        }
                        if styles
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .hover_hint("Open Styles")
                            .clicked()
                        {
                            self.finish_properties(document, history);
                            self.inspector.show(InspectorPanel::Styles);
                        }
                        if indices.len() > 1 {
                            ui.weak(format!("{} selected", indices.len()));
                            let arrange =
                                quick_glyph(ui, "Arrange", inspector_widgets::Glyph::Stack);
                            placement.popup(ui, &arrange, Vec2::new(210., 74.), |ui| {
                                self.compact_arrange(ui, document, history);
                            });
                            return;
                        }
                        if quick {
                            changed |= self.quick_drawing_controls(ui, kind, placement);
                            if kind.supports_rotation() {
                                let label = if kind == AnnotationKind::Arrow {
                                    "Rotate arrow"
                                } else {
                                    "Rotate shape"
                                };
                                let rotate = quick_button(ui, label, |ui, rect| {
                                    canvas_menu::paint(
                                        ui,
                                        rect.center(),
                                        canvas_menu::MenuIcon::Rotate(true),
                                        ui.visuals().text_color(),
                                    );
                                });
                                placement.popup(
                                    ui,
                                    &rotate,
                                    Vec2::new(254., if kind.is_3d() { 104. } else { 42. }),
                                    |ui| {
                                        ui.set_width(244.);
                                        self.object_rotation_control(ui, document, history);
                                    },
                                );
                            }
                            self.object_actions_buttons(ui, document, history, placement);
                            return;
                        }
                        if kind == AnnotationKind::Stamp {
                            property_menu(ui, "Size ▾", |ui| {
                                ui.label("Scale stamp");
                                for (label, factor) in [
                                    ("Smaller · 75%", 0.75),
                                    ("Larger · 125%", 1.25),
                                    ("Double · 200%", 2.),
                                ] {
                                    if ui.button(label).clicked() {
                                        let a = &document.annotations[index];
                                        let size = mapped_bounds(
                                            Rect::from_two_pos(point(a.start), point(a.end)),
                                            document,
                                        )
                                        .size()
                                            * factor;
                                        if let Err(e) = stamp_panel::resize_stamp(
                                            document, history, index, size,
                                        ) {
                                            self.image_error = Some(e);
                                        }
                                        self.select(Some(index), document);
                                        ui.close();
                                    }
                                }
                            });
                        } else if !kind.is_effect() && kind != AnnotationKind::Spotlight {
                            changed |= color_menu(ui, &mut self.color, "Color");
                        }
                        if matches!(kind, AnnotationKind::Text | AnnotationKind::Callout) {
                            if kind == AnnotationKind::Callout {
                                let button = ui.add_sized([30., 28.], egui::Button::new(""));
                                crate::callout_style::paint_icon(
                                    ui.painter(),
                                    button.rect.shrink(3.),
                                    self.callout_style,
                                    crate::appearance::palette(ui.ctx()).ink,
                                );
                                let button = button.hover_hint("Callout shape");
                                egui::Popup::menu(&button).show(popup_input(
                                    enabled,
                                    workspace_opacity,
                                    |ui| {
                                        changed |= crate::callout_style::picker(
                                            ui,
                                            &mut self.callout_style,
                                        );
                                    },
                                ));
                            }
                            property_menu(ui, "Aa ▾", |ui| {
                                ui.set_min_width(244.);
                                changed |=
                                    text_controls(ui, &mut self.text_style, &mut self.font_size);
                                if kind == AnnotationKind::Callout {
                                    changed |= palette(ui, &mut self.text_color);
                                }
                                if ui.button("Edit text…").clicked() {
                                    self.finish_properties(document, history);
                                    self.open_text_editor(index, document.edit_state(), document);
                                    ui.close();
                                }
                            });
                        } else if kind.is_effect() {
                            property_menu(
                                ui,
                                if kind == AnnotationKind::Blur {
                                    "Blur ▾"
                                } else {
                                    "Pixelate ▾"
                                },
                                |ui| {
                                    for (label, new_kind) in [
                                        ("Blur", AnnotationKind::Blur),
                                        ("Pixelate", AnnotationKind::Pixelate),
                                    ] {
                                        if ui.selectable_label(kind == new_kind, label).clicked() {
                                            let before = document.edit_state();
                                            document.annotations[index].kind = new_kind;
                                            history.commit(before, document);
                                            self.select(Some(index), document);
                                            ui.close();
                                        }
                                    }
                                },
                            );
                            property_menu(ui, format!("{} px ▾", self.effect_size), |ui| {
                                ui.set_min_width(220.);
                                changed |= slider(
                                    ui,
                                    &mut self.effect_size,
                                    2..=crate::document::MAX_EFFECT_SIZE,
                                    "Intensity",
                                    " px",
                                );
                            });
                        } else if kind == AnnotationKind::Step {
                            property_menu(ui, format!("{} · Size ▾", self.step_number), |ui| {
                                ui.set_min_width(244.);
                                changed |= self.object_controls(ui, kind);
                            });
                        } else if kind.is_studio() {
                            property_menu(ui, "Effect ▾", |ui| {
                                ui.set_min_width(244.);
                                if kind == AnnotationKind::Magnify {
                                    changed |= crate::magnify_ui::controls(ui, &mut self.studio);
                                }
                                if kind == AnnotationKind::Spotlight {
                                    changed |= slider(
                                        ui,
                                        &mut self.studio.dim,
                                        0..=100,
                                        "Dim surroundings",
                                        "%",
                                    );
                                    changed |= slider(
                                        ui,
                                        &mut self.studio.blur,
                                        0..=128,
                                        "Blur surroundings",
                                        " px",
                                    );
                                }
                                if kind != AnnotationKind::Magnify {
                                    changed |=
                                        crate::magnify_ui::shape_picker(ui, &mut self.studio);
                                }
                            });
                        }
                        if !kind.is_effect() && kind != AnnotationKind::Spotlight {
                            property_menu(
                                ui,
                                format!("{:.0}% ▾", self.color[3] as f32 / 255. * 100.),
                                |ui| {
                                    ui.set_min_width(220.);
                                    changed |= opacity(ui, &mut self.color);
                                },
                            )
                            .response
                            .hover_hint("Opacity");
                        }
                        self.object_actions_buttons(ui, document, history, placement);
                    });
                });
            });
        if changed {
            self.apply_inspector(document, history);
            ui.ctx().request_repaint();
        }
    }
}

fn floating_position(selection: Rect, viewport: Rect, size: Vec2) -> Pos2 {
    let viewport = viewport.shrink(8.);
    let gap = 14.;
    let candidates = [
        Pos2::new(selection.right() - size.x, selection.top() - size.y - gap),
        Pos2::new(selection.right() - size.x, selection.bottom() + gap),
        Pos2::new(selection.right() + gap, selection.center().y - size.y * 0.5),
        Pos2::new(
            selection.left() - size.x - gap,
            selection.center().y - size.y * 0.5,
        ),
    ];
    candidates
        .into_iter()
        .map(|p| fitted_rect(p, size, viewport))
        .min_by(|a, b| {
            overlap_area(*a, selection.expand(6.))
                .total_cmp(&overlap_area(*b, selection.expand(6.)))
        })
        .unwrap()
        .min
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> Document {
        Document {
            image: std::sync::Arc::new(image::RgbaImage::from_pixel(
                700,
                500,
                image::Rgba([255; 4]),
            )),
            annotations: vec![],
            geometry: Default::default(),
        }
    }

    #[test]
    fn selected_text_uses_one_pixel_size_field_in_styles_and_the_popup() {
        for popup in [false, true] {
            let ctx = egui::Context::default();
            crate::appearance::apply(&ctx);
            let mut style = crate::text_style::TextStyle::default();
            let mut size = 27.5;
            let mut popup_id = None;
            for frame in 0..3 {
                let output = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if popup {
                            let menu = property_menu(ui, "Aa", |ui| {
                                text_controls(ui, &mut style, &mut size)
                            });
                            popup_id = Some(egui::Popup::default_response_id(&menu.response));
                        } else {
                            text_controls(ui, &mut style, &mut size);
                        }
                    });
                });
                if frame == 0
                    && let Some(id) = popup_id
                {
                    egui::Popup::open_id(&ctx, id);
                }
                if frame == 2 {
                    let text: Vec<_> = output
                        .shapes
                        .iter()
                        .filter_map(|shape| match &shape.shape {
                            egui::Shape::Text(text) => Some(text.galley.text()),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(text.iter().filter(|&&label| label == "27.5 px").count(), 1);
                    assert!(text.contains(&"Font size"));
                    assert!(!text.iter().any(|label| {
                        [
                            "8",
                            "12",
                            "16",
                            "20",
                            "24",
                            "32",
                            "48",
                            "64",
                            "96",
                            "28 px ▾",
                        ]
                        .contains(label)
                    }));
                }
            }
        }
    }

    #[test]
    fn open_property_popups_inherit_background_input_locks() {
        for quick in [false, true] {
            let ctx = egui::Context::default();
            let mut changes = 0;
            let frame = |enabled, events, changes: &mut usize| {
                let mut popup_id = None;
                let mut inside = None;
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800., 600.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            crate::appearance::input_scope(ui, enabled, true, |ui| {
                                let content = |ui: &mut egui::Ui| {
                                    let response = ui.button("Change style");
                                    inside = Some((response.rect, ui.is_enabled(), ui.opacity()));
                                    if response.clicked() {
                                        *changes += 1;
                                    }
                                };
                                let response = if quick {
                                    let response = ui.button("Properties");
                                    QuickProperties {
                                        selection: Rect::from_min_size(
                                            egui::pos2(300., 300.),
                                            Vec2::splat(100.),
                                        ),
                                        viewport: ctx.content_rect(),
                                        bar: response.rect,
                                    }
                                    .popup(
                                        ui,
                                        &response,
                                        egui::vec2(160., 70.),
                                        content,
                                    );
                                    response
                                } else {
                                    property_menu(ui, "Properties", content).response
                                };
                                popup_id = Some(egui::Popup::default_response_id(&response));
                            });
                        });
                    },
                );
                (popup_id.unwrap(), inside)
            };
            let (id, _) = frame(true, vec![], &mut changes);
            egui::Popup::open_id(&ctx, id);
            for _ in 0..3 {
                frame(true, vec![], &mut changes);
            }
            let (_, inside) = frame(false, vec![], &mut changes);
            let (button, enabled, opacity) =
                inside.expect("open popup stays visible during the lock");
            assert!(!enabled);
            assert_eq!(opacity, 1.);
            let click = |pressed| {
                vec![
                    egui::Event::PointerMoved(button.center()),
                    egui::Event::PointerButton {
                        pos: button.center(),
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]
            };
            for pressed in [true, false] {
                frame(false, click(pressed), &mut changes);
            }
            assert_eq!(changes, 0, "locked property popup accepted an edit");
            assert!(egui::Popup::is_id_open(&ctx, id));
            // egui hit testing uses the previous frame's enabled widget map.
            // Let the completed worker's repaint register the unlocked controls.
            let (_, unlocked) = frame(true, vec![egui::Event::PointerGone], &mut changes);
            assert!(unlocked.unwrap().1);
            for pressed in [true, false] {
                frame(true, click(pressed), &mut changes);
            }
            assert_eq!(
                changes, 1,
                "property popup must unlock after background work"
            );
        }
    }

    #[test]
    fn slider_gesture_is_one_undo_and_keeps_object_position() {
        let mut e = EditorState::default();
        let mut d = document();
        let mut a = e.new_annotation(AnnotationKind::Arrow, Point { x: 50., y: 90. });
        a.end = Point { x: 400., y: 200. };
        d.annotations.push(a);
        let original = d.edit_state();
        let mut h = EditHistory::new(original.clone());
        e.select(Some(0), &d);
        e.property_interacting = true;
        for width in [6., 10., 14., 20.] {
            e.stroke_width = width;
            e.apply_inspector(&mut d, &mut h);
        }
        e.property_interacting = false;
        e.finish_properties(&d, &mut h);
        assert_eq!(d.annotations[0].stroke_width, 20.);
        assert_eq!(d.annotations[0].start, original.annotations[0].start);
        assert_eq!(d.annotations[0].end, original.annotations[0].end);
        assert!(h.undo(&mut d));
        assert_eq!(d.edit_state(), original);
        assert!(!h.can_undo());
        assert!(h.redo(&mut d));
        assert_eq!(d.annotations[0].stroke_width, 20.);
    }

    #[test]
    fn selected_object_properties_sync_and_protect_locked_and_multiple_objects() {
        let mut e = EditorState::default();
        let mut d = document();
        for kind in [
            AnnotationKind::Arrow,
            AnnotationKind::Text,
            AnnotationKind::Callout,
            AnnotationKind::Highlighter,
            AnnotationKind::Freehand,
            AnnotationKind::Step,
            AnnotationKind::Blur,
            AnnotationKind::Magnify,
        ] {
            d.annotations
                .push(e.new_annotation(kind, Point { x: 40., y: 50. }));
        }
        let mut h = EditHistory::new(d.edit_state());
        e.select(Some(1), &d);
        e.font_size = 48.;
        e.text_style.italic = true;
        e.text_style.alignment = Alignment::Center;
        e.apply_inspector(&mut d, &mut h);
        e.select(Some(0), &d);
        e.arrow.start = Endpoint::Circle;
        e.arrow.pattern = Pattern::Dashed;
        e.apply_inspector(&mut d, &mut h);
        e.select(Some(1), &d);
        assert_eq!(e.font_size, 48.);
        assert!(e.text_style.italic);
        assert_eq!(e.text_style.alignment, Alignment::Center);
        e.select(Some(0), &d);
        assert_eq!(e.arrow.start, Endpoint::Circle);
        assert_eq!(e.arrow.pattern, Pattern::Dashed);
        d.annotations[0].layer.locked = true;
        let before = d.edit_state();
        e.stroke_width = 24.;
        e.apply_inspector(&mut d, &mut h);
        assert_eq!(d.edit_state(), before);
        d.annotations[0].layer.locked = false;
        e.set_selection(vec![0, 1], &d);
        let before = d.edit_state();
        e.color = [0; 4];
        e.apply_inspector(&mut d, &mut h);
        assert_eq!(d.edit_state(), before);
    }

    #[test]
    fn select_type_ignores_hidden_and_locked_objects() {
        let mut e = EditorState::default();
        let mut d = document();
        for kind in [
            AnnotationKind::Arrow,
            AnnotationKind::Text,
            AnnotationKind::Arrow,
            AnnotationKind::Arrow,
            AnnotationKind::Arrow,
        ] {
            d.annotations
                .push(e.new_annotation(kind, Point { x: 20., y: 20. }));
        }
        d.annotations[2].layer.hidden = true;
        d.annotations[3].group_layer.locked = true;
        e.select_same_kind(&d, AnnotationKind::Arrow);
        assert_eq!(e.selected_indices(&d), vec![0, 4]);
    }

    #[test]
    fn contextual_bar_stays_in_view_near_edges_and_under_zoom() {
        let viewport = Rect::from_min_max(Pos2::new(30., 80.), Pos2::new(1000., 720.));
        for bounds in [
            viewport,
            viewport.translate(Vec2::new(-300., -200.)),
            Rect::from_min_size(Pos2::new(950., 650.), Vec2::splat(40.)),
        ] {
            let p = floating_position(bounds, viewport, Vec2::new(330., 40.));
            assert!(viewport.contains_rect(Rect::from_min_size(p, Vec2::new(330., 40.))));
        }
    }

    #[test]
    fn quick_popovers_avoid_selection_and_bar_near_every_canvas_edge() {
        let viewport = Rect::from_min_max(Pos2::new(30., 80.), Pos2::new(1000., 720.));
        for (start, size) in [
            (Pos2::new(55., 90.), Vec2::new(280., 160.)),
            (Pos2::new(700., 90.), Vec2::new(270., 160.)),
            (Pos2::new(55., 520.), Vec2::new(280., 180.)),
            (Pos2::new(700., 520.), Vec2::new(270., 180.)),
            (Pos2::new(320., 260.), Vec2::new(280., 180.)),
        ] {
            let selection = Rect::from_min_size(start, size);
            let bar = Rect::from_min_size(
                floating_position(selection, viewport, Vec2::new(168., 40.)),
                Vec2::new(168., 40.),
            );
            assert!(!bar.intersects(selection));
            for size in [
                Vec2::new(138., 72.),
                Vec2::new(52., 168.),
                Vec2::new(66., 170.),
            ] {
                let anchor = Rect::from_center_size(bar.center(), Vec2::splat(30.));
                let popup = Rect::from_min_size(
                    quick_popup_position(anchor, bar, selection, viewport, size),
                    size,
                );
                assert!(viewport.contains_rect(popup), "{popup:?}");
                assert!(
                    !popup.intersects(selection),
                    "Popup covers drawing: {popup:?} / {selection:?}"
                );
                assert!(
                    !popup.intersects(bar),
                    "Popup covers controls: {popup:?} / {bar:?}"
                );
            }
        }
    }

    #[test]
    fn compact_arrow_panel_contains_clickable_controls_without_horizontal_overflow() {
        let ctx = egui::Context::default();
        crate::appearance::apply(&ctx);
        let mut e = EditorState::default();
        let mut d = document();
        let mut a = e.new_annotation(AnnotationKind::Arrow, Point { x: 100., y: 160. });
        a.end = Point { x: 360., y: 100. };
        d.annotations.push(a);
        e.select(Some(0), &d);
        let mut h = EditHistory::new(d.edit_state());
        let mut rect = Rect::NOTHING;
        let mut output = None;
        for _ in 0..2 {
            output = Some(ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(280., 700.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6., 5.);
                        e.object_controls(ui, AnnotationKind::Arrow);
                        e.object_rotation_control(ui, &mut d, &mut h);
                        rect = ui.min_rect();
                    });
                },
            ));
        }
        assert!(rect.right() <= 280., "Panel overflow: {rect:?}");
        let labels: Vec<_> = output
            .unwrap()
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = s.shape {
                    Some(t.galley.job.text.clone())
                } else {
                    None
                }
            })
            .collect();
        for label in [
            "Opacity",
            "Width",
            "Start",
            "Line",
            "End",
            "Start size",
            "End size",
            "Routes",
            "Rotate",
        ] {
            assert!(
                labels.iter().any(|s| s == label),
                "Missing {label}: {labels:?}"
            );
        }
        for removed in [
            "1",
            "2",
            "4",
            "8",
            "12",
            "24",
            "Double arrow",
            "Elbow route",
            "Straighten",
            "Drag the yellow points on the arrow to reshape it.",
        ] {
            assert!(
                !labels.iter().any(|label| label == removed),
                "Unexpected text control: {removed}"
            );
        }
    }

    #[test]
    fn floating_style_menu_updates_object_without_clicking_through_canvas() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::appearance::apply(&ctx);
        let mut e = EditorState::default();
        let mut d = document();
        let mut a = e.new_annotation(AnnotationKind::Arrow, Point { x: 100., y: 160. });
        a.end = Point { x: 360., y: 100. };
        d.annotations.push(a);
        e.select(Some(0), &d);
        let mut h = EditHistory::new(d.edit_state());
        let texture = ctx.load_texture(
            "test-image",
            egui::ColorImage::filled([700, 500], Color32::WHITE),
            Default::default(),
        );
        let mut preview = crate::privacy_preview::PrivacyPreview::default();
        let frame = |e: &mut EditorState,
                     d: &mut Document,
                     h: &mut EditHistory,
                     preview: &mut crate::privacy_preview::PrivacyPreview,
                     events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100., 800.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| e.ui(ui, d, h, &texture, preview));
                },
            )
        };
        let find =
            |out: egui::FullOutput, label: &str| {
                out.platform_output
                    .accesskit_update
                    .as_ref()
                    .and_then(|update| {
                        update.nodes.iter().rev().find_map(|(_, n)| {
                            (n.label() == Some(label)).then(|| n.bounds()).flatten()
                        })
                    })
                    .map(|r| Pos2::new(((r.x0 + r.x1) * 0.5) as f32, ((r.y0 + r.y1) * 0.5) as f32))
                    .or_else(|| {
                        out.shapes.iter().rev().find_map(|s| {
                            if let egui::Shape::Text(t) = &s.shape {
                                (t.galley.job.text == label)
                                    .then(|| Rect::from_min_size(t.pos, t.galley.size()).center())
                            } else {
                                None
                            }
                        })
                    })
                    .unwrap_or_else(|| panic!("Missing {label}"))
            };
        for _ in 0..3 {
            frame(&mut e, &mut d, &mut h, &mut preview, vec![]);
        }
        let pos = find(
            frame(&mut e, &mut d, &mut h, &mut preview, vec![]),
            "Start endpoint",
        );
        for pressed in [true, false] {
            frame(
                &mut e,
                &mut d,
                &mut h,
                &mut preview,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(e.selected, Some(0));
        assert!(e.area.is_none());
        assert_eq!(d.annotations.len(), 1);
        let pos = find(
            frame(&mut e, &mut d, &mut h, &mut preview, vec![]),
            "Start: Arrow",
        );
        for pressed in [true, false] {
            frame(
                &mut e,
                &mut d,
                &mut h,
                &mut preview,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(d.annotations[0].arrow.start, Endpoint::Triangle);
        assert_eq!(e.selected, Some(0));
        assert!(e.area.is_none());
        assert_eq!(d.annotations.len(), 1);
        for label in ["Line style", "Dash-dot"] {
            for _ in 0..2 {
                frame(&mut e, &mut d, &mut h, &mut preview, vec![]);
            }
            let pos = find(frame(&mut e, &mut d, &mut h, &mut preview, vec![]), label);
            for pressed in [true, false] {
                frame(
                    &mut e,
                    &mut d,
                    &mut h,
                    &mut preview,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        }
        assert_eq!(d.annotations[0].arrow.pattern, Pattern::DashDot);
        assert_eq!(e.selected, Some(0));
        assert!(h.undo(&mut d));
        assert_eq!(d.annotations[0].arrow.pattern, Pattern::Solid);
        assert!(h.undo(&mut d));
        assert!(d.annotations[0].arrow.is_default());
        assert!(!h.can_undo());

        // The same quick strip edits shapes without reintroducing the full inspector.
        d.annotations[0].kind = AnnotationKind::Rectangle;
        d.annotations[0].fill = false;
        let original = d.annotations[0].color;
        e.select(Some(0), &d);
        let mut click =
            |label: &str, e: &mut EditorState, d: &mut Document, h: &mut EditHistory| {
                for _ in 0..3 {
                    frame(e, d, h, &mut preview, vec![]);
                }
                let pos = find(frame(e, d, h, &mut preview, vec![]), label);
                for pressed in [true, false] {
                    frame(
                        e,
                        d,
                        h,
                        &mut preview,
                        vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                }
            };
        for label in ["Fill or outline", "Solid fill", "Border color", "Teal"] {
            click(label, &mut e, &mut d, &mut h);
        }
        assert!(d.annotations[0].fill);
        assert_eq!(&d.annotations[0].color[..3], &[0, 137, 146]);
        assert_eq!(d.annotations[0].shape_fill.unwrap().rgba(), original);
        assert_eq!(e.selected, Some(0));
        assert_eq!(d.annotations.len(), 1);
        assert!(h.undo(&mut d));
        assert!(h.undo(&mut d));
        assert!(!d.annotations[0].fill);
        e.select(Some(0), &d);
        for label in [
            "Fill or outline",
            "Gradient fill",
            "Blue",
            "Add gradient color",
            "Pink",
            "Add gradient color",
            "Violet",
            "Top to bottom",
            "Gradient color 4",
            "White",
        ] {
            click(label, &mut e, &mut d, &mut h);
        }
        use crate::shape_fill::{Direction, Mode, Texture};
        let gradient = d.annotations[0].shape_fill.unwrap();
        assert_eq!(gradient.mode, Mode::Gradient);
        assert_eq!(gradient.stops, 4);
        assert_eq!(gradient.direction, Direction::Down);
        assert_eq!(
            gradient.colors,
            [COLORS[1].1, COLORS[5].1, COLORS[4].1, [255; 3]]
        );
        for label in [
            "Remove selected color",
            "Texture fill",
            "Weave",
            "Background color",
            "Amber",
            "Pattern color",
            "Teal",
            "Outline",
            "Texture fill",
        ] {
            click(label, &mut e, &mut d, &mut h);
        }
        let texture = d.annotations[0].shape_fill.unwrap();
        assert_eq!(texture.mode, Mode::Texture);
        assert_eq!(texture.stops, 3);
        assert_eq!(texture.texture, Texture::Weave);
        assert_eq!(texture.colors[..2], [COLORS[2].1, COLORS[3].1]);
        assert_eq!(d.annotations[0].color, original);
        assert_eq!(d.annotations.len(), 1);
        click("Fill opacity", &mut e, &mut d, &mut h);
        let translucent = d.annotations[0].shape_fill.unwrap();
        assert!((120..=135).contains(&translucent.opacity));
        assert_eq!(d.annotations[0].color, original);
        click("Border color", &mut e, &mut d, &mut h);
        click("Border opacity", &mut e, &mut d, &mut h);
        assert!((120..=135).contains(&d.annotations[0].color[3]));
        assert_eq!(d.annotations[0].shape_fill, Some(translucent));
        d.annotations[0].kind = AnnotationKind::Prism;
        d.annotations[0].shape_angle = 35_000;
        d.annotations[0].view_3d = crate::shape_3d::View {
            projected: true,
            tilt: 24,
            turn: -38,
        };
        e.select(Some(0), &d);
        let before = d.edit_state();
        h = EditHistory::new(before.clone());
        click("Rotate shape", &mut e, &mut d, &mut h);
        click("Tilt up or down", &mut e, &mut d, &mut h);
        assert!(d.annotations[0].view_3d.tilt.abs() <= 2);
        assert_eq!(d.annotations[0].view_3d.turn, -38);
        click("Turn left or right", &mut e, &mut d, &mut h);
        assert!(d.annotations[0].view_3d.turn.abs() <= 2);
        assert_eq!(d.annotations[0].shape_angle, 35_000);
        click("Reset shape rotation", &mut e, &mut d, &mut h);
        assert_eq!(d.annotations[0].shape_angle, 0);
        assert_eq!(d.annotations[0].shape_fill, Some(translucent));
        while h.undo(&mut d) {}
        assert_eq!(d.edit_state(), before);

        egui::Popup::close_all(&ctx);
        let mut arrow = e.new_annotation(AnnotationKind::Arrow, Point { x: 100., y: 160. });
        arrow.end = Point { x: 360., y: 100. };
        arrow.shape_angle = 35_000;
        d.annotations[0] = arrow;
        e.select(Some(0), &d);
        let before = d.edit_state();
        h = EditHistory::new(before.clone());
        click("Rotate arrow", &mut e, &mut d, &mut h);
        click("Arrow angle", &mut e, &mut d, &mut h);
        assert!(d.annotations[0].shape_angle.abs() < 2_000);
        click("Reset arrow rotation", &mut e, &mut d, &mut h);
        assert_eq!(d.annotations[0].shape_angle, 0);
        while h.undo(&mut d) {}
        assert_eq!(d.edit_state(), before);

        // Opening Rotate must leave a connector intact until the user detaches it.
        egui::Popup::close_all(&ctx);
        let mut target = e.new_annotation(AnnotationKind::Rectangle, Point { x: 400., y: 80. });
        target.end = Point { x: 500., y: 180. };
        d.annotations.push(target);
        let id = crate::connectors::ensure_id(&mut d, 1);
        d.annotations[0].shape_angle = 0;
        d.annotations[0].arrow.connection = Some(crate::connectors::Connection {
            start: None,
            end: Some(id),
        });
        crate::connectors::sync(&mut d);
        e.select(Some(0), &d);
        let before = d.edit_state();
        h = EditHistory::new(before.clone());
        click("Rotate arrow", &mut e, &mut d, &mut h);
        assert_eq!(d.edit_state(), before);
        click("Detach endpoints to rotate", &mut e, &mut d, &mut h);
        assert!(d.annotations[0].arrow.connection.is_none());
        assert!(h.undo(&mut d));
        assert_eq!(d.edit_state(), before);
    }

    #[test]
    #[ignore = "Writes a disposable visual review project"]
    fn write_object_properties_review_fixture() {
        let e = EditorState::default();
        let mut d = document();
        for (kind, start, end) in [
            (AnnotationKind::Arrow, [70., 140.], [410., 75.]),
            (AnnotationKind::Rectangle, [440., 70.], [630., 190.]),
            (AnnotationKind::Text, [70., 220.], [350., 270.]),
            (AnnotationKind::Callout, [410., 250.], [650., 360.]),
            (AnnotationKind::Step, [60., 350.], [120., 410.]),
            (AnnotationKind::Highlighter, [160., 375.], [350., 410.]),
        ] {
            let mut a = e.new_annotation(
                kind,
                Point {
                    x: start[0],
                    y: start[1],
                },
            );
            a.end = Point {
                x: end[0],
                y: end[1],
            };
            if kind == AnnotationKind::Text {
                a.text = "Click to style".into();
            }
            if kind == AnnotationKind::Callout {
                a.text = "Editable callout".into();
                a.tail = Some(Point { x: 380., y: 430. });
            }
            if kind == AnnotationKind::Highlighter {
                a.color = [255, 215, 0, 100];
            }
            d.annotations.push(a);
        }
        let dir = std::path::Path::new("/tmp/myimage-properties-review");
        std::fs::create_dir_all(dir).unwrap();
        crate::document::save_project(&d, &dir.join("Objects.myimage")).unwrap();
        crate::render::flatten(&d)
            .unwrap()
            .save(dir.join("Objects.png"))
            .unwrap();
    }
}
