//! Editor toolbar placement is independent of the workspace colors and tool order.
use super::*;
use egui::emath::RectAlign;
use serde::{Deserialize, Serialize};

const GAP: f32 = 3.;
const PAD: f32 = 7.;
const GRIP: f32 = 26.;
const INSET: f32 = 9.;
const SNAP: f32 = 48.;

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
    position: Placement,
    enabled: bool,
    drag_offset: Option<Vec2>,
    folded: bool,
    hide_at: Option<f64>,
}

impl State {
    pub(super) fn prepare(&mut self, mode: EditorDock, position: Placement, enabled: bool) {
        if self.mode != Some(mode) {
            *self = Self {
                mode: Some(mode),
                ..Self::default()
            };
        }
        self.position = position;
        self.enabled = enabled;
        if !enabled {
            self.drag_offset = None;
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
    pub(super) pins: usize,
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
        let grip = if mode == EditorDock::Focus {
            0.
        } else {
            GRIP + GAP
        };
        let fixed = if mode == EditorDock::Floating { 2 } else { 3 };
        let room = limit - grip - PAD * 2. + GAP;
        let side = ((room / (fixed + 1) as f32).floor() - GAP).clamp(28., 38.);
        let capacity = ((room / (side + GAP)).floor() as usize).saturating_sub(fixed);
        let pins = count.min(capacity).min(if mode == EditorDock::Focus {
            5
        } else {
            usize::MAX
        });
        let length = grip + (pins + fixed) as f32 * (side + GAP) - GAP + PAD * 2.;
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
            pins,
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
                    if tab.clicked() || (tab.hovered() && !ui.input(|i| i.pointer.any_down())) {
                        self.dock.folded = false;
                        self.dock.hide_at = None;
                        ctx.request_repaint();
                    }
                });
                return egui::Margin::ZERO;
            }
        }
        if let Some(offset) = self.dock.drag_offset
            && let Some(p) = ui.input(|i| i.pointer.interact_pos())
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
                    if mode != EditorDock::Focus {
                        self.dock.grip(ui, layout, mode, count);
                    }
                    // While typing, only the active tool is clickable. Keep the
                    // position / collapse controls outside that disabled scope.
                    ui.scope(|ui| self.toolbar_contents(ui, document, history, Some(layout)));
                    match mode {
                        EditorDock::Magnetic => self.dock.edge_menu(ui, layout),
                        EditorDock::Focus => {
                            let (rect, response) = action(ui, layout, "Hide editor tools");
                            for dy in [-3., 3.] {
                                chevron(ui, rect.center() + Vec2::new(0., dy), false);
                            }
                            if response.clicked() {
                                self.dock.folded = true;
                                ctx.request_repaint();
                            }
                        }
                        _ => {}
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
            ui.painter().add(
                egui::Shadow {
                    offset: [0, 5],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(if p.is_dark() { 95 } else { 42 }),
                }
                .as_shape(rect, 15),
            );
            ui.painter().rect(
                rect,
                15,
                p.surface.lerp_to_gamma(p.muted, 0.035),
                Stroke::new(1., p.border.lerp_to_gamma(p.muted, 0.12)),
                StrokeKind::Inside,
            );
            show(ui);
        });
}

