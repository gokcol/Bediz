//! Configure the scroll while the selection is still frozen. Only the Start
//! button hands a plan to the sampling worker, including for async windows.
use super::*;
use crate::appearance::Icon;
use crate::capture_panel::{CaptureLook, apply_look};

#[path = "scroll_edge_editor.rs"]
mod edge_editor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ScrollPlan {
    Auto(ScrollDirection, ScrollSpeed),
    Manual(ScrollMode),
    AutoGrid(GridConfig, ScrollSpeed),
    Fixed {
        direction: ScrollDirection,
        auto_speed: Option<ScrollSpeed>,
        edges: FixedEdges,
        view: (u32, u32),
    },
}

impl ScrollPlan {
    pub(super) fn mode(self) -> ScrollMode {
        match self {
            Self::Manual(mode) => mode,
            Self::AutoGrid(config, _) => ScrollMode::Grid(config),
            Self::Auto(d, _) | Self::Fixed { direction: d, .. } if d.horizontal() => {
                ScrollMode::Horizontal
            }
            Self::Auto(..) | Self::Fixed { .. } => ScrollMode::Vertical,
        }
    }

    pub(super) fn direction(self) -> Option<ScrollDirection> {
        match self {
            Self::Auto(d, _) => Some(d),
            Self::AutoGrid(..) => Some(ScrollDirection::Right),
            Self::Fixed {
                direction,
                auto_speed,
                ..
            } => auto_speed.map(|_| direction),
            Self::Manual(_) => None,
        }
    }

    pub(super) fn speed(self) -> ScrollSpeed {
        match self {
            Self::Auto(_, speed) => speed,
            Self::AutoGrid(_, speed) => speed,
            Self::Fixed { auto_speed, .. } => auto_speed.unwrap_or_default(),
            Self::Manual(_) => ScrollSpeed::Balanced,
        }
    }
    pub(super) fn edges(self, size: (u32, u32)) -> FixedEdges {
        match self {
            Self::Fixed { edges, view, .. } => edges.scaled(view, size),
            _ => FixedEdges::default(),
        }
    }
}

pub(in crate::app) struct ScrollSetup {
    automatic: bool,
    direction: ScrollDirection,
    speed: ScrollSpeed,
    grid: bool,
    grid_speed: ScrollSpeed,
    config: GridConfig,
    fixed: bool,
    fine_tune: bool,
    view: (u32, u32),
    editor: Option<edge_editor::Editor>,
}

impl ScrollSetup {
    pub(super) fn plan(&self) -> ScrollPlan {
        let edges = self.edges();
        if self.grid {
            let config = GridConfig { edges };
            return if self.automatic {
                ScrollPlan::AutoGrid(config, self.grid_speed)
            } else {
                ScrollPlan::Manual(ScrollMode::Grid(config))
            };
        }
        if edges != FixedEdges::default() {
            return ScrollPlan::Fixed {
                direction: self.direction,
                auto_speed: self.automatic.then_some(self.speed),
                edges,
                view: self.view,
            };
        }
        let automatic = ScrollPlan::Auto(self.direction, self.speed);
        if self.automatic {
            automatic
        } else {
            ScrollPlan::Manual(automatic.mode())
        }
    }

    fn edges(&self) -> FixedEdges {
        if self.fixed {
            self.marked_edges()
        } else {
            FixedEdges::default()
        }
    }

    fn marked_edges(&self) -> FixedEdges {
        let mut edges = self.config.edges;
        if !self.grid {
            if self.direction.horizontal() {
                edges.top = 0;
                edges.bottom = 0;
            } else {
                edges.left = 0;
                edges.right = 0;
            }
        }
        edges
    }

    pub(super) fn cancel_marking(&mut self) -> bool {
        self.editor.take().is_some()
    }

