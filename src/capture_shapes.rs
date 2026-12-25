//! Outlines belong to one still capture region, never to a capture preference.
use super::{
    CAPTURE_ACCENT, CAPTURE_GUIDE_STROKES, FourCorners, RegionDrag, capture_icon,
    paint_capture_outline,
};
use crate::{
    appearance::{self, Icon},
    document::Point,
    selection::{self, CaptureRegion},
    tooltip::TooltipExt as _,
};
use eframe::egui::{self, Color32, Event, PointerButton, Pos2, Rect, Stroke, Vec2};
use std::sync::Arc;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Rectangle,
    Ellipse,
    Corners,
    Lasso,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Corners => "Four corners",
            Self::Lasso => "Lasso",
        }
    }

    fn icon(self, painter: &egui::Painter, at: Pos2, ink: Color32, size: f32) {
        let stroke = Stroke::new(1.6, ink);
        let frame = Rect::from_center_size(at, Vec2::new(size, size * 0.72));
        match self {
            Self::Rectangle => {
                painter.rect_stroke(frame, 2, stroke, egui::StrokeKind::Inside);
            }
            Self::Ellipse => {
                painter.add(egui::Shape::ellipse_stroke(at, frame.size() * 0.5, stroke));
            }
            Self::Corners => appearance::icon(painter, at, Icon::FourCorners, ink, size),
            Self::Lasso => {
                let arc = (0..=36)
                    .map(|i| {
                        let a = std::f32::consts::TAU * i as f32 / 36.;
                        at + Vec2::new(a.cos() * 0.47, a.sin() * 0.32 - 0.1) * size
                    })
                    .collect::<Vec<_>>();
                painter.add(egui::Shape::closed_line(arc, stroke));
                painter.circle_stroke(at + Vec2::new(-0.2, 0.21) * size, size * 0.11, stroke);
                painter.line_segment(
                    [
                        at + Vec2::new(-0.16, 0.31) * size,
                        at + Vec2::new(0.06, 0.48) * size,
                    ],
                    stroke,
                );
            }
        }
    }
}

// Keep each edited outline when switching back and forth in the same box.
#[derive(Default)]
pub(crate) struct ShapeDraft {
    pub(super) kind: Kind,
    pub(super) corners: Option<FourCorners>,
    lasso: Vec<Point>,
    tracing: Option<Vec<Pos2>>,
    redraw: bool,
    preview: Option<(Rect, Arc<egui::Mesh>)>,
}

impl ShapeDraft {
    pub(super) fn choose(&mut self, kind: Kind, rect: Rect) {
        self.kind = kind;
        if kind == Kind::Corners {
            self.corners
                .get_or_insert_with(|| FourCorners::new(Some(rect)));
        }
        self.tracing = None;
        self.redraw = false;
    }

