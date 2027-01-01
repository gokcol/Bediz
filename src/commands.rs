use super::*;
#[derive(Default)]
pub(super) struct Palette {
    pub open: bool,
    focus: bool,
    query: String,
    selected: usize,
}
impl Palette {
    pub fn begin(&mut self) {
        self.open = true;
        self.focus = true;
        self.query.clear();
        self.selected = 0;
    }
}

#[derive(Clone, Copy)]
enum Command {
    Page(View),
    OpenImage,
    OpenVideo,
    Paste,
    Steps,
    Find(bool),
    Settings,
    Help,
    Welcome,
    Record,
    Tutorial(usize),
    Export,
    Tool(&'static str),
}
impl Command {
    fn rank(self, label: &str, query: &str) -> u8 {
        if query.is_empty() {
            return 0;
        }
        let label = label.to_lowercase();
        if label.starts_with(query) {
            return 0;
        }
        if label.contains(query) {
            return 1;
        }
        let aliases = match self {
            Self::Page(View::Capture) => {
                "screen shot screenshot snapshot snip region window scrolling panorama"
            }
            Self::Page(View::Create) => "blank canvas templates",
            Self::Steps => "walkthrough guide click tutorial",
            Self::Record => "film movie video screen recording recorder microphone",
            Self::Find(false) => "ocr text search find",
            Self::Page(View::Albums) => "album collection organize",
            Self::Settings => "preferences customize theme appearance shortcuts",
            Self::Export => "share png jpg pdf",
            Self::Tool("Blur") => "redact private sensitive privacy faces",
            Self::Welcome => "welcome getting started",
            _ => "",
        };
        if query
            .split_whitespace()
            .all(|word| label.contains(word) || aliases.contains(word))
        {
            2
        } else {
            3
        }
    }
}

impl MyImageApp {
    pub(super) fn command_input(&mut self, ctx: &egui::Context) {
        if self.busy
            || !self.workspace_unobscured()
            || self.editor.has_modal()
            || self.editing_video_frame()
            || egui::Popup::is_any_open(ctx)
            || ctx.memory(|m| m.top_modal_layer().is_some())
        {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            self.commands.begin();
        } else if self.view == View::Editor
            && let Some(doc) = &mut self.document
        {
            self.editor.tool_keys(ctx, doc, &mut self.history);
        }
    }
    pub(super) fn commands_ui(&mut self, ctx: &egui::Context) {
        if !self.commands.open {
            return;
        }
        let mut items = vec![
            (
                "Capture screen",
                Icon::Capture,
                Command::Page(View::Capture),
            ),
            ("Record video", Icon::Video, Command::Record),
            ("Step Recorder", Icon::List, Command::Steps),
            ("Search inside captures", Icon::Search, Command::Find(false)),
            ("Find duplicates", Icon::Copy, Command::Find(true)),
            ("Create an image", Icon::Create, Command::Page(View::Create)),
            ("Open image", Icon::Open, Command::OpenImage),
            ("Open video", Icon::Film, Command::OpenVideo),
            ("Paste image", Icon::Paste, Command::Paste),
            ("Albums", Icon::Album, Command::Page(View::Albums)),
            ("Library", Icon::Library, Command::Page(View::Library)),
            ("Home", Icon::Home, Command::Page(View::Home)),
            ("Settings", Icon::Settings, Command::Settings),
            ("Help for this screen", Icon::Info, Command::Help),
            ("Quick start", Icon::Camera, Command::Welcome),
        ]
        .into_iter()
        .map(|(label, icon, command)| (label, icon, command, String::new()))
        .collect::<Vec<_>>();
        if self.view == View::Editor && self.document.is_some() {
            items.push((
                "Save as · Export presets",
                Icon::SaveAs,
                Command::Export,
                String::new(),
            ));
            for (label, shortcut) in self.editor.tool_labels() {
                items.push((label, Icon::Pencil, Command::Tool(label), shortcut));
            }
        }
        let mut pick = None;
        let response = Dialog::new(
            "Commands",
            "↑ ↓ to choose   ·   Return to open   ·   Esc to close",
            Icon::Search,
            460.,
        )
        .modal_closable(
            ctx,
            egui::Id::new("commands"),
            &mut self.commands.open,
            |ui| {
                let move_by = ctx.input_mut(|i| {
                    if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                        1
                    } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                        -1
                    } else {
                        0
                    }
                });
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.commands.query)
                        .hint_text("Search actions and tutorials…")
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut self.commands.focus) {
                    field.request_focus();
                }
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let query = self.commands.query.trim().to_lowercase();
                items.sort_by_cached_key(|(label, _, cmd, _)| cmd.rank(label, &query));
                items.retain(|(label, _, cmd, _)| cmd.rank(label, &query) < 3);
                if !query.is_empty() {
                    items.extend(help_ui::tutorials(&query).map(|(index, title)| {
                        (
                            title,
                            Icon::Info,
                            Command::Tutorial(index),
                            "Guide".to_owned(),
                        )
                    }));
                }
                if items.is_empty() {
                    ui.weak("Try a task such as “screenshot”, “record” or “album”.");
                }
                if field.changed() {
                    self.commands.selected = 0;
                }
                let last = items.len().saturating_sub(1);
                self.commands.selected = self
                    .commands
                    .selected
                    .saturating_add_signed(move_by)
                    .min(last);
                egui::ScrollArea::vertical()
                    .id_salt("command-results")
                    .max_height((ctx.content_rect().height() - 210.).clamp(58., 336.))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let p = appearance::palette(ctx);
                        for (i, (label, icon, cmd, key)) in items.into_iter().enumerate() {
                            let selected = self.commands.selected == i;
                            let (r, button) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 32.),
                                egui::Sense::click(),
                            );
                            button.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::Button,
                                    true,
                                    selected,
                                    label,
                                )
                            });
                            if selected && (move_by != 0 || field.changed() || field.gained_focus())
                            {
                                button.scroll_to_me(None);
                            }
                            if selected || button.hovered() || button.has_focus() {
                                ui.painter().rect_filled(
                                    r,
                                    7,
                                    if selected {
                                        p.cream.lerp_to_gamma(p.accent, 0.14)
                                    } else {
                                        p.cream
                                    },
                                );
                            }
                            appearance::icon(
                                ui.painter(),
                                r.left_center() + egui::vec2(17., 0.),
                                icon,
                                p.accent,
                                16.,
                            );
                            let meta = ui.painter().text(
                                r.right_center() - egui::vec2(9., 0.),
                                egui::Align2::RIGHT_CENTER,
                                key,
                                egui::FontId::proportional(12.),
                                p.muted,
                            );
                            let text_rect = egui::Rect::from_min_max(
                                r.min + egui::vec2(34., 0.),
                                egui::pos2(meta.left() - 9., r.bottom()),
                            );
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                label.to_owned(),
                                egui::FontId::proportional(14.),
                                p.ink,
                            );
                            job.wrap.max_rows = 1;
                            job.wrap.max_width = text_rect.width().max(1.);
                            let galley = ui.painter().layout_job(job);
                            ui.painter().galley(
                                text_rect.left_center() - egui::vec2(0., galley.size().y * 0.5),
                                galley,
                                p.ink,
                            );
                            if button
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                                || (enter && selected && field.lost_focus())
                            {
                                pick = Some(cmd);
                            }
                        }
                    });
            },
        );
        if response.should_close() || pick.is_some() {
            self.commands.open = false;
        }
        let Some(cmd) = pick else {
            return;
        };
        match cmd {
            Command::Page(View::Capture) => {
                self.finish_edit();
                self.show_image_capture();
            }
            Command::Record => {
                self.finish_edit();
                self.show_video_capture();
            }
            Command::Page(view) => {
                self.finish_edit();
                self.view = view;
                if view == View::Library {
                    self.library.refresh();
                }
            }
            Command::OpenImage => self.open_image(ctx),
            Command::OpenVideo => self.open_video(ctx),
            Command::Paste => self.paste_new_image(ctx),
            Command::Steps => self.steps.setup = true,
            Command::Find(duplicates) => self.discovery.begin(duplicates),
            Command::Settings => {
                self.settings_tab = app_menu::SettingsTab::for_view(self.view);
                self.appearance_open = true;
            }
            Command::Help => self.help_for_view(ctx),
            Command::Welcome => self.guide_open = true,
            Command::Tutorial(index) => self.open_tutorial(ctx, index),
            Command::Export => self.begin_save_as(),
            Command::Tool(label) => {
                if let Some(doc) = &mut self.document {
                    self.editor.run_tool(label, doc, &mut self.history);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actions_match_task_names_and_multi_word_aliases() {
        assert_eq!(
            Command::Page(View::Capture).rank("Capture screen", "screenshot"),
            2
        );
        assert_eq!(
            Command::Find(false).rank("Search inside captures", "text ocr"),
            2
        );
        assert_eq!(Command::Steps.rank("Step Recorder", "step"), 0);
        assert_eq!(Command::Steps.rank("Step Recorder", "email"), 3);
    }
    #[test]
    fn keyboard_navigation_opens_selected_action_and_tutorial() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.guide_open = false;
        let frame = |app: &mut MyImageApp, events| {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| app.commands_ui(ctx),
            );
        };
        let press = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        app.commands.begin();
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![press(egui::Key::ArrowDown)]);
        assert_eq!(app.commands.selected, 1);
        frame(&mut app, vec![press(egui::Key::Enter)]);
        assert!(!app.commands.open);
        assert_eq!(app.settings.capture_mode, capture::CaptureMode::Video);
        app.commands.begin();
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("spreadsheet".into())]);
        frame(&mut app, vec![press(egui::Key::Enter)]);
        assert!(app.help.open);
    }
}
