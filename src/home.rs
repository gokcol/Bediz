use super::*;
use crate::appearance::WorkspaceStyle;
use egui::{Align, Align2, FontId, Layout, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

const RECORD_HINT: &str = "Record a display or up to four windows";

#[derive(Clone, Copy)]
enum HomeAction {
    Capture,
    Record,
    OpenImage,
    OpenVideo,
    Paste,
    Create,
}

impl HomeAction {
    const OTHER: [Self; 4] = [Self::OpenImage, Self::OpenVideo, Self::Paste, Self::Create];

    fn presentation(self) -> (&'static str, Icon) {
        match self {
            Self::Capture => ("Capture screen", Icon::Scan),
            Self::Record => ("Record video", Icon::Video),
            Self::OpenImage => ("Open image", Icon::View),
            Self::OpenVideo => ("Open video", Icon::Film),
            Self::Paste => ("Paste image", Icon::Paste),
            Self::Create => ("Create", Icon::Create),
        }
    }
}

impl MyImageApp {
    pub(super) fn video_start_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let available_height = ui.available_height();
        let (action, open_panel) = egui::ScrollArea::vertical()
            .id_salt("video_start")
            .show(ui, |ui| {
                const GAP: f32 = 13.;
                let width = (ui.available_width() - 36.).clamp(1., 920.);
                let wide = width >= 560.;
                let (layout, open_size, record_size) = if wide {
                    let cards_width = width - GAP;
                    let open_width = cards_width * (1.5 / 2.3);
                    (
                        Layout::left_to_right(Align::Min),
                        vec2(open_width, 250.),
                        vec2(cards_width - open_width, 250.),
                    )
                } else {
                    (
                        Layout::top_down(Align::Min),
                        vec2(width, 206.),
                        vec2(width, 148.),
                    )
                };
                let cards_height = if wide {
                    open_size.y
                } else {
                    open_size.y + GAP + record_size.y
                };
                let group_height =
                    cards_height + GAP + crate::capture_panel::CAPTURE_PANEL_SHORTCUT_HEIGHT;
                ui.add_space(((available_height - group_height) * 0.43).clamp(16., 96.));
                let action = ui
                    .vertical_centered(|ui| {
                        ui.allocate_ui_with_layout(vec2(width, 0.), layout, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
                            let open = launch_card(
                                ui,
                                HomeAction::OpenVideo,
                                "Play, edit, or annotate",
                                open_size,
                            );
                            let record =
                                launch_card(ui, HomeAction::Record, RECORD_HINT, record_size);
                            if open {
                                Some(HomeAction::OpenVideo)
                            } else if record {
                                Some(HomeAction::Record)
                            } else {
                                None
                            }
                        })
                        .inner
                    })
                    .inner;
                ui.add_space(GAP);
                let open_panel = ui
                    .vertical_centered(|ui| {
                        crate::capture_panel::capture_panel_shortcut(ui, self.desktop.is_some())
                            .clicked()
                    })
                    .inner;
                ui.add_space(16.);
                (action, open_panel)
            })
            .inner;
        match action {
            Some(HomeAction::OpenVideo) => self.open_video(ctx),
            Some(HomeAction::Record) => self.show_video_capture(),
            _ => {}
        }
        if open_panel {
            self.toggle_capture_launcher(ctx);
        }
    }

    pub(super) fn home_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.is_enabled()
            && !self.busy
            && ui.input_mut(|input| {
                let paste = input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::Paste(_)));
                input
                    .events
                    .retain(|event| !matches!(event, egui::Event::Paste(_)));
                paste
            })
        {
            self.paste_new_image(ctx);
        }

        let available_height = ui.available_height();
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt("capture-studio")
            .show(ui, |ui| {
                let width = (ui.available_width() - 32.).clamp(1., 738.);
                let columns = if width >= 564. {
                    4
                } else if width >= 254. {
                    2
                } else {
                    1
                };
                let stacked = width < 430.;
                let rows = HomeAction::OTHER.len() / columns;
                let controls = 46.
                    + (rows as f32 * 59.)
                    + 30.
                    + if self.document.is_some() { 40. } else { 0. };
                let height = if stacked {
                    118.
                } else {
                    (available_height - controls - 28.).clamp(144., 200.)
                };
                let hero_height = if stacked { height * 2. + 14. } else { height };
                ui.add_space(((available_height - controls - hero_height) * 0.46).max(10.));
                ui.vertical_centered(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(width, 0.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing = vec2(11., 11.);
                            if home_heading(ui, self.settings.capture_shortcut.label()) {
                                self.open_capture_hotkey(ctx);
                            }
                            ui.add_space(3.);
                            action = capture_hero(ui, width, height, stacked);
                            ui.add_space(5.);
                            let button_width = ((width + 11.) / columns as f32 - 11.).max(1.);
                            for row in HomeAction::OTHER.chunks(columns) {
                                ui.horizontal(|ui| {
                                    for &item in row {
                                        if shortcut_chip(ui, item, button_width) {
                                            action = Some(item);
                                        }
                                    }
                                });
                            }
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new("Drop an image or video anywhere")
                                        .size(12.)
                                        .weak(),
                                );
                                if self.document.is_some()
                                    && appearance::toolbar_action_button(
                                        ui,
                                        "Continue editing",
                                        Icon::Edit,
                                        true,
                                        false,
                                    )
                                    .clicked()
                                {
                                    self.view = View::Editor;
                                }
                            });
                        },
                    );
                });
                ui.add_space(10.);
            });

        match action {
            Some(HomeAction::Capture) => {
                if !self.settings.capture_mode.makes_image() {
                    self.settings.capture_mode = capture::CaptureMode::Region;
                    self.persist_settings();
                }
                self.view = View::Capture;
            }
            Some(HomeAction::Record) => self.show_video_capture(),
            Some(HomeAction::OpenImage) => self.open_image(ctx),
            Some(HomeAction::OpenVideo) => self.open_video(ctx),
            Some(HomeAction::Paste) => self.paste_new_image(ctx),
            Some(HomeAction::Create) => self.view = View::Create,
            None => {}
        }
    }
}

