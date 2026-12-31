//! Build region outlines in displayed pixels, then store the same normalized
//! source-space mask used by Lasso, the clipboard and reversible pixel edits.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RegionShape {
    Rectangle,
    Ellipse,
    Polygon,
    Lasso,
}

impl RegionShape {
    pub(super) fn hint(self) -> &'static str {
        match self {
            Self::Rectangle => "Drag a box from the image or its margin.",
            Self::Ellipse => "Drag an oval. Hold Shift to draw a circle.",
            Self::Polygon => {
                "Click each point. Close at the first point, double-click or press Enter."
            }
            Self::Lasso => "Drag a freehand outline around the pixels to select.",
        }
    }
}

fn region_mask(vertices: &[Point], document: &Document) -> Option<(Rect, Vec<Point>)> {
    let v = document.geometry.view_rect(original_size(document));
    let visible = Rect::from_min_size(
        egui::pos2(v.x as f32, v.y as f32),
        egui::vec2(v.width as f32, v.height as f32),
    );
    let mut bounds = Rect::NOTHING;
    for p in vertices {
        bounds.extend_with(point(*p));
    }
    if !bounds.is_positive() || !bounds.intersect(visible).is_positive() {
        return None;
    }
    let rect = Rect::from_min_max(bounds.min.floor(), bounds.max.ceil()).intersect(visible);
    let points: Vec<_> = vertices
        .iter()
        .map(|p| from_pos(((point(*p) - bounds.min) / bounds.size()).to_pos2()))
        .collect();
    let points = fill_tool::remap_mask(&points, bounds, rect).ok()?;
    if points.len() > crate::document::MAX_STROKE_POINTS {
        return None;
    }
    // A clipped outline must never turn into an empty (= rectangular) mask.
    let a = point(points[0]);
    let direction = points
        .iter()
        .map(|p| point(*p) - a)
        .find(|v| *v != Vec2::ZERO)?;
    if !points
        .iter()
        .any(|p| (point(*p) - a).dot(direction.rot90()).abs() > f32::EPSILON)
    {
        return None;
    }
    Some((rect, points))
}

impl EditorState {
    pub(super) fn prepare_region(&mut self) {
        let active = self.selected.or(self.region_scope.active);
        self.deselect_pixels();
        self.region_scope = region_scope::RegionScope::for_region(active);
    }

    pub(super) fn ellipse_selection(
        &mut self,
        start: Point,
        at: Point,
        circle: bool,
        document: &Document,
    ) {
        self.area = None;
        self.area_mask.clear();
        let [w, h] = document.output_size();
        let max = egui::pos2(w as f32, h as f32);
        let a = output_point(start, document).round();
        let b = output_point(at, document).round();
        if !Rect::from_two_pos(a, b).intersects(Rect::from_min_max(Pos2::ZERO, max)) {
            return;
        }
        let a = a.clamp(Pos2::ZERO, max);
        let mut b = b.clamp(Pos2::ZERO, max);
        if circle {
            let delta = b - a;
            let side = delta.abs().min_elem();
            b = a + Vec2::new(delta.x.signum(), delta.y.signum()) * side;
        }
        let rect = Rect::from_two_pos(a, b);
        if !rect.is_positive() {
            return;
        }
        let radius = rect.size() / 2.;
        // Use full quadrants so the mask reaches each exact pixel extremum.
        let quadrant = ((radius.max_elem() * 2.).sqrt().ceil() as usize).clamp(8, 256);
        let center = rect.center();
        let original = original_size(document);
        let vertices: Vec<_> = (0..4 * quadrant)
            .map(|i| {
                let angle = std::f32::consts::FRAC_PI_2 * (i as f32 / quadrant as f32);
                let mut axis = Vec2::angled(angle);
                if i % quadrant == 0 {
                    axis = axis.round();
                }
                let p = (center + axis * radius).clamp(rect.min, rect.max);
                document.geometry.inverse_point(from_pos(p), original)
            })
            .collect();
        if let Some((rect, mask)) = region_mask(&vertices, document) {
            self.area = Some(rect);
            self.area_mask = mask;
            self.area_aspect_ratio = circle.then_some(1.);
        }
    }

    pub(super) fn add_region_vertex(&mut self, at: Point, scale: f32, document: &Document) {
        if self.region_vertices.is_empty() {
            self.prepare_region();
        }
        let near = |p: Point, r: f32| {
            output_point(at, document).distance(output_point(p, document)) * scale <= r
        };
        if self.region_vertices.len() >= 3
            // egui double-click counts depend on time alone. Require a second
            // press near the last point so rapid clicks at different corners
            // cannot close the polygon.
            && (near(self.region_vertices[0], 6.)
                || self.region_vertices.last().is_some_and(|p| near(*p, 3.)))
        {
            self.finish_vertices(document);
            return;
        }
        if self.region_vertices.last().is_some_and(|p| near(*p, 1.)) {
            return;
        }
        if self.region_vertices.len() >= crate::document::MAX_STROKE_POINTS {
            self.image_error = Some("Finish this polygon before adding more points.".into());
            return;
        }
        self.image_error = None;
        self.region_vertices.push(at);
    }

    pub(super) fn finish_vertices(&mut self, document: &Document) {
        if self.region_vertices.len() < 3 {
            return;
        }
        if let Some((rect, mask)) = region_mask(&self.region_vertices, document) {
            self.area = Some(rect);
            self.area_mask = mask;
            self.region_vertices.clear();
            self.image_error = None;
        } else {
            self.region_vertices.pop();
            self.image_error = Some("Choose a point that encloses part of the image.".into());
        }
    }

    pub(super) fn vertex_shortcuts(&mut self, ui: &mut egui::Ui, document: &Document) {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.deselect_pixels();
            self.image_error = None;
        } else if ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Backspace)
                || i.consume_key(Modifiers::NONE, Key::Delete)
                || i.consume_key(Modifiers::COMMAND, Key::Z)
        }) {
            self.region_vertices.pop();
            self.image_error = None;
        } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.finish_vertices(document);
        }
    }

    pub(super) fn paint_vertices(
        &self,
        painter: &egui::Painter,
        origin: Pos2,
        scale: f32,
        document: &Document,
        hover: Option<Pos2>,
    ) {
        let pts: Vec<_> = self
            .region_vertices
            .iter()
            .map(|p| origin + output_point(*p, document).to_vec2() * scale)
            .collect();
        let accent = crate::appearance::palette(painter.ctx()).accent;
        if pts.len() > 1 {
            for stroke in [
                Stroke::new(3_f32, Color32::WHITE),
                Stroke::new(1.6_f32, accent),
            ] {
                painter.line(pts.clone(), stroke);
            }
        }
        if let (Some(last), Some(cursor)) = (pts.last(), hover) {
            let mut line = vec![*last, cursor];
            if pts.len() > 1 {
                line.push(pts[0]);
            }
            painter.line(line.clone(), Stroke::new(2_f32, Color32::WHITE));
            painter.extend(egui::Shape::dashed_line(
                &line,
                Stroke::new(1.5_f32, Color32::BLACK),
                5.,
                4.,
            ));
        }
        for (i, p) in pts.iter().enumerate() {
            painter.circle(
                *p,
                if i == 0 { 5. } else { 3.5 },
                accent,
                Stroke::new(1.5_f32, Color32::WHITE),
            );
        }
    }
}
