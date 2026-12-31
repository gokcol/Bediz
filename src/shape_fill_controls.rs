//! Shared by the floating shape toolbar and Styles. Only the current fill
//! reveals its extra controls. No extra tool, modal or separate fill layer.
use super::*;
use crate::appearance;
use crate::shape_fill::{Direction, Mode, ShapeFill, Texture};

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn preview(ui: &egui::Ui, rect: Rect, stroke: [u8; 4], fill: Option<ShapeFill>) {
    let p = appearance::palette(ui.ctx());
    let [r, g, b, a] = stroke;
    let painter = ui.painter();
    let border = Color32::from_rgba_unmultiplied(r, g, b, a);
    let inside = rect.shrink(1.8);
    if a < 255 || fill.is_some_and(|f| f.opacity < 255) {
        paint_transparency_grid(painter, rect, rect.min, 4., [205, 242]);
    }
    if let Some(brush) = fill {
        let mut mesh = egui::Mesh::default();
        mesh.add_colored_rect(inside, Color32::WHITE);
        brush.decorate(ui.ctx(), &mut mesh, inside);
        painter.add(egui::Shape::mesh(mesh));
    }
    painter.rect_stroke(rect, 2, Stroke::new(2_f32, border), StrokeKind::Inside);
    painter.rect_stroke(
        rect.expand(0.5),
        2,
        Stroke::new(0.7_f32, p.muted.gamma_multiply(0.55)),
        StrokeKind::Outside,
    );
}

fn choice(
    ui: &mut egui::Ui,
    name: &str,
    selected: bool,
    width: f32,
    paint: impl FnOnce(&egui::Ui, Rect),
) -> bool {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(width, 31.), Sense::click());
    r.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            name,
        )
    });
    let p = appearance::palette(ui.ctx());
    appearance::satin_button(ui, rect, &r, selected, p.accent);
    if selected {
        ui.painter()
            .rect_stroke(rect, 6, Stroke::new(1_f32, p.accent), StrokeKind::Inside);
    }
    paint(
        ui,
        Rect::from_center_size(rect.center(), Vec2::new((width - 11.).min(31.), 17.)),
    );
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint(name)
        .clicked()
}

fn modes(ui: &mut egui::Ui, border: [u8; 4], enabled: &mut bool, brush: &mut ShapeFill) {
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 3. * ui.spacing().item_spacing.x) / 4.;
        for (name, mode) in [
            ("Outline", None),
            ("Solid fill", Some(Mode::Solid)),
            ("Gradient fill", Some(Mode::Gradient)),
            ("Texture fill", Some(Mode::Texture)),
        ] {
            let sample = mode.map(|mode| ShapeFill { mode, ..*brush });
            if choice(
                ui,
                name,
                mode == enabled.then_some(brush.mode),
                w,
                |ui, r| preview(ui, r, border, sample),
            ) {
                *enabled = mode.is_some();
                if let Some(m) = mode {
                    brush.mode = m;
                }
            }
        }
    });
}

fn color_controls(
    ui: &mut egui::Ui,
    color: &mut [u8; 3],
    alpha: &mut u8,
    quick: bool,
    label: &str,
) {
    ui.push_id(label, |ui| {
        if quick {
            // An egui color popup would dismiss the containing quick popup.
            // Keep custom RGB input inline and accessible on touch screens.
            let initial = *color;
            let custom_id = ui.id().with("rgb");
            let mut custom = ui
                .data(|d| d.get_temp::<bool>(custom_id))
                .unwrap_or_default();
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 8. * ui.spacing().item_spacing.x) / 9.;
                for (name, swatch) in COLORS {
                    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 24.), Sense::click());
                    let selected = *color == swatch;
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            selected,
                            name,
                        )
                    });
                    let p = appearance::palette(ui.ctx());
                    ui.painter().circle(
                        rect.center(),
                        8.,
                        rgb(swatch),
                        Stroke::new(0.7_f32, p.border),
                    );
                    if selected || r.hovered() {
                        ui.painter().circle_stroke(
                            rect.center(),
                            10.,
                            Stroke::new(1.4_f32, if selected { p.accent } else { p.muted }),
                        );
                    }
                    if r.hover_hint(name).clicked() {
                        *color = swatch;
                    }
                }
                let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 24.), Sense::click());
                r.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        custom,
                        "Custom color",
                    )
                });
                for i in 0..12 {
                    let ink = Color32::from(egui::ecolor::Hsva::new(i as f32 / 12., 0.8, 0.98, 1.));
                    ui.painter().circle_filled(
                        rect.center() + Vec2::angled(i as f32 * std::f32::consts::TAU / 12.) * 6.5,
                        2.8,
                        ink,
                    );
                }
                if r.hover_hint("Custom color").clicked() {
                    custom = !custom;
                    ui.data_mut(|d| d.insert_temp(custom_id, custom));
                }
            });
            if custom {
                ui.horizontal(|ui| {
                    ui.spacing_mut().button_padding.x = 4.;
                    for (channel, component) in ["R ", "G ", "B "].into_iter().zip(color.iter_mut())
                    {
                        ui.add(
                            egui::DragValue::new(component)
                                .prefix(channel)
                                .range(0..=255),
                        );
                    }
                });
                crate::color_picker::recents(ui, color);
            }
            crate::color_picker::track(ui, custom_id.with("pending"), *color, initial != *color);
        } else {
            let mut rgba = [color[0], color[1], color[2], *alpha];
            if palette(ui, &mut rgba) {
                color.copy_from_slice(&rgba[..3]);
                *alpha = rgba[3];
            }
        }
        ui.horizontal(|ui| {
            ui.weak("Opacity");
            ui.spacing_mut().slider_width = (ui.available_width() - 78.).clamp(55., 165.);
            let mut percent = (u16::from(*alpha) * 100 + 127) / 255;
            if appearance::value_slider(ui, &mut percent, 0..=100, label, "%").changed() {
                *alpha = ((percent * 255 + 50) / 100) as u8;
            }
        });
    });
}