fn home_heading(ui: &mut egui::Ui, shortcut: String) -> bool {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Start here").font(appearance::heading(ui.ctx(), 24.)));
        let shortcut = egui::RichText::new(shortcut).size(12.).weak();
        if ui.available_width() < 176. {
            return false;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(egui::Button::new(shortcut).frame(false))
                .on_hover_text("Change capture hotkey")
                .clicked()
        })
        .inner
    })
    .inner
}

fn capture_hero(ui: &mut egui::Ui, width: f32, height: f32, stacked: bool) -> Option<HomeAction> {
    const GAP: f32 = 14.;
    let (layout, first, second) = if stacked {
        (Layout::top_down(Align::Min), width, width)
    } else {
        let second = (width - GAP) / 2.16;
        (
            Layout::left_to_right(Align::Min),
            width - GAP - second,
            second,
        )
    };
    ui.allocate_ui_with_layout(vec2(width, 0.), layout, |ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let capture = launch_card(
            ui,
            HomeAction::Capture,
            "Region, window or full screen",
            vec2(first, height),
        );
        let record = launch_card(ui, HomeAction::Record, RECORD_HINT, vec2(second, height));
        if capture {
            Some(HomeAction::Capture)
        } else if record {
            Some(HomeAction::Record)
        } else {
            None
        }
    })
    .inner
}