    pub(super) fn picker(&mut self, ui: &mut egui::Ui, rect: Rect, palette: appearance::Palette) {
        let button = ui.add_sized([92., 30.], egui::Button::new("      Shape  ▾"));
        button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Shape"));
        self.kind.icon(
            ui.painter(),
            button.rect.left_center() + Vec2::new(15., 0.),
            palette.ink,
            16.,
        );
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(310.)
            .frame(
                egui::Frame::popup(ui.style())
                    .fill(palette.surface)
                    .stroke(Stroke::new(1., palette.border)),
            )
            .show(|ui| {
                ui.set_width(296.);
                crate::capture_panel::menu_hint(
                    ui,
                    "Selection shape",
                    "Choose the outline of this region.",
                );
                ui.spacing_mut().item_spacing.x = 3.;
                ui.horizontal(|ui| {
                    for kind in [Kind::Rectangle, Kind::Ellipse, Kind::Corners, Kind::Lasso] {
                        let selected = self.kind == kind;
                        let font = egui::FontId::proportional(12.);
                        let galley =
                            ui.painter()
                                .layout_no_wrap(kind.label().into(), font, palette.ink);
                        let size = Vec2::new((galley.size().x + 16.).max(64.), 54.);
                        let (tile, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                true,
                                selected,
                                kind.label(),
                            )
                        });
                        let fill = if selected {
                            palette.surface.lerp_to_gamma(palette.accent, 0.28)
                        } else if response.hovered() || response.has_focus() {
                            palette.cream
                        } else {
                            Color32::TRANSPARENT
                        };
                        let p = ui.painter();
                        p.rect_filled(tile, 7, fill);
                        if selected || response.has_focus() {
                            p.rect_stroke(
                                tile,
                                7,
                                Stroke::new(1.3, palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                        kind.icon(p, tile.center_top() + Vec2::new(0., 17.), palette.ink, 21.);
                        p.galley(
                            tile.center_bottom()
                                - Vec2::new(galley.size().x / 2., galley.size().y + 6.),
                            galley,
                            palette.ink,
                        );
                        if response.clicked() {
                            self.choose(kind, rect);
                            ui.close();
                        }
                    }
                });
            });
        button.hover_hint(format!("Shape · {}", self.kind.label()));
        if self.kind == Kind::Lasso
            && !self.lasso.is_empty()
            && capture_icon(ui, "Redraw lasso", Icon::Pencil, self.redraw).clicked()
        {
            self.redraw = !self.redraw;
        }
    }

    pub(super) fn editing(&self) -> bool {
        self.tracing.is_some()
            || (self.kind == Kind::Corners
                && self.corners.as_ref().is_some_and(FourCorners::is_dragging))
    }

    fn needs_trace(&self) -> bool {
        self.kind == Kind::Lasso && (self.lasso.is_empty() || self.redraw)
    }

    pub(super) fn ready(&self, bounds: Rect, size: [u32; 2]) -> bool {
        !self.editing()
            && !self.needs_trace()
            && (self.kind != Kind::Corners
                || self
                    .corners
                    .as_ref()
                    .is_some_and(|c| c.selection(bounds, size).is_some()))
    }

    pub(super) fn output(&self, rect: Rect, bounds: Rect, size: [u32; 2]) -> Option<CaptureRegion> {
        if !self.ready(bounds, size) {
            return None;
        }
        let canvas = selection::selection_to_pixels(
            (rect.min - bounds.min).into(),
            (rect.max - bounds.min).into(),
            bounds.size().into(),
            size,
        )?;
        Some(match self.kind {
            Kind::Rectangle => CaptureRegion::Rectangle(canvas),
            Kind::Ellipse => CaptureRegion::Ellipse(canvas),
            Kind::Corners => {
                CaptureRegion::FourCorners(self.corners.as_ref()?.selection(bounds, size)?)
            }
            Kind::Lasso => CaptureRegion::Lasso(canvas, self.lasso.clone()),
        })
    }

    pub(super) fn cursor(&self, drag: &RegionDrag, at: Pos2) -> egui::CursorIcon {
        if self.needs_trace() {
            return egui::CursorIcon::Crosshair;
        }
        if self.kind == Kind::Corners
            && let Some(c) = &self.corners
            && c.handles(at)
        {
            return c.cursor(at);
        }
        drag.cursor(at)
    }

    pub(super) fn hint(&self, bounds: Rect, size: [u32; 2]) -> Option<&'static str> {
        match self.kind {
            Kind::Rectangle => None,
            Kind::Ellipse => {
                Some("Drag an edge to resize · Shift-drag a corner for a circle · Enter captures")
            }
            Kind::Corners => self
                .corners
                .as_ref()
                .map(|c| c.hint(c.selection(bounds, size).is_some())),
            Kind::Lasso if self.needs_trace() => {
                Some("Trace inside the region · Release to close the outline")
            }
            Kind::Lasso => Some("Drag to move · Redraw lasso to trace again · Enter captures"),
        }
    }

    fn finish_trace(&mut self, rect: Rect, pos: Pos2) {
        let Some(mut points) = self.tracing.take() else {
            return;
        };
        points.push(rect.clamp(pos));
        // Reject clicks and straight lines, but allow concave and crossing outlines.
        let Some(&far) = points.iter().max_by(|a, b| {
            a.distance_sq(points[0])
                .total_cmp(&b.distance_sq(points[0]))
        }) else {
            return;
        };
        let d = far - points[0];
        if d.length() < 2.
            || !points
                .iter()
                .any(|&p| d.rot90().dot(p - points[0]).abs() >= d.length())
        {
            return;
        }
        self.lasso = points
            .into_iter()
            .map(|p| {
                let v = (p - rect.min) / rect.size();
                Point { x: v.x, y: v.y }
            })
            .collect();
        self.preview = None;
        self.redraw = false;
    }

