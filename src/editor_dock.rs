//! Editor toolbar placement is independent of the workspace colors and tool order.
use super::*;
use egui::emath::RectAlign;
use serde::{Deserialize, Serialize};

const GAP: f32 = 3.;
const PAD: f32 = 7.;
const INSET: f32 = 9.;
const SNAP: f32 = 48.;
const TAP_RADIUS: f32 = 12.;
const TAP_SECONDS: f64 = 0.5;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    fn near(stage: Rect, pointer: Pos2) -> Option<Self> {
        let p = stage.clamp(pointer);
        [
            (Self::Left, p.x - stage.left()),
            (Self::Right, stage.right() - p.x),
            (Self::Top, p.y - stage.top()),
            (Self::Bottom, stage.bottom() - p.y),
        ]
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, distance)| *distance <= SNAP)
        .map(|(edge, _)| edge)
    }
}

/// Fractions of the available travel keep each toolbar reachable when a window
/// moves to another display or the inspector or interface size changes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Placement {
    edge: Option<Edge>,
    magnetic: [f32; 2],
    floating: [f32; 2],
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            edge: Some(Edge::Left),
            magnetic: [0.5, 0.5],
            floating: [0.5, 0.95],
        }
    }
}

#[derive(Default)]
pub(in crate::editor) struct State {
    mode: Option<EditorDock>,
    requested_mode: Option<EditorDock>,
    pub(super) suppress_preview_for: Option<Tool>,
    press: Option<(Pos2, f64)>,
    tap: DockTap,
    position: Placement,
    enabled: bool,
    drag_offset: Option<Vec2>,
    folded: bool,
    hide_at: Option<f64>,
}

// On macOS a touch can arrive as one batch: down, up, then the mouse
// pointer returning to its old location. egui hit-tests the final pointer
// position. Route this tap by its two actual button positions instead.
#[derive(Default)]
enum DockTap {
    #[default]
    Normal,
    Cancelled,
    Released {
        start: Pos2,
        end: Pos2,
        layer: egui::LayerId,
    },
}

impl DockTap {
    fn read(ctx: &egui::Context, press: &mut Option<(Pos2, f64)>) -> Self {
        let released = ctx.input(|i| {
            if !i.focused || i.key_pressed(Key::Escape) {
                *press = None;
                return None;
            }
            for event in &i.events {
                match *event {
                    egui::Event::PointerButton {
                        button: PointerButton::Primary,
                        pos,
                        pressed: true,
                        ..
                    } => *press = Some((pos, i.time)),
                    egui::Event::PointerButton {
                        button: PointerButton::Primary,
                        pos,
                        pressed: false,
                        ..
                    } => {
                        let (start, time) = press.take()?;
                        return (i.time - time < TAP_SECONDS && start.distance(pos) <= TAP_RADIUS)
                            .then_some((start, pos));
                    }
                    egui::Event::PointerMoved(pos)
                        if press.is_some_and(|(at, _)| at.distance(pos) > TAP_RADIUS) =>
                    {
                        *press = None;
                    }
                    egui::Event::Touch {
                        phase: egui::TouchPhase::Cancel,
                        ..
                    }
                    | egui::Event::PointerButton { .. } => *press = None,
                    _ => {}
                }
            }
            None
        });
        if let Some((start, end)) = released
            && let Some(layer) = ctx.layer_id_at(start)
        {
            Self::Released { start, end, layer }
        } else if ctx.input(|i| i.pointer.primary_released()) {
            // A swipe or a long press must not fall through to a regular click.
            Self::Cancelled
        } else {
            Self::Normal
        }
    }
}

impl State {
    pub(super) fn clicked(&self, response: &egui::Response) -> bool {
        match self.tap {
            DockTap::Normal => response.clicked(),
            DockTap::Cancelled => false,
            DockTap::Released { start, end, layer } => {
                response.enabled()
                    && response.layer_id == layer
                    && response.interact_rect.contains(start)
                    && response.interact_rect.contains(end)
            }
        }
    }