fn stop_button(ui: &mut egui::Ui, name: &str, enabled: bool, add: bool) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, r) = ui.allocate_exact_size(Vec2::splat(26.), Sense::click());
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name)
        });
        let p = appearance::palette(ui.ctx());
        let ink = appearance::satin_button(ui, rect, &r, false, p.accent);
        let c = rect.center();
        ui.painter().rect_stroke(
            rect.shrink(1.),
            6,
            Stroke::new(1_f32, p.border),
            StrokeKind::Inside,
        );
        for d in [Vec2::X, Vec2::Y].into_iter().take(if add { 2 } else { 1 }) {
            ui.painter()
                .line_segment([c - d * 5., c + d * 5.], Stroke::new(1.6_f32, ink));
        }
        r.hover_hint(name).clicked()
    })
    .inner
}

fn stops(ui: &mut egui::Ui, brush: &mut ShapeFill) -> usize {
    let id = ui.id().with(("active stop", brush.mode));
    let n = brush.count();
    let mut active = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0).min(n - 1);
    let gradient = brush.mode == Mode::Gradient;
    ui.horizontal(|ui| {
        let p = appearance::palette(ui.ctx());
        let w = ui.available_width()
            - if gradient {
                2. * (26. + ui.spacing().item_spacing.x)
            } else {
                0.
            };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 30.), Sense::hover());
        let rail = rect.shrink2(Vec2::new(14., 10.));
        let mut mesh = egui::Mesh::default();
        mesh.add_colored_rect(rail, Color32::WHITE);
        ShapeFill {
            direction: Direction::Right,
            opacity: 255,
            ..*brush
        }
        .decorate(ui.ctx(), &mut mesh, rail);
        ui.painter().add(egui::Shape::mesh(mesh));
        for (i, &color) in brush.colors[..n].iter().enumerate() {
            let c = rail
                .left_center()
                .lerp(rail.right_center(), i as f32 / (n - 1) as f32);
            let r = ui.interact(
                Rect::from_center_size(c, Vec2::splat(27.)),
                id.with(i),
                Sense::click(),
            );
            let name = if gradient {
                format!("Gradient color {}", i + 1)
            } else if i == 0 {
                "Pattern color".into()
            } else {
                "Background color".into()
            };
            r.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    active == i,
                    name.clone(),
                )
            });
            if active == i || r.hovered() || r.has_focus() {
                ui.painter().circle_stroke(
                    c,
                    11.6,
                    Stroke::new(1.8_f32, if active == i { p.accent } else { p.muted }),
                );
            }
            ui.painter()
                .circle(c, 9., rgb(color), Stroke::new(1.5_f32, p.paper));
            ui.painter()
                .circle_stroke(c, 9.5, Stroke::new(0.7_f32, p.border));
            if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                .hover_hint(name)
                .clicked()
            {
                active = i;
            }
        }
        if gradient {
            let remove = stop_button(ui, "Remove selected color", n > 2, false);
            let add = stop_button(ui, "Add gradient color", n < 4, true);
            if remove {
                brush.colors[active..n].rotate_left(1);
                brush.stops -= 1;
                active = active.min(n - 2);
            } else if add {
                active = active.min(n - 2) + 1;
                brush.colors[active..=n].rotate_right(1);
                let (left, right) = (brush.colors[active - 1], brush.colors[active + 1]);
                if [left, right].contains(&brush.colors[active]) {
                    brush.colors[active] = std::array::from_fn(|i| u8::midpoint(left[i], right[i]));
                }
                brush.stops += 1;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, active));
    active
}