    pub(super) fn mark_edges(
        &mut self,
        ctx: &egui::Context,
        texture: egui::TextureId,
        rect: Rect,
        look: &CaptureLook,
    ) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        match editor.show(ctx, texture, rect, look) {
            edge_editor::Action::Editing => return true,
            edge_editor::Action::Apply(edges) => {
                // A single-direction edit must not erase the other pair of
                // guides when switching back to Panorama.
                let saved = &mut self.config.edges;
                if self.grid || self.direction.horizontal() {
                    saved.left = edges.left;
                    saved.right = edges.right;
                }
                if self.grid || !self.direction.horizontal() {
                    saved.top = edges.top;
                    saved.bottom = edges.bottom;
                }
                self.fixed = *saved != FixedEdges::default();
            }
            edge_editor::Action::Cancel => {}
        }
        self.editor = None;
        ctx.request_repaint();
        true
    }

    pub(super) fn paint_guides(&self, painter: &egui::Painter, rect: Rect) {
        let edges = self.edges();
        let FixedEdges {
            left,
            right,
            top,
            bottom,
        } = edges;
        let dx = rect.width() / self.view.0.max(1) as f32;
        let dy = rect.height() / self.view.1.max(1) as f32;
        let ink = Color32::from_rgb(71, 239, 207);
        let guide = |a: Pos2, b: Pos2, corner: Pos2| {
            painter.rect_filled(Rect::from_two_pos(a, corner), 0, ink.gamma_multiply(0.18));
            painter.line_segment([a, b], Stroke::new(3_f32, Color32::from_black_alpha(175)));
            painter.line_segment([a, b], Stroke::new(1.5_f32, ink));
        };
        for (n, x, corner) in [
            (left, rect.left() + left as f32 * dx, rect.left_bottom()),
            (right, rect.right() - right as f32 * dx, rect.right_bottom()),
        ] {
            if n > 0 {
                guide(
                    Pos2::new(x, rect.top()),
                    Pos2::new(x, rect.bottom()),
                    corner,
                );
            }
        }
        for (n, y, corner) in [
            (top, rect.top() + top as f32 * dy, rect.right_top()),
            (
                bottom,
                rect.bottom() - bottom as f32 * dy,
                rect.right_bottom(),
            ),
        ] {
            if n > 0 {
                guide(
                    Pos2::new(rect.left(), y),
                    Pos2::new(rect.right(), y),
                    corner,
                );
            }
        }
    }
}

fn direction_label(direction: ScrollDirection) -> (&'static str, Icon) {
    match direction {
        ScrollDirection::Down => ("Down", Icon::Down),
        ScrollDirection::Up => ("Up", Icon::Up),
        ScrollDirection::Right => ("Right", Icon::Forward),
        ScrollDirection::Left => ("Left", Icon::Back),
    }
}

