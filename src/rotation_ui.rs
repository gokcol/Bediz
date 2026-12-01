//! Reversible rotation of the full canvas or a selected pixel region.
use super::region_scope::{RegionEdit, RegionLayer};
use super::*;
use crate::rotation;
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Canvas,
    Region,
}

impl Target {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Canvas => "Rotate canvas",
            Self::Region => "Rotate selection",
        }
    }
}

pub(super) struct Draft {
    target: Target,
    region: Option<Rect>,
    degrees: f32,
    preview: Option<(i32, Result<egui::TextureHandle, String>)>,
    pointer_angle: Option<f32>,
    input: Option<PreviewInput>,
    alignment: Alignment,
}

#[derive(PartialEq, Eq)]
struct PreviewInput {
    revision: u64,
    layers: Result<Option<Vec<RegionLayer>>, String>,
}

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn difference(self, edge: f32) -> f32 {
        let target = match self {
            Self::Horizontal => 0.,
            Self::Vertical => 90.,
        };
        (target - edge + 90.).rem_euclid(180.) - 90.
    }
}

#[derive(Default)]
enum Alignment {
    #[default]
    Idle,
    Searching(Axis, Receiver<Result<f32, String>>),
    Edge(Result<f32, String>),
}

impl EditorState {
    pub(super) fn rotation_menu_item(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        target: Target,
    ) {
        if canvas_menu::item(
            ui,
            &format!("{}…", target.label()),
            canvas_menu::MenuIcon::Rotate(true),
            true,
        )
        .clicked()
        {
            self.open_rotation(target, document);
            ui.close();
        }
    }

    pub(super) fn can_rotate_region(&self) -> bool {
        self.area.is_some() && self.selected.is_none() && !self.locked_reference
    }

    pub(super) fn open_rotation(&mut self, target: Target, document: &Document) {
        self.inspector.show(InspectorPanel::Styles);
        self.rotation = Some(Draft {
            target,
            region: (target == Target::Region).then_some(self.area).flatten(),
            degrees: if target == Target::Canvas {
                document.geometry.angle as f32 / 1000.
            } else {
                0.
            },
            preview: None,
            pointer_angle: None,
            input: None,
            alignment: Alignment::Idle,
        });
    }

    fn rotation_candidate(
        &self,
        target: Target,
        document: &Document,
        angle: i32,
    ) -> Result<Document, String> {
        let mut candidate = document.clone();
        if target == Target::Canvas {
            candidate.geometry = candidate.geometry.with_angle(angle);
            candidate.geometry.validate(original_size(document))?;
            return Ok(candidate);
        }
        let region = self.area.ok_or("Select an area first.")?;
        let scope = self.scoped_layers(document)?;
        if !region.is_positive() {
            return Err("Select an area with visible content.".into());
        }
        if angle == 0 {
            return Ok(candidate);
        }
        let angle = if document.geometry.flip_horizontal ^ document.geometry.flip_vertical {
            -angle
        } else {
            angle
        };
        let region = Rect::from_min_max(region.min.floor(), region.max.ceil());
        let edited = if let Some(layers) = scope {
            self.edit_region_layers(&mut candidate, &layers, region, RegionEdit::Rotate(angle))?
        } else {
            let [start, end] = [region.min, region.max].map(from_pos);
            let mut edit = self.new_annotation(AnnotationKind::MoveArea, start);
            edit.end = end;
            edit.area_source = Some([start, end]);
            edit.area_mask.clone_from(&self.area_mask);
            edit.pixel_mask.clone_from(&self.pixel_mask);
            edit.layer.area_angle = angle;
            edit.layer.name = "Rotated selection".into();
            let index = candidate.annotations.len();
            candidate.annotations.push(edit);
            vec![index]
        };
        if edited.is_empty() {
            return Err("The chosen layers do not intersect the selection.".into());
        }
        self.extend_for_annotations(&mut candidate, &edited)?;
        crate::document::validate_document(&candidate)?;
        Ok(candidate)
    }

