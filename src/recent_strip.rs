//! The filter is a view of the existing strip. Opening a filtered item must
//! still preserve the order of *all* recents in settings.
use super::*;
use appearance::{Icon, TileTone};

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Filter {
    #[default]
    All,
    Images,
    Videos,
    Albums,
    Favorites,
}

impl Filter {
    const TABS: [Self; 5] = [
        Self::All,
        Self::Images,
        Self::Videos,
        Self::Albums,
        Self::Favorites,
    ];

    fn style(self) -> (&'static str, Icon, TileTone) {
        match self {
            Self::All => ("All", Icon::Library, TileTone::Blue),
            Self::Images => ("Images", Icon::View, TileTone::Teal),
            Self::Videos => ("Videos", Icon::Film, TileTone::Clay),
            Self::Albums => ("Albums", Icon::Album, TileTone::Violet),
            Self::Favorites => ("Favorites", Icon::Favorite, TileTone::Clay),
        }
    }

    fn accepts(self, path: &Path, preferences: &library::BrowserPreferences) -> bool {
        match self {
            Self::All => true,
            Self::Images => crate::project_store::is_project(path),
            Self::Videos => library::is_recording(path),
            Self::Albums => crate::album::is_album(path),
            Self::Favorites => preferences.favorites.contains(path),
        }
    }

    fn button(self, ui: &mut egui::Ui, active: bool, rect: Rect) -> egui::Response {
        let (label, icon, tone) = self.style();
        let response = ui.interact(
            rect,
            ui.id().with(("recent-filter", self)),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                active,
                label,
            )
        });
        let ink = appearance::satin_ink(ui.ctx(), tone);
        let fg = appearance::satin_button(ui, rect, &response, active, ink);
        if active {
            ui.painter().rect_stroke(
                rect,
                6,
                Stroke::new(1., ink.gamma_multiply(0.62)),
                egui::StrokeKind::Inside,
            );
        }
        appearance::icon(ui.painter(), rect.center(), icon, fg, 16.);
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .hover_hint(format!("Recents · {label}"))
    }
}

