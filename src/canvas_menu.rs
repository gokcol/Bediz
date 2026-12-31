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
    let stroke = Stroke::new(1.5_f32, color);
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
                Stroke::new(1_f32, color.gamma_multiply(0.5)),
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
const MENU_WIDTH: f32 = 246.;

// Size the scrollable part against the window, not the space below the pointer.
// This gives Popup its true height so it can flip above the anchor when needed.
fn menu_panel(ui: &mut egui::Ui, width: f32, contents: impl FnOnce(&mut egui::Ui)) {
    let bounds = ui.ctx().content_rect();
    let margin = egui::Frame::menu(ui.style()).total_margin().sum() + Vec2::splat(8.);
    let height = (bounds.height() - margin.y).max(1.);
    ui.set_width(width.min((bounds.width() - margin.x).max(1.)));
    ui.set_max_height(height);
    let spacing = ui.spacing_mut();
    spacing.item_spacing = Vec2::new(4., 1.);
    spacing.interact_size.y = 26.;
    spacing.button_padding = Vec2::new(5., 2.);
    let mut scroll = egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .min_scrolled_height(1.)
        .max_height(height);
    // Reopening a long menu should start at Undo, even after scrolling to Delete.
    let root = egui::containers::menu::find_menu_root(ui).id;
    if ui.ctx().read_response(root).is_none() || ui.input(|i| i.pointer.secondary_clicked()) {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    let output = scroll.show(ui, contents);
    let visible = output.inner_rect;
    let more_below = output.content_size.y - visible.height() - output.state.offset.y;
    let palette = crate::appearance::palette(ui.ctx());
    for (distance, edge, sign) in [
        (output.state.offset.y, visible.center_top(), 1.),
        (more_below, visible.center_bottom(), -1.),
    ] {
        if distance > 1. {
            let center = edge + Vec2::new(0., sign * 3.);
            ui.painter().rect_filled(
                Rect::from_center_size(center, Vec2::new(20., 9.)),
                4.,
                palette.surface,
            );
            ui.painter().add(egui::Shape::line(
                vec![
                    center + Vec2::new(-4., sign * 1.5),
                    center - Vec2::Y * sign * 1.5,
                    center + Vec2::new(4., sign * 1.5),
                ],
                Stroke::new(1.4_f32, palette.muted),
            ));
        }
    }
}

enum RowEnd<'a> {
    Plain,
    Shortcut(&'a str),
    Submenu,
}

pub(super) fn item(
    ui: &mut egui::Ui,
    label: &str,
    icon: MenuIcon,
    enabled: bool,
) -> egui::Response {
    row(ui, label, icon, enabled, RowEnd::Plain)
}

fn row(
    ui: &mut egui::Ui,
    label: &str,
    icon: MenuIcon,
    enabled: bool,
    end: RowEnd<'_>,
) -> egui::Response {
    use crate::appearance::{self, TileTone};
    ui.add_enabled_ui(enabled, |ui| {
        let palette = appearance::palette(ui.ctx());
        let font = egui::FontId::proportional(13.);
        let width = if ui.layout().main_dir().is_horizontal() {
            // Resize shares a row with the quick step buttons.
            ui.painter()
                .layout_no_wrap(label.into(), font.clone(), palette.ink)
                .size()
                .x
                + 36.
        } else {
            ui.available_width()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 27.), Sense::click());
        response.widget_info(|| {
            let name = match end {
                RowEnd::Submenu => format!("{label} submenu"),
                _ => label.to_owned(),
            };
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name)
        });
        let p = ui.painter();
        if response.hovered() || response.has_focus() {
            p.rect_filled(rect, 5., palette.cream);
        }
        let tone = match icon {
            MenuIcon::App(DialogIcon::Trash) => TileTone::Clay,
            MenuIcon::Glyph(inspector_widgets::Glyph::Stack) | MenuIcon::Tool(_) => {
                TileTone::Violet
            }
            MenuIcon::Paste | MenuIcon::App(DialogIcon::Copy | DialogIcon::Fit) => TileTone::Teal,
            _ => TileTone::Blue,
        };
        let ink = appearance::satin_ink(ui.ctx(), tone);
        paint(ui, rect.left_center() + Vec2::X * 15., icon, ink);
        let text = p.text(
            rect.left_center() + Vec2::X * 31.,
            egui::Align2::LEFT_CENTER,
            label,
            font,
            if matches!(icon, MenuIcon::App(DialogIcon::Trash)) {
                ink
            } else {
                palette.ink
            },
        );
        match end {
            RowEnd::Plain => {}
            RowEnd::Submenu => appearance::icon(
                p,
                rect.right_center() - Vec2::X * 14.,
                DialogIcon::Forward,
                palette.muted,
                13.,
            ),
            RowEnd::Shortcut(keys) => {
                let hint =
                    p.layout_no_wrap(keys.into(), egui::FontId::proportional(11.5), palette.muted);
                let pos = rect.right_center() - egui::vec2(hint.size().x + 10., hint.size().y / 2.);
                if pos.x >= text.right() + 4. {
                    p.galley(pos, hint, palette.muted);
                }
            }
        }
        response.on_hover_cursor(CursorIcon::PointingHand)
    })
    .inner
}

