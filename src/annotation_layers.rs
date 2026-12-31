//! Layer controls share the document's annotation stack and undo history.
use super::*;
use crate::appearance::{self, Icon as DialogIcon, TileTone};
use crate::dialogs::{self, Dialog};
use crate::document::LayerSettings;
use std::collections::BTreeSet;

const STACK_ORDER_ACTIONS: [(&str, bool, bool); 4] = [
    ("Send to back", false, true),
    ("Move backward", false, false),
    ("Move forward", true, false),
    ("Bring to front", true, true),
];

pub(super) fn layer_order_actions(
    ui: &mut egui::Ui,
    index: Option<usize>,
    count: usize,
) -> Option<(bool, bool)> {
    ui.horizontal(|ui| {
        let mut action = None;
        for (label, front, extreme) in STACK_ORDER_ACTIONS {
            let enabled =
                index.is_some_and(|index| if front { index + 1 < count } else { index > 0 });
            if ui
                .add_enabled_ui(enabled, |ui| {
                    object_properties::quick_glyph(
                        ui,
                        label,
                        inspector_widgets::Glyph::Order { front, extreme },
                    )
                })
                .inner
                .clicked()
            {
                ui.close();
                action = Some((front, extreme));
            }
        }
        action
    })
    .inner
}

pub(super) fn layer_order_grid(
    ui: &mut egui::Ui,
    index: usize,
    count: usize,
) -> Option<(bool, bool)> {
    use inspector_widgets::{Glyph, tile};
    let mut action = None;
    for front in [true, false] {
        let enabled = if front { index + 1 < count } else { index > 0 };
        ui.horizontal(|ui| {
            for (label, _, extreme) in STACK_ORDER_ACTIONS.into_iter().filter(|row| row.1 == front)
            {
                let response = ui
                    .add_enabled_ui(enabled, |ui| {
                        tile(
                            ui,
                            label,
                            Glyph::Order { front, extreme },
                            Vec2::new(98., 44.),
                            false,
                            true,
                        )
                    })
                    .inner;
                if response
                    .disabled_hint(if front {
                        "Already at the front"
                    } else {
                        "Already at the back"
                    })
                    .clicked()
                {
                    action = Some((front, extreme));
                }
            }
        });
    }
    action
}

pub(super) fn paint_layer_badge(ui: &egui::Ui, badge: Rect, annotation: &Annotation) {
    let palette = appearance::palette(ui.ctx());
    let color = if annotation.visible() {
        let original = Color32::from_rgb(
            annotation.color[0],
            annotation.color[1],
            annotation.color[2],
        );
        let background = egui::Rgba::from(palette.surface).intensity() + 0.05;
        let foreground = egui::Rgba::from(original).intensity() + 0.05;
        if background.max(foreground) / background.min(foreground) >= 3. {
            original
        } else {
            palette.ink
        }
    } else {
        palette.muted
    };
    if annotation.kind.is_shape() {
        ui.painter().add(egui::Shape::closed_line(
            crate::shapes::outline(annotation.kind, badge.shrink(3.)),
            Stroke::new(1.5_f32, color),
        ));
        return;
    }
    if matches!(
        annotation.stamp,
        Some(crate::stamps::StampSource::Raster { .. })
    ) {
        let ink = if annotation.visible() {
            appearance::satin_ink(ui.ctx(), TileTone::Blue)
        } else {
            color
        };
        appearance::icon(ui.painter(), badge.center(), DialogIcon::View, ink, 17.);
        return;
    }
    let tool = match annotation.kind {
        AnnotationKind::Text => Tool::Text,
        AnnotationKind::Arrow => Tool::Arrow,
        AnnotationKind::Callout => Tool::Callout,
        AnnotationKind::Step => Tool::Step,
        AnnotationKind::Stamp => Tool::Stamp,
        AnnotationKind::Fill => Tool::Fill,
        AnnotationKind::Freehand => Tool::Pen,
        AnnotationKind::Highlighter => Tool::Highlighter,
        AnnotationKind::Blur => Tool::Blur,
        AnnotationKind::Pixelate => Tool::Pixelate,
        AnnotationKind::Magnify => Tool::Magnify,
        AnnotationKind::Spotlight => Tool::Spotlight,
        AnnotationKind::Simplify => Tool::Simplify,
        _ => Tool::Area,
    };
    paint_tool_icon(ui.painter(), badge.center(), tool, color);
}

#[derive(Clone, Copy)]
enum LayerToggle {
    Visibility(bool),
    Lock(bool),
}

