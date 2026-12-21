//! Compact icon actions and non-destructive image sizing for canvas menus.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum MenuIcon {
    App(DialogIcon),
    Glyph(inspector_widgets::Glyph),
    Tool(Tool),
    Rotate(bool),
    Flip(bool),
    Paste,
    Annotations,
}
pub(super) fn paint(ui: &egui::Ui, center: Pos2, icon: MenuIcon, color: Color32) {
    let p = ui.painter();
    let stroke = Stroke::new(1.5, color);
    match icon {
        MenuIcon::App(icon) => crate::appearance::icon(p, center, icon, color, 16.),
        MenuIcon::Glyph(glyph) => inspector_widgets::paint_glyph(p, center, glyph, color, 16.),
        MenuIcon::Tool(tool) => paint_tool_icon(p, center, tool, color),
        MenuIcon::Rotate(clockwise) => {
            let direction = if clockwise { 1. } else { -1. };
            let points: Vec<_> = (0..20)
                .map(|n| {
                    let angle = -0.3 + n as f32 / 19. * 4.6;
                    center + Vec2::new(angle.cos() * 7. * direction, angle.sin() * 7.)
                })
                .collect();
            let tip = points[19];
            let tangent = (tip - points[18]).normalized();
            p.add(egui::Shape::line(points, stroke));
            p.line_segment([tip - tangent * 4. + tangent.rot90() * 3., tip], stroke);
            p.line_segment([tip - tangent * 4. - tangent.rot90() * 3., tip], stroke);
        }
        MenuIcon::Flip(horizontal) => {
            let at = |x, y| {
                center
                    + if horizontal {
                        Vec2::new(x, y)
                    } else {
                        Vec2::new(y, x)
                    }
            };
            p.line_segment(
                [at(0., -8.), at(0., 8.)],
                Stroke::new(1., color.gamma_multiply(0.5)),
            );
            for side in [-1., 1.] {
                p.add(egui::Shape::convex_polygon(
                    vec![at(side * 3., -6.), at(side * 3., 6.), at(side * 8., 6.)],
                    color.gamma_multiply(0.18),
                    stroke,
                ));
            }
        }
        MenuIcon::Annotations => {
            inspector_widgets::paint_glyph(
                p,
                center,
                inspector_widgets::Glyph::Rectangle,
                color,
                18.,
            );
            let opacity = if ui.is_enabled() { 1. } else { 0.35 };
            let palette = crate::appearance::palette(ui.ctx());
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(-3., -1.), Vec2::splat(5.)),
                1.,
                palette.accent.gamma_multiply(opacity),
            );
            p.circle_filled(
                center + Vec2::new(3., 1.5),
                2.5,
                palette.ginger.gamma_multiply(opacity),
            );
        }
        MenuIcon::Paste => {
            p.rect_stroke(
                Rect::from_center_size(center + Vec2::new(0., 1.), Vec2::new(12., 14.)),
                1.,
                stroke,
                StrokeKind::Inside,
            );
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0., -6.), Vec2::new(7., 3.)),
                1.,
                color,
            );
            for y in [-1., 3.] {
                p.line_segment(
                    [center + Vec2::new(-3., y), center + Vec2::new(3., y)],
                    stroke,
                );
            }
        }
    }
}
pub(super) fn item(
    ui: &mut egui::Ui,
    label: &str,
    icon: MenuIcon,
    enabled: bool,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let color = ui.visuals().text_color();
        let text =
            ui.painter()
                .layout_no_wrap(label.to_owned(), egui::FontId::proportional(13.), color);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(text.size().x + 34., 24.), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
        });
        if response.hovered() || response.has_focus() {
            ui.painter()
                .rect_filled(rect, 3., ui.visuals().widgets.hovered.bg_fill);
        }
        paint(ui, rect.left_center() + Vec2::new(13., 0.), icon, color);
        ui.painter().galley(
            rect.left_center() + Vec2::new(28., -text.size().y / 2.),
            text,
            color,
        );
        response
    })
    .inner
}
pub(super) fn icon_item(ui: &mut egui::Ui, label: &str, icon: MenuIcon) -> egui::Response {
    let response = ui.add_sized([28., 24.], egui::Button::new(""));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    paint(ui, response.rect.center(), icon, ui.visuals().text_color());
    if matches!(icon, MenuIcon::Annotations) {
        annotations_hint(response)
    } else {
        response.hover_hint(label)
    }
}
pub(super) fn scaled_size(document: &Document, percent: u32, relative: bool) -> [u32; 2] {
    let base = if relative {
        document.output_size()
    } else {
        document.geometry.rotated_size(original_size(document))
    };
    base.map(|value| {
        ((u64::from(value) * u64::from(percent) + 50) / 100).clamp(1, u64::from(u32::MAX)) as u32
    })
}
fn resize_geometry(document: &Document, size: [u32; 2]) -> ImageGeometry {
    let mut geometry = document.geometry;
    geometry.resize = (size != geometry.rotated_size(original_size(document))).then_some(size);
    geometry
}
impl EditorState {
    pub(super) fn open_resize(&mut self, document: &mut Document, history: &mut EditHistory) {
        self.finish_gesture(document, history);
        let size = document.output_size();
        self.resize = Some(ResizeDraft::new(size));
    }
    fn quick_resize(
        &mut self,
        document: &mut Document,
        history: &mut EditHistory,
        percent: u32,
        relative: bool,
    ) -> bool {
        self.finish_gesture(document, history);
        let fit = self.fit;
        let applied = self.apply_geometry(
            document,
            history,
            resize_geometry(document, scaled_size(document, percent, relative)),
        );
        if applied {
            // Preserve the chosen view mode; feedback makes fitted resizes visible.
            self.fit = fit;
            self.confirm_resize(document);
        }
        applied
    }
    pub(super) fn confirm_resize(&mut self, document: &Document) {
        self.resize_feedback = Some((
            document.output_size(),
            std::time::Instant::now() + std::time::Duration::from_secs(3),
        ));
    }