fn action_button(
    ui: &mut egui::Ui,
    width: f32,
    icon: Icon,
    label: &str,
    primary: bool,
    look: &CaptureLook,
) -> egui::Response {
    let p = look.palette;
    let color = if primary { Color32::WHITE } else { p.ink };
    let font = egui::FontId::proportional(14.);
    let text = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let button = egui::Button::new("").corner_radius(8);
    let button = if primary {
        button.fill(p.accent)
    } else {
        button
    };
    let response = ui.add_sized([width, 36.], button);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let center = response.rect.center();
    let gap = if width >= text.size().x + 32. {
        24.
    } else {
        0.
    };
    let x = center.x - (text.size().x + gap) * 0.5;
    if gap > 0. {
        appearance::icon(ui.painter(), Pos2::new(x + 8., center.y), icon, color, 16.);
    }
    ui.painter().galley(
        Pos2::new(x + gap, center.y - text.size().y * 0.5),
        text,
        color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn setup(
    button: &egui::Response,
    look: &CaptureLook,
    state: &mut Option<ScrollSetup>,
    speed: ScrollSpeed,
    region: bool,
    view: Option<selection::PixelRect>,
) -> Option<ScrollPlan> {
    if !button.enabled() {
        *state = None;
    } else if button.clicked() {
        *state = state.is_none().then_some(ScrollSetup {
            automatic: !cfg!(mac_app_store),
            direction: ScrollDirection::Down,
            speed,
            grid: false,
            grid_speed: if speed == ScrollSpeed::Fast {
                ScrollSpeed::Balanced
            } else {
                speed
            },
            config: GridConfig::default(),
            editor: None,
            fixed: false,
            fine_tune: false,
            view: (0, 0),
        });
    }
    let setup = state.as_mut()?;
    setup.grid &= region;
    setup.view = view.map_or((0, 0), |r| (r.width, r.height));
    let mut open = true;
    let mut start = None;
    let p = look.palette;
    let width = (button.ctx.content_rect().width() - 48.).clamp(230., 400.);
    // A combo list can extend outside the card. Its selection click must
    // never dismiss the setup or pass through to the underlying selection.
    let behavior = if egui::Popup::is_any_open(&button.ctx) {
        egui::PopupCloseBehavior::IgnoreClicks
    } else {
        egui::PopupCloseBehavior::CloseOnClickOutside
    };
    egui::Popup::from_response(button)
        .open_bool(&mut open)
        .gap(8.)
        .close_behavior(behavior)
        .width(width + 30.)
        .frame(
            egui::Frame::popup(&button.ctx.style())
                .fill(p.paper)
                .stroke(Stroke::new(1_f32, p.border))
                .inner_margin(14)
                .corner_radius(14),
        )
        .show(|ui| {
            apply_look(ui, look);
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::new(8., 8.);
            ui.spacing_mut().interact_size.y = 30.;
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.), egui::Sense::hover());
                appearance::gradient(ui.painter(), rect, 8., p.accent_top, p.accent);
                appearance::icon(
                    ui.painter(),
                    rect.center(),
                    Icon::ScrollCapture,
                    Color32::WHITE,
                    18.,
                );
                ui.label(egui::RichText::new("Scroll capture").strong().size(17.));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if capture_icon(ui, "Back to selection", Icon::Close, false).clicked() {
                        ui.close();
                    }
                });
            });
            if !cfg!(mac_app_store) {
                choice_row(
                    ui,
                    "Type",
                    &mut setup.automatic,
                    &[
                        (true, "Auto", Some(Icon::Effects), "Bediz scrolls for you"),
                        (
                            false,
                            "Manual",
                            Some(Icon::Mouse),
                            "Use your mouse or trackpad",
                        ),
                    ],
                    p,
                );
            }
            if region {
                choice_row(
                    ui,
                    "Mode",
                    &mut setup.grid,
                    &[
                        (
                            false,
                            "Single direction",
                            Some(Icon::Down),
                            "Scroll vertically or horizontally",
                        ),
                        (
                            true,
                            "Panorama",
                            Some(Icon::Fit),
                            "Capture across and down in one image",
                        ),
                    ],
                    p,
                );
            }
            let (label, icon) = if setup.grid {
                panorama_options(ui, setup, look);
                ("Start panorama".to_owned(), Icon::Fit)
            } else if setup.automatic {
                let (name, icon) = direction_label(setup.direction);
                ui.columns(2, |columns| {
                    let ui = &mut columns[0];
                    ui.spacing_mut().item_spacing.y = 4.;
                    ui.small("Direction");
                    let dir = egui::ComboBox::from_id_salt("scroll-direction")
                        .popup_style(crate::capture_panel::popup_style(ui))
                        .width(ui.available_width())
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            crate::capture_panel::menu_hint(
                                ui,
                                "Direction",
                                "Choose which way to scroll.",
                            );
                            for d in [
                                ScrollDirection::Down,
                                ScrollDirection::Up,
                                ScrollDirection::Right,
                                ScrollDirection::Left,
                            ] {
                                let (name, icon) = direction_label(d);
                                if crate::capture_panel::capture_menu_item(
                                    ui,
                                    name,
                                    setup.direction == d,
                                    p,
                                    |painter, at, ink| {
                                        appearance::icon(painter, at, icon, ink, 15.);
                                    },
                                )
                                .clicked()
                                {
                                    setup.direction = d;
                                    ui.close();
                                }
                            }
                        });
                    dir.response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::ComboBox,
                            true,
                            "Scroll direction",
                        )
                    });
                    speed_menu(&mut columns[1], &mut setup.speed, false);
                });
                ui.small(if setup.speed == ScrollSpeed::Fast {
                    "Fast moves one way. Check the preview for gaps."
                } else {
                    "Bediz scrolls for you. Choose Done to stop."
                });
                (format!("Start scrolling {}", name.to_lowercase()), icon)
            } else {
                let mut mode = setup.plan().mode();
                if choice_row(
                    ui,
                    "Direction",
                    &mut mode,
                    &[
                        (
                            ScrollMode::Vertical,
                            "Vertical",
                            Some(Icon::ScrollVertical),
                            "Scroll down",
                        ),
                        (
                            ScrollMode::Horizontal,
                            "Horizontal",
                            Some(Icon::Panorama),
                            "Pan left or right",
                        ),
                    ],
                    p,
                ) {
                    setup.direction = if mode == ScrollMode::Vertical {
                        ScrollDirection::Down
                    } else {
                        ScrollDirection::Right
                    };
                }
                ui.small(if setup.direction.horizontal() {
                    "Pan left or right slowly. Keep the same rows visible."
                } else {
                    "Scroll down slowly with your mouse or trackpad."
                });
                ("Start manual capture".to_owned(), Icon::Mouse)
            };
            ui.separator();
            let valid = fixed_options(ui, setup, look);
            let key=egui::Id::new("review-scroll-joins");
            let mut review=ui.ctx().data(|d|d.get_temp::<bool>(key)).unwrap_or_default();
            if ui.checkbox(&mut review,"Review joins before saving").hover_hint("Inspect seams and remove repeated strips. Remembers this choice until you quit.").changed(){
                ui.ctx().data_mut(|d|d.insert_temp(key,review));
            }
            if ui
                .add_enabled_ui(valid, |ui| {
                    action_button(ui, width, icon, &label, true, look)
                })
                .inner
                .clicked()
            {
                start = Some(setup.plan());
                ui.close();
            }
        });
    if !open || start.is_some() {
        *state = None;
    }
    start
}

