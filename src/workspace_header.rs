//! Workspace navigation stays put when the annotation toolbar changes sides.
use super::*;

impl MyImageApp {
    pub(super) fn workspace_header(&mut self, ctx: &egui::Context) {
        let previous = self.view;
        let colors = appearance::palette(ctx);
        egui::TopBottomPanel::top("workspace_toolbar")
            .frame(
                egui::Frame::NONE
                    .fill(colors.surface)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                let enabled = self.workspace_unobscured()
                    && !self.editor.has_modal()
                    && !self.editing_video_frame();
                appearance::input_scope(
                    ui,
                    !self.busy && enabled,
                    !self.workspace_has_dialog(),
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(3., 0.);
                        ui.horizontal(|ui| {
                            let width = ui.available_width();
                            if width >= 720. {
                                let (logo, _) = ui
                                    .allocate_exact_size(Vec2::new(94., 34.), egui::Sense::hover());
                                ui.painter().image(
                                    self.app_icon.id(),
                                    Rect::from_center_size(
                                        logo.left_center() + Vec2::new(15., 0.),
                                        Vec2::splat(30.),
                                    ),
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                                    Color32::WHITE,
                                );
                                ui.painter().text(
                                    logo.left_center() + Vec2::new(34., 0.),
                                    egui::Align2::LEFT_CENTER,
                                    crate::branding::NAME,
                                    appearance::heading(ctx, 18.),
                                    colors.ink,
                                );
                            }
                            for (view, label, icon) in [
                                (View::Home, "Home", Icon::Home),
                                (View::Editor, "Editor", Icon::Edit),
                                (View::Library, "Library", Icon::Library),
                                (View::Albums, "Albums", Icon::Album),
                            ] {
                                let selected = previous == view
                                    || (previous == View::Viewer && view == View::Editor)
                                    || (matches!(previous, View::Album | View::NewAlbum)
                                        && view == View::Albums);
                                if appearance::nav_button(ui, label, icon, selected).clicked() {
                                    self.view = view;
                                }
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.;
                                    self.document_menus(ui, ctx, previous);
                                    if capture_button(ui).clicked() {
                                        self.view = View::Capture;
                                    }
                                    if ui.available_width() > 35. {
                                        let hint = if cfg!(target_os = "macos") {
                                            "Commands · Cmd+K"
                                        } else {
                                            "Commands · Ctrl+K"
                                        };
                                        if appearance::document_icon_button(
                                            ui,
                                            hint,
                                            Icon::Keyboard,
                                        )
                                        .clicked()
                                        {
                                            self.commands.begin();
                                        }
                                    }
                                    if ui.available_width() > 42. {
                                        match previous {
                                            View::Editor => {
                                                if let Some(doc) = &mut self.document {
                                                    let star = appearance::document_icon_button(
                                                        ui,
                                                        "Annotation favorites",
                                                        Icon::Favorite,
                                                    );
                                                    egui::Popup::menu(&star).show(|ui| {
                                                        self.editor.favorites_ui(
                                                            ui,
                                                            doc,
                                                            &mut self.history,
                                                        )
                                                    });
                                                }
                                            }
                                            View::Library | View::Album | View::Albums => {
                                                if appearance::document_icon_button(
                                                    ui,
                                                    "Search inside captures and find duplicates",
                                                    Icon::Search,
                                                )
                                                .clicked()
                                                {
                                                    self.discovery.begin(false);
                                                }
                                            }
                                            View::Home | View::Capture => {
                                                let button = if ui.available_width() > 152. {
                                                    appearance::action_button(
                                                        ui,
                                                        "Step Recorder",
                                                        Icon::List,
                                                        true,
                                                        false,
                                                    )
                                                } else {
                                                    appearance::icon_button(
                                                        ui,
                                                        "Step Recorder",
                                                        Icon::List,
                                                    )
                                                };
                                                if button.clicked() {
                                                    self.steps.setup = true;
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    if ui.available_width() > 170.
                                        && (matches!(
                                            previous,
                                            View::Viewer
                                                | View::Video
                                                | View::VideoStart
                                                | View::Create
                                                | View::Album
                                                | View::NewAlbum
                                        ) || (previous == View::Library
                                            && self.has_unsaved_edits()))
                                    {
                                        ui.with_layout(
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add_space(14.);
                                                self.page_title(ui, previous);
                                            },
                                        );
                                    }
                                },
                            );
                        });
                    },
                );
            });
    }
}

fn capture_button(ui: &mut egui::Ui) -> egui::Response {
    let p = appearance::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::new(100., 34.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "Capture")
    });
    let fill = if response.hovered() {
        p.highlight().lerp_to_gamma(p.navy, 0.10)
    } else {
        p.highlight()
    };
    ui.painter().add(
        egui::Shadow {
            offset: [0, 2],
            blur: 5,
            spread: 0,
            color: Color32::from_black_alpha(26),
        }
        .as_shape(rect, 8),
    );
    ui.painter().rect_filled(rect, 8, fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.),
            10,
            Stroke::new(1., fill),
            egui::StrokeKind::Inside,
        );
    }
    appearance::icon(
        ui.painter(),
        rect.left_center() + Vec2::new(21., 0.),
        Icon::Scan,
        p.on_highlight(),
        16.,
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(36., 0.),
        egui::Align2::LEFT_CENTER,
        "Capture",
        appearance::heading(ui.ctx(), 13.),
        p.on_highlight(),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint("Open capture options")
}

#[cfg(test)]
mod tests {
    use super::*;
    use appearance::WorkspaceStyle;
    use std::collections::HashMap;

