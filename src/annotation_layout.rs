//! Layout operates in displayed-image coordinates, retaining editable source geometry.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(super) enum LayoutAction {
    Align { axis: usize, anchor: usize },
    Distribute { axis: usize },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SnapGuide {
    axis: usize,
    position: f32,
    moving: Rect,
    target: Target,
}

#[derive(Clone, Copy, Debug)]
enum Target {
    Canvas,
    Object(Rect),
    EqualGaps { before: f32, after: f32 },
}

// Only keep bounds, and only during a drag. Stamps, text, and stroke data
// already belong to the gesture's undo snapshot.
pub(super) struct SnapTargets {
    source: Rect,
    canvas: Rect,
    others: Vec<Rect>,
}

const SNAP_HINT: &str = "Snap to guides\nAlign edges, centers and equal gaps. Hold Alt/Option during a drag to move freely.";

/// A complete group is one layout unit. Individually selected members stay independent.
fn layout_units(document: &Document, indices: &[usize]) -> Vec<Vec<usize>> {
    let selected: BTreeSet<_> = indices.iter().copied().collect();
    let mut groups: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (i, a) in document.annotations.iter().enumerate() {
        if let Some(id) = a.group_id {
            groups.entry(id).or_default().push(i);
        }
    }
    let mut used = BTreeSet::new();
    let mut units = Vec::new();
    for &i in indices {
        if used.contains(&i) {
            continue;
        }
        let unit = document.annotations[i]
            .group_id
            .and_then(|id| groups.get(&id))
            .filter(|members| members.iter().all(|i| selected.contains(i)))
            .cloned()
            .unwrap_or_else(|| vec![i]);
        used.extend(unit.iter().copied());
        units.push(unit);
    }
    units
}

fn anchors(bounds: Rect, axis: usize) -> [f32; 3] {
    [bounds.min[axis], bounds.center()[axis], bounds.max[axis]]
}

fn paint_arrangement(ui: &egui::Ui, rect: Rect, action: LayoutAction) {
    let center = rect.center();
    let color = ui.visuals().text_color();
    let stroke = Stroke::new(1.2_f32, color);
    let axis = match action {
        LayoutAction::Align { axis, .. } | LayoutAction::Distribute { axis } => axis,
    };
    let at = |x: f32, y: f32| {
        center
            + if axis == 0 {
                egui::vec2(x, y)
            } else {
                egui::vec2(y, x)
            }
    };
    let bar = |a, b, y| {
        ui.painter()
            .line_segment([at(a, y), at(b, y)], Stroke::new(2.8_f32, color))
    };
    match action {
        LayoutAction::Align { anchor, .. } => {
            let guide = [-6., 0., 6.][anchor];
            ui.painter()
                .line_segment([at(guide, -7.), at(guide, 7.)], stroke);
            for (width, y) in [(8., -3.5), (5., 3.5)] {
                let a = guide - width * anchor as f32 / 2.;
                bar(a, a + width, y);
            }
        }
        LayoutAction::Distribute { .. } => {
            for x in [-6., 0., 6.] {
                ui.painter().line_segment(
                    [at(x, -5.), at(x, 5.)],
                    if x == 0. {
                        Stroke::new(2_f32, color)
                    } else {
                        stroke
                    },
                );
            }
        }
    }
}