fn choice_row<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    choices: &[(T, &str, Option<Icon>, &str)],
    p: appearance::Palette,
) -> bool {
    if ui.available_width() < 340. {
        ui.small(label);
        let compact: Vec<_> = choices
            .iter()
            .map(|&(v, text, _, hint)| (v, text, None, hint))
            .collect();
        return appearance::segmented_track(ui, label, value, &compact, p, true);
    }
    ui.horizontal(|ui| {
        ui.add_sized(
            [72., 28.],
            egui::Label::new(egui::RichText::new(label).size(13.)).halign(egui::Align::Min),
        );
        appearance::segmented_track(ui, label, value, choices, p, true)
    })
    .inner
}

fn speed_menu(ui: &mut egui::Ui, speed: &mut ScrollSpeed, panorama: bool) {
    ui.spacing_mut().item_spacing.y = 4.;
    ui.small("Speed");
    let menu = egui::ComboBox::from_id_salt(("scroll-speed", panorama))
        .popup_style(crate::capture_panel::popup_style(ui))
        .width(ui.available_width())
        .selected_text(speed.label())
        .show_ui(ui, |ui| {
            crate::capture_panel::menu_hint(
                ui,
                "Speed",
                if panorama {
                    "Panorama turns at each edge. Fast is one way only."
                } else {
                    "All speeds keep full resolution."
                },
            );
            for choice in ScrollSpeed::ALL {
                if panorama && choice == ScrollSpeed::Fast {
                    continue;
                }
                if ui
                    .selectable_value(speed, choice, choice.label())
                    .hover_hint(choice.hint())
                    .clicked()
                {
                    ui.close();
                }
            }
        });
    menu.response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Scroll speed")
    });
}

fn panorama_options(ui: &mut egui::Ui, setup: &mut ScrollSetup, look: &CaptureLook) {
    let p = look.palette;
    egui::Frame::NONE
        .fill(p.paper.lerp_to_gamma(p.accent, 0.08))
        .corner_radius(10)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.available_width() >= 300. {
                    let (map, _) = ui.allocate_exact_size(Vec2::new(66., 54.), egui::Sense::hover());
                    panorama_route(ui.painter(), map, p);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.;
                    ui.strong("Start at the top left");
                    let hint = if setup.automatic {
                        "Bediz scrolls right. Choose Set right edge at the last column, then Finish at the last row."
                    } else {
                        "Scroll right and choose Set right edge at the last column. Follow the arrows, then choose Finish at the last row."
                    };
                    ui.add(egui::Label::new(egui::RichText::new(hint).size(12.).color(p.ink)).wrap());
                });
            });
        });
    if setup.automatic {
        speed_menu(ui, &mut setup.grid_speed, true);
    }
}

// Show the path, without implying a predetermined number of tiles.
fn panorama_route(painter: &egui::Painter, rect: Rect, p: appearance::Palette) {
    let r = rect.shrink(6.);
    let stroke = Stroke::new(2_f32, p.accent);
    let path = vec![
        r.left_top(),
        r.right_top(),
        r.right_center(),
        r.left_center(),
        r.left_bottom(),
        r.right_bottom(),
    ];
    painter.add(egui::Shape::line(path, stroke));
    painter.circle_filled(r.left_top(), 4., p.accent);
    for (at, dx) in [
        (r.center_top(), 5.),
        (r.center(), -5.),
        (r.right_bottom(), 5.),
    ] {
        for dy in [-4., 4.] {
            painter.line_segment([at, at + Vec2::new(-dx, dy)], stroke);
        }
    }
}