impl LibraryPanel {
    pub(crate) fn visible_recent_order<'a>(
        &'a self,
        paths: &'a [PathBuf],
    ) -> impl Iterator<Item = &'a PathBuf> {
        self.recent_order(paths)
            .filter(|path| self.recent_filter.accepts(path, &self.preferences))
    }

    pub(crate) fn visible_recents(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        self.visible_recent_order(paths).cloned().collect()
    }

    pub(crate) fn extend_recent_range(
        &mut self,
        ctx: &egui::Context,
        paths: &[PathBuf],
        start: Option<&PathBuf>,
        key: egui::Key,
    ) {
        let order = self.visible_recents(paths);
        if let Some(path) = start {
            if !order.contains(path) {
                return;
            }
            self.recent_selection.click(path, &order, false, false);
        } else {
            self.recent_selection.retain(&order);
        }
        // A held key can deliver several repeats between two frames.
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                if let egui::Event::Key {
                    key: pressed_key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                    && *pressed_key == key
                    && *modifiers == egui::Modifiers::SHIFT
                    && let Some(end) = self
                        .recent_selection
                        .step_range(&order, key == egui::Key::ArrowRight)
                {
                    self.recent_scroll_to = Some(end);
                    return false;
                }
                true
            });
        });
    }

    fn set_recent_filter(&mut self, filter: Filter) {
        if self.recent_filter != filter {
            self.recent_filter = filter;
            self.recent_selection.clear();
            self.recent_scroll_to = None;
        }
    }

    pub(super) fn strip_filters(&mut self, ui: &mut egui::Ui) {
        let width = 30. * Filter::TABS.len() as f32;
        if ui.available_width() < width + 4. {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(32., 24.), egui::Sense::hover());
            let button = self
                .recent_filter
                .button(ui, self.recent_filter != Filter::All, rect);
            let p = rect.right_center() - Vec2::new(4., 0.);
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    p - Vec2::new(2.5, 1.5),
                    p + Vec2::new(2.5, -1.5),
                    p + Vec2::new(0., 1.5),
                ],
                appearance::palette(ui.ctx()).ink,
                Stroke::NONE,
            ));
            egui::Popup::menu(&button).show(|ui| {
                ui.set_min_width(126.);
                for filter in Filter::TABS {
                    let (label, icon, _) = filter.style();
                    if appearance::action_button(
                        ui,
                        label,
                        icon,
                        true,
                        self.recent_filter == filter,
                    )
                    .clicked()
                    {
                        self.set_recent_filter(filter);
                        ui.close();
                    }
                }
            });
            return;
        }
        let (track, _) = ui.allocate_exact_size(Vec2::new(width, 24.), egui::Sense::hover());
        ui.painter()
            .rect_filled(track, 7, appearance::palette(ui.ctx()).base);
        for (i, filter) in Filter::TABS.into_iter().enumerate() {
            let rect = Rect::from_min_size(
                track.min + Vec2::new(30. * i as f32 + 1., 1.),
                Vec2::new(28., 22.),
            );
            if filter
                .button(ui, self.recent_filter == filter, rect)
                .clicked()
            {
                self.set_recent_filter(filter);
            }
        }
    }

    pub(super) fn empty_strip(&mut self, ui: &mut egui::Ui) {
        if self.recent_filter == Filter::All {
            ui.weak("Recent projects appear here as you open or save them.");
        } else {
            ui.weak(format!(
                "No recent {}",
                self.recent_filter.style().0.to_lowercase()
            ));
            if appearance::action_button(ui, "Show all", Icon::Library, true, false).clicked() {
                self.set_recent_filter(Filter::All);
            }
        }
    }

    // A focused egui button treats Space as a click when the button is laid
    // out. Reserve the key before rendering controls, only over a thumbnail.
    pub(crate) fn begin_peek(&mut self, ctx: &egui::Context, enabled: bool) {
        self.peek_target = None;
        let Some(rect) = self.peek_hover.take() else {
            return;
        };
        if enabled
            && peek_key_down(ctx)
            && ctx.input(|i| i.pointer.hover_pos().is_some_and(|pos| rect.contains(pos)))
        {
            reserve_space(ctx);
        }
    }

    pub(super) fn peek_at(&mut self, response: &egui::Response, path: &Path) -> bool {
        if !response.hovered() || !response.enabled() {
            return false;
        }
        self.peek_hover = Some(response.interact_rect);
        if !peek_key_down(&response.ctx) {
            return false;
        }
        reserve_space(&response.ctx);
        self.peek_target = Some(path.to_owned());
        true
    }

    pub(crate) fn finish_peek(&mut self, ctx: &egui::Context) -> bool {
        if let Some(path) = self.peek_target.take() {
            let cached = self
                .previews
                .get(&path)
                .filter(|_| !self.outdated_previews.contains(&path));
            self.peek.show(ctx, &path, cached);
        } else if self.peek.active() {
            self.peek.clear();
        }
        self.peek.active()
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn over_thumbnail(&self) -> bool {
        self.peek_hover.is_some()
    }

    pub(super) fn clear_peek(&mut self) {
        self.peek_hover = None;
        self.peek_target = None;
        self.peek.clear();
    }
}

fn peek_key_down(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.focused && i.modifiers.is_none() && !i.pointer.any_down() && i.key_down(egui::Key::Space)
    }) && !egui::Popup::is_any_open(ctx)
        && ctx
            .memory(|m| m.focused())
            .is_none_or(|id| egui::TextEdit::load_state(ctx, id).is_none())
}

