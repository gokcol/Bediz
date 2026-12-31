//! Ribbon visibility control, floating inspector, and resizable pinned panel.
use super::{
    EditorState,
    inspector_widgets::{self, Glyph},
};
use crate::appearance;
use crate::document::{Document, EditHistory};
use crate::tooltip::TooltipExt as _;
use eframe::egui::{self, CursorIcon, Id, Key, Pos2, Rect, Sense, Stroke, Vec2};
use serde::{Deserialize, Serialize};

pub(super) const TOGGLE_WIDTH: f32 = 34.;
pub(super) const DIVIDER_GRAB_RADIUS: f32 = 5.;
pub(super) const OVERLAY_ID: &str = "inspector-overlay";
const MIN_WIDTH: f32 = 260.;
const MAX_WIDTH: f32 = 560.;
const PANEL_MARGIN: i8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    #[default]
    Styles,
    Layers,
    Presets,
    Effects,
}

impl Panel {
    const ALL: [Self; 4] = [Self::Styles, Self::Layers, Self::Presets, Self::Effects];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Styles => "Styles",
            Self::Layers => "Layers",
            Self::Presets => "Presets",
            Self::Effects => "Quick Effects",
        }
    }

    fn glyph(self) -> Glyph {
        use crate::appearance::Icon;
        match self {
            Self::Styles => Glyph::App(Icon::Settings),
            Self::Layers => Glyph::Stack,
            Self::Presets => Glyph::App(Icon::Favorite),
            Self::Effects => Glyph::App(Icon::Effects),
        }
    }
}

/// Workspace preferences are separate from document edits and tool appearances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub panel: Panel,
    pub pinned: bool,
    pub expanded: bool,
    pub hide_info_icons: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct State {
    pub preferences: Preferences,
    changed: bool,
}

impl State {
    pub fn is(&self, panel: Panel) -> bool {
        self.preferences.panel == panel
    }

    pub fn select(&mut self, panel: Panel) {
        self.changed |= self.preferences.panel != panel;
        self.preferences.panel = panel;
    }

    pub fn show(&mut self, panel: Panel) {
        self.select(panel);
        self.changed |= !self.preferences.expanded;
        self.preferences.expanded = true;
    }

    pub fn close(&mut self) {
        self.changed |= self.preferences.expanded;
        self.preferences.expanded = false;
    }

    pub fn toggle_pin(&mut self) {
        self.preferences.pinned = !self.preferences.pinned;
        self.changed = true;
    }

    fn set_info_icons_hidden(&mut self, hidden: bool) {
        self.changed |= self.preferences.hide_info_icons != hidden;
        self.preferences.hide_info_icons = hidden;
    }

    pub(super) fn help_heading(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        label: &str,
        contents: impl FnOnce(&mut egui::Ui),
    ) {
        let gap = ui.spacing().item_spacing.x;
        if !self.preferences.hide_info_icons {
            ui.spacing_mut().item_spacing.x = 2.;
        }
        ui.label(egui::RichText::new(title).size(16.).strong());
        ui.spacing_mut().item_spacing.x = gap;
        if self.preferences.hide_info_icons {
            return;
        }
        let help = inspector_widgets::help_button(ui, label);
        egui::Popup::menu(&help).show(|ui| {
            ui.set_max_width(240.);
            contents(ui);
            ui.separator();
            if appearance::action_button(
                ui,
                "Hide all panel info icons",
                appearance::Icon::Eye,
                true,
                false,
            )
            .clicked()
            {
                self.set_info_icons_hidden(true);
                ui.close();
                ui.ctx().request_repaint();
            }
            ui.small("Restore in Settings → Workspace.");
        });
    }

    #[cfg(test)]
    pub(super) fn pinned(panel: Panel) -> Self {
        Self {
            preferences: Preferences {
                panel,
                expanded: true,
                pinned: true,
                ..Default::default()
            },
            changed: false,
        }
    }
}

impl EditorState {
    pub(super) fn show_inspector_panel(
        &mut self,
        panel: Panel,
        document: &mut Document,
        history: &mut EditHistory,
    ) {
        match panel {
            Panel::Effects => self.open_image_effects(document, history),
            Panel::Presets => {
                self.cancel_image_tools();
                self.inspector.show(panel);
            }
            _ => self.inspector.show(panel),
        }
    }

    pub fn set_inspector_preferences(&mut self, preferences: Preferences) {
        self.inspector = State {
            preferences,
            changed: false,
        };
        self.inspector.select(Panel::Styles);
    }

    pub fn take_inspector_preferences_change(&mut self) -> Option<Preferences> {
        std::mem::take(&mut self.inspector.changed).then_some(self.inspector.preferences)
    }

    pub(crate) fn panel_info_setting(&mut self, ui: &mut egui::Ui) -> bool {
        let mut visible = !self.inspector.preferences.hide_info_icons;
        let changed = appearance::toggle(ui, &mut visible, "Show panel info icons")
            .hover_hint("Selection, Layers, Presets and Quick Effects")
            .changed();
        if changed {
            self.inspector.set_info_icons_hidden(!visible);
        }
        changed
    }
}

pub(super) fn toggle_button(ui: &mut egui::Ui, expanded: bool, size: Vec2) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            ui.is_enabled(),
            expanded,
            "Properties",
        )
    });
    let p = appearance::palette(ui.ctx());
    let ink = appearance::satin_button(
        ui,
        rect,
        &response,
        expanded,
        if expanded { p.highlight() } else { p.muted },
    );
    let window = Rect::from_center_size(rect.center(), Vec2::new(21., 15.));
    let divider = window.right() - 7.;
    let painter = ui.painter();
    if expanded {
        painter.rect_filled(
            Rect::from_min_max(
                egui::pos2(divider, window.top() + 1.),
                window.right_bottom() - Vec2::splat(1.),
            ),
            1.,
            ink.gamma_multiply(0.28),
        );
    }
    let stroke = Stroke::new(1.5_f32, ink);
    painter.rect_stroke(window, 3., stroke, egui::StrokeKind::Inside);
    painter.line_segment(
        [
            egui::pos2(divider, window.top() + 1.),
            egui::pos2(divider, window.bottom() - 1.),
        ],
        stroke,
    );
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .hover_hint(if expanded {
            "Hide properties panel"
        } else {
            "Show properties panel"
        })
}

pub(super) enum HeaderAction {
    Close,
    TogglePin,
    Show(Panel),
}

pub(super) fn header(
    ui: &mut egui::Ui,
    preferences: Preferences,
    image_effects: bool,
) -> Option<HeaderAction> {
    use crate::appearance::TileTone;

    let mut action = None;
    ui.horizontal(|ui| {
        let gap = 4.;
        let height = 24.;
        // Empty icon buttons still inherit the platform font's line height.
        ui.spacing_mut().button_padding = Vec2::ZERO;
        ui.spacing_mut().item_spacing.x = gap;
        for panel in Panel::ALL {
            if panel == Panel::Effects && !image_effects {
                continue;
            }
            let selected = preferences.panel == panel;
            let tab = ui.add_sized([28., height], egui::Button::new("").frame(false));
            tab.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    selected,
                    format!("Show {} panel", panel.label()),
                )
            });
            let tone = match panel {
                Panel::Styles => TileTone::Slate,
                Panel::Layers => TileTone::Blue,
                Panel::Presets => TileTone::Clay,
                Panel::Effects => TileTone::Violet,
            };
            let ink = appearance::satin_button(
                ui,
                tab.rect,
                &tab,
                selected,
                appearance::satin_ink(ui.ctx(), tone),
            );
            inspector_widgets::paint_glyph(
                ui.painter(),
                tab.rect.center(),
                panel.glyph(),
                ink,
                17.,
            );
            if tab
                .on_hover_cursor(CursorIcon::PointingHand)
                .hover_hint(panel.label())
                .clicked()
                && !selected
            {
                action = Some(HeaderAction::Show(panel));
            }
        }
        let action_size = Vec2::splat(height);
        let spacer = ui.available_width() - 2. * action_size.x - gap;
        if preferences.pinned || spacer <= gap {
            ui.add_space(spacer.max(0.));
        } else {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(spacer - gap, height), Sense::hover());
            let grip = ui.interact(rect, Id::new(OVERLAY_ID).with("grip"), Sense::drag());
            grip.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Other,
                    ui.is_enabled(),
                    "Move properties panel",
                )
            });
            let palette = appearance::palette(ui.ctx());
            let ink = if grip.hovered() || grip.dragged() {
                palette.highlight()
            } else {
                palette.muted
            };
            for y in [-2.5, 2.5] {
                for x in [-5., 0., 5.] {
                    ui.painter()
                        .circle_filled(rect.center() + Vec2::new(x, y), 1.25, ink);
                }
            }
            let cursor = if grip.dragged() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            grip.on_hover_and_drag_cursor(cursor)
                .hover_hint("Drag to move properties panel");
        }
        let ink = appearance::palette(ui.ctx()).ink;
        let (pin_icon, pin_label, pin_hint) = if preferences.pinned {
            (
                appearance::Icon::Unpin,
                "Unpin panel",
                "Unpin panel and drag it anywhere on the canvas",
            )
        } else {
            (
                appearance::Icon::Pin,
                "Pin panel",
                "Pin panel to dock beside the canvas",
            )
        };
        let pin = ui.add_sized(
            action_size,
            egui::Button::new("").selected(preferences.pinned),
        );
        pin.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                ui.is_enabled(),
                preferences.pinned,
                pin_label,
            )
        });
        appearance::icon(ui.painter(), pin.rect.center(), pin_icon, ink, 16.);
        if pin
            .on_hover_cursor(CursorIcon::PointingHand)
            .hover_hint(pin_hint)
            .clicked()
        {
            action = Some(HeaderAction::TogglePin);
        }

        let close = ui.add_sized(action_size, egui::Button::new(""));
        close.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                "Close properties",
            )
        });
        appearance::icon(
            ui.painter(),
            close.rect.center(),
            appearance::Icon::Close,
            ink,
            16.,
        );
        if close
            .on_hover_cursor(CursorIcon::PointingHand)
            .hover_hint("Close properties")
            .clicked()
        {
            action = Some(HeaderAction::Close);
        }
    });
    ui.separator();
    action
}

pub(super) fn overlay_placement(ui: &egui::Ui, workspace: Rect) -> (Rect, bool) {
    let ctx = ui.ctx();
    let id = Id::new(OVERLAY_ID);
    let position_id = id.with("position");
    let (width, offset) = ctx.data(|data| {
        let width = data
            .get_temp::<WidthPreference>(Id::new("annotation-inspector-width"))
            .unwrap_or_default()
            .0
            .unwrap_or(MIN_WIDTH);
        (width, data.get_temp::<Vec2>(position_id))
    });
    let inset = (workspace.size().min_elem() * 0.1).clamp(0., 10.);
    let bounds = workspace.shrink(inset);
    let size = Vec2::new(
        width
            .clamp(MIN_WIDTH, MAX_WIDTH)
            .min(bounds.width().max(0.)),
        (bounds.height() * 0.85).clamp(0., 560.),
    );
    let travel = (bounds.size() - size).max(Vec2::ZERO);
    let offset = offset
        .unwrap_or(Vec2::new(travel.x, 0.))
        .clamp(Vec2::ZERO, travel);
    let mut position = offset;
    let mut dragging = false;
    // Read the grip before laying out the floating panel and hit-testing the canvas.
    if ui.is_enabled()
        && !egui::Popup::is_any_open(ctx)
        && let Some(grip) = ctx
            .read_response(id.with("grip"))
            .filter(egui::Response::enabled)
    {
        let delta = if let Some((start, end)) = completed_drag(ui, grip.rect)
            .filter(|(start, _)| ctx.layer_id_at(*start) == Some(grip.layer_id))
        {
            Some(end - start)
        } else if grip.drag_started() {
            Some(ui.input(|i| {
                i.pointer
                    .press_origin()
                    .zip(i.pointer.interact_pos())
                    .map_or(Vec2::ZERO, |(start, pos)| pos - start)
            }))
        } else if grip.dragged() || grip.drag_stopped() {
            Some(ui.input(|i| i.pointer.delta()))
        } else {
            None
        };
        if let Some(delta) = delta {
            dragging = true;
            if delta != Vec2::ZERO {
                position = (offset + delta).clamp(Vec2::ZERO, travel);
                ctx.data_mut(|data| data.insert_temp(position_id, position));
            }
        }
    }
    (Rect::from_min_size(bounds.min + position, size), dragging)
}