    pub(super) fn prepare(&mut self, ui: &egui::Ui, mode: EditorDock, position: Placement) {
        if self.mode != Some(mode) {
            *self = Self {
                mode: Some(mode),
                suppress_preview_for: self.suppress_preview_for,
                ..Self::default()
            };
        }
        self.position = position;
        self.enabled = ui.is_enabled();
        if self.enabled {
            self.tap = DockTap::read(ui.ctx(), &mut self.press);
        } else {
            self.drag_offset = None;
            self.press = None;
            self.tap = DockTap::Normal;
            self.hide_at = None;
        }
    }

    fn update_focus(&mut self, ui: &egui::Ui, stage: Rect, bar: Rect) {
        if self.folded || !self.enabled || egui::Popup::is_any_open(ui.ctx()) {
            self.hide_at = None;
            return;
        }
        let (now, pos, moved, pressed) = ui.input(|i| {
            (
                i.time,
                i.pointer.interact_pos(),
                i.events
                    .iter()
                    .any(|event| matches!(event, egui::Event::PointerMoved(_))),
                i.pointer.primary_pressed(),
            )
        });
        let over_canvas = pos.is_some_and(|p| {
            stage.contains(p) && !bar.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id())
        });
        if !over_canvas {
            self.hide_at = None;
        } else if pressed {
            self.folded = true;
        } else if moved || self.hide_at.is_some() {
            let time = *self.hide_at.get_or_insert(now + 0.8);
            if now >= time {
                self.folded = true;
                self.hide_at = None;
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(time - now));
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    edge: Option<Edge>,
    pub(super) side: f32,
    pub(super) capacity: usize,
    rect: Rect,
    stage: Rect,
}

impl Layout {
    fn new(stage: Rect, mode: EditorDock, pos: Placement, count: usize) -> Self {
        let mut edge = if mode == EditorDock::Magnetic {
            pos.edge
        } else {
            None
        };
        let bounds = stage.shrink(INSET);
        // Keep the overflow menu reachable even with a tall Recents strip.
        if edge.is_some_and(Edge::vertical)
            && bounds.height() < 166.
            && bounds.width() > bounds.height()
        {
            edge = Some(Edge::Top);
        }
        let vertical = edge.is_some_and(Edge::vertical);
        let limit = if vertical {
            bounds.height()
        } else {
            bounds.width()
        };
        // More and Properties are always visible. Focus also has a collapse tab.
        let fixed = if mode == EditorDock::Focus { 3 } else { 2 };
        let room = limit - PAD * 2. + GAP;
        let side = ((room / (fixed + 1) as f32).floor() - GAP).clamp(28., 38.);
        let capacity = ((room / (side + GAP)).floor() as usize).saturating_sub(fixed);
        let capacity = capacity.min(if mode == EditorDock::Focus {
            5
        } else {
            usize::MAX
        });
        let length = (count.min(capacity) + fixed) as f32 * (side + GAP) - GAP + PAD * 2.;
        let breadth = side + PAD * 2.;
        let size = if vertical {
            Vec2::new(breadth, length)
        } else {
            Vec2::new(length, breadth)
        };
        let travel = (bounds.size() - size).max(Vec2::ZERO);
        let relative = match edge {
            Some(Edge::Left) => [0., 0.5],
            Some(Edge::Right) => [1., 0.5],
            Some(Edge::Top) => [0.5, 0.],
            Some(Edge::Bottom) => [0.5, 1.],
            None if mode == EditorDock::Focus => [0.5, 1.],
            None if mode == EditorDock::Floating => pos.floating,
            None => pos.magnetic,
        };
        let offset = Vec2::from(relative).clamp(Vec2::ZERO, Vec2::splat(1.)) * travel;
        let mut rect = Rect::from_min_size(bounds.min + offset, size);
        if mode == EditorDock::Focus {
            rect = rect.translate(Vec2::new(0., -15_f32.min(travel.y)));
        }
        Self {
            edge,
            side,
            capacity,
            rect,
            stage,
        }
    }

