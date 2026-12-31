//! Visual selection properties, using the same pixel/layer operations as the canvas.
use super::*;
use crate::appearance;
use inspector_widgets::{Glyph, help_section, tile};

fn point_count_badge(ui: &mut egui::Ui, count: usize) {
    let palette = appearance::palette(ui.ctx());
    let label = match count {
        1 => "1 point".to_owned(),
        _ => format!("{count} points"),
    };
    // Keep the badge within the existing header, so the grid stays put on the first click.
    ui.add_space(8.);
    let background = ui.painter().add(egui::Shape::Noop);
    let text = ui.label(
        egui::RichText::new(label)
            .size(11.)
            .color(palette.highlight()),
    );
    let pill = Rect::from_center_size(text.rect.center(), Vec2::new(text.rect.width() + 16., 19.));
    ui.painter().set(
        background,
        egui::Shape::rect_filled(pill, 10., palette.cream),
    );
}

fn polygon_action(
    ui: &mut egui::Ui,
    label: &str,
    glyph: Glyph,
    width: f32,
    primary: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let palette = appearance::palette(ui.ctx());
    let painter = ui.painter();
    let (ink, icon) = if !ui.is_enabled() {
        painter.rect_filled(rect, 7., palette.border);
        (palette.ink, palette.ink)
    } else {
        appearance::satin(
            painter,
            rect,
            7.,
            primary,
            response.is_pointer_button_down_on(),
        );
        if response.hovered() || response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.),
                8.,
                Stroke::new(1.5_f32, palette.highlight()),
                StrokeKind::Outside,
            );
        }
        if primary {
            (Color32::WHITE, Color32::WHITE)
        } else {
            (palette.ink, palette.highlight())
        }
    };
    let text = painter.layout_no_wrap(label.into(), appearance::heading(ui.ctx(), 12.), ink);
    let start = rect.center() - Vec2::new((text.size().x + 21.) * 0.5, 0.);
    inspector_widgets::paint_glyph(painter, start + Vec2::new(7.5, 0.), glyph, icon, 15.);
    painter.galley(start + Vec2::new(21., -text.size().y * 0.5), text, ink);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn section(ui: &mut egui::Ui, label: &str) {
    ui.add_space(2.);
    ui.label(
        egui::RichText::new(label)
            .size(11.)
            .strong()
            .color(crate::appearance::palette(ui.ctx()).muted),
    );
}