fn launch_card(ui: &mut egui::Ui, action: HomeAction, hint: &str, size: Vec2) -> bool {
    let video = matches!(action, HomeAction::Record);
    let (label, icon) = action.presentation();
    let response = home_action_response(ui, label, size);
    let rect = response.rect;
    if ui.is_rect_visible(rect) {
        let style = appearance::workspace(ui.ctx());
        let (start, end) = match (style, video) {
            (WorkspaceStyle::Daylight, false) => {
                let palette = appearance::palette(ui.ctx());
                (palette.accent, palette.accent_top)
            }
            (WorkspaceStyle::Daylight, true) => (
                Color32::from_rgb(37, 43, 75),
                Color32::from_rgb(63, 64, 111),
            ),
            (WorkspaceStyle::NightStudio, false) => (
                Color32::from_rgb(72, 59, 147),
                Color32::from_rgb(134, 104, 232),
            ),
            (WorkspaceStyle::NightStudio, true) => (
                Color32::from_rgb(97, 39, 71),
                Color32::from_rgb(184, 83, 87),
            ),
            (WorkspaceStyle::Linen, false) => (
                Color32::from_rgb(18, 75, 64),
                Color32::from_rgb(61, 148, 112),
            ),
            (WorkspaceStyle::Linen, true) => (
                Color32::from_rgb(148, 67, 40),
                Color32::from_rgb(215, 133, 79),
            ),
        };
        let hovered = response.hovered() || response.has_focus();
        let hover = ui.ctx().animate_bool(response.id.with("launch"), hovered);
        let tint = |color: Color32| {
            if response.is_pointer_button_down_on() {
                color.lerp_to_gamma(Color32::BLACK, 0.1)
            } else {
                color.lerp_to_gamma(Color32::WHITE, hover * 0.045)
            }
        };
        let radius = corner_radius(style) + 4;
        let painter = ui.painter().with_clip_rect(rect);
        let mut outline = Vec::new();
        egui::epaint::tessellator::path::rounded_rectangle(
            &mut outline,
            rect,
            (radius as f32).into(),
        );
        let (start, end) = (tint(start), tint(end));
        let mut mesh = egui::Mesh::default();
        for (i, point) in outline.into_iter().enumerate() {
            let delta = point - rect.min;
            let t = (delta.x + delta.y) / (rect.width() + rect.height());
            mesh.colored_vertex(point, start.lerp_to_gamma(end, t));
            if i >= 2 {
                mesh.add_triangle(0, i as u32 - 1, i as u32);
            }
        }
        painter.add(mesh);
        paint_launch_art(&painter, rect, video, hover);
        if response.has_focus() {
            painter.rect_stroke(
                rect.shrink(3.),
                radius - 3,
                Stroke::new(2., Color32::WHITE),
                StrokeKind::Inside,
            );
        }

        let compact = size.x < 282. || size.y < 140.;
        let pad = if compact { 15. } else { 22. };
        let icon_size = if compact { 23. } else { 29. };
        appearance::icon(
            &painter,
            rect.min + Vec2::splat(pad + icon_size * 0.5),
            icon,
            Color32::WHITE,
            icon_size,
        );
        let detail = painter.layout(
            hint.into(),
            FontId::proportional(if compact { 12. } else { 12.5 }),
            Color32::from_white_alpha(230),
            (rect.width() - 2. * pad).max(1.),
        );
        let detail_pos = rect.left_bottom() + vec2(pad, -pad - detail.size().y);
        painter.text(
            detail_pos - vec2(0., 4.),
            Align2::LEFT_BOTTOM,
            label,
            appearance::heading(ui.ctx(), if compact { 18. } else { 21. }),
            Color32::WHITE,
        );
        painter.galley(detail_pos, detail, Color32::WHITE);
    }
    response.clicked()
}

fn corner_radius(style: WorkspaceStyle) -> u8 {
    match style {
        WorkspaceStyle::Daylight => 12,
        WorkspaceStyle::NightStudio => 15,
        WorkspaceStyle::Linen => 8,
    }
}