fn reserve_space(ctx: &egui::Context) {
    ctx.input_mut(|i| {
        i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
        i.events
            .retain(|e| !matches!(e, egui::Event::Text(text) if text == " "));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_preserve_all_recents_and_clear_hidden_action_targets() {
        let mut panel = LibraryPanel::default();
        let [image, video, album, mov, hidden, missing] = [
            "image.myimage",
            "video.MP4",
            "a.bedizalbum",
            "clip.mov",
            "hidden.myimage",
            "gone.mp4",
        ]
        .map(PathBuf::from);
        let all = vec![image.clone(), video.clone(), album.clone(), mov.clone()];
        let mut paths = all.clone();
        paths.extend([hidden.clone(), missing.clone(), video.clone()]);
        panel.preferences.hidden_recents.insert(hidden.clone());
        panel.missing_paths.insert(missing.clone());
        panel
            .preferences
            .favorites
            .extend([image.clone(), mov.clone(), hidden, missing]);
        panel.navigate_recent_to(album.clone());
        assert_eq!(panel.visible_recents(&paths), all);
        panel.set_recent_filter(Filter::Images);
        assert!(panel.recent_selection.paths.is_empty() && panel.recent_scroll_to.is_none());
        assert_eq!(panel.visible_recents(&paths), std::slice::from_ref(&image));
        panel.set_recent_filter(Filter::Videos);
        assert_eq!(panel.visible_recents(&paths), [video, mov.clone()]);
        panel.set_recent_filter(Filter::Albums);
        assert_eq!(panel.visible_recents(&paths), [album]);
        panel.set_recent_filter(Filter::Favorites);
        assert_eq!(panel.visible_recents(&paths), [image, mov]);
        assert_eq!(panel.recent_paths(&paths), all);
        assert!(panel.take_preferences_change().is_none());
        panel.set_recent_filter(Filter::All);
        assert_eq!(panel.visible_recents(&paths), all);
    }

    #[test]
    fn filter_buttons_and_compact_menu_are_reachable_from_the_recents_header() {
        for compact in [false, true] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            crate::appearance::apply(&ctx);
            let mut panel = LibraryPanel::default();
            let mut frame = |events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960., 540.))),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::TopBottomPanel::bottom("header").show(ctx, |ui| {
                            panel.recents_header(ui, &mut true, true, true, |ui| {
                                if compact {
                                    ui.add_space(ui.available_width() - 120.);
                                }
                            });
                        });
                    },
                )
            };
            let mut click = |label: &str| {
                frame(vec![]);
                let output = frame(vec![]);
                let update = output.platform_output.accesskit_update.unwrap();
                let rect = update
                    .nodes
                    .iter()
                    .find_map(|(_, node)| {
                        (node.label() == Some(label))
                            .then(|| node.bounds())
                            .flatten()
                    })
                    .unwrap_or_else(|| panic!("Missing filter {label}, compact={compact}"));
                assert!(rect.x0 >= 0. && rect.x1 <= 960. && rect.y0 >= 0. && rect.y1 <= 540.);
                let pos = egui::pos2(
                    (rect.x0 + rect.x1) as f32 * 0.5,
                    (rect.y0 + rect.y1) as f32 * 0.5,
                );
                for pressed in [true, false] {
                    frame(vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ]);
                }
            };
            if compact {
                click("All");
            }
            click("Videos");
            assert!(panel.recent_filter == Filter::Videos);
        }
    }

    fn space(pressed: bool) -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn holding_space_previews_without_activating_the_focused_card_or_stealing_text_input() {
        let ctx = egui::Context::default();
        let mut panel = LibraryPanel::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("card.myimage");
        let mut text = String::new();
        let mut frame = |events, editing| {
            let mut active = false;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(600., 400.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    panel.begin_peek(ctx, true);
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let (_, response) =
                            ui.allocate_exact_size(Vec2::new(100., 64.), egui::Sense::click());
                        assert!(!response.clicked(), "Space activated the card");
                        panel.peek_at(&response, &path);
                        let search = ui.text_edit_singleline(&mut text);
                        if editing {
                            search.request_focus();
                        } else {
                            response.request_focus();
                        }
                    });
                    active = panel.finish_peek(ctx);
                },
            );
            active
        };
        let hover = || egui::Event::PointerMoved(egui::pos2(40., 40.));
        assert!(!frame(vec![hover()], false));
        assert!(!frame(vec![hover()], false));
        assert!(frame(
            vec![space(true), egui::Event::Text(" ".into())],
            false
        ));
        assert!(frame(vec![], false));
        assert!(!frame(vec![space(false)], false));
        assert!(!frame(vec![hover()], true));
        assert!(!frame(
            vec![space(true), egui::Event::Text(" ".into())],
            true
        ));
        assert_eq!(text, " ");
    }
}