    pub(super) fn vertical(self) -> bool {
        self.edge.is_some_and(Edge::vertical)
    }

    pub(super) fn popup_align(self) -> RectAlign {
        match self.edge {
            Some(Edge::Left) => RectAlign::RIGHT_END,
            Some(Edge::Right) => RectAlign::LEFT_END,
            _ if self.rect.center().y < self.stage.center().y => RectAlign::BOTTOM_END,
            _ => RectAlign::TOP_END,
        }
    }

    fn canvas_margin(self) -> egui::Margin {
        let mut margin = egui::Margin::ZERO;
        // Don't cover the edges of a fitted image or its resizing handles.
        let space = (self.side + 2. * PAD + INSET) as i8;
        match self.edge {
            Some(Edge::Left) => margin.left = space,
            Some(Edge::Right) => margin.right = space,
            Some(Edge::Top) => margin.top = space,
            Some(Edge::Bottom) => margin.bottom = space,
            None => (),
        }
        margin
    }

    fn move_to(&mut self, min: Pos2) {
        let bounds = self.stage.shrink(INSET);
        let max = (bounds.max - self.rect.size()).max(bounds.min);
        self.rect = Rect::from_min_size(min.clamp(bounds.min, max), self.rect.size());
    }

    fn relative(self) -> [f32; 2] {
        let bounds = self.stage.shrink(INSET);
        let travel = (bounds.size() - self.rect.size()).max(Vec2::splat(1.));
        ((self.rect.min - bounds.min) / travel).into()
    }
}

impl EditorState {
    // Apply style changes after layout so switching from Classic never draws two bars.
    pub(crate) fn take_dock_mode_change(&mut self) -> Option<EditorDock> {
        self.dock.requested_mode.take()
    }

    pub(crate) fn dock_position(&self) -> Placement {
        self.dock.position
    }

    pub(in crate::editor) fn show_dock(
        &mut self,
        ui: &egui::Ui,
        document: &mut Document,
        history: &mut EditHistory,
    ) -> egui::Margin {
        let Some(mode) = self.dock.mode.filter(|m| *m != EditorDock::Classic) else {
            return egui::Margin::ZERO;
        };
        let stage = ui.available_rect_before_wrap().intersect(ui.clip_rect());
        if stage.width() < 1. || stage.height() < 1. {
            return egui::Margin::ZERO;
        }
        let ctx = ui.ctx();
        let enabled = self.dock.enabled
            && !self.blocks_capture()
            && (self.text_dialog.is_none() || self.tool.draws_annotation());
        // Background jobs lock input without dimming the workspace. A true
        // modal keeps the same fade as the rest of the editor.
        let opacity = if enabled { 1. } else { ui.opacity() };
        let count = self.toolbar_pins.len();
        let mut layout = Layout::new(stage, mode, self.dock.position, count);
        let id = egui::Id::new(("editor-dock", self.locked_reference));
        if mode == EditorDock::Focus {
            if enabled {
                self.dock.update_focus(ui, stage, layout.rect);
            }
            if self.dock.folded {
                let rect = Rect::from_center_size(
                    stage.center_bottom() - Vec2::new(0., 27.),
                    Vec2::new(68., 36.),
                );
                dock_area(ctx, id.with("tab"), rect, enabled, opacity, |ui| {
                    let tab = ui.interact(rect, id.with("reveal"), Sense::click());
                    tab.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            enabled,
                            "Show editor tools",
                        )
                    });
                    let tool = self.tool;
                    paint_tool_icon(
                        ui.painter(),
                        rect.center() - Vec2::new(10., 0.),
                        tool,
                        toolbar_ink(ctx, tool),
                    );
                    chevron(ui, rect.center() + Vec2::new(13., 0.), true);
                    if !egui::Popup::is_any_open(ctx)
                        && (self.dock.clicked(&tab)
                            || (tab.hovered() && !ui.input(|i| i.pointer.any_down())))
                    {
                        self.dock.folded = false;
                        self.dock.hide_at = None;
                        ctx.request_repaint();
                    }
                });
                return egui::Margin::ZERO;
            }
        }
        if let Some(offset) = self.dock.drag_offset
            && let Some(p) = drag_pointer(ui)
        {
            layout.move_to(p - offset);
            if mode == EditorDock::Magnetic
                && let Some(edge) = Edge::near(stage, p)
            {
                let target = Layout::new(
                    stage,
                    mode,
                    Placement {
                        edge: Some(edge),
                        ..self.dock.position
                    },
                    count,
                );
                let ink = appearance::palette(ctx).highlight();
                ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, id))
                    .rect(
                        target.rect,
                        15,
                        ink.gamma_multiply(0.14),
                        Stroke::new(1.5, ink),
                        StrokeKind::Inside,
                    );
            }
        }
        dock_area(ctx, id, layout.rect, enabled, opacity, |ui| {
            let flow = if layout.vertical() {
                egui::Layout::top_down(egui::Align::Center)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(layout.rect.shrink(PAD))
                    .layout(flow),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                    // Keep the Focus collapse button available while typing.
                    ui.scope(|ui| self.toolbar_contents(ui, document, history, Some(layout)));
                    if mode == EditorDock::Focus {
                        let (rect, response) = action(ui, layout, "Hide editor tools");
                        for dy in [-3., 3.] {
                            chevron(ui, rect.center() + Vec2::new(0., dy), false);
                        }
                        if self.dock.clicked(&response) {
                            self.dock.folded = true;
                            ctx.request_repaint();
                        }
                    }
                },
            );
        });
        layout.canvas_margin()
    }
}

