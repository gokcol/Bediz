use super::{CAPTURE_ACCENT, CAPTURE_GUIDE_STROKES};
use crate::selection::FourCornerSelection;
use eframe::egui::{self, Color32, Event, PointerButton, Pos2, Rect, Stroke};

#[derive(Default)]
pub(crate) struct FourCorners {
    canvas: Option<Rect>,
    points: Vec<Pos2>,
    dragging: Option<usize>,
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
            dragging: None,
        }
    }

    pub(super) fn canvas(&self) -> Option<Rect> {
        self.canvas
            .or_else(|| (self.points.len() == 4).then(|| Rect::from_points(&self.points)))
    }

    pub(super) fn selection(
        &self,
        bounds: Rect,
        image_size: [u32; 2],
    ) -> Option<FourCornerSelection> {
        let corners: [Pos2; 4] = self.points.as_slice().try_into().ok()?;
        let canvas = self.canvas()?;
        let local = |point: Pos2| [point.x - bounds.left(), point.y - bounds.top()];
        FourCornerSelection::from_view(
            corners.map(local),
            [local(canvas.min), local(canvas.max)],
            [bounds.width(), bounds.height()],
            image_size,
        )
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
        shade: Color32,
        pointer: Option<Pos2>,
        valid: bool,
    ) {
        if valid {
            painter.rect_filled(bounds, 0, shade);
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
        if let Some(canvas) = self.canvas() {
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
                Stroke::new(1.75, CAPTURE_ACCENT),
            ));
        }
        for &point in &self.points {
            painter.circle_filled(point, 4., Color32::WHITE);
            painter.circle_stroke(point, 4., Stroke::new(1., CAPTURE_ACCENT));
        }
    }
}