    fn apply_rotation(
        &mut self,
        target: Target,
        angle: i32,
        document: &mut Document,
        history: &mut EditHistory,
    ) -> Result<(), String> {
        self.finish_gesture(document, history);
        let candidate = self.rotation_candidate(target, document, angle)?;
        let before = document.edit_state();
        document.annotations = candidate.annotations;
        document.geometry = candidate.geometry;
        history.commit(before, document);
        self.deselect_pixels();
        self.focus_canvas = true;
        self.image_error = None;
        Ok(())
    }

    pub(super) fn rotation_panel(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        let Some(mut draft) = self.rotation.take() else {
            return;
        };
        if draft.target == Target::Region
            && (!self.can_rotate_region() || draft.region != self.area)
        {
            self.area_inspector(ui, document, history);
            return;
        }
        let input = PreviewInput {
            revision: history.revision(),
            layers: if draft.target == Target::Region {
                self.scoped_layers(document)
            } else {
                Ok(None)
            },
        };
        if draft.input.as_ref() != Some(&input) {
            draft.preview = None;
            draft.alignment = Alignment::Idle;
            draft.input = Some(input);
        }
        draft.poll_alignment(document);
        let previous = rotation::degrees(draft.degrees);
        ui.heading(draft.target.label());
        if let Some(region) = draft.region {
            let scope = ui.button(format!("Layers · {}", self.region_scope.label()));
            egui::Popup::menu(&scope)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| self.region_scope_menu(ui, document, region));
        }
        let preview = self.rotation_preview(ui, document, &mut draft);
        ui.weak("Drag the preview or enter an angle.");
        ui.horizontal(|ui| {
            for (delta, label) in [(-90., "Turn left 90°"), (90., "Turn right 90°")] {
                if canvas_menu::icon_item(ui, label, canvas_menu::MenuIcon::Rotate(delta > 0.))
                    .clicked()
                {
                    draft.degrees = wrap_degrees(draft.degrees + delta);
                }
            }
            let label = ui.label("Angle");
            ui.add_sized(
                [68., 26.],
                egui::DragValue::new(&mut draft.degrees)
                    .range(-180.0..=180.0)
                    .speed(0.2)
                    .max_decimals(3)
                    .suffix("°"),
            )
            .labelled_by(label.id);
            if canvas_menu::icon_item(
                ui,
                "Reset angle",
                canvas_menu::MenuIcon::App(DialogIcon::Refresh),
            )
            .clicked()
            {
                draft.degrees = 0.;
            }
        });
        if previous != rotation::degrees(draft.degrees)
            && matches!(draft.alignment, Alignment::Searching(..))
        {
            draft.alignment = Alignment::Idle;
        }
        draft.alignment_controls(ui, document);
        if let Err(error) = &preview {
            ui.label(egui::RichText::new(error).color(dialogs::DANGER));
        }
        let (cancel, apply) = ui
            .horizontal(|ui| {
                let cancel = dialogs::secondary(ui, "Cancel", DialogIcon::Close).clicked();
                let apply = dialogs::button(
                    ui,
                    "Apply rotation",
                    DialogIcon::Check,
                    dialogs::Action::Primary,
                    preview.is_ok()
                        && self.area_drag.is_none()
                        && !matches!(draft.alignment, Alignment::Searching(..)),
                )
                .clicked();
                (cancel, apply)
            })
            .inner;
        if apply {
            match self.apply_rotation(
                draft.target,
                rotation::degrees(draft.degrees),
                document,
                history,
            ) {
                Ok(()) => return,
                Err(error) => self.image_error = Some(error),
            }
        }
        if !cancel {
            self.rotation = Some(draft);
        }
    }

    fn rotation_preview(
        &self,
        ui: &mut egui::Ui,
        document: &Document,
        draft: &mut Draft,
    ) -> Result<(), String> {
        let (frame, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 148.), Sense::drag());
        let response = response.on_hover_cursor(CursorIcon::Grab);
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let delta = pointer - frame.center();
            if delta.length_sq() > 36. {
                let current = delta.y.atan2(delta.x).to_degrees();
                if let Some(previous) = draft.pointer_angle.replace(current) {
                    draft.degrees = wrap_degrees(draft.degrees + current - previous);
                }
            }
        } else {
            draft.pointer_angle = None;
        }
        let angle = rotation::degrees(draft.degrees);
        if draft
            .preview
            .as_ref()
            .is_none_or(|(prior, _)| *prior != angle)
        {
            draft.preview = Some((
                angle,
                self.rotation_texture(ui.ctx(), document, draft.target, angle),
            ));
        }
        let palette = crate::appearance::palette(ui.ctx());
        ui.painter().rect_filled(frame, 6., palette.base);
        let texture = &draft
            .preview
            .as_ref()
            .expect("rotation preview initialized")
            .1;
        let texture = texture.as_ref().map_err(Clone::clone)?;
        let area = frame.shrink(6.);
        let size = texture.size_vec2();
        let scale = (area.width() / size.x).min(area.height() / size.y);
        let image = Rect::from_center_size(area.center(), size * scale);
        paint_checkerboard_at(ui.painter(), image, image.min);
        ui.painter().image(
            texture.id(),
            image,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            Color32::WHITE,
        );
        Ok(())
    }

    fn rotation_texture(
        &self,
        ctx: &egui::Context,
        document: &Document,
        target: Target,
        angle: i32,
    ) -> Result<egui::TextureHandle, String> {
        let candidate = self.rotation_candidate(target, document, angle)?;
        let image = render::thumbnail(&candidate, 430, 265)?;
        Ok(ctx.load_texture(
            "rotation-preview",
            egui::ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            ),
            egui::TextureOptions::LINEAR,
        ))
    }
}