pub(super) fn command(
    ui: &mut egui::Ui,
    label: &str,
    icon: MenuIcon,
    enabled: bool,
    key: Key,
    shift: bool,
) -> egui::Response {
    let modifiers = if shift {
        Modifiers::COMMAND | Modifiers::SHIFT
    } else {
        Modifiers::COMMAND
    };
    let shortcut = ui
        .ctx()
        .format_shortcut(&egui::KeyboardShortcut::new(modifiers, key));
    row(ui, label, icon, enabled, RowEnd::Shortcut(&shortcut))
}

fn submenu(
    ui: &mut egui::Ui,
    label: &str,
    icon: MenuIcon,
    width: f32,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let mut button = row(ui, label, icon, true, RowEnd::Submenu);
    // SubMenu uses the raw button rect for hover. Never let an offscreen row
    // open through a scroll boundary or steal input from another menu.
    button.rect = button.rect.intersect(button.interact_rect);
    if !button.rect.is_positive() {
        return;
    }
    use egui::containers::menu::{MenuConfig, SubMenu};
    // Keep the child beside the row even when the menu is taller than the
    // space both above and below it. Only shift the popup anchor, never the
    // hover target. This lets egui choose the left side at the right edge.
    let id = SubMenu::id_from_widget_id(button.id);
    if let Some(child) = ui.memory(|m| m.area_rect(id)) {
        let screen = ui.ctx().content_rect();
        let inset = egui::Frame::menu(ui.style()).total_margin().sum().y * 0.5;
        let top = (button.rect.top() - inset)
            .min(screen.bottom() - child.height())
            .max(screen.top());
        button.interact_rect.min.y = top + inset;
    }
    let mut menu = SubMenu::new();
    if button.clicked() {
        // On a fast tap the invisible first sizing pass can overlap the parent.
        // Don't interpret the same tap as an outside click.
        menu =
            menu.config(MenuConfig::new().close_behavior(egui::PopupCloseBehavior::IgnoreClicks));
    }
    menu.show(ui, &button, |ui| menu_panel(ui, width, contents));
}