fn dock_area(
    ctx: &egui::Context,
    id: egui::Id,
    rect: Rect,
    enabled: bool,
    opacity: f32,
    show: impl FnOnce(&mut egui::Ui),
) {
    egui::Area::new(id)
        .order(egui::Order::Middle)
        .enabled(enabled)
        .fixed_pos(rect.min)
        .default_size(rect.size())
        .movable(false)
        .sense(Sense::hover())
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_opacity(opacity);
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            let p = appearance::palette(ctx);
            ui.painter()
                .add(appearance::floating_shadow(p).as_shape(rect, 15));
            ui.painter().rect(
                rect,
                15,
                p.surface,
                Stroke::new(1., p.border.lerp_to_gamma(p.muted, 0.12)),
                StrokeKind::Inside,
            );
            show(ui);
        });
}

// Touch drivers can restore the mouse position in the same frame as a drop.
fn drag_pointer(ui: &egui::Ui) -> Option<Pos2> {
    ui.input(|i| {
        i.events
            .iter()
            .find_map(|event| match event {
                egui::Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: false,
                    pos,
                    ..
                } => Some(*pos),
                _ => None,
            })
            .or_else(|| i.pointer.interact_pos())
    })
}

impl State {
    pub(super) fn movable(&self) -> bool {
        matches!(self.mode, Some(EditorDock::Magnetic | EditorDock::Floating))
    }

