use super::{CAPTURE_ACCENT, CAPTURE_GUIDE_STROKES};
use crate::selection::FourCornerSelection;
use eframe::egui::{self, Color32, Event, PointerButton, Pos2, Rect, Stroke};

#[derive(Default)]
pub(crate) struct FourCorners {
    canvas: Option<Rect>,
    points: Vec<Pos2>,
    dragging: Option<usize>,
    straighten: bool,
    level_edge: Option<usize>,
}

impl FourCorners {
    pub(super) fn new(canvas: Option<Rect>) -> Self {
        let points = canvas
            .map(|rect| {
                vec![
                    rect.left_top(),
                    rect.right_top(),
                    rect.right_bottom(),
                    rect.left_bottom(),
                ]
            })
            .unwrap_or_default();
        Self {
            canvas,
            points,
            ..Self::default()
        }
    }

    pub(super) fn canvas(&self) -> Option<Rect> {
        self.canvas
            .or_else(|| (self.points.len() == 4).then(|| Rect::from_points(&self.points)))
    }

    pub(super) fn reframe(&mut self, frame: Rect) {
        if let Some(old) = self.canvas()
            && old != frame
        {
            for p in &mut self.points {
                *p = frame.clamp(frame.min + (*p - old.min) / old.size() * frame.size());
            }
            self.canvas = Some(frame);
        }
    }

    pub(super) fn handles(&self, at: Pos2) -> bool {
        self.points.len() < 4 && self.canvas().is_some_and(|r| r.contains(at))
            || self.handle(at).is_some()
    }

    pub(super) fn selection(
        &self,
        bounds: Rect,
        image_size: [u32; 2],
    ) -> Option<FourCornerSelection> {
        let corners: [Pos2; 4] = self.points.as_slice().try_into().ok()?;
        let canvas = self.canvas()?;
        let local = |point: Pos2| [point.x - bounds.left(), point.y - bounds.top()];
        let selection = FourCornerSelection::from_view(
            corners.map(local),
            [local(canvas.min), local(canvas.max)],
            [bounds.width(), bounds.height()],
            image_size,
        )?;
        Some(if self.straighten {
            selection.align_edge(self.level_edge.unwrap_or_else(|| selection.top_edge()))
        } else {
            selection
        })
    }