    // Return true when this event belongs to a shape handle or a freehand
    // stroke. All other events continue through the normal move/resize path.
    fn edit(&mut self, event: &Event, rect: Rect, bounds: Rect, bar: Rect) -> bool {
        if self.kind == Kind::Corners
            && let Some(c) = &mut self.corners
        {
            let handle = matches!(event, Event::PointerButton{pos,pressed:true,button:PointerButton::Primary,..} if c.handles(*pos));
            if handle
                || c.is_dragging()
                || matches!(
                    event,
                    Event::Key {
                        key: egui::Key::Backspace,
                        ..
                    }
                )
            {
                c.update(std::slice::from_ref(event), bounds, bar);
                return true;
            }
        }
        if !self.needs_trace() {
            return false;
        }
        match *event {
            Event::PointerButton {
                button: PointerButton::Primary,
                pressed: true,
                pos,
                ..
            } if rect.contains(pos) && !bar.contains(pos) => {
                self.tracing = Some(vec![pos]);
                true
            }
            Event::PointerMoved(pos) => {
                let Some(points) = &mut self.tracing else {
                    return false;
                };
                let at = rect.clamp(pos);
                if points.len() < 8192 && points.last().is_none_or(|p| p.distance_sq(at) >= 1.) {
                    points.push(at)
                }
                true
            }
            Event::PointerButton {
                button: PointerButton::Primary,
                pressed: false,
                pos,
                ..
            } if self.tracing.is_some() => {
                self.finish_trace(rect, pos);
                true
            }
            Event::WindowFocused(false) | Event::PointerGone => {
                self.tracing = None;
                false
            }
            _ => false,
        }
    }

    pub(super) fn update(
        &mut self,
        drag: &mut RegionDrag,
        event: &Event,
        bounds: Rect,
        bar: Rect,
        windows: &[(u32, Rect)],
        shift: bool,
    ) {
        if !drag.active
            && let Some(rect) = drag.bounds()
            && self.edit(event, rect, bounds, bar)
        {
            return;
        }
        if let Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            ..
        } = event
            && bounds.contains(*pos)
            && !bar.contains(*pos)
            && drag.bounds().is_none_or(|r| !r.expand(7.).contains(*pos))
        {
            *self = Self::default();
        }
        let adjusted = if self.kind == Kind::Ellipse && shift {
            circle_drag(event, drag, bounds)
        } else {
            None
        };
        drag.update_smart_region(
            std::slice::from_ref(adjusted.as_ref().unwrap_or(event)),
            bounds,
            bar,
            windows,
        );
        if let Some(frame) = drag.bounds()
            && let Some(c) = &mut self.corners
        {
            c.reframe(frame);
        }
    }
}

fn circle_drag(event: &Event, drag: &RegionDrag, bounds: Rect) -> Option<Event> {
    let (_, rect, [left, right, top, bottom]) = drag.adjustment?;
    if !(left || right) || !(top || bottom) {
        return None;
    }
    let mut event = event.clone();
    let pos = match &mut event {
        Event::PointerMoved(p)
        | Event::PointerButton {
            pressed: false,
            pos: p,
            ..
        } => p,
        _ => return None,
    };
    let anchor = Pos2::new(
        if left { rect.right() } else { rect.left() },
        if top { rect.bottom() } else { rect.top() },
    );
    let max_x = if left {
        anchor.x - bounds.left()
    } else {
        bounds.right() - anchor.x
    };
    let max_y = if top {
        anchor.y - bounds.top()
    } else {
        bounds.bottom() - anchor.y
    };
    let side = (*pos - anchor)
        .abs()
        .min_elem()
        .min(max_x)
        .min(max_y)
        .max(1.);
    *pos = anchor
        + Vec2::new(
            if left { -side } else { side },
            if top { -side } else { side },
        );
    Some(event)
}

pub(super) struct Preview<'a> {
    pub painter: &'a egui::Painter,
    pub bounds: Rect,
    pub texture: egui::TextureId,
    pub size: [u32; 2],
    pub pointer: Option<Pos2>,
}

