use super::*;
use crate::appearance::{self, Icon as DialogIcon, TileTone, WorkspaceStyle};
use crate::dialogs::{self, Dialog};
use crate::storage::EditorDock;

#[path = "editor_dock.rs"]
pub(super) mod dock;

// The first pointer delta on a touchscreen can be the distance from the
// parked mouse to the contact. Only drag the list after the press frame.
fn toolbar_scroll(ui: &egui::Ui) -> egui::ScrollArea {
    egui::ScrollArea::vertical().scroll_source(egui::scroll_area::ScrollSource {
        drag: !ui.input(|i| i.pointer.primary_pressed()),
        ..Default::default()
    })
}

const SELECT_HINT: &str =
    "Click an object · Drag to select pixels · Choose the outline in Properties";

fn show_tool_hint(ui: &mut egui::Ui, tool: Tool, hint: &str, selected: bool) {
    ui.label(hint);
    if selected && !matches!(tool, Tool::Area | Tool::Stamp) {
        ui.label("Click again to return to Select.");
    }
    if tool.draws_annotation() {
        ui.label("Click existing artwork to select it.");
        ui.weak(if tool.places_on_click() {
            "Hold Option/Alt to place over artwork."
        } else {
            "Drag selected artwork to move it. Hold Option/Alt to draw over it."
        });
    }
}

fn toolbar_ink(ctx: &egui::Context, tool: Tool) -> Color32 {
    let tone = match tool {
        Tool::Select | Tool::Area | Tool::Crop | Tool::CutOut | Tool::Magnify => TileTone::Blue,
        Tool::Arrow
        | Tool::ConnectedArrow
        | Tool::Callout
        | Tool::Pen
        | Tool::Fill
        | Tool::StyleBrush => TileTone::Teal,
        Tool::Stamp | Tool::Highlighter | Tool::Step => TileTone::Clay,
        Tool::Text
        | Tool::Rectangle
        | Tool::Ellipse
        | Tool::Shape(_)
        | Tool::Wand
        | Tool::ScreenshotText => TileTone::Violet,
        Tool::Repair
        | Tool::Redact
        | Tool::Eraser
        | Tool::Blur
        | Tool::Pixelate
        | Tool::Simplify
        | Tool::Spotlight
        | Tool::Measure
        | Tool::ColorInspector => TileTone::Slate,
    };
    appearance::satin_ink(ctx, tone)
}

fn tool_face(
    ui: &egui::Ui,
    response: &egui::Response,
    rect: Rect,
    label: &str,
    selected: bool,
    day_ink: Color32,
    in_dock: bool,
) -> (Pos2, Color32) {
    let style = appearance::workspace(ui.ctx());
    let p = appearance::palette(ui.ctx());
    let solid = !in_dock && selected && style == WorkspaceStyle::NightStudio;
    let painter = ui.painter();
    if selected || response.hovered() || response.is_pointer_button_down_on() {
        let fill = if in_dock {
            p.surface
                .lerp_to_gamma(day_ink, if selected { 0.16 } else { 0.09 })
        } else if solid {
            p.highlight()
        } else if selected {
            p.cream
        } else {
            p.surface.lerp_to_gamma(p.highlight(), 0.10)
        };
        painter.rect_filled(rect, 8, fill);
        if in_dock && selected {
            painter.rect_stroke(
                rect,
                8,
                Stroke::new(1_f32, day_ink.gamma_multiply(0.26)),
                StrokeKind::Inside,
            );
        }
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(0.5),
            8,
            Stroke::new(1_f32, p.highlight()),
            StrokeKind::Inside,
        );
    }
    let mut center = rect.center();
    if response.is_pointer_button_down_on() {
        center.y += 0.75;
    }
    if !in_dock && style == WorkspaceStyle::Daylight {
        let color = if selected { p.highlight() } else { p.muted };
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.into(),
            appearance::heading(ui.ctx(), 11.),
            color,
        );
        job.wrap.max_width = rect.width() - 3.;
        job.wrap.max_rows = 1;
        let text = ui.fonts_mut(|f| f.layout_job(job));
        painter.galley(center + Vec2::new(0., 12.) - text.size() * 0.5, text, color);
        center.y -= 8.;
    }
    let ink = if in_dock {
        day_ink
    } else if solid {
        p.on_highlight()
    } else if selected {
        p.highlight()
    } else if style == WorkspaceStyle::Daylight {
        day_ink
    } else {
        // Use the same neutral stroke across the two icon-only palettes.
        p.ink.lerp_to_gamma(p.muted, 0.06)
    };
    (center, ink)
}