pub(super) fn overlay<R>(ui: &egui::Ui, rect: Rect, contents: impl FnOnce(&mut egui::Ui) -> R) {
    let palette = crate::appearance::palette(ui.ctx());
    let enabled = ui.is_enabled();
    let opacity = ui.opacity();
    egui::Area::new(Id::new(OVERLAY_ID))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .default_size(rect.size())
        .movable(false)
        .sense(Sense::hover())
        .constrain_to(rect)
        .show(ui.ctx(), |ui| {
            if !enabled {
                ui.disable();
            }
            ui.set_opacity(opacity);
            ui.set_clip_rect(rect);
            let frame = egui::Frame::new()
                .fill(palette.paper)
                .corner_radius(10)
                .stroke(Stroke::new(1_f32, palette.border))
                .inner_margin(PANEL_MARGIN);
            let size = (rect.size() - frame.total_margin().sum()).max(Vec2::ZERO);
            frame.show(ui, |ui| {
                ui.set_min_size(size);
                ui.set_max_size(size);
                contents(ui);
            });
        });
}

#[derive(Clone, Copy, Default)]
struct WidthPreference(Option<f32>);

pub(super) fn completed_drag(ui: &egui::Ui, rect: Rect) -> Option<(Pos2, Pos2)> {
    // A native press, motion and release can all arrive between two repaints.
    ui.input(|i| {
        let mut origin = None;
        let mut completed = None;
        for event in &i.events {
            if let egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                ..
            } = event
            {
                if *pressed {
                    origin = rect.contains(*pos).then_some(*pos);
                } else if let Some(start) = origin.take()
                    && pos.distance(start) > 3.
                {
                    completed = Some((start, *pos));
                }
            }
        }
        completed
    })
}