impl Preview<'_> {
    fn uv(&self, p: Pos2) -> Pos2 {
        ((p - self.bounds.min) / self.bounds.size()).to_pos2()
    }
    fn uv_rect(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.uv(r.min), self.uv(r.max))
    }
    fn outline(&self, path: Vec<Pos2>, closed: bool) {
        if path.len() < 2 {
            return;
        }
        for stroke in [CAPTURE_GUIDE_STROKES[0], Stroke::new(1.8, CAPTURE_ACCENT)] {
            self.painter.add(if closed {
                egui::Shape::closed_line(path.clone(), stroke)
            } else {
                egui::Shape::line(path.clone(), stroke)
            });
        }
    }

    fn ellipse(&self, rect: Rect) {
        let mut mesh = egui::Mesh::with_texture(self.texture);
        let mut points = Vec::with_capacity(128);
        for i in 0..128 {
            let a = std::f32::consts::TAU * i as f32 / 128.;
            let pos = rect.center() + Vec2::angled(a) * rect.size() * 0.5;
            points.push(pos);
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: self.uv(pos),
                color: Color32::WHITE,
            });
            if i >= 2 {
                mesh.indices.extend([0, i - 1, i]);
            }
        }
        self.painter.add(egui::Shape::mesh(mesh));
        self.outline(points, true);
    }

    fn lasso(&self, shape: &mut ShapeDraft, rect: Rect) {
        if let Some(path) = &shape.tracing {
            self.outline(path.clone(), false);
        } else if !shape.lasso.is_empty() {
            // Reuse the editor's even/odd rule, including cut-ins and holes.
            // Only rebuild the textured strips when the outline or box changes.
            if shape.preview.as_ref().is_none_or(|(r, _)| *r != rect) {
                let mut mesh = egui::Mesh::with_texture(self.texture);
                let w = rect.width().ceil() as u32;
                let h = rect.height().ceil() as u32;
                let frame = [0, 0, i64::from(w), i64::from(h)];
                let scale = rect.size() / Vec2::new(w as f32, h as f32);
                for y in 0..h {
                    for (l, r) in crate::area_pixels::spans(&shape.lasso, frame, y, 0, w) {
                        let line = Rect::from_min_max(
                            rect.min + Vec2::new(l as f32, y as f32) * scale,
                            rect.min + Vec2::new(r as f32, (y + 1) as f32) * scale,
                        );
                        mesh.add_rect_with_uv(line, self.uv_rect(line), Color32::WHITE);
                    }
                }
                shape.preview = Some((rect, Arc::new(mesh)));
            }
            if let Some((_, mesh)) = &shape.preview {
                self.painter.add(egui::Shape::mesh(mesh.clone()));
            }
            self.outline(
                shape
                    .lasso
                    .iter()
                    .map(|p| rect.min + Vec2::new(p.x, p.y) * rect.size())
                    .collect(),
                true,
            );
        }
    }

    pub(super) fn paint(&self, rect: Rect, shape: &mut ShapeDraft, active: bool) {
        let p = self.painter;
        match shape.kind {
            Kind::Rectangle => {
                p.image(self.texture, rect, self.uv_rect(rect), Color32::WHITE);
                paint_capture_outline(p, rect, false);
            }
            Kind::Ellipse => self.ellipse(rect),
            Kind::Lasso => self.lasso(shape, rect),
            Kind::Corners => {
                if let Some(c) = &shape.corners {
                    c.paint(
                        p,
                        self.bounds,
                        self.texture,
                        active,
                        self.pointer.filter(|_| active),
                        c.selection(self.bounds, self.size).is_some(),
                    );
                }
                return;
            }
        }
        if shape.kind != Kind::Rectangle && (active || shape.needs_trace()) {
            p.extend(egui::Shape::dashed_line(
                &[
                    rect.left_top(),
                    rect.right_top(),
                    rect.right_bottom(),
                    rect.left_bottom(),
                    rect.left_top(),
                ],
                CAPTURE_GUIDE_STROKES[1],
                5.,
                4.,
            ));
        }
        if active && !shape.needs_trace() {
            for point in [
                rect.left_top(),
                rect.right_top(),
                rect.left_bottom(),
                rect.right_bottom(),
                rect.center_top(),
                rect.center_bottom(),
                rect.left_center(),
                rect.right_center(),
            ] {
                p.circle_filled(point, 4., Color32::WHITE);
                p.circle_stroke(
                    point,
                    4.,
                    Stroke::new(1., appearance::palette(p.ctx()).accent),
                );
            }
        }
    }
}