// The toolbar represents the Shapes group. Keep the individual outline for
// object previews and saved styles, and the chosen tool for drawing.
fn paint_toolbar_icon(
    painter: &egui::Painter,
    center: Pos2,
    tool: Tool,
    color: Color32,
    size: f32,
) {
    use crate::icon_style::{self, Glyph};
    if tool.kind().is_some_and(AnnotationKind::is_shape) {
        icon_style::paint(painter, center, Glyph::Shapes, color, size);
    } else {
        paint_tool_icon_sized(painter, center, tool, color, size);
    }
}

fn tool_button(
    ui: &mut egui::Ui,
    tool: Tool,
    label: &str,
    selected: bool,
    size: Vec2,
    in_dock: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    if ui.is_rect_visible(rect) {
        let (center, ink) = tool_face(
            ui,
            &response,
            rect,
            label,
            selected,
            toolbar_ink(ui.ctx(), tool),
            in_dock,
        );
        paint_toolbar_icon(
            ui.painter(),
            center,
            tool,
            ink,
            if in_dock { 21. } else { 19. },
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn paint_menu_row(ui: &egui::Ui, rect: Rect, response: &egui::Response, selected: bool) {
    let palette = appearance::palette(ui.ctx());
    let painter = ui.painter();
    if selected {
        painter.rect(
            rect,
            7,
            palette.accent.gamma_multiply(0.15),
            Stroke::new(1.25_f32, palette.accent),
            StrokeKind::Inside,
        );
    } else if response.hovered() || response.is_pointer_button_down_on() {
        painter.rect_filled(rect, 7, palette.cream);
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(2.),
            5,
            Stroke::new(1_f32, palette.ink),
            StrokeKind::Inside,
        );
    }
}

fn tool_menu_row(
    ui: &mut egui::Ui,
    tool: Tool,
    label: &str,
    hint: &str,
    selected: bool,
) -> egui::Response {
    let height = if ui.ctx().content_rect().height() < 720. {
        22.
    } else {
        27.
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    paint_menu_row(ui, rect, &response, selected);
    paint_toolbar_icon(
        ui.painter(),
        rect.left_center() + egui::vec2(14., 0.),
        tool,
        toolbar_ink(ui.ctx(), tool),
        16.,
    );
    ui.painter().text(
        rect.left_center() + egui::vec2(34., 0.),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.),
        appearance::palette(ui.ctx()).ink,
    );
    response.hover_hint_ui(|ui| show_tool_hint(ui, tool, hint, selected))
}

impl EditorState {
    pub(super) fn tools(&self) -> Vec<(Tool, &'static str, &'static str)> {
        let mut tools = vec![
            (
                Tool::ConnectedArrow,
                "Connected Arrows",
                "Connect two objects with an arrow that follows them",
            ),
            (
                Tool::Repair,
                "Smart Erase / Repair",
                "Repair a small region using surrounding colors or nearby texture",
            ),
            (
                Tool::ScreenshotText,
                "Edit Screenshot Text",
                "Recognize a text region and replace it with editable text",
            ),
            (
                Tool::Redact,
                "Redact for Sharing",
                "Cover private details and copy a flattened image",
            ),
            (
                Tool::StyleBrush,
                "Style Brush",
                "Copy appearance from one annotation to compatible artwork",
            ),
            (
                Tool::Measure,
                "Measure",
                "Measure output pixels and add a dimension label",
            ),
            (
                Tool::ColorInspector,
                "Color Inspector",
                "Sample image colors, copy HEX/RGB, or apply to artwork",
            ),
            (Tool::Area, "Select", SELECT_HINT),
            (Tool::Arrow, "Arrow", "Point to a detail"),
            (Tool::Text, "Text", "Write and format text"),
            (Tool::Callout, "Callout", "Add a text bubble and pointer"),
            (
                shape_tool(self.shape_kind),
                "Shapes",
                "2D shapes and 3D diagrams",
            ),
            (
                Tool::Stamp,
                "Stamps",
                "Stamps, signatures and custom SVG artwork",
            ),
            (
                Tool::Fill,
                "Fill",
                "Fill a background with color or transparency",
            ),
            (
                Tool::Blur,
                "Blur",
                "Drag to blur or find private details in Properties",
            ),
            (Tool::Pixelate, "Pixelate", "Hide details with pixel blocks"),
            (
                Tool::Simplify,
                "Simplify",
                "Replace details with editable color blocks",
            ),
            (
                Tool::Wand,
                "Magic Wand",
                "Select connected or matching colors",
            ),
            (
                Tool::Crop,
                "Crop",
                "Trim the visible image, keeping the original",
            ),
            (
                Tool::CutOut,
                "Cut Out",
                "Remove a strip and join the remaining image",
            ),
            (
                Tool::Pen,
                "Pen",
                "Draw editable strokes with a mouse, pen or touchscreen",
            ),
            (Tool::Highlighter, "Highlighter", "Highlight an area"),
            (Tool::Step, "Step", "Add numbered markers"),
            (Tool::Eraser, "Eraser", "Erase parts of pen strokes"),
            (
                Tool::Magnify,
                "Magnify",
                "Enlarge a detail with an adjustable lens",
            ),
            (
                Tool::Spotlight,
                "Spotlight",
                "Dim or blur everything outside the focus area",
            ),
        ];
        if self.locked_reference {
            tools.retain(|(tool, _, _)| !matches!(tool, Tool::Crop | Tool::CutOut));
        }
        tools.sort_by_key(|(_, label, _)| {
            self.toolbar_order
                .iter()
                .position(|name| name == label)
                .unwrap_or(usize::MAX)
        });
        tools
    }
    pub fn set_toolbar(&mut self, pins: Vec<String>, layout_version: u8) {
        let valid = self.tools();
        let mut result = Vec::new();
        for pin in pins {
            if valid.iter().any(|(_, label, _)| *label == pin) && !result.contains(&pin) {
                result.push(pin);
            }
        }
        if layout_version < 2 {
            // Apply the compact layout once; later explicit re-pinning survives restart.
            result.retain(|label| label != "Pen" && label != "Magnify");
        }
        if layout_version < TOOLBAR_LAYOUT_VERSION {
            let default_pins = default_toolbar();
            if result
                .iter()
                .eq(default_pins.iter().filter(|name| name.as_str() != "Blur"))
            {
                result = default_pins;
            }
            self.toolbar_changed = true;
        }
        self.toolbar_pins = result;
    }
    pub fn set_toolbar_order(&mut self, order: Vec<String>) {
        let valid = self.tools();
        let mut result = Vec::new();
        // Older settings only record ribbon order. Preserve it, then append More tools.
        let requested = if order.is_empty() {
            &self.toolbar_pins
        } else {
            &order
        };
        for name in requested
            .iter()
            .map(String::as_str)
            .chain(valid.iter().map(|(_, label, _)| *label))
        {
            if valid.iter().any(|(_, label, _)| *label == name) && !result.iter().any(|v| v == name)
            {
                result.push(name.to_owned());
            }
        }
        self.toolbar_changed |= result != order;
        self.toolbar_order = result;
        self.sort_toolbar_pins();
    }
    fn sort_toolbar_pins(&mut self) {
        self.toolbar_pins.sort_by_key(|name| {
            self.toolbar_order
                .iter()
                .position(|n| n == name)
                .unwrap_or(usize::MAX)
        });
    }
    fn set_tool_pinned(&mut self, label: &str, pinned: bool) {
        if self.toolbar_pins.iter().any(|pin| pin == label) == pinned {
            return;
        }
        if self.toolbar_order.is_empty() {
            self.set_toolbar_order(Vec::new());
        }
        if pinned {
            self.toolbar_pins.push(label.into());
            self.sort_toolbar_pins();
        } else {
            self.toolbar_pins.retain(|pin| pin != label);
            // An unpinned active tool should disappear immediately, even on
            // docks that temporarily show the tool selected from More.
            if self.tools().iter().any(|&(tool, name, _)| {
                name == label
                    && (tool == self.tool || (tool == Tool::Area && self.tool == Tool::Select))
            }) {
                self.dock.suppress_preview_for = Some(self.tool);
            }
        }
        self.toolbar_changed = true;
    }

    fn move_toolbar_tool(&mut self, label: &str, earlier: bool) {
        let Some(index) = self.toolbar_order.iter().position(|n| n == label) else {
            return;
        };
        let next = if earlier {
            index.checked_sub(1)
        } else {
            (index + 1 < self.toolbar_order.len()).then_some(index + 1)
        };
        if let Some(next) = next {
            self.toolbar_order.swap(index, next);
            self.sort_toolbar_pins();
            self.toolbar_changed = true;
        }
    }
    pub fn take_toolbar_change(&mut self) -> Option<(Vec<String>, Vec<String>)> {
        std::mem::take(&mut self.toolbar_changed)
            .then(|| (self.toolbar_pins.clone(), self.toolbar_order.clone()))
    }
    pub(crate) fn sync_frame_toolbar(&mut self, frame: &mut Self) {
        if let Some((pins, order)) = frame.take_toolbar_change() {
            self.toolbar_pins = pins;
            self.toolbar_order = order;
            self.toolbar_changed = true;
        }
    }
    // Only explicit toolbar clicks toggle a tool. Commands such as applying
    // a sampled color must still be able to activate a tool unconditionally.
    fn click_toolbar_tool(
        &mut self,
        tool: Tool,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        // Stamps also serves as the shortcut to reopen a hidden gallery.
        let reopen_gallery = tool == Tool::Stamp
            && (!self.inspector.preferences.expanded
                || !self.inspector.is(InspectorPanel::Styles)
                || self.style_kind(document) != Some(AnnotationKind::Stamp));
        let target = if tool == self.tool && !reopen_gallery {
            Tool::Area
        } else {
            tool
        };
        self.choose_tool(target, document, history);
        if tool == Tool::Area {
            self.inspector.show(InspectorPanel::Styles);
        }
    }

    pub(super) fn choose_tool(
        &mut self,
        tool: Tool,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        if tool == Tool::Stamp && self.tool != Tool::Stamp {
            self.stamps.start_placement();
        }
        if tool == Tool::Area && matches!(self.tool, Tool::Area | Tool::Select) {
            if self.tool == Tool::Select {
                self.prepare_region();
                self.tool = Tool::Area;
            }
            self.inspector.show(InspectorPanel::Styles);
            self.focus_canvas = true;
            return;
        }
        self.cancel_fill_picker();
        if tool == Tool::ConnectedArrow {
            self.start_connector(document, history);
            return;
        }
        if matches!(tool, Tool::Repair | Tool::ScreenshotText | Tool::Redact) {
            self.start_retouch(tool, document, history);
            return;
        }
        if matches!(
            tool,
            Tool::StyleBrush | Tool::Measure | Tool::ColorInspector
        ) {
            self.start_precision_tool(tool, document, history);
            return;
        }
        self.precision.measure_dragging = false;
        if !self.locked_reference && self.inspector.preferences.pinned && tool.kind().is_some() {
            self.inspector.show(InspectorPanel::Styles);
        } else {
            self.inspector.select(InspectorPanel::Styles);
        }
        self.move_pixels = true;
        self.area_aspect_ratio = None;
        if tool == Tool::Fill {
            self.activate_fill(document, history);
            return;
        }
        self.finish_gesture(document, history);

        // Area-based effects can immediately use a current selection.
        let area = self.selection_region(document);
        if let Some(kind) = tool.kind().filter(|k| k.is_studio() || k.is_effect())
            && area.is_some()
        {
            self.apply_area_action(kind, document, history);
            return;
        }
        if tool == Tool::Area {
            self.prepare_region();
        } else {
            self.deselect_pixels();
        }
        self.activate_tool(tool);
        if matches!(tool, Tool::Area | Tool::Select) {
            self.focus_text = false;
            self.focus_canvas = true;
        }
        if matches!(tool, Tool::Crop | Tool::Stamp | Tool::CutOut | Tool::Blur) {
            self.inspector.show(InspectorPanel::Styles);
        }
        if tool == Tool::Crop {
            self.crop = Some(CropDraft {
                rect: document.geometry.crop_rect(original_size(document)),
                drag_start: None,
            });
        }
        if tool == Tool::CutOut {
            self.region_shape = RegionShape::Rectangle;
        }
    }

    /// Classic panels reserve space before the inspector. Docks are painted
    /// inside the remaining workspace, with their own hit-test layer.
    pub fn workspace_tools(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        mode: EditorDock,
        position: dock::Placement,
    ) {
        self.dock.prepare(ui, mode, position);
        if mode != EditorDock::Classic {
            return;
        }
        let style = appearance::workspace(ui.ctx());
        let p = appearance::palette(ui.ctx());
        // While typing, the active drawing tool can finish the edit. Other
        // dialogs and background jobs still lock the entire toolbar.
        let enabled =
            !self.blocks_capture() && (self.text_dialog.is_none() || self.tool.draws_annotation());
        let keep = !self.has_dialog();
        let count = self.toolbar_pins.len() + 2;
        let mut draw = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(3.);
            appearance::input_scope(ui, enabled, keep, |ui| self.toolbar(ui, document, history));
        };
        match style {
            WorkspaceStyle::Daylight => {
                egui::TopBottomPanel::top("daylight-tools")
                    .exact_height(54.)
                    .frame(
                        egui::Frame::NONE
                            .fill(p.surface)
                            .inner_margin(egui::Margin::symmetric(8, 5)),
                    )
                    .show_inside(ui, |ui| {
                        ui.horizontal(&mut draw);
                    });
            }
            WorkspaceStyle::Linen => {
                egui::SidePanel::left("linen-tools")
                    .resizable(false)
                    .exact_width(52.)
                    .frame(egui::Frame::NONE.fill(p.surface).inner_margin(7))
                    .show_inside(ui, |ui| {
                        ui.vertical_centered(&mut draw);
                    });
            }
            WorkspaceStyle::NightStudio => {
                egui::TopBottomPanel::bottom("night-tools")
                    .show_separator_line(false)
                    .exact_height(64.)
                    .frame(egui::Frame::NONE.fill(p.stage()))
                    .show_inside(ui, |ui| {
                        let width = (count as f32 * 41. - 3. + 18.).min(ui.available_width() - 12.);
                        let dock = Rect::from_center_size(
                            ui.available_rect_before_wrap().center(),
                            Vec2::new(width, 50.),
                        );
                        let painter = ui.painter();
                        painter.add(
                            egui::Shadow {
                                offset: [0, 4],
                                blur: 14,
                                spread: 0,
                                color: Color32::from_black_alpha(90),
                            }
                            .as_shape(dock, 16),
                        );
                        painter.rect(
                            dock,
                            16,
                            p.surface.lerp_to_gamma(p.muted, 0.05),
                            Stroke::new(1_f32, p.border.lerp_to_gamma(p.muted, 0.2)),
                            StrokeKind::Inside,
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(dock.shrink2(Vec2::new(8., 6.)))
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            draw,
                        );
                    });
            }
        }
    }

    pub fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        self.toolbar_contents(ui, document, history, None);
    }

    fn toolbar_contents(
        &mut self,
        ui: &mut egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
        dock: Option<dock::Layout>,
    ) {
        let tools = self.tools();
        let style = appearance::workspace(ui.ctx());
        let vertical = dock.map_or(style == WorkspaceStyle::Linen, |d| d.vertical());
        let labeled = dock.is_none() && style == WorkspaceStyle::Daylight;
        let size = if labeled {
            Vec2::new(60., 44.)
        } else {
            Vec2::splat(dock.map_or(38., |d| d.side))
        };
        let (extent, side, gap) = if vertical {
            (ui.available_height(), size.y, ui.spacing().item_spacing.y)
        } else {
            (ui.available_width(), size.x, ui.spacing().item_spacing.x)
        };
        // Always keep More and Properties available. Overflow includes every
        // hidden pin, even after resizing the window or changing interface size.
        let step = side + gap;
        let capacity = ((extent + gap) / step).floor() as usize;
        let capacity = dock.map_or(capacity.saturating_sub(2), |d| d.capacity);
        let mut visible: Vec<_> = self
            .toolbar_pins
            .iter()
            .filter_map(|p| tools.iter().find(|(_, l, _)| l == p))
            .take(capacity)
            .copied()
            .collect();
        if labeled {
            let strip = step * (visible.len() + 1) as f32;
            ui.add_space(((extent - strip) * 0.5 - inspector_panel::TOGGLE_WIDTH).clamp(0., 160.));
        }
        let editing = self.text_dialog.is_some();
        let active = self.tool;
        if self.dock.suppress_preview_for != Some(active) {
            self.dock.suppress_preview_for = None;
        }
        let selected = |tool| tool == active || (tool == Tool::Area && active == Tool::Select);
        // Keep a tool chosen from More in reach, including Text while editing.
        // This only changes the last visible slot, never the saved pin order.
        if dock.is_some()
            && (editing || self.dock.suppress_preview_for.is_none())
            && !visible.iter().any(|(t, _, _)| selected(*t))
            && let Some(&entry) = tools.iter().find(|(t, _, _)| selected(*t))
            && let Some(last) = visible.last_mut()
        {
            *last = entry;
        }
        for &(tool, label, hint) in &visible {
            let response = ui
                .add_enabled(!editing || selected(tool), |ui: &mut egui::Ui| {
                    tool_button(ui, tool, label, selected(tool), size, dock.is_some())
                })
                .hover_hint_ui(|ui| {
                    if !labeled {
                        ui.strong(label);
                    }
                    show_tool_hint(ui, tool, hint, selected(tool));
                });
            if self.dock.clicked(&response) {
                self.click_toolbar_tool(tool, document, history);
                ui.ctx().request_repaint();
            }
        }
        let hidden_active = !visible.iter().any(|(t, _, _)| selected(*t));
        if editing && !hidden_active {
            ui.disable();
        }
        let movable = dock.filter(|_| self.dock.movable() && !editing);
        let sense = if movable.is_some() {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let (rect, overflow) = ui.allocate_exact_size(size, sense);
        overflow.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "More tools")
        });
        if let Some(layout) = movable {
            self.dock
                .move_from_more(ui, &overflow, layout, self.toolbar_pins.len());
        }
        let popup_open =
            egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&overflow));
        let (center, ink) = tool_face(
            ui,
            &overflow,
            rect,
            "More",
            hidden_active || popup_open,
            appearance::palette(ui.ctx()).muted,
            dock.is_some(),
        );
        for offset in [-6., 0., 6.] {
            ui.painter()
                .circle_filled(center + Vec2::new(offset, 0.), 1.65, ink);
        }
        let cursor = if overflow.dragged_by(PointerButton::Primary) {
            CursorIcon::Grabbing
        } else {
            CursorIcon::PointingHand
        };
        let overflow = overflow
            .on_hover_and_drag_cursor(cursor)
            .hover_hint(if editing {
                "Finish editing and return to Select"
            } else if movable.is_some() {
                "More tools and toolbar options · Drag to move the dock"
            } else {
                "More tools and toolbar options"
            });
        let align = dock.map_or_else(
            || match style {
                WorkspaceStyle::Daylight => egui::emath::RectAlign::BOTTOM_END,
                WorkspaceStyle::NightStudio => egui::emath::RectAlign::TOP_END,
                WorkspaceStyle::Linen => egui::emath::RectAlign::RIGHT_END,
            },
            |d| d.popup_align(),
        );
        let mut show_options = false;
        egui::Popup::menu(&overflow)
            .open_memory(self.dock.clicked(&overflow).then_some((!popup_open).into()))
            .align(align)
            .show(|ui| {
                ui.set_width(206.);
                ui.set_max_height((ui.ctx().content_rect().height() - 32.).max(100.));
                ui.spacing_mut().item_spacing.y = 1.;
                let reserve = if editing { 32. } else { 86. };
                toolbar_scroll(ui)
                    .id_salt("additional-tools")
                    .max_height((ui.ctx().content_rect().height() - reserve).clamp(72., 680.))
                    .show(ui, |ui| {
                        if !self.locked_reference && !editing {
                            let target = if self.can_rotate_region() {
                                rotation_ui::Target::Region
                            } else {
                                rotation_ui::Target::Canvas
                            };
                            self.rotation_menu_item(ui, document, target);
                        }
                        for &(tool, label, hint) in &tools {
                            if (editing && !selected(tool))
                                || visible.iter().any(|(t, _, _)| *t == tool)
                            {
                                continue;
                            }
                            let response = tool_menu_row(ui, tool, label, hint, selected(tool));
                            if self.dock.clicked(&response) {
                                self.click_toolbar_tool(tool, document, history);
                                ui.ctx().request_repaint();
                                ui.close();
                            }
                        }
                    });
                if !editing {
                    ui.separator();
                    if self.dock.clicked(
                        &dock::menu_item(ui, "Toolbar options…", DialogIcon::Settings)
                            .hover_hint("Change style, add or remove tools"),
                    ) {
                        show_options = true;
                        ui.close();
                    }
                }
            });
        if !editing {
            self.toolbar_options(ui, rect, vertical, show_options);
        }
        if editing && hidden_active {
            ui.disable();
        }
        let property_size = if dock.is_some() {
            size
        } else {
            Vec2::new(inspector_panel::TOGGLE_WIDTH, 38.)
        };
        let properties = if labeled {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                inspector_panel::toggle_button(
                    ui,
                    self.inspector.preferences.expanded,
                    property_size,
                )
            })
            .inner
        } else {
            inspector_panel::toggle_button(ui, self.inspector.preferences.expanded, property_size)
        };
        if self.dock.clicked(&properties) {
            self.finish_properties(document, history);
            if self.inspector.preferences.expanded {
                self.rotation = None;
                self.inspector.close();
            } else {
                self.inspector.show(self.inspector.preferences.panel);
            }
            ui.ctx().request_repaint();
        }
        if self.copy_confirmation.is_some() || self.clipboard_job.is_some() {
            egui::Area::new(egui::Id::new("copy-feedback"))
                .fixed_pos(ui.ctx().available_rect().center_top() + Vec2::new(-120., 10.))
                .interactable(false)
                .show(ui.ctx(), |ui| {
                    ui.set_width(240.);
                    self.copy_feedback(ui);
                });
        }
    }
    pub(super) fn customize_toolbar(&mut self, ctx: &egui::Context) {
        if !self.toolbar_customizer {
            return;
        }
        if self.toolbar_order.is_empty() {
            self.set_toolbar_order(Vec::new());
        }
        let mut open = true;
        let mut done = false;
        Dialog::new(
            "Customize toolbar",
            "Changes apply immediately. Unchecked tools move to More tools.",
            DialogIcon::Settings,
            350.,
        )
        .fit_content()
        .window(ctx, egui::Id::new("Customize toolbar"), &mut open, |ui| {
            let tools = self.tools();
            let before = self.toolbar_pins.clone();
            ui.spacing_mut().item_spacing = egui::vec2(5., 3.);
            ui.spacing_mut().button_padding = egui::vec2(5., 3.);
            ui.spacing_mut().interact_size.y = 25.;
            let list_height = (ui.available_height() - 60.).clamp(80., 360.);
            toolbar_scroll(ui).max_height(list_height).show(ui, |ui| {
                for (tool, label, _) in tools {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(226., 25.),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(226.);
                                let (icon_rect, _) =
                                    ui.allocate_exact_size(egui::vec2(24., 25.), Sense::hover());
                                paint_toolbar_icon(
                                    ui.painter(),
                                    icon_rect.center(),
                                    tool,
                                    toolbar_ink(ui.ctx(), tool),
                                    16.,
                                );
                                let pinned = self.toolbar_pins.iter().any(|p| p == label);
                                let mut checked = pinned;
                                let checkbox = appearance::checkbox(
                                    ui,
                                    &mut checked,
                                    egui::RichText::new(label).size(13.),
                                );
                                if self.dock.clicked(&checkbox) {
                                    self.set_tool_pinned(label, !pinned);
                                }
                            },
                        );
                        if let Some(i) = self.toolbar_order.iter().position(|p| p == label) {
                            for (earlier, enabled, icon) in [
                                (true, i > 0, DialogIcon::Up),
                                (false, i + 1 < self.toolbar_order.len(), DialogIcon::Down),
                            ] {
                                let action_label = format!(
                                    "Move {label} {}",
                                    if earlier { "earlier" } else { "later" }
                                );
                                let button = ui
                                    .add_enabled_ui(enabled, |ui| {
                                        appearance::icon_button(ui, &action_label, icon)
                                    })
                                    .inner;
                                if self.dock.clicked(&button) {
                                    self.move_toolbar_tool(label, earlier);
                                }
                            }
                            ui.weak(format!("{}", i + 1));
                        }
                    });
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if self.dock.clicked(&dialogs::secondary(
                    ui,
                    "Restore default toolbar",
                    DialogIcon::Refresh,
                )) {
                    self.toolbar_pins = default_toolbar();
                    self.toolbar_order.clear();
                    self.set_toolbar_order(Vec::new());
                }
                done = self
                    .dock
                    .clicked(&dialogs::primary(ui, "Done", DialogIcon::Check));
            });
            self.toolbar_changed |= before != self.toolbar_pins;
        });
        self.toolbar_customizer = open && !done;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_button_keeps_its_icon_and_activates_the_chosen_shape() {
        let ctx = egui::Context::default();
        let render = |tool| {
            ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    tool_button(ui, tool, "Shapes", true, Vec2::splat(36.), true);
                });
            })
            .shapes
        };
        let expected = render(Tool::Rectangle);
        for (kind, name) in crate::shapes::CHOICES
            .into_iter()
            .chain(crate::shapes::THREE_D)
        {
            let editor = EditorState {
                shape_kind: kind,
                ..Default::default()
            };
            let (tool, _, _) = editor
                .tools()
                .into_iter()
                .find(|t| t.1 == "Shapes")
                .unwrap();
            assert_eq!(tool.kind(), Some(kind), "{name}");
            assert_eq!(render(tool), expected, "{name}");
        }
    }

    #[test]
    fn reclicking_a_toolbar_tool_returns_to_select_without_an_edit() {
        let mut editor = EditorState::default();
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(96, 64)),
            annotations: vec![],
            geometry: Default::default(),
        };
        let initial = document.edit_state();
        let mut history = EditHistory::new(initial.clone());
        for (tool, label, _) in editor.tools() {
            if tool == Tool::Area {
                continue;
            }
            editor.click_toolbar_tool(tool, &mut document, &mut history);
            assert_eq!(editor.tool, tool, "{label}");
            editor.click_toolbar_tool(tool, &mut document, &mut history);
            assert_eq!(editor.tool, Tool::Area, "{label}");
            assert!(editor.crop.is_none());
            assert_eq!(initial, document.edit_state());
            assert!(!history.can_undo());
        }
        editor.select_all_image(&mut document, &mut history);
        let selection = editor.area.unwrap();
        editor.click_toolbar_tool(Tool::Area, &mut document, &mut history);
        assert_eq!(editor.area, Some(selection));
    }

    #[test]
    fn compact_toolbar_migration_preserves_order_and_later_customization() {
        let mut editor = EditorState::default();
        let pins = ["Arrow", "Pen", "Shapes", "Magnify", "Fill"]
            .map(str::to_owned)
            .to_vec();
        editor.set_toolbar(pins, 1);
        assert_eq!(editor.toolbar_pins, ["Arrow", "Shapes", "Fill"]);
        assert!(editor.take_toolbar_change().is_some());
        let customized = ["Pen", "Arrow", "Magnify"].map(str::to_owned).to_vec();
        editor.set_toolbar(customized.clone(), TOOLBAR_LAYOUT_VERSION);
        assert_eq!(editor.toolbar_pins, customized);
        assert!(editor.take_toolbar_change().is_none());
        assert!(
            !default_toolbar()
                .iter()
                .any(|s| s == "Pen" || s == "Magnify")
        );
    }
    #[test]
    fn full_tool_order_migrates_and_survives_settings_and_document_changes() {
        let mut editor = EditorState::default();
        editor.set_toolbar(vec!["Text".into(), "Arrow".into()], TOOLBAR_LAYOUT_VERSION);
        editor.set_toolbar_order(Vec::new());
        assert_eq!(&editor.toolbar_order[..2], &["Text", "Arrow"]);
        let count = editor.tools().len();
        editor.move_toolbar_tool("Smart Erase / Repair", true);
        let (pins, order) = editor.take_toolbar_change().unwrap();
        assert_eq!(pins, ["Text", "Arrow"]);
        assert_eq!(order.len(), count);
        assert!(
            order.iter().position(|v| v == "Smart Erase / Repair")
                < order.iter().position(|v| v == "Connected Arrows")
        );
        let settings = crate::storage::Settings {
            editor_toolbar: pins.clone(),
            editor_tool_order: order.clone(),
            ..Default::default()
        };
        let restored: crate::storage::Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        let mut other = EditorState::default();
        other.set_toolbar(restored.editor_toolbar, restored.toolbar_layout_version);
        other.set_toolbar_order(restored.editor_tool_order);
        assert!(other.take_toolbar_change().is_none());
        other.reset();
        assert_eq!(other.toolbar_order, order);
        assert_eq!(other.toolbar_pins, pins);
        other.set_toolbar_order(vec![
            "Pen".into(),
            "Pen".into(),
            "Unknown future tool".into(),
        ]);
        assert_eq!(other.toolbar_order[0], "Pen");
        assert_eq!(other.toolbar_order.len(), count);
        assert!(
            other
                .toolbar_order
                .iter()
                .all(|name| name != "Unknown future tool")
        );
        let legacy: crate::storage::Settings = serde_json::from_str("{}").unwrap();
        assert!(legacy.editor_tool_order.is_empty());
    }
}