impl EditorState {
    pub(super) fn privacy_actions(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        let enabled = self.selection_region(document).is_some()
            && (self.selected.is_none() || self.can_edit_selection(document));
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                let size = Vec2::new((ui.available_width() - 12.) / 3., 48.);
                for (label, glyph, tool) in [
                    ("Blur", Glyph::Blur, Tool::Blur),
                    ("Pixelate", Glyph::Pixelate, Tool::Pixelate),
                    ("Fill", Glyph::Fill, Tool::Fill),
                ] {
                    if tile(ui, label, glyph, size, false, true)
                        .hover_hint(match tool {
                            Tool::Fill => "Fill the selected area with color or transparency",
                            Tool::Blur => "Blur the selected pixels; adjust the strength afterward",
                            _ => "Pixelate the selected pixels; adjust the block size afterward",
                        })
                        .clicked()
                    {
                        if tool == Tool::Fill {
                            self.activate_fill(document, history);
                        } else {
                            self.apply_area_action(tool.kind().unwrap(), document, history);
                        }
                    }
                }
            });
        });
        if self.area.is_some() {
            let in_panel = !ui.stack().contained_in(egui::UiKind::Menu);
            self.privacy_scan_button(ui, document, history, in_panel);
        }
        ui.add_enabled_ui(self.can_adjust_pixels(), |ui| {
            if crate::appearance::action_button(
                ui,
                "Adjust selected area",
                crate::appearance::Icon::Effects,
                true,
                false,
            )
            .hover_hint("Lift shadows or reduce highlights with a feathered edge")
            .clicked()
            {
                self.start_local_adjustment(document, history);
            }
        });
    }

    pub(super) fn can_adjust_pixels(&self) -> bool {
        self.selected.is_none() && self.area.is_some()
    }

    pub(super) fn start_local_adjustment(
        &mut self,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        if self.can_adjust_pixels() {
            self.apply_area_action(AnnotationKind::LocalAdjust, document, history);
            self.inspector.show(InspectorPanel::Styles);
        }
    }

    pub(super) fn local_adjustment_panel(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        index: usize,
    ) {
        ui.label(egui::RichText::new("Local adjustment").size(16.).strong());
        let editable = self.can_edit_selection(document);
        ui.add_enabled_ui(editable, |ui| {
            let mut settings = document.annotations[index].local_adjustment;
            let mut changed = false;
            for (label, value, max, unit) in [
                ("Lift shadows", &mut settings.shadows, 100, "%"),
                ("Reduce highlights", &mut settings.highlights, 100, "%"),
                (
                    "Feather edge",
                    &mut settings.feather,
                    crate::local_adjustments::MAX_FEATHER,
                    " px",
                ),
            ] {
                ui.small(label);
                changed |= appearance::value_slider(ui, value, 0..=max, label, unit).changed();
            }
            if changed {
                let before = document.edit_state();
                document.annotations[index].local_adjustment = settings;
                self.record_properties(before, document, history);
            }
            ui.separator();
            if appearance::action_button(
                ui,
                "Remove adjustment",
                appearance::Icon::Trash,
                true,
                false,
            )
            .clicked()
            {
                self.finish_properties(document, history);
                self.delete(document, history);
            }
        });
        if !editable {
            ui.small("Unlock this layer in Layers to adjust it.");
        }
    }

    pub(super) fn area_inspector(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        ui.spacing_mut().item_spacing.y = 6.;
        ui.horizontal(|ui| {
            self.inspector.help_heading(ui, "Selection", "Selection help", |ui| {
                help_section(ui, "Select pixels or objects", "Click an object to select it, Shift-click to add objects, or drag a region from the canvas or its margin.");
                help_section(ui, "Shape the region", "Drag an ellipse or hold Shift to make a circle. For a polygon, click each corner and then the first point to finish.");
                help_section(ui, "Move the outline or the pixels", "Choose Adjust boundary to drag the outline, or Move pixels to drag the area as an editable layer.");
                help_section(ui, "Resize or clear the selection", "Drag an edge or corner to resize. Press Escape to cancel a drag or clear the selection.");
            });
            let count = self.region_vertices.len();
            if count > 0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    point_count_badge(ui, count);
                });
            } else if self.selected.is_some() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(self.can_edit_selection(document), |ui| {
                        if tile(
                            ui,
                            "Remove edit",
                            Glyph::Remove,
                            Vec2::splat(26.),
                            false,
                            false,
                        )
                        .hover_hint("Remove this edit and restore its original pixels")
                        .clicked()
                        {
                            self.delete(document, history);
                            self.area = None;
                        }
                    });
                });
            }
        });
        if self.tool == Tool::Select {
            ui.small("Drag a box to select a region. Its floating Layers menu controls which pixels are affected.");
            return;
        }
        let tile_size = Vec2::new((ui.available_width() - 10.) / 3., 48.);
        let shapes = [
            ("Rectangle", Glyph::Rectangle, RegionShape::Rectangle),
            ("Ellipse", Glyph::Oval, RegionShape::Ellipse),
            ("Polygon", Glyph::Polygon, RegionShape::Polygon),
            ("Lasso", Glyph::Lasso, RegionShape::Lasso),
        ];
        egui::Grid::new("region-shapes")
            .num_columns(3)
            .spacing([5., 5.])
            .min_col_width(0.)
            .show(ui, |ui| {
                for (i, (label, glyph, shape)) in shapes.into_iter().enumerate() {
                    if tile(
                        ui,
                        label,
                        glyph,
                        tile_size,
                        self.region_shape == shape,
                        true,
                    )
                    .hover_hint(shape.hint())
                    .clicked()
                    {
                        if self.region_shape != shape {
                            self.prepare_region();
                            self.region_shape = shape;
                            self.image_error = None;
                        }
                        self.focus_canvas = true;
                    }
                    if i % 3 == 2 {
                        ui.end_row();
                    }
                }
                let size = tile_size;
                if tile(ui, "Select all", Glyph::All, size, false, true)
                    .hover_hint("Select the entire image · Command/Ctrl+A")
                    .clicked()
                {
                    self.select_all_image(document, history);
                }
                ui.add_enabled_ui(
                    self.area_bounds(document).is_some() || !self.region_vertices.is_empty(),
                    |ui| {
                        if tile(ui, "Deselect", Glyph::Clear, size, false, true)
                            .hover_hint("Clear the selection · Escape")
                            .clicked()
                        {
                            self.deselect_pixels();
                            self.focus_canvas = true;
                        }
                    },
                );
            });
        if !self.region_vertices.is_empty() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                let width = (ui.available_width() - 6.) / 2.;
                let count = self.region_vertices.len();
                if polygon_action(ui, "Undo point", Glyph::UndoPoint, width, false)
                    .hover_hint("Remove the last point · Backspace")
                    .clicked()
                {
                    self.region_vertices.pop();
                    self.image_error = None;
                }
                if ui
                    .add_enabled_ui(count >= 3, |ui| {
                        polygon_action(
                            ui,
                            "Finish",
                            Glyph::App(appearance::Icon::Check),
                            width,
                            true,
                        )
                    })
                    .inner
                    .hover_hint("Close the polygon · Enter")
                    .disabled_hint(if count == 1 {
                        "Add two more points to finish"
                    } else {
                        "Add one more point to finish"
                    })
                    .clicked()
                {
                    self.finish_vertices(document);
                }
            });
        }
        let has_area = self.area_bounds(document).is_some();
        let editable = has_area && (self.selected.is_none() || self.can_edit_selection(document));
        if self.can_rotate_region() {
            self.rotation_menu_item(ui, document, rotation_ui::Target::Region);
        }
        if has_area {
            ui.add_space(2.);
            self.selection_size_controls(ui, document);
            section(ui, "Drag inside selection");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                let size = Vec2::new((ui.available_width()-6.)/2.,56.);
                if tile(ui,"Adjust boundary",Glyph::Boundary,size,!self.move_pixels && self.selected.is_none(),true)
                    .hover_hint("Move only the selection boundary; image pixels stay in place").clicked() {
                    self.set_area_move_mode(false,document);
                }
                ui.add_enabled_ui(editable,|ui| {
                    if tile(ui,"Move pixels",Glyph::Pixels,size,self.move_pixels,true)
                        .hover_hint("Drag inside to lift and move pixels. The original area becomes transparent.").clicked() {
                        self.set_area_move_mode(true,document);
                    }
                });
            });
        } else {
            ui.label(
                egui::RichText::new(self.region_shape.hint())
                    .size(11.)
                    .color(crate::appearance::palette(ui.ctx()).muted),
            );
        }
        section(ui, "Clipboard & pixels");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let size = Vec2::new((ui.available_width() - 12.) / 3., 48.);
            ui.scope(|ui| {
                if tile(ui, "Copy", Glyph::Copy, size, false, true)
                    .hover_hint(if has_area {
                        "Copy selected pixels and visible edits · Command/Ctrl+C"
                    } else {
                        "Copy the whole image and visible edits · Command/Ctrl+C"
                    })
                    .clicked()
                {
                    self.copy_image(ui.ctx(), document, false);
                }
            });
            ui.add_enabled_ui(editable, |ui| {
                if tile(ui, "Cut", Glyph::Cut, size, false, true)
                    .hover_hint("Copy and clear to transparency · Command/Ctrl+X")
                    .clicked()
                {
                    self.cut_selection(ui.ctx(), document, history);
                }
                if tile(ui, "Delete pixels", Glyph::Delete, size, false, true)
                    .hover_hint("Clear to transparency and deselect · Delete")
                    .clicked()
                {
                    self.apply_area_action(AnnotationKind::DeleteArea, document, history);
                }
            });
        });
        self.extract_text_button(ui, document, history);
        section(ui, "Effects");
        self.privacy_actions(ui, document, history);
        if let Some(i) = self
            .selected
            .filter(|&i| document.annotations[i].kind.is_effect())
        {
            ui.add_enabled_ui(editable, |ui| {
                let label = if document.annotations[i].kind == AnnotationKind::Blur {
                    "Blur strength"
                } else {
                    "Block size"
                };
                ui.small(label);
                if appearance::value_slider(
                    ui,
                    &mut self.effect_size,
                    2..=crate::document::MAX_EFFECT_SIZE,
                    label,
                    " px",
                )
                .changed()
                {
                    let before = document.edit_state();
                    document.annotations[i].effect_size = self.effect_size;
                    history.commit(before, document);
                }
            });
        }
        if has_area && !editable {
            ui.small("Unlock this layer in Layers to edit it.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shape_grid_fits_two_rows_and_ellipse_can_be_chosen_with_one_tap() {
        for width in [232., 300.] {
            let ctx = egui::Context::default();
            let mut editor = EditorState {
                tool: Tool::Area,
                ..Default::default()
            };
            let mut doc = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(100, 80)),
                annotations: vec![],
                geometry: Default::default(),
            };
            let mut history = EditHistory::new(doc.edit_state());
            let mut show = |events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 700.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            editor.area_inspector(ui, &mut doc, &mut history);
                        });
                    },
                )
            };
            show(vec![]);
            let out = show(vec![]);
            for label in ["Rounded", "Circle", "4 corners", "Radius"] {
                assert!(
                    !out.shapes.iter().any(|s| {
                        matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == label)
                    }),
                    "Unexpected {label} at {width}"
                );
            }
            let mut cells = Vec::new();
            for label in [
                "Rectangle",
                "Ellipse",
                "Polygon",
                "Lasso",
                "Select all",
                "Deselect",
            ] {
                let (bounds, clip) = out
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.job.text == label => {
                            Some((Rect::from_min_size(t.pos, t.galley.size()), s.clip_rect))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label} at {width}"));
                assert!(
                    clip.contains_rect(bounds),
                    "{label} at {width}: {bounds:?} outside {clip:?}"
                );
                assert!(cells.iter().all(|cell| !bounds.intersects(*cell)));
                cells.push(bounds);
            }
            for row in cells.as_chunks::<3>().0 {
                assert!(row.iter().all(|cell| cell.center().y == row[0].center().y));
            }
            assert!(cells[3].top() > cells[0].bottom());
            let pos = cells[1].center();
            let event = |pressed| egui::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            show(vec![egui::Event::PointerMoved(pos), event(true)]);
            show(vec![event(false)]);
            assert!(editor.region_shape == RegionShape::Ellipse);
        }
    }
}