impl EditorState {
    pub(super) fn compact_snap_toggle(&mut self, ui: &mut egui::Ui) {
        let enabled = self.snapping;
        let response = object_properties::quick_button(ui, SNAP_HINT, |ui, rect| {
            let p = ui.painter();
            let center = rect.center();
            let colors = crate::appearance::palette(ui.ctx());
            let ink = if enabled { colors.accent } else { colors.muted };
            for (a, b) in [
                (egui::vec2(-7., 0.), egui::vec2(7., 0.)),
                (egui::vec2(0., -7.), egui::vec2(0., 7.)),
            ] {
                p.line_segment([center + a, center + b], Stroke::new(1.1_f32, ink));
            }
            p.circle_filled(center, 2.7, ink);
        });
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                ui.is_enabled(),
                enabled,
                "Snap to guides",
            )
        });
        if response.clicked() {
            self.snapping = !enabled;
        }
    }

    pub(super) fn compact_arrange(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        use inspector_widgets::Glyph;
        use object_properties::{quick_button, quick_glyph};
        let indices = self.selected_indices(document);
        let units = layout_units(document, &indices).len();
        ui.horizontal(|ui| {
            for (axis, labels) in [
                (0, ["Align left", "Align center", "Align right"]),
                (1, ["Align top", "Align middle", "Align bottom"]),
            ] {
                for (anchor, label) in labels.into_iter().enumerate() {
                    let action = LayoutAction::Align { axis, anchor };
                    if ui
                        .add_enabled_ui(units >= 2, |ui| {
                            quick_button(ui, label, |ui, r| paint_arrangement(ui, r, action))
                        })
                        .inner
                        .clicked()
                    {
                        self.apply_layout(action, document, history);
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            for (axis, label) in [(0, "Space horizontally"), (1, "Space vertically")] {
                let action = LayoutAction::Distribute { axis };
                if ui
                    .add_enabled_ui(units >= 3, |ui| {
                        quick_button(ui, label, |ui, r| paint_arrangement(ui, r, action))
                    })
                    .inner
                    .clicked()
                {
                    self.apply_layout(action, document, history);
                }
            }
            ui.separator();
            if ui
                .add_enabled_ui(units >= 2, |ui| {
                    quick_glyph(ui, "Group", Glyph::Group(false))
                })
                .inner
                .clicked()
            {
                self.group_selection(document, history);
                ui.close();
            }
            let grouped = indices
                .iter()
                .any(|&i| document.annotations[i].group_id.is_some());
            if ui
                .add_enabled_ui(grouped, |ui| quick_glyph(ui, "Ungroup", Glyph::Group(true)))
                .inner
                .clicked()
            {
                self.ungroup_selection(document, history);
                ui.close();
            }
            self.compact_snap_toggle(ui);
        });
    }

    pub(super) fn layout_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        crate::appearance::checkbox(ui, &mut self.snapping, "Snap to guides").hover_hint(SNAP_HINT);
        let units = layout_units(document, &self.selected_indices(document));
        if units.len() < 2 || !self.can_edit_selection(document) {
            return;
        }
        egui::CollapsingHeader::new("Align & space").default_open(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui.spacing_mut().button_padding = Vec2::new(5.0, 5.0);
            let column = (ui.available_width() - 12.0) / 3.0;
            for (axis, labels) in [(0, ["Left", "Center", "Right"]), (1, ["Top", "Middle", "Bottom"])] {
                ui.horizontal(|ui| {
                    for (anchor, label) in labels.into_iter().enumerate() {
                        if ui.add_sized([column, 28.0], egui::Button::new(label)).hover_hint(format!("Align {label} within the selection")).clicked() {
                            self.apply_layout(LayoutAction::Align { axis, anchor }, document, history);
                        }
                    }
                });
            }
            ui.add_enabled_ui(units.len() >= 3, |ui| {
                for (axis, label) in [(0, "Space horizontally"), (1, "Space vertically")] {
                    if ui.add_sized([ui.available_width(), 28.0], egui::Button::new(label))
                        .hover_hint("Equal gaps; the first and last objects stay in place. Requires three objects or groups.")
                        .clicked() {
                        self.apply_layout(LayoutAction::Distribute { axis }, document, history);
                    }
                }
            });
            ui.weak("Whole groups move as one object.");
        });
    }

    pub(super) fn apply_layout(
        &mut self,
        action: LayoutAction,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        let indices = self.selected_indices(document);
        if !annotation_layers::editable(document, &indices) {
            return;
        }
        let units = layout_units(document, &indices);
        let required = if matches!(action, LayoutAction::Distribute { .. }) {
            3
        } else {
            2
        };
        if units.len() < required {
            return;
        }
        let bounds: Vec<_> = units
            .iter()
            .map(|unit| mapped_bounds(selection_bounds(document, unit), document))
            .collect();
        let mut deltas = vec![Vec2::ZERO; units.len()];
        match action {
            LayoutAction::Align { axis, anchor } => {
                let total = bounds.iter().copied().fold(Rect::NOTHING, Rect::union);
                let target = anchors(total, axis)[anchor];
                for (i, bounds) in bounds.iter().enumerate() {
                    deltas[i][axis] = target - anchors(*bounds, axis)[anchor];
                }
            }
            LayoutAction::Distribute { axis } => {
                let mut order: Vec<_> = (0..units.len()).collect();
                order.sort_by(|&a, &b| bounds[a].min[axis].total_cmp(&bounds[b].min[axis]));
                let first = order[0];
                let last = *order.last().unwrap();
                let sizes: f32 = bounds.iter().map(|b| b.size()[axis]).sum();
                let gap = (bounds[last].max[axis] - bounds[first].min[axis] - sizes)
                    / (units.len() - 1) as f32;
                let mut cursor = bounds[first].max[axis] + gap;
                for &i in &order[1..order.len() - 1] {
                    deltas[i][axis] = cursor - bounds[i].min[axis];
                    cursor += bounds[i].size()[axis] + gap;
                }
            }
        }
        let before = document.edit_state();
        let mut candidate = document.clone();
        for (unit, delta) in units.iter().zip(deltas) {
            move_selection(
                &mut candidate,
                &before.annotations,
                unit,
                source_delta(delta, document),
            );
        }
        if let Err(error) = crate::document::validate_document(&candidate) {
            self.image_error = Some(format!("Cannot arrange selection: {error}"));
            return;
        }
        document.annotations = candidate.annotations;
        history.commit(before, document);
        self.set_selection(indices, document);
        self.focus_canvas = true;
        self.image_error = None;
    }

    pub(super) fn update_snapped_gesture(
        &mut self,
        at: Point,
        document: &mut Document,
        bypass: bool,
    ) {
        self.snap_guides.clear();
        let Some(gesture) = &self.gesture else {
            return;
        };
        let indices = match &gesture.kind {
            GestureKind::Move(i) => std::slice::from_ref(i),
            GestureKind::MoveMany(indices) => indices.as_slice(),
            _ => {
                self.update_gesture(at, document);
                return;
            }
        };
        if !annotation_layers::editable(document, indices) {
            return;
        }
        // Merely clicking must never reposition an annotation near a guide.
        let delta = point(at) - point(gesture.origin);
        if delta.length_sq() < 0.000001 {
            self.update_gesture(at, document);
            return;
        }
        let originals = &gesture.before.annotations;
        let delta = if self.snapping && !bypass {
            let targets = self
                .snap_targets
                .get_or_insert_with(|| SnapTargets::new(document, originals, indices));
            targets.snap(document, delta, self.zoom, &mut self.snap_guides)
        } else {
            delta
        };
        move_selection(document, originals, indices, delta);
    }

    pub(super) fn paint_snap_guides(&self, painter: &egui::Painter, rect: Rect, scale: f32) {
        if self.gesture.is_none() {
            return;
        }
        let screen = |p: Pos2| rect.min + p.to_vec2() * scale;
        for guide in &self.snap_guides {
            let axis = guide.axis;
            let cross = 1 - axis;
            let moving = guide.moving;
            let mut anchor = moving.center();
            anchor[axis] = guide.position;
            let at = |d| {
                let mut p = anchor;
                p[cross] = d;
                screen(p)
            };
            match guide.target {
                Target::Canvas => {
                    let mut line = [rect.min, rect.max];
                    for p in &mut line {
                        p[axis] = screen(anchor)[axis];
                    }
                    guide_line(painter, line);
                }
                Target::Object(target) => {
                    let span = moving.union(target);
                    let pad = 5. / scale;
                    guide_line(
                        painter,
                        [at(span.min[cross] - pad), at(span.max[cross] + pad)],
                    );
                    for p in [screen(anchor), at(target.center()[cross])] {
                        painter.circle(p, 2.8, GUIDE_COLOR, Stroke::new(1_f32, Color32::WHITE));
                    }
                }
                Target::EqualGaps { before, after } => {
                    let mut tick = Vec2::ZERO;
                    tick[cross] = 3.5;
                    for (start, end) in [(before, moving.min[axis]), (moving.max[axis], after)] {
                        let mut a = anchor;
                        let mut b = anchor;
                        a[axis] = start;
                        b[axis] = end;
                        let segment = [screen(a), screen(b)];
                        guide_line(painter, segment);
                        for p in segment {
                            guide_line(painter, [p - tick, p + tick]);
                        }
                    }
                }
            }
        }
    }
}