fn fixed_options(ui: &mut egui::Ui, setup: &mut ScrollSetup, look: &CaptureLook) -> bool {
    let horizontal = setup.direction.horizontal();
    let label = if setup.grid {
        "Keep frozen rows and columns"
    } else if horizontal {
        "Keep side columns"
    } else {
        "Keep headers and footers"
    };
    let marked = setup.marked_edges();
    let wide = ui.available_width() >= 356.;
    let mark = |ui: &mut egui::Ui, setup: &mut ScrollSetup| {
        let min = setup.plan().mode().minimum_size();
        let enabled = setup.view.0 >= min.0 && setup.view.1 >= min.1;
        if ui
            .add_enabled_ui(enabled, |ui| {
                action_button(ui, 132., Icon::Scan, "Mark visually", false, look)
            })
            .inner
            .hover_hint("Draw around the part that scrolls. Shaded edges appear once.")
            .clicked()
        {
            setup.editor = Some(edge_editor::Editor::new(
                setup.view,
                setup.plan().mode(),
                marked,
            ));
            ui.ctx().request_repaint();
        }
    };
    ui.horizontal(|ui| {
        if marked == FixedEdges::default() {
            let (pin, _) = ui.allocate_exact_size(Vec2::splat(16.), egui::Sense::hover());
            appearance::icon(
                ui.painter(),
                pin.center(),
                Icon::Pin,
                look.palette.ginger,
                15.,
            );
            ui.label(egui::RichText::new(label).size(13.));
        } else {
            ui.checkbox(&mut setup.fixed, egui::RichText::new(label).size(13.))
                .hover_hint("Use the marked areas in this capture");
        }
        if wide {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                mark(ui, setup)
            });
        }
    });
    if !wide {
        mark(ui, setup);
    }
    ui.horizontal(|ui| {
        let sides = [
            ("Top", marked.top),
            ("Bottom", marked.bottom),
            ("Left", marked.left),
            ("Right", marked.right),
        ];
        let summary = if marked == FixedEdges::default() {
            "Include each only once".to_owned()
        } else if !setup.fixed {
            "Off".to_owned()
        } else {
            sides
                .iter()
                .filter_map(|(name, n)| (*n > 0).then_some(*name))
                .collect::<Vec<_>>()
                .join(" · ")
        };
        ui.small(summary);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .selectable_label(setup.fine_tune, egui::RichText::new("Fine-tune").size(12.))
                .hover_hint("Adjust the fixed areas in pixels")
                .clicked()
            {
                setup.fine_tune = !setup.fine_tune;
            }
        });
    });
    if setup.fine_tune {
        let edges = &mut setup.config.edges;
        let mut pair = |a: &str, b: &str, first: &mut u32, last: &mut u32, span: u32| {
            ui.columns(2, |columns| {
                for (ui, (label, n)) in columns.iter_mut().zip([(a, first), (b, last)]) {
                    ui.horizontal(|ui| {
                        ui.small(label);
                        if ui
                            .add(
                                egui::DragValue::new(n)
                                    .range(0..=span.saturating_sub(1))
                                    .suffix(" px")
                                    .speed(1.),
                            )
                            .changed()
                        {
                            setup.fixed = true;
                        }
                    });
                }
            });
        };
        if setup.grid || !horizontal {
            pair(
                "Top",
                "Bottom",
                &mut edges.top,
                &mut edges.bottom,
                setup.view.1,
            );
        }
        if setup.grid || horizontal {
            pair(
                "Left",
                "Right",
                &mut edges.left,
                &mut edges.right,
                setup.view.0,
            );
        }
    }
    let mode = setup.plan().mode();
    let result = if let ScrollMode::Grid(config) = mode {
        config.validate(setup.view)
    } else {
        let (w, h) = setup.edges().body(setup.view);
        let min = mode.minimum_size();
        if setup.fixed && (w < min.0 || h < min.1) {
            Err("Leave more space between the fixed edges.")
        } else {
            Ok(())
        }
    };
    if let Err(message) = result {
        ui.colored_label(look.palette.ginger, message);
        return false;
    }
    true
}

#[derive(Default)]
pub(super) struct Actions {
    pub finish: bool,
    pub cancel: bool,
}

pub(super) const PAUSE_MESSAGE: &str = "Resume to continue, or choose Done to keep the preview.";

pub(super) struct BarLayout {
    pub controls: Rect,
    pub preview: Rect,
    pub expand_down: bool,
}