impl Draft {
    fn poll_alignment(&mut self, document: &Document) {
        let Alignment::Searching(axis, receiver) = &self.alignment else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Could not read an image edge.".into()),
        };
        if let Ok(edge) = &result {
            self.degrees = alignment_angle(document, self.region, *edge, *axis);
        }
        self.alignment = Alignment::Edge(result);
    }

    fn alignment_controls(&mut self, ui: &mut egui::Ui, document: &Document) {
        use inspector_widgets::{Glyph, tile};
        ui.separator();
        ui.strong("Align to a transparent edge");
        let searching = matches!(self.alignment, Alignment::Searching(..));
        let can_search = self
            .input
            .as_ref()
            .is_some_and(|input| input.layers.is_ok());
        let axis = ui
            .add_enabled_ui(!searching && can_search, |ui| {
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
                    let size = Vec2::new(width, 46.);
                    let mut selected = None;
                    for (axis, label, horizontal) in [
                        (Axis::Horizontal, "Align horizontally", true),
                        (Axis::Vertical, "Align vertically", false),
                    ] {
                        if tile(ui, label, Glyph::Align(horizontal), size, false, true).clicked() {
                            selected = Some(axis);
                        }
                    }
                    selected
                })
                .inner
            })
            .inner;
        if let Some(axis) = axis {
            match &self.alignment {
                Alignment::Edge(Ok(edge)) => {
                    self.degrees = alignment_angle(document, self.region, *edge, axis);
                }
                Alignment::Edge(Err(_)) | Alignment::Idle => {
                    if let Some(PreviewInput {
                        layers: Ok(layers), ..
                    }) = &self.input
                    {
                        let source = document.clone();
                        let layers = layers.clone();
                        let region = self.region;
                        let ctx = ui.ctx().clone();
                        let (tx, receiver) = mpsc::channel();
                        std::thread::spawn(move || {
                            let result = find_alignment_edge(source, layers, region);
                            let _ = tx.send(result);
                            crate::runtime::wake_root(&ctx);
                        });
                        self.alignment = Alignment::Searching(axis, receiver);
                    }
                }
                Alignment::Searching(..) => {}
            }
        }
        match &self.alignment {
            Alignment::Searching(..) => {
                ui.weak("Finding a straight edge…");
            }
            Alignment::Edge(Err(error)) => {
                ui.small(error);
            }
            _ => {}
        }
    }
}

