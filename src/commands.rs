use super::*;
#[derive(Default)]
pub(super) struct Palette {
    pub open: bool,
    focus: bool,
    query: String,
}
impl Palette {
    pub fn begin(&mut self) {
        self.open = true;
        self.focus = true;
        self.query.clear();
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
    Export,
    Tool(&'static str),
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
            ("Help and tutorials", Icon::Info, Command::Help),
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
            "Press Return to run the first match",
            Icon::Search,
            410.,
        )
        .modal_closable(
            ctx,
            egui::Id::new("commands"),
            &mut self.commands.open,
            |ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.commands.query)
                        .hint_text("Find a tool or action…")
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut self.commands.focus) {
                    field.request_focus();
                }
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                let query = self.commands.query.trim().to_lowercase();
                items.retain(|(label, _, _, _)| label.to_lowercase().contains(&query));
                items.sort_by_key(|(label, _, _, _)| !label.to_lowercase().starts_with(&query));
                if items.is_empty() {
                    ui.weak("No matches");
                }
                egui::ScrollArea::vertical()
                    .id_salt(&query)
                    .max_height(308.)
                    .show(ui, |ui| {
                        for (i, (label, icon, cmd, key)) in items.into_iter().enumerate() {
                            ui.horizontal(|ui| {
                                if appearance::action_button(ui, label, icon, true, i == 0)
                                    .clicked()
                                    || (enter && i == 0)
                                {
                                    pick = Some(cmd);
                                }
                                if !key.is_empty() {
                                    ui.weak(key);
                                }
                            });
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
            Command::Help => self.open_help(ctx),
            Command::Export => self.begin_save_as(),
            Command::Tool(label) => {
                if let Some(doc) = &mut self.document {
                    self.editor.run_tool(label, doc, &mut self.history);
                }
            }
        }
    }
}