    pub(super) fn resize_feedback_ui(&mut self, ui: &mut egui::Ui, bounds: Rect) {
        let Some((size, until)) = self.resize_feedback else {
            return;
        };
        let now = std::time::Instant::now();
        if now >= until {
            self.resize_feedback = None;
            return;
        }
        ui.ctx()
            .request_repaint_after(until.saturating_duration_since(now));
        let painter = ui.painter().with_clip_rect(bounds);
        let text = painter.layout_no_wrap(
            format!("{} × {} px", size[0], size[1]),
            egui::FontId::proportional(15.),
            Color32::WHITE,
        );
        let badge_size = text.size() + Vec2::new(24., 14.);
        let badge = Rect::from_min_size(
            bounds.left_bottom() + Vec2::new(12., -12. - badge_size.y),
            badge_size,
        );
        painter.rect_filled(badge, 7., Color32::from_rgba_unmultiplied(25, 32, 45, 238));
        painter.rect_stroke(
            badge,
            7.,
            Stroke::new(1., Color32::from_white_alpha(65)),
            StrokeKind::Inside,
        );
        painter.galley(badge.min + Vec2::new(12., 7.), text, Color32::WHITE);
    }

    fn quick_resize_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        ui.horizontal(|ui| {
            if item(ui, "Resize image…", MenuIcon::App(DialogIcon::Resize), true)
                .hover_hint("Detailed resize · Command/Ctrl + Shift + R")
                .clicked()
            {
                self.open_resize(document, history);
                ui.close();
            }
            for (percent, symbol, label) in [
                (90, "−", "Decrease image size by 10%"),
                (110, "+", "Increase image size by 10%"),
            ] {
                let valid = resize_geometry(document, scaled_size(document, percent, true))
                    .validate(original_size(document))
                    .is_ok();
                let response =
                    ui.add_enabled(valid, egui::Button::new(symbol).min_size(Vec2::splat(24.)));
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        ui.is_enabled() && valid,
                        label,
                    )
                });
                if response.hover_hint(label).clicked() {
                    self.quick_resize(document, history, percent, true);
                }
            }
        });
    }
    pub fn image_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        ui.set_min_width(240.);
        if item(ui, "Canvas size…", MenuIcon::App(DialogIcon::Resize), true)
            .hover_hint("Add transparent canvas space around the image")
            .clicked()
        {
            self.open_canvas_size(document, history);
            ui.close();
        }
        ui.set_min_width(190.);
        ui.spacing_mut().button_padding = Vec2::new(8., 4.);
        ui.spacing_mut().item_spacing.y = 3.;
        ui.spacing_mut().interact_size.y = 24.;
        if item(ui, "Crop", MenuIcon::Tool(Tool::Crop), true)
            .hover_hint("Trim the canvas without losing original pixels")
            .clicked()
        {
            ui.close();
            self.finish_gesture(document, history);
            self.inspector.show(InspectorPanel::Styles);
            self.tool = Tool::Crop;
            self.clear_selection();
            self.crop = Some(CropDraft {
                rect: document.geometry.crop_rect(original_size(document)),
                drag_start: None,
            });
        }
        self.quick_resize_menu(ui, document, history);
        if item(
            ui,
            "Correct page…",
            MenuIcon::Tool(Tool::Crop),
            original_size(document).into_iter().all(|size| size >= 2),
        )
        .hover_hint("Square up a photographed page using its four corners")
        .clicked()
        {
            self.open_page_correction(document, history);
            ui.close();
        }
        ui.horizontal(|ui| {
            ui.label("Rotate:");
            if icon_item(ui, "Rotate left", MenuIcon::Rotate(false)).clicked() {
                self.rotate(document, history, false);
                ui.close();
            }
            if icon_item(ui, "Rotate right", MenuIcon::Rotate(true)).clicked() {
                self.rotate(document, history, true);
                ui.close();
            }
            if icon_item(ui, "Rotate 180°", MenuIcon::App(DialogIcon::Refresh)).clicked() {
                self.finish_gesture(document, history);
                let mut geometry = document.geometry;
                geometry.quarter_turns = (geometry.quarter_turns + 2) % 4;
                self.apply_geometry(document, history, geometry);
                ui.close();
            }
        });
        self.rotation_menu_item(ui, document, rotation_ui::Target::Canvas);
        ui.horizontal(|ui| {
            ui.label("Flip:");
            for (horizontal, label) in [(true, "Flip horizontal"), (false, "Flip vertical")] {
                if icon_item(ui, label, MenuIcon::Flip(horizontal)).clicked() {
                    self.flip(document, history, horizontal);
                    ui.close();
                }
            }
        });
        ui.separator();
        if item(
            ui,
            "Reset image edits",
            MenuIcon::App(DialogIcon::Refresh),
            document.geometry != ImageGeometry::default(),
        )
        .hover_hint(
            "Restore the original image dimensions, crop, and orientation; annotations are kept",
        )
        .clicked()
        {
            self.finish_gesture(document, history);
            self.apply_geometry(document, history, ImageGeometry::default());
            ui.close();
        }
    }

    fn layers_at_point_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        at: Point,
        scale: f32,
    ) {
        use annotation_layers::{LayerTarget, layer_order_actions};
        use egui::containers::menu::SubMenu;
        use inspector_widgets::Glyph;

        let mut hits = visible_annotation_hits(document, at, scale, true).peekable();
        if hits.peek().is_none() {
            return;
        }
        let result = ui.menu_button("Layers at this point", |ui| {
            let indices: Vec<_> = hits.collect();
            let mut action = None;
            egui::ScrollArea::vertical().max_height(228.).show_rows(
                ui,
                24.,
                indices.len(),
                |ui, rows| {
                    for &index in &indices[rows] {
                        let locked = document.annotations[index].locked();
                        let label = LayerTarget::Annotation(index).label(document);
                        ui.push_id(index, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .add_sized(
                                        [154., 24.],
                                        egui::Button::new((&label, egui::Atom::grow())).truncate(),
                                    )
                                    .hover_hint(&label)
                                    .clicked()
                                {
                                    action = Some((index, None));
                                    ui.close();
                                }
                                if locked {
                                    ui.add_enabled_ui(false, |ui| {
                                        icon_item(
                                            ui,
                                            "Layer is locked",
                                            MenuIcon::Glyph(Glyph::Lock(true)),
                                        )
                                        .disabled_hint("Layer is locked");
                                    });
                                } else {
                                    let order =
                                        icon_item(ui, "Layer order", MenuIcon::Glyph(Glyph::Stack));
                                    if let Some(order) = SubMenu::new()
                                        .show(ui, &order, |ui| {
                                            layer_order_actions(
                                                ui,
                                                Some(index),
                                                document.annotations.len(),
                                            )
                                        })
                                        .and_then(|popup| popup.inner)
                                    {
                                        action = Some((index, Some(order)));
                                    }
                                }
                            });
                        });
                    }
                },
            );
            action
        });
        if let Some((index, order)) = result.inner.flatten() {
            self.choose_tool(Tool::Select, document, history);
            self.deselect_pixels();
            self.choose_annotation(Some(index), false, true, document);
            if let Some((front, extreme)) = order {
                self.reorder_layer(document, history, front, extreme);
            }
            self.layer_target = self.selected.map(LayerTarget::Annotation);
        }
        ui.separator();
    }

    pub(super) fn canvas_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        at: Option<(Point, f32)>,
    ) {
        if let Some((point, scale)) = at {
            self.layers_at_point_menu(ui, document, history, point, scale);
        }
        if item(ui, "Style Brush", MenuIcon::Tool(Tool::StyleBrush), true)
            .hover_hint(
                "Copy an annotation’s appearance, then click compatible artwork to apply it",
            )
            .clicked()
        {
            let source = at
                .and_then(|(point, scale)| hit_document_annotation(document, point, scale))
                .or(self.selected);
            self.start_style_brush(document, history, source);
            ui.close();
        }
        ui.separator();
        if self.area.is_some() || self.selected.is_some() {
            if self.can_rotate_region() {
                self.rotation_menu_item(ui, document, rotation_ui::Target::Region);
            }
            if self.can_adjust_pixels()
                && item(
                    ui,
                    "Adjust selected area",
                    MenuIcon::App(DialogIcon::Effects),
                    true,
                )
                .clicked()
            {
                self.start_local_adjustment(document, history);
                ui.close();
            }
            let pixels = self.area.is_some();
            let enabled = if pixels {
                !self.locked_reference
                    && (self.selected.is_none() || self.can_edit_selection(document))
            } else {
                self.can_edit_selection(document)
            };
            let label = if pixels {
                "Delete selected area"
            } else {
                "Delete selected layers"
            };
            if crate::appearance::action_button(
                ui,
                label,
                crate::appearance::Icon::Trash,
                enabled,
                false,
            )
            .hover_hint(if pixels {
                "Clear these pixels to transparency as an editable layer (Delete / Backspace)"
            } else {
                "Remove selected annotations or groups; keep underlying layers (Delete / Backspace)"
            })
            .clicked()
            {
                self.delete_current_selection(document, history);
                ui.close();
            }
            ui.separator();
        }
        if !self.locked_reference {
            self.image_menu(ui, document, history);
            ui.separator();
        }
        self.edit_actions(ui, document, history);
        ui.horizontal(|ui| {
            ui.label("Select:");
            if icon_item(
                ui,
                "Select all",
                MenuIcon::Glyph(inspector_widgets::Glyph::All),
            )
            .clicked()
            {
                self.select_all_image(document, history);
                ui.close();
            }
            if ui
                .add_enabled_ui(!document.annotations.is_empty(), |ui| {
                    icon_item(ui, "Select all annotations", MenuIcon::Annotations)
                })
                .inner
                .clicked()
            {
                self.inspector.select(InspectorPanel::Styles);
                self.select_all_annotations(document, history);
                ui.close();
            }
            if ui
                .add_enabled_ui(self.area.is_some() || self.selected.is_some(), |ui| {
                    icon_item(
                        ui,
                        "Deselect",
                        MenuIcon::Glyph(inspector_widgets::Glyph::Clear),
                    )
                })
                .inner
                .clicked()
            {
                self.deselect_pixels();
                self.focus_canvas = true;
                ui.close();
            }
        });
        ui.separator();
        if item(ui, "Fit image", MenuIcon::App(DialogIcon::Fit), true).clicked() {
            self.fit = true;
            ui.close();
        }
        if item(
            ui,
            "Actual size (100%)",
            MenuIcon::App(DialogIcon::View),
            true,
        )
        .clicked()
        {
            self.reset_view_zoom(false);
            ui.close();
        }
        ui.horizontal(|ui| {
            let (icon, _) = ui.allocate_exact_size(Vec2::splat(20.), Sense::hover());
            crate::appearance::icon(
                ui.painter(),
                icon.center(),
                DialogIcon::Search,
                ui.visuals().text_color(),
                14.,
            );
            ui.label("Zoom");
            if crate::appearance::zoom_slider(ui, &mut self.zoom, 0.05..=8.).changed() {
                self.fit = false;
            }
            ui.small(format!("{:.0}%", self.zoom * 100.));
        });
    }

    pub(super) fn restore_history(
        &mut self,
        document: &mut Document,
        history: &mut EditHistory,
        redo: bool,
    ) {
        self.finish_gesture(document, history);
        let size = document.output_size();
        let changed = if redo {
            history.redo(document)
        } else {
            history.undo(document)
        };
        if changed {
            self.resize_feedback = None;
            if document.output_size() != size {
                self.confirm_resize(document);
            }
            self.deselect_pixels();
            self.image_error = None;
            self.focus_canvas = true;
        }
    }

    pub(super) fn history_shortcuts(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        let redo_modifiers = Modifiers {
            shift: true,
            ..Modifiers::COMMAND
        };
        if ui.input_mut(|i| {
            i.consume_key(redo_modifiers, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y)
        }) {
            self.restore_history(document, history, true);
        } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            self.restore_history(document, history, false);
        }
    }

    pub(super) fn history_controls(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        for (redo, label) in [(false, "Undo"), (true, "Redo")] {
            let enabled = if redo {
                history.can_redo()
            } else {
                history.can_undo()
            };
            if ui
                .add_enabled_ui(enabled, |ui| icon_item(ui, label, MenuIcon::Rotate(redo)))
                .inner
                .clicked()
            {
                self.restore_history(document, history, redo);
            }
        }
    }

    pub(super) fn edit_actions(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        if item(ui, "Undo", MenuIcon::Rotate(false), history.can_undo())
            .hover_hint("Undo the last change (Command/Ctrl + Z)")
            .clicked()
        {
            self.restore_history(document, history, false);
            ui.close();
        }
        if item(ui, "Redo", MenuIcon::Rotate(true), history.can_redo())
            .hover_hint("Redo (Command/Ctrl + Shift + Z)")
            .clicked()
        {
            self.restore_history(document, history, true);
            ui.close();
        }
        ui.separator();
        self.clipboard_buttons(ui, document, history);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resize_steps_presets_and_original_preserve_pixels_crop_rotation_and_annotations() {
        for turns in 0..4 {
            let mut d = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(400, 300)),
                annotations: vec![crate::markup_tests::object(
                    AnnotationKind::Arrow,
                    [20., 30.],
                    [180., 140.],
                )],
                geometry: ImageGeometry {
                    crop: Some(CropRect {
                        x: 10,
                        y: 20,
                        width: 200,
                        height: 100,
                    }),
                    quarter_turns: turns,
                    flip_horizontal: true,
                    ..Default::default()
                },
            };
            let original = d.image.clone();
            let before = d.edit_state();
            let mut h = EditHistory::new(before.clone());
            let mut e = EditorState::default();
            let unscaled = d.output_size();
            assert!(e.quick_resize(&mut d, &mut h, 110, true));
            assert_eq!(d.output_size(), unscaled.map(|v| v * 110 / 100));
            assert!(e.quick_resize(&mut d, &mut h, 110, true));
            assert_eq!(d.output_size(), unscaled.map(|v| v * 121 / 100));
            for percent in [25, 50, 125, 150, 100] {
                let prior = d.edit_state();
                assert!(e.quick_resize(&mut d, &mut h, percent, false));
                assert_eq!(d.output_size(), unscaled.map(|v| (v * percent + 50) / 100));
                assert_eq!(d.annotations, before.annotations);
                assert_eq!(d.geometry.crop, before.geometry.crop);
                assert_eq!(d.geometry.quarter_turns, turns);
                assert!(std::sync::Arc::ptr_eq(&d.image, &original));
                let after = d.edit_state();
                assert!(h.undo(&mut d));
                assert_eq!(d.edit_state(), prior);
                assert!(h.redo(&mut d));
                assert_eq!(d.edit_state(), after);
            }
            assert_eq!(d.edit_state(), before);
        }
    }
    #[test]
    fn quick_resize_rejects_oversize_without_editing_and_bounds_small_images() {
        let mut d = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(1, 1)),
            annotations: vec![],
            geometry: ImageGeometry {
                resize: Some([32768, 1]),
                ..Default::default()
            },
        };
        let before = d.edit_state();
        let mut h = EditHistory::new(before.clone());
        let mut e = EditorState::default();
        assert!(!e.quick_resize(&mut d, &mut h, 110, true));
        assert_eq!(d.edit_state(), before);
        assert!(!h.can_undo());
        assert!(e.quick_resize(&mut d, &mut h, 25, false));
        assert_eq!(d.output_size(), [1, 1]);
    }
}