fn notice(session: &ScrollSession) -> Option<&str> {
    if session.single_frame_warning {
        if session.grid_progress.is_some() {
            return Some(&session.message);
        }
        return Some("Only the first view was captured. Resume or keep it.");
    }
    (session.paused && !session.finish_requested && session.message != PAUSE_MESSAGE)
        .then_some(session.message.as_str())
}

pub(super) fn layout(screen: Rect, selected: Rect, session: &ScrollSession) -> BarLayout {
    // Anchor the actual button row, even when pausing adds another row.
    // Reserve expansion space only for preview placement, never as an
    // invisible window that could intercept scrolling in the document.
    let width = (screen.width() - 16.).clamp(1., 506.);
    let height = if width < 392. { 100. } else { 58. };
    let size = Vec2::new(width, height);
    let bar = Rect::from_min_size(controls_position(screen, selected, size), size);
    let expand_down = bar.top() - screen.top() < 94.;
    let expand = |extra| {
        let mut rect = bar;
        if expand_down {
            rect.max.y += extra;
        } else {
            rect.min.y -= extra;
        }
        rect
    };
    let extra = if !session.paused || session.finish_requested {
        0.
    } else if notice(session).is_some() {
        86.
    } else {
        44.
    };
    let reserved = expand(86.);
    let mut preview_size = match session.mode {
        ScrollMode::Grid(_) => Vec2::new(248., 186.),
        ScrollMode::Horizontal => Vec2::new(264., 132.),
        ScrollMode::Vertical => Vec2::new(148., 224.),
    };
    // Keep an 8-point display inset plus clearance from the expanded bar.
    let room = (reserved.top() - screen.top()).max(screen.bottom() - reserved.bottom()) - 18.;
    preview_size.y = preview_size.y.min(room.max(80.));
    preview_size.x = preview_size.x.min(width);
    BarLayout {
        controls: expand(extra),
        preview: scroll_preview_rect(screen, selected, reserved, preview_size),
        expand_down,
    }
}

