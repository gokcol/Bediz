use super::*;

fn favorite_label(all_favorites: bool) -> &'static str {
    if all_favorites {
        "Remove from Favorites"
    } else {
        "Add to Favorites"
    }
}

fn quick_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<appearance::Icon>,
    ink: Color32,
    active: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let open = icon.is_none()
        && egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let ink = appearance::satin_button(ui, rect, &response, active || open, ink);
    if let Some(icon) = icon {
        appearance::icon(ui.painter(), rect.center(), icon, ink, 18.);
    } else {
        for dx in [-6., 0., 6.] {
            ui.painter()
                .circle_filled(rect.center() + egui::vec2(dx, 0.), 1.7, ink);
        }
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint(label)
}

impl LibraryPanel {
    pub fn unhide_recent(&mut self, path: &Path) {
        if self.preferences.hidden_recents.remove(path) {
            self.preferences_dirty = true;
        }
    }
    pub(crate) fn restore_favorites(&mut self, paths: Vec<PathBuf>) {
        let previous = self.preferences.favorites.len();
        self.preferences.favorites.extend(paths);
        if previous != self.preferences.favorites.len() {
            self.preferences_dirty = true;
            self.collections_changed();
        }
    }
    pub(crate) fn restore_trash_preferences(&mut self, path: &Path, favorite: bool, hidden: bool) {
        if favorite && self.preferences.favorites.insert(path.to_owned()) {
            self.collections_changed();
            self.preferences_dirty = true;
        }
        if hidden && self.preferences.hidden_recents.insert(path.to_owned()) {
            self.preferences_dirty = true;
        }
    }

    fn toggle_favorites(&mut self, recent: bool, all_favorites: bool) {
        let selected = if recent {
            &self.recent_selection
        } else {
            &self.selection
        };
        for path in &selected.paths {
            if all_favorites {
                self.preferences.favorites.remove(path);
            } else {
                self.preferences.favorites.insert(path.clone());
            }
        }
        self.preferences_dirty = true;
        self.collections_changed();
    }

    pub(super) fn move_button(
        ui: &mut egui::Ui,
        selection: &FileSelection,
        wide: bool,
    ) -> Option<LibraryAction> {
        use appearance::{Icon, TileTone};
        if selection.paths.is_empty()
            || !selection
                .paths
                .iter()
                .all(|p| crate::project_store::is_project(p))
        {
            return None;
        }
        let label = "Move to Album…";
        let response = if wide {
            appearance::toolbar_action_button(ui, label, Icon::Album, true, true)
        } else {
            quick_button(
                ui,
                label,
                Some(Icon::Album),
                appearance::satin_ink(ui.ctx(), TileTone::Teal),
                true,
            )
        };
        response
            .clicked()
            .then(|| LibraryAction::MoveToAlbum(selection.list()))
    }

