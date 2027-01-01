//! Opening a thumbnail keeps its place; completed edits promote the active file.
use super::*;

impl MyImageApp {
    pub(super) fn recents_panel(&mut self, ctx: &egui::Context) {
        if matches!(
            self.view,
            View::Home | View::Editor | View::Viewer | View::Album
        ) || self.video_workspace_active()
        {
            egui::TopBottomPanel::bottom("recents")
                .frame(
                    egui::Frame::NONE
                        .fill(crate::appearance::surface(ctx))
                        .inner_margin(4),
                )
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.;
                    let unobscured = self.workspace_unobscured()
                        && !self.editor.has_modal()
                        && !self.editing_video_frame();
                    if unobscured {
                        self.recents_keyboard(ctx);
                    }
                    let enabled = !self.busy && unobscured;
                    let keep_appearance = !self.workspace_has_dialog();
                    let was_open = self.settings.recents_open;
                    let was_shrink_to_fit = self.settings.editor_shrink_to_fit;
                    let mut chosen = self.library.recents_header(
                        ui,
                        &mut self.settings.recents_open,
                        enabled,
                        keep_appearance,
                        |ui| {
                            if self.view == View::Editor
                                && let Some(document) = &mut self.document
                            {
                                appearance::input_scope(ui, enabled, keep_appearance, |ui| {
                                    // Keep a filter button and Refresh reachable even
                                    // when the editor shows a long clipboard message.
                                    ui.set_max_width((ui.available_width() - 90.).max(0.));
                                    self.editor.image_controls(
                                        ui,
                                        document,
                                        &mut self.history,
                                        &mut self.settings.editor_shrink_to_fit,
                                    );
                                });
                            }
                        },
                    );
                    if was_open != self.settings.recents_open
                        || was_shrink_to_fit != self.settings.editor_shrink_to_fit
                    {
                        self.persist_settings();
                    }
                    if self.settings.recents_open {
                        let active = match self.view {
                            View::Video => self.video_path.as_deref(),
                            View::Album => self.albums.path(),
                            _ => self.project_path.as_deref().or(self.last_path.as_deref()),
                        };
                        let dirty = !matches!(self.view, View::Video | View::Album)
                            && self.has_unsaved_edits();
                        chosen = appearance::input_scope(ui, enabled, keep_appearance, |ui| {
                            self.library.recents_ui(
                                ui,
                                &self.settings.output_dir,
                                &self.settings.recent_files,
                                active,
                                dirty,
                            )
                        })
                        .inner
                        .or(chosen);
                        self.sync_library_references();
                    }
                    if let Some(action) = chosen {
                        self.library_action(ctx, action);
                    }
                });
            self.prefetch_recent(ctx);
        }
    }

    fn recent_project_paths(&self) -> Vec<PathBuf> {
        self.library
            .visible_recents(&self.settings.recent_files)
            .into_iter()
            .filter(|path| !crate::library::is_recording(path) && !crate::album::is_album(path))
            .collect()
    }

    pub(super) fn remember_browse_direction(&mut self, next: &std::path::Path) {
        let paths = self.recent_project_paths();
        let active = self.project_path.as_ref().or(self.last_path.as_ref());
        if let (Some(previous), Some(next)) = (
            paths.iter().position(|p| Some(p) == active),
            paths.iter().position(|p| p == next),
        ) && previous != next
        {
            self.recent_browse_forward = next > previous;
        }
    }

    fn prefetch_recent(&self, ctx: &egui::Context) {
        if self.busy
            || !self.settings.recents_open
            || !matches!(self.view, View::Editor | View::Viewer)
            || !self.workspace_unobscured()
            || self.editor.has_modal()
            || self.hidden.load(Ordering::Relaxed)
        {
            return;
        }
        let Some(loader) = &self.image_loader else {
            return;
        };
        let Some(active) = self.project_path.as_ref().or(self.last_path.as_ref()) else {
            return;
        };
        let mut projects = self
            .library
            .visible_recent_order(&self.settings.recent_files)
            .filter(|path| crate::project_store::is_project(path));
        let mut previous = None;
        loop {
            let Some(path) = projects.next() else { return };
            if path == active {
                break;
            }
            previous = Some(path);
        }
        let next = projects.next();
        let candidate = if self.recent_browse_forward {
            next.or(previous)
        } else {
            previous.or(next)
        };
        if let Some(path) = candidate {
            loader.prefetch(
                path.clone(),
                ctx.input(|i| i.max_texture_side).max(1) as u32,
            );
        }
    }

    fn recents_keyboard(&mut self, ctx: &egui::Context) {
        if self.busy
            || !self.settings.recents_open
            || self.capture_hotkey_editor.is_some()
            || self.guide_open
            || self.help.open
            || self.about_open
            || self.updates.open
            || self.appearance_open
            || self.recovery.prompt
            || self.pending_action.is_some()
            || self.file_dialog.is_some()
            || self.save_as_panel.open
            || self.editor.has_modal()
            || !self.editor.autosave_ready()
            || egui::Popup::is_any_open(ctx)
            || ctx.input(|input| !input.focused || input.pointer.any_down())
        {
            return;
        }
        let Some((key, range)) = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key: key @ (egui::Key::ArrowLeft | egui::Key::ArrowRight),
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.is_none() || *modifiers == egui::Modifiers::SHIFT => {
                    Some((*key, modifiers.shift))
                }
                _ => None,
            })
        }) else {
            return;
        };
        let active = self.project_path.as_ref().or(self.last_path.as_ref());
        let strip_focus = self.library.recents_have_focus(ctx);
        if !strip_focus {
            let Some(document) = &self.document else {
                return;
            };
            let can_browse = match self.view {
                View::Editor => self.editor.can_browse_recents(ctx, document),
                View::Viewer => ctx.memory(|memory| memory.focused().is_none()),
                _ => false,
            };
            if !can_browse || active.is_none() {
                return;
            }
        }
        if range {
            // Shift follows all visible thumbnails, just like Shift-click.
            // Plain arrows keep browsing image projects only.
            let start = if strip_focus { None } else { active };
            self.library
                .extend_recent_range(ctx, &self.settings.recent_files, start);
            return;
        }
        if !matches!(self.view, View::Editor | View::Viewer) || self.document.is_none() {
            return;
        }
        let visible = self.recent_project_paths();
        let Some(index) = visible.iter().position(|path| Some(path) == active) else {
            return;
        };
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        let next = if key == egui::Key::ArrowRight {
            visible.get(index + 1)
        } else {
            index.checked_sub(1).and_then(|index| visible.get(index))
        };
        if let Some(path) = next.cloned() {
            self.library.navigate_recent_to(path.clone());
            self.library_action(ctx, LibraryAction::Open(path));
        }
    }

    pub(super) fn recents_after_trash(
        &self,
        active: &std::path::Path,
        removed: &[PathBuf],
    ) -> std::collections::VecDeque<PathBuf> {
        let visible = self.library.visible_recents(&self.settings.recent_files);
        let pivot = visible.iter().position(|path| path == active);
        let (before, after) = match pivot {
            Some(index) => (&visible[..index], &visible[index + 1..]),
            None => (&visible[..0], visible.as_slice()),
        };
        // Follow the visible strip: next to the right, then nearest to the left.
        // Exclude every removed/missing item in a batch, including companions.
        after
            .iter()
            .chain(before.iter().rev())
            .filter(|path| !crate::album::is_album(path) && !removed.contains(path))
            .cloned()
            .collect()
    }

    pub(super) fn open_next_recent_after_trash(&mut self, ctx: &egui::Context) {
        let Some(mut remaining) = self.remaining_recents_after_trash.take() else {
            return;
        };
        if self.quit_after_work {
            return;
        }
        while let Some(path) = remaining.pop_front() {
            // The native player opens synchronously and does not send MissingOpen.
            if video_session::is_video_path(&path) && crate::library_files::is_missing(&path) {
                self.forget_missing_recent(&path);
                continue;
            }
            // Returning to the image behind a video must preserve its undo history.
            if self.project_path.as_ref() == Some(&path) && self.document.is_some() {
                return;
            }
            let trash_error = self.error.take();
            self.open_path(ctx, path, true);
            if self.error.is_none() {
                self.error = trash_error;
            }
            // Only an in-flight image load can ask us to try another neighbor.
            if self.opening_image {
                self.remaining_recents_after_trash = Some(remaining);
            }
            return;
        }
    }

    pub(super) fn forget_missing_recent(&mut self, path: &PathBuf) {
        self.settings.recent_files.retain(|p| p != path);
        self.library.files_removed(std::slice::from_ref(path));
        self.sync_library_references();
    }

    pub(super) fn remember_opened_recent(&mut self, path: PathBuf) {
        let visible = self.library.recent_paths(&self.settings.recent_files);
        self.library.unhide_recent(&path);
        if storage::remember_opened_recent(&mut self.settings, path, &visible) {
            self.persist_settings();
        }
    }

    pub(super) fn promote_edited_recent(&mut self, ctx: &egui::Context) {
        if self.busy || !self.editor.autosave_ready() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let revision = self.history.revision();
        if revision == self.recent_revision {
            return;
        }
        self.recent_revision = revision;
        if self.document.as_ref().is_some_and(|d| self.history.is_dirty(d))
            && let Some(path) = self.project_path.as_ref().or(self.last_path.as_ref())
            // Never resurrect an entry removed by the availability guard or user.
            && self.settings.recent_files.contains(path)
        {
            self.remember_recent(path.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> Document {
        Document {
            image: Arc::new(image::RgbaImage::new(100, 80)),
            geometry: Default::default(),
            annotations: vec![],
        }
    }

    fn finish_recent_open(app: &mut MyImageApp, ctx: &egui::Context) {
        while app.busy {
            let event = app.work_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            app.work_tx.send(event).unwrap();
            app.handle_events(ctx);
        }
    }

    fn strip_app() -> (tempfile::TempDir, MyImageApp, egui::Context, Vec<PathBuf>) {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<_> = (0..12)
            .map(|i| dir.path().join(format!("Image-{i:02}.myimage")))
            .collect();
        for path in &paths {
            document::save_project(&document(), path).unwrap();
        }
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = dir.path().to_owned();
        app.settings.recent_files = paths.clone();
        app.settings.recents_open = true;
        app.guide_open = false;
        app.view = View::Editor;
        app.install_document_state(
            document::load_project(&paths[0]).unwrap(),
            Some(paths[0].clone()),
        );
        (dir, app, ctx, paths)
    }

    #[test]
    fn strip_prefetch_follows_direction_and_skips_hidden_projects_without_editing_history() {
        let (_dir, mut app, ctx, paths) = strip_app();
        app.begin_open(&ctx, paths[2].clone(), true);
        finish_recent_open(&mut app, &ctx);
        app.prefetch_recent(&ctx);
        let (candidate, _) = app
            .image_loader
            .as_ref()
            .unwrap()
            .warmed
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert_eq!(candidate, std::fs::canonicalize(&paths[3]).unwrap());
        let order = app.settings.recent_files.clone();
        let state = app.document.as_ref().unwrap().edit_state();
        assert!(!app.busy && !app.has_unsaved_edits());
        assert_eq!(app.project_path.as_ref(), Some(&paths[2]));
        assert_eq!(app.document.as_ref().unwrap().edit_state(), state);
        app.begin_open(&ctx, paths[3].clone(), true);
        finish_recent_open(&mut app, &ctx);
        app.begin_open(&ctx, paths[2].clone(), true);
        finish_recent_open(&mut app, &ctx);
        assert!(!app.recent_browse_forward);
        app.settings.library.hidden_recents.insert(paths[1].clone());
        app.library = LibraryPanel::with_preferences(app.settings.library.clone());
        app.prefetch_recent(&ctx);
        let (candidate, _) = app
            .image_loader
            .as_ref()
            .unwrap()
            .warmed
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        assert_eq!(candidate, std::fs::canonicalize(&paths[0]).unwrap());
        assert_eq!(app.settings.recent_files, order);
        assert_eq!(app.project_path.as_ref(), Some(&paths[2]));
        assert!(!app.busy && !app.has_unsaved_edits());
    }

    fn strip_frame(
        app: &mut MyImageApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let time = ctx.input(|input| input.time) + 0.2;
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900., 700.))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ctx| {
                app.recents_panel(ctx);
                egui::CentralPanel::default().show(ctx, |ui| app.workspace_ui(ui, ctx));
            },
        )
    }

    #[test]
    fn editor_opens_small_images_at_actual_size_and_can_disable_automatic_shrinking() {
        let (_dir, mut app, ctx, _) = strip_app();
        let mut large = document();
        large.image = Arc::new(image::RgbaImage::new(1400, 1000));
        let control = |frame: &egui::FullOutput, prefix: &str| {
            frame.shapes.iter().find_map(|entry| {
                if let egui::Shape::Text(text) = &entry.shape {
                    let center = text.pos + text.galley.size() * 0.5;
                    (text.galley.job.text.starts_with(prefix) && entry.clip_rect.contains(center))
                        .then_some(center)
                } else {
                    None
                }
            })
        };
        let settled = |app: &mut MyImageApp| {
            strip_frame(app, &ctx, vec![]);
            strip_frame(app, &ctx, vec![])
        };
        assert!(control(&settled(&mut app), "100% ▾").is_some());

        app.install_document_state(large.clone(), None);
        let zoom = control(&settled(&mut app), "Fit · ").expect("oversized image is fitted");
        click_strip_point(&mut app, &ctx, zoom);
        let actual =
            control(&settled(&mut app), "Actual size · 100%").expect("actual size command");
        click_strip_point(&mut app, &ctx, actual);

        let zoom = control(&settled(&mut app), "100% ▾").expect("actual size at 100%");
        click_strip_point(&mut app, &ctx, zoom);
        let shrink = control(&settled(&mut app), "Shrink large images on open")
            .expect("automatic shrinking option");
        click_strip_point(&mut app, &ctx, shrink);
        assert!(!app.settings.editor_shrink_to_fit);
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::Escape, egui::Modifiers::NONE),
        );

        app.install_document_state(large, None);
        assert!(control(&settled(&mut app), "100% ▾").is_some());
    }

    fn arrow(key: egui::Key, modifiers: egui::Modifiers) -> Vec<egui::Event> {
        [true, false]
            .into_iter()
            .map(|pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            })
            .collect()
    }

    fn strip_label(output: &egui::FullOutput, path: &std::path::Path) -> Option<Pos2> {
        let name = path.file_name().unwrap().to_string_lossy();
        output.shapes.iter().find_map(|entry| {
            if let egui::Shape::Text(text) = &entry.shape {
                let center = text.pos + text.galley.size() * 0.5;
                (text.galley.job.text == name && entry.clip_rect.contains(center)).then_some(center)
            } else {
                None
            }
        })
    }

    fn click_strip_point(app: &mut MyImageApp, ctx: &egui::Context, pos: Pos2) {
        for pressed in [true, false] {
            strip_frame(
                app,
                ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    }

    #[test]
    fn recents_escape_clears_thumbnails_and_keeps_the_open_file() {
        let (_dir, mut app, ctx, paths) = strip_app();
        ctx.enable_accesskit();
        let escape = || arrow(egui::Key::Escape, egui::Modifiers::NONE);
        let has_button = |out: &egui::FullOutput, name: &str| {
            out.platform_output
                .accesskit_update
                .as_ref()
                .unwrap()
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some(name))
        };
        let trash = "Move selected files to Trash…";
        for _ in 0..3 {
            strip_frame(&mut app, &ctx, vec![]);
        }
        let output = strip_frame(&mut app, &ctx, vec![]);
        // Aim at the image, clear of the horizontal scroll bar over its caption.
        let thumbnail =
            |out: &egui::FullOutput| strip_label(out, &paths[0]).unwrap() - egui::vec2(0., 24.);
        let at = thumbnail(&output);
        click_strip_point(&mut app, &ctx, at);
        assert!(app.library.recents_have_focus(&ctx));
        // No idle frame between the thumbnail click and Escape.
        strip_frame(&mut app, &ctx, escape());
        let out = strip_frame(&mut app, &ctx, vec![]);
        assert!(!has_button(&out, trash));
        assert!(!has_button(&out, "Move to Album…"));

        let at = thumbnail(&out);
        click_strip_point(&mut app, &ctx, at);
        assert!(
            app.library.recents_have_focus(&ctx),
            "second click at {at:?}"
        );
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::A, egui::Modifiers::COMMAND),
        );
        let out = strip_frame(&mut app, &ctx, vec![]);
        assert!(has_button(&out, trash));
        assert!(has_button(&out, "Move to Album…"));
        assert!(!has_button(&out, "Clear selection"));
        assert!(out.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "12 selected")
        ));

        let at = thumbnail(&out);
        for pressed in [true, false] {
            strip_frame(
                &mut app,
                &ctx,
                vec![egui::Event::PointerButton {
                    pos: at,
                    pressed,
                    button: egui::PointerButton::Secondary,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        strip_frame(&mut app, &ctx, vec![]);
        assert!(egui::Popup::is_any_open(&ctx));
        strip_frame(&mut app, &ctx, escape());
        assert!(!egui::Popup::is_any_open(&ctx));
        assert!(has_button(&strip_frame(&mut app, &ctx, vec![]), trash));
        strip_frame(&mut app, &ctx, escape());
        assert!(!has_button(&strip_frame(&mut app, &ctx, vec![]), trash));
        assert_eq!(app.project_path.as_ref(), Some(&paths[0]));
        assert_eq!(app.settings.recent_files, paths);
        assert!(!app.busy && app.file_dialog.is_none());
    }

    #[test]
    fn strip_shift_arrows_extend_reverse_scroll_and_clear_without_opening() {
        let (_dir, mut app, ctx, paths) = strip_app();
        app.settings.library.hidden_recents.insert(paths[1].clone());
        app.library = LibraryPanel::with_preferences(app.settings.library.clone());
        let right = || arrow(egui::Key::ArrowRight, egui::Modifiers::SHIFT);
        let left = || arrow(egui::Key::ArrowLeft, egui::Modifiers::SHIFT);
        let count = |out: &egui::FullOutput, n| {
            out.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == format!("{n} selected"))
            })
        };
        for _ in 0..3 {
            strip_frame(&mut app, &ctx, vec![]);
        }
        // Start from the current image without first clicking its thumbnail.
        let out = strip_frame(&mut app, &ctx, right());
        assert!(count(&out, 2));
        assert!(app.library.recents_have_focus(&ctx));
        assert!(count(&strip_frame(&mut app, &ctx, right()), 3));
        assert!(count(&strip_frame(&mut app, &ctx, left()), 2));
        for _ in 0..paths.len() {
            strip_frame(&mut app, &ctx, right());
        }
        let out = strip_frame(&mut app, &ctx, vec![]);
        assert!(count(&out, 11));
        assert!(strip_label(&out, paths.last().unwrap()).is_some());
        assert!(count(&strip_frame(&mut app, &ctx, left()), 10));
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(!count(&strip_frame(&mut app, &ctx, vec![]), 10));
        assert_eq!(app.project_path.as_ref(), Some(&paths[0]));
        assert_eq!(app.settings.recent_files, paths);
        assert!(!app.busy && !app.has_unsaved_edits());
    }

    #[test]
    fn strip_shift_arrows_select_from_a_clicked_thumbnail_even_on_home() {
        let (_dir, mut app, ctx, paths) = strip_app();
        let mut output = strip_frame(&mut app, &ctx, vec![]);
        for _ in 0..3 {
            output = strip_frame(&mut app, &ctx, vec![]);
        }
        click_strip_point(
            &mut app,
            &ctx,
            strip_label(&output, &paths[0]).unwrap() - egui::vec2(0., 24.),
        );
        app.view = View::Home;
        app.document = None;
        let right = arrow(egui::Key::ArrowRight, egui::Modifiers::SHIFT);
        let out = strip_frame(&mut app, &ctx, [right.clone(), right].concat());
        assert!(out.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "3 selected")
        ));
        assert!(app.view == View::Home && !app.busy);
    }

    #[test]
    fn strip_arrows_open_neighbors_keep_order_and_scroll_without_wrapping() {
        let (_dir, mut app, ctx, paths) = strip_app();
        app.settings.library.hidden_recents.insert(paths[1].clone());
        let visible: Vec<_> = paths.iter().filter(|p| **p != paths[1]).cloned().collect();
        app.library = LibraryPanel::with_preferences(app.settings.library.clone());
        for _ in 0..3 {
            strip_frame(&mut app, &ctx, vec![]);
        }
        let output = strip_frame(&mut app, &ctx, vec![]);
        click_strip_point(&mut app, &ctx, strip_label(&output, &paths[0]).unwrap());
        strip_frame(&mut app, &ctx, vec![]);
        assert!(app.library.recents_have_focus(&ctx));
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::ArrowLeft, egui::Modifiers::NONE),
        );
        assert!(!app.busy, "Left stays at the first thumbnail");
        for path in &paths[2..] {
            strip_frame(
                &mut app,
                &ctx,
                arrow(egui::Key::ArrowRight, egui::Modifiers::NONE),
            );
            assert!(app.busy && app.opening_image);
            finish_recent_open(&mut app, &ctx);
            for _ in 0..3 {
                strip_frame(&mut app, &ctx, vec![]);
            }
            let output = strip_frame(&mut app, &ctx, vec![]);
            assert_eq!(app.project_path.as_ref(), Some(path));
            assert!(
                strip_label(&output, path).is_some(),
                "active thumbnail must scroll into view: {path:?}"
            );
            assert!(app.library.recents_have_focus(&ctx));
            assert_eq!(
                app.library.recent_paths(&app.settings.recent_files),
                visible
            );
        }
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::ArrowRight, egui::Modifiers::NONE),
        );
        assert!(!app.busy, "Right stays at the last thumbnail");
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::ArrowLeft, egui::Modifiers::NONE),
        );
        finish_recent_open(&mut app, &ctx);
        assert_eq!(app.project_path.as_ref(), Some(&paths[10]));
        assert_eq!(
            app.library.recent_paths(&app.settings.recent_files),
            visible
        );
    }

    #[test]
    fn strip_arrows_save_edits_before_opening_and_leave_other_key_scopes_alone() {
        let (_dir, mut app, ctx, paths) = strip_app();
        for _ in 0..3 {
            strip_frame(&mut app, &ctx, vec![]);
        }
        let output = strip_frame(&mut app, &ctx, vec![]);
        click_strip_point(&mut app, &ctx, strip_label(&output, &paths[0]).unwrap());
        let doc = app.document.as_mut().unwrap();
        let before = doc.edit_state();
        doc.geometry.flip_horizontal = true;
        app.history.commit(before, doc);
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::ArrowRight, egui::Modifiers::NONE),
        );
        assert!(
            app.project_session.saving && app.busy,
            "save before replacing the edited project"
        );
        assert_eq!(app.project_path.as_ref(), Some(&paths[0]));
        finish_recent_open(&mut app, &ctx);
        assert_eq!(app.project_path.as_ref(), Some(&paths[1]));
        assert!(
            document::load_project(&paths[0])
                .unwrap()
                .geometry
                .flip_horizontal
        );
        assert!(!app.has_unsaved_edits());
        strip_frame(&mut app, &ctx, vec![]);
        for modifiers in [
            egui::Modifiers::SHIFT,
            egui::Modifiers::CTRL,
            egui::Modifiers::ALT,
            egui::Modifiers::COMMAND,
        ] {
            strip_frame(&mut app, &ctx, arrow(egui::Key::ArrowRight, modifiers));
            assert!(!app.busy);
            assert_eq!(app.project_path.as_ref(), Some(&paths[1]));
        }
        for blocked in ["closed", "busy", "dialog", "control", "popup"] {
            app.settings.recents_open = blocked != "closed";
            app.busy = blocked == "busy";
            app.about_open = blocked == "dialog";
            if blocked == "control" {
                ctx.memory_mut(|m| m.request_focus(egui::Id::new("focused-editor-control")));
            }
            if blocked == "popup" {
                egui::Popup::open_id(&ctx, egui::Id::new("open-strip-menu"));
            }
            strip_frame(
                &mut app,
                &ctx,
                arrow(egui::Key::ArrowRight, egui::Modifiers::NONE),
            );
            assert!(!app.opening_image, "no project navigation while {blocked}");
            assert_eq!(app.project_path.as_ref(), Some(&paths[1]));
            app.busy = false;
            app.about_open = false;
            app.settings.recents_open = true;
            egui::Popup::close_all(&ctx);
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
    }

    #[test]
    fn strip_arrows_preserve_annotation_nudging_and_browse_from_an_empty_canvas() {
        let (_dir, mut app, ctx, paths) = strip_app();
        let mut doc = document();
        doc.annotations.push(crate::markup_tests::object(
            document::AnnotationKind::Arrow,
            [20., 20.],
            [80., 60.],
        ));
        document::save_project(&doc, &paths[0]).unwrap();
        app.install_document_state(doc, Some(paths[0].clone()));
        app.editor.use_object_selection();
        for _ in 0..3 {
            strip_frame(&mut app, &ctx, vec![]);
        }
        let output = strip_frame(&mut app, &ctx, vec![]);
        let texture = app.last_texture.as_ref().unwrap().id();
        let image_rect = ctx
            .tessellate(output.shapes, output.pixels_per_point)
            .into_iter()
            .find_map(|p| match p.primitive {
                egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id == texture => {
                    Some(mesh.calc_bounds())
                }
                _ => None,
            })
            .unwrap();
        click_strip_point(&mut app, &ctx, image_rect.center());
        let before = app.document.as_ref().unwrap().annotations[0].clone();
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::ArrowRight, egui::Modifiers::NONE),
        );
        assert!(
            !app.busy,
            "selected annotations must nudge instead of opening a file"
        );
        let after = &app.document.as_ref().unwrap().annotations[0];
        assert_eq!(after.start.x, before.start.x + 1.);
        assert_eq!(after.end.x, before.end.x + 1.);
        assert_eq!(app.project_path.as_ref(), Some(&paths[0]));
        // Clicking empty canvas clears the selection while keeping canvas focus.
        click_strip_point(
            &mut app,
            &ctx,
            image_rect.min + image_rect.size() * egui::vec2(0.1, 0.8),
        );
        strip_frame(
            &mut app,
            &ctx,
            arrow(egui::Key::ArrowRight, egui::Modifiers::NONE),
        );
        assert!(app.busy);
        finish_recent_open(&mut app, &ctx);
        assert_eq!(app.project_path.as_ref(), Some(&paths[1]));
        assert_eq!(
            document::load_project(&paths[0]).unwrap().annotations[0]
                .start
                .x,
            before.start.x + 1.
        );
    }

    #[test]
    fn deleting_an_open_recent_advances_right_then_left_without_reordering_the_strip() {
        for (active, deleted, expected) in [
            (0, vec![0], Some(1)),
            (1, vec![1], Some(2)),
            (3, vec![3], Some(2)),
            (1, vec![0, 1, 2], Some(3)),
            (2, vec![2, 3], Some(1)),
            (1, vec![0, 1, 2, 3], None),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let paths: Vec<_> = (0..4)
                .map(|i| dir.path().join(format!("{i}.myimage")))
                .collect();
            for (i, path) in paths.iter().enumerate() {
                let mut doc = document();
                doc.image = Arc::new(image::RgbaImage::from_pixel(
                    4,
                    4,
                    image::Rgba([i as u8, 50, 100, 255]),
                ));
                document::save_project(&doc, path).unwrap();
            }
            let ctx = egui::Context::default();
            let mut app =
                MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
            app.install_document_state(
                document::load_project(&paths[active]).unwrap(),
                Some(paths[active].clone()),
            );
            app.last_path = Some(paths[active].clone());
            app.settings.recent_files = paths.clone();
            app.view = View::Editor;
            let removed: Vec<_> = deleted.iter().map(|&i| paths[i].clone()).collect();
            for path in &removed {
                std::fs::remove_file(path).unwrap();
            }
            app.file_operation_finished(
                &ctx,
                crate::library_files::Outcome {
                    removed: removed.clone(),
                    ..Default::default()
                },
            );
            assert!(matches!(app.view, View::Editor));
            assert!(app.document.is_none());
            assert_eq!(app.busy, expected.is_some());
            finish_recent_open(&mut app, &ctx);
            assert!(matches!(app.view, View::Editor));
            assert_eq!(app.project_path.as_ref(), expected.map(|i| &paths[i]));
            if let Some(index) = expected {
                assert_eq!(
                    app.document.as_ref().unwrap().image.get_pixel(0, 0)[0],
                    index as u8
                );
                assert!(app.last_texture.is_some());
            }
            assert!(!app.has_unsaved_edits());
            assert!(app.remaining_recents_after_trash.is_none());
            let remaining: Vec<_> = paths
                .iter()
                .filter(|path| !removed.contains(path))
                .cloned()
                .collect();
            assert_eq!(
                app.library.recent_paths(&app.settings.recent_files),
                remaining
            );
            app.autosave_project(&ctx);
            assert!(!app.busy);
            assert!(removed.iter().all(|path| !path.exists()));
        }
    }

    #[test]
    fn deleting_a_video_opens_the_next_image_past_albums_and_missing_recordings() {
        let (dir, mut app, ctx, paths) = strip_app();
        let recording = dir.path().join("open.mp4");
        let album = dir.path().join("trip.bedizalbum");
        let missing = dir.path().join("missing.mov");
        app.settings.recent_files = vec![
            paths[0].clone(),
            recording.clone(),
            album.clone(),
            missing,
            paths[1].clone(),
        ];
        app.view = View::Video;
        app.video_path = Some(recording.clone());
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![recording],
                ..Default::default()
            },
        );
        assert!(app.view == View::Editor);
        finish_recent_open(&mut app, &ctx);
        assert_eq!(app.project_path.as_ref(), Some(&paths[1]));
        assert_eq!(
            app.settings.recent_files,
            [paths[0].clone(), album, paths[1].clone()]
        );
        assert!(app.remaining_recents_after_trash.is_none());
        assert!(app.error.is_none());
    }

    #[test]
    fn deleting_the_last_video_returns_to_the_previous_image_with_its_edits_intact() {
        let (dir, mut app, ctx, paths) = strip_app();
        let recording = dir.path().join("last.mov");
        app.settings.recent_files = vec![paths[0].clone(), recording.clone()];
        let doc = app.document.as_mut().unwrap();
        let before = doc.edit_state();
        doc.geometry.flip_horizontal = true;
        app.history.commit(before, doc);
        app.view = View::Video;
        app.video_path = Some(recording.clone());
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![recording],
                ..Default::default()
            },
        );
        assert!(app.view == View::Editor);
        assert!(!app.busy);
        assert!(app.document.as_ref().unwrap().geometry.flip_horizontal);
        assert!(app.has_unsaved_edits());
        assert!(app.history.undo(app.document.as_mut().unwrap()));
        assert!(!app.document.as_ref().unwrap().geometry.flip_horizontal);
        assert!(app.remaining_recents_after_trash.is_none());
    }

    #[test]
    fn deleting_a_video_saves_edits_before_replacing_the_previous_image() {
        let (dir, mut app, ctx, paths) = strip_app();
        let recording = dir.path().join("recording.mp4");
        app.settings.recent_files = vec![paths[0].clone(), recording.clone(), paths[1].clone()];
        let doc = app.document.as_mut().unwrap();
        let before = doc.edit_state();
        doc.geometry.flip_vertical = true;
        app.history.commit(before, doc);
        app.view = View::Video;
        app.video_path = Some(recording.clone());
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![recording],
                ..Default::default()
            },
        );
        finish_recent_open(&mut app, &ctx);
        assert_eq!(app.project_path.as_ref(), Some(&paths[1]));
        assert!(
            document::load_project(&paths[0])
                .unwrap()
                .geometry
                .flip_vertical
        );
        assert!(app.remaining_recents_after_trash.is_none());
    }

    #[test]
    fn deleting_another_item_or_failing_to_trash_the_open_video_keeps_playback() {
        let (dir, mut app, ctx, paths) = strip_app();
        let video = dir.path().join("playing.mp4");
        app.settings.recent_files.insert(0, video.clone());
        app.view = View::Video;
        app.video_path = Some(video.clone());
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![paths[1].clone()],
                errors: vec!["Could not move playing.mp4".into()],
                ..Default::default()
            },
        );
        assert!(app.view == View::Video);
        assert_eq!(app.video_path.as_ref(), Some(&video));
        assert!(!app.busy);
        assert_eq!(app.error.as_deref(), Some("Could not move playing.mp4"));
    }

    #[test]
    fn after_trash_the_closest_recording_can_follow_an_image_or_another_video() {
        let (_dir, mut app, _ctx, _) = strip_app();
        let paths: Vec<PathBuf> = [
            "left.mov",
            "one.myimage",
            "two.mp4",
            "three.MOV",
            "end.myimage",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        app.settings.recent_files = paths.clone();
        for (active, removed, expected) in [
            (1, vec![1], 2),
            (2, vec![2], 3),
            (3, vec![3, 4], 2),
            (2, vec![1, 2, 3, 4], 0),
        ] {
            let removed: Vec<_> = removed.into_iter().map(|i| paths[i].clone()).collect();
            assert_eq!(
                app.recents_after_trash(&paths[active], &removed).front(),
                Some(&paths[expected])
            );
        }
    }

    #[test]
    fn next_recent_skips_hidden_and_newly_missing_files_and_keeps_partial_delete_errors() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<_> = ["deleted", "hidden", "missing", "next"]
            .iter()
            .map(|name| dir.path().join(format!("{name}.myimage")))
            .collect();
        document::save_project(&document(), &paths[1]).unwrap();
        document::save_project(&document(), &paths[3]).unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.install_document_state(document(), Some(paths[0].clone()));
        app.settings.recent_files = paths.clone();
        app.settings.library.hidden_recents.insert(paths[1].clone());
        app.library = LibraryPanel::with_preferences(app.settings.library.clone());
        app.view = View::Editor;
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![paths[0].clone()],
                errors: vec!["A different selected file could not be moved to Trash".into()],
                ..Default::default()
            },
        );
        finish_recent_open(&mut app, &ctx);
        assert_eq!(app.project_path.as_ref(), Some(&paths[3]));
        assert!(!app.settings.recent_files.contains(&paths[2]));
        assert_eq!(
            app.library
                .recent_paths(&app.settings.recent_files)
                .as_slice(),
            std::slice::from_ref(&paths[3])
        );
        assert!(
            app.error
                .as_ref()
                .unwrap()
                .contains("could not be moved to Trash")
        );
        assert!(paths[1].exists());
        assert!(app.remaining_recents_after_trash.is_none());
    }

    #[test]
    fn failed_delete_or_pending_quit_does_not_open_a_different_recent() {
        let ctx = egui::Context::default();
        for quitting in [false, true] {
            let mut app =
                MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
            let active = PathBuf::from("active.myimage");
            app.install_document_state(document(), Some(active.clone()));
            app.settings.recent_files = vec![active.clone(), PathBuf::from("next.myimage")];
            app.view = View::Editor;
            app.quit_after_work = quitting;
            app.file_operation_finished(
                &ctx,
                if quitting {
                    crate::library_files::Outcome {
                        removed: vec![active.clone()],
                        ..Default::default()
                    }
                } else {
                    crate::library_files::Outcome {
                        errors: vec!["Permission denied".into()],
                        ..Default::default()
                    }
                },
            );
            assert!(!app.busy);
            assert!(app.remaining_recents_after_trash.is_none());
            assert!(app.work_rx.try_recv().is_err());
            if !quitting {
                assert_eq!(app.project_path.as_ref(), Some(&active));
                assert!(app.document.is_some());
                assert_eq!(app.error.as_deref(), Some("Permission denied"));
            }
        }
    }

    #[test]
    fn a_corrupt_next_recent_reports_the_open_failure_without_removing_that_file() {
        let dir = tempfile::tempdir().unwrap();
        let removed = dir.path().join("deleted.myimage");
        let corrupt = dir.path().join("corrupt.myimage");
        std::fs::write(&corrupt, b"not a project").unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.install_document_state(document(), Some(removed.clone()));
        app.settings.recent_files = vec![removed.clone(), corrupt.clone()];
        app.view = View::Editor;
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![removed],
                ..Default::default()
            },
        );
        finish_recent_open(&mut app, &ctx);
        assert!(app.error.is_some());
        assert!(matches!(app.view, View::Editor));
        assert!(app.remaining_recents_after_trash.is_none());
        assert!(app.document.is_none());
        assert!(app.settings.recent_files.contains(&corrupt));
        assert_eq!(std::fs::read(&corrupt).unwrap(), b"not a project");
    }

    #[test]
    fn deleting_the_last_open_project_keeps_editor_visible_and_does_not_recreate_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let removed = dir.path().join("deleted.myimage");
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.guide_open = false;
        app.install_document_state(document(), Some(removed.clone()));
        app.last_path = Some(removed.clone());
        app.settings.recent_files = vec![removed.clone()];
        app.view = View::Editor;
        // Simulate a completed Trash operation; no real user files are moved.
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![removed.clone()],
                ..Default::default()
            },
        );
        assert!(matches!(app.view, View::Editor));
        assert!(app.document.is_none());
        assert!(app.project_path.is_none());
        assert!(app.last_image.is_none());
        assert!(!app.has_unsaved_edits());
        app.autosave_project(&ctx);
        assert!(!app.busy);
        assert!(app.work_rx.try_recv().is_err());
        assert!(!removed.exists());
        assert!(app.settings.recent_files.is_empty());
        for busy in [false, true] {
            app.busy = busy;
            app.status = "Opening image…".into();
            for _ in 0..3 {
                let frame = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 800.))),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| app.workspace_ui(ui, ctx));
                    },
                );
                let text: String = frame
                    .shapes
                    .iter()
                    .filter_map(|shape| {
                        if let egui::Shape::Text(text) = &shape.shape {
                            Some(text.galley.job.text.as_str())
                        } else {
                            None
                        }
                    })
                    .collect();
                assert!(!text.contains("pick a way to begin"));
                assert!(!text.contains("Start from a template"));
                assert!(text.contains(if busy {
                    "Opening image…"
                } else {
                    "Nothing open yet"
                }));
            }
        }
    }

    #[test]
    fn deleting_the_open_project_from_library_keeps_library_and_remaining_recents() {
        let removed = PathBuf::from("deleted.myimage");
        let retained = PathBuf::from("retained.myimage");
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.install_document_state(document(), Some(removed.clone()));
        app.settings.recent_files = vec![removed.clone(), retained.clone()];
        app.view = View::Library;
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![removed],
                ..Default::default()
            },
        );
        assert!(matches!(app.view, View::Library));
        assert!(app.document.is_none());
        assert!(!app.busy);
        assert_eq!(app.settings.recent_files, vec![retained]);
    }

    #[test]
    fn skipping_trash_confirmation_still_saves_the_active_projects_unsaved_edits_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("active.myimage");
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.install_document_state(document(), Some(path.clone()));
        app.settings.confirm_trash = false;
        let doc = app.document.as_mut().unwrap();
        let before = doc.edit_state();
        doc.geometry.flip_horizontal = true;
        app.history.commit(before, doc);
        let edited = doc.edit_state();
        app.library_action(&ctx, LibraryAction::Trash(vec![path.clone()]));
        assert!(app.file_dialog.is_none());
        assert!(
            matches!(&app.after_save, Some(PendingAction::Files(crate::library_files::Operation::Trash(paths))) if paths.as_slice() == std::slice::from_ref(&path))
        );
        let WorkEvent::ProjectSaved(saved, state, result) =
            app.work_rx.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("The save must complete before any Trash operation");
        };
        assert_eq!(saved, path);
        assert_eq!(state, edited);
        result.unwrap();
        assert!(path.is_file());
        assert_eq!(document::load_project(&path).unwrap().edit_state(), edited);
        assert!(app.document.is_some());
    }

    #[test]
    fn trashing_other_recents_preserves_the_open_image_history_and_failed_entries() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        let paths: Vec<PathBuf> = [
            "active.myimage",
            "removed.myimage",
            "failed.myimage",
            "missing.myimage",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        app.install_document_state(document(), Some(paths[0].clone()));
        app.last_path = Some(paths[0].clone());
        app.settings.recent_files = paths.clone();
        app.view = View::Editor;
        let doc = app.document.as_mut().unwrap();
        let before = doc.edit_state();
        doc.geometry.flip_horizontal = true;
        app.history.commit(before, doc);
        let edited = doc.edit_state();
        let revision = app.history.revision();
        let image = doc.image.clone();
        app.file_operation_finished(
            &ctx,
            crate::library_files::Outcome {
                removed: vec![paths[1].clone()],
                missing: vec![paths[3].clone()],
                errors: vec!["failed.myimage: permission denied".into()],
                ..Default::default()
            },
        );
        assert_eq!(
            app.settings.recent_files,
            [paths[0].clone(), paths[2].clone()]
        );
        assert_eq!(app.project_path.as_ref(), Some(&paths[0]));
        assert_eq!(app.last_path.as_ref(), Some(&paths[0]));
        assert!(matches!(app.view, View::Editor));
        assert_eq!(app.history.revision(), revision);
        let doc = app.document.as_ref().unwrap();
        assert_eq!(doc.edit_state(), edited);
        assert!(Arc::ptr_eq(&doc.image, &image));
        assert!(app.history.is_dirty(doc));
        assert!(app.error.as_ref().unwrap().contains("permission denied"));
    }

    #[test]
    fn copying_a_recent_keeps_the_open_project_undo_history_and_order_intact() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        let paths: Vec<PathBuf> = ["active.myimage", "copied.png"].map(PathBuf::from).into();
        app.install_document_state(document(), Some(paths[0].clone()));
        app.last_path = Some(paths[0].clone());
        app.settings.recent_files = paths.clone();
        app.view = View::Editor;
        let doc = app.document.as_mut().unwrap();
        let before = doc.edit_state();
        doc.geometry.flip_horizontal = true;
        app.history.commit(before, doc);
        let edited = doc.edit_state();
        let revision = app.history.revision();
        let source = doc.image.clone();
        for result in [Ok([320, 240]), Err("Clipboard unavailable".into())] {
            let succeeded = result.is_ok();
            app.busy = true;
            app.work_tx
                .send(WorkEvent::FileCopied(paths[1].clone(), result))
                .unwrap();
            app.handle_events(&ctx);
            assert!(!app.busy);
            assert_eq!(app.error.is_none(), succeeded);
            if succeeded {
                assert!(app.status.contains("Copied to clipboard"));
            }
            assert_eq!(app.settings.recent_files, paths);
            assert_eq!(app.project_path.as_ref(), Some(&paths[0]));
            assert_eq!(app.last_path.as_ref(), Some(&paths[0]));
            assert!(matches!(app.view, View::Editor));
            assert_eq!(app.history.revision(), revision);
            let doc = app.document.as_ref().unwrap();
            assert_eq!(doc.edit_state(), edited);
            assert!(Arc::ptr_eq(&doc.image, &source));
            assert!(app.history.is_dirty(doc));
        }
    }

    #[test]
    fn opening_and_browsing_keep_recents_stable_but_completed_edits_promote_once() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        let paths: Vec<PathBuf> = ["new.myimage", "middle.myimage", "old.myimage"]
            .into_iter()
            .map(PathBuf::from)
            .collect();
        app.settings.recent_files = paths.clone();
        app.work_tx
            .send(WorkEvent::Opened(paths[1].clone(), true, Ok(document())))
            .unwrap();
        app.handle_events(&ctx);
        app.promote_edited_recent(&ctx);
        assert_eq!(app.settings.recent_files, paths);

        app.work_tx
            .send(WorkEvent::Prepared(
                paths[1].clone(),
                Ok(crate::image_loading::PreparedDocument {
                    document: document(),
                    warnings: Vec::new(),
                    source: Arc::new(egui::ColorImage::new([1, 1], vec![Color32::TRANSPARENT])),
                    composition: None,
                    max_side: 100,
                }),
            ))
            .unwrap();
        app.handle_events(&ctx);
        app.promote_edited_recent(&ctx);
        assert_eq!(app.settings.recent_files, paths);

        // View changes and a no-op property gesture are not document changes.
        app.zoom = 2.;
        app.fit = false;
        let d = app.document.as_mut().unwrap();
        app.history.commit(d.edit_state(), d);
        app.promote_edited_recent(&ctx);
        assert_eq!(app.settings.recent_files, paths);

        let d = app.document.as_mut().unwrap();
        let before = d.edit_state();
        d.geometry.flip_horizontal = true;
        app.history.commit(before, d);
        // A completed gesture is promoted once, after releasing the pointer.
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::PointerButton {
                    pos: egui::pos2(20., 20.),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |_| {},
        );
        app.promote_edited_recent(&ctx);
        assert_eq!(app.settings.recent_files, paths);
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::PointerButton {
                    pos: egui::pos2(20., 20.),
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |_| {},
        );
        app.promote_edited_recent(&ctx);
        assert_eq!(
            app.settings.recent_files,
            vec![paths[1].clone(), paths[0].clone(), paths[2].clone()]
        );
        let export = PathBuf::from("export.png");
        app.remember_recent(export.clone());
        app.promote_edited_recent(&ctx);
        assert_eq!(
            app.settings.recent_files[0], export,
            "An unchanged dirty project must not reclaim first place every frame"
        );

        let d = app.document.as_mut().unwrap();
        assert!(app.history.undo(d));
        app.promote_edited_recent(&ctx);
        assert_eq!(app.settings.recent_files[0], export);
        assert!(app.history.redo(app.document.as_mut().unwrap()));
        app.promote_edited_recent(&ctx);
        assert_eq!(app.settings.recent_files[0], paths[1]);

        app.settings.recent_files.retain(|p| p != &paths[1]);
        assert!(app.history.undo(app.document.as_mut().unwrap()));
        assert!(app.history.redo(app.document.as_mut().unwrap()));
        app.promote_edited_recent(&ctx);
        assert!(!app.settings.recent_files.contains(&paths[1]));
    }
}
