//! Configure the scroll while the selection is still frozen. Only the Start
//! button hands a plan to the sampling worker, including for async windows.
use super::*;
use crate::appearance::Icon;
use crate::capture_panel::{CaptureLook, apply_look};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ScrollPlan {
    Auto(ScrollDirection, ScrollSpeed),
    Manual(ScrollMode),
}

impl ScrollPlan {
    pub(super) fn mode(self) -> ScrollMode {
        match self {
            Self::Manual(mode) => mode,
            Self::Auto(d, _) if d.horizontal() => ScrollMode::Panorama,
            Self::Auto(..) => ScrollMode::Vertical,
        }
    }

    pub(super) fn direction(self) -> Option<ScrollDirection> {
        match self {
            Self::Auto(d, _) => Some(d),
            Self::Manual(_) => None,
        }
    }

    pub(super) fn speed(self) -> ScrollSpeed {
        match self {
            Self::Auto(_, speed) => speed,
            Self::Manual(_) => ScrollSpeed::Balanced,
        }
    }
}

pub(in crate::app) struct ScrollSetup {
    automatic: bool,
    direction: ScrollDirection,
    speed: ScrollSpeed,
}

impl ScrollSetup {
    pub(super) fn plan(&self) -> ScrollPlan {
        let automatic = ScrollPlan::Auto(self.direction, self.speed);
        if self.automatic {
            automatic
        } else {
            ScrollPlan::Manual(automatic.mode())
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
) -> Option<ScrollPlan> {
    if !button.enabled() {
        *state = None;
    } else if button.clicked() {
        *state = state.is_none().then_some(ScrollSetup {
            automatic: !cfg!(mac_app_store),
            direction: ScrollDirection::Down,
            speed,
        });
    }
    let setup = state.as_mut()?;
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
                .stroke(Stroke::new(1., p.border))
                .inner_margin(14)
                .corner_radius(14),
        )
        .show(|ui| {
            apply_look(ui, look);
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::new(10., 10.);
            ui.spacing_mut().interact_size.y = 30.;
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.), egui::Sense::hover());
                appearance::icon(
                    ui.painter(),
                    rect.center(),
                    Icon::ScrollCapture,
                    p.ginger,
                    21.,
                );
                ui.label(egui::RichText::new("Scroll capture").strong().size(17.));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if capture_icon(ui, "Back to selection", Icon::Close, false).clicked() {
                        ui.close();
                    }
                });
            });
            ui.add(
                egui::Label::new(
                    egui::RichText::new("Join several views into one long or wide image.")
                        .size(12.)
                        .color(p.muted),
                )
                .wrap(),
            );
            if !cfg!(mac_app_store) {
                appearance::segmented_track(
                    ui,
                    "scroll-method",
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
                    true,
                );
            }
            let (label, icon) = if setup.automatic {
                let (name, icon) = direction_label(setup.direction);
                ui.columns(2, |columns| {
                    let ui = &mut columns[0];
                    ui.spacing_mut().item_spacing.y = 4.;
                    ui.small("Direction");
                    let dir = egui::ComboBox::from_id_salt("scroll-direction")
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
                    let ui = &mut columns[1];
                    ui.spacing_mut().item_spacing.y = 4.;
                    ui.small("Speed");
                    let speeds = egui::ComboBox::from_id_salt("scroll-speed")
                        .width(ui.available_width())
                        .selected_text(setup.speed.label())
                        .show_ui(ui, |ui| {
                            crate::capture_panel::menu_hint(
                                ui,
                                "Speed",
                                "All speeds keep full resolution.",
                            );
                            for speed in ScrollSpeed::ALL {
                                if ui
                                    .selectable_value(&mut setup.speed, speed, speed.label())
                                    .hover_hint(speed.hint())
                                    .clicked()
                                {
                                    ui.close();
                                }
                            }
                        });
                    speeds.response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Scroll speed")
                    });
                });
                ui.weak(if setup.speed == ScrollSpeed::Fast {
                    "Fast scrolls one way. Check the preview for gaps."
                } else {
                    "Bediz moves the page for you."
                });
                (format!("Start scrolling {}", name.to_lowercase()), icon)
            } else {
                let mut mode = setup.plan().mode();
                if appearance::segmented_track(
                    ui,
                    "manual-axis",
                    &mut mode,
                    &[
                        (
                            ScrollMode::Vertical,
                            "Vertical",
                            Some(Icon::ScrollVertical),
                            "Scroll down",
                        ),
                        (
                            ScrollMode::Panorama,
                            "Horizontal",
                            Some(Icon::Panorama),
                            "Pan left or right",
                        ),
                    ],
                    p,
                    true,
                ) {
                    setup.direction = if mode == ScrollMode::Vertical {
                        ScrollDirection::Down
                    } else {
                        ScrollDirection::Right
                    };
                }
                ui.strong("Scroll with your mouse or trackpad");
                ui.weak("Bediz joins the sections as you scroll.");
                ("Start manual capture".to_owned(), Icon::Mouse)
            };
            if action_button(ui, width, icon, &label, true, look).clicked() {
                start = Some(setup.plan());
                ui.close();
            }
        });
    if !open || start.is_some() {
        *state = None;
    }
    start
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
        ScrollMode::Panorama => Vec2::new(264., 132.),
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

fn status(ui: &mut egui::Ui, rect: Rect, session: &ScrollSession, look: &CaptureLook) {
    let p = look.palette;
    let (title, detail, icon) = if session.finish_requested {
        ("Finishing…".into(), "Last section".into(), Icon::Check)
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
            (ScrollMode::Panorama, Some(-1)) => "Pan left",
            (ScrollMode::Panorama, Some(1)) => "Pan right",
            (ScrollMode::Panorama, _) => "Pan left or right",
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
        if command(ui, width, label, icon, "Space", look)
            .hover_hint(format!("{label} · Space"))
            .clicked()
        {
            session.toggle_pause();
        }
        let label = if warning {
            if width < 118. {
                "Keep"
            } else {
                "Keep visible area"
            }
        } else {
            "Done"
        };
        actions.finish = command(ui, width, label, Icon::Check, "Enter", look)
            .hover_hint(format!("{destination} · Enter"))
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
            let width = if session.auto_pan.is_some() {
                (ui.available_width() - 8.) / 2.
            } else {
                ui.available_width()
            };
            if session.auto_pan.is_some()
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