    pub(super) fn move_from_more(
        &mut self,
        ui: &egui::Ui,
        more: &egui::Response,
        layout: Layout,
        count: usize,
    ) {
        let rect = more.rect;
        let magnetic = self.mode == Some(EditorDock::Magnetic);
        let options = egui::Popup::default_response_id(more);
        let menu_open = egui::Popup::is_any_open(ui.ctx());
        if !ui.is_enabled()
            || (menu_open && !(more.has_focus() && egui::Popup::is_id_open(ui.ctx(), options)))
        {
            self.drag_offset = None;
            return;
        }
        if self.clicked(more) || more.drag_started_by(PointerButton::Primary) {
            more.request_focus();
        }
        if more.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    more.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
            for (key, edge, delta) in [
                (Key::ArrowUp, Edge::Top, -Vec2::Y),
                (Key::ArrowDown, Edge::Bottom, Vec2::Y),
                (Key::ArrowLeft, Edge::Left, -Vec2::X),
                (Key::ArrowRight, Edge::Right, Vec2::X),
            ] {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    egui::Popup::close_id(ui.ctx(), options);
                    if magnetic {
                        self.position.edge = Some(edge);
                    } else {
                        let mut next = layout;
                        next.move_to(layout.rect.min + delta * 16.);
                        self.position.floating = next.relative();
                    }
                    ui.ctx().request_repaint();
                }
            }
        }
        if menu_open {
            self.drag_offset = None;
            return;
        }
        // A tap can include a few pixels of finger movement, even when all
        // the events arrive together. Resolve it before checking for a drag.
        if self.clicked(more) {
            self.drag_offset = None;
            return;
        }
        // Wait for movement beyond tap tolerance before shifting the dock.
        if more.dragged_by(PointerButton::Primary)
            && self.drag_offset.is_none()
            && self.press.is_none()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && rect.contains(origin)
        {
            self.drag_offset = Some(origin - layout.rect.min);
            ui.ctx().request_repaint();
        }
        // A short drag can arrive as a single OS batch between paints.
        let drop = inspector_panel::completed_drag(ui, rect)
            .filter(|(from, to)| {
                from.distance(*to) > TAP_RADIUS
                    && ui.ctx().layer_id_at(*from) == Some(more.layer_id)
            })
            .map(|(from, to)| (from - layout.rect.min, to))
            .or_else(|| {
                if ui.input(|i| i.pointer.primary_released()) {
                    self.drag_offset.zip(drag_pointer(ui))
                } else {
                    None
                }
            });
        if let Some((offset, pointer)) = drop {
            if magnetic {
                self.position.edge = Edge::near(layout.stage, pointer);
            }
            if !magnetic || self.position.edge.is_none() {
                let mut next = if magnetic {
                    Layout::new(layout.stage, EditorDock::Magnetic, self.position, count)
                } else {
                    layout
                };
                // Detaching a side dock turns it horizontal. Keep the More
                // button under the pointer as it moves to the penultimate slot.
                let offset = if layout.vertical() {
                    let contact = offset - (rect.center() - layout.rect.min);
                    contact
                        + Vec2::new(
                            next.rect.width() - PAD - GAP - 1.5 * next.side,
                            next.rect.height() * 0.5,
                        )
                } else {
                    offset
                };
                next.move_to(pointer - offset);
                if magnetic {
                    self.position.magnetic = next.relative();
                } else {
                    self.position.floating = next.relative();
                }
            }
            ui.ctx().request_repaint();
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag_offset = None;
        }
    }

    fn edge_choices(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Dock edge").small().strong());
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 3. * ui.spacing().item_spacing.x) / 4.;
            let p = appearance::palette(ui.ctx());
            for (edge, label, icon) in [
                (Edge::Left, "Left", DialogIcon::Back),
                (Edge::Right, "Right", DialogIcon::Forward),
                (Edge::Top, "Top", DialogIcon::Up),
                (Edge::Bottom, "Bottom", DialogIcon::Down),
            ] {
                let selected = self.position.edge == Some(edge);
                let (rect, row) = ui.allocate_exact_size(Vec2::new(width, 46.), Sense::click());
                row.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::RadioButton,
                        ui.is_enabled(),
                        selected,
                        format!("Dock {label}"),
                    )
                });
                let ink = appearance::satin_button(ui, rect, &row, selected, p.highlight());
                appearance::icon(ui.painter(), rect.center() - Vec2::Y * 8., icon, ink, 16.);
                ui.painter().text(
                    rect.center() + Vec2::Y * 10.,
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(11.5),
                    if selected { ink } else { p.ink },
                );
                if self.clicked(&row.on_hover_cursor(CursorIcon::PointingHand)) {
                    self.position.edge = Some(edge);
                    ui.close();
                    ui.ctx().request_repaint();
                }
            }
        });
    }
}