fn command(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    icon: Icon,
    key: &str,
    look: &CaptureLook,
) -> egui::Response {
    let p = look.palette;
    let primary = key == "Enter";
    let ink = if primary { Color32::WHITE } else { p.ink };
    let response = ui.add_sized([width, 40.], egui::Button::new("").corner_radius(9));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let rect = response.rect;
    let painter = ui.painter();
    if primary {
        let top = p
            .accent
            .lerp_to_gamma(p.accent_top, if response.hovered() { 0.8 } else { 0.38 });
        appearance::gradient(painter, rect, 9., top, p.accent);
    }
    if key == "Esc" {
        appearance::icon(painter, rect.center(), icon, p.muted, 17.);
    } else {
        let text = painter.layout_no_wrap(label.into(), egui::FontId::proportional(13.), ink);
        let shortcut = painter.layout_no_wrap(key.into(), egui::FontId::proportional(11.), ink);
        let gap = if width >= text.size().x + 34. {
            23.
        } else {
            0.
        };
        let cap = if width >= text.size().x + gap + shortcut.size().x + 32. {
            shortcut.size().x + 17.
        } else {
            0.
        };
        let mid = rect.center().y;
        let x = rect.center().x - (gap + text.size().x + cap) * 0.5;
        if gap > 0. {
            appearance::icon(painter, Pos2::new(x + 8., mid), icon, ink, 16.);
        }
        painter.galley(Pos2::new(x + gap, mid - text.size().y * 0.5), text, ink);
        if cap > 0. {
            let at = Pos2::new(rect.right() - (x - rect.left()) - (cap - 7.) * 0.5, mid);
            painter.rect_filled(
                Rect::from_center_size(at, Vec2::new(cap - 7., 19.)),
                4,
                ink.gamma_multiply(0.12),
            );
            painter.galley(at - shortcut.size() * 0.5, shortcut, ink);
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn paint_preview(
    painter: &egui::Painter,
    rect: Rect,
    session: &ScrollSession,
    look: &CaptureLook,
) {
    let Some(texture) = &session.texture else {
        return;
    };
    let size = session.grid_progress.map_or_else(
        || texture.size_vec2(),
        |g| Vec2::new(g.size.0 as f32, g.size.1 as f32),
    );
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    let frame = Rect::from_center_size(rect.center(), size * scale);
    let mut marker = None;
    if let (Some(progress), ScrollMode::Grid(config)) = (session.grid_progress, session.mode) {
        painter.rect_filled(frame, 2, look.palette.border);
        let view = (session.rect.width, session.rect.height);
        if progress.direction.is_some() {
            let viewport = Rect::from_min_size(
                frame.min + Vec2::new(progress.origin.0 as f32, progress.origin.1 as f32) * scale,
                Vec2::new(view.0 as f32, view.1 as f32) * scale,
            );
            let visible = scroll_body_bounds(viewport, view, config.edges)
                .intersect(scroll_body_bounds(frame, progress.size, config.edges));
            marker = Some(visible);
        }
    }
    painter.image(
        texture.id(),
        frame,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
        Color32::WHITE,
    );
    if let Some(marker) = marker {
        for (width, color) in [
            (3., Color32::from_black_alpha(168)),
            (1.5_f32, Color32::from_rgb(71, 239, 207)),
        ] {
            painter.rect_stroke(
                marker,
                2,
                Stroke::new(width, color),
                egui::StrokeKind::Middle,
            );
        }
    }
}

fn status(ui: &mut egui::Ui, rect: Rect, session: &ScrollSession, look: &CaptureLook) {
    let p = look.palette;
    let (title, detail, icon) = if session.finish_requested && session.setting_width() {
        ("Setting edge…".into(), "Last column".into(), Icon::Check)
    } else if session.finish_requested {
        ("Finishing…".into(), "Last section".into(), Icon::Check)
    } else if let Some(progress) = session.grid_progress {
        if let Some(dir) = progress.direction {
            let (name, icon) = direction_label(dir);
            let title = if session.paused {
                "Paused".to_owned()
            } else if session.is_automatic() {
                format!("Auto · {name}")
            } else {
                format!("Scroll {}", name.to_lowercase())
            };
            let detail = if progress.setting_width() {
                "Find last column"
            } else if progress.last_pass() {
                "Last pass"
            } else {
                "Finish at last row"
            };
            (title, detail.into(), icon)
        } else {
            ("Complete".into(), "Panorama".into(), Icon::Check)
        }
    } else if let Some(direction) = session.auto_pan {
        let (name, icon) = direction_label(direction);
        if session.paused {
            ("Paused".into(), format!("Auto · {name}"), Icon::Pause)
        } else {
            (
                format!("Scrolling {}", name.to_lowercase()),
                format!("Auto · {}", session.speed.label()),
                icon,
            )
        }
    } else if session.paused {
        ("Paused".into(), "Manual".into(), Icon::Pause)
    } else {
        let hint = match (session.mode, session.one_way) {
            (ScrollMode::Vertical, Some(-1)) => "Scroll up",
            (ScrollMode::Vertical, _) => "Scroll down",
            (ScrollMode::Horizontal, Some(-1)) => "Pan left",
            (ScrollMode::Horizontal, Some(1)) => "Pan right",
            (ScrollMode::Horizontal, _) => "Pan left or right",
            (ScrollMode::Grid(_), _) => "Follow the arrow",
        };
        ("Manual capture".into(), hint.into(), Icon::Mouse)
    };
    let alert = !session.paused && session.message != session.guidance();
    let signal = match (look.dark, session.paused || alert) {
        (true, false) => Color32::from_rgb(106, 239, 207),
        (true, true) => Color32::from_rgb(255, 210, 141),
        (false, false) => Color32::from_rgb(0, 105, 90),
        (false, true) => Color32::from_rgb(142, 76, 5),
    };
    let painter = ui.painter();
    let at = rect.left_center() + Vec2::new(18., 0.);
    painter.rect_filled(
        Rect::from_center_size(at, Vec2::splat(34.)),
        10,
        p.paper.lerp_to_gamma(signal, 0.14),
    );
    appearance::icon(
        painter,
        at,
        if alert { Icon::Info } else { icon },
        signal,
        17.,
    );
    let text = if alert {
        session.message.as_str()
    } else {
        detail.as_str()
    };
    let mut labels = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(rect.min + Vec2::new(44., 2.), rect.max))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    labels.spacing_mut().item_spacing.y = 2.;
    labels.add(
        egui::Label::new(egui::RichText::new(title).size(14.).strong().color(signal)).truncate(),
    );
    labels.add(egui::Label::new(egui::RichText::new(text).size(12.).color(p.muted)).truncate());
    ui.interact(rect, ui.id().with("scroll-status"), egui::Sense::hover())
        .hover_hint(&session.message);
}

pub(super) fn running(
    ui: &mut egui::Ui,
    look: &CaptureLook,
    session: &mut ScrollSession,
    destination: &str,
    expand_down: bool,
) -> Actions {
    let mut actions = Actions::default();
    let paused = session.paused;
    let warning = session.single_frame_warning;
    let finishing = session.finish_requested;
    let p = look.palette;
    let area = ui.max_rect();
    let stacked = area.width() < 374.;
    let height = if stacked { 82. } else { 40. };
    let row = Rect::from_min_size(
        Pos2::new(
            area.left(),
            if expand_down {
                area.top()
            } else {
                area.bottom() - height
            },
        ),
        Vec2::new(area.width(), height),
    );
    let status_w = if stacked { row.width() } else { 158. };
    status(
        ui,
        Rect::from_min_size(row.min, Vec2::new(status_w, 40.)),
        session,
        look,
    );
    let buttons = Rect::from_min_max(
        Pos2::new(
            if stacked {
                row.left()
            } else {
                row.left() + status_w + 8.
            },
            row.bottom() - 40.,
        ),
        row.max,
    );
    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(buttons)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    controls.spacing_mut().item_spacing.x = 7.;
    let width = (buttons.width() - 54.) * 0.5;
    controls.add_enabled_ui(!finishing, |ui| {
        let (icon, label) = if paused {
            (Icon::Play, "Resume")
        } else {
            (Icon::Pause, "Pause")
        };
        if ui
            .add_enabled_ui(!session.grid_complete(), |ui| {
                command(ui, width, label, icon, "Space", look)
            })
            .inner
            .hover_hint(format!("{label} · Space"))
            .clicked()
        {
            session.toggle_pause();
        }
        let label = if warning && session.grid_progress.is_some() {
            "Keep"
        } else if warning {
            if width < 118. {
                "Keep"
            } else {
                "Keep visible area"
            }
        } else if session.setting_width() {
            "Set right edge"
        } else if session.last_pass() {
            if paused {
                "Save rows…"
            } else {
                "Finishing…"
            }
        } else if session.grid_progress.is_some() {
            "Finish"
        } else {
            "Done"
        };
        let hint = if session.setting_width() {
            "Lock this width and continue down"
        } else if session.last_pass() {
            if paused {
                "Save only the completed rows"
            } else {
                "Complete the last row to save the panorama"
            }
        } else if session.grid_progress.is_some() && !warning {
            "Stop going down and complete the last row"
        } else {
            destination
        };
        actions.finish = ui
            .add_enabled_ui(!session.last_pass() || paused, |ui| {
                command(ui, width, label, Icon::Check, "Enter", look)
            })
            .inner
            .hover_hint(format!("{hint} · Enter"))
            .clicked();
    });
    actions.cancel = command(&mut controls, 40., "Cancel", Icon::Close, "Esc", look)
        .hover_hint("Cancel capture · Esc")
        .clicked();
    // On native resize the child may still be at its previous height for
    // one paint. Never let an extra action cover the Pause/Resume target.
    let more = if notice(session).is_some() { 86. } else { 44. };
    if paused && !finishing && area.height() >= height + more - 1. {
        let top = if expand_down {
            row.bottom() + 8.
        } else {
            area.top()
        };
        let mut extras = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    Pos2::new(area.left(), top),
                    Vec2::new(area.width(), area.height() - height - 8.),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        extras.spacing_mut().item_spacing = Vec2::new(8., 6.);
        if let Some(text) = notice(session) {
            let mut job = egui::text::LayoutJob::simple(
                text.to_owned(),
                egui::FontId::proportional(12.),
                p.ink,
                area.width(),
            );
            job.wrap.max_rows = 2;
            extras
                .add_sized([area.width(), 36.], egui::Label::new(job).wrap())
                .hover_hint(&session.message);
        }
        extras.horizontal(|ui| {
            let allow_manual = session.auto_pan.is_some() && !session.grid_complete();
            let width = if allow_manual {
                (ui.available_width() - 8.) / 2.
            } else {
                ui.available_width()
            };
            if allow_manual
                && action_button(ui, width, Icon::Mouse, "Switch to Manual", false, look).clicked()
            {
                session.choose_pan_direction(None);
            }
            if action_button(ui, width, Icon::Refresh, "Restart", false, look)
                .hover_hint("Replace the preview with the current view and start again")
                .clicked()
            {
                session.stop_pending_pan();
                session.one_way = None;
                session.reset_requested = true;
                session.paused = false;
                session.single_frame_warning = false;
                session.message = "Starting again from the current area…".into();
                session.next_capture = std::time::Instant::now();
            }
        });
    }
    actions
}