fn layer_toggle(ui: &mut egui::Ui, label: &str, toggle: LayerToggle) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.), Sense::click());
    let palette = appearance::palette(ui.ctx());
    let (checked, ink) = match toggle {
        LayerToggle::Visibility(true) => (true, appearance::satin_ink(ui.ctx(), TileTone::Teal)),
        LayerToggle::Lock(true) => (true, appearance::satin_ink(ui.ctx(), TileTone::Clay)),
        LayerToggle::Visibility(false) | LayerToggle::Lock(false) => (false, palette.muted),
    };
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), checked, label)
    });
    let ink = appearance::satin_button(ui, rect, &response, checked, ink);
    let painter = ui.painter();
    let center = rect.center();
    let at = |x, y| center + Vec2::new(x, y);
    let stroke = Stroke::new(1.5_f32, ink);
    let curve = |points| {
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            points,
            false,
            Color32::TRANSPARENT,
            stroke,
        ));
    };
    match toggle {
        LayerToggle::Visibility(visible) => {
            for y in [-6.1, 6.1] {
                curve([at(-8., 0.), at(-3.3, y), at(3.3, y), at(8., 0.)]);
            }
            if visible {
                painter.circle_filled(center, 2.65, ink);
                painter.circle_filled(at(-0.8, -0.8), 0.8, palette.surface);
            } else {
                painter.line_segment([at(-6.7, 6.1), at(6.7, -6.1)], Stroke::new(1.8_f32, ink));
            }
        }
        LayerToggle::Lock(locked) => {
            let body = Rect::from_min_max(at(-5.4, -0.5), at(5.4, 7.1));
            painter.rect(
                body,
                2,
                ink.gamma_multiply(if locked { 0.16 } else { 0.04 }),
                stroke,
                StrokeKind::Inside,
            );
            curve([at(-3.5, -3.7), at(-3.5, -8.6), at(3.5, -8.6), at(3.5, -3.7)]);
            painter.line_segment([at(-3.5, -3.7), at(-3.5, -0.5)], stroke);
            if locked {
                painter.line_segment([at(3.5, -3.7), at(3.5, -0.5)], stroke);
            }
            painter.circle_filled(at(0., 2.5), 1.0, ink);
            painter.line_segment([at(0., 2.5), at(0., 4.8)], Stroke::new(1.15_f32, ink));
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum LayerTarget {
    Annotation(usize),
    Group(u64),
}

pub(super) struct RenameDraft {
    target: LayerTarget,
    name: String,
    focus: bool,
}

pub(super) fn editable(document: &Document, indices: &[usize]) -> bool {
    !indices.is_empty()
        && indices
            .iter()
            .all(|&i| document.annotations.get(i).is_some_and(|a| !a.locked()))
}

impl LayerTarget {
    fn indices(self, document: &Document) -> Vec<usize> {
        match self {
            Self::Annotation(i) => (i < document.annotations.len())
                .then_some(i)
                .into_iter()
                .collect(),
            Self::Group(id) => document
                .annotations
                .iter()
                .enumerate()
                .filter_map(|(i, a)| (a.group_id == Some(id)).then_some(i))
                .collect(),
        }
    }

    fn settings(self, document: &Document) -> Option<&LayerSettings> {
        let first = *self.indices(document).first()?;
        let a = &document.annotations[first];
        Some(match self {
            Self::Annotation(_) => &a.layer,
            Self::Group(_) => &a.group_layer,
        })
    }

    pub(super) fn label(self, document: &Document) -> String {
        if let Some(settings) = self.settings(document)
            && !settings.name.is_empty()
        {
            return settings.name.clone();
        }
        match self {
            Self::Group(id) => format!("Group {id}"),
            Self::Annotation(i) => {
                let a = &document.annotations[i];
                let kind = match a.kind {
                    AnnotationKind::RoundedRectangle
                    | AnnotationKind::Triangle
                    | AnnotationKind::Diamond
                    | AnnotationKind::Pentagon
                    | AnnotationKind::Hexagon
                    | AnnotationKind::Star
                    | AnnotationKind::Cross
                    | AnnotationKind::Parallelogram
                    | AnnotationKind::Cylinder
                    | AnnotationKind::Prism
                    | AnnotationKind::Cone
                    | AnnotationKind::Sphere
                    | AnnotationKind::HexagonalPrism
                    | AnnotationKind::Torus
                    | AnnotationKind::Tetrahedron => crate::shapes::name(a.kind),
                    AnnotationKind::Text => "Text",
                    AnnotationKind::Stamp => "Stamp",
                    AnnotationKind::Fill => "Fill",
                    AnnotationKind::MoveArea => "Moved area",
                    AnnotationKind::DeleteArea => "Deleted area",
                    AnnotationKind::Arrow => "Arrow",
                    AnnotationKind::Rectangle => "Rectangle",
                    AnnotationKind::Ellipse => "Ellipse",
                    AnnotationKind::Magnify => "Magnify",
                    AnnotationKind::Spotlight => "Spotlight",
                    AnnotationKind::Simplify => "Simplify",
                    AnnotationKind::Blur => "Blur",
                    AnnotationKind::Pixelate => "Pixelate",
                    AnnotationKind::LocalAdjust => "Local adjustment",
                    AnnotationKind::Step => "Step",
                    AnnotationKind::Callout => "Callout",
                    AnnotationKind::Highlighter => "Highlight",
                    AnnotationKind::Freehand => "Pen stroke",
                };
                format!("{kind} {}", i + 1)
            }
        }
    }
}

impl EditorState {
    pub(super) fn can_edit_selection(&self, document: &Document) -> bool {
        editable(document, &self.selected_indices(document))
    }

    fn selected_layer(&self, document: &Document) -> Option<LayerTarget> {
        let indices = self.selected_indices(document);
        if let Some(target) = self.layer_target
            && target.indices(document) == indices
        {
            return Some(target);
        }
        let first = *indices.first()?;
        if let Some(id) = document.annotations[first].group_id {
            let target = LayerTarget::Group(id);
            if target.indices(document) == indices {
                return Some(target);
            }
        }
        (indices.len() == 1).then_some(LayerTarget::Annotation(first))
    }

    fn change_layer(
        &mut self,
        target: LayerTarget,
        settings: LayerSettings,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        let before = document.edit_state();
        for i in target.indices(document) {
            match target {
                LayerTarget::Annotation(_) => document.annotations[i].layer = settings.clone(),
                LayerTarget::Group(_) => document.annotations[i].group_layer = settings.clone(),
            }
        }
        if let Err(error) = crate::document::validate_document(document) {
            document.annotations = before.annotations;
            self.image_error = Some(error);
            return;
        }
        history.commit(before, document);
    }

    pub(super) fn arrange_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        use canvas_menu::{MenuIcon, item};
        use inspector_widgets::Glyph;
        let indices = self.selected_indices(document);
        let editable = self.can_edit_selection(document);
        for (label, front, extreme) in STACK_ORDER_ACTIONS.into_iter().rev() {
            let enabled = editable
                && if front {
                    indices
                        .first()
                        .is_some_and(|&i| i + indices.len() < document.annotations.len())
                } else {
                    indices.last().is_some_and(|&i| i + 1 > indices.len())
                };
            if item(
                ui,
                label,
                MenuIcon::Glyph(Glyph::Order { front, extreme }),
                enabled,
            )
            .clicked()
            {
                self.reorder_layer(document, history, front, extreme);
                ui.close();
                return;
            }
        }
        if let Some(target) = self.selected_layer(document)
            && let Some(settings) = target.settings(document)
        {
            let parent_locked = matches!(target, LayerTarget::Annotation(i) if document.annotations[i].group_layer.locked);
            let label = if settings.locked {
                "Unlock layer"
            } else {
                "Lock layer"
            };
            ui.separator();
            if item(
                ui,
                label,
                MenuIcon::Glyph(Glyph::Lock(!settings.locked)),
                !parent_locked,
            )
            .disabled_hint("Locked by its group")
            .clicked()
            {
                let mut next = settings.clone();
                next.locked = !next.locked;
                self.finish_properties(document, history);
                self.change_layer(target, next, document, history);
                ui.close();
            }
        }
        if item(ui, "Open Layers", MenuIcon::App(DialogIcon::Layers), true).clicked() {
            self.inspector.show(InspectorPanel::Layers);
            ui.close();
        }
    }

    pub(super) fn layers_panel(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        use inspector_widgets::{Glyph, help_section, tile};
        ui.spacing_mut().item_spacing = Vec2::new(5., 5.);
        let mut select_all = false;
        ui.horizontal(|ui| {
            self.inspector.help_heading(ui, "Layers", "Layer help", |ui| {
                help_section(ui, "Read the layer stack", "Layers higher in the list sit in front.");
                help_section(ui, "Hide or protect a layer", "Use the eye to hide artwork on the canvas and in exports. Use the lock to protect it from edits.");
                help_section(ui, "Select or rename layers", "Shift-click to select multiple rows. Double-click a name to rename it.");
                help_section(ui, "Group layers", "Shift-click two or more layers, then choose Group to move, hide, or lock them together. Expand the group to edit individual layers, or choose Ungroup to separate them.");
                if annotations_hint(ui.button("All annotations")).clicked() {
                    select_all = true;
                    ui.close();
                }
            });
            ui.weak(document.annotations.len().to_string());
        });
        if select_all {
            self.select_all_annotations(document, history);
        }
        if !document.annotations.is_empty() {
            ui.add_enabled_ui(self.can_edit_selection(document), |ui| {
                ui.horizontal(|ui| {
                    let size = Vec2::new((ui.available_width() - 15.) / 4., 26.);
                    for (label, front, extreme) in STACK_ORDER_ACTIONS {
                        if tile(
                            ui,
                            label,
                            Glyph::Order { front, extreme },
                            size,
                            false,
                            false,
                        )
                        .hover_hint(label)
                        .clicked()
                        {
                            self.reorder_layer(document, history, front, extreme);
                        }
                    }
                });
            });
            ui.add_space(3.);
        } else {
            let (r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 66.), Sense::hover());
            inspector_widgets::paint_glyph(
                ui.painter(),
                r.center(),
                Glyph::Stack,
                crate::appearance::palette(ui.ctx()).muted,
                34.,
            );
            ui.label(egui::RichText::new("Your artwork will appear here").strong());
            ui.small("Add an arrow, text, shape or stamp.");
        }
        let mut seen = BTreeSet::new();
        for i in (0..document.annotations.len()).rev() {
            if let Some(id) = document.annotations[i].group_id {
                if !seen.insert(id) {
                    continue;
                }
                let target = LayerTarget::Group(id);
                egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    ui.make_persistent_id(("layer-group", id)),
                    true,
                )
                .show_header(ui, |ui| self.layer_row(ui, target, document, history))
                .body(|ui| {
                    for child in target.indices(document).into_iter().rev() {
                        self.layer_row(ui, LayerTarget::Annotation(child), document, history);
                    }
                });
            } else {
                self.layer_row(ui, LayerTarget::Annotation(i), document, history);
            }
        }
        let indices = self.selected_indices(document);
        if !indices.is_empty() {
            ui.add_space(5.);
            ui.separator();
            ui.horizontal(|ui| {
                let size = Vec2::new((ui.available_width() - 15.) / 4., 46.);
                let target = self.selected_layer(document);
                ui.add_enabled_ui(target.is_some(), |ui| {
                    if tile(
                        ui,
                        "Rename…",
                        Glyph::App(DialogIcon::Edit),
                        size,
                        false,
                        true,
                    )
                    .hover_hint("Rename the selected layer or group")
                    .clicked()
                    {
                        let target = target.unwrap();
                        self.rename_layer = Some(RenameDraft {
                            target,
                            name: target.settings(document).unwrap().name.clone(),
                            focus: true,
                        });
                    }
                });
                let grouped = indices
                    .iter()
                    .any(|&i| document.annotations[i].group_id.is_some());
                ui.add_enabled_ui(
                    self.can_edit_selection(document) && (grouped || indices.len() >= 2),
                    |ui| {
                        if tile(
                            ui,
                            if grouped { "Ungroup" } else { "Group" },
                            Glyph::Group(grouped),
                            size,
                            false,
                            true,
                        )
                        .hover_hint("Group: Command/Ctrl+G · Ungroup: Command/Ctrl+Shift+G")
                        .clicked()
                        {
                            if grouped {
                                self.ungroup_selection(document, history);
                            } else {
                                self.group_selection(document, history);
                            }
                        }
                    },
                );
                if tile(ui, "Duplicate", Glyph::Copy, size, false, true)
                    .hover_hint("Create an independent copy · Command/Ctrl+D")
                    .clicked()
                {
                    self.duplicate_selection(document, history);
                }
                ui.add_enabled_ui(self.can_edit_selection(document), |ui| {
                    if tile(
                        ui,
                        "Delete",
                        Glyph::App(DialogIcon::Trash),
                        size,
                        false,
                        true,
                    )
                    .hover_hint("Delete selected layers · Delete")
                    .clicked()
                    {
                        self.delete(document, history);
                    }
                });
            });
            ui.menu_button("Arrange ▾", |ui| {
                self.layout_controls(ui, document, history)
            });
        }
    }

    fn layer_row(
        &mut self,
        ui: &mut egui::Ui,
        target: LayerTarget,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        use inspector_widgets::Glyph;
        let indices = target.indices(document);
        let selection = self.selected_indices(document);
        let selected = !indices.is_empty() && indices.iter().all(|i| selection.contains(i));
        let mut settings = target.settings(document).unwrap().clone();
        let label = target.label(document);
        let parent_hidden = matches!(target,LayerTarget::Annotation(i) if document.annotations[i].group_layer.hidden);
        let parent_locked = matches!(target,LayerTarget::Annotation(i) if document.annotations[i].group_layer.locked);
        let visible = !settings.hidden && !parent_hidden;
        let locked = settings.locked || parent_locked;
        ui.push_id(target, |ui| {
            egui::Frame::new()
                .fill(if selected {
                    crate::appearance::palette(ui.ctx()).cream
                } else {
                    crate::appearance::palette(ui.ctx()).paper
                })
                .stroke(Stroke::new(
                    1_f32,
                    if selected {
                        crate::appearance::palette(ui.ctx()).accent
                    } else {
                        crate::appearance::palette(ui.ctx()).border
                    },
                ))
                .corner_radius(5)
                .inner_margin(4)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.;
                        let (badge, _) = ui.allocate_exact_size(Vec2::splat(24.), Sense::hover());
                        match target {
                            LayerTarget::Group(_) => inspector_widgets::paint_glyph(
                                ui.painter(),
                                badge.center(),
                                Glyph::Stack,
                                crate::appearance::palette(ui.ctx()).ink,
                                19.,
                            ),
                            LayerTarget::Annotation(i) => {
                                paint_layer_badge(ui, badge, &document.annotations[i])
                            }
                        }
                        let response = ui.add_sized(
                            [(ui.available_width() - 56.).max(20.), 28.],
                            egui::Button::new(egui::RichText::new(&label).size(12.).color(
                                if visible {
                                    crate::appearance::palette(ui.ctx()).ink
                                } else {
                                    crate::appearance::palette(ui.ctx()).muted
                                },
                            ))
                            .frame(false)
                            .truncate(),
                        );
                        response.clone().hover_hint(format!(
                            "{label}{}",
                            if matches!(target, LayerTarget::Group(_)) {
                                format!(" · {} layers", indices.len())
                            } else {
                                String::new()
                            }
                        ));
                        if response.clicked() {
                            self.tool = Tool::Select;
                            self.choose_annotation(
                                indices.first().copied(),
                                ui.input(|i| i.modifiers.shift),
                                matches!(target, LayerTarget::Annotation(_)),
                                document,
                            );
                            self.area = None;
                            self.area_mask.clear();
                            self.pixel_mask = None;
                            self.area_aspect_ratio = None;
                            self.layer_target = Some(target);
                            self.focus_canvas = true;
                        }
                        if selected
                            && self.layer_target == Some(target)
                            && response.double_clicked()
                        {
                            self.rename_layer = Some(RenameDraft {
                                target,
                                name: settings.name.clone(),
                                focus: true,
                            });
                        }
                        ui.add_enabled_ui(!parent_hidden, |ui| {
                            if layer_toggle(
                                ui,
                                &format!("Show {label}"),
                                LayerToggle::Visibility(visible),
                            )
                            .hover_hint(if visible { "Hide layer" } else { "Show layer" })
                            .disabled_hint("Hidden by its group")
                            .clicked()
                            {
                                settings.hidden = !settings.hidden;
                                self.change_layer(target, settings.clone(), document, history);
                            }
                        });
                        ui.add_enabled_ui(!parent_locked, |ui| {
                            if layer_toggle(ui, &format!("Lock {label}"), LayerToggle::Lock(locked))
                                .hover_hint(if locked { "Unlock layer" } else { "Lock layer" })
                                .disabled_hint("Locked by its group")
                                .clicked()
                            {
                                settings.locked = !settings.locked;
                                self.change_layer(target, settings.clone(), document, history);
                            }
                        });
                    });
                });
        });
    }

    pub(super) fn reorder_layer(
        &mut self,
        document: &mut Document,
        history: &mut EditHistory,
        front: bool,
        extreme: bool,
    ) {
        self.finish_properties(document, history);
        if extreme {
            self.reorder_extreme(document, history, front);
        } else {
            self.reorder(document, history, front);
        }
    }

    fn reorder_extreme(&mut self, document: &mut Document, history: &mut EditHistory, front: bool) {
        let indices = self.selected_indices(document);
        if !editable(document, &indices) {
            return;
        }
        let before = document.edit_state();
        let (selected, rest): (Vec<_>, Vec<_>) = document
            .annotations
            .iter()
            .cloned()
            .enumerate()
            .partition(|(i, _)| indices.binary_search(i).is_ok());
        let start = if front { rest.len() } else { 0 };
        let count = selected.len();
        document.annotations = if front {
            rest.into_iter().chain(selected)
        } else {
            selected.into_iter().chain(rest)
        }
        .map(|(_, a)| a)
        .collect();
        self.set_selection((start..start + count).collect(), document);
        history.commit(before, document);
        self.focus_canvas = true;
    }

    pub(super) fn layer_rename_dialog(
        &mut self,
        ctx: &egui::Context,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        let Some(draft) = &mut self.rename_layer else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        let modal = Dialog::new(
            "Rename layer",
            "Give this layer a name you can find.",
            DialogIcon::Edit,
            360.,
        )
        .modal(ctx, egui::Id::new("rename-layer"), |ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut draft.name)
                    .char_limit(64)
                    .desired_width(f32::INFINITY)
                    .hint_text("Layer name"),
            );
            if draft.focus {
                response.request_focus();
                draft.focus = false;
            }
            ui.weak("Leave blank to restore the automatic name.");
            ui.add_space(12.0);
            dialogs::actions(ui, |ui| {
                cancel = dialogs::secondary(ui, "Cancel", DialogIcon::Close).clicked();
                apply = dialogs::primary(ui, "Rename", DialogIcon::Check).clicked();
            });
            apply |= ui.input(|i| i.key_pressed(Key::Enter));
        });
        if apply {
            let draft = self.rename_layer.take().unwrap();
            if let Some(mut settings) = draft.target.settings(document).cloned() {
                settings.name = draft.name.trim().to_owned();
                self.change_layer(draft.target, settings, document, history);
            }
        } else if cancel || modal.should_close() {
            self.rename_layer = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{document, export, markup_tests::object};
    use std::sync::Arc;

    fn fixture() -> Document {
        let mut d = Document {
            image: Arc::new(image::RgbaImage::from_pixel(
                800,
                600,
                image::Rgba([246, 248, 251, 255]),
            )),
            geometry: Default::default(),
            annotations: vec![
                object(AnnotationKind::Rectangle, [60., 90.], [160., 160.]),
                object(AnnotationKind::Ellipse, [260., 180.], [400., 280.]),
                object(AnnotationKind::Arrow, [610., 350.], [730., 440.]),
            ],
        };
        d.annotations[0].group_id = Some(1);
        d.annotations[1].group_id = Some(1);
        for (i, a) in d.annotations.iter_mut().enumerate() {
            a.layer.name = format!("Artwork {}", i + 1);
            a.color = [[0, 125, 137, 255], [230, 66, 55, 255], [62, 100, 220, 255]][i];
        }
        d
    }

    #[test]
    fn group_settings_preserve_member_flags_and_undo_atomically() {
        let mut d = fixture();
        d.annotations[0].layer.hidden = true;
        d.annotations[0].layer.locked = true;
        let before = d.edit_state();
        let mut h = EditHistory::new(before.clone());
        let mut e = EditorState::default();
        let target = LayerTarget::Group(1);
        let mut settings = LayerSettings {
            object_id: None,
            name: "Review notes".into(),
            hidden: true,
            locked: true,
            ..Default::default()
        };
        e.change_layer(target, settings.clone(), &mut d, &mut h);
        assert!(
            d.annotations[..2]
                .iter()
                .all(|a| !a.visible() && a.locked())
        );
        assert_eq!(d.annotations[0].group_layer, d.annotations[1].group_layer);
        settings.hidden = false;
        settings.locked = false;
        e.change_layer(target, settings, &mut d, &mut h);
        assert!(!d.annotations[0].visible());
        assert!(d.annotations[0].locked());
        assert!(d.annotations[1].visible());
        assert!(!d.annotations[1].locked());
        assert!(h.undo(&mut d));
        assert!(h.undo(&mut d));
        assert_eq!(d.edit_state(), before);
        assert!(h.redo(&mut d));
        assert_eq!(d.annotations[0].group_layer.name, "Review notes");
    }

    #[test]
    fn hidden_layers_and_effects_are_absent_from_every_output() {
        let mut d = fixture();
        for kind in [
            AnnotationKind::Text,
            AnnotationKind::Blur,
            AnnotationKind::Pixelate,
            AnnotationKind::Freehand,
            AnnotationKind::Callout,
            AnnotationKind::Step,
            AnnotationKind::Highlighter,
        ] {
            let mut a = object(kind, [100., 100.], [400., 300.]);
            if kind == AnnotationKind::Freehand {
                a.points = vec![a.start, a.end];
            }
            if kind == AnnotationKind::Text {
                a.text = "Hidden text".into();
            }
            a.layer.hidden = true;
            d.annotations.push(a);
        }
        for a in &mut d.annotations[..2] {
            a.group_layer.hidden = true;
        }
        let mut visible = d.clone();
        visible.annotations.retain(Annotation::visible);
        assert_eq!(
            render::flatten(&d).unwrap(),
            render::flatten(&visible).unwrap()
        );
        assert_eq!(
            render::thumbnail(&d, 200, 150).unwrap(),
            render::thumbnail(&visible, 200, 150).unwrap()
        );
        assert_eq!(
            render::privacy_preview(&d, 200).unwrap(),
            render::privacy_preview(&visible, 200).unwrap()
        );
        let dir = tempfile::tempdir().unwrap();
        // Quantized GIF and native HEIF have separate codec/flattened-copy tests.
        for format in export::ExportFormat::ALL.into_iter().filter(|format| {
            !matches!(
                format,
                crate::export::ExportFormat::Gif | crate::export::ExportFormat::Heif
            )
        }) {
            let a = dir.path().join(format!("layers.{}", format.extension()));
            let b = dir.path().join(format!("visible.{}", format.extension()));
            let options = export::ExportOptions {
                format,
                ..Default::default()
            };
            export::save(&d, &a, options).unwrap();
            export::save(&visible, &b, options).unwrap();
            assert_eq!(std::fs::read(a).unwrap(), std::fs::read(b).unwrap());
        }
        let path = dir.path().join("layers.myimage");
        document::save_project(&d, &path).unwrap();
        let loaded = document::load_project(&path).unwrap();
        assert_eq!(loaded.edit_state(), d.edit_state());
        assert_eq!(loaded.image, d.image);
    }

    #[test]
    fn locked_selection_rejects_geometry_style_delete_layout_and_group_changes() {
        let mut d = fixture();
        d.annotations[0].layer.locked = true;
        let before = d.edit_state();
        let mut h = EditHistory::new(before.clone());
        let mut e = EditorState::default();
        e.set_selection(vec![0, 1, 2], &d);
        e.delete(&mut d, &mut h);
        e.reorder(&mut d, &mut h, true);
        e.reorder_extreme(&mut d, &mut h, false);
        e.group_selection(&mut d, &mut h);
        e.ungroup_selection(&mut d, &mut h);
        e.apply_layout(
            annotation_layout::LayoutAction::Align { axis: 0, anchor: 0 },
            &mut d,
            &mut h,
        );
        for kind in [
            GestureKind::Move(0),
            GestureKind::Resize(0, Handle::BottomRight),
            GestureKind::MoveMany(vec![0, 1]),
            GestureKind::ResizeMany(vec![0, 1], Handle::BottomRight),
        ] {
            e.gesture = Some(Gesture {
                kind,
                before: before.clone(),
                origin: Point { x: 0., y: 0. },
                preview_geometry: None,
            });
            e.update_gesture(Point { x: 300., y: 300. }, &mut d);
            e.update_snapped_gesture(Point { x: 350., y: 350. }, &mut d, false);
            assert_eq!(d.edit_state(), before);
        }
        e.gesture = None;
        e.select(Some(0), &d);
        e.color = [1; 4];
        e.apply_inspector(&mut d, &mut h);
        assert_eq!(d.edit_state(), before);
        assert!(!h.undo(&mut d));
        assert_eq!(
            hit_document_annotation(&d, Point { x: 100., y: 120. }, 1.),
            None
        );
        // Clicking an unlocked member selects its group without starting a destructive gesture.
        e.clear_selection();
        e.begin_selection_gesture(Point { x: 330., y: 230. }, 1., &mut d, false, false);
        assert!(e.gesture.is_none());
        assert_eq!(e.selected_indices(&d), vec![0, 1]);
    }

    #[test]
    fn eraser_preserves_hidden_and_locked_strokes_and_their_metadata() {
        let mut strokes = Vec::new();
        for i in 0..3 {
            let mut a = object(AnnotationKind::Freehand, [0., 50.], [100., 50.]);
            a.points = vec![a.start, a.end];
            a.layer.name = format!("Stroke {i}");
            a.layer.hidden = i == 0;
            a.layer.locked = i == 1;
            strokes.push(a);
        }
        let result = freehand::erase(
            &strokes,
            Point { x: 50., y: 0. },
            Point { x: 50., y: 100. },
            10.,
        )
        .unwrap()
        .unwrap();
        assert_eq!(&result[..2], &strokes[..2]);
        assert_eq!(result.len(), 4);
        assert!(result[2..].iter().all(|a| a.layer.name == "Stroke 2"));
    }

    #[test]
    fn ungroup_and_duplicate_keep_visibility_and_valid_group_metadata() {
        let mut d = fixture();
        for a in &mut d.annotations[..2] {
            a.group_layer.hidden = true;
            a.group_layer.name = "Hidden group".into();
        }
        let mut h = EditHistory::new(d.edit_state());
        let mut e = EditorState::default();
        e.set_selection(vec![0, 1], &d);
        e.duplicate_selection(&mut d, &mut h);
        assert_ne!(d.annotations[3].group_id, d.annotations[0].group_id);
        assert_eq!(d.annotations[3].group_layer, d.annotations[0].group_layer);
        e.select(Some(0), &d);
        e.duplicate_selection(&mut d, &mut h);
        assert!(d.annotations[5].layer.hidden);
        assert!(d.annotations[5].group_id.is_none());
        assert_eq!(d.annotations[5].group_layer, LayerSettings::default());
        e.select(Some(0), &d);
        e.ungroup_selection(&mut d, &mut h);
        assert!(
            d.annotations[..2]
                .iter()
                .all(|a| a.group_id.is_none() && a.layer.hidden)
        );
        document::validate_document(&d).unwrap();
    }

    #[test]
    fn stack_reordering_keeps_group_members_editable_and_undo_is_one_step() {
        let mut d = fixture();
        let original = d.edit_state();
        let mut h = EditHistory::new(original.clone());
        let mut e = EditorState::default();
        e.set_selection(vec![0, 1], &d);
        e.reorder_extreme(&mut d, &mut h, true);
        assert_eq!(d.annotations[0].layer.name, "Artwork 3");
        assert_eq!(e.selected_indices(&d), vec![1, 2]);
        assert!(d.annotations[1..].iter().all(|a| a.group_id == Some(1)));
        assert!(h.undo(&mut d));
        assert_eq!(d.edit_state(), original);
        assert!(!h.undo(&mut d));
        e.set_selection(vec![2], &d);
        e.reorder_extreme(&mut d, &mut h, false);
        assert_eq!(d.annotations[0].layer.name, "Artwork 3");
        assert!(h.undo(&mut d));
        assert_eq!(d.edit_state(), original);
    }

    #[test]
    fn invalid_rename_is_atomic_and_does_not_add_undo() {
        let mut d = fixture();
        let original = d.edit_state();
        let mut h = EditHistory::new(original.clone());
        let mut e = EditorState::default();
        for name in ["invalid\nname".into(), "x".repeat(257)] {
            e.change_layer(
                LayerTarget::Group(1),
                LayerSettings {
                    name,
                    ..Default::default()
                },
                &mut d,
                &mut h,
            );
            assert_eq!(d.edit_state(), original);
            assert!(!h.undo(&mut d));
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
        ctx.run(input, |ctx| {
            egui::TopBottomPanel::top("test-ribbon").show(ctx, |ui| {
                ui.horizontal(|ui| e.toolbar(ui, d, h));
            });
            egui::CentralPanel::default().show(ctx, |ui| {
                e.ui(ui, d, h, texture, &mut Default::default());
            });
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
        let input = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 1000.0))),
            ..Default::default()
        };
        ctx.enable_accesskit();
        let frame = ui_frame(e, d, h, ctx, texture, input());
        let at = frame
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.label() == Some(label))
                    .then(|| node.bounds())
                    .flatten()
                    .map(|r| egui::pos2(((r.x0 + r.x1) * 0.5) as f32, ((r.y0 + r.y1) * 0.5) as f32))
            })
            .unwrap_or_else(|| panic!("Missing accessible control: {label}"));
        for pressed in [true, false] {
            let mut input = input();
            input.events = vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ];
            ui_frame(e, d, h, ctx, texture, input);
        }
    }

    #[test]
    fn actual_layers_controls_toggle_rename_reorder_and_preserve_undo() {
        let ctx = egui::Context::default();
        crate::appearance::apply(&ctx);
        let texture = ctx.load_texture(
            "layers UI",
            egui::ColorImage::new([1, 1], vec![Color32::WHITE]),
            Default::default(),
        );
        let mut d = fixture();
        let original = d.edit_state();
        let mut h = EditHistory::new(original.clone());
        let mut e = EditorState::default();
        click_label("Properties", &mut e, &mut d, &mut h, &ctx, &texture);
        click_label("Show Layers panel", &mut e, &mut d, &mut h, &ctx, &texture);
        assert!(e.inspector.is(InspectorPanel::Layers));
        click_label("Group 1", &mut e, &mut d, &mut h, &ctx, &texture);
        assert_eq!(e.selected_indices(&d), vec![0, 1]);
        click_label("Show Group 1", &mut e, &mut d, &mut h, &ctx, &texture);
        assert!(
            d.annotations[..2].iter().all(|a| !a.visible()),
            "selection={:?} error={:?} layers={:?}",
            e.selected_indices(&d),
            e.image_error,
            d.annotations
                .iter()
                .map(|a| (&a.layer, &a.group_layer))
                .collect::<Vec<_>>()
        );
        click_label("Lock Group 1", &mut e, &mut d, &mut h, &ctx, &texture);
        assert!(d.annotations[..2].iter().all(Annotation::locked));
        click_label("Rename…", &mut e, &mut d, &mut h, &ctx, &texture);
        assert!(e.has_modal());
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 1000.))),
            events: vec![egui::Event::Text("Important notes".into())],
            ..Default::default()
        };
        ui_frame(&mut e, &mut d, &mut h, &ctx, &texture, input);
        click_label("Rename", &mut e, &mut d, &mut h, &ctx, &texture);
        assert!(!e.has_modal());
        assert_eq!(d.annotations[0].group_layer.name, "Important notes");
        click_label(
            "Lock Important notes",
            &mut e,
            &mut d,
            &mut h,
            &ctx,
            &texture,
        );
        click_label("Bring to front", &mut e, &mut d, &mut h, &ctx, &texture);
        assert_eq!(d.annotations[0].layer.name, "Artwork 3");
        for _ in 0..5 {
            assert!(h.undo(&mut d));
        }
        assert_eq!(d.edit_state(), original);
        assert!(!h.undo(&mut d));
    }

    #[test]
    #[ignore = "manual native layer review fixture"]
    fn layers_review_fixture() {
        let dir = std::path::PathBuf::from(std::env::var("MYIMAGE_LAYERS_REVIEW_DIR").unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        let mut d = fixture();
        for a in &mut d.annotations[..2] {
            a.group_layer.name = "Design notes".into();
        }
        document::save_project(&d, &dir.join("layers-review.myimage")).unwrap();
    }
}