pub(super) fn icon_item(ui: &mut egui::Ui, label: &str, icon: MenuIcon) -> egui::Response {
    let padding = ui.spacing().button_padding;
    ui.spacing_mut().button_padding = egui::Vec2::ZERO;
    let response = ui.add_sized([28., 24.], egui::Button::new(""));
    ui.spacing_mut().button_padding = padding;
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
            Stroke::new(1_f32, Color32::from_white_alpha(65)),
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
        ui.set_width(MENU_WIDTH.min(ui.available_width().max(240.)));
        if item(ui, "Canvas size…", MenuIcon::App(DialogIcon::Resize), true)
            .hover_hint("Add transparent canvas space around the image")
            .clicked()
        {
            self.open_canvas_size(document, history);
            ui.close();
        }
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

    /// Resolve the target once at the original click. Never follow the pointer
    /// as it moves through a submenu, or replace an existing multi-selection
    /// when the user clicks one of its members.
    pub(super) fn target_canvas_menu(
        &mut self,
        document: &Document,
        history: &mut EditHistory,
        at: Point,
        scale: f32,
    ) {
        if self.text_dialog.is_some()
            || self.gesture.is_some()
            || self.area_drag.is_some()
            || self.crop.is_some()
            || !self.region_vertices.is_empty()
            || self.area.is_some() && self.inside_area(at, document)
        {
            return;
        }
        let target = visible_annotation_hits(document, at, scale, true).next();
        if self.area.is_none()
            && target.is_some_and(|i| self.selected == Some(i) || self.additional.contains(&i))
        {
            return;
        }
        self.finish_properties(document, history);
        self.deselect_pixels();
        if let Some(index) = target {
            self.choose_annotation(Some(index), false, false, document);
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
        use inspector_widgets::Glyph;
        let hits = || visible_annotation_hits(document, at, scale, true);
        let Some(first) = hits().next() else { return };
        if self.selected == Some(first)
            && self.additional.is_empty()
            && document.annotations[first].group_id.is_none()
            && hits().nth(1).is_none()
        {
            return;
        }
        let mut action = None;
        submenu(
            ui,
            "Layers at this point",
            MenuIcon::App(DialogIcon::Layers),
            306.,
            |ui| {
                for index in hits() {
                    let row = Rect::from_min_size(
                        ui.next_widget_position(),
                        Vec2::new(ui.available_width(), 30.),
                    );
                    if !ui.is_rect_visible(row) {
                        ui.allocate_space(row.size());
                        continue;
                    }
                    let locked = document.annotations[index].locked();
                    let label = LayerTarget::Annotation(index).label(document);
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().interact_size.y = 30.;
                            let width = (ui.available_width()
                                - 4. * (30. + ui.spacing().item_spacing.x))
                                .max(40.);
                            if ui
                                .add_sized(
                                    [width, 30.],
                                    egui::Button::new((label.as_str(), egui::Atom::grow()))
                                        .truncate(),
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
                            } else if let Some(order) =
                                layer_order_actions(ui, Some(index), document.annotations.len())
                            {
                                action = Some((index, Some(order)));
                            }
                        });
                    });
                }
            },
        );
        if let Some((index, order)) = action {
            self.choose_tool(Tool::Select, document, history);
            self.choose_annotation(Some(index), false, true, document);
            if let Some((front, extreme)) = order {
                self.reorder_layer(document, history, front, extreme);
            }
            self.layer_target = self.selected.map(LayerTarget::Annotation);
        }
    }

    fn select_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        use inspector_widgets::Glyph;
        if command(
            ui,
            "Select all",
            MenuIcon::Glyph(Glyph::All),
            true,
            Key::A,
            false,
        )
        .clicked()
        {
            self.select_all_image(document, history);
            ui.close();
        }
        if command(
            ui,
            "Select all annotations",
            MenuIcon::Annotations,
            !document.annotations.is_empty(),
            Key::A,
            true,
        )
        .clicked()
        {
            self.inspector.select(InspectorPanel::Styles);
            self.select_all_annotations(document, history);
            ui.close();
        }
        if row(
            ui,
            "Deselect",
            MenuIcon::Glyph(Glyph::Clear),
            self.area.is_some() || self.selected.is_some(),
            RowEnd::Shortcut("Esc"),
        )
        .clicked()
        {
            self.deselect_pixels();
            self.focus_canvas = true;
            ui.close();
        }
    }

    fn view_menu(&mut self, ui: &mut egui::Ui) {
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
            ui.label("Zoom");
            ui.spacing_mut().slider_width = (ui.available_width() - 54.).max(32.);
            if crate::appearance::zoom_slider(ui, &mut self.zoom, 0.05..=8.).changed() {
                self.fit = false;
            }
            ui.small(format!("{:.0}%", self.zoom * 100.));
        });
    }

    fn canvas_image_actions(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        if !self.locked_reference {
            self.image_menu(ui, document, history);
            ui.separator();
        }
        if self.extract_text_button(ui, document, history)
            || !self.locked_reference && self.privacy_scan_button(ui, document, history, false)
        {
            ui.close();
        }
    }

    pub(super) fn canvas_menu(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        at: Option<(Point, f32)>,
    ) {
        use inspector_widgets::Glyph;
        menu_panel(ui, MENU_WIDTH, |ui| {
            for (redo, label, enabled) in [
                (false, "Undo", history.can_undo()),
                (true, "Redo", history.can_redo()),
            ] {
                if command(ui, label, MenuIcon::Rotate(redo), enabled, Key::Z, redo).clicked() {
                    self.restore_history(document, history, redo);
                    ui.close();
                    return;
                }
            }
            ui.separator();
            self.clipboard_buttons(ui, document, history);
            let pixels = self.area.is_some();
            let selected = self.selected.filter(|&i| i < document.annotations.len());
            let editable = self.can_edit_selection(document);
            if pixels {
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
            } else if let Some(index) = selected {
                let kind = document.annotations[index].kind;
                if self.additional.is_empty()
                    && matches!(kind, AnnotationKind::Text | AnnotationKind::Callout)
                    && item(ui, "Edit text…", MenuIcon::App(DialogIcon::Edit), editable).clicked()
                {
                    self.finish_properties(document, history);
                    self.open_text_editor(index, document.edit_state(), document);
                    ui.close();
                    return;
                }
                if command(
                    ui,
                    "Duplicate",
                    MenuIcon::App(DialogIcon::Copy),
                    true,
                    Key::D,
                    false,
                )
                .clicked()
                {
                    self.duplicate_selection(document, history);
                    ui.close();
                    return;
                }
            }
            if !pixels
                && !document.annotations.is_empty()
                && self.additional.is_empty()
                && selected.is_none_or(|i| {
                    let kind = document.annotations[i].kind;
                    !kind.is_area_edit() && kind != AnnotationKind::LocalAdjust
                })
                && item(
                    ui,
                    "Style Brush",
                    MenuIcon::Tool(Tool::StyleBrush),
                    true,
                        )
                .hover_hint(
                    "Copy an annotation’s appearance, then click compatible artwork to apply it",
                )
                .clicked()
            {
                self.start_style_brush(document, history, selected);
                ui.close();
                return;
            }
            ui.separator();
            if let Some(index) = selected.filter(|_| !pixels) {
                let multi = !self.additional.is_empty();
                if editable && (multi || document.annotations[index].kind.supports_rotation()) {
                    submenu(ui, "Transform", MenuIcon::Rotate(true), MENU_WIDTH, |ui| {
                        if multi {
                            self.compact_arrange(ui, document, history);
                        } else {
                            self.object_rotation_control(ui, document, history);
                        }
                    });
                }
                submenu(
                    ui,
                    "Arrange & Layers",
                    MenuIcon::Glyph(Glyph::Stack),
                    MENU_WIDTH,
                    |ui| {
                        self.arrange_menu(ui, document, history);
                    },
                );
            }
            if let Some((point, scale)) = at {
                self.layers_at_point_menu(ui, document, history, point, scale);
            }
            submenu(
                ui,
                "Select",
                MenuIcon::Glyph(Glyph::All),
                MENU_WIDTH,
                |ui| {
                    self.select_menu(ui, document, history);
                },
            );
            if at.is_none() {
                // The dedicated Image tools button still offers direct access.
                self.canvas_image_actions(ui, document, history);
            } else {
                submenu(
                    ui,
                    "Image",
                    MenuIcon::App(DialogIcon::View),
                    MENU_WIDTH,
                    |ui| {
                        self.canvas_image_actions(ui, document, history);
                    },
                );
            }
            submenu(
                ui,
                "View",
                MenuIcon::App(DialogIcon::Search),
                MENU_WIDTH,
                |ui| self.view_menu(ui),
            );
            if pixels || selected.is_some() {
                ui.separator();
                let (label, enabled) = if pixels {
                    (
                        "Delete selected area",
                        !self.locked_reference && (selected.is_none() || editable),
                    )
                } else {
                    ("Delete selected layers", editable)
                };
                let delete = if cfg!(target_os = "macos") {
                    "⌫"
                } else {
                    "Del"
                };
                if row(
                    ui,
                    label,
                    MenuIcon::App(DialogIcon::Trash),
                    enabled,
                    RowEnd::Shortcut(delete),
                )
                .hover_hint(if pixels {
                    "Clear the selected pixels to transparency on an editable layer"
                } else {
                    "Remove selected annotations or groups and keep underlying layers"
                })
                .clicked()
                {
                    self.delete_current_selection(document, history);
                    ui.close();
                }
            }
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