    // Use the same commands as the context menu so the picker, confirmations and
    // move history stay in the application, independent of the current layout.
    pub(super) fn selection_actions(&mut self, ui: &mut egui::Ui) -> Option<LibraryAction> {
        use appearance::{Icon, TileTone};
        let count = self.selection.paths.len();
        let p = appearance::palette(ui.ctx());
        let compact = ui.available_width() < 360.;
        let mut action = None;
        ui.spacing_mut().item_spacing.x = 4.;
        egui::Frame::NONE
            .corner_radius(12)
            .fill(p.cream)
            .inner_margin(egui::Margin::symmetric(9, 4))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!("{count} selected"))
                        .size(12.)
                        .strong()
                        .color(p.ink),
                );
            });
        if let Some(move_action) =
            Self::move_button(ui, &self.selection, ui.available_width() >= 400.)
        {
            action = Some(move_action);
        }
        if !compact {
            let all = self
                .selection
                .paths
                .iter()
                .all(|path| self.preferences.favorites.contains(path));
            if quick_button(
                ui,
                favorite_label(all),
                Some(Icon::Favorite),
                appearance::satin_ink(ui.ctx(), TileTone::Clay),
                all,
            )
            .clicked()
            {
                self.toggle_favorites(false, all);
            }
            if quick_button(
                ui,
                "Duplicate",
                Some(Icon::Copy),
                appearance::satin_ink(ui.ctx(), TileTone::Blue),
                false,
            )
            .clicked()
            {
                action = Some(LibraryAction::Duplicate(self.selection.list()));
            }
        }
        let trash = if p.is_dark() {
            Color32::from_rgb(255, 152, 146)
        } else {
            Color32::from_rgb(181, 48, 54)
        };
        if quick_button(ui, "Move to Trash…", Some(Icon::Trash), trash, false).clicked() {
            action = Some(LibraryAction::Trash(self.selection.list()));
        }
        let more = quick_button(ui, "Quick actions", None, p.ink, false);
        egui::Popup::menu(&more)
            .align(egui::RectAlign::TOP_START)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                if let Some(path) = self.selection.paths.first().cloned()
                    && let Some(next) = self.file_menu(ui, &path, false)
                {
                    action = Some(next);
                }
            });
        ui.separator();
        if quick_button(ui, "Clear selection", Some(Icon::Close), p.muted, false).clicked() {
            self.cancel_marquee();
            self.selection.clear();
        }
        action
    }

    pub(super) fn file_menu(
        &mut self,
        ui: &mut egui::Ui,
        path: &Path,
        recent: bool,
    ) -> Option<LibraryAction> {
        let selected = if recent {
            &self.recent_selection
        } else {
            &self.selection
        };
        let paths = selected.list();
        let single = paths.len() == 1;
        let mut action = None;
        let item = |ui: &mut egui::Ui, label: &str, icon, enabled| {
            appearance::action_button(ui, label, icon, enabled, false)
        };
        use appearance::Icon;
        ui.set_min_width(180.);
        if paths.len() > 1 {
            ui.strong(format!("{} selected", paths.len()));
            ui.separator();
        }
        let recording = library::is_recording(path);
        let album = crate::album::is_album(path);
        let (open_label, open_icon) = if album && !recent {
            ("Open steps", Icon::List)
        } else if album {
            ("Open album", Icon::Library)
        } else if recording {
            ("Play video", Icon::Play)
        } else {
            ("Open in Editor", Icon::Edit)
        };
        if item(ui, open_label, open_icon, single).clicked() {
            action = Some(LibraryAction::Open(path.to_owned()));
            ui.close();
        }
        // Recordings in the strip may be open in the native player. Offer
        // browser actions without image commands or renaming the active file.
        let recent_video = recent && recording;
        if !recent_video
            && item(ui, "Copy", Icon::Copy, single && !recording && !album)
                .hover_hint(
                    "Copy this saved image, including project annotations, to the clipboard",
                )
                .clicked()
        {
            action = Some(LibraryAction::Copy(path.to_owned()));
            ui.close();
        }
        if recent
            && !album
            && !recording
            && item(ui, "Reveal in Library", Icon::Library, single).clicked()
        {
            action = Some(LibraryAction::RevealLibrary(path.to_owned()));
            ui.close();
        }
        if item(
            ui,
            if cfg!(target_os = "macos") {
                "Reveal in Finder"
            } else {
                "Reveal in Explorer"
            },
            Icon::Open,
            single,
        )
        .clicked()
        {
            action = Some(LibraryAction::Reveal(path.to_owned()));
            ui.close();
        }
        ui.separator();
        let all_favorites = paths.iter().all(|p| self.preferences.favorites.contains(p));
        if item(ui, favorite_label(all_favorites), Icon::Favorite, true).clicked() {
            self.toggle_favorites(recent, all_favorites);
            ui.close();
        }
        if !recent_video && item(ui, "Rename…", Icon::Edit, single).clicked() {
            action = Some(LibraryAction::Rename(path.to_owned()));
            ui.close();
        }
        if !recent_video && item(ui, "Duplicate", Icon::Copy, true).clicked() {
            action = Some(LibraryAction::Duplicate(paths.clone()));
            ui.close();
        }
        if !paths.is_empty()
            && paths
                .iter()
                .all(|path| crate::project_store::is_project(path))
            && item(ui, "Move to Album…", Icon::Album, true).clicked()
        {
            action = Some(LibraryAction::MoveToAlbum(paths.clone()));
            ui.close();
        }
        if !recent_video && item(ui, "File info…", Icon::Info, single).clicked() {
            action = Some(LibraryAction::Info(path.to_owned()));
            ui.close();
        }
        ui.separator();
        if recent
            && item(ui, "Remove from Recents", Icon::Remove, true)
                .hover_hint("Keep the files in your library and on disk")
                .clicked()
        {
            self.preferences
                .hidden_recents
                .extend(paths.iter().cloned());
            self.preferences_dirty = true;
            self.recent_selection.clear();
            ui.close();
        }
        if item(ui, "Move to Trash…", Icon::Trash, true).clicked() {
            action = Some(LibraryAction::Trash(paths));
            ui.close();
        }
        action
    }
    pub(super) fn item_interaction(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        path: &Path,
        recent: bool,
        order: &[PathBuf],
    ) -> bool {
        if !recent && self.marquee.is_some() {
            return false;
        }
        let m = ui.input(|i| i.modifiers);
        let toggle = m.ctrl || m.command;
        let selection = if recent {
            &mut self.recent_selection
        } else {
            &mut self.selection
        };
        // macOS may translate Control-click into a secondary click.
        if response.clicked() || (response.secondary_clicked() && m.ctrl) {
            selection.click(path, order, toggle, m.shift);
            selection.focus = Some(response.id);
            response.request_focus();
            return !toggle && !m.shift;
        }
        if response.secondary_clicked() {
            selection.context(path);
            selection.focus = Some(response.id);
            response.request_focus();
        }
        false
    }
    pub fn reveal_in_library(&mut self, path: PathBuf) {
        self.collapsed_days.clear();
        self.collection = Collection::All;
        self.filter = DateFilter::All;
        self.search = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.selection.click(&path, &[], false, false);
        self.filter_dirty = true;
        self.reset_scroll = true;
    }
    pub fn forget_paths(&mut self, paths: &[PathBuf]) {
        for p in paths {
            self.preferences.favorites.remove(p);
            self.preferences.hidden_recents.remove(p);
        }
        self.selection.paths.retain(|p| !paths.contains(p));
        self.recent_selection.paths.retain(|p| !paths.contains(p));
        self.preferences_dirty = true;
        self.collections_changed();
    }
    pub fn renamed_path(&mut self, old: &Path, new: &Path) {
        if self.preferences.favorites.remove(old) {
            self.preferences.favorites.insert(new.to_owned());
            self.collections_changed();
        }
        if self.preferences.hidden_recents.remove(old) {
            self.preferences.hidden_recents.insert(new.to_owned());
        }
        for s in [&mut self.selection, &mut self.recent_selection] {
            if s.paths.remove(old) {
                s.paths.insert(new.to_owned());
            }
        }
        self.preferences_dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(
        ctx: &egui::Context,
        p: &mut LibraryPanel,
        recent: bool,
        paths: &[PathBuf],
        events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
    ) -> (egui::FullOutput, Option<LibraryAction>) {
        let mut action = None;
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 700.))),
                events,
                modifiers,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if recent {
                        action =
                            p.recents_ui(ui, Path::new("/test"), paths, Some(&paths[0]), false);
                    } else {
                        action = p.ui(ui, Path::new("/test"));
                    }
                });
            },
        );
        (out, action)
    }
    fn find(out: &egui::FullOutput, label: &str) -> Pos2 {
        find_text(out, |s| s == label).unwrap_or_else(|| panic!("Missing {label}"))
    }

    fn find_text(out: &egui::FullOutput, matches: impl Fn(&str) -> bool) -> Option<Pos2> {
        out.shapes.iter().find_map(|s| {
            if let egui::Shape::Text(t) = &s.shape {
                matches(&t.galley.job.text)
                    .then(|| Rect::from_min_size(t.pos, t.galley.size()).center())
            } else {
                None
            }
        })
    }
    #[test]
    fn recents_move_to_album_only_offers_eligible_selections() {
        let ctx = egui::Context::default();
        for (selected, eligible) in [
            (vec!["Picture.myimage"], true),
            (vec!["Video.mp4"], false),
            (vec!["Album.bedizalbum"], false),
            (vec!["Picture.myimage", "Video.mp4"], false),
            (vec!["Picture.myimage", "Album.bedizalbum"], false),
        ] {
            let mut panel = LibraryPanel::default();
            panel
                .recent_selection
                .paths
                .extend(selected.iter().map(PathBuf::from));
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    panel.file_menu(ui, Path::new(selected[0]), true);
                });
            });
            let offered = out.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Move to Album…")
            });
            assert_eq!(offered, eligible, "{selected:?}");
        }
    }

    #[test]
    fn library_and_recents_pointer_selection_delete_and_context_are_scoped() {
        for recent in [false, true] {
            let ctx = egui::Context::default();
            let mut p = LibraryPanel::default();
            p.root = Some("/test".into());
            p.needs_scan = false;
            let paths: Vec<PathBuf> = [
                "/test/Alpha.myimage",
                "/test/Beta.myimage",
                "/test/Gamma.myimage",
            ]
            .map(PathBuf::from)
            .into();
            p.entries = paths
                .iter()
                .map(|path| LibraryEntry {
                    path: path.clone(),
                    name: path.file_name().unwrap().to_string_lossy().into_owned(),
                    date: chrono::Local::now().date_naive(),
                    kind: EntryKind::Project,
                    modified: None,
                    created: None,
                    bytes: 1,
                })
                .collect();
            for _ in 0..3 {
                frame(&ctx, &mut p, recent, &paths, vec![], egui::Modifiers::NONE);
            }
            for (label, modifiers) in [
                ("Alpha.myimage", egui::Modifiers::CTRL),
                ("Beta.myimage", egui::Modifiers::COMMAND),
            ] {
                let (out, _) = frame(&ctx, &mut p, recent, &paths, vec![], modifiers);
                let pos = find(&out, label);
                for pressed in [true, false] {
                    let (_, action) = frame(
                        &ctx,
                        &mut p,
                        recent,
                        &paths,
                        vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers,
                            },
                        ],
                        modifiers,
                    );
                    assert!(action.is_none(), "Modifier click must not open an image");
                }
            }
            let s = if recent {
                &p.recent_selection
            } else {
                &p.selection
            };
            assert_eq!(s.paths.len(), 2);
            // Focus must persist across idle frames; Delete must target exactly the visible selection.
            frame(&ctx, &mut p, recent, &paths, vec![], egui::Modifiers::NONE);
            let (_, action) = frame(
                &ctx,
                &mut p,
                recent,
                &paths,
                vec![egui::Event::Key {
                    key: egui::Key::Delete,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                egui::Modifiers::NONE,
            );
            assert!(
                matches!(action,Some(LibraryAction::Trash(ref selected)) if selected.len()==2),
                "Delete did not target two files in recent={recent}"
            );
            let (out, _) = frame(&ctx, &mut p, recent, &paths, vec![], egui::Modifiers::NONE);
            let pos = find(&out, "Alpha.myimage");
            for pressed in [true, false] {
                frame(
                    &ctx,
                    &mut p,
                    recent,
                    &paths,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Secondary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    egui::Modifiers::NONE,
                );
            }
            let (out, _) = frame(&ctx, &mut p, recent, &paths, vec![], egui::Modifiers::NONE);
            find(&out, "2 selected");
            find(&out, "Move to Trash…");
            find(&out, "Duplicate");
            find(&out, "Copy");
            let at = find(&out, "Move to Album…");
            if recent {
                find(&out, "Remove from Recents");
            }
            for pressed in [true, false] {
                let (_, action) = frame(
                    &ctx,
                    &mut p,
                    recent,
                    &paths,
                    vec![
                        egui::Event::PointerMoved(at),
                        primary(at, pressed, egui::Modifiers::NONE),
                    ],
                    egui::Modifiers::NONE,
                );
                if pressed {
                    assert!(action.is_none());
                } else {
                    assert!(
                        matches!(action,Some(LibraryAction::MoveToAlbum(selected)) if selected==paths[..2])
                    );
                }
            }
        }
    }
    #[test]
    fn recents_removal_is_persistent_and_reopening_unhides_the_file() {
        let mut p = LibraryPanel::default();
        let path = PathBuf::from("/test/keep.myimage");
        p.preferences.hidden_recents.insert(path.clone());
        let json = serde_json::to_vec(&p.preferences).unwrap();
        p.preferences = serde_json::from_slice(&json).unwrap();
        assert!(p.preferences.hidden_recents.contains(&path));
        p.unhide_recent(&path);
        assert!(!p.preferences.hidden_recents.contains(&path));
        assert!(p.take_preferences_change().is_some());
    }
    fn selection_fixture(
        view: crate::library::GalleryView,
        count: usize,
    ) -> (egui::Context, LibraryPanel, Vec<PathBuf>) {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut panel = LibraryPanel::default();
        panel.root = Some("/test".into());
        panel.needs_scan = false;
        panel.preferences.view = view;
        panel.preferences.layout = LibraryLayout::Classic;
        panel.preferences.sort = crate::library::SortBy::Name;
        panel.preferences.descending = false;
        let paths: Vec<_> = (0..count)
            .map(|i| PathBuf::from(format!("/test/Project{i:02}.myimage")))
            .collect();
        panel.entries = paths
            .iter()
            .map(|path| LibraryEntry {
                path: path.clone(),
                name: path.file_name().unwrap().to_string_lossy().into_owned(),
                date: NaiveDate::from_ymd_opt(2026, 10, 28).unwrap(),
                kind: EntryKind::Project,
                modified: None,
                created: None,
                bytes: 1,
            })
            .collect();
        for _ in 0..3 {
            frame(
                &ctx,
                &mut panel,
                false,
                &paths,
                vec![],
                egui::Modifiers::NONE,
            );
        }
        (ctx, panel, paths)
    }
    fn bounds(out: &egui::FullOutput, label: &str) -> Rect {
        let b = out
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find_map(|(_, n)| (n.label() == Some(label)).then(|| n.bounds()).flatten())
            .unwrap_or_else(|| panic!("Missing {label}"));
        Rect::from_min_max(
            egui::pos2(b.x0 as f32, b.y0 as f32),
            egui::pos2(b.x1 as f32, b.y1 as f32),
        )
    }

    #[test]
    fn collection_rows_filter_media_and_keep_favorites_and_calendar_in_sync() {
        let (ctx, mut panel, paths) = selection_fixture(library::GalleryView::Grid, 6);
        panel.set_layout(LibraryLayout::GalleryCards);
        for (entry, kind) in panel.entries.iter_mut().zip([
            EntryKind::Image,
            EntryKind::Project,
            EntryKind::Recording,
            EntryKind::Recording,
            EntryKind::StepRecording,
            EntryKind::Album,
        ]) {
            entry.kind = kind;
        }
        panel
            .preferences
            .favorites
            .extend([paths[2].clone(), paths[4].clone(), paths[5].clone()]);
        panel.collections_changed();
        for (label, expected) in [
            ("Images (2)", vec![0, 1]),
            ("Videos (2)", vec![2, 3]),
            ("Step Captures (1)", vec![4]),
            ("Favorites (2)", vec![2, 4]),
            ("All files (5)", vec![0, 1, 2, 3, 4]),
        ] {
            click_control(&ctx, &mut panel, &paths, label);
            assert_eq!(panel.filtered, expected, "{label}");
            assert_eq!(
                panel.calendar[&2026][&10][&panel.entries[0].date],
                expected.len()
            );
        }
    }

    #[test]
    fn five_library_views_preserve_search_date_selection_and_thumbnail_cache() {
        let (ctx, mut panel, paths) = selection_fixture(crate::library::GalleryView::Grid, 10);
        let old: library::BrowserPreferences = serde_json::from_str(r#"{"view":"List"}"#).unwrap();
        assert_eq!(old.layout, LibraryLayout::GalleryCards);
        assert_eq!(old.view, crate::library::GalleryView::List);
        panel.filter = DateFilter::Month(2026, 10);
        panel.search = "Project0".into();
        panel.filter_dirty = true;
        panel.update_filter();
        panel.selection.click(&paths[0], &[], false, false);
        let texture = ctx.load_texture(
            "test-thumbnail",
            egui::ColorImage::filled([1, 1], Color32::WHITE),
            egui::TextureOptions::LINEAR,
        );
        let texture_id = texture.id();
        panel.previews.insert(
            paths[0].clone(),
            CachedPreview {
                budget: Default::default(),
                preview: Preview::Ready {
                    texture,
                    original_size: [640, 480],
                    album: None,
                },
                bytes: 4,
                used: 0,
            },
        );
        panel.preview_bytes = 4;

        for layout in LibraryLayout::ALL {
            panel.set_layout(layout);
            let (out, action) = frame(
                &ctx,
                &mut panel,
                false,
                &paths,
                vec![],
                egui::Modifiers::NONE,
            );
            assert!(action.is_none());
            assert!(bounds(&out, "Project00.myimage").is_positive());
            assert_eq!(panel.selection.single(), Some(&paths[0]));
            assert_eq!(panel.search, "Project0");
            assert_eq!(panel.filter, DateFilter::Month(2026, 10));
            assert!(
                matches!(&panel.previews[&paths[0]].preview, Preview::Ready { texture, .. } if texture.id() == texture_id)
            );
            find(&out, "640 × 480 px · 1 B");
            if layout == LibraryLayout::DateTimeline {
                let (_, gallery) = panel.gallery.as_ref().unwrap();
                assert!(gallery.cards[0].left() > 90.);
            }
            let saved = serde_json::to_vec(&panel.take_preferences_change().unwrap()).unwrap();
            let loaded: library::BrowserPreferences = serde_json::from_slice(&saved).unwrap();
            assert_eq!(loaded.layout, layout);
        }
    }
    fn primary(pos: Pos2, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        }
    }
    fn click_control(ctx: &egui::Context, p: &mut LibraryPanel, paths: &[PathBuf], label: &str) {
        assert!(
            click_action(ctx, p, paths, label).is_none(),
            "Selection control must not open or alter projects"
        );
    }
    fn click_action(
        ctx: &egui::Context,
        p: &mut LibraryPanel,
        paths: &[PathBuf],
        label: &str,
    ) -> Option<LibraryAction> {
        let (out, _) = frame(ctx, p, false, paths, vec![], egui::Modifiers::NONE);
        let at = bounds(&out, label).center();
        let mut result = None;
        for pressed in [true, false] {
            let (_, action) = frame(
                ctx,
                p,
                false,
                paths,
                vec![
                    egui::Event::PointerMoved(at),
                    primary(at, pressed, egui::Modifiers::NONE),
                ],
                egui::Modifiers::NONE,
            );
            if let Some(action) = action {
                assert!(
                    result.replace(action).is_none(),
                    "Duplicate action for {label}"
                );
            }
        }
        result
    }
    #[test]
    fn library_shift_arrows_follow_filtered_rows_in_every_layout() {
        use crate::library::GalleryView;
        use egui::{Event, Key, Modifiers};
        for (layout, view) in LibraryLayout::ALL
            .into_iter()
            .map(|layout| (layout, GalleryView::Grid))
            .chain([(LibraryLayout::Classic, GalleryView::List)])
        {
            let (ctx, mut panel, paths) = selection_fixture(view, 48);
            panel.set_layout(layout);
            // Exclude one capture and put the last one in a new date group.
            panel.entries[1].name = "Other.myimage".into();
            panel.entries[47].date = panel.entries[47].date.succ_opt().unwrap();
            panel.search = "Project".into();
            panel.filter_dirty = true;
            panel.recent_selection.click(&paths[1], &[], false, false);
            click_control(&ctx, &mut panel, &paths, "Project00.myimage");
            let press = |panel: &mut LibraryPanel, key, count| {
                let modifiers = if key == Key::Escape {
                    Modifiers::NONE
                } else {
                    Modifiers::SHIFT
                };
                let keys = (0..count)
                    .map(|i| Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        physical_key: None,
                        repeat: i > 0,
                    })
                    .collect();
                let (out, action) = frame(&ctx, panel, false, &paths, keys, modifiers);
                assert!(action.is_none(), "{layout:?}");
                out
            };
            let columns = panel.gallery.as_ref().unwrap().0.columns;
            press(&mut panel, Key::ArrowRight, 1);
            assert_eq!(
                panel.selection.list(),
                [paths[0].clone(), paths[2].clone()],
                "{layout:?}"
            );
            // Pausing between keys must not give focus to an adjacent control.
            frame(&ctx, &mut panel, false, &paths, vec![], Modifiers::NONE);
            press(&mut panel, Key::ArrowDown, 1);
            assert_eq!(panel.selection.paths.len(), columns + 2, "{layout:?}");
            frame(&ctx, &mut panel, false, &paths, vec![], Modifiers::NONE);
            press(&mut panel, Key::ArrowRight, 1);
            assert_eq!(panel.selection.paths.len(), columns + 3, "{layout:?}");
            press(&mut panel, Key::ArrowUp, 1);
            assert_eq!(panel.selection.paths.len(), 3, "{layout:?}");
            let out = press(&mut panel, Key::ArrowDown, 50);
            // Contact Sheet flows across dates. The other grids put the
            // last date in a row of its own, and lists have one column.
            let cards = &panel.gallery.as_ref().unwrap().1.cards;
            let last_row = cards.last().unwrap().top();
            let column = 2 % columns;
            let last =
                (cards.partition_point(|card| card.top() < last_row) + column).min(cards.len() - 1);
            assert_eq!(panel.selection.paths.len(), last + 1, "{layout:?}");
            assert!(
                bounds(&out, "Drag to select files")
                    .contains(bounds(&out, &format!("Project{:02}.myimage", last + 1)).center())
            );
            press(&mut panel, Key::ArrowUp, 50);
            assert_eq!(panel.selection.paths.len(), 1 + column, "{layout:?}");
            press(&mut panel, Key::ArrowLeft, 50);
            assert_eq!(panel.selection.single(), Some(&paths[0]), "{layout:?}");
            let out = press(&mut panel, Key::ArrowRight, 50);
            assert_eq!(panel.selection.paths.len(), 47, "{layout:?}");
            assert!(
                bounds(&out, "Drag to select files")
                    .contains(bounds(&out, "Project47.myimage").center())
            );
            press(&mut panel, Key::ArrowLeft, 1);
            assert_eq!(panel.selection.paths.len(), 46, "{layout:?}");
            press(&mut panel, Key::ArrowLeft, 50);
            assert_eq!(panel.selection.single(), Some(&paths[0]), "{layout:?}");
            press(&mut panel, Key::Escape, 1);
            assert!(panel.selection.paths.is_empty(), "{layout:?}");
            assert_eq!(panel.recent_selection.single(), Some(&paths[1]));

            click_control(&ctx, &mut panel, &paths, "Select Project00.myimage");
            press(&mut panel, Key::ArrowRight, 1);
            assert!(matches!(
                click_action(&ctx, &mut panel, &paths, "Move to Album…"),
                Some(LibraryAction::MoveToAlbum(selected)) if selected == [paths[0].clone(), paths[2].clone()]
            ));
        }
    }

    #[test]
    fn library_shift_arrows_leave_the_search_field_in_control() {
        use egui::{Event, Key, Modifiers};
        let (ctx, mut panel, paths) = selection_fixture(crate::library::GalleryView::Grid, 4);
        click_control(&ctx, &mut panel, &paths, "Project01.myimage");
        let (out, _) = frame(&ctx, &mut panel, false, &paths, vec![], Modifiers::NONE);
        let pos = find(&out, "Filter by name or time…");
        for pressed in [true, false] {
            frame(
                &ctx,
                &mut panel,
                false,
                &paths,
                vec![
                    Event::PointerMoved(pos),
                    primary(pos, pressed, Modifiers::NONE),
                ],
                Modifiers::NONE,
            );
        }
        frame(
            &ctx,
            &mut panel,
            false,
            &paths,
            vec![Event::Text("Project".into())],
            Modifiers::NONE,
        );
        let search = ctx.memory(|m| m.focused()).unwrap();
        assert_eq!(panel.search, "Project");
        for key in [
            Key::ArrowLeft,
            Key::ArrowDown,
            Key::ArrowUp,
            Key::ArrowRight,
        ] {
            frame(
                &ctx,
                &mut panel,
                false,
                &paths,
                vec![Event::Key {
                    key,
                    modifiers: Modifiers::SHIFT,
                    pressed: true,
                    physical_key: None,
                    repeat: false,
                }],
                Modifiers::SHIFT,
            );
            assert!(ctx.memory(|m| m.has_focus(search)));
            assert_eq!(panel.selection.single(), Some(&paths[1]));
        }
    }

    #[test]
    fn quick_actions_use_only_the_library_selection_in_every_layout() {
        for layout in LibraryLayout::ALL {
            let (ctx, mut p, paths) = selection_fixture(crate::library::GalleryView::Grid, 4);
            p.set_layout(layout);
            p.recent_selection.click(&paths[3], &[], false, false);
            let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
            let viewport = bounds(&out, "Drag to select files");
            assert!(
                !out.platform_output
                    .accesskit_update
                    .unwrap()
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Quick actions"))
            );
            click_control(&ctx, &mut p, &paths, "Select Project00.myimage");
            assert!(matches!(
                click_action(&ctx, &mut p, &paths, "Move to Album…"),
                Some(LibraryAction::MoveToAlbum(selected)) if selected == paths[..1]
            ));
            click_control(&ctx, &mut p, &paths, "Select Project01.myimage");
            let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
            assert_eq!(viewport, bounds(&out, "Drag to select files"));
            let mut right = 0.;
            for name in [
                "Move to Album…",
                "Add to Favorites",
                "Duplicate",
                "Move to Trash…",
                "Quick actions",
                "Clear selection",
            ] {
                let rect = bounds(&out, name);
                assert!(
                    rect.top() >= viewport.bottom() && rect.bottom() <= 700.,
                    "{layout:?} {name} {rect:?} {viewport:?}"
                );
                assert!(rect.left() >= right && rect.width() >= 30.);
                right = rect.right();
            }
            assert!(matches!(
                click_action(&ctx, &mut p, &paths, "Move to Album…"),
                Some(LibraryAction::MoveToAlbum(selected)) if selected == paths[..2]
            ));
            assert!(matches!(
                click_action(&ctx, &mut p, &paths, "Move to Trash…"),
                Some(LibraryAction::Trash(selected)) if selected == paths[..2]
            ));
            assert!(matches!(
                click_action(&ctx, &mut p, &paths, "Duplicate"),
                Some(LibraryAction::Duplicate(selected)) if selected == paths[..2]
            ));
            click_control(&ctx, &mut p, &paths, "Add to Favorites");
            assert_eq!(p.preferences.favorites.len(), 2);
            click_control(&ctx, &mut p, &paths, "Remove from Favorites");
            assert!(p.preferences.favorites.is_empty());
            click_control(&ctx, &mut p, &paths, "Clear selection");
            assert!(p.selection.paths.is_empty());
            assert_eq!(p.recent_selection.single(), Some(&paths[3]));
        }
    }

    #[test]
    fn quick_actions_menu_exposes_file_commands_without_right_click() {
        let (ctx, mut p, paths) = selection_fixture(crate::library::GalleryView::Grid, 4);
        p.set_layout(LibraryLayout::GalleryCards);
        click_control(&ctx, &mut p, &paths, "Select Project00.myimage");
        click_control(&ctx, &mut p, &paths, "Quick actions");
        let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        find(&out, "Move to Album…");
        find(&out, "Move to Trash…");
        assert!(matches!(
            click_action(&ctx, &mut p, &paths, "File info…"),
            Some(LibraryAction::Info(path)) if path == paths[0]
        ));
    }
    #[test]
    fn gallery_drag_selects_grid_and_list_with_modifiers_and_keeps_recents_separate() {
        for view in [
            crate::library::GalleryView::Grid,
            crate::library::GalleryView::List,
        ] {
            for modifiers in [
                egui::Modifiers::NONE,
                egui::Modifiers::SHIFT,
                egui::Modifiers::COMMAND,
                egui::Modifiers::CTRL,
            ] {
                let (ctx, mut panel, paths) = selection_fixture(view, 9);
                panel
                    .selection
                    .paths
                    .extend([paths[0].clone(), paths[3].clone()]);
                panel.recent_selection.paths.insert(paths[7].clone());
                let (out, _) = frame(&ctx, &mut panel, false, &paths, vec![], modifiers);
                let a = bounds(&out, "Project00.myimage");
                let b = bounds(&out, "Project01.myimage");
                let start = a.min + egui::vec2(12., 45.);
                let end = b.min + egui::vec2(60., 58.);
                for events in [
                    vec![
                        egui::Event::PointerMoved(start),
                        primary(start, true, modifiers),
                    ],
                    vec![egui::Event::PointerMoved(end)],
                    vec![primary(end, false, modifiers)],
                ] {
                    let (_, action) = frame(&ctx, &mut panel, false, &paths, events, modifiers);
                    assert!(action.is_none());
                }
                let expected = if modifiers.command || modifiers.ctrl {
                    vec![paths[1].clone(), paths[3].clone()]
                } else if modifiers.shift {
                    vec![paths[0].clone(), paths[1].clone(), paths[3].clone()]
                } else {
                    paths[..2].to_vec()
                };
                assert_eq!(panel.selection.list(), expected, "{view:?} {modifiers:?}");
                assert_eq!(panel.recent_selection.list(), vec![paths[7].clone()]);
                assert!(panel.marquee.is_none());
                let (_, action) = frame(
                    &ctx,
                    &mut panel,
                    false,
                    &paths,
                    vec![egui::Event::Key {
                        key: egui::Key::Delete,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    egui::Modifiers::NONE,
                );
                assert!(
                    matches!(action,Some(LibraryAction::Trash(selected)) if selected == expected)
                );
            }
        }
    }
    #[test]
    fn gallery_drag_scrolls_to_virtual_rows_and_escape_restores_selection() {
        let (ctx, mut p, paths) = selection_fixture(crate::library::GalleryView::List, 45);
        p.selection.paths.insert(paths[1].clone());
        let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        let start = bounds(&out, "Project00.myimage").min + egui::vec2(12., 45.);
        let viewport = bounds(&out, "Drag to select files");
        let end = egui::pos2(start.x + 60., viewport.bottom() - 2.);
        frame(
            &ctx,
            &mut p,
            false,
            &paths,
            vec![
                egui::Event::PointerMoved(start),
                primary(start, true, egui::Modifiers::NONE),
            ],
            egui::Modifiers::NONE,
        );
        for _ in 0..120 {
            frame(
                &ctx,
                &mut p,
                false,
                &paths,
                vec![egui::Event::PointerMoved(end)],
                egui::Modifiers::NONE,
            );
        }
        assert!(
            p.selection.paths.contains(&paths[12]),
            "Dragging at the edge must reach offscreen rows: {:?}",
            p.selection.list()
        );
        frame(
            &ctx,
            &mut p,
            false,
            &paths,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            egui::Modifiers::NONE,
        );
        assert!(p.marquee.is_none());
        assert_eq!(p.selection.list(), vec![paths[1].clone()]);
        frame(
            &ctx,
            &mut p,
            false,
            &paths,
            vec![primary(end, false, egui::Modifiers::NONE)],
            egui::Modifiers::NONE,
        );
        assert_eq!(p.selection.list(), vec![paths[1].clone()]);
    }
    #[test]
    fn library_toolbar_changes_order_and_density_without_losing_selection() {
        use library::{GalleryView, SortBy, TileSize};
        let (ctx, mut panel, paths) = selection_fixture(GalleryView::Grid, 6);
        panel.set_layout(LibraryLayout::GalleryCards);
        panel.selection.click(&paths[1], &paths, false, false);
        for (sort, label, reversed) in [
            (SortBy::Modified, "Newest first", "Oldest first"),
            (SortBy::Created, "Newest first", "Oldest first"),
            (SortBy::Name, "Z to A", "A to Z"),
            (SortBy::Size, "Largest first", "Smallest first"),
        ] {
            panel.preferences.sort = sort;
            panel.preferences.descending = true;
            panel.filter_dirty = true;
            frame(
                &ctx,
                &mut panel,
                false,
                &paths,
                vec![],
                egui::Modifiers::NONE,
            );
            click_control(&ctx, &mut panel, &paths, label);
            assert!(!panel.take_preferences_change().unwrap().descending);
            let (out, _) = frame(
                &ctx,
                &mut panel,
                false,
                &paths,
                vec![],
                egui::Modifiers::NONE,
            );
            find(&out, reversed);
            find(&out, "1 of 6 selected");
        }
        click_control(&ctx, &mut panel, &paths, "Larger thumbnails");
        assert_eq!(
            panel.take_preferences_change().unwrap().tile_size.width(),
            TileSize::Medium.width() + 16
        );
        click_control(&ctx, &mut panel, &paths, "Smaller thumbnails");
        assert_eq!(
            panel.take_preferences_change().unwrap().tile_size.width(),
            TileSize::Medium.width()
        );
        let (output, _) = frame(
            &ctx,
            &mut panel,
            false,
            &paths,
            vec![],
            egui::Modifiers::NONE,
        );
        let track = bounds(&output, "Thumbnail width");
        let start = track.left_center() + Vec2::X;
        let end = track.right_center() - Vec2::X;
        let none = egui::Modifiers::NONE;
        for (at, width) in [
            (start, TileSize::MIN),
            (track.center(), 172),
            (end, TileSize::MAX),
        ] {
            let mut events = vec![egui::Event::PointerMoved(at)];
            if at == start {
                events.push(primary(at, true, none));
            }
            let (_, action) = frame(&ctx, &mut panel, false, &paths, events, none);
            assert!(action.is_none());
            assert_eq!(panel.preferences.tile_size.width(), width);
            assert!(panel.take_preferences_change().is_none(), "saved mid-drag");
        }
        frame(
            &ctx,
            &mut panel,
            false,
            &paths,
            vec![primary(end, false, none)],
            none,
        );
        assert_eq!(
            panel.take_preferences_change().unwrap().tile_size.width(),
            TileSize::MAX
        );
        for (key, width) in [
            (egui::Key::ArrowLeft, TileSize::MAX - 1),
            (egui::Key::ArrowRight, TileSize::MAX),
        ] {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: none,
            };
            frame(&ctx, &mut panel, false, &paths, vec![event], none);
            assert_eq!(
                panel.take_preferences_change().unwrap().tile_size.width(),
                width
            );
        }
        assert_eq!(panel.selection.list(), paths[1..2]);
        click_control(&ctx, &mut panel, &paths, "Select all");
        assert_eq!(panel.selection.list(), paths);
        click_control(&ctx, &mut panel, &paths, "Deselect");
        assert!(panel.selection.paths.is_empty());
    }

    #[test]
    fn thumbnail_pinch_resizes_only_grids_and_keeps_selection() {
        use egui::{Event, Modifiers};
        use library::{GalleryView, TileSize};
        for layout in LibraryLayout::ALL {
            let (ctx, mut panel, paths) = selection_fixture(GalleryView::Grid, 24);
            panel.set_layout(layout);
            panel.selection.click(&paths[1], &[], false, false);
            let draw = |panel: &mut LibraryPanel, events| {
                let (out, action) = frame(&ctx, panel, false, &paths, events, Modifiers::NONE);
                assert!(action.is_none());
                out
            };
            let out = draw(&mut panel, vec![]);
            let point = bounds(&out, "Project00.myimage").center();
            let pinch = |panel: &mut LibraryPanel, point, scale| {
                draw(panel, vec![Event::PointerMoved(point), Event::Zoom(scale)]);
                panel.preferences.tile_size.width()
            };
            let original = TileSize::Medium.width();
            assert_eq!(pinch(&mut panel, egui::pos2(55., 220.), 2.), original);
            if layout == LibraryLayout::PreviewDesk {
                assert_eq!(pinch(&mut panel, point, 2.), original);
                continue;
            }
            let slider = bounds(&out, "Thumbnail width").center();
            assert_eq!(pinch(&mut panel, slider, 1.25), 250, "{layout:?}");
            assert_eq!(pinch(&mut panel, point, 0.5), 125);
            assert_eq!(pinch(&mut panel, point, 0.1), TileSize::MIN);
            for _ in 0..4 {
                pinch(&mut panel, point, 1.004);
            }
            assert_eq!(panel.preferences.tile_size.width(), TileSize::MIN + 1);
            assert_eq!(pinch(&mut panel, point, 10.), TileSize::MAX);
            assert_eq!(panel.selection.list(), paths[1..2]);
            assert!(panel.settled_thumbnail_size(&ctx).is_none());
            if layout == LibraryLayout::Classic {
                panel.preferences.view = GalleryView::List;
                assert_eq!(pinch(&mut panel, point, 0.5), TileSize::MAX);
            }
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(1.),
                    ..Default::default()
                },
                |_| {},
            );
            assert_eq!(
                panel.settled_thumbnail_size(&ctx).unwrap().width(),
                TileSize::MAX
            );
            assert!(panel.settled_thumbnail_size(&ctx).is_none());
        }
    }

    #[test]
    fn touchscreen_pinch_does_not_click_or_drag_thumbnails_on_release() {
        use egui::{Event, Modifiers, TouchPhase};
        let (ctx, mut panel, paths) = selection_fixture(library::GalleryView::Grid, 24);
        panel.selection.click(&paths[2], &[], false, false);
        let none = Modifiers::NONE;
        let (out, _) = frame(&ctx, &mut panel, false, &paths, vec![], none);
        let start = bounds(&out, "Project00.myimage").center();
        let finger = |id, phase, offset| Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(id),
            phase,
            pos: start + Vec2::X * offset,
            force: None,
        };
        // Keep finger one still: its emulated mouse-up would otherwise select the card.
        for events in [
            vec![
                finger(1, TouchPhase::Start, 0.),
                Event::PointerMoved(start),
                primary(start, true, none),
            ],
            vec![finger(2, TouchPhase::Start, 80.)],
            vec![finger(2, TouchPhase::Move, 100.), Event::Zoom(1.25)],
            vec![finger(2, TouchPhase::End, 100.)],
            vec![
                finger(1, TouchPhase::End, 0.),
                primary(start, false, none),
                Event::PointerGone,
            ],
            vec![],
        ] {
            let (_, action) = frame(&ctx, &mut panel, false, &paths, events, none);
            assert!(action.is_none());
            assert!(panel.marquee.is_none());
            assert_eq!(panel.selection.list(), paths[2..3]);
        }
        assert_eq!(panel.preferences.tile_size.width(), 250);
        click_control(&ctx, &mut panel, &paths, "Select Project00.myimage");
        assert!(panel.selection.paths.contains(&paths[0]));
    }

    #[test]
    fn thumbnail_rows_fill_the_grid_and_match_selection_bounds() {
        use library::{DayStyle, GalleryView, TileSize};
        let (ctx, mut panel, paths) = selection_fixture(GalleryView::Grid, 18);
        for (layout, style) in [
            (LibraryLayout::GalleryCards, DayStyle::Framed),
            (LibraryLayout::GalleryCards, DayStyle::Bands),
            (LibraryLayout::GalleryCards, DayStyle::Rail),
            (LibraryLayout::Classic, DayStyle::Framed),
            (LibraryLayout::DateTimeline, DayStyle::Rail),
            (LibraryLayout::ContactSheet, DayStyle::Bands),
        ] {
            panel.set_layout(layout);
            panel.set_day_style(style);
            for width in [56, 99, 100, 161, 200, 288] {
                panel.preferences.tile_size = TileSize::from_width(width);
                let (out, _) = frame(
                    &ctx,
                    &mut panel,
                    false,
                    &paths,
                    vec![],
                    egui::Modifiers::NONE,
                );
                let (geometry, gallery) = panel.gallery.as_ref().unwrap();
                let last = geometry.columns - 1;
                let first_rect = bounds(&out, "Project00.myimage");
                let last_rect = bounds(&out, &format!("Project{last:02}.myimage"));
                let grid = gallery
                    .days
                    .first()
                    .map_or(gallery.rows[0].rect, |day| day.block.grid);
                let span = last_rect.right() - first_rect.left();
                assert!(
                    (span - grid.width()).abs() < 0.5,
                    "{layout:?} {style:?} {width}: {span} vs {grid:?}"
                );
                assert!((gallery.cards[last].right() - grid.right()).abs() < 0.01);
                assert_eq!(gallery.cards[geometry.columns].left(), grid.left());
                assert!((gallery.cards.last().unwrap().width() - geometry.card.x).abs() < 0.01);
                assert_eq!(
                    TileSize::compact_card(geometry.card.x, geometry.card.y),
                    width < 100
                );
            }
        }
    }

    #[test]
    fn day_styles_fold_without_selecting_and_skip_hidden_ranges() {
        use egui::{Event, Key, Modifiers};
        use library::{DayStyle, GalleryView, TileSize};
        for style in DayStyle::ALL {
            let (ctx, mut panel, paths) = selection_fixture(GalleryView::Grid, 6);
            panel.set_layout(LibraryLayout::GalleryCards);
            panel.set_day_style(style);
            panel.preferences.tile_size = TileSize::from_width(120);
            let date = panel.entries[0].date;
            // This fixture sorts dates oldest first.
            for e in &mut panel.entries[..2] {
                e.date = date.pred_opt().unwrap();
            }
            for e in &mut panel.entries[4..] {
                e.date = date.succ_opt().unwrap();
            }
            panel.collections_changed();
            let idle = |panel: &mut LibraryPanel| {
                frame(&ctx, panel, false, &paths, vec![], Modifiers::NONE)
            };
            idle(&mut panel);
            click_control(&ctx, &mut panel, &paths, "Collapse 2026-10-28");
            idle(&mut panel);
            assert!(panel.selection.paths.is_empty());
            assert_eq!(panel.gallery.as_ref().unwrap().1.expanded, [0, 1, 4, 5]);
            assert_eq!(panel.gallery.as_ref().unwrap().1.row_starts, [0, 2]);
            click_control(&ctx, &mut panel, &paths, "Select projects for 2026-10-28");
            assert_eq!(panel.selection.list(), paths[2..4]);
            click_control(&ctx, &mut panel, &paths, "Project01.myimage");
            let key = Event::Key {
                key: Key::ArrowDown,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::SHIFT,
            };
            frame(&ctx, &mut panel, false, &paths, vec![key], Modifiers::SHIFT);
            assert_eq!(
                panel.selection.list(),
                [paths[1].clone(), paths[4].clone(), paths[5].clone()]
            );
            click_control(&ctx, &mut panel, &paths, "Expand 2026-10-28");
            idle(&mut panel);
            assert_eq!(panel.gallery.as_ref().unwrap().1.expanded.len(), 6);
            assert_eq!(panel.selection.paths.len(), 3);
        }
    }

    #[test]
    fn dated_library_bulk_and_checkbox_selection_respects_day_month_year_and_search() {
        let (ctx, mut p, paths) = selection_fixture(crate::library::GalleryView::Grid, 6);
        for (entry, date) in p.entries.iter_mut().zip([
            (2026, 10, 28),
            (2026, 10, 28),
            (2026, 10, 27),
            (2026, 9, 15),
            (2025, 10, 28),
            (2027, 1, 1),
        ]) {
            entry.date = NaiveDate::from_ymd_opt(date.0, date.1, date.2).unwrap();
        }
        for (filter, expected) in [
            (
                DateFilter::Day(NaiveDate::from_ymd_opt(2026, 10, 28).unwrap()),
                vec![paths[0].clone(), paths[1].clone()],
            ),
            (DateFilter::Month(2026, 10), paths[..3].to_vec()),
            (DateFilter::Year(2026), paths[..4].to_vec()),
        ] {
            p.filter = filter;
            p.filter_dirty = true;
            for _ in 0..3 {
                frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
            }
            click_control(&ctx, &mut p, &paths, "Select all");
            assert_eq!(p.selection.list(), expected);
            click_control(&ctx, &mut p, &paths, "Deselect");
            assert!(p.selection.paths.is_empty());
        }
        p.filter = DateFilter::Day(NaiveDate::from_ymd_opt(2026, 10, 28).unwrap());
        p.filter_dirty = true;
        for _ in 0..3 {
            frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        }
        click_control(&ctx, &mut p, &paths, "Select Project00.myimage");
        click_control(&ctx, &mut p, &paths, "Select Project01.myimage");
        assert_eq!(p.selection.list(), paths[..2]);
        click_control(&ctx, &mut p, &paths, "Select Project00.myimage");
        assert_eq!(p.selection.list(), vec![paths[1].clone()]);
        let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        assert!(find_text(&out, |s| s.ends_with("Oct 28, 2026")).is_some());
        p.filter = DateFilter::Year(2026);
        p.search = "Project02".into();
        p.filter_dirty = true;
        for _ in 0..3 {
            frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        }
        click_control(&ctx, &mut p, &paths, "Select all");
        assert_eq!(p.selection.list(), vec![paths[2].clone()]);
    }
    #[test]
    fn gallery_drag_crosses_date_headers_and_filter_changes_cancel_it() {
        let (ctx, mut p, paths) = selection_fixture(crate::library::GalleryView::List, 4);
        p.entries[0].date = NaiveDate::from_ymd_opt(2026, 10, 27).unwrap();
        p.entries[2].date = NaiveDate::from_ymd_opt(2026, 10, 29).unwrap();
        p.entries[3].date = NaiveDate::from_ymd_opt(2026, 10, 30).unwrap();
        p.filter_dirty = true;
        for _ in 0..3 {
            frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        }
        let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        let start = bounds(&out, "Project01.myimage").min + egui::vec2(100., 60.);
        let end = bounds(&out, "Project00.myimage").min + egui::vec2(40., 40.);
        for events in [
            vec![
                egui::Event::PointerMoved(start),
                primary(start, true, egui::Modifiers::NONE),
            ],
            vec![egui::Event::PointerMoved(end)],
            vec![primary(end, false, egui::Modifiers::NONE)],
        ] {
            let (_, a) = frame(&ctx, &mut p, false, &paths, events, egui::Modifiers::NONE);
            assert!(a.is_none());
        }
        assert_eq!(p.selection.list(), paths[..2]);
        // A second drag begins in a date separator, which is genuine background.
        let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        let start = find_text(&out, |s| s.ends_with("Oct 27, 2026")).unwrap();
        frame(
            &ctx,
            &mut p,
            false,
            &paths,
            vec![
                egui::Event::PointerMoved(start),
                primary(start, true, egui::Modifiers::NONE),
            ],
            egui::Modifiers::NONE,
        );
        frame(
            &ctx,
            &mut p,
            false,
            &paths,
            vec![egui::Event::PointerMoved(end)],
            egui::Modifiers::NONE,
        );
        assert!(p.marquee.is_some());
        p.filter = DateFilter::Day(p.entries[1].date);
        p.filter_dirty = true;
        frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        assert!(p.marquee.is_none());
        assert_eq!(p.selection.list(), vec![paths[1].clone()]);
    }
    fn day_state(out: &egui::FullOutput, label: &str) -> egui::accesskit::Toggled {
        out.platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.label() == Some(label))
                    .then(|| node.toggled())
                    .flatten()
            })
            .unwrap()
    }
    #[test]
    fn day_checkbox_preserves_other_days_and_tracks_partial_and_filtered_selection() {
        for view in [
            crate::library::GalleryView::Grid,
            crate::library::GalleryView::List,
        ] {
            let (ctx, mut p, paths) = selection_fixture(view, 4);
            p.entries[0].date = NaiveDate::from_ymd_opt(2026, 10, 27).unwrap();
            p.filter_dirty = true;
            p.selection.paths.insert(paths[0].clone());
            for _ in 0..3 {
                frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
            }
            let day = "Select projects for 2026-10-28";
            click_control(&ctx, &mut p, &paths, day);
            assert_eq!(p.selection.list(), paths);
            let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
            assert_eq!(day_state(&out, day), egui::accesskit::Toggled::True);
            click_control(&ctx, &mut p, &paths, day);
            assert_eq!(p.selection.list(), vec![paths[0].clone()]);
            click_control(&ctx, &mut p, &paths, "Select Project01.myimage");
            let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
            assert_eq!(day_state(&out, day), egui::accesskit::Toggled::Mixed);
            click_control(&ctx, &mut p, &paths, day);
            assert_eq!(p.selection.list(), paths);
            click_control(&ctx, &mut p, &paths, "Deselect");
            let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
            assert_eq!(day_state(&out, day), egui::accesskit::Toggled::False);
            p.search = "Project01".into();
            p.filter_dirty = true;
            for _ in 0..3 {
                frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
            }
            click_control(&ctx, &mut p, &paths, day);
            assert_eq!(p.selection.list(), vec![paths[1].clone()]);
        }
    }
    #[test]
    fn day_checkbox_includes_offscreen_projects_and_does_not_start_a_marquee() {
        let (ctx, mut p, paths) = selection_fixture(crate::library::GalleryView::List, 45);
        let day = "Select projects for 2026-10-28";
        click_control(&ctx, &mut p, &paths, day);
        assert_eq!(p.selection.list(), paths);
        let (out, _) = frame(&ctx, &mut p, false, &paths, vec![], egui::Modifiers::NONE);
        let start = bounds(&out, day).center();
        let end = start + egui::vec2(100., 140.);
        for events in [
            vec![
                egui::Event::PointerMoved(start),
                primary(start, true, egui::Modifiers::NONE),
            ],
            vec![egui::Event::PointerMoved(end)],
            vec![primary(end, false, egui::Modifiers::NONE)],
        ] {
            frame(&ctx, &mut p, false, &paths, events, egui::Modifiers::NONE);
            assert!(p.marquee.is_none());
        }
        assert_eq!(p.selection.list(), paths);
    }
}