fn find_alignment_edge(
    mut document: Document,
    layers: Option<Vec<RegionLayer>>,
    region: Option<Rect>,
) -> Result<f32, String> {
    if let Some(layers) = layers {
        document = region_scope::copy_source(document, &layers);
    }
    let crop = region
        .map(|region| crate::image_clipboard::copy_bounds(&document, region))
        .transpose()?;
    let flattened;
    let pixels = if document.annotations.is_empty() && document.geometry == ImageGeometry::default()
    {
        document.image.as_ref()
    } else {
        flattened = render::flatten(&document)?;
        &flattened
    };
    let edge = if let Some(crop) = crop {
        // Sample beside the marquee when it just touches a real alpha edge.
        let x = crop.x.saturating_sub(2);
        let y = crop.y.saturating_sub(2);
        let right = (crop.x + crop.width + 2).min(pixels.width());
        let bottom = (crop.y + crop.height + 2).min(pixels.height());
        let view = image::imageops::crop_imm(pixels, x, y, right - x, bottom - y);
        rotation::alpha_edge(&*view)
    } else {
        rotation::alpha_edge(pixels)
    };
    edge.ok_or_else(|| {
        "Auto-alignment needs a straight edge beside transparent pixels. Enter an angle to rotate manually.".into()
    })
}

fn alignment_angle(document: &Document, region: Option<Rect>, edge: f32, axis: Axis) -> f32 {
    let geometry = document.geometry;
    let original = original_size(document);
    let Some(region) = region else {
        // Canvas rotation is an absolute angle. The edge already includes the
        // current rotation. Undo any resize applied after it before measuring the turn.
        let current = geometry.angle as f32 / 1000.;
        let edge = if geometry.angle != 0 && geometry.resize.is_some() {
            let [w, h] = geometry.rotated_size(original).map(|n| n as f32);
            let [output_w, output_h] = document.output_size().map(|n| n as f32);
            let (sin, cos) = edge.to_radians().sin_cos();
            (sin * h / output_h).atan2(cos * w / output_w).to_degrees()
        } else {
            edge
        };
        return wrap_degrees(current + axis.difference(edge));
    };
    // A region turns in original-image coordinates; map the two directions
    // back through the canvas geometry before measuring the turn.
    let output = output_point(from_pos(region.center()), document);
    let basis = |degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let p = geometry.inverse_point(from_pos(output + Vec2::new(cos, sin) * 2.), original);
        let q = geometry.inverse_point(from_pos(output - Vec2::new(cos, sin) * 2.), original);
        (p.y - q.y).atan2(p.x - q.x).to_degrees()
    };
    let difference = wrap_degrees(basis(edge + axis.difference(edge)) - basis(edge));
    if geometry.flip_horizontal ^ geometry.flip_vertical {
        -difference
    } else {
        difference
    }
}

