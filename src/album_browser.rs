//! The Albums workspace shares the library index and thumbnail worker.
use super::*;
use crate::{
    album::{self, CapturePreferences},
    appearance::{Icon, TileTone, WorkspaceStyle},
    gallery_details,
};

const TILE_GAP: f32 = 14.;
const CAPTION_HEIGHT: f32 = 48.;
const ACTION_SIZE: f32 = 30.;
const ACTION_GAP: f32 = 4.;
const ACTION_COUNT: usize = 5;

pub(super) struct AlbumIndex {
    known: Vec<PathBuf>,
    entries: Arc<Vec<LibraryEntry>>,
}

pub(crate) enum AlbumAction {
    New,
    Open(PathBuf),
    SetReady(PathBuf, String, bool),
    ChooseDestination(PathBuf, String),
    Details(PathBuf, String, String),
    Export(PathBuf, String),
    Reveal(PathBuf),
}

impl LibraryPanel {
    pub(crate) fn albums_ui(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        recents: &[PathBuf],
        capture: &CapturePreferences,
    ) -> Option<AlbumAction> {
        self.update_index(ui.ctx(), root);
        let entries = self.album_entries(recents.iter().chain(capture.known_paths()));
        let ready = capture.destinations().count();
        let mut action = None;
        let input_id = ui.make_persistent_id("album-list-keyboard");
        let input_mode = ui.input(|input| {
            input.events.iter().rev().find_map(|event| match event {
                egui::Event::Key { pressed: true, .. } => Some(true),
                egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } => Some(false),
                _ => None,
            })
        });
        let keyboard = ui.ctx().data_mut(|data| {
            if let Some(keyboard) = input_mode {
                data.insert_temp(input_id, keyboard);
            }
            data.get_temp::<bool>(input_id).unwrap_or(false)
        });
        ui.add_space(12.);
        let height = ui.available_height();
        ui.vertical_centered(|ui| {
            let width = (ui.available_width() - 24.).clamp(1., 960.);
            ui.allocate_ui_with_layout(
                Vec2::new(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    let tally = format!(
                        "{} {}  ·  {ready} of {} ready for capture",
                        entries.len(),
                        if entries.len() == 1 {
                            "album"
                        } else {
                            "albums"
                        },
                        album::MAX_READY_ALBUMS
                    );
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Albums").font(appearance::heading(ui.ctx(), 24.)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if appearance::action_button(ui, "New album", Icon::Create, true, true)
                                .clicked()
                            {
                                action = Some(AlbumAction::New);
                            }
                            if appearance::action_button(
                                ui,
                                "Smart albums",
                                Icon::Album,
                                true,
                                false,
                            )
                            .clicked()
                            {
                                self.organizer = Some(Organizer::Smart);
                            }
                            if appearance::document_icon_button(ui, "Refresh albums", Icon::Refresh)
                                .clicked()
                            {
                                self.refresh();
                            }
                            if width >= 680. {
                                ui.weak(&tally);
                            }
                        });
                    });
                    if width < 680. {
                        ui.weak(&tally);
                    }
                    ui.add_space(9.);
                    if let Some(error) = &self.error {
                        ui.label(error);
                    } else if entries.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(34.);
                            if self.scanning {
                                ui.spinner();
                            } else {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(54.), egui::Sense::hover());
                                appearance::sculpted_icon(
                                    ui.painter(),
                                    rect.center(),
                                    Icon::Album,
                                    TileTone::Teal,
                                    48.,
                                    None,
                                );
                                ui.heading("No capture albums yet");
                                ui.weak("Create an album to group captures for a project.");
                            }
                        });
                    } else if let Some(chosen) = self.album_grid(ui, &entries, capture, keyboard) {
                        action = Some(chosen);
                    }
                },
            );
        });
        action
    }

    fn album_grid(
        &mut self,
        ui: &mut egui::Ui,
        entries: &[LibraryEntry],
        capture: &CapturePreferences,
        keyboard: bool,
    ) -> Option<AlbumAction> {
        let mut action = None;
        let mut visible_paths = Vec::new();
        let columns = ((ui.available_width() + TILE_GAP) / (216. + TILE_GAP))
            .floor()
            .clamp(1., 4.) as usize;
        let width = (ui.available_width() + TILE_GAP) / columns as f32 - TILE_GAP;
        let height = (width / 1.85).clamp(106., 150.) + CAPTION_HEIGHT + 8.;
        let room = capture.destinations().count() < album::MAX_READY_ALBUMS;
        ui.spacing_mut().item_spacing = Vec2::new(TILE_GAP, 10.);
        egui::ScrollArea::vertical()
            .id_salt("capture-album-list")
            .auto_shrink([false, false])
            .show_rows(ui, height, entries.len().div_ceil(columns), |ui, rows| {
                // The scrollbar can occupy space after the column count is chosen.
                let width = (ui.available_width() + TILE_GAP) / columns as f32 - TILE_GAP;
                for row in rows {
                    ui.horizontal(|ui| {
                        for entry in entries.iter().skip(row * columns).take(columns) {
                            visible_paths.push(entry.path.clone());
                            self.request_preview(entry);
                            ui.push_id(&entry.path, |ui| {
                                if let Some(chosen) = self.album_tile(
                                    ui,
                                    entry,
                                    Vec2::new(width, height),
                                    capture,
                                    room,
                                    keyboard,
                                ) {
                                    action = Some(chosen);
                                }
                            });
                        }
                    });
                }
                crate::tooltip::finish_gallery(ui);
            });
        self.check_paths(ui.ctx(), &visible_paths);
        action
    }

    pub(super) fn album_entries<'a>(
        &mut self,
        known: impl Iterator<Item = &'a PathBuf>,
    ) -> Arc<Vec<LibraryEntry>> {
        // Only the short list of external paths needs checking between scans.
        let known: Vec<_> = known
            .filter(|p| {
                album::is_album(p) && !self.missing_paths.contains(*p) && !self.album_offline(p)
            })
            .collect();
        if let Some(index) = &self.album_index
            && index.known.iter().eq(known.iter().copied())
        {
            return index.entries.clone();
        }
        let mut entries: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| {
                entry.kind.is_album()
                    && !self.missing_paths.contains(&entry.path)
                    && !self.album_offline(&entry.path)
            })
            .cloned()
            .collect();
        entries.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.path.cmp(&b.path))
        });
        let mut seen: HashSet<_> = entries.iter().map(|entry| entry.path.clone()).collect();
        for &path in &known {
            if seen.insert(path.clone()) {
                entries.push(LibraryEntry {
                    path: path.clone(),
                    name: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    date: chrono::Local::now().date_naive(),
                    kind: EntryKind::Album,
                    modified: None,
                    created: None,
                    bytes: 0,
                });
            }
        }
        let entries = Arc::new(entries);
        self.album_index = Some(AlbumIndex {
            known: known.into_iter().cloned().collect(),
            entries: entries.clone(),
        });
        entries
    }

    fn album_tile(
        &mut self,
        ui: &mut egui::Ui,
        entry: &LibraryEntry,
        size: Vec2,
        capture: &CapturePreferences,
        room: bool,
        keyboard: bool,
    ) -> Option<AlbumAction> {
        let accepts = capture.ready(&entry.path) == Some(true);
        let current = accepts
            && capture
                .selected()
                .is_some_and(|(path, _)| path == entry.path);
        let palette = appearance::palette(ui.ctx());
        let radius = match appearance::workspace(ui.ctx()) {
            WorkspaceStyle::Daylight => 12,
            WorkspaceStyle::NightStudio => 15,
            WorkspaceStyle::Linen => 8,
        };
        let (tile, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let mut cover = tile.shrink(4.);
        cover.max.y -= CAPTION_HEIGHT;
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 2],
                blur: 5,
                spread: 0,
                color: Color32::from_black_alpha(26),
            }
            .as_shape(cover, radius),
        );
        picker::cover(ui, self, &entry.path, cover, radius, Icon::Album);
        let open_id = ui.id().with("album-open");
        let open = ui.interact(tile, open_id, egui::Sense::click());
        let peeking = self.peek_at(&open, &entry.path);
        let preview = self.previews.get(&entry.path).map(|p| &p.preview);
        let summary = self.album_summary(&entry.path);
        let title = summary.map_or_else(
            || entry.path.file_stem().unwrap_or_default().to_string_lossy(),
            |summary| std::borrow::Cow::Borrowed(summary.title.as_str()),
        );
        let details = match (summary, preview) {
            (Some(album), _) => match album.captures {
                1 => "1 capture".into(),
                count => format!("{count} captures"),
            },
            (_, Some(Preview::Failed(_))) => "Unavailable".into(),
            _ => "Loading…".into(),
        };
        let action_ids = std::array::from_fn::<_, ACTION_COUNT, _>(|index| {
            ui.id().with(("album-action", index))
        });
        // Pointer users see actions on one tile. Tab focus provides the equivalent
        // reveal for keyboard users and keeps the buttons present as focus advances.
        let reveal = if keyboard {
            ui.memory(|memory| {
                memory
                    .focused()
                    .is_some_and(|id| id == open_id || action_ids.contains(&id))
            })
        } else {
            ui.rect_contains_pointer(tile)
        };
        open.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                format!("Open {title}"),
            )
        });
        if reveal {
            ui.painter().rect_stroke(
                cover.expand(3.),
                radius + 3,
                Stroke::new(2_f32, palette.highlight()),
                egui::StrokeKind::Inside,
            );
        }
        let badge = |text: String, off: bool| {
            let (bg, fg) = if off {
                (palette.surface, palette.ink)
            } else {
                (
                    Color32::from_rgba_unmultiplied(17, 23, 37, 195),
                    Color32::WHITE,
                )
            };
            let galley = ui
                .painter()
                .layout_no_wrap(text, FontId::proportional(11.5), fg);
            let size = galley.size() + Vec2::new(if off { 26. } else { 14. }, 7.);
            let pos = if off {
                cover.left_bottom() + Vec2::new(8., -8. - size.y)
            } else {
                let corner = if !accepts && cover.width() < 116. + size.x {
                    cover.right_top() + Vec2::new(-8., 8. + size.y)
                } else {
                    cover.max - Vec2::splat(8.)
                };
                corner - size
            };
            let rect = Rect::from_min_size(pos, size);
            ui.painter().rect(
                rect,
                11,
                bg,
                if off {
                    Stroke::new(1_f32, palette.border)
                } else {
                    Stroke::NONE
                },
                egui::StrokeKind::Inside,
            );
            if off {
                appearance::icon(
                    ui.painter(),
                    rect.left_center() + Vec2::new(11., 0.),
                    Icon::Pause,
                    palette.muted,
                    10.,
                );
            }
            ui.painter()
                .galley(pos + Vec2::new(if off { 19. } else { 7. }, 3.5), galley, fg);
        };
        if !accepts {
            badge("Captures off".into(), true);
        }
        badge(details, false);
        let color = if reveal {
            palette.highlight()
        } else {
            palette.ink
        };
        let mut job = egui::text::LayoutJob::simple_singleline(
            title.to_string(),
            appearance::heading(ui.ctx(), 15.),
            color,
        );
        job.wrap.max_width = (cover.width() - 4.).max(1.);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let start = cover.left_bottom() + Vec2::new(2., 7.);
        ui.painter()
            .galley(start, ui.painter().layout_job(job), color);
        let description = summary.map_or("", |album| album.description.as_str());
        let line = description.lines().next().unwrap_or_default();
        let subtitle = match (current, line.is_empty()) {
            (true, true) => "Current destination".to_owned(),
            (true, false) => format!("Current destination  ·  {line}"),
            _ => line.to_owned(),
        };
        if !subtitle.is_empty() {
            clipped_label(
                ui,
                start + Vec2::new(0., 21.),
                cover.width() - 4.,
                &subtitle,
                12.,
                if current {
                    palette.highlight()
                } else {
                    palette.muted
                },
            );
        }

        let gaps = (ACTION_COUNT - 1) as f32 * ACTION_GAP;
        let side = ((cover.width() - gaps - 16.) / ACTION_COUNT as f32).clamp(1., ACTION_SIZE);
        // Keep the center free for opening an album even after its controls appear.
        let strip = Rect::from_center_size(
            cover.center_top() + Vec2::new(0., 12. + side * 0.5),
            Vec2::new(side * ACTION_COUNT as f32 + gaps, side),
        );
        let over_actions = reveal && !keyboard && ui.rect_contains_pointer(strip.expand(5.));
        if !over_actions
            && !peeking
            && open
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .gallery_hint(|| {
                    let mut item = gallery_details::Card::new(entry.kind, &title);
                    item.note = description.to_owned();
                    item.location = Some(entry.path.to_string_lossy().into_owned());
                    item.quick_peek = true;
                    item
                })
                .clicked()
        {
            return Some(AlbumAction::Open(entry.path.clone()));
        }
        if !reveal {
            return None;
        }

        ui.painter().rect(
            strip.expand(5.),
            11,
            palette.surface,
            Stroke::new(1_f32, palette.border),
            egui::StrokeKind::Inside,
        );
        let accept_label = if accepts {
            "Pause accepting captures"
        } else {
            "Accept captures"
        };
        let accept_enabled = accepts || (summary.is_some() && room);
        let actions = [
            (
                accept_label,
                Icon::Capture,
                TileTone::Teal,
                accept_enabled,
                AlbumAction::SetReady(entry.path.clone(), title.to_string(), !accepts),
            ),
            (
                "Use as capture destination",
                Icon::Pin,
                TileTone::Blue,
                summary.is_some() && (room || accepts) && !current,
                AlbumAction::ChooseDestination(entry.path.clone(), title.to_string()),
            ),
            (
                "Edit album details…",
                Icon::Pencil,
                TileTone::Violet,
                summary.is_some(),
                AlbumAction::Details(
                    entry.path.clone(),
                    title.to_string(),
                    description.to_owned(),
                ),
            ),
            (
                "Export PDF…",
                Icon::SaveAs,
                TileTone::Clay,
                summary.is_some_and(|album| album.entries > 0),
                AlbumAction::Export(entry.path.clone(), title.to_string()),
            ),
            (
                "Reveal file",
                Icon::Open,
                TileTone::Slate,
                true,
                AlbumAction::Reveal(entry.path.clone()),
            ),
        ];
        let mut action = None;
        for (index, (label, icon, tone, enabled, command)) in actions.into_iter().enumerate() {
            let button = Rect::from_min_size(
                strip.min + Vec2::new(index as f32 * (side + ACTION_GAP), 0.),
                Vec2::splat(side),
            );
            let mut button_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("album-action-ui", index))
                    .max_rect(button),
            );
            if !enabled {
                button_ui.disable();
            }
            let ui = &button_ui;
            let response = ui.interact(button, action_ids[index], egui::Sense::click());
            let toggle = index == 0;
            let active = (toggle && accepts) || (index == 1 && current);
            response.widget_info(|| {
                if toggle {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Checkbox,
                        ui.is_enabled(),
                        accepts,
                        label,
                    )
                } else {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
                }
            });
            let tint = appearance::satin_ink(ui.ctx(), tone);
            let ink = appearance::satin_button(ui, button, &response, active, tint);
            appearance::icon(ui.painter(), button.center(), icon, ink, 18.);
            let disabled_hint = if index == 0 && !room {
                "Pause another album before enabling this one"
            } else if index == 1 && current {
                "Current capture destination"
            } else {
                label
            };
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .hover_hint(label)
                .disabled_hint(disabled_hint)
                .clicked()
            {
                action = Some(command);
            }
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manager_lists_older_library_albums_and_known_external_albums_once() {
        let library_root = tempfile::tempdir().unwrap();
        let external = tempfile::tempdir().unwrap();
        let (old, _) = album::create(
            library_root.path(),
            "Older project",
            album::Layout::Walkthrough,
        )
        .unwrap();
        let (outside, _) = album::create(
            external.path(),
            "External project",
            album::Layout::Storyboard,
        )
        .unwrap();
        let image = library_root.path().join("Image.png");
        std::fs::write(&image, b"image").unwrap();
        let absent = library_root.path().join("Removed.bedizalbum");
        let mut panel = LibraryPanel::default();
        panel.entries = library::scan(library_root.path()).unwrap().entries;
        panel.missing_paths.insert(absent.clone());
        let known = [&outside, &outside, &absent, &image];
        let albums = panel.album_entries(known.into_iter());
        assert!(Arc::ptr_eq(
            &albums,
            &panel.album_entries(known.into_iter())
        ));
        assert_eq!(panel.album_entries(std::iter::empty()).len(), 1);
        panel.collections_changed();
        assert!(!Arc::ptr_eq(
            &albums,
            &panel.album_entries(known.into_iter())
        ));
        let paths: Vec<_> = albums.iter().map(|entry| entry.path.as_path()).collect();
        assert_eq!(paths, [old.as_path(), outside.as_path()]);
        let summary = library::thumbnail(&albums[0]).unwrap().album.unwrap();
        assert_eq!(summary.title, "Older project");
        assert_eq!((summary.captures, summary.entries), (0, 0));
        panel.preferences.favorites.insert(old.clone());
        for collection in [browser::Collection::All, browser::Collection::Favorites] {
            panel.collection = collection;
            panel.filter_dirty = true;
            panel.update_filter();
            assert!(
                panel
                    .filtered
                    .iter()
                    .all(|&index| panel.entries[index].kind != EntryKind::Album)
            );
            assert!(
                panel
                    .recent_paths(std::slice::from_ref(&old))
                    .contains(&old)
            );
        }
    }

    #[test]
    fn manager_uses_the_workspace_height_to_show_multiple_albums() {
        let root = Path::new("/album-test");
        let paths = [
            "Design.bedizalbum",
            "Review.bedizalbum",
            "Release.bedizalbum",
        ]
        .map(|name| root.join(name));
        let mut panel = LibraryPanel::default();
        panel.root = Some(root.to_owned());
        panel.needs_scan = false;
        let mut capture = CapturePreferences::default();
        capture.set_ready(&paths[1], "Review", true);
        capture.choose(Some(&paths[1]));
        let ctx = egui::Context::default();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(920., 500.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    panel.albums_ui(ui, root, &paths, &capture);
                });
            },
        );
        for title in ["Design", "Review", "Release"] {
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::Shape::Text(text) if text.galley.job.text == title
                    && shape.clip_rect.contains_rect(Rect::from_min_size(text.pos, text.galley.size()))
            )), "Album {title} should be visible");
        }
        let off_badges = output
            .shapes
            .iter()
            .filter(|shape| {
                matches!(&shape.shape,
                    egui::Shape::Text(text) if text.galley.job.text == "Captures off"
                )
            })
            .count();
        assert_eq!(off_badges, 2);
        let covers: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == appearance::palette(&ctx).cream
                        && rect.rect.height() >= 104. =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        assert_eq!(covers.len(), 3);
        for pair in covers.windows(2) {
            assert_eq!(pair[0].top(), pair[1].top());
            assert!(pair[0].right() < pair[1].left());
            assert_eq!(pair[0].height(), pair[1].height());
        }
    }

    #[test]
    fn grid_reflows_across_styles_and_skips_offscreen_albums() {
        for (width, columns, style) in [
            (320., 1, WorkspaceStyle::Daylight),
            (580., 2, WorkspaceStyle::NightStudio),
            (760., 3, WorkspaceStyle::Linen),
            (1160., 4, WorkspaceStyle::Daylight),
        ] {
            let ctx = egui::Context::default();
            appearance::set_workspace(&ctx, style, appearance::GuiFinish::default());
            let root = Path::new("/album-test");
            let mut panel = LibraryPanel::default();
            panel.root = Some(root.to_owned());
            panel.needs_scan = false;
            let paths = (0..100)
                .map(|i| root.join(format!("Sample {i}.bedizalbum")))
                .collect::<Vec<_>>();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 480.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        panel.albums_ui(ui, root, &paths, &CapturePreferences::default());
                    });
                },
            );
            let labels: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text.starts_with("Sample ") => {
                        Some(text.pos)
                    }
                    _ => None,
                })
                .collect();
            assert!(!labels.is_empty() && labels.len() < 20);
            assert_eq!(
                labels.iter().take_while(|p| p.y == labels[0].y).count(),
                columns
            );
        }
    }

    #[test]
    fn keyboard_focus_reveals_controls_and_enter_opens_the_album() {
        let ctx = egui::Context::default();
        let path = PathBuf::from("Design.bedizalbum");
        let mut panel = LibraryPanel::default();
        let entry = panel.album_entries(std::iter::once(&path))[0].clone();
        let texture = ctx.load_texture(
            "cover",
            egui::ColorImage::filled([8, 4], Color32::WHITE),
            egui::TextureOptions::LINEAR,
        );
        let texture_id = texture.id();
        panel.previews.insert(
            path.clone(),
            CachedPreview {
                budget: Default::default(),
                preview: Preview::Ready {
                    texture,
                    original_size: [800, 400],
                    album: Some(library::AlbumSummary {
                        title: "Product design".into(),
                        description: "Before and after".into(),
                        captures: 4,
                        entries: 5,
                    }),
                },
                bytes: 128,
                used: 0,
            },
        );
        let mut frame = |events, focus_action| {
            let mut choice = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let open_id = ui.id().with("album-open");
                        let reveal = ui.id().with(("album-action", 4usize));
                        ui.memory_mut(|m| {
                            m.request_focus(if focus_action { reveal } else { open_id })
                        });
                        choice = panel.album_tile(
                            ui,
                            &entry,
                            Vec2::new(232., 181.),
                            &CapturePreferences::default(),
                            true,
                            true,
                        );
                        if choice.is_none() {
                            assert!(ui.ctx().read_response(reveal).is_some());
                        }
                    });
                },
            );
            for label in ["Product design", "Before and after", "4 captures"] {
                assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                    egui::Shape::Text(text) if text.galley.job.text == label)));
            }
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::Shape::Rect(rect) if rect.brush.as_ref().is_some_and(|b| b.fill_texture_id == texture_id))));
            choice
        };
        frame(vec![], false);
        frame(vec![], true);
        frame(vec![], false);
        let action = frame(
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            false,
        );
        assert!(matches!(action, Some(AlbumAction::Open(open)) if open == path));
    }

    #[test]
    fn only_the_hovered_album_exposes_its_actions() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let paths = ["Design.bedizalbum", "Review.bedizalbum"].map(PathBuf::from);
        let mut panel = LibraryPanel::default();
        let mut capture = CapturePreferences::default();
        for path in &paths {
            capture.set_ready(path, "Example", true);
        }
        let mut controls = [egui::Id::NULL; 2];
        let mut rows = [Rect::NOTHING; 2];
        let mut chosen = None;
        let mut frame = |events| {
            let output = ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320., 420.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        for (index, path) in paths.iter().enumerate() {
                            ui.push_id(path, |ui| {
                                rows[index] = Rect::from_min_size(
                                    ui.next_widget_position(),
                                    Vec2::new(ui.available_width(), 184.),
                                );
                                controls[index] = ui.id().with(("album-action", 0));
                                let entry = LibraryEntry {
                                    path: path.clone(),
                                    name: path.to_string_lossy().into_owned(),
                                    date: chrono::Local::now().date_naive(),
                                    kind: EntryKind::Album,
                                    modified: None,
                                    created: None,
                                    bytes: 0,
                                };
                                if let Some(action) = panel.album_tile(
                                    ui,
                                    &entry,
                                    rows[index].size(),
                                    &capture,
                                    true,
                                    false,
                                ) {
                                    chosen = Some(action);
                                }
                            });
                        }
                    });
                },
            );
            (output, controls, rows)
        };
        let (idle, _, rows) = frame(vec![]);
        let action_ids = |output: egui::FullOutput| {
            output
                .platform_output
                .accesskit_update
                .unwrap()
                .nodes
                .into_iter()
                .filter_map(|(id, node)| {
                    (node.label() == Some("Pause accepting captures")).then_some(id)
                })
                .collect::<Vec<_>>()
        };
        assert!(action_ids(idle).is_empty());
        let (hover, ids, _) = frame(vec![egui::Event::PointerMoved(rows[1].center())]);
        assert_eq!(action_ids(hover).len(), 1);
        assert!(ctx.read_response(ids[0]).is_none());
        let pos = ctx.read_response(ids[1]).unwrap().rect.center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        frame(vec![button(false)]);
        let (_, _, revealed_rows) = frame(vec![egui::Event::PointerMoved(rows[0].center())]);
        assert_eq!(revealed_rows, rows);
        assert!(matches!(chosen, Some(AlbumAction::SetReady(path, _, false)) if path == paths[1]));
    }
}