// A pair of overlapping frames for stills and two lenses for video. Keep the
// decoration in the upper corner, away from the text even in a short window.
fn paint_launch_art(painter: &egui::Painter, rect: Rect, video: bool, hover: f32) {
    let scale = (rect.height() / 200.).min(rect.width() / 318.);
    let origin = rect.right_top() + vec2(-135., 15.) * scale;
    let mut path = Vec::new();
    for front in [false, true] {
        let center = origin
            + (if front {
                vec2(14., 0.)
            } else {
                vec2(-28., -24.)
            }) * scale;
        let motion = if front { hover } else { 0. };
        let rotation = egui::emath::Rot2::from_angle((-24. + 12. * motion).to_radians());
        for (spread, alpha) in [(26., 9), (13., 11), (0., 22)] {
            let extent = (78. + spread + 5. * motion) * scale;
            let radius = if video {
                extent
            } else {
                (32. + spread) * scale
            };
            egui::epaint::tessellator::path::rounded_rectangle(
                &mut path,
                Rect::from_center_size(center, Vec2::splat(extent * 2.)),
                radius.into(),
            );
            if !video {
                for point in &mut path {
                    *point = center + rotation * (*point - center);
                }
            }
            let stroke = if spread == 0. {
                Stroke::new(1.8, Color32::from_white_alpha(60))
            } else {
                Stroke::NONE
            };
            painter.add(egui::Shape::convex_polygon(
                path.clone(),
                Color32::from_white_alpha(alpha),
                stroke,
            ));
        }
        if video {
            let mut glow = egui::Mesh::default();
            glow.colored_vertex(
                center + vec2(15., 40.) * scale,
                Color32::from_rgba_unmultiplied(255, 147, 138, 144),
            );
            let rim = Color32::from_rgba_unmultiplied(214, 145, 255, 40);
            for (i, &point) in path.iter().enumerate() {
                glow.colored_vertex(point, rim);
                glow.add_triangle(0, i as u32 + 1, ((i + 1) % path.len()) as u32 + 1);
            }
            painter.add(glow);
        }
    }
}

fn home_action_response(ui: &mut egui::Ui, label: &str, size: Vec2) -> egui::Response {
    let response = ui.add(egui::Button::new("").frame(false).min_size(size));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn shortcut_chip(ui: &mut egui::Ui, action: HomeAction, width: f32) -> bool {
    let (label, icon) = action.presentation();
    let response = home_action_response(ui, label, vec2(width, 48.));
    let palette = appearance::palette(ui.ctx());
    let emphasized = response.hovered() || response.has_focus();
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        palette.cream.lerp_to_gamma(palette.highlight(), 0.1)
    } else if emphasized {
        palette.cream
    } else {
        palette.surface
    };
    let stroke = Stroke::new(
        1.,
        if emphasized {
            palette.highlight()
        } else {
            palette.border
        },
    );
    let painter = ui.painter();
    let rect = response
        .rect
        .translate(vec2(0., if pressed { 1. } else { 0. }));
    let corners = egui::CornerRadius::same(corner_radius(appearance::workspace(ui.ctx())));
    let shadow = egui::Shadow {
        offset: [0, if pressed { 1 } else { 2 }],
        blur: 5,
        spread: 0,
        color: Color32::from_black_alpha(if palette.is_dark() { 34 } else { 10 }),
    };
    painter.add(shadow.as_shape(rect, corners));
    painter.rect(rect, corners, fill, stroke, StrokeKind::Inside);
    let title = painter.layout_no_wrap(
        label.into(),
        appearance::heading(ui.ctx(), 13.),
        palette.ink,
    );
    let x = rect.center().x - (title.size().x + 24.) * 0.5;
    appearance::icon(
        painter,
        pos2(x + 8., rect.center().y),
        icon,
        palette.highlight(),
        17.,
    );
    painter.galley(
        pos2(x + 24., rect.center().y - title.size().y * 0.5),
        title,
        palette.ink,
    );
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_actions_follow_both_launch_cards_at_every_width() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        for style in WorkspaceStyle::ALL {
            appearance::set_workspace(&ctx, style, appearance::GuiFinish::default());
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    for (width, height, stacked) in
                        [(738., 200., false), (430., 144., false), (320., 118., true)]
                    {
                        let start = ui.next_widget_position();
                        let hero = ui.scope(|ui| {
                            capture_hero(ui, width, height, stacked);
                        });
                        let bottom = start.y + if stacked { 2. * height + 14. } else { height };
                        assert!(ui.next_widget_position().y >= bottom);
                        assert!(hero.response.rect.width() <= width + 1.);
                    }
                });
            });
        }
    }
}