    pub(super) fn alignment_menu(
        &mut self,
        ui: &mut egui::Ui,
        bounds: Rect,
        texture: egui::TextureId,
        image_size: [u32; 2],
    ) {
        use crate::tooltip::TooltipExt as _;
        let Some(area) = self.selection(bounds, image_size) else {
            return;
        };
        let button = ui
            .add_sized(
                [60., 30.],
                egui::Button::new("Align ▾").selected(self.straighten),
            )
            .hover_hint("Four-corner alignment");
        egui::Popup::menu(&button)
            .style(crate::capture_panel::popup_style(ui))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(270.)
            .show(|ui| {
                ui.set_width(252.);
                crate::capture_panel::menu_hint(
                    ui,
                    "Alignment",
                    "Keep the angle or level a selected edge.",
                );
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.straighten, false, "Original angle");
                    ui.selectable_value(&mut self.straighten, true, "Auto-straighten");
                });
                let level = self.level_edge.unwrap_or_else(|| area.top_edge());
                let angle = if self.straighten {
                    area.align_edge(level).angle()
                } else {
                    0
                };
                let rotation = crate::rotation::Rotation::new(angle);
                let canvas = area.canvas();
                let canvas = Rect::from_min_size(
                    egui::pos2(canvas.x as f32, canvas.y as f32),
                    egui::vec2(canvas.width as f32, canvas.height as f32),
                );
                let size = rotation.size([canvas.width() as u32, canvas.height() as u32]);
                let source_size = egui::vec2(size[0] as f32, size[1] as f32);
                let (frame, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().max(200.), 108.),
                    egui::Sense::click(),
                );
                let scale = ((frame.width() - 16.) / source_size.x)
                    .min((frame.height() - 16.) / source_size.y);
                let mut mesh = egui::Mesh::with_texture(texture);
                let points = area.corners().map(|[x, y]| {
                    let offset = egui::pos2(x as f32, y as f32) - canvas.center();
                    let pos = frame.center() + rotation.vector(offset) * scale;
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos,
                        uv: egui::pos2(
                            (x / f64::from(image_size[0])) as f32,
                            (y / f64::from(image_size[1])) as f32,
                        ),
                        color: Color32::WHITE,
                    });
                    pos
                });
                let a = points[1] - points[0];
                let b = points[2] - points[1];
                mesh.indices.extend(if a.x * b.y > a.y * b.x {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                });
                let painter = ui.painter();
                painter.rect_filled(frame, 5., crate::appearance::palette(ui.ctx()).navy);
                painter.add(egui::Shape::mesh(mesh));
                painter.add(egui::Shape::closed_line(
                    points.to_vec(),
                    Stroke::new(1_f32, Color32::WHITE),
                ));
                if self.straighten {
                    painter.line_segment(
                        [points[level], points[(level + 1) % 4]],
                        Stroke::new(2_f32, CAPTURE_ACCENT),
                    );
                }
                if response.clicked()
                    && let Some(at) = response.interact_pointer_pos()
                {
                    self.level_edge =
                        (0..4).min_by(|&a, &b| {
                            edge_distance(at, points[a], points[(a + 1) % 4])
                                .total_cmp(&edge_distance(at, points[b], points[(b + 1) % 4]))
                        });
                    self.straighten = true;
                }
                ui.weak("Click an edge to make it the top.");
            });
    }

    fn handle(&self, at: Pos2) -> Option<usize> {
        self.points
            .iter()
            .position(|point| point.distance_sq(at) <= 9. * 9.)
    }

    pub(super) fn cursor(&self, at: Pos2) -> egui::CursorIcon {
        if self.dragging.is_some() {
            egui::CursorIcon::Grabbing
        } else if self.points.len() == 4 && self.handle(at).is_some() {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::Crosshair
        }
    }

    pub(super) fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    pub(super) fn update(&mut self, events: &[Event], bounds: Rect, controls: Rect) {
        let limit = self.canvas.unwrap_or(bounds).intersect(bounds);
        for event in events {
            match *event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } if bounds.contains(pos) && !controls.contains(pos) => {
                    self.dragging = if self.points.len() < 4 && limit.contains(pos) {
                        self.points.push(pos);
                        Some(self.points.len() - 1)
                    } else {
                        self.handle(pos)
                    };
                }
                Event::PointerMoved(pos) => {
                    if let Some(index) = self.dragging {
                        self.points[index] = pos.clamp(limit.min, limit.max);
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    if let Some(index) = self.dragging.take() {
                        self.points[index] = pos.clamp(limit.min, limit.max);
                    }
                }
                Event::WindowFocused(false) | Event::PointerGone => self.dragging = None,
                Event::Key {
                    key: egui::Key::Backspace | egui::Key::Delete,
                    pressed: true,
                    repeat: false,
                    ..
                } if self.dragging.is_none() => {
                    self.points.pop();
                }
                _ => {}
            }
        }
    }

    pub(super) fn hint(&self, valid: bool) -> &'static str {
        match self.points.len() {
            0 => "Click four corners around the outline · Esc cancels",
            1..=3 => "Continue around the outline · Backspace removes the last corner",
            _ if valid => {
                "Drag corners to refine · Enter captures · Shaded area becomes transparent"
            }
            _ => "Arrange the four corners around the outline · Backspace removes the last corner",
        }
    }

    pub(super) fn paint(
        &self,
        painter: &egui::Painter,
        bounds: Rect,
        texture: egui::TextureId,
        active: bool,
        pointer: Option<Pos2>,
        valid: bool,
    ) {
        if valid {
            let mut mesh = egui::Mesh::with_texture(texture);
            mesh.vertices
                .extend(self.points.iter().map(|&pos| egui::epaint::Vertex {
                    pos,
                    uv: ((pos - bounds.min) / bounds.size()).to_pos2(),
                    color: Color32::WHITE,
                }));
            let first = self.points[1] - self.points[0];
            let second = self.points[2] - self.points[1];
            let winding = first.x * second.y - first.y * second.x;
            mesh.indices.extend(if winding > 0. {
                [0, 1, 2, 0, 2, 3]
            } else {
                [0, 2, 1, 0, 3, 2]
            });
            painter.add(egui::Shape::mesh(mesh));
        }
        if active && let Some(canvas) = self.canvas() {
            painter.extend(egui::Shape::dashed_line(
                &[
                    canvas.left_top(),
                    canvas.right_top(),
                    canvas.right_bottom(),
                    canvas.left_bottom(),
                    canvas.left_top(),
                ],
                CAPTURE_GUIDE_STROKES[1],
                5.,
                4.,
            ));
        }
        let mut outline = self.points.clone();
        if outline.len() == 4 {
            outline.push(outline[0]);
        } else if !outline.is_empty()
            && let Some(pointer) = pointer
        {
            outline.push(pointer);
        }
        if outline.len() >= 2 {
            painter.add(egui::Shape::line(outline.clone(), CAPTURE_GUIDE_STROKES[0]));
            painter.add(egui::Shape::line(
                outline,
                Stroke::new(1.75_f32, CAPTURE_ACCENT),
            ));
        }
        if !active {
            return;
        }
        for &point in &self.points {
            painter.circle_filled(point, 4., Color32::WHITE);
            painter.circle_stroke(point, 4., Stroke::new(1_f32, CAPTURE_ACCENT));
        }
    }
}

fn edge_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let edge = b - a;
    let t = ((p - a).dot(edge) / edge.length_sq().max(f32::EPSILON)).clamp(0., 1.);
    p.distance_sq(a + t * edge)
}