fn wrap_degrees(angle: f32) -> f32 {
    (angle + 180.).rem_euclid(360.) - 180.
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use std::sync::Arc;

    fn document() -> Document {
        Document {
            image: Arc::new(RgbaImage::from_fn(50, 36, |x, y| {
                if (12..36).contains(&x) && (12..20).contains(&y) {
                    Rgba([201, 32, 68, 255])
                } else {
                    Rgba([x as u8, y as u8, 150, 255])
                }
            })),
            annotations: Vec::new(),
            geometry: Default::default(),
        }
    }

    #[test]
    fn canvas_rotation_preserves_preexisting_resize_and_editable_annotations() {
        let mut editor = EditorState::default();
        let mut document = document();
        document.geometry.resize = Some([70, 36]);
        document.annotations.push(crate::markup_tests::object(
            AnnotationKind::Arrow,
            [6., 8.],
            [22., 18.],
        ));
        let original = document.clone();
        let before = render::flatten(&document).unwrap();
        let mut history = EditHistory::new(document.edit_state());
        let angle = 30_125;
        editor
            .apply_rotation(Target::Canvas, angle, &mut document, &mut history)
            .unwrap();
        assert_eq!(document.annotations, original.annotations);
        assert!(Arc::ptr_eq(&document.image, &original.image));
        let flattened = render::flatten(&document).unwrap();
        assert_eq!(flattened, rotation::pixels(before, angle).unwrap());
        assert_eq!(flattened.get_pixel(0, 0).0, [0; 4]);
        let thumbnail = render::thumbnail(&document, 80, 80).unwrap();
        assert_eq!(thumbnail.get_pixel(0, 0).0, [0; 4]);
        let point = Point { x: 14.5, y: 6.5 };
        let output = document.geometry.map_point(point, [50, 36]);
        let source = document.geometry.inverse_point(output, [50, 36]);
        assert!((point.x - source.x).abs() < 0.001 && (point.y - source.y).abs() < 0.001);
        assert!(history.undo(&mut document));
        assert_eq!(document.edit_state(), original.edit_state());
    }

    #[test]
    fn selection_rotation_moves_pixels_locally_and_reopens_as_an_edit() {
        let mut editor = EditorState {
            area: Some(Rect::from_min_max(
                egui::pos2(12., 12.),
                egui::pos2(36., 20.),
            )),
            ..Default::default()
        };
        let mut document = document();
        let before = document.edit_state();
        let mut history = EditHistory::new(before.clone());
        assert!(editor.can_rotate_region());
        editor
            .apply_rotation(Target::Region, 90_000, &mut document, &mut history)
            .unwrap();
        let pixels = render::flatten(&document).unwrap();
        assert_eq!(pixels.get_pixel(24, 7).0, [201, 32, 68, 255]);
        assert_eq!(pixels.get_pixel(15, 16).0, [0; 4]);
        assert_eq!(pixels.get_pixel(38, 15), document.image.get_pixel(38, 15));
        assert_eq!(document.geometry.angle, 0);
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("rotated-region.myimage");
        crate::document::save_project(&document, &path).unwrap();
        let reopened = crate::document::load_project(&path).unwrap();
        assert_eq!(document.edit_state(), reopened.edit_state());
        assert_eq!(pixels, render::flatten(&reopened).unwrap());
        assert!(history.undo(&mut document));
        assert_eq!(document.edit_state(), before);
    }

    #[test]
    fn alignment_uses_selection_alpha_to_level_the_rotated_pixels_on_both_axes() {
        let tilt = rotation::Rotation::new(19_000);
        let center = egui::pos2(130., 115.);
        let image = RgbaImage::from_fn(260, 230, |x, y| {
            let p = tilt
                .inverse()
                .around(egui::pos2(x as f32, y as f32), center);
            let rect = Rect::from_center_size(center, egui::vec2(146., 30.));
            if rect.contains(p) {
                Rgba([18, 79, 207, 255])
            } else {
                Rgba([0; 4])
            }
        });
        let document = Document {
            image: Arc::new(image),
            annotations: Vec::new(),
            geometry: Default::default(),
        };
        let region = Rect::from_center_size(center, egui::vec2(175., 175.));
        let edge = find_alignment_edge(document.clone(), None, Some(region)).unwrap();
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let editor = EditorState {
                area: Some(region),
                ..Default::default()
            };
            let angle = rotation::degrees(alignment_angle(&document, Some(region), edge, axis));
            let candidate = editor
                .rotation_candidate(Target::Region, &document, angle)
                .unwrap();
            let pixels = render::flatten(&candidate).unwrap();
            assert!(
                axis.difference(rotation::alpha_edge(&pixels).unwrap())
                    .abs()
                    < 0.8
            );
            assert_eq!(candidate.geometry.angle, 0);
        }
    }

    #[test]
    fn canvas_alignment_accounts_for_an_existing_angle_and_resize() {
        let mut document = Document {
            image: Arc::new(RgbaImage::from_pixel(240, 140, Rgba([18, 79, 207, 255]))),
            annotations: vec![crate::markup_tests::object(
                AnnotationKind::Arrow,
                [30., 35.],
                [95., 60.],
            )],
            geometry: Default::default(),
        };
        assert!(find_alignment_edge(document.clone(), None, None).is_err());
        document.geometry = document.geometry.with_angle(21_000);
        document.geometry.resize = Some([370, 220]);
        let edge = find_alignment_edge(document.clone(), None, None).unwrap();
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let mut candidate = document.clone();
            let before = candidate.edit_state();
            let mut history = EditHistory::new(before.clone());
            let angle = rotation::degrees(alignment_angle(&candidate, None, edge, axis));
            EditorState::default()
                .apply_rotation(Target::Canvas, angle, &mut candidate, &mut history)
                .unwrap();
            let target = match axis {
                Axis::Horizontal => 0.,
                Axis::Vertical => 90.,
            };
            assert!((angle as f32 / 1000. - target).abs() < 0.6, "{angle}");
            assert_eq!(candidate.annotations, before.annotations);
            assert_eq!(candidate.output_size(), [370, 220]);
            assert!(history.undo(&mut candidate));
            assert_eq!(candidate.edit_state(), before);
        }
    }
}