fn pattern_controls(ui: &mut egui::Ui, brush: &mut ShapeFill) {
    ui.horizontal(|ui| match brush.mode {
        Mode::Gradient => {
            let w = (ui.available_width() - 3. * ui.spacing().item_spacing.x) / 4.;
            for (d, name) in Direction::ALL {
                if choice(ui, name, brush.direction == d, w, |ui, r| {
                    preview(
                        ui,
                        r,
                        [145, 153, 170, 255],
                        Some(ShapeFill {
                            direction: d,
                            opacity: 255,
                            ..*brush
                        }),
                    );
                }) {
                    brush.direction = d;
                }
            }
        }
        Mode::Texture => {
            let w = (ui.available_width() - 4. * ui.spacing().item_spacing.x) / 5.;
            for (texture, name) in Texture::ALL {
                if choice(ui, name, brush.texture == texture, w, |ui, r| {
                    preview(
                        ui,
                        r,
                        [145, 153, 170, 255],
                        Some(ShapeFill { texture, ..*brush }),
                    );
                }) {
                    brush.texture = texture;
                }
            }
        }
        Mode::Solid => {}
    });
}

impl EditorState {
    fn shape_brush(&self) -> ShapeFill {
        self.shape_fill.unwrap_or_else(|| {
            // A new interior starts opaque even if the border is invisible.
            // Existing one-color projects keep their original alpha.
            let mut color = self.color;
            if !self.fill {
                color[3] = 255;
            }
            ShapeFill::solid(color)
        })
    }

    pub(super) fn shape_border_controls(&mut self, ui: &mut egui::Ui, quick: bool) -> bool {
        let old = self.color;
        let mut rgb = [old[0], old[1], old[2]];
        color_controls(ui, &mut rgb, &mut self.color[3], quick, "Border opacity");
        self.color[..3].copy_from_slice(&rgb);
        if old != self.color && self.fill {
            self.shape_fill.get_or_insert_with(|| ShapeFill::solid(old));
        }
        old != self.color
    }

    pub(super) fn shape_fill_controls(&mut self, ui: &mut egui::Ui, quick: bool) -> bool {
        let mut brush = self.shape_brush();
        let before = (self.fill, brush);
        ui.push_id("shape fill", |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4., 5.);
            ui.spacing_mut().interact_size.y = 24.;
            modes(ui, self.color, &mut self.fill, &mut brush);
            if self.fill {
                let index = if brush.count() > 1 {
                    pattern_controls(ui, &mut brush);
                    stops(ui, &mut brush)
                } else {
                    0
                };
                color_controls(
                    ui,
                    &mut brush.colors[index],
                    &mut brush.opacity,
                    quick,
                    "Fill opacity",
                );
            }
        });
        if before != (self.fill, brush) {
            self.shape_fill = Some(brush);
            return true;
        }
        false
    }

    pub(super) fn quick_fill(&mut self, ui: &mut egui::Ui, placement: QuickProperties) -> bool {
        let brush = self.shape_brush();
        let response = quick_button(ui, "Fill or outline", |ui, r| {
            preview(
                ui,
                r.shrink2(Vec2::new(1., 3.)),
                self.color,
                self.fill.then_some(brush),
            );
        });
        let mut changed = false;
        placement.popup(ui, &response, Vec2::new(254., 220.), |ui| {
            ui.set_width(244.);
            changed = self.shape_fill_controls(ui, true);
        });
        changed
    }
}

pub(super) fn border_icon(ui: &egui::Ui, rect: Rect, stroke: [u8; 4]) {
    let [r, g, b, a] = stroke;
    let rect = rect.shrink(2.);
    if a < 255 {
        paint_transparency_grid(ui.painter(), rect, rect.min, 4., [205, 242]);
    }
    ui.painter().rect_stroke(
        rect,
        4,
        Stroke::new(4_f32, Color32::from_rgba_unmultiplied(r, g, b, a)),
        StrokeKind::Inside,
    );
    ui.painter().rect_stroke(
        rect,
        4,
        Stroke::new(0.75_f32, appearance::palette(ui.ctx()).border),
        StrokeKind::Outside,
    );
}