pub(super) fn dock<R>(
    ui: &mut egui::Ui,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let id = Id::new("annotation-inspector-width");
    let divider_id = id.with("divider");
    let workspace = ui.available_rect_before_wrap();
    // Leave a useful canvas even in a small window or at a large UI scale.
    let max = (workspace.width() - 240.).clamp(MIN_WIDTH, MAX_WIDTH);
    let min = MIN_WIDTH;
    let fit = min;
    let mut preference = ui
        .ctx()
        .data(|d| d.get_temp::<WidthPreference>(id))
        .unwrap_or_default();

    // Consume this frame's interaction before laying out either side, so
    // the canvas and inspector move together without a frame of overlap.
    if let Some(response) = ui
        .ctx()
        .read_response(divider_id)
        .filter(|r| r.enabled() && ui.is_enabled())
    {
        if !egui::Popup::is_any_open(ui.ctx())
            && let Some((_, pointer)) = completed_drag(ui, response.rect)
        {
            preference.0 = Some((workspace.right() - pointer.x).clamp(min, max));
            response.request_focus();
        } else if response.double_clicked() {
            preference.0 = None;
        } else if (response.dragged() || response.drag_stopped())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            preference.0 = Some((workspace.right() - pointer.x).clamp(min, max));
        }
        if response.has_focus() {
            for (key, direction) in [(Key::ArrowLeft, 1.), (Key::ArrowRight, -1.)] {
                let step = ui.input_mut(|i| {
                    if i.consume_key(egui::Modifiers::SHIFT, key) {
                        40.
                    } else if i.consume_key(egui::Modifiers::NONE, key) {
                        10.
                    } else {
                        0.
                    }
                });
                if step != 0. {
                    preference.0 =
                        Some((preference.0.unwrap_or(fit) + direction * step).clamp(min, max));
                }
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Home)) {
                preference.0 = None;
            }
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, preference));
    let width = preference.0.unwrap_or(fit).clamp(min, max);
    let panel = egui::SidePanel::right("annotation-inspector")
        .resizable(false) // The divider below also supports reset and keyboard input.
        .exact_width(width)
        .show_separator_line(false)
        .frame(
            egui::Frame::side_top_panel(ui.style())
                .fill(crate::appearance::surface(ui.ctx()))
                .inner_margin(PANEL_MARGIN),
        )
        .show_inside(ui, contents);

    let edge = panel.response.rect.left();
    let grab = Rect::from_min_max(
        Pos2::new(edge - DIVIDER_GRAB_RADIUS, workspace.top()),
        Pos2::new(edge + DIVIDER_GRAB_RADIUS, workspace.bottom()),
    );
    let response = ui
        .interact(grab, divider_id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeHorizontal)
        .hover_hint("Drag to resize · Double-click to fit\nArrow keys resize · Home resets");
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            "Resize properties panel; double-click to fit",
        )
    });
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    if response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                divider_id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
    }
    let palette = crate::appearance::palette(ui.ctx());
    let active = response.hovered() || response.dragged() || response.has_focus();
    ui.painter().line_segment(
        [
            Pos2::new(edge, workspace.top()),
            Pos2::new(edge, workspace.bottom()),
        ],
        Stroke::new(
            if active { 2. } else { 1_f32 },
            if active {
                palette.highlight()
            } else {
                palette.border
            },
        ),
    );
    // A subtle grip makes resizing discoverable without adding a toolbar control.
    ui.painter().rect_filled(
        Rect::from_center_size(Pos2::new(edge, workspace.center().y), Vec2::new(3., 28.)),
        2.,
        if active {
            palette.highlight()
        } else {
            palette.border
        },
    );
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::EditorDock;
    use crate::{
        document::{AnnotationKind, Document, EditHistory},
        editor::{EditorState, Tool},
    };
    use egui::Color32;

    #[test]
    fn divider_resizes_and_resets_without_drawing_on_the_canvas() {
        let ctx = egui::Context::default();
        crate::appearance::apply(&ctx);
        let texture = ctx.load_texture(
            "inspector-test",
            egui::ColorImage::filled([1, 1], Color32::WHITE),
            Default::default(),
        );
        let mut editor = EditorState {
            tool: Tool::Pen,
            inspector: State::pinned(Panel::Styles),
            ..Default::default()
        };
        let mut document = Document {
            image: std::sync::Arc::new(image::RgbaImage::new(900, 600)),
            annotations: vec![],
            geometry: Default::default(),
        };
        let before = document.edit_state();
        let mut history = EditHistory::new(before.clone());
        let mut preview = Default::default();
        let mut time = 0.;
        let mut frame = |events, size: Vec2| {
            time += 0.05;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        editor.ui(ui, &mut document, &mut history, &texture, &mut preview);
                    });
                },
            );
            egui::containers::panel::PanelState::load(&ctx, Id::new("annotation-inspector"))
                .unwrap()
                .rect
        };
        let size = Vec2::new(1100., 720.);
        for _ in 0..3 {
            frame(vec![], size);
        }
        let fitted = frame(vec![], size);
        let at = fitted.left_center();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(at), button(at, true)], size);
        let to = at - Vec2::new(140., 0.);
        frame(vec![egui::Event::PointerMoved(to)], size);
        frame(vec![], size);
        frame(vec![button(to, false)], size);
        let wider = frame(vec![], size);
        assert!(
            (wider.width() - fitted.width() - 140.).abs() < 2.,
            "{fitted:?} -> {wider:?}"
        );
        // A smaller window constrains the width; enlarging it restores the user's choice.
        let small = frame(vec![], Vec2::new(700., 720.));
        assert!(small.left() >= 240.);
        assert!((frame(vec![], size).width() - wider.width()).abs() < 1.);
        let at = wider.left_center();
        for _ in 0..2 {
            frame(vec![egui::Event::PointerMoved(at), button(at, true)], size);
            frame(vec![button(at, false)], size);
        }
        let reset = frame(vec![], size);
        assert!(
            (reset.width() - fitted.width()).abs() < 1.,
            "{reset:?} vs {fitted:?}"
        );
        // Rapid input may arrive between repaints, including the final release.
        let at = reset.left_center();
        let to = at - Vec2::new(80., 0.);
        frame(
            vec![
                egui::Event::PointerMoved(at),
                button(at, true),
                egui::Event::PointerMoved(to),
                button(to, false),
            ],
            size,
        );
        let rapid = frame(vec![], size);
        assert!((rapid.width() - reset.width() - 80.).abs() < 2.);
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let keyboard = frame(vec![key(Key::ArrowLeft, egui::Modifiers::SHIFT)], size);
        assert!((keyboard.width() - rapid.width() - 40.).abs() < 2.);
        let keyboard = frame(vec![key(Key::ArrowLeft, egui::Modifiers::NONE)], size);
        assert!((keyboard.width() - rapid.width() - 50.).abs() < 2.);
        let home = frame(vec![key(Key::Home, egui::Modifiers::NONE)], size);
        assert!((home.width() - fitted.width()).abs() < 1.);
        assert_eq!(document.edit_state(), before);
        assert!(!history.can_undo());
        assert!(editor.gesture.is_none());
    }
    struct Workspace {
        ctx: egui::Context,
        editor: EditorState,
        document: Document,
        history: EditHistory,
        texture: egui::TextureHandle,
        preview: crate::privacy_preview::PrivacyPreview,
        time: f64,
        size: Vec2,
        image_controls: bool,
        dock: crate::storage::EditorDock,
    }

    #[test]
    fn blur_properties_offer_the_privacy_scan() {
        let mut workspace = Workspace::new();
        workspace.editor.activate_tool(Tool::Blur);
        workspace.choose_panel(Panel::Styles);
        workspace.click("Find private details…");
        assert!(workspace.editor.privacy_scan.is_some());
    }

    #[test]
    fn reclicking_text_commits_once_and_stops_insertion_in_each_workspace() {
        for style in crate::appearance::WorkspaceStyle::ALL {
            let mut w = Workspace::new();
            crate::appearance::set_workspace(&w.ctx, style, Default::default());
            w.click("Text");
            w.click_canvas(Pos2::new(300., 350.));
            w.settle();
            assert!(w.editor.text_dialog.is_some(), "{style:?}");
            w.frame(vec![egui::Event::Text("One caption".into())]);
            w.click("Text");
            assert_eq!(w.editor.tool, Tool::Area, "{style:?}");
            assert!(w.editor.text_dialog.is_none());
            w.click_canvas(Pos2::new(500., 450.));
            assert_eq!(w.document.annotations.len(), 1);
            assert_eq!(w.document.annotations[0].text, "One caption");
            assert!(w.history.undo(&mut w.document));
            assert!(w.document.annotations.is_empty());
            assert!(!w.history.can_undo());
            w.click("Text");
            assert_eq!(w.editor.tool, Tool::Text);
            w.click("Text");
            w.click_canvas(Pos2::new(320., 350.));
            assert!(w.document.annotations.is_empty());
        }
    }

    #[test]
    fn reclicking_text_in_more_tools_finishes_the_inline_edit() {
        let mut w = Workspace::new();
        w.editor.toolbar_pins.retain(|label| label != "Text");
        w.click("More tools");
        w.click("Text");
        w.click_canvas(Pos2::new(300., 350.));
        w.settle();
        w.frame(vec![egui::Event::Text("From More".into())]);
        w.click("More tools");
        w.click("Text");
        assert_eq!(w.editor.tool, Tool::Area);
        assert!(w.editor.text_dialog.is_none());
        assert_eq!(w.document.annotations[0].text, "From More");
    }

    #[test]
    fn reclicking_callout_finishes_typing_and_the_next_drag_selects_pixels() {
        let mut w = Workspace::new();
        let drag = |w: &mut Workspace, from: Pos2, to: Pos2| {
            w.frame(vec![egui::Event::PointerMoved(from), pointer(from, true)]);
            w.frame(vec![egui::Event::PointerMoved(to)]);
            w.frame(vec![pointer(to, false)]);
            w.settle();
        };
        w.click("Callout");
        drag(&mut w, Pos2::new(260., 260.), Pos2::new(450., 350.));
        assert!(w.editor.text_dialog.is_some());
        w.frame(vec![egui::Event::Text("A note".into())]);
        let caption = w.document.annotations[0].text.clone();
        assert!(caption.ends_with("A note"));
        w.click("Callout");
        assert_eq!(w.editor.tool, Tool::Area);
        assert!(w.editor.text_dialog.is_none());
        assert_eq!(w.document.annotations[0].text, caption);
        drag(&mut w, Pos2::new(250., 475.), Pos2::new(430., 530.));
        assert_eq!(w.document.annotations.len(), 1);
        assert!(w.editor.area.is_some());
    }

    #[test]
    fn reclicking_a_stamp_or_the_toolbar_stops_placement_without_changing_artwork() {
        let mut w = Workspace::new();
        w.editor.inspector = State::pinned(Panel::Styles);
        w.click("Stamps");
        w.click("Check");
        w.time += 0.5; // Do not trigger the double-click insert shortcut.
        w.click("Check");
        assert!(w.editor.stamps.placement_stopped());
        w.click_canvas(Pos2::new(400., 350.));
        assert!(w.document.annotations.is_empty());
        assert!(!w.history.can_undo());
        assert!(matches!(w.editor.tool, Tool::Area | Tool::Select));

        w.click("Stamps");
        w.click("Check");
        w.click("Cross");
        w.click_canvas(Pos2::new(400., 350.));
        assert_eq!(w.document.annotations.len(), 1);
        assert_eq!(
            w.document.annotations[0].stamp.as_ref().unwrap().name(),
            "Cross"
        );
        let placed = w.document.edit_state();
        w.click("Cross");
        w.click_canvas(Pos2::new(200., 300.));
        assert_eq!(w.document.edit_state(), placed);
        assert!(w.history.undo(&mut w.document));
        assert!(w.document.annotations.is_empty());

        w.click("Stamps");
        assert_eq!(w.editor.tool, Tool::Stamp);
        w.click("Stamps");
        assert_eq!(w.editor.tool, Tool::Area);
    }

    impl Workspace {
        fn new() -> Self {
            let ctx = egui::Context::default();
            crate::appearance::apply(&ctx);
            ctx.enable_accesskit();
            let texture = ctx.load_texture(
                "inspector-source",
                egui::ColorImage::filled([1, 1], Color32::WHITE),
                Default::default(),
            );
            let document = Document {
                image: std::sync::Arc::new(image::RgbaImage::new(1200, 800)),
                annotations: vec![],
                geometry: Default::default(),
            };
            let history = EditHistory::new(document.edit_state());
            let mut this = Self {
                ctx,
                editor: EditorState::default(),
                document,
                history,
                texture,
                preview: Default::default(),
                time: 0.,
                size: Vec2::new(1100., 740.),
                image_controls: false,
                dock: crate::storage::EditorDock::Classic,
            };
            this.editor.activate_tool(Tool::Arrow);
            this.settle();
            this
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
            self.time += 0.03;
            self.ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                    time: Some(self.time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    if self.image_controls {
                        egui::TopBottomPanel::bottom("test-image-controls").show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                self.editor.image_controls(
                                    ui,
                                    &mut self.document,
                                    &mut self.history,
                                    &mut true,
                                )
                            });
                        });
                    }
                    egui::CentralPanel::default().show(ctx, |ui| {
                        self.editor.workspace_tools(
                            ui,
                            &mut self.document,
                            &mut self.history,
                            self.dock,
                            self.editor.dock_position(),
                        );
                        self.editor.ui(
                            ui,
                            &mut self.document,
                            &mut self.history,
                            &self.texture,
                            &mut self.preview,
                        );
                        if let Some(mode) = self.editor.take_dock_mode_change() {
                            self.dock = mode;
                        }
                    });
                },
            )
        }

        fn settle(&mut self) -> egui::FullOutput {
            self.frame(vec![]);
            self.frame(vec![]);
            self.frame(vec![])
        }

        fn click_canvas(&mut self, at: Pos2) {
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerMoved(at), pointer(at, pressed)]);
            }
        }

        fn center(&mut self, label: &str) -> Pos2 {
            let output = self.settle();
            let nodes = &output
                .platform_output
                .accesskit_update
                .as_ref()
                .unwrap()
                .nodes;
            nodes
                .iter()
                .find_map(|(_, node)| {
                    (node.label() == Some(label))
                        .then(|| node.bounds())
                        .flatten()
                        .map(|r| {
                            egui::pos2(((r.x0 + r.x1) * 0.5) as f32, ((r.y0 + r.y1) * 0.5) as f32)
                        })
                })
                .unwrap_or_else(|| panic!("Missing control {label}"))
        }

        fn click(&mut self, label: &str) {
            let at = self.center(label);
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerMoved(at), pointer(at, pressed)]);
            }
            self.settle();
        }

        fn right_click(&mut self, label: &str) {
            let output = self.settle();
            let bounds = output
                .platform_output
                .accesskit_update
                .unwrap()
                .nodes
                .iter()
                .find_map(|(_, n)| (n.label() == Some(label)).then(|| n.bounds()).flatten())
                .unwrap();
            let at = egui::pos2(
                ((bounds.x0 + bounds.x1) * 0.5) as f32,
                ((bounds.y0 + bounds.y1) * 0.5) as f32,
            );
            for pressed in [true, false] {
                self.frame(vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        pressed,
                        button: egui::PointerButton::Secondary,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
            self.settle();
        }

        fn open_toolbar_options(&mut self) {
            self.click("More tools");
            self.click("Toolbar options…");
        }

        fn toggle_toolbar_tool(&mut self, label: &str, batched: bool) {
            let nodes = self
                .settle()
                .platform_output
                .accesskit_update
                .unwrap()
                .nodes;
            let rect = nodes
                .iter()
                .find_map(|(_, n)| {
                    (n.role() == egui::accesskit::Role::CheckBox && n.label() == Some(label))
                        .then(|| n.bounds())
                        .flatten()
                })
                .unwrap_or_else(|| panic!("Missing checkbox for {label}"));
            let at = egui::pos2((rect.x0 + 9.) as f32, ((rect.y0 + rect.y1) * 0.5) as f32);
            if batched {
                self.frame(vec![
                    egui::Event::PointerMoved(at),
                    pointer(at, true),
                    pointer(at, false),
                    egui::Event::PointerMoved(Pos2::ZERO),
                ]);
            } else {
                self.click_canvas(at);
            }
            self.settle();
        }

        fn choose_panel(&mut self, panel: Panel) {
            if !self.editor.inspector.preferences.expanded {
                self.click("Properties");
            }
            self.click(&format!("Show {} panel", panel.label()));
        }

        fn source_quad(&mut self) -> Vec<(Pos2, Pos2)> {
            let output = self.settle();
            self.ctx
                .tessellate(output.shapes, output.pixels_per_point)
                .into_iter()
                .filter_map(|primitive| match primitive.primitive {
                    egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == self.texture.id() => {
                        Some(
                            mesh.vertices
                                .into_iter()
                                .map(|v| (v.pos, v.uv))
                                .collect::<Vec<_>>(),
                        )
                    }
                    _ => None,
                })
                .flatten()
                .collect()
        }
    }

    #[test]
    fn more_tools_in_every_layout_offers_one_options_menu_and_preserves_tool_order() {
        for mode in EditorDock::ALL {
            let mut w = Workspace::new();
            w.dock = mode;
            w.editor.set_toolbar_order(Vec::new());
            let _ = w.editor.take_toolbar_change();
            let original = w.editor.toolbar_pins.clone();
            let before = w.document.edit_state();
            w.click("More tools");
            let nodes = w.settle().platform_output.accesskit_update.unwrap().nodes;
            let has = |label| nodes.iter().any(|(_, n)| n.label() == Some(label));
            assert!(!has("Customize toolbar…") && !has("Toolbar style…"));
            assert!(!has("Move toolbar"));
            assert_eq!(
                nodes
                    .iter()
                    .filter(|(_, n)| n.label() == Some("Toolbar options…"))
                    .count(),
                1,
                "{mode:?}"
            );
            w.click("Toolbar options…");
            let controls = w.settle().platform_output.accesskit_update.unwrap().nodes;
            let shown = |label| controls.iter().any(|(_, n)| n.label() == Some(label));
            assert_eq!(shown("Dock Right"), mode == EditorDock::Magnetic);
            assert_eq!(
                shown("Reset position"),
                matches!(mode, EditorDock::Magnetic | EditorDock::Floating)
            );
            w.click("Customize toolbar…");
            w.toggle_toolbar_tool("Text", false);
            assert!(!w.editor.toolbar_pins.iter().any(|name| name == "Text"));
            w.toggle_toolbar_tool("Text", true);
            assert_eq!(w.editor.toolbar_pins, original, "{mode:?}");
            w.toggle_toolbar_tool("Connected Arrows", true);
            let (pins, order) = w.editor.take_toolbar_change().unwrap();
            assert_eq!(pins.len(), original.len() + 1);
            assert!(
                pins.iter()
                    .filter(|p| *p != "Connected Arrows")
                    .eq(original.iter())
            );
            let mut restored = EditorState::default();
            restored.set_toolbar(pins.clone(), crate::editor::TOOLBAR_LAYOUT_VERSION);
            restored.set_toolbar_order(order);
            assert_eq!(restored.toolbar_pins, pins);
            w.toggle_toolbar_tool("Arrow", false);
            w.click("Close dialog");
            assert!(!w.editor.toolbar_customizer);
            assert_eq!(w.editor.tool, Tool::Arrow);
            let controls = w.settle().platform_output.accesskit_update.unwrap().nodes;
            assert!(!controls.iter().any(|(_, n)| n.label() == Some("Arrow")));
            w.click("More tools");
            w.center("Arrow");
            assert_eq!(w.document.edit_state(), before);
            assert!(!w.history.can_undo());
        }
    }

    #[test]
    fn swiping_the_customizer_scrolls_without_changing_tools() {
        let mut w = Workspace::new();
        w.open_toolbar_options();
        w.click("Customize toolbar…");
        let original = w.editor.toolbar_pins.clone();
        let at = w.center("Connected Arrows");
        w.frame(vec![egui::Event::PointerMoved(at), pointer(at, true)]);
        for n in 1..=4 {
            w.frame(vec![egui::Event::PointerMoved(
                at - Vec2::Y * (n as f32 * 16.),
            )]);
        }
        w.frame(vec![pointer(at - Vec2::Y * 64., false)]);
        assert!(w.center("Connected Arrows").y < at.y - 20.);
        assert_eq!(w.editor.toolbar_pins, original);
    }

    #[test]
    fn toolbar_customization_by_touch_preserves_the_video_reference_and_image_tools() {
        let mut w = Workspace::new();
        w.dock = EditorDock::Magnetic;
        w.editor.toolbar_pins.push("Crop".into());
        w.editor.set_toolbar_order(Vec::new());
        w.editor.lock_reference();
        w.open_toolbar_options();
        w.click("Customize toolbar…");
        w.toggle_toolbar_tool("Connected Arrows", true);
        w.click("Close dialog");
        w.center("Connected Arrows");
        let mut main = EditorState::default();
        main.sync_frame_toolbar(&mut w.editor);
        let (pins, _) = main.take_toolbar_change().unwrap();
        assert!(pins.iter().any(|p| p == "Connected Arrows"));
        assert!(pins.iter().any(|p| p == "Crop"));
        assert!(w.editor.locked_reference);
        assert_eq!(w.editor.tool, Tool::Arrow);
        assert!(!w.history.can_undo());
    }

    #[test]
    fn toolbar_options_switch_styles_in_each_workspace_without_activating_tools() {
        for theme in crate::appearance::WorkspaceStyle::ALL {
            let mut w = Workspace::new();
            crate::appearance::set_workspace(&w.ctx, theme, Default::default());
            let pins = w.editor.toolbar_pins.clone();
            let before = w.document.edit_state();
            for mode in EditorDock::ALL {
                w.open_toolbar_options();
                for style in EditorDock::ALL {
                    let center = w.center(style.label());
                    assert!(Rect::from_min_size(Pos2::ZERO, w.size).contains(center));
                }
                w.click(mode.label());
                assert_eq!(w.dock, mode, "{theme:?}");
                assert!(!egui::Popup::is_any_open(&w.ctx));
                assert_eq!(w.editor.toolbar_pins, pins);
                assert_eq!(w.editor.tool, Tool::Arrow);
                assert_eq!(w.document.edit_state(), before);
            }
            w.open_toolbar_options();
            w.click("Customize toolbar…");
            assert!(w.editor.toolbar_customizer);
        }
    }

    #[test]
    fn toolbar_long_press_does_not_open_a_menu_or_activate_tools() {
        for native in [true, false] {
            for mode in EditorDock::ALL {
                let mut w = Workspace::new();
                w.dock = mode;
                let at = w.center("Select");
                let touch = |phase| egui::Event::Touch {
                    device_id: egui::TouchDeviceId(1),
                    id: egui::TouchId(1),
                    phase,
                    pos: at,
                    force: None,
                };
                let mut start = vec![egui::Event::PointerMoved(at), pointer(at, true)];
                let mut end = vec![pointer(at, false)];
                if native {
                    start.insert(0, touch(egui::TouchPhase::Start));
                    end.insert(0, touch(egui::TouchPhase::End));
                    end.push(egui::Event::PointerGone);
                }
                w.frame(start);
                w.time += 0.95;
                w.frame(vec![]);
                assert!(!egui::Popup::is_any_open(&w.ctx), "{mode:?} touch={native}");
                w.frame(end);
                assert_eq!(w.editor.tool, Tool::Arrow);
                assert_eq!(w.editor.dock_position(), Default::default());
                assert!(!egui::Popup::is_any_open(&w.ctx), "{mode:?} touch={native}");
                assert!(w.document.annotations.is_empty());
            }
        }
    }

    fn detached_magnetic_workspace() -> Workspace {
        let mut w = Workspace::new();
        w.dock = EditorDock::Magnetic;
        w.editor.inspector.preferences.pinned = true;
        w.editor.inspector.show(Panel::Styles);
        let more = w.center("More tools");
        let end = Pos2::new(510., 485.);
        w.frame(vec![
            egui::Event::PointerMoved(more),
            pointer(more, true),
            egui::Event::PointerMoved(end),
            pointer(end, false),
        ]);
        let moved = w.center("More tools");
        assert!(
            moved.distance(end) < 12. && (moved.y - w.center("Blur").y).abs() < 2.,
            "more {moved:?}"
        );
        w
    }

    #[test]
    fn mac_batched_taps_switch_tools_and_start_typing_on_canvas() {
        let mut w = detached_magnetic_workspace();
        w.editor.activate_tool(Tool::Area);
        let tap = |at| {
            vec![
                egui::Event::PointerMoved(at),
                pointer(at, true),
                egui::Event::PointerMoved(at),
                pointer(at, false),
            ]
        };
        for (name, tool) in [
            ("Arrow", Tool::Arrow),
            ("Text", Tool::Text),
            ("Blur", Tool::Blur),
            ("Text", Tool::Text),
        ] {
            let at = w.center(name);
            w.frame(tap(at));
            w.settle();
            assert_eq!(w.editor.tool, tool);
        }
        w.frame(tap(Pos2::new(315., 280.)));
        w.settle();
        assert!(w.editor.text_dialog.is_some());
        w.frame(vec![egui::Event::Text("Caption".into())]);
        assert_eq!(w.document.annotations.len(), 1);
    }

    #[test]
    fn a_tap_uses_the_contact_even_when_the_cursor_returns_to_blur() {
        let mut w = detached_magnetic_workspace();
        let resting_pointer = w.center("Blur");
        let contact = w.center("Text");
        w.frame(vec![egui::Event::PointerMoved(resting_pointer)]);
        w.frame(vec![
            egui::Event::PointerMoved(contact),
            pointer(contact, true),
            pointer(contact, false),
            egui::Event::PointerMoved(resting_pointer),
        ]);
        w.settle();
        assert_eq!(w.editor.tool, Tool::Text);
        assert!(w.document.annotations.is_empty());
    }

    #[test]
    fn a_tap_can_reach_more_and_dock_choices_with_the_mouse_parked_on_select() {
        let mut w = detached_magnetic_workspace();
        let mouse = w.center("Select");
        let tap = |w: &mut Workspace, label| {
            let at = w.center(label);
            w.frame(vec![
                egui::Event::PointerMoved(at),
                pointer(at, true),
                pointer(at, false),
                egui::Event::PointerMoved(mouse),
            ]);
            w.settle();
        };
        tap(&mut w, "More tools");
        tap(&mut w, "Pen");
        assert_eq!(w.editor.tool, Tool::Pen);
        tap(&mut w, "More tools");
        tap(&mut w, "Toolbar options…");
        tap(&mut w, "Floating Dock");
        assert_eq!(w.dock, EditorDock::Floating);
        assert_eq!(w.editor.tool, Tool::Pen);
        assert!(w.document.annotations.is_empty());
    }

    #[test]
    fn touch_taps_reach_every_tool_on_the_detached_magnetic_dock() {
        for (native, drift, batched) in [
            (true, 0., false),
            (false, 0., true),
            (false, 9., false),
            (true, 9., true),
        ] {
            let mut w = detached_magnetic_workspace();
            let pos = w.editor.dock_position();
            for label in crate::editor::default_toolbar() {
                let expected = w
                    .editor
                    .tools()
                    .into_iter()
                    .find(|(_, name, _)| *name == label)
                    .unwrap()
                    .0;
                let at = w.center(&label);
                let up = at + Vec2::new(1., drift);
                let contact = |phase, pos| egui::Event::Touch {
                    device_id: egui::TouchDeviceId(1),
                    id: egui::TouchId(1),
                    phase,
                    pos,
                    force: None,
                };
                let mut events = vec![egui::Event::PointerMoved(at), pointer(at, true)];
                if native {
                    events.insert(0, contact(egui::TouchPhase::Start, at));
                }
                if !batched {
                    w.frame(std::mem::take(&mut events));
                }
                if native {
                    events.push(contact(egui::TouchPhase::End, up));
                }
                events.extend([egui::Event::PointerMoved(up), pointer(up, false)]);
                if native {
                    events.push(egui::Event::PointerGone);
                }
                w.frame(events);
                w.settle();
                assert_eq!(
                    w.editor.tool, expected,
                    "{label}: native={native} drift={drift} batched={batched}"
                );
                assert_eq!(w.editor.dock_position(), pos);
                assert!(w.document.annotations.is_empty());
            }
        }
    }

    #[test]
    fn toolbar_ignores_a_long_press_even_with_finger_drift_or_a_late_repaint() {
        for mode in EditorDock::ALL {
            for (offset, paint_during_hold) in [(9., true), (0., false), (0., true)] {
                let mut w = Workspace::new();
                w.dock = mode;
                let at = w.center("Text");
                let end = at + Vec2::new(offset, 1.);
                w.frame(vec![egui::Event::PointerMoved(at), pointer(at, true)]);
                w.frame(vec![egui::Event::PointerMoved(end)]);
                w.time += 0.50;
                if paint_during_hold {
                    w.frame(vec![]);
                    assert!(!egui::Popup::is_any_open(&w.ctx), "{mode:?} during hold");
                }
                w.frame(vec![pointer(end, false), egui::Event::PointerGone]);
                w.settle();
                assert!(!egui::Popup::is_any_open(&w.ctx), "{mode:?} after release");
                assert_eq!(w.editor.tool, Tool::Arrow);
                assert!(w.editor.toolbar_pins.iter().any(|name| name == "Text"));
            }
        }
    }

    #[test]
    fn toolbar_tap_cancels_after_a_swipe_or_an_interrupted_touch() {
        for cancel in [false, true] {
            let mut w = Workspace::new();
            w.dock = EditorDock::Magnetic;
            let at = w.center("Text");
            w.frame(vec![egui::Event::PointerMoved(at), pointer(at, true)]);
            if cancel {
                w.frame(vec![
                    egui::Event::Touch {
                        device_id: egui::TouchDeviceId(1),
                        id: egui::TouchId(1),
                        phase: egui::TouchPhase::Cancel,
                        pos: at,
                        force: None,
                    },
                    egui::Event::PointerGone,
                ]);
            } else {
                w.frame(vec![
                    egui::Event::PointerMoved(at + Vec2::Y * 45.),
                    egui::Event::PointerMoved(at),
                ]);
            }
            w.time += 1.;
            w.frame(vec![]);
            w.frame(vec![pointer(at, false)]);
            assert!(!egui::Popup::is_any_open(&w.ctx));
            assert_eq!(w.editor.tool, Tool::Arrow);
            w.click("Text");
            assert_eq!(w.editor.tool, Tool::Text);
        }
    }

    #[test]
    fn toolbar_right_click_never_opens_an_extra_menu_or_changes_the_tool() {
        for mode in EditorDock::ALL {
            let mut w = Workspace::new();
            w.dock = mode;
            for label in ["Text", "More tools", "Properties"] {
                w.right_click(label);
                assert!(!egui::Popup::is_any_open(&w.ctx), "{mode:?} {label}");
            }
            w.click("More tools");
            w.right_click("Pen");
            let nodes = w.settle().platform_output.accesskit_update.unwrap().nodes;
            assert!(!nodes.iter().any(|(_, n)| matches!(
                n.label(),
                Some("Pin this tool" | "Unpin this tool" | "Customize toolbar…")
            )));
            assert_eq!(w.editor.tool, Tool::Arrow);
            assert!(!w.editor.inspector.preferences.expanded);
            assert_eq!(w.editor.toolbar_pins, crate::editor::default_toolbar());
        }
    }

    #[test]
    fn toolbar_hold_on_non_tool_buttons_never_activates_them() {
        for label in ["More tools", "Properties"] {
            let mut w = Workspace::new();
            w.dock = EditorDock::Magnetic;
            let at = w.center(label);
            w.frame(vec![egui::Event::PointerMoved(at), pointer(at, true)]);
            w.time += 0.53;
            w.frame(vec![]);
            w.frame(vec![pointer(at, false), egui::Event::PointerGone]);
            assert!(!w.editor.inspector.preferences.expanded);
            assert_eq!(w.editor.dock_position(), Default::default());
            assert!(!egui::Popup::is_any_open(&w.ctx));
            w.open_toolbar_options();
            w.click("Dock Right");
            assert!(w.center("More tools").x > w.size.x - 80.);
        }
    }

    #[test]
    fn touch_with_small_drift_reaches_customize_in_every_layout() {
        for mode in EditorDock::ALL {
            let mut w = Workspace::new();
            w.dock = mode;
            let mouse = w.center("Select");
            let mut tap = |label: &str| {
                let at = w.center(label);
                let end = at + Vec2::Y * 8.;
                w.frame(vec![
                    egui::Event::PointerMoved(at),
                    pointer(at, true),
                    egui::Event::PointerMoved(end),
                    pointer(end, false),
                    egui::Event::PointerMoved(mouse),
                ]);
                w.settle();
            };
            tap("More tools");
            tap("Toolbar options…");
            tap("Customize toolbar…");
            assert!(w.editor.toolbar_customizer, "{mode:?}");
            assert_eq!(w.editor.dock_position(), Default::default());
            assert_eq!(w.editor.tool, Tool::Arrow);
            assert!(w.document.annotations.is_empty());
        }
    }

    #[test]
    fn more_tap_opens_options_without_moving_or_drawing() {
        for mode in [EditorDock::Magnetic, EditorDock::Floating] {
            let mut w = Workspace::new();
            w.dock = mode;
            w.open_toolbar_options();
            w.click("Customize toolbar…");
            assert!(w.editor.toolbar_customizer);
            assert_eq!(w.editor.dock_position(), Default::default());
            assert!(w.document.annotations.is_empty());
        }
    }

    #[test]
    fn more_switches_style_and_reset_preserves_other_positions() {
        let mut w = Workspace::new();
        w.dock = EditorDock::Magnetic;
        w.open_toolbar_options();
        w.click("Dock Right");
        assert!(w.center("More tools").x > w.size.x - 80.);
        let snapped = w.editor.dock_position();
        w.open_toolbar_options();
        w.click("Floating Dock");
        let more = w.center("More tools");
        let end = Pos2::new(320., 220.);
        w.frame(vec![egui::Event::PointerMoved(more), pointer(more, true)]);
        w.frame(vec![egui::Event::PointerMoved(end)]);
        w.time += 1.;
        w.frame(vec![]);
        w.frame(vec![pointer(end, false)]);
        assert!(!egui::Popup::is_any_open(&w.ctx));
        assert_ne!(w.editor.dock_position(), snapped);
        w.open_toolbar_options();
        w.click("Reset position");
        assert_eq!(w.editor.dock_position(), snapped);
        w.open_toolbar_options();
        w.click("Magnetic Dock");
        w.open_toolbar_options();
        w.click("Reset position");
        assert_eq!(w.editor.dock_position(), Default::default());
        assert!(!w.editor.inspector.preferences.expanded);
    }

    #[test]
    fn magnetic_dock_snaps_all_four_ways_and_keeps_controls_clear_of_canvas() {
        let mut w = Workspace::new();
        w.dock = EditorDock::Magnetic;
        let pins = w.editor.toolbar_pins.clone();
        let before = w.document.edit_state();
        for (name, side) in [("Left", 0), ("Bottom", 1), ("Right", 2), ("Top", 3)] {
            if side != 0 {
                w.open_toolbar_options();
                w.click(&format!("Dock {name}"));
            }
            let more = w.center("More tools");
            let end = w.center("Properties");
            let viewport =
                crate::canvas_zoom::viewport(&w.ctx, "annotation-canvas-scroll").unwrap();
            for label in ["Select", "Arrow", "Blur", "More tools", "Properties"] {
                let p = w.center(label);
                assert!(
                    Rect::from_min_size(Pos2::ZERO, w.size).contains(p),
                    "{name} {label} at {p:?}"
                );
                assert!(
                    match side {
                        0 => p.x < viewport.left(),
                        1 => p.y > viewport.bottom(),
                        2 => p.x > viewport.right(),
                        _ => p.y < viewport.top(),
                    },
                    "{name} {label} at {p:?} vs {viewport:?}"
                );
            }
            assert_eq!(more.x == end.x, side % 2 == 0);
            assert_eq!(more.y == end.y, side % 2 != 0);
        }
        w.click("More tools");
        w.frame(vec![egui::Event::Key {
            key: Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(w.center("More tools").x > w.size.x - 80.);
        w.click("Properties");
        let inspector = w.ctx.memory(|m| m.area_rect(Id::new(OVERLAY_ID))).unwrap();
        assert!(inspector.right() < w.center("Properties").x);
        w.click("Pin panel");
        assert!(
            w.center("Properties").x < w.center("Resize properties panel; double-click to fit").x
        );
        assert_eq!(w.editor.toolbar_pins, pins);
        assert_eq!(w.document.edit_state(), before);
        assert!(!w.history.can_undo());
    }

    #[test]
    fn dock_drag_never_paints_and_positions_survive_layout_switches_and_resize() {
        let mut w = Workspace::new();
        w.dock = EditorDock::Magnetic;
        let start = w.center("More tools");
        let end = Pos2::new(490., w.size.y - 15.);
        w.frame(vec![
            egui::Event::PointerMoved(start),
            pointer(start, true),
            egui::Event::PointerMoved(end),
            pointer(end, false),
        ]);
        assert!(w.center("More tools").y > w.size.y - 70.);
        let saved = w.editor.dock_position();
        w.dock = EditorDock::Floating;
        let start = w.center("More tools");
        let end = Pos2::new(370., 255.);
        w.frame(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
        w.frame(vec![egui::Event::PointerMoved(end)]);
        w.frame(vec![
            pointer(end, false),
            egui::Event::PointerMoved(Pos2::new(600., 320.)),
        ]);
        assert!(!egui::Popup::is_any_open(&w.ctx));
        assert!(w.center("More tools").distance(end) < 2.);
        assert_ne!(saved, w.editor.dock_position());
        w.dock = EditorDock::Magnetic;
        assert!(w.center("More tools").y > w.size.y - 70.);
        w.dock = EditorDock::Floating;
        assert!(w.center("More tools").distance(end) < 2.);
        w.size = Vec2::new(410., 290.);
        for label in ["Select", "More tools", "Properties"] {
            let p = w.center(label);
            assert!(
                Rect::from_min_size(Pos2::ZERO, w.size)
                    .shrink(12.)
                    .contains(p)
            );
        }
        assert!(w.document.annotations.is_empty());
        assert!(!w.history.can_undo());
    }

    #[test]
    fn docks_fit_short_workspaces_with_properties_and_preserve_saved_positions() {
        let mut w = Workspace::new();
        w.size = Vec2::new(755., 246.);
        w.editor.inspector = State::pinned(Panel::Styles);
        for theme in crate::appearance::WorkspaceStyle::ALL {
            crate::appearance::set_workspace(&w.ctx, theme, Default::default());
            for mode in [
                EditorDock::Magnetic,
                EditorDock::Floating,
                EditorDock::Focus,
            ] {
                w.dock = mode;
                let controls = w.settle().platform_output.accesskit_update.unwrap().nodes;
                let divider = w.center("Resize properties panel; double-click to fit").x;
                let stage = Rect::from_min_max(Pos2::ZERO, Pos2::new(divider, w.size.y));
                let bar = w
                    .ctx
                    .memory(|m| m.area_rect(Id::new(("editor-dock", false))))
                    .unwrap();
                assert!(
                    stage.contains_rect(bar),
                    "{theme:?} {mode:?} {bar:?} {stage:?}"
                );
                for name in ["Arrow", "More tools", "Properties"] {
                    // The Styles panel also has an Arrow control.
                    let in_bar = controls
                        .iter()
                        .filter(|(_, n)| n.label() == Some(name))
                        .filter_map(|(_, n)| n.bounds())
                        .any(|rect| {
                            bar.expand(1.).contains_rect(Rect::from_min_max(
                                Pos2::new(rect.x0 as f32, rect.y0 as f32),
                                Pos2::new(rect.x1 as f32, rect.y1 as f32),
                            ))
                        });
                    assert!(in_bar, "{theme:?} {mode:?} {name} missing from {bar:?}");
                }
            }
        }
        w.dock = EditorDock::Magnetic;
        w.open_toolbar_options();
        w.click("Dock Right");
        let position = w.editor.dock_position();
        let saved = serde_json::to_string(&position).unwrap();
        assert_eq!(
            serde_json::from_str::<crate::editor::DockPlacement>(&saved).unwrap(),
            position
        );
        assert_ne!(position, Default::default());
    }

    #[test]
    fn focus_dock_folds_for_drawing_and_returns_on_hover_or_tap() {
        let mut w = Workspace::new();
        w.dock = EditorDock::Focus;
        w.settle();
        let start = Pos2::new(312., 250.);
        w.frame(vec![egui::Event::PointerMoved(start)]);
        w.time += 1.;
        let tab = w.center("Show editor tools");
        w.frame(vec![egui::Event::PointerMoved(tab)]);
        w.click("Hide editor tools");
        w.click("Show editor tools");
        w.click("More tools");
        w.click("Pen");
        assert_eq!(w.editor.tool, Tool::Pen);
        w.center("Pen");
        let end = Pos2::new(412., 330.);
        w.frame(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
        w.frame(vec![egui::Event::PointerMoved(end)]);
        w.frame(vec![pointer(end, false)]);
        w.center("Show editor tools");
        assert_eq!(w.document.annotations.len(), 1);
        w.click("Show editor tools");
        w.click("Pen");
        assert_eq!(w.editor.tool, Tool::Area);
        assert_eq!(w.document.annotations.len(), 1);
    }

    #[test]
    fn dock_reclick_finishes_inline_typing_once_across_modes() {
        for dock in EditorDock::ALL {
            let mut w = Workspace::new();
            w.dock = dock;
            w.click("Text");
            w.click_canvas(Pos2::new(300., 350.));
            w.settle();
            w.frame(vec![egui::Event::Text("One caption".into())]);
            if dock == EditorDock::Focus {
                w.click("Show editor tools");
            } else if dock != EditorDock::Classic {
                w.click("More tools");
            }
            assert!(w.editor.text_dialog.is_some(), "{dock:?}");
            w.click("Text");
            assert!(w.editor.text_dialog.is_none(), "{dock:?}");
            assert_eq!(w.editor.tool, Tool::Area, "{dock:?}");
            assert_eq!(w.document.annotations[0].text, "One caption");
            assert!(w.history.undo(&mut w.document));
            assert!(w.document.annotations.is_empty());
        }
    }

    const PANEL_HELP: [(Panel, &str, &str, &str); 4] = [
        (
            Panel::Styles,
            "Selection",
            "Selection help",
            "Shape the region",
        ),
        (Panel::Layers, "Layers", "Layer help", "Group layers"),
        (Panel::Presets, "Presets", "Preset help", "Insert a preset"),
        (
            Panel::Effects,
            "Quick Effects",
            "Image effects help",
            "Style the whole image",
        ),
    ];

    #[test]
    fn panel_help_sits_beside_each_title_and_keeps_the_chosen_shape() {
        for style in crate::appearance::WorkspaceStyle::ALL {
            let mut w = Workspace::new();
            crate::appearance::set_workspace(&w.ctx, style, Default::default());
            w.click("Select");
            w.click("Ellipse");
            for (panel, heading, label, tip) in PANEL_HELP {
                w.choose_panel(panel);
                let help = w.center(label);
                let title = w
                    .settle()
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.job.text == heading => {
                            Some(Rect::from_min_size(t.pos, t.galley.size()))
                        }
                        _ => None,
                    })
                    .unwrap();
                assert!(
                    (help.y - title.center().y).abs() <= 2.,
                    "{style:?} {heading}"
                );
                assert!(
                    (12.0..=20.0).contains(&(help.x - title.right())),
                    "{style:?} {heading}"
                );
                w.click(label);
                assert!(
                    w.settle().shapes.iter().any(|s| matches!(
                        &s.shape, egui::Shape::Text(t) if t.galley.job.text == tip
                    )),
                    "{style:?} {heading}"
                );
                w.click(label);
                assert!(!egui::Popup::is_any_open(&w.ctx));
                assert!(w.editor.region_shape == crate::editor::RegionShape::Ellipse);
                assert!(!w.history.can_undo());
            }
        }
    }

    #[test]
    fn hiding_info_from_any_panel_hides_all_four_across_documents_and_restarts() {
        for (from, _, label, _) in PANEL_HELP {
            let mut w = Workspace::new();
            w.click("Select");
            w.click("Pin panel");
            w.choose_panel(from);
            w.editor.take_inspector_preferences_change();
            w.click(label);
            w.click("Hide all panel info icons");
            assert!(!egui::Popup::is_any_open(&w.ctx));
            let saved = w.editor.take_inspector_preferences_change().unwrap();
            assert!(saved.hide_info_icons && saved.pinned && saved.expanded);
            assert_eq!(saved.panel, from);
            let json = serde_json::to_string(&saved).unwrap();
            w.editor
                .set_inspector_preferences(serde_json::from_str(&json).unwrap());
            w.editor.reset();
            for (panel, _, label, _) in PANEL_HELP {
                w.choose_panel(panel);
                let nodes = w.settle().platform_output.accesskit_update.unwrap().nodes;
                assert!(
                    !nodes.iter().any(|(_, n)| n.label() == Some(label)),
                    "{from:?} → {label}"
                );
            }
            assert!(!w.history.can_undo());
        }
    }

    #[test]
    fn select_styles_keep_region_controls_after_clicking_outside_the_canvas() {
        for pinned in [false, true] {
            let mut w = Workspace::new();
            w.editor.reset_view_zoom(false);
            w.editor.zoom = 0.45;
            w.click("Select");
            if pinned {
                w.click("Pin panel");
            }
            w.click("Ellipse");
            let image =
                Rect::from_points(&w.source_quad().iter().map(|&(p, _)| p).collect::<Vec<_>>());
            let margin = image.left_center() + egui::vec2(-18., 40.);
            w.click_canvas(margin);
            w.choose_panel(Panel::Styles);
            let nodes = w.settle().platform_output.accesskit_update.unwrap().nodes;
            for label in [
                "Rectangle",
                "Ellipse",
                "Polygon",
                "Lasso",
                "Select all",
                "Deselect",
            ] {
                assert!(
                    nodes.iter().any(|(_, node)| node.label() == Some(label)),
                    "Missing {label} after margin click, pinned={pinned}"
                );
            }
            assert!(w.editor.region_shape == crate::editor::RegionShape::Ellipse);
            w.click("Polygon");
            w.click_canvas(image.left_center() + egui::vec2(80., 0.));
            assert_eq!(w.editor.region_vertices.len(), 1);
            assert!(!w.history.can_undo());
        }
    }

    #[test]
    fn polygon_actions_undo_one_point_and_enable_finish_at_three() {
        let mut w = Workspace::new();
        w.click("Select");
        w.click("Pin panel");
        w.click("Polygon");
        let polygon = w.center("Polygon");
        let finish_disabled = |w: &mut Workspace| {
            let nodes = w.settle().platform_output.accesskit_update.unwrap().nodes;
            let (_, finish) = nodes
                .iter()
                .find(|(_, n)| n.label() == Some("Finish"))
                .unwrap();
            finish.is_disabled()
        };
        let image = Rect::from_points(&w.source_quad().iter().map(|&(p, _)| p).collect::<Vec<_>>());
        let first = image.center() - Vec2::splat(60.);
        let second = first + Vec2::new(120., 0.);
        let third = first + Vec2::new(60., 120.);
        w.click_canvas(first);
        assert_eq!(polygon, w.center("Polygon"));
        w.click_canvas(second);
        assert!(finish_disabled(&mut w));
        w.click("Finish");
        assert_eq!(w.editor.region_vertices.len(), 2);
        assert!(w.editor.area.is_none());

        w.click_canvas(third);
        assert!(!finish_disabled(&mut w));
        w.click("Undo point");
        assert!(finish_disabled(&mut w));
        assert_eq!(w.editor.region_vertices.len(), 2);
        w.click_canvas(third);
        w.click("Finish");
        assert!(w.editor.region_vertices.is_empty());
        assert!(w.editor.area.is_some());
        assert_eq!(w.editor.area_mask.len(), 3);
        assert!(!w.history.can_undo());
    }

    #[test]
    fn more_rotates_the_selected_region_without_rotating_the_canvas() {
        let mut workspace = Workspace::new();
        workspace.editor.tool = Tool::Select;
        let image = Rect::from_points(
            &workspace
                .source_quad()
                .iter()
                .map(|&(p, _)| p)
                .collect::<Vec<_>>(),
        );
        let start = image.min + image.size() * egui::vec2(0.22, 0.30);
        let end = image.min + image.size() * egui::vec2(0.43, 0.42);
        workspace.frame(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
        workspace.frame(vec![egui::Event::PointerMoved(end), pointer(end, false)]);
        workspace.settle();
        assert!(workspace.editor.can_rotate_region());
        let before = workspace.document.edit_state();
        workspace.click("More tools");
        workspace.click("Rotate selection…");
        assert!(workspace.editor.inspector.is(Panel::Styles));
        assert!(workspace.editor.inspector.preferences.expanded);
        assert!(!workspace.editor.has_modal());
        workspace.click("Turn right 90°");
        assert_eq!(workspace.document.edit_state(), before);
        workspace.click("Apply rotation");
        assert_eq!(workspace.document.geometry.angle, 0);
        assert_eq!(workspace.document.annotations.len(), 1);
        assert_eq!(workspace.document.annotations[0].layer.area_angle, 90_000);
        assert!(workspace.history.undo(&mut workspace.document));
        assert_eq!(workspace.document.edit_state(), before);
    }

    #[test]
    fn canvas_rotation_properties_offer_both_alignment_controls_without_a_selection() {
        let mut workspace = Workspace::new();
        workspace.image_controls = true;
        workspace.click("Image tools · crop, resize, rotate");
        workspace.click("Rotate canvas…");
        assert!(workspace.editor.inspector.preferences.expanded);
        assert!(workspace.editor.area.is_none());
        let nodes = workspace
            .settle()
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes;
        for label in ["Align horizontally", "Align vertically", "Apply rotation"] {
            assert!(
                nodes.iter().any(|(_, node)| node.label() == Some(label)),
                "{label}"
            );
        }
    }

    fn pointer(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn ribbon_panels_pin_and_unpin_without_changing_artwork_or_overlay_canvas_geometry() {
        let mut workspace = Workspace::new();
        let before = workspace.document.edit_state();
        let original = workspace.source_quad();
        assert_eq!(original.len(), 4);
        let zoom = workspace.editor.zoom;
        assert!(
            egui::containers::panel::PanelState::load(&workspace.ctx, Id::new("inspector-rail"))
                .is_none()
        );
        assert!(!workspace.editor.inspector.preferences.expanded);
        for panel in Panel::ALL {
            workspace.choose_panel(panel);
            assert!(workspace.editor.inspector.preferences.expanded);
            assert!(workspace.editor.inspector.is(panel));
            assert_eq!(
                workspace.source_quad(),
                original,
                "{} moved/rescaled the canvas",
                panel.label()
            );
            assert_eq!(workspace.editor.zoom, zoom);
        }
        workspace.click("Pin panel");
        assert!(workspace.editor.inspector.preferences.pinned);
        assert_ne!(workspace.source_quad(), original);
        workspace.click("Close properties");
        assert!(!workspace.editor.inspector.preferences.expanded);
        assert_eq!(workspace.source_quad(), original);
        workspace.click("Properties");
        assert_eq!(
            workspace.editor.inspector.preferences,
            Preferences {
                panel: Panel::Effects,
                pinned: true,
                expanded: true,
                ..Default::default()
            }
        );
        workspace.click("Unpin panel");
        assert!(!workspace.editor.inspector.preferences.pinned);
        assert_eq!(workspace.source_quad(), original);
        workspace.click("Properties");
        assert!(!workspace.editor.inspector.preferences.expanded);
        assert!(workspace.editor.inspector.is(Panel::Effects));
        assert_eq!(workspace.source_quad(), original);
        assert_eq!(workspace.document.edit_state(), before);
        assert!(!workspace.history.can_undo());
    }

    #[test]
    fn inspector_header_switches_panels_in_one_row_when_floating_or_docked() {
        let mut workspace = Workspace::new();
        let before = workspace.document.edit_state();
        workspace.click("Properties");
        for pinned in [false, true] {
            let pin = if pinned { "Unpin panel" } else { "Pin panel" };
            let labels = Panel::ALL.map(|panel| format!("Show {} panel", panel.label()));
            let output = workspace.settle();
            let nodes = output.platform_output.accesskit_update.unwrap().nodes;
            let bounds = |label: &str| {
                nodes
                    .iter()
                    .find_map(|(_, node)| {
                        (node.label() == Some(label))
                            .then(|| node.bounds())
                            .flatten()
                    })
                    .unwrap_or_else(|| panic!("Missing header control {label}"))
            };
            let row = labels
                .iter()
                .map(|label| bounds(label))
                .chain([bounds(pin), bounds("Close properties")])
                .collect::<Vec<_>>();
            assert!(row.windows(2).all(|pair| pair[0].x1 <= pair[1].x0));
            let row_center = row[0].y0 + row[0].y1;
            assert!(
                row.iter()
                    .all(|rect| (rect.y0 + rect.y1 - row_center).abs() < 2.),
                "Header controls should share a vertical center: {row:?}"
            );

            let canvas = workspace.source_quad();
            for (panel, label) in Panel::ALL.into_iter().zip(labels) {
                workspace.click(&label);
                assert_eq!(
                    workspace.editor.inspector.preferences,
                    Preferences {
                        panel,
                        pinned,
                        expanded: true,
                        ..Default::default()
                    }
                );
                assert_eq!(workspace.source_quad(), canvas);
            }
            if !pinned {
                workspace.click("Pin panel");
            }
        }
        assert_eq!(workspace.document.edit_state(), before);
        assert!(!workspace.history.can_undo());
    }

    #[test]
    fn overlay_controls_and_fast_pen_input_do_not_reach_the_image_underneath() {
        let mut workspace = Workspace::new();
        workspace.click("Properties");
        let output = workspace.settle();
        let mut swatches: Vec<_> = output
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .iter()
            .filter_map(|(_, n)| {
                n.label()
                    .filter(|label| label.ends_with("quick style"))
                    .and_then(|_| n.bounds())
            })
            .collect();
        swatches.sort_by(|a, b| a.y0.total_cmp(&b.y0).then_with(|| a.x0.total_cmp(&b.x0)));
        assert_eq!(swatches.len(), 4);
        assert!(
            swatches[..4]
                .iter()
                .all(|r| (r.y0 - swatches[0].y0).abs() < 1.)
        );
        assert!(swatches.iter().all(|r| (r.y1 - r.y0 - 36.).abs() < 1.));
        let overlay = workspace
            .ctx
            .memory(|m| m.area_rect(Id::new("inspector-overlay")))
            .unwrap();
        assert!(
            swatches
                .iter()
                .all(|r| r.x0 >= f64::from(overlay.left()) && r.x1 <= f64::from(overlay.right()))
        );
        let before = workspace.document.edit_state();
        workspace.click("Arrow · Blue quick style");
        assert_eq!(workspace.editor.color, [40, 117, 219, 255]);
        assert_eq!(workspace.editor.stroke_width, 4.);
        assert_eq!(workspace.document.edit_state(), before);
        workspace.editor.activate_tool(Tool::Pen);
        workspace.settle();
        let overlay = workspace
            .ctx
            .memory(|memory| memory.area_rect(Id::new("inspector-overlay")))
            .unwrap();
        let start = overlay.min + Vec2::new(16., 16.);
        let end = start + Vec2::new(70., 0.);
        workspace.frame(vec![
            egui::Event::PointerMoved(start),
            pointer(start, true),
            egui::Event::PointerMoved(end),
            pointer(end, false),
        ]);
        assert_eq!(workspace.document.edit_state(), before);
        assert!(workspace.editor.gesture.is_none());
        assert!(!workspace.history.can_undo());
        workspace.editor.area = Some(Rect::from_min_size(egui::pos2(20., 20.), Vec2::splat(60.)));
        workspace.frame(vec![egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(!workspace.editor.inspector.preferences.expanded);
        assert!(
            workspace.editor.area.is_some(),
            "closing properties must not also deselect pixels"
        );
    }

    #[test]
    fn quick_style_tabs_save_apply_update_and_clear_without_resizing_the_canvas() {
        let mut workspace = Workspace::new();
        workspace.click("Properties");
        let image = workspace.source_quad();
        let artwork = workspace.document.edit_state();
        workspace.click("Quick styles 2");
        workspace.click("Arrow · Green quick style");
        let green = workspace.editor.color;
        let output = workspace.settle();
        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
        assert_eq!(
            nodes
                .iter()
                .filter(|(_, n)| n.label().is_some_and(|l| l.ends_with("quick style")))
                .count(),
            4
        );
        assert!(
            !nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Arrow · Red quick style"))
        );
        workspace.click("Quick styles 3");
        for slot in 1..=4 {
            workspace.click(&format!("Save current Arrow style {slot}"));
        }
        workspace.click("Quick styles 1");
        workspace.click("Arrow · Red quick style");
        let red = workspace.editor.color;
        workspace.click("Quick styles 3");
        workspace.click("Apply custom Arrow style 1");
        assert_eq!(workspace.editor.color, green);
        workspace.click("Quick styles 1");
        workspace.click("Arrow · Red quick style");
        workspace.click("Quick styles 3");
        workspace.right_click("Apply custom Arrow style 1");
        workspace.click("Update from current style");
        workspace.click("Apply custom Arrow style 2");
        assert_eq!(workspace.editor.color, green);
        workspace.click("Apply custom Arrow style 1");
        assert_eq!(workspace.editor.color, red);
        workspace.right_click("Apply custom Arrow style 1");
        workspace.click("Clear saved style");
        let output = workspace.settle();
        assert!(
            output
                .platform_output
                .accesskit_update
                .unwrap()
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Save current Arrow style 1"))
        );
        assert!(
            workspace
                .editor
                .custom_quick_styles(crate::document::AnnotationKind::Arrow)[0]
                .is_none()
        );
        assert!(workspace.editor.take_tool_preferences_change().is_some());
        assert_eq!(workspace.source_quad(), image);
        assert_eq!(workspace.document.edit_state(), artwork);
        assert!(!workspace.history.can_undo());
    }

    #[test]
    fn screenshot_tools_restore_docked_styles_after_closing_properties() {
        let mut w = Workspace::new();
        w.editor
            .set_inspector_preferences(crate::storage::Settings::default().editor_inspector);
        w.settle();
        for label in ["Text", "Arrow"] {
            w.click("Close properties");
            assert!(!w.editor.inspector.preferences.expanded);
            w.click(label);
            assert!(w.editor.inspector.preferences.expanded);
            assert!(w.editor.inspector.preferences.pinned);
            assert!(w.editor.inspector.is(Panel::Styles));
            assert!(w.center("Close properties").x > w.size.x * 0.7);
        }
        assert!(!w.history.can_undo());
    }

    #[test]
    fn styles_default_on_restore_and_document_reset_preserving_pin_and_tool_appearances() {
        let mut workspace = Workspace::new();
        workspace.click("Properties");
        workspace.click("Arrow · Blue quick style");
        workspace.choose_panel(Panel::Layers);
        workspace.click("Pin panel");
        let tools = workspace.editor.take_tool_preferences_change().unwrap();
        let inspector = workspace
            .editor
            .take_inspector_preferences_change()
            .unwrap();
        assert_eq!(
            inspector,
            Preferences {
                panel: Panel::Layers,
                pinned: true,
                expanded: true,
                ..Default::default()
            }
        );
        let settings = crate::storage::Settings {
            editor_tools: tools.clone(),
            editor_inspector: inspector,
            ..Default::default()
        };
        let restored: crate::storage::Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        let mut editor = EditorState::default();
        editor.set_tool_preferences(restored.editor_tools);
        editor.set_inspector_preferences(restored.editor_inspector);
        editor.reset();
        assert_eq!(
            editor.inspector.preferences,
            Preferences {
                panel: Panel::Styles,
                ..inspector
            }
        );
        assert_eq!(editor.tool_preferences, tools);
        editor.activate_tool(Tool::Arrow);
        assert_eq!(editor.color, [40, 117, 219, 255]);
        assert_eq!(editor.stroke_width, 4.);
        editor.inspector.close();
        editor.reset();
        assert_eq!(
            editor.take_inspector_preferences_change(),
            Some(Preferences {
                panel: Panel::Styles,
                expanded: false,
                ..inspector
            })
        );
        let legacy: crate::storage::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(
            legacy.editor_inspector,
            crate::storage::Settings::default().editor_inspector
        );
        assert!(legacy.editor_inspector.pinned && legacy.editor_inspector.expanded);
        let existing: Preferences =
            serde_json::from_str(r#"{"panel":"layers","pinned":true,"expanded":true}"#).unwrap();
        assert_eq!(existing, inspector);
    }

    #[test]
    fn each_panel_stays_inside_a_small_workspace_at_every_text_size() {
        for scale in [1., 1.15, 1.3] {
            let mut workspace = Workspace::new();
            // UI points shrink as the native text/UI scale grows.
            workspace.size = Vec2::new(980., 640.) / scale;
            for panel in Panel::ALL {
                workspace.editor.inspector.show(panel);
                workspace.settle();
                let rect = workspace
                    .ctx
                    .memory(|memory| memory.area_rect(Id::new("inspector-overlay")))
                    .unwrap();
                assert!(
                    Rect::from_min_size(Pos2::ZERO, workspace.size).contains_rect(rect),
                    "{panel:?}, {scale}: {rect:?}"
                );
                let output = workspace.settle();
                let nodes = output.platform_output.accesskit_update.unwrap().nodes;
                assert!(
                    nodes
                        .iter()
                        .any(|(_, n)| n.label() == Some("Close properties"))
                );
                assert!(nodes.iter().any(|(_, n)| n.label() == Some("Pin panel")));
            }
        }
    }
    #[test]
    fn narrow_ribbon_keeps_overflow_tools_and_all_panels_reachable() {
        let mut workspace = Workspace::new();
        workspace.size = Vec2::new(400., 640.);
        let output = workspace.settle();
        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
        let bounds = |label| {
            nodes
                .iter()
                .find_map(|(_, n)| (n.label() == Some(label)).then(|| n.bounds()).flatten())
                .unwrap()
        };
        assert!(bounds("Properties").x0 >= bounds("More tools").x1);
        assert!(bounds("Properties").x1 <= f64::from(workspace.size.x));
        assert!(!nodes.iter().any(|(_, n)| n.label() == Some("Fill")));
        workspace.click("More tools");
        workspace.click("Fill");
        assert_eq!(workspace.editor.tool, Tool::Fill);
        for (label, tool) in [("Pen", Tool::Pen), ("Magnify", Tool::Magnify)] {
            let output = workspace.settle();
            assert!(
                !output
                    .platform_output
                    .accesskit_update
                    .unwrap()
                    .nodes
                    .iter()
                    .any(|(_, n)| n.label() == Some(label))
            );
            workspace.click("More tools");
            workspace.click(label);
            assert_eq!(workspace.editor.tool, tool);
        }
        for panel in [Panel::Layers, Panel::Presets, Panel::Effects] {
            workspace.choose_panel(panel);
            assert!(workspace.editor.inspector.is(panel));
            assert!(workspace.editor.inspector.preferences.expanded);
        }
        workspace.choose_panel(Panel::Styles);
        assert!(workspace.editor.inspector.is(Panel::Styles));
        assert!(workspace.editor.inspector.preferences.expanded);
        workspace.click("Close properties");
        workspace.click("Properties");
        assert!(workspace.editor.inspector.is(Panel::Styles));
        assert!(workspace.editor.inspector.preferences.expanded);
    }

    #[test]
    fn unpinned_inspector_drags_without_moving_or_editing_the_canvas() {
        let mut workspace = Workspace::new();
        let before = workspace.document.edit_state();
        let canvas = workspace.source_quad();
        let overlay = |workspace: &Workspace| {
            workspace
                .ctx
                .memory(|m| m.area_rect(Id::new(OVERLAY_ID)))
                .unwrap()
        };
        let grip = |workspace: &Workspace| {
            workspace
                .ctx
                .read_response(Id::new(OVERLAY_ID).with("grip"))
                .unwrap()
                .rect
                .center()
        };
        workspace.click("Properties");
        workspace.click("Pin panel");
        assert_ne!(workspace.source_quad(), canvas);
        workspace.click("Unpin panel");
        let initial = overlay(&workspace);
        let start = grip(&workspace);
        let delta = Vec2::new(-330., 44.);
        let end = start + delta;
        workspace.frame(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
        assert_eq!(
            overlay(&workspace),
            initial,
            "pressing the grip must not move it"
        );
        workspace.frame(vec![egui::Event::PointerMoved(end)]);
        assert_eq!(overlay(&workspace), initial.translate(delta));
        workspace.frame(vec![pointer(end, false)]);
        assert_eq!(overlay(&workspace), initial.translate(delta));
        assert_eq!(workspace.source_quad(), canvas);

        workspace.click("Close properties");
        workspace.click("Properties");
        assert_eq!(overlay(&workspace), initial.translate(delta));

        let start = grip(&workspace);
        let end = egui::pos2(0., workspace.size.y - 1.);
        workspace.frame(vec![
            egui::Event::PointerMoved(start),
            pointer(start, true),
            egui::Event::PointerMoved(end),
            pointer(end, false),
        ]);
        workspace.settle();
        let moved = overlay(&workspace);
        assert!(moved.left() < initial.left() - 500.);
        assert!(moved.top() > initial.top() + delta.y);
        assert!(Rect::from_min_size(Pos2::ZERO, workspace.size).contains_rect(moved));
        assert!(workspace.editor.inspector.preferences.expanded);
        assert_eq!(workspace.source_quad(), canvas);
        assert_eq!(workspace.document.edit_state(), before);
        assert!(workspace.editor.gesture.is_none());
        assert!(!workspace.history.can_undo());
    }

    #[test]
    fn floating_annotation_controls_do_not_cover_the_open_inspector() {
        let mut workspace = Workspace::new();
        workspace.click("Properties");
        let mut arrow = workspace.editor.new_annotation(
            crate::document::AnnotationKind::Arrow,
            crate::document::Point { x: 950., y: 250. },
        );
        arrow.end = crate::document::Point { x: 1150., y: 400. };
        workspace.document.annotations.push(arrow);
        workspace.editor.select(Some(0), &workspace.document);
        workspace.settle();
        for offset in [None, Some(Vec2::ZERO)] {
            if let Some(offset) = offset {
                workspace.ctx.data_mut(|d| {
                    d.insert_temp(Id::new(OVERLAY_ID).with("position"), offset);
                });
                workspace.settle();
            }
            let (overlay, bar) = workspace.ctx.memory(|m| {
                (
                    m.area_rect(Id::new(OVERLAY_ID)).unwrap(),
                    m.area_rect(
                        Id::new("selected-object-properties")
                            .with(crate::document::AnnotationKind::Arrow as u8)
                            .with(1_usize),
                    )
                    .unwrap(),
                )
            });
            assert!(
                !bar.intersects(overlay),
                "Floating controls {bar:?} cover inspector {overlay:?}"
            );
        }
    }
    #[test]
    fn object_styles_shortcut_opens_styles_without_editing_or_deselecting() {
        for multiple in [false, true] {
            let mut w = Workspace::new();
            let mut arrow = w.editor.new_annotation(
                crate::document::AnnotationKind::Arrow,
                crate::document::Point { x: 200., y: 280. },
            );
            arrow.end = crate::document::Point { x: 500., y: 400. };
            w.document.annotations = vec![arrow.clone(), arrow];
            w.editor
                .set_selection(if multiple { vec![0, 1] } else { vec![0] }, &w.document);
            w.editor.inspector.select(Panel::Layers);
            w.editor.inspector.close();
            let before = w.document.edit_state();
            let selected = w.editor.selected_indices(&w.document);
            let color = w.editor.color;
            w.click("Open Styles");
            assert!(w.editor.inspector.is(Panel::Styles));
            assert!(w.editor.inspector.preferences.expanded);
            assert_eq!(w.editor.selected_indices(&w.document), selected);
            assert_eq!(w.editor.color, color);
            assert_eq!(w.document.edit_state(), before);
            assert!(!w.history.can_undo());
        }
    }

    #[test]
    fn customizer_reorders_unpinned_tools_and_overflow_uses_that_order() {
        let mut w = Workspace::new();
        w.editor.set_toolbar_order(Vec::new());
        w.open_toolbar_options();
        w.click("Customize toolbar…");
        w.click("Move Connected Arrows later");
        assert!(
            !w.editor
                .toolbar_pins
                .iter()
                .any(|v| v == "Connected Arrows")
        );
        w.editor.toolbar_customizer = false;
        w.click("More tools");
        let output = w.settle();
        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
        let top = |label| {
            nodes
                .iter()
                .find_map(|(_, n)| (n.label() == Some(label)).then(|| n.bounds()).flatten())
                .unwrap()
                .y0
        };
        assert!(top("Smart Erase / Repair") < top("Connected Arrows"));
        w.click("Connected Arrows");
        assert_eq!(w.editor.tool, Tool::ConnectedArrow);
    }
    #[test]
    fn canvas_resize_menu_repeats_steps_presets_and_opens_detailed_dialog_with_shortcut() {
        fn open_menu(w: &mut Workspace, group: &str) {
            w.frame(vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            w.settle();
            let quad = w.source_quad();
            let rect = quad.iter().fold(Rect::NOTHING, |r, (p, _)| {
                r.union(Rect::from_min_max(*p, *p))
            });
            let at = rect.center();
            for pressed in [true, false] {
                w.frame(vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Secondary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
            w.click(&format!("{group} submenu"));
        }
        let mut w = Workspace::new();
        w.editor.inspector.close();
        open_menu(&mut w, "Image");
        w.click("Increase image size by 10%");
        assert_eq!(w.document.output_size(), [1320, 880]);
        assert!(w.editor.fit, "quick resize must retain Fit mode");
        assert_eq!(w.editor.resize_feedback.unwrap().0, [1320, 880]);
        w.editor.fit = false;
        w.editor.zoom = 0.5;
        w.click("Increase image size by 10%");
        assert_eq!(w.document.output_size(), [1452, 968]);
        assert!(!w.editor.fit);
        assert_eq!(w.editor.zoom, 0.5, "manual zoom remains unchanged");
        assert_eq!(w.editor.resize_feedback.unwrap().0, [1452, 968]);
        w.click("Decrease image size by 10%");
        assert_eq!(w.document.output_size(), [1307, 871]);
        w.editor.resize_feedback.as_mut().unwrap().1 =
            std::time::Instant::now() - std::time::Duration::from_secs(1);
        w.settle();
        assert!(
            w.editor.resize_feedback.is_none(),
            "resize feedback disappears without changing the image"
        );
        for (label, size) in [
            // Each new dialog starts from the current output, including rounding.
            ("25%", [327, 218]),
            ("50%", [164, 109]),
            ("125%", [205, 136]),
            ("150%", [308, 204]),
            ("Set to original", [1200, 800]),
        ] {
            open_menu(&mut w, "Image");
            let menu = w.settle();
            assert!(
                !menu
                    .platform_output
                    .accesskit_update
                    .unwrap()
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Resize presets"))
            );
            w.click("Resize image…");
            let before = w.document.edit_state();
            w.click(label);
            assert_eq!(w.editor.resize.as_ref().unwrap().size, size);
            assert_eq!(w.document.edit_state(), before);
            w.click("Apply resize");
            assert!(w.editor.resize.is_none());
            assert_eq!(w.document.output_size(), size);
        }
        open_menu(&mut w, "Image");
        w.click("Resize image…");
        assert!(w.editor.resize.is_some());
        let before_cancel = w.document.edit_state();
        w.click("25%");
        w.click("Cancel");
        assert!(w.editor.resize.is_none());
        assert_eq!(w.document.edit_state(), before_cancel);
        // The icon groups share rows and retain their original actions.
        open_menu(&mut w, "Image");
        let output = w.settle();
        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
        let bounds = |label| {
            nodes
                .iter()
                .find_map(|(_, n)| (n.label() == Some(label)).then(|| n.bounds()).flatten())
                .unwrap()
        };
        for labels in [
            vec!["Rotate left", "Rotate right", "Rotate 180°"],
            vec!["Flip horizontal", "Flip vertical"],
        ] {
            let row = bounds(labels[0]);
            for label in &labels[1..] {
                assert!((bounds(label).y0 - row.y0).abs() < 1.0);
            }
        }
        for (label, turns) in [("Rotate left", 3), ("Rotate right", 0), ("Rotate 180°", 2)] {
            open_menu(&mut w, "Image");
            w.click(label);
            assert_eq!(w.document.geometry.quarter_turns, turns);
        }
        for label in ["Flip horizontal", "Flip vertical"] {
            open_menu(&mut w, "Image");
            let before = w.document.geometry;
            w.click(label);
            assert_ne!(w.document.geometry, before);
            assert!(w.history.undo(&mut w.document));
            assert_eq!(w.document.geometry, before);
        }
        let quad = w.source_quad();
        let rect = quad.iter().fold(Rect::NOTHING, |r, (p, _)| {
            r.union(Rect::from_min_max(*p, *p))
        });
        let at = rect.center();
        for pressed in [true, false] {
            w.frame(vec![egui::Event::PointerMoved(at), pointer(at, pressed)]);
        }
        let before = w.document.edit_state();
        w.frame(vec![egui::Event::Key {
            key: Key::R,
            physical_key: Some(Key::R),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                shift: true,
                ..egui::Modifiers::COMMAND
            },
        }]);
        assert!(w.editor.resize.is_some());
        assert_eq!(w.document.edit_state(), before);
        w.click("Cancel");
        w.document.annotations = vec![
            crate::markup_tests::object(AnnotationKind::Rectangle, [10., 10.], [60., 60.]),
            crate::markup_tests::object(AnnotationKind::Arrow, [80., 80.], [180., 160.]),
        ];
        w.history = EditHistory::new(w.document.edit_state());
        let before_selection = w.document.edit_state();
        open_menu(&mut w, "Select");
        w.click("Select all");
        assert!(w.editor.area.is_some());
        open_menu(&mut w, "Select");
        w.click("Select all annotations");
        assert_eq!(w.editor.selected_indices(&w.document), vec![0, 1]);
        assert!(w.editor.area.is_none());
        // Use the active selection from the Image tools button. Right-clicking
        // empty space on the canvas instead targets the image.
        w.image_controls = true;
        w.click("Image tools · crop, resize, rotate");
        w.click("Select submenu");
        w.click("Deselect");
        assert!(w.editor.selected_indices(&w.document).is_empty());
        assert!(w.editor.area.is_none());
        assert_eq!(w.document.edit_state(), before_selection);
        assert!(!w.history.can_undo());
    }
    #[test]
    fn image_history_buttons_and_shortcuts_work_after_controls_and_preserve_modal_drafts() {
        fn key(w: &mut Workspace, redo: bool) {
            let modifiers = egui::Modifiers {
                shift: redo,
                ..egui::Modifiers::COMMAND
            };
            for pressed in [true, false] {
                w.frame(vec![egui::Event::Key {
                    key: Key::Z,
                    physical_key: Some(Key::Z),
                    pressed,
                    repeat: false,
                    modifiers,
                }]);
            }
            w.settle();
        }
        let mut w = Workspace::new();
        w.image_controls = true;
        w.settle();
        let initial = w.document.edit_state();
        w.click("Image tools · crop, resize, rotate");
        w.click("Rotate right");
        let rotated = w.document.edit_state();
        assert_eq!(rotated.geometry.quarter_turns, 1);
        w.history.mark_saved(&rotated);
        key(&mut w, false);
        assert_eq!(w.document.edit_state(), initial);
        key(&mut w, true);
        assert_eq!(w.document.edit_state(), rotated);
        w.click("Undo");
        assert_eq!(w.document.edit_state(), initial);
        w.click("Redo");
        assert_eq!(w.document.edit_state(), rotated);
        w.click("Fit canvas to window");
        key(&mut w, false);
        assert_eq!(
            w.document.edit_state(),
            initial,
            "toolbar focus must not block image undo"
        );
        key(&mut w, true);
        w.click("Image tools · crop, resize, rotate");
        w.click("Resize image…");
        w.click("50%");
        key(&mut w, false);
        assert_eq!(
            w.document.edit_state(),
            rotated,
            "a modal draft owns its keyboard input"
        );
        assert_eq!(w.editor.resize.as_ref().unwrap().size, [400, 600]);
        w.click("Cancel");
        w.click("Undo");
        assert_eq!(w.document.edit_state(), initial);
    }
}