impl State {
    fn grip(&mut self, ui: &mut egui::Ui, layout: Layout, mode: EditorDock, count: usize) {
        let vertical = layout.vertical();
        let size = if vertical {
            Vec2::new(layout.side, GRIP)
        } else {
            Vec2::new(GRIP, layout.side)
        };
        let (rect, grip) = ui.allocate_exact_size(size, Sense::click_and_drag());
        grip.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "Move toolbar")
        });
        let p = appearance::palette(ui.ctx());
        let ink = if grip.hovered() || grip.dragged() || grip.has_focus() {
            p.highlight()
        } else {
            p.muted
        };
        if grip.has_focus() {
            ui.painter()
                .rect_stroke(rect, 6, Stroke::new(1., ink), StrokeKind::Inside);
        }
        for a in [-5., 0., 5.] {
            for b in [-2.5, 2.5] {
                let delta = if vertical {
                    Vec2::new(a, b)
                } else {
                    Vec2::new(b, a)
                };
                ui.painter().circle_filled(rect.center() + delta, 1.4, ink);
            }
        }
        let magnetic = mode == EditorDock::Magnetic;
        let cursor = if grip.dragged() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        };
        let grip = grip
            .on_hover_and_drag_cursor(cursor)
            .hover_hint(if magnetic {
                "Drag to an edge to snap, or click here and use the arrow keys"
            } else {
                "Drag to move, or click here and use the arrow keys"
            });
        if !ui.is_enabled() || egui::Popup::is_any_open(ui.ctx()) {
            self.drag_offset = None;
            return;
        }
        if grip.clicked() || grip.drag_started() {
            grip.request_focus();
        }
        if grip.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    grip.id,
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
        if grip.drag_started_by(PointerButton::Primary) {
            self.drag_offset = ui
                .input(|i| i.pointer.press_origin())
                .map(|p| p - layout.rect.min);
            ui.ctx().request_repaint();
        }
        // A short drag can arrive as a single OS batch between paints.
        let drop = inspector_panel::completed_drag(ui, rect)
            .filter(|(from, _)| ui.ctx().layer_id_at(*from) == Some(grip.layer_id))
            .map(|(from, to)| (from - layout.rect.min, to))
            .or_else(|| {
                if ui.input(|i| i.pointer.primary_released()) {
                    self.drag_offset.zip(ui.input(|i| i.pointer.interact_pos()))
                } else {
                    None
                }
            });
        if let Some((offset, pointer)) = drop {
            if magnetic {
                self.position.edge = Edge::near(layout.stage, pointer);
            }
            if !magnetic || self.position.edge.is_none() {
                let mut next = Layout::new(layout.stage, mode, self.position, count);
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

    fn edge_menu(&mut self, ui: &mut egui::Ui, layout: Layout) {
        let (rect, button) = action(ui, layout, "Dock position");
        let p = appearance::palette(ui.ctx());
        // A tilted horseshoe with two separated tips.
        let pt = |x: f32, y: f32| {
            rect.center() + Vec2::new(x - y, x + y) * std::f32::consts::FRAC_1_SQRT_2
        };
        for r in [3., 7.5] {
            let mut path = vec![pt(-r, -8.)];
            for k in 0..=14 {
                let angle = k as f32 * std::f32::consts::PI / 14.;
                path.push(pt(-r * angle.cos(), 1. + r * angle.sin()));
            }
            path.push(pt(r, -8.));
            ui.painter()
                .add(egui::Shape::line(path, Stroke::new(1.6, p.highlight())));
        }
        for sign in [-1., 1.] {
            for y in [-8., -4.] {
                ui.painter().line_segment(
                    [pt(sign * 3., y), pt(sign * 7.5, y)],
                    Stroke::new(1.6, p.highlight()),
                );
            }
        }
        egui::Popup::menu(&button)
            .align(layout.popup_align())
            .show(|ui| {
                ui.set_width(132.);
                ui.spacing_mut().item_spacing.y = 2.;
                for (edge, label, icon) in [
                    (Edge::Left, "Left", DialogIcon::Back),
                    (Edge::Right, "Right", DialogIcon::Forward),
                    (Edge::Top, "Top", DialogIcon::Up),
                    (Edge::Bottom, "Bottom", DialogIcon::Down),
                ] {
                    let selected = self.position.edge == Some(edge);
                    let (rect, row) = ui.allocate_exact_size(Vec2::new(132., 32.), Sense::click());
                    row.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            ui.is_enabled(),
                            selected,
                            format!("Dock {label}"),
                        )
                    });
                    let ink = appearance::satin_button(ui, rect, &row, selected, p.highlight());
                    appearance::icon(
                        ui.painter(),
                        rect.left_center() + Vec2::X * 17.,
                        icon,
                        ink,
                        15.,
                    );
                    ui.painter().text(
                        rect.left_center() + Vec2::X * 35.,
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(13.),
                        p.ink,
                    );
                    if selected {
                        appearance::icon(
                            ui.painter(),
                            rect.right_center() - Vec2::X * 15.,
                            DialogIcon::Check,
                            ink,
                            14.,
                        );
                    }
                    if row.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.position.edge = Some(edge);
                        ui.close();
                        ui.ctx().request_repaint();
                    }
                }
            });
    }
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