    #[test]
    fn settings_switch_tools_live_without_replacing_the_document_or_its_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = dir.path().to_owned();
        app.guide_open = false;
        app.settings.library.layout = crate::library::LibraryLayout::Classic;
        let image = Arc::new(image::RgbaImage::new(320, 180));
        app.install_document(
            Document {
                image: image.clone(),
                annotations: vec![],
                geometry: Default::default(),
            },
            None,
        );
        app.view = View::Editor;
        ctx.set_zoom_factor(1.);
        ctx.enable_accesskit();
        let history = app.history.revision();
        let pins = app.settings.editor_toolbar.clone();
        let frame = |app: &mut MyImageApp, size, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.workspace_panels(ctx);
                    app.appearance_ui(ctx);
                },
            )
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .filter_map(|(_, node)| {
                let r = node.bounds()?;
                Some((
                    node.label()?.to_string(),
                    Rect::from_min_max(
                        Pos2::new(r.x0 as f32, r.y0 as f32),
                        Pos2::new(r.x1 as f32, r.y1 as f32),
                    ),
                ))
            })
            .collect::<HashMap<_, _>>()
        };
        for size in [Vec2::new(1080., 750.), Vec2::new(760., 490.)] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let click = |app: &mut MyImageApp, label: &str| {
                frame(app, size, vec![]);
                let controls = frame(app, size, vec![]);
                let bounds = controls[label];
                assert!(
                    screen.contains_rect(bounds),
                    "{label} outside {screen:?}: {bounds:?}"
                );
                let pos = bounds.center();
                for pressed in [true, false] {
                    frame(
                        app,
                        size,
                        vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                pressed,
                                button: egui::PointerButton::Primary,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                    );
                }
            };
            click(&mut app, "App menu");
            click(&mut app, "Choose Calico animation");
            click(&mut app, "Balloon ride");
            assert_eq!(
                app.calico.current_act(),
                Some(crate::calico_play::Act::Balloons)
            );
            assert!(!frame(&mut app, size, vec![]).contains_key("Play with Calico"));
            click(&mut app, "App menu");
            click(&mut app, "Play with Calico");
            assert!(app.calico.current_act().is_some());
            assert_ne!(
                app.calico.current_act(),
                Some(crate::calico_play::Act::Balloons)
            );
            app.calico.stop();
            for style in [
                WorkspaceStyle::NightStudio,
                WorkspaceStyle::Linen,
                WorkspaceStyle::Daylight,
            ] {
                let header = frame(&mut app, size, vec![]);
                assert!(!header.contains_key("Settings"));
                click(&mut app, "App menu");
                let menu = frame(&mut app, size, vec![]);
                assert!(menu.contains_key("Settings"));
                assert!(!menu.contains_key("Interface size"));
                assert!(!menu.contains_key("Very Large"));
                click(&mut app, "Settings");
                assert!(app.appearance_open);
                if app.settings.editor_dock != storage::EditorDock::Classic {
                    click(&mut app, "Classic");
                    assert_eq!(app.settings.editor_dock, storage::EditorDock::Classic);
                }
                click(&mut app, style.label());
                assert_eq!(app.settings.workspace_style, style);
                assert_eq!(appearance::workspace(&ctx), style);
                let settings = frame(&mut app, size, vec![]);
                for choice in storage::UiTextSize::ALL {
                    assert!(settings.contains_key(choice.label()));
                }
                click(&mut app, "Very Large");
                frame(&mut app, size, vec![]);
                assert_eq!(app.settings.ui_text_size, storage::UiTextSize::VeryLarge);
                assert_eq!(ctx.zoom_factor(), storage::UiTextSize::VeryLarge.factor());
                click(&mut app, "Normal");
                frame(&mut app, size, vec![]);
                assert_eq!(app.settings.ui_text_size, storage::UiTextSize::Normal);
                assert_eq!(ctx.zoom_factor(), 1.);
                click(&mut app, "Done");
                assert!(!app.appearance_open);
                frame(&mut app, size, vec![]);
                let controls = frame(&mut app, size, vec![]);
                let canvas =
                    crate::canvas_zoom::viewport(&ctx, "annotation-canvas-scroll").unwrap();
                let select = controls["Select"];
                let arrow = controls["Arrow"];
                for label in [
                    "Properties",
                    "More tools",
                    "File",
                    "Capture",
                    "Arrow",
                    "Select",
                ] {
                    let rect = controls[label];
                    assert!(
                        screen.contains_rect(rect) && !canvas.intersects(rect),
                        "{style:?} {label} at {rect:?}, canvas {canvas:?}, screen {screen:?}"
                    );
                }
                match style {
                    WorkspaceStyle::Daylight => {
                        assert!(select.bottom() <= canvas.top() && select.right() < arrow.left())
                    }
                    WorkspaceStyle::NightStudio => {
                        assert!(select.top() >= canvas.bottom() && select.right() < arrow.left());
                        assert!(controls.contains_key("Blur"));
                    }
                    WorkspaceStyle::Linen => {
                        assert!(select.right() <= canvas.left() && select.bottom() < arrow.top())
                    }
                }
                assert!(app.view == View::Editor);
                assert!(Arc::ptr_eq(&image, &app.document.as_ref().unwrap().image));
                assert_eq!(app.history.revision(), history);
                assert_eq!(app.settings.editor_toolbar, pins);
                assert_eq!(
                    app.settings.library.layout,
                    crate::library::LibraryLayout::Classic
                );
            }
        }
    }
}