const GUIDE_COLOR: Color32 = Color32::from_rgb(226, 62, 160);

fn guide_line(painter: &egui::Painter, line: [Pos2; 2]) {
    painter.line_segment(line, Stroke::new(2.6_f32, Color32::from_white_alpha(185)));
    painter.line_segment(line, Stroke::new(1.2_f32, GUIDE_COLOR));
}

impl SnapTargets {
    fn new(document: &Document, originals: &[Annotation], indices: &[usize]) -> Self {
        let bounds = |unit: &[usize]| {
            unit.iter()
                .map(|&i| render::annotation_bounds(&originals[i]))
                .fold(Rect::NOTHING, Rect::union)
        };
        let [w, h] = document.output_size();
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(w as f32, h as f32));
        let selected: BTreeSet<_> = indices.iter().copied().collect();
        let visible: Vec<_> = (0..originals.len())
            .filter(|&i| {
                !selected.contains(&i)
                    && originals[i].visible()
                    && originals[i].kind != AnnotationKind::DeleteArea
            })
            .collect();
        let others = layout_units(document, &visible)
            .iter()
            .map(|unit| mapped_bounds(bounds(unit), document))
            .filter(|bounds| bounds.intersects(canvas))
            .collect();
        Self {
            source: bounds(indices),
            canvas,
            others,
        }
    }

    fn snap(&self, document: &Document, raw: Vec2, zoom: f32, guides: &mut Vec<SnapGuide>) -> Vec2 {
        let moving = mapped_bounds(self.source.translate(raw), document);
        let tolerance = 6. / zoom.max(0.001);
        let mut correction = Vec2::ZERO;
        for axis in 0..2 {
            if let Some((delta, position, target)) = self.nearest(moving, axis, tolerance) {
                correction[axis] = delta;
                guides.push(SnapGuide {
                    axis,
                    position,
                    moving,
                    target,
                });
            }
        }
        let delta = raw + source_delta(correction, document);
        let actual = mapped_bounds(self.source.translate(delta), document);
        // Nonlinear transforms can change the result of a source-space move.
        guides.retain_mut(|guide| {
            guide.moving = actual;
            anchors(actual, guide.axis)
                .iter()
                .any(|v| (*v - guide.position).abs() < 0.01)
        });
        delta
    }

    fn nearest(&self, moving: Rect, axis: usize, tolerance: f32) -> Option<(f32, f32, Target)> {
        let cross = 1 - axis;
        let center = moving.center();
        let mut best = None;
        let mut closest = (f32::INFINITY, f32::INFINITY);
        let mut before = f32::NEG_INFINITY;
        let mut after = f32::INFINITY;
        let edges = anchors(moving, axis);
        let targets = self
            .others
            .iter()
            .map(|&r| (r, Target::Object(r)))
            .chain([(self.canvas, Target::Canvas)]);
        for (bounds, target) in targets {
            // On a shared axis, indicate the closest object to the selection.
            let distance = if matches!(target, Target::Canvas) {
                f32::INFINITY
            } else {
                (bounds.center()[cross] - center[cross]).abs()
            };
            if matches!(target, Target::Object(_))
                && bounds.min[cross] <= center[cross]
                && center[cross] <= bounds.max[cross]
            {
                if bounds.max[axis] <= moving.min[axis] {
                    before = before.max(bounds.max[axis]);
                } else if bounds.min[axis] >= moving.max[axis] {
                    after = after.min(bounds.min[axis]);
                }
            }
            for position in anchors(bounds, axis) {
                if !(0.0..=self.canvas.max[axis]).contains(&position) {
                    continue;
                }
                for edge in edges {
                    let delta = position - edge;
                    if delta.abs() <= tolerance && (delta.abs(), distance) < closest {
                        best = Some((delta, position, target));
                        closest = (delta.abs(), distance);
                    }
                }
            }
        }
        // Matching the two free spaces only needs the immediate neighbors on
        // either side. Avoid searching every pair on a busy canvas.
        if !before.is_finite() || !after.is_finite() {
            return best;
        }
        let position = (before + after) / 2.;
        let delta = position - center[axis];
        if after - before >= moving.size()[axis] + 2. * tolerance
            && delta.abs() <= tolerance
            && delta.abs() <= closest.0
        {
            return Some((delta, position, Target::EqualGaps { before, after }));
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{document, export, markup_tests::object};
    use std::sync::Arc;

    fn fixture() -> Document {
        Document {
            image: Arc::new(image::RgbaImage::from_pixel(
                800,
                600,
                image::Rgba([246, 248, 251, 255]),
            )),
            geometry: Default::default(),
            annotations: vec![
                object(AnnotationKind::Rectangle, [60.0, 90.0], [160.0, 160.0]),
                object(AnnotationKind::Rectangle, [260.0, 180.0], [400.0, 280.0]),
                object(AnnotationKind::Rectangle, [610.0, 350.0], [730.0, 440.0]),
            ],
        }
    }

    fn bounds(d: &Document, i: usize) -> Rect {
        mapped_bounds(render::annotation_bounds(&d.annotations[i]), d)
    }

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 0.002, "{a} != {b}");
    }

    fn snapped_delta(
        document: &Document,
        indices: &[usize],
        raw: Vec2,
        zoom: f32,
    ) -> (Vec2, Vec<SnapGuide>) {
        let targets = SnapTargets::new(document, &document.annotations, indices);
        let mut guides = vec![];
        let delta = targets.snap(document, raw, zoom, &mut guides);
        (delta, guides)
    }

    #[test]
    fn all_six_alignments_follow_display_axes_after_crop_rotate_and_stretch() {
        for turns in 0..4 {
            for axis in 0..2 {
                for anchor in 0..3 {
                    let mut d = fixture();
                    d.geometry.crop = Some(CropRect {
                        x: 20,
                        y: 30,
                        width: 740,
                        height: 500,
                    });
                    d.geometry.quarter_turns = turns;
                    d.geometry.resize = Some([500, 320]);
                    let original = d.edit_state();
                    let total = mapped_bounds(selection_bounds(&d, &[0, 1, 2]), &d);
                    let target = anchors(total, axis)[anchor];
                    let mut e = EditorState::default();
                    e.set_selection(vec![0, 1, 2], &d);
                    let mut history = EditHistory::new(original.clone());
                    e.apply_layout(LayoutAction::Align { axis, anchor }, &mut d, &mut history);
                    for i in 0..3 {
                        close(anchors(bounds(&d, i), axis)[anchor], target);
                        assert_eq!(d.annotations[i].color, original.annotations[i].color);
                        close(
                            d.annotations[i].end.x - d.annotations[i].start.x,
                            original.annotations[i].end.x - original.annotations[i].start.x,
                        );
                    }
                    assert!(history.undo(&mut d));
                    assert_eq!(d.edit_state(), original);
                    assert!(!history.can_undo());
                    assert!(history.redo(&mut d));
                }
            }
        }
    }

    #[test]
    fn distribution_uses_equal_gaps_for_different_sizes_and_fixed_endpoints() {
        for axis in 0..2 {
            let mut d = fixture();
            let before = d.edit_state();
            let mut e = EditorState::default();
            e.set_selection(vec![0, 1, 2], &d);
            let mut h = EditHistory::new(before.clone());
            e.apply_layout(LayoutAction::Distribute { axis }, &mut d, &mut h);
            close(
                bounds(&d, 1).min[axis] - bounds(&d, 0).max[axis],
                bounds(&d, 2).min[axis] - bounds(&d, 1).max[axis],
            );
            assert_eq!(d.annotations[0], before.annotations[0]);
            assert_eq!(d.annotations[2], before.annotations[2]);
            assert!(h.undo(&mut d));
            assert_eq!(d.edit_state(), before);
        }
    }

    #[test]
    fn complete_groups_are_units_and_partial_members_remain_editable() {
        let mut d = fixture();
        d.annotations[0].group_id = Some(9);
        let mut text = object(AnnotationKind::Text, [80.0, 115.0], [80.0, 115.0]);
        text.text = "One".into();
        text.font_size = 20.0;
        text.group_id = Some(9);
        d.annotations.push(text);
        assert_eq!(
            layout_units(&d, &[0, 1, 2, 3]),
            vec![vec![0, 3], vec![1], vec![2]]
        );
        assert_eq!(layout_units(&d, &[1, 3]), vec![vec![1], vec![3]]);
        let before = d.edit_state();
        let mut e = EditorState::default();
        let mut h = EditHistory::new(before.clone());
        e.set_selection(vec![0, 1, 2, 3], &d);
        e.apply_layout(LayoutAction::Align { axis: 1, anchor: 2 }, &mut d, &mut h);
        close(
            d.annotations[0].start.y - before.annotations[0].start.y,
            d.annotations[3].start.y - before.annotations[3].start.y,
        );
        assert_eq!(d.annotations[3].group_id, Some(9));
        assert_eq!(d.annotations[3].text, "One");
        e.set_selection(vec![0, 3], &d);
        let state = d.edit_state();
        e.apply_layout(LayoutAction::Align { axis: 0, anchor: 0 }, &mut d, &mut h);
        assert_eq!(d.edit_state(), state);
    }

    #[test]
    fn snapped_movement_uses_nearest_edge_and_zoom_scaled_tolerance() {
        let d = fixture();
        let raw = Vec2::new(94.0, 40.0);
        let (delta, guides) = snapped_delta(&d, &[0], raw, 1.0);
        let moved = mapped_bounds(selection_bounds(&d, &[0]).translate(delta), &d);
        close(moved.max.x, bounds(&d, 1).min.x);
        assert!(guides.iter().any(|g| g.axis == 0));
        let (zoomed, _) = snapped_delta(&d, &[0], raw, 4.0);
        assert_eq!(zoomed.x, raw.x);
    }

    #[test]
    fn equal_gap_guides_use_the_nearest_visible_neighbors_in_the_row_or_column() {
        for turns in 0..4 {
            let mut d = fixture();
            d.geometry.quarter_turns = turns;
            d.annotations = vec![
                object(AnnotationKind::Rectangle, [35., 60.], [105., 110.]),
                object(AnnotationKind::Ellipse, [177., 60.], [217., 110.]),
                object(AnnotationKind::Rectangle, [355., 60.], [435., 110.]),
                object(AnnotationKind::Rectangle, [290., 200.], [320., 240.]),
                object(AnnotationKind::Rectangle, [275., 60.], [315., 110.]),
            ];
            d.annotations[4].layer.hidden = true;
            let raw = Vec2::new(35., 2.);
            let (delta, guides) = snapped_delta(&d, &[1], raw, 1.);
            close(delta.x, 33.);
            close(delta.y, 0.);
            let axis = turns as usize % 2;
            let guide = guides.iter().find(|g| g.axis == axis).unwrap();
            let Target::EqualGaps { before, after } = guide.target else {
                panic!("Expected a matching pair of spacing marks");
            };
            close(
                guide.moving.min[axis] - before,
                after - guide.moving.max[axis],
            );
            let (zoomed, _) = snapped_delta(&d, &[1], raw, 4.);
            close(zoomed.x, raw.x);
            d.annotations[4].layer.hidden = false;
            let (different_neighbor, _) = snapped_delta(&d, &[1], raw, 1.);
            close(different_neighbor.x, raw.x);
        }
    }

    #[test]
    fn coincident_targets_prefer_the_closest_matching_object() {
        let mut d = fixture();
        d.annotations[2] = object(AnnotationKind::Rectangle, [260., 400.], [380., 490.]);
        d.annotations.swap(1, 2);
        let (_, guides) = snapped_delta(&d, &[0], Vec2::new(94., 40.), 1.);
        let guide = guides.iter().find(|g| g.axis == 0).unwrap();
        assert!(matches!(guide.target, Target::Object(rect) if rect == bounds(&d, 2)));
        close(guide.moving.max.x, guide.position);
    }

    #[test]
    fn canvas_centers_snap_without_self_targets_and_hidden_objects_are_ignored() {
        let mut d = fixture();
        d.annotations.truncate(1);
        let b = bounds(&d, 0);
        let raw = Vec2::new(400.0 - b.center().x + 3.0, 300.0 - b.center().y - 4.0);
        let (delta, guides) = snapped_delta(&d, &[0], raw, 1.0);
        let moved = b.translate(delta);
        close(moved.center().x, 400.0);
        close(moved.center().y, 300.0);
        assert_eq!(guides.len(), 2);
        let (delta, guides) = snapped_delta(&d, &[0], Vec2::new(3.0, 4.0), 1.0);
        assert_eq!(delta, Vec2::new(3.0, 4.0));
        assert!(guides.is_empty());
        d.annotations.push(object(
            AnnotationKind::Rectangle,
            [65.0, 800.0],
            [165.0, 870.0],
        ));
        let (_, guides) = snapped_delta(&d, &[0], Vec2::new(3.0, 4.0), 1.0);
        assert!(guides.is_empty());
    }

    #[test]
    fn snapping_handles_rotation_nonuniform_resize_and_collective_movement() {
        let mut d = fixture();
        d.annotations.truncate(2);
        d.geometry.quarter_turns = 1;
        d.geometry.resize = Some([450, 1000]);
        let b = mapped_bounds(selection_bounds(&d, &[0, 1]), &d);
        let raw = source_delta(
            Vec2::new(225.0 - b.center().x + 2.0, 500.0 - b.center().y + 3.0),
            &d,
        );
        let (delta, guides) = snapped_delta(&d, &[0, 1], raw, 1.0);
        let moved = mapped_bounds(selection_bounds(&d, &[0, 1]).translate(delta), &d);
        close(moved.center().x, 225.0);
        close(moved.center().y, 500.0);
        assert_eq!(guides.len(), 2);
        let before = d.edit_state();
        move_selection(&mut d, &before.annotations, &[0, 1], delta);
        close(
            d.annotations[0].start.x - before.annotations[0].start.x,
            d.annotations[1].start.x - before.annotations[1].start.x,
        );
    }

    #[test]
    fn snapped_gesture_is_one_undo_and_click_is_a_noop() {
        let mut d = fixture();
        let before = d.edit_state();
        let mut e = EditorState::default();
        let mut h = EditHistory::new(before.clone());
        let origin = Point { x: 100.0, y: 120.0 };
        e.begin_selection_gesture(origin, 1.0, &mut d, false, false);
        e.update_snapped_gesture(origin, &mut d, false);
        assert_eq!(d.edit_state(), before);
        let at = Point { x: 194., y: 160. };
        assert!(e.snapping);
        e.update_snapped_gesture(at, &mut d, false);
        assert!(!e.snap_guides.is_empty());
        close(bounds(&d, 0).max.x, bounds(&d, 1).min.x);
        e.update_snapped_gesture(at, &mut d, true);
        close(d.annotations[0].start.x, 154.);
        assert!(e.snap_guides.is_empty());
        e.update_snapped_gesture(at, &mut d, false);
        close(bounds(&d, 0).max.x, bounds(&d, 1).min.x);
        e.finish_annotation_gesture(&mut d, &mut h);
        assert!(e.snap_targets.is_none());
        assert!(h.undo(&mut d));
        assert!(!h.can_undo());
        assert_eq!(d.edit_state(), before);
        e.snapping = false;
        e.begin_selection_gesture(origin, 1., &mut d, false, false);
        e.update_snapped_gesture(at, &mut d, false);
        close(d.annotations[0].start.x, 154.);
        assert!(e.snap_guides.is_empty() && e.snap_targets.is_none());
    }

    #[test]
    fn arranged_groups_save_reopen_and_export_without_flattening_project() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = fixture();
        let original_image = d.image.clone();
        let mut e = EditorState::default();
        let mut h = EditHistory::new(d.edit_state());
        e.set_selection(vec![0, 1, 2], &d);
        e.apply_layout(LayoutAction::Align { axis: 1, anchor: 1 }, &mut d, &mut h);
        e.apply_layout(LayoutAction::Distribute { axis: 0 }, &mut d, &mut h);
        e.group_selection(&mut d, &mut h);
        let path = dir.path().join("layout.myimage");
        document::save_project(&d, &path).unwrap();
        let state = d.edit_state();
        // Quantized GIF and native HEIF have separate codec/flattened-copy tests.
        for format in export::ExportFormat::ALL.into_iter().filter(|format| {
            !matches!(
                format,
                crate::export::ExportFormat::Gif | crate::export::ExportFormat::Heif
            )
        }) {
            let output = dir.path().join(format!("layout.{}", format.extension()));
            export::save(
                &d,
                &output,
                export::ExportOptions {
                    format,
                    ..Default::default()
                },
            )
            .unwrap();
        }
        assert_eq!(d.edit_state(), state);
        let mut reopened = document::load_project(&path).unwrap();
        assert_eq!(reopened.edit_state(), state);
        assert_eq!(reopened.image.as_ref(), original_image.as_ref());
        reopened.annotations[1].color = [220, 30, 70, 255];
        document::save_project(&reopened, &path).unwrap();
        assert_eq!(
            document::load_project(&path).unwrap().annotations[1].color,
            [220, 30, 70, 255]
        );
    }

    #[test]
    fn outside_canvas_snaps_only_report_reached_guides() {
        let mut d = fixture();
        d.annotations[0].start.x = -10.0;
        let (delta, guides) = snapped_delta(&d, &[0], Vec2::new(-100.0, -100.0), 0.5);
        let moved = mapped_bounds(selection_bounds(&d, &[0]).translate(delta), &d);
        assert!(delta.x < -80.0, "canvas edges must not constrain movement");
        for guide in guides {
            assert!(
                anchors(moved, guide.axis)
                    .iter()
                    .any(|v| (v - guide.position).abs() < 0.01)
            );
        }
    }

    #[test]
    fn layout_translates_freehand_samples_and_callout_tail_without_changing_style() {
        let mut d = fixture();
        let mut pen = object(AnnotationKind::Freehand, [100.0, 130.0], [145.0, 155.0]);
        pen.points = vec![pen.start, Point { x: 120.0, y: 145.0 }, pen.end];
        d.annotations[0] = pen;
        d.annotations[1] = object(AnnotationKind::Callout, [260.0, 180.0], [400.0, 280.0]);
        let before = d.edit_state();
        let mut e = EditorState::default();
        e.set_selection(vec![0, 1, 2], &d);
        e.apply_layout(
            LayoutAction::Align { axis: 1, anchor: 2 },
            &mut d,
            &mut EditHistory::new(before.clone()),
        );
        for (i, a) in d.annotations.iter().enumerate() {
            let delta = point(a.start) - point(before.annotations[i].start);
            for (p, old) in a.points.iter().zip(&before.annotations[i].points) {
                close(p.y - old.y, delta.y);
            }
            if let Some(tail) = a.tail {
                close(tail.y - before.annotations[i].tail.unwrap().y, delta.y);
            }
            assert_eq!(a.stroke_width, before.annotations[i].stroke_width);
        }
    }

    fn ui_frame(
        e: &mut EditorState,
        d: &mut Document,
        h: &mut EditHistory,
        ctx: &egui::Context,
        texture: &egui::TextureHandle,
        input: egui::RawInput,
    ) -> egui::FullOutput {
        ctx.enable_accesskit();
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                e.ui(ui, d, h, texture, &mut Default::default());
            });
        })
    }

    fn ribbon_input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 1000.0))),
            events,
            ..Default::default()
        }
    }

    fn label_position(frame: &egui::FullOutput, label: &str) -> Option<Pos2> {
        frame
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .or_else(|| {
                frame
                    .platform_output
                    .accesskit_update
                    .as_ref()?
                    .nodes
                    .iter()
                    .find_map(|(_, node)| {
                        (node.label() == Some(label))
                            .then(|| node.bounds())
                            .flatten()
                    })
                    .map(|r| Pos2::new(((r.x0 + r.x1) * 0.5) as f32, ((r.y0 + r.y1) * 0.5) as f32))
            })
    }

    fn click_label(
        label: &str,
        e: &mut EditorState,
        d: &mut Document,
        h: &mut EditHistory,
        ctx: &egui::Context,
        texture: &egui::TextureHandle,
    ) {
        for _ in 0..2 {
            ui_frame(e, d, h, ctx, texture, ribbon_input(vec![]));
        }
        let frame = ui_frame(e, d, h, ctx, texture, ribbon_input(vec![]));
        let at = label_position(&frame, label)
            .unwrap_or_else(|| panic!("Missing visible control: {label}"));
        for pressed in [true, false] {
            let input = ribbon_input(vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
            ui_frame(e, d, h, ctx, texture, input);
        }
    }

    #[test]
    fn real_inspector_buttons_select_align_distribute_and_toggle_snapping() {
        let ctx = egui::Context::default();
        crate::appearance::apply(&ctx);
        let texture = ctx.load_texture(
            "layout UI",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut d = fixture();
        let before = d.edit_state();
        let mut h = EditHistory::new(before.clone());
        let mut e = EditorState::default();
        e.set_inspector_preferences(InspectorPreferences {
            expanded: true,
            pinned: true,
            ..Default::default()
        });
        e.set_selection(vec![0, 1, 2], &d);
        assert_eq!(e.selected_indices(&d), vec![0, 1, 2]);
        assert_eq!(d.edit_state(), before);
        click_label("Arrange", &mut e, &mut d, &mut h, &ctx, &texture);
        click_label("Align middle", &mut e, &mut d, &mut h, &ctx, &texture);
        for i in 0..3 {
            close(bounds(&d, i).center().y, 265.0);
        }
        click_label("Space horizontally", &mut e, &mut d, &mut h, &ctx, &texture);
        close(
            bounds(&d, 1).min.x - bounds(&d, 0).max.x,
            bounds(&d, 2).min.x - bounds(&d, 1).max.x,
        );
        let arranged = d.edit_state();
        click_label("Snap to guides", &mut e, &mut d, &mut h, &ctx, &texture);
        assert!(!e.snapping);
        assert_eq!(d.edit_state(), arranged);
        assert!(h.undo(&mut d));
        assert!(h.undo(&mut d));
        assert_eq!(d.edit_state(), before);
    }

    #[test]
    fn recents_header_opens_canvas_information_and_lists_objects() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::appearance::apply(&ctx);
        crate::appearance::set_finish(&ctx, crate::appearance::GuiFinish::GraphiteNight);
        let mut library = crate::library_panel::LibraryPanel::default();
        let mut editor = EditorState::default();
        let mut document = fixture();
        document.annotations[0].layer.name = "Review arrow".into();
        document.annotations[2].layer.name = "Hidden markup".into();
        document.annotations[2].layer.hidden = true;
        let mut history = EditHistory::new(document.edit_state());
        let mut open = true;
        let mut frame = |events| {
            ctx.run(ribbon_input(events), |ctx| {
                egui::TopBottomPanel::bottom("test-recents").show(ctx, |ui| {
                    library.recents_header(ui, &mut open, true, true, |ui| {
                        editor.image_controls(ui, &mut document, &mut history, &mut true);
                    });
                });
            })
        };
        frame(vec![]);
        let header = frame(vec![]);
        assert!(label_position(&header, "Recents guide").is_none());
        assert!(label_position(&header, "Refresh recents").is_some());
        let button = label_position(&header, "Canvas information").unwrap();
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(button),
                egui::Event::PointerButton {
                    pos: button,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        let menu = frame(vec![]);
        for label in [
            "Objects · 3",
            "Review arrow",
            "Hidden markup",
            "Open Layers",
        ] {
            assert!(label_position(&menu, label).is_some(), "missing {label}");
        }
    }

    #[test]
    fn layer_order_hover_menu_reorders_shapes_drawings_and_text() {
        for kind in [
            AnnotationKind::Arrow,
            AnnotationKind::Triangle,
            AnnotationKind::Freehand,
            AnnotationKind::Text,
        ] {
            let ctx = egui::Context::default();
            crate::appearance::apply(&ctx);
            let texture = ctx.load_texture(
                "layer order",
                egui::ColorImage::filled([1, 1], Color32::WHITE),
                Default::default(),
            );
            let mut d = fixture();
            let mut selected = object(kind, [260., 180.], [350., 265.]);
            if kind == AnnotationKind::Freehand {
                selected.points = vec![selected.start, selected.end];
            }
            if kind == AnnotationKind::Text {
                selected.text = "Editable text".into();
            }
            d.annotations.insert(2, selected.clone());
            d.annotations
                .push(object(AnnotationKind::Ellipse, [265., 185.], [390., 285.]));
            let before = d.edit_state();
            let mut h = EditHistory::new(before.clone());
            let mut e = EditorState {
                tool: Tool::Select,
                ..Default::default()
            };
            for (action, index) in [
                ("Send to back", 0),
                ("Move backward", 1),
                ("Move forward", 3),
                ("Bring to front", 4),
            ] {
                e.set_selection(vec![2], &d);
                let mut frame =
                    |events| ui_frame(&mut e, &mut d, &mut h, &ctx, &texture, ribbon_input(events));
                frame(vec![egui::Event::PointerMoved(Pos2::new(12., 12.))]);
                frame(vec![]);
                let bar = frame(vec![]);
                let trigger = label_position(&bar, "Layer order").unwrap();
                assert!(label_position(&bar, action).is_none());
                frame(vec![egui::Event::PointerMoved(trigger)]);
                let popup = frame(vec![]);
                let target = label_position(&popup, action)
                    .unwrap_or_else(|| panic!("{kind:?} hover did not show {action}"));
                for progress in [0.3, 0.55, 0.8, 1.] {
                    let position = trigger + (target - trigger) * progress;
                    let menu = frame(vec![egui::Event::PointerMoved(position)]);
                    assert!(
                        label_position(&menu, action).is_some(),
                        "{kind:?} menu closed on the way to {action}"
                    );
                }
                if action == "Move forward" {
                    click_label("Layer order", &mut e, &mut d, &mut h, &ctx, &texture);
                    let mut away =
                        ribbon_input(vec![egui::Event::PointerMoved(Pos2::new(12., 12.))]);
                    away.time = Some(ctx.input(|input| input.time) + 1.);
                    let pinned = ui_frame(&mut e, &mut d, &mut h, &ctx, &texture, away);
                    assert!(
                        label_position(&pinned, action).is_some(),
                        "click should pin the menu"
                    );
                }
                click_label(action, &mut e, &mut d, &mut h, &ctx, &texture);
                let mut expected = before.annotations.clone();
                expected.remove(2);
                expected.insert(index, selected.clone());
                assert_eq!(d.annotations, expected, "{kind:?} · {action}");
                assert_eq!(e.selected, Some(index));
                let after = ui_frame(&mut e, &mut d, &mut h, &ctx, &texture, ribbon_input(vec![]));
                assert!(
                    label_position(&after, action).is_some(),
                    "layer order should support repeated steps"
                );
                let escape = ribbon_input(vec![egui::Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }]);
                ui_frame(&mut e, &mut d, &mut h, &ctx, &texture, escape);
                assert!(!egui::Popup::is_any_open(&ctx));
                assert!(h.undo(&mut d));
                assert_eq!(d.edit_state(), before);
                assert!(!h.can_undo());
            }
        }
    }

    #[test]
    fn canvas_pointer_events_snap_and_paint_guides_until_release() {
        let ctx = egui::Context::default();
        let texture = ctx.load_texture(
            "snap UI",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut d = fixture();
        let before = d.edit_state();
        let mut h = EditHistory::new(before.clone());
        let mut e = EditorState {
            fit: false,
            tool: Tool::Select,
            ..Default::default()
        };
        e.select(Some(0), &d);
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(816.0, 616.0))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        e.canvas(
                            ui,
                            &mut d,
                            &mut h,
                            &texture,
                            &mut Default::default(),
                            Rect::NOTHING,
                        );
                    });
                },
            )
        };
        frame(vec![]);
        let start = Pos2::new(118.0, 133.0);
        frame(vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ]);
        let end = start + Vec2::new(94.0, 40.0);
        let output = frame(vec![egui::Event::PointerMoved(end)]);
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::LineSegment { stroke, points } if stroke.color == GUIDE_COLOR
                && points[0].distance(points[1]) < 200.
        )));
        assert_eq!(
            output
                .shapes
                .iter()
                .filter(|shape| matches!(&shape.shape,
                    egui::Shape::Circle(circle) if circle.fill == GUIDE_COLOR
                ))
                .count(),
            2
        );
        let output = frame(vec![egui::Event::PointerButton {
            pos: end,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == Color32::from_rgb(226,62,160))));
        close(bounds(&d, 0).max.x, bounds(&d, 1).min.x);
        assert!(e.snap_guides.is_empty());
        assert!(h.undo(&mut d));
        assert!(!h.can_undo());
        assert_eq!(d.edit_state(), before);
    }

    #[test]
    #[ignore = "manual native layout review fixture"]
    fn layout_review_fixture() {
        let dir = std::path::PathBuf::from(
            std::env::var("MYIMAGE_LAYOUT_REVIEW_DIR").expect("fixture output folder"),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let mut d = fixture();
        for (i, a) in d.annotations.iter_mut().enumerate() {
            a.color = [[0, 125, 137, 255], [230, 66, 55, 255], [62, 100, 220, 255]][i];
        }
        document::save_project(&d, &dir.join("layout-review.myimage")).unwrap();
        render::flatten(&d)
            .unwrap()
            .save(dir.join("layout-before.png"))
            .unwrap();
    }
}