impl EditorState {
    fn toolbar_popup_id(&self) -> egui::Id {
        egui::Id::new(("editor-toolbar-options", self.locked_reference))
    }

    pub(super) fn toolbar_options(
        &mut self,
        ui: &egui::Ui,
        anchor: Rect,
        vertical: bool,
        clicked: bool,
    ) {
        if !ui.is_enabled() || self.has_modal() {
            return;
        }
        let ctx = ui.ctx();
        let id = self.toolbar_popup_id();
        if clicked {
            egui::Popup::open_id(ctx, id);
            ctx.request_repaint();
        }
        if !egui::Popup::is_id_open(ctx, id) {
            return;
        }
        let mode = self.dock.mode.unwrap_or(EditorDock::Classic);
        egui::Popup::new(id, ctx.clone(), anchor, ui.layer_id())
            .kind(egui::PopupKind::Menu)
            .open_memory(None)
            .align(if vertical {
                RectAlign::RIGHT_START
            } else {
                RectAlign::BOTTOM_START
            })
            .gap(5.)
            .width(246.)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(232.);
                ui.spacing_mut().item_spacing = Vec2::new(5., 4.);
                // A previous style may have fewer controls. Measure against the
                // window on every open instead of clipping to the cached popup.
                let height = (ctx.content_rect().height() - 32.).max(90.);
                ui.set_max_height(height);
                toolbar_scroll(ui).max_height(height).show(ui, |ui| {
                    ui.strong("Toolbar style");
                    let mut next = mode;
                    if appearance::dock_choices(ui, &mut next, 2, |r| self.dock.clicked(r)) {
                        self.dock.requested_mode = Some(next);
                        ui.close();
                        ctx.request_repaint();
                    }
                    if mode == EditorDock::Magnetic {
                        self.dock.edge_choices(ui);
                    }
                    ui.separator();
                    if self.dock.clicked(
                        &menu_item(ui, "Customize toolbar…", DialogIcon::Settings)
                            .hover_hint("Add, remove or reorder tools"),
                    ) {
                        self.toolbar_customizer = true;
                        ui.close();
                    }
                    if self.dock.movable() {
                        if self
                            .dock
                            .clicked(&menu_item(ui, "Reset position", DialogIcon::Refresh))
                        {
                            let start = Placement::default();
                            if mode == EditorDock::Magnetic {
                                self.dock.position.edge = start.edge;
                                self.dock.position.magnetic = start.magnetic;
                            } else {
                                self.dock.position.floating = start.floating;
                            }
                            ui.close();
                            ctx.request_repaint();
                        }
                    }
                });
            });
    }
}

pub(super) fn menu_item(ui: &mut egui::Ui, label: &str, icon: DialogIcon) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let p = appearance::palette(ui.ctx());
    let ink = appearance::satin_button(ui, rect, &response, false, p.highlight());
    appearance::icon(
        ui.painter(),
        rect.left_center() + Vec2::X * 18.,
        icon,
        ink,
        17.,
    );
    ui.painter().text(
        rect.left_center() + Vec2::X * 36.,
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.),
        p.ink,
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn action(ui: &mut egui::Ui, layout: Layout, label: &'static str) -> (Rect, egui::Response) {
    let (rect, button) = ui.allocate_exact_size(Vec2::splat(layout.side), Sense::click());
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let p = appearance::palette(ui.ctx());
    appearance::satin_button(ui, rect, &button, true, p.highlight());
    (
        rect,
        button
            .on_hover_cursor(CursorIcon::PointingHand)
            .hover_hint(label),
    )
}

fn chevron(ui: &egui::Ui, center: Pos2, up: bool) {
    let y = if up { 2.5 } else { -2.5 };
    ui.painter().add(egui::Shape::line(
        vec![
            center + Vec2::new(-5., y),
            center - Vec2::Y * y,
            center + Vec2::new(5., y),
        ],
        Stroke::new(1.75, appearance::palette(ui.ctx()).highlight()),
    ));
}
