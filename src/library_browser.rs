//! Compact native library browser. The parent owns the bounded scan/preview worker.
use super::*;
use crate::library::{BrowserPreferences, GalleryView, SortBy, TileSize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Collection {
    #[default]
    All,
    #[cfg(test)]
    Projects,
    Favorites,
}

impl Collection {
    fn label(self) -> &'static str {
        match self {
            Self::All => "All projects",
            #[cfg(test)]
            Self::Projects => "Projects",
            Self::Favorites => "Favorites",
        }
    }

    pub(super) fn includes(self, entry: &LibraryEntry, preferences: &BrowserPreferences) -> bool {
        if entry.kind == EntryKind::Album {
            return false;
        }
        match self {
            Self::All => true,
            #[cfg(test)]
            Self::Projects => entry.kind == EntryKind::Project,
            Self::Favorites => preferences.favorites.contains(&entry.path),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Location {
    pub collection: Collection,
    pub date: DateFilter,
}

impl LibraryPanel {
    pub fn with_preferences(preferences: BrowserPreferences) -> Self {
        let mut panel = Self::default();
        panel.preferences = preferences;
        panel
    }

    pub fn take_preferences_change(&mut self) -> Option<BrowserPreferences> {
        std::mem::take(&mut self.preferences_dirty).then(|| self.preferences.clone())
    }

    fn location(&self) -> Location {
        Location {
            collection: self.collection,
            date: self.filter,
        }
    }

    fn apply_location(&mut self, location: Location) {
        self.collection = location.collection;
        self.filter = location.date;
        self.filter_dirty = true;
        self.update_filter();
    }

    pub(super) fn navigate(&mut self, location: Location) {
        if location != self.location() {
            self.back.push(self.location());
            if self.back.len() > 64 {
                self.back.remove(0);
            }
            self.forward.clear();
            self.apply_location(location);
        }
    }

    fn go_back(&mut self) {
        if let Some(location) = self.back.pop() {
            self.forward.push(self.location());
            self.apply_location(location);
        }
    }

    fn go_forward(&mut self) {
        if let Some(location) = self.forward.pop() {
            self.back.push(self.location());
            self.apply_location(location);
        }
    }

    fn toggle_favorite(&mut self, path: &Path) {
        if !self.preferences.favorites.remove(path) {
            self.preferences.favorites.insert(path.to_owned());
        }
        self.preferences_dirty = true;
        self.collections_changed();
    }

    pub(super) fn reset_location(&mut self) {
        self.filter = DateFilter::All;
        self.collection = Collection::All;
        self.back.clear();
        self.forward.clear();
        self.search.clear();
        self.selection.clear();
        self.recent_selection.clear();
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, root: &Path) -> Option<LibraryAction> {
        let classic = self.preferences.layout == LibraryLayout::Classic;
        self.update_index(ui.ctx(), root);
        self.update_filter();
        self.check_cached_paths(ui.ctx());
        let mut action = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10., 6.);
            ui.spacing_mut().button_padding = Vec2::new(7., 4.);
            ui.spacing_mut().interact_size.y = 28.;
            egui::Frame::new()
                .fill(crate::appearance::surface(ui.ctx()))
                .corner_radius(6)
                .inner_margin(6)
                .stroke(Stroke::new(1., crate::appearance::palette(ui.ctx()).border))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if icon_button(
                            ui,
                            "Back",
                            appearance::Icon::Back,
                            !self.back.is_empty(),
                            false,
                        )
                        .clicked()
                        {
                            self.go_back();
                        }
                        if icon_button(
                            ui,
                            "Forward",
                            appearance::Icon::Forward,
                            !self.forward.is_empty(),
                            false,
                        )
                        .clicked()
                        {
                            self.go_forward();
                        }
                        self.breadcrumbs(ui);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                "Refresh library",
                                appearance::Icon::Refresh,
                                true,
                                false,
                            )
                            .clicked()
                            {
                                self.refresh();
                                ui.ctx().request_repaint();
                            }
                            if icon_button(
                                ui,
                                "Storage folder",
                                appearance::Icon::Open,
                                true,
                                false,
                            )
                            .hover_hint(format!(
                                "{}\nBrowse or change capture and project storage",
                                root.display()
                            ))
                            .clicked()
                            {
                                action = Some(LibraryAction::Storage);
                            }
                            let width = (ui.available_width() - 12.).clamp(130., 230.);
                            let search = egui::TextEdit::singleline(&mut self.search)
                                .hint_text("Filter by name or time…")
                                .desired_width(width)
                                .margin(egui::vec2(9., 6.));
                            if ui.add(search).hover_hint("Filter file names or capture times. Use the toolbar magnifier to search inside images.").changed() {
                                self.filter_dirty = true;
                                self.update_filter();
                            }
                            let (search_icon, _) =
                                ui.allocate_exact_size(Vec2::splat(18.), egui::Sense::hover());
                            appearance::icon(
                                ui.painter(),
                                search_icon.center(),
                                appearance::Icon::List,
                                appearance::palette(ui.ctx()).muted,
                                14.,
                            );
                        });
                    });
                });
            ui.add_space(3.);
            // Keep the thumbnail viewport fixed when a selection reveals quick actions.
            let height = (ui.available_height() - 52.).max(140.);
            ui.horizontal_top(|ui| {
                let palette = appearance::palette(ui.ctx());
                let rail_fill = if classic {
                    palette.navy
                } else {
                    palette.surface
                };
                egui::Frame::new()
                    .fill(rail_fill)
                    .corner_radius(6)
                    .inner_margin(10)
                    .stroke(Stroke::new(
                        1.,
                        if classic { rail_fill } else { palette.border },
                    ))
                    .show(ui, |ui| {
                        ui.set_width(if classic { 168. } else { 146. });
                        ui.set_height(height - 20.);
                        if classic {
                            ui.visuals_mut().widgets.inactive.fg_stroke.color =
                                Color32::from_gray(195);
                            ui.visuals_mut().widgets.hovered.fg_stroke.color = palette.ginger;
                            ui.visuals_mut().override_text_color = Some(Color32::from_gray(225));
                            ui.visuals_mut().weak_text_color = Some(Color32::from_gray(165));
                        }
                        ui.vertical(|ui| self.sidebar(ui, height - 20.));
                    });
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        if let Some(next) = self.gallery_ui(ui) {
                            action = Some(next);
                        }
                    },
                );
            });
            let p = appearance::palette(ui.ctx());
            egui::Frame::NONE
                .fill(p.surface)
                .stroke(Stroke::new(1., p.border))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(7, 4))
                .show(ui, |ui| {
                    if let Some(next) = self.footer(ui) {
                        action = Some(next);
                    }
                });
        });
        if self
            .selection
            .focus
            .is_some_and(|id| ui.memory(|m| m.has_focus(id) || m.had_focus_last_frame(id)))
            && ui.input(|input| {
                input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))
            })
        {
            let order: Vec<_> = self
                .filtered
                .iter()
                .map(|&i| self.entries[i].path.clone())
                .collect();
            if let Some(paths) = self.selection.keyboard(ui, &order) {
                action = Some(LibraryAction::Trash(paths));
            }
        }
        action
    }

    fn breadcrumbs(&mut self, ui: &mut egui::Ui) {
        let mut date = None;
        if ui
            .add(egui::Button::new(RichText::new(self.collection.label()).strong()).frame(false))
            .clicked()
        {
            date = Some(DateFilter::All);
        }
        let (year, month, day) = match self.filter {
            DateFilter::All => (None, None, None),
            DateFilter::Year(y) => (Some(y), None, None),
            DateFilter::Month(y, m) => (Some(y), Some(m), None),
            DateFilter::Day(d) => (Some(d.year()), Some(d.month()), Some(d)),
        };
        if let Some(year) = year {
            ui.weak("›");
            if ui
                .add(egui::Button::new(year.to_string()).frame(false))
                .clicked()
            {
                date = Some(DateFilter::Year(year));
            }
            if let Some(month) = month {
                ui.weak("›");
                let name = NaiveDate::from_ymd_opt(year, month, 1)
                    .unwrap()
                    .format("%b")
                    .to_string();
                if ui.add(egui::Button::new(name).frame(false)).clicked() {
                    date = Some(DateFilter::Month(year, month));
                }
            }
            if let Some(day) = day {
                ui.weak("›");
                ui.label(day.format("%d").to_string());
            }
        }
        if let Some(date) = date {
            self.navigate(Location {
                collection: self.collection,
                date,
            });
        }
    }

    fn collection_counts(&mut self) -> (usize, usize) {
        *self.collection_counts.get_or_insert_with(|| {
            let mut all = 0;
            let mut favorites = 0;
            for entry in &self.entries {
                if Collection::All.includes(entry, &self.preferences) {
                    all += 1;
                    favorites += usize::from(self.preferences.favorites.contains(&entry.path));
                }
            }
            (all, favorites)
        })
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, height: f32) {
        ui.spacing_mut().item_spacing.y = 2.;
        ui.spacing_mut().indent = 12.;
        ui.spacing_mut().interact_size.y = 23.;
        ui.visuals_mut().indent_has_left_vline = false;
        let palette = appearance::palette(ui.ctx());
        let classic = self.preferences.layout == LibraryLayout::Classic;
        let label_ink = if classic {
            palette.ginger
        } else {
            palette.highlight()
        };
        ui.label(
            RichText::new("Collections")
                .size(10.)
                .strong()
                .color(label_ink),
        );
        ui.add_space(5.);
        egui::ScrollArea::vertical()
            .id_salt("library-navigation")
            .max_height((height - 26.).max(50.))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (all, favorites) = self.collection_counts();
                for (collection, icon, count) in [
                    (Collection::All, appearance::Icon::Open, all),
                    (Collection::Favorites, appearance::Icon::Favorite, favorites),
                ] {
                    if navigation_row(
                        ui,
                        collection.label(),
                        count,
                        self.collection == collection,
                        Some(icon),
                        classic,
                    )
                    .clicked()
                    {
                        self.navigate(Location {
                            collection,
                            date: DateFilter::All,
                        });
                    }
                }
                ui.add_space(6.);
                let (divider, _) = ui
                    .allocate_exact_size(Vec2::new(ui.available_width(), 1.), egui::Sense::hover());
                ui.painter().line_segment(
                    [divider.left_center(), divider.right_center()],
                    Stroke::new(
                        1.,
                        if classic {
                            Color32::from_gray(68)
                        } else {
                            palette.border
                        },
                    ),
                );
                ui.add_space(5.);
                ui.label(
                    RichText::new("Capture date")
                        .size(10.)
                        .strong()
                        .color(label_ink),
                );
                self.calendar_ui(ui);
            });
    }

    fn gallery_ui(&mut self, ui: &mut egui::Ui) -> Option<LibraryAction> {
        let layout = self.preferences.layout;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            if layout == LibraryLayout::Classic {
                for sort in SortBy::ALL {
                    if sort_tab(ui, sort.label(), self.preferences.sort == sort).clicked() {
                        if self.preferences.sort == sort {
                            self.preferences.descending = !self.preferences.descending;
                        } else {
                            self.preferences.sort = sort;
                            self.preferences.descending = sort != SortBy::Name;
                        }
                        changed = true;
                    }
                }
            } else {
                let previous = self.preferences.sort;
                egui::ComboBox::from_id_salt("library-sort")
                    .selected_text(previous.label())
                    .width(114.)
                    .show_ui(ui, |ui| {
                        for sort in SortBy::ALL {
                            ui.selectable_value(&mut self.preferences.sort, sort, sort.label());
                        }
                    });
                if self.preferences.sort != previous {
                    self.preferences.descending = self.preferences.sort != SortBy::Name;
                    changed = true;
                }
            }
            let label = if self.preferences.descending {
                "Descending"
            } else {
                "Ascending"
            };
            if icon_button(
                ui,
                label,
                if self.preferences.descending {
                    appearance::Icon::Down
                } else {
                    appearance::Icon::Up
                },
                true,
                false,
            )
            .clicked()
            {
                self.preferences.descending = !self.preferences.descending;
                changed = true;
            }
            if layout == LibraryLayout::Classic {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (view, name, icon) in [
                        (GalleryView::List, "List view", appearance::Icon::List),
                        (GalleryView::Grid, "Grid view", appearance::Icon::Library),
                    ] {
                        if icon_button(ui, name, icon, true, self.preferences.view == view)
                            .clicked()
                        {
                            self.preferences.view = view;
                            changed = true;
                        }
                    }
                });
            }
        });
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} item{}",
                    self.filtered.len(),
                    if self.filtered.len() == 1 { "" } else { "s" }
                ))
                .small()
                .color(appearance::palette(ui.ctx()).muted),
            );
            let select_all = ui
                .add_enabled(
                    !self.filtered.is_empty(),
                    egui::Button::new("Select all").small(),
                )
                .hover_hint(
                    "Select every project in the displayed date interval and current filter",
                );
            if select_all.clicked() {
                self.cancel_marquee();
                let order = self
                    .filtered
                    .iter()
                    .map(|&i| self.entries[i].path.clone())
                    .collect::<Vec<_>>();
                self.selection.select_all(&order);
                self.selection.focus = Some(select_all.id);
                select_all.request_focus();
            }
            let deselect = ui.add_enabled(
                !self.selection.paths.is_empty(),
                egui::Button::new("Deselect").small(),
            );
            if deselect.clicked() {
                self.cancel_marquee();
                self.selection.clear();
                self.selection.focus = Some(deselect.id);
                deselect.request_focus();
            }
            if !self.warnings.is_empty() {
                ui.label(
                    RichText::new(format!("{} notices", self.warnings.len()))
                        .small()
                        .color(Color32::from_rgb(147, 99, 20)),
                )
                .hover_hint(self.warnings.join("\n"));
            }
            if layout == LibraryLayout::GalleryCards
                || (layout == LibraryLayout::Classic && self.preferences.view == GalleryView::Grid)
            {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (size, label) in [
                        (TileSize::Large, "L"),
                        (TileSize::Medium, "M"),
                        (TileSize::Small, "S"),
                    ] {
                        if ui
                            .selectable_label(
                                self.preferences.tile_size == size,
                                RichText::new(label).size(11.),
                            )
                            .hover_hint("Thumbnail size")
                            .clicked()
                        {
                            self.preferences.tile_size = size;
                            changed = true;
                        }
                    }
                    ui.label(
                        RichText::new("Thumbnails")
                            .size(11.)
                            .color(appearance::palette(ui.ctx()).muted),
                    );
                });
            }
        });
        if changed {
            self.preferences_dirty = true;
            self.filter_dirty = true;
            self.update_filter();
        }
        if (self.scanning || self.needs_scan) && self.entries.is_empty() {
            empty_state(
                ui,
                "Opening your library",
                "Preparing your images and projects.",
            );
            return None;
        }
        if let Some(error) = &self.error {
            empty_state(ui, "Could not open this library", error);
            return None;
        }
        if self.filtered.is_empty() {
            self.clear_desk_preview();
            let has_projects = self.collection_counts().0 > 0;
            empty_state(
                ui,
                if !has_projects {
                    "A home for your ideas"
                } else {
                    "No matching images"
                },
                if !has_projects {
                    "Capture your screen or choose a folder with images and projects."
                } else {
                    "Try another collection, date or search. Star an image to keep it in Favorites."
                },
            );
            return None;
        }
        if layout != LibraryLayout::PreviewDesk {
            return self.gallery_content(ui);
        }
        let size = ui.available_size();
        if size.x >= 490. {
            return ui
                .horizontal_top(|ui| {
                    let list_width = (size.x * 0.38).clamp(194., 360.);
                    let action = ui
                        .allocate_ui_with_layout(
                            Vec2::new(list_width, size.y),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(list_width);
                                self.gallery_content(ui)
                            },
                        )
                        .inner;
                    ui.separator();
                    ui.allocate_ui_with_layout(
                        ui.available_size(),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.preview_desk(ui),
                    );
                    action
                })
                .inner;
        }
        let list_height = (size.y * 0.44).max(70.);
        let action = ui
            .allocate_ui_with_layout(
                Vec2::new(size.x, list_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_height(list_height);
                    self.gallery_content(ui)
                },
            )
            .inner;
        self.preview_desk(ui);
        action
    }

    fn gallery_content(&mut self, ui: &mut egui::Ui) -> Option<LibraryAction> {
        let mode = self.preferences.layout;
        let list = mode == LibraryLayout::PreviewDesk
            || (mode == LibraryLayout::Classic && self.preferences.view == GalleryView::List);
        let (minimum, card_height) = self.preferences.tile_size.card_size();
        let gap = ui.spacing().item_spacing.x;
        let (minimum, card_height, dates) = match mode {
            LibraryLayout::GalleryCards => {
                (minimum, card_height * 0.86, gallery::DatePlacement::Header)
            }
            LibraryLayout::DateTimeline => (142., 115., gallery::DatePlacement::Lane(105.)),
            LibraryLayout::PreviewDesk => (0., 56., gallery::DatePlacement::Hidden),
            LibraryLayout::ContactSheet => (110., 105., gallery::DatePlacement::Hidden),
            LibraryLayout::Classic => (
                minimum,
                if list { 72. } else { card_height },
                gallery::DatePlacement::Header,
            ),
        };
        let gutter = if let gallery::DatePlacement::Lane(width) = dates {
            width + gap
        } else {
            0.
        };
        let available = (ui.available_width() - 14. - gutter).max(40.);
        let columns = if list {
            1
        } else {
            ((available + gap) / (minimum + gap)).floor().max(1.) as usize
        };
        let width = (available - gap * (columns - 1) as f32) / columns as f32;
        let row_height = card_height;
        let mut action = None;
        let geometry = gallery::Geometry {
            columns,
            card: Vec2::new(width, row_height),
            gap: ui.spacing().item_spacing,
            dates,
        };
        let gallery = self
            .gallery
            .take()
            .filter(|(cached, _)| *cached == geometry)
            .map(|(_, gallery)| gallery)
            .unwrap_or_else(|| gallery::Gallery::new(&self.entries, &self.filtered, geometry));
        let target = if self.marquee.is_none()
            && crate::thumbnail_range::can_select(ui, self.selection.focus)
        {
            self.selection
                .extend_range(ui.ctx(), self.filtered.len(), &gallery.row_starts, |i| {
                    &self.entries[self.filtered[i]].path
                })
        } else {
            None
        };
        let mut scroll = crate::thumbnail_range::gallery_scroll(
            ui,
            ("library-thumbnails", mode),
            target.map(|index| gallery.cards[index].top()),
            row_height,
        )
        .scroll_source(egui::scroll_area::ScrollSource {
            drag: false,
            ..Default::default()
        });
        if std::mem::take(&mut self.reset_scroll) && target.is_none() {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show_viewport(ui, |ui, visible| {
            ui.set_height(gallery.height);
            let origin = ui.max_rect().min;
            let layout = selection::GalleryLayout {
                origin,
                viewport: visible
                    .translate(origin.to_vec2())
                    .intersect(ui.clip_rect()),
                columns,
                card: Vec2::new(width, row_height),
                gap: ui.spacing().item_spacing,
                cards: &gallery.cards,
                day_checkboxes: &gallery.day_checkboxes,
            };
            let background = ui.interact(
                layout.viewport,
                ui.id().with("library-marquee"),
                egui::Sense::click_and_drag(),
            );
            background.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    "Drag to select projects",
                )
            });
            let marquee = self.marquee_selection(ui, &background, &layout);
            for (row_index, row) in gallery.visible_rows(visible) {
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .id_salt(("gallery-row", row_index))
                        .max_rect(row.rect.translate(origin.to_vec2())),
                    |ui| {
                        ui.horizontal(|ui| match &row.content {
                            gallery::RowContent::Date(date, range) => {
                                ui.style_mut().interaction.selectable_labels = false;
                                let palette = appearance::palette(ui.ctx());
                                let lane = matches!(dates, gallery::DatePlacement::Lane(_));
                                if lane {
                                    let rect = ui.max_rect();
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(rect.left_top(), Vec2::new(2., 45.)),
                                        1.,
                                        palette.highlight(),
                                    );
                                } else {
                                    ui.painter().rect_filled(ui.max_rect(), 5., palette.base);
                                }
                                let count = range.len();
                                let selected = range
                                    .clone()
                                    .filter(|&position| {
                                        self.selection
                                            .paths
                                            .contains(&self.entries[self.filtered[position]].path)
                                    })
                                    .count();
                                let partial = selected > 0 && selected < count;
                                let mut checked = selected == count;
                                let checkbox = ui.add_sized(
                                    Vec2::splat(28.),
                                    egui::Checkbox::without_text(&mut checked)
                                        .indeterminate(partial),
                                );
                                let label =
                                    format!("Select projects for {}", date.format("%Y-%m-%d"));
                                checkbox.widget_info(|| {
                                    if partial {
                                        egui::WidgetInfo::labeled(
                                            egui::WidgetType::Checkbox,
                                            ui.is_enabled(),
                                            &label,
                                        )
                                    } else {
                                        egui::WidgetInfo::selected(
                                            egui::WidgetType::Checkbox,
                                            ui.is_enabled(),
                                            checked,
                                            &label,
                                        )
                                    }
                                });
                                if checkbox.changed() {
                                    self.selection.set_group(
                                        range.clone().map(|position| {
                                            self.entries[self.filtered[position]].path.clone()
                                        }),
                                        checked,
                                    );
                                    self.selection.focus = Some(checkbox.id);
                                    checkbox.request_focus();
                                    ui.ctx().request_repaint();
                                }
                                checkbox.hover_hint(if selected == count {
                                    "Deselect this day's displayed projects"
                                } else {
                                    "Select this day's displayed projects"
                                });
                                if lane {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(date.format("%b %-d").to_string())
                                                .size(16.)
                                                .strong()
                                                .color(palette.highlight()),
                                        );
                                        ui.label(
                                            RichText::new(date.format("%a").to_string())
                                                .small()
                                                .color(palette.muted),
                                        );
                                    });
                                    return;
                                }
                                let (icon, _) =
                                    ui.allocate_exact_size(Vec2::splat(24.), egui::Sense::hover());
                                appearance::icon(
                                    ui.painter(),
                                    icon.center(),
                                    appearance::Icon::CalendarDay,
                                    palette.highlight(),
                                    16.,
                                );
                                ui.strong(date.format("%Y / %B / %d · %A").to_string());
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.small(format!(
                                            "{count} project{}",
                                            if count == 1 { "" } else { "s" }
                                        ));
                                    },
                                );
                            }
                            gallery::RowContent::Projects(range) => {
                                for position in range.clone() {
                                    let entry = self.entries[self.filtered[position]].clone();
                                    if let Some(next) = ui
                                        .push_id(&entry.path, |ui| {
                                            self.card(
                                                ui,
                                                &entry,
                                                width,
                                                row_height,
                                                list,
                                                target == Some(position),
                                            )
                                        })
                                        .inner
                                    {
                                        action = Some(next);
                                    }
                                }
                            }
                        });
                    },
                );
            }
            if let Some(rect) = marquee {
                let accent = appearance::palette(ui.ctx()).highlight();
                ui.painter().with_clip_rect(layout.viewport).rect(
                    rect,
                    2.,
                    accent.gamma_multiply(0.13),
                    Stroke::new(1., accent),
                    egui::StrokeKind::Inside,
                );
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.marquee = None;
            }
        });
        self.gallery = Some((geometry, gallery));
        action
    }

    fn card(
        &mut self,
        ui: &mut egui::Ui,
        entry: &LibraryEntry,
        width: f32,
        height: f32,
        list: bool,
        focus: bool,
    ) -> Option<LibraryAction> {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
        if !ui.is_rect_visible(rect) {
            return None;
        }
        if focus {
            self.selection.focus = Some(response.id);
            response.request_focus();
        }
        self.request_preview(entry);
        let peeking = self.peek_at(&response, &entry.path);
        let order: Vec<_> = if response.clicked() && ui.input(|i| i.modifiers.shift) {
            self.filtered
                .iter()
                .map(|&i| self.entries[i].path.clone())
                .collect()
        } else {
            Vec::new()
        };
        self.item_interaction(ui, &response, &entry.path, false, &order);
        let mode = self.preferences.layout;
        let classic = mode == LibraryLayout::Classic;
        let contact_sheet = mode == LibraryLayout::ContactSheet && !list;
        let palette = appearance::palette(ui.ctx());
        let radius = if contact_sheet || classic { 6. } else { 10. };
        let selected = self.selection.paths.contains(&entry.path);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                self.display_name(entry),
            )
        });
        let border = if selected {
            Stroke::new(2., appearance::palette(ui.ctx()).highlight())
        } else if response.hovered() {
            Stroke::new(1., appearance::palette(ui.ctx()).highlight())
        } else {
            Stroke::new(1., crate::appearance::palette(ui.ctx()).border)
        };
        ui.painter().rect_filled(
            rect.shrink(2.).translate(Vec2::new(0., 2.)),
            radius,
            Color32::from_black_alpha(9),
        );
        ui.painter().rect(
            rect.shrink(1.),
            radius,
            if selected {
                appearance::palette(ui.ctx()).cream
            } else {
                crate::appearance::surface(ui.ctx())
            },
            border,
            egui::StrokeKind::Inside,
        );
        let preview = if list && classic {
            Rect::from_min_size(rect.min + Vec2::splat(7.), Vec2::new(78., 58.))
        } else if list {
            Rect::from_min_size(rect.min + Vec2::splat(6.), Vec2::new(58., height - 12.))
        } else if classic {
            Rect::from_min_max(rect.min + Vec2::splat(5.), rect.max - Vec2::new(5., 50.))
        } else {
            let footer_height = if contact_sheet { 25. } else { 40. };
            Rect::from_min_max(
                rect.min + Vec2::splat(4.),
                rect.max - Vec2::new(4., footer_height),
            )
        };
        ui.painter().rect_filled(
            preview,
            if classic { 3. } else { radius - 3. },
            palette.base,
        );
        let image = self.previews.get_mut(&entry.path).map(|cached| {
            cached.used = self.frame;
            &cached.preview
        });
        if classic && image.is_none() {
            appearance::icon(
                ui.painter(),
                preview.center(),
                appearance::Icon::View,
                Color32::from_rgb(181, 194, 208),
                24.,
            );
        } else {
            desk::paint_preview(
                ui,
                if classic { preview } else { preview.shrink(3.) },
                image,
            );
        }
        let checkbox_rect = Rect::from_min_size(rect.min + Vec2::splat(6.), Vec2::splat(24.));
        ui.painter().rect_filled(
            checkbox_rect,
            if classic { 4. } else { 8. },
            palette.surface,
        );
        let mut checked = self.selection.paths.contains(&entry.path);
        let checkbox = ui.put(checkbox_rect, egui::Checkbox::without_text(&mut checked));
        checkbox.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                ui.is_enabled(),
                checked,
                format!("Select {}", self.display_name(entry)),
            )
        });
        let checkbox_clicked = checkbox.changed();
        if checkbox_clicked {
            self.selection.click(&entry.path, &[], true, false);
            self.selection.focus = Some(checkbox.id);
            checkbox.request_focus();
            ui.ctx().request_repaint();
        }
        let favorite = self.preferences.favorites.contains(&entry.path);
        let star_rect =
            Rect::from_min_size(rect.right_top() + Vec2::new(-32., 6.), Vec2::splat(24.));
        let star = ui.interact(star_rect, ui.id().with("favorite"), egui::Sense::click());
        star.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                ui.is_enabled(),
                favorite,
                if favorite {
                    "Remove favorite"
                } else {
                    "Add favorite"
                },
            )
        });
        if favorite || response.hovered() || star.hovered() || selected {
            ui.painter().rect_filled(
                star_rect,
                6.,
                if classic {
                    Color32::WHITE.gamma_multiply(0.94)
                } else {
                    palette.surface
                },
            );
            appearance::icon(
                ui.painter(),
                star_rect.center(),
                appearance::Icon::Favorite,
                if favorite {
                    if classic {
                        palette.accent
                    } else {
                        appearance::satin_ink(ui.ctx(), appearance::TileTone::Clay)
                    }
                } else {
                    appearance::palette(ui.ctx()).muted
                },
                14.,
            );
        }
        let star_clicked = star
            .hover_hint(if favorite {
                "Remove favorite"
            } else {
                "Add favorite"
            })
            .clicked();
        if star_clicked {
            self.toggle_favorite(&entry.path);
        }
        let text_pos = if list && classic {
            rect.min + Vec2::new(96., 12.)
        } else if list {
            rect.min + Vec2::new(71., 9.)
        } else if contact_sheet {
            rect.min + Vec2::new(8., height - 20.)
        } else if !classic {
            rect.min + Vec2::new(9., height - 35.)
        } else {
            rect.min + Vec2::new(11., height - 40.)
        };
        let text_width = if classic {
            if list { width - 134. } else { width - 24. }
        } else {
            rect.right() - text_pos.x - if list { 36. } else { 9. }
        }
        .max(1.);
        let name = self.display_name(entry);
        let caption = capture_time(name);
        clipped_label(
            ui,
            text_pos,
            text_width,
            caption.as_deref().unwrap_or(name),
            if contact_sheet { 12. } else { 13. },
            palette.ink,
        );
        if !contact_sheet {
            let details = if list && classic {
                format!(
                    "{}   ·   {}   ·   {}",
                    match entry.kind {
                        EntryKind::Project => "Editable project",
                        EntryKind::Image => "Image",
                        EntryKind::Recording => "Video",
                        EntryKind::Album => "Capture album",
                    },
                    if self.preferences.sort == SortBy::Created {
                        format!("Created {}", date_text(entry.created))
                    } else {
                        format!("Modified {}", date_text(entry.modified))
                    },
                    size_text(entry.bytes)
                )
            } else if list {
                entry.date.format("%b %d, %Y").to_string()
            } else {
                self.entry_detail(entry)
            };
            clipped_label(
                ui,
                text_pos + Vec2::new(0., if classic { 20. } else { 16. }),
                if classic && list {
                    width - 112.
                } else {
                    text_width
                },
                &details,
                11.,
                palette.muted,
            );
        }
        let mut action = None;
        if !ui.input(|i| i.modifiers.ctrl) {
            response.context_menu(|ui| {
                if let Some(next) = self.file_menu(ui, &entry.path, false) {
                    action = Some(next);
                }
            });
        }
        let response = if peeking {
            response
        } else {
            response.pointer_hint_ui(|ui| {
                let preview = self
                    .previews
                    .get(&entry.path)
                    .filter(|_| !self.outdated_previews.contains(&entry.path))
                    .map(|cached| &cached.preview);
                file_hover(ui, entry, self.preferences.sort, preview);
            })
        }
        .on_hover_cursor(egui::CursorIcon::PointingHand);
        if !star_clicked
            && !checkbox_clicked
            && self.marquee.is_none()
            && response.double_clicked()
            && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.shift)
        {
            action = Some(LibraryAction::Open(entry.path.clone()));
        }
        action
    }

    fn entry_detail(&self, entry: &LibraryEntry) -> String {
        match self.preferences.sort {
            SortBy::Modified => format!("Modified {}", date_text(entry.modified)),
            SortBy::Created => format!("Created {}", date_text(entry.created)),
            SortBy::Name => entry.date.format("%d %b %Y").to_string(),
            SortBy::Size => size_text(entry.bytes),
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui) -> Option<LibraryAction> {
        let mut action = None;
        ui.spacing_mut().interact_size.y = 32.;
        ui.horizontal(|ui| {
            ui.set_width(ui.available_width());
            let count = self.selection.paths.len();
            if count > 0 {
                action = self.selection_actions(ui);
                if count > 1 {
                    return;
                }
            }
            let entry = self
                .selection
                .single()
                .and_then(|path| self.entries.iter().find(|entry| &entry.path == path));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (label, icon) = match entry.map(|entry| entry.kind) {
                    Some(EntryKind::Recording) => ("Play video", appearance::Icon::Play),
                    Some(EntryKind::Album) => ("Open album", appearance::Icon::Library),
                    _ => ("Open in Editor", appearance::Icon::Edit),
                };
                let open = if ui.available_width() >= 140. {
                    appearance::action_button(ui, label, icon, entry.is_some(), true)
                } else {
                    icon_button(ui, label, icon, entry.is_some(), false)
                };
                if open.clicked() {
                    action = entry.map(|entry| LibraryAction::Open(entry.path.clone()));
                }
                if ui.available_width() < 80. {
                    return;
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(entry.map_or_else(
                            || "Ctrl/⌘-click to select · Shift-click or Shift+Arrow for a range · Double-click to open".into(),
                            |entry| format!("{} · {}", entry.name, size_text(entry.bytes)),
                        ))
                        .small()
                        .color(appearance::palette(ui.ctx()).muted),
                    )
                    .truncate(),
                );
            });
        });
        action
    }
}

fn file_hover(ui: &mut egui::Ui, entry: &LibraryEntry, sort: SortBy, preview: Option<&Preview>) {
    let palette = appearance::palette(ui.ctx());
    ui.set_max_width(ui.available_width().min(292.));
    ui.spacing_mut().item_spacing.y = 4.;
    ui.add(egui::Label::new(RichText::new(&entry.name).strong()).wrap());
    ui.separator();

    let (date_label, date) = match (sort, entry.modified, entry.created) {
        (SortBy::Created, _, Some(created)) | (_, None, Some(created)) => {
            ("Created", date_text(Some(created)))
        }
        (_, Some(modified), _) => ("Modified", date_text(Some(modified))),
        (_, None, None) => ("Date", entry.date.format("%d %b %Y").to_string()),
    };
    let dimensions = match preview {
        Some(Preview::Ready {
            original_size: [width, height],
            ..
        }) => format!("{width} × {height} px"),
        Some(Preview::Failed(_)) => "Unavailable".into(),
        None => "Loading…".into(),
    };
    let format = if entry.kind == EntryKind::Album {
        ("Type", "Capture album".to_owned())
    } else {
        ("Dimensions", dimensions)
    };
    egui::Grid::new("file-hover-metadata")
        .spacing(Vec2::new(14., 3.))
        .show(ui, |ui| {
            for (label, value) in [("Size", size_text(entry.bytes)), (date_label, date), format] {
                ui.weak(label);
                ui.label(value);
                ui.end_row();
            }
        });
    if let Some(Preview::Failed(error)) = preview {
        ui.add(egui::Label::new(RichText::new(error).small().color(palette.muted)).truncate());
    }
    ui.small("Hold Space for Quick Peek");
}

pub(super) fn navigation_row(
    ui: &mut egui::Ui,
    name: &str,
    count: usize,
    selected: bool,
    icon: Option<appearance::Icon>,
    classic: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(40.), 23.),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            format!("{name} ({count})"),
        )
    });
    let palette = appearance::palette(ui.ctx());
    let color = if !classic {
        if selected {
            palette.highlight()
        } else {
            palette.ink
        }
    } else if selected {
        Color32::WHITE
    } else {
        Color32::from_gray(226)
    };
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            3.,
            if !classic {
                if selected {
                    palette.cream
                } else {
                    palette.base
                }
            } else if selected {
                palette.accent
            } else if palette.is_dark() {
                palette.border
            } else {
                palette.ink
            },
        );
    }
    if selected && classic {
        appearance::satin(
            ui.painter(),
            rect,
            3.,
            true,
            response.is_pointer_button_down_on(),
        );
        ui.painter().rect_filled(
            Rect::from_min_size(
                rect.min + Vec2::new(0., 3.),
                Vec2::new(2., rect.height() - 6.),
            ),
            1.,
            appearance::palette(ui.ctx()).ginger,
        );
    }
    let offset = if let Some(icon) = icon {
        appearance::icon(
            ui.painter(),
            rect.left_center() + Vec2::new(13., 0.),
            icon,
            color,
            13.,
        );
        26.
    } else {
        7.
    };
    let count = count.to_string();
    let badge_width = count.len() as f32 * 6. + 8.;
    let badge = Rect::from_center_size(
        rect.right_center() - Vec2::new(badge_width * 0.5 + 5., 0.),
        Vec2::new(badge_width, 15.),
    );
    ui.painter().rect_filled(
        badge,
        3.,
        if !classic {
            if selected {
                palette.surface
            } else {
                palette.base
            }
        } else if selected {
            Color32::from_white_alpha(38)
        } else if appearance::palette(ui.ctx()).is_dark() {
            appearance::palette(ui.ctx()).border
        } else {
            appearance::palette(ui.ctx()).ink
        },
    );
    ui.painter().text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        count,
        FontId::proportional(10.),
        if !classic {
            palette.muted
        } else if selected {
            Color32::WHITE
        } else {
            Color32::from_gray(200)
        },
    );
    clipped_label(
        ui,
        rect.min + Vec2::new(offset, 4.),
        (badge.left() - rect.left() - offset - 4.).max(10.),
        name,
        12.,
        color,
    );
    response
        .hover_hint(name)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn icon_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: appearance::Icon,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, label)
        });
        if selected || response.hovered() {
            ui.painter().rect_filled(
                rect,
                6.,
                if selected {
                    appearance::palette(ui.ctx()).cream
                } else {
                    crate::appearance::surface(ui.ctx())
                },
            );
        }
        appearance::icon(
            ui.painter(),
            rect.center(),
            icon,
            if selected {
                appearance::palette(ui.ctx()).accent
            } else {
                appearance::palette(ui.ctx()).muted
            },
            14.,
        );
        response.hover_hint(label)
    })
    .inner
}

fn sort_tab(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let text = ui.painter().layout_no_wrap(
        label.into(),
        FontId::proportional(12.),
        appearance::palette(ui.ctx()).ink,
    );
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(text.size().x + 20., 30.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            6.,
            if selected {
                appearance::palette(ui.ctx()).navy
            } else {
                crate::appearance::surface(ui.ctx())
            },
        );
    }
    if selected {
        appearance::calico_tabs(ui.painter(), rect.min + Vec2::new(8., 0.));
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.),
        if selected {
            Color32::WHITE
        } else {
            appearance::palette(ui.ctx()).muted
        },
    );
    response.hover_hint("Sort by this field · Click again to reverse")
}

pub(super) fn date_text(value: Option<std::time::SystemTime>) -> String {
    value
        .map(|time| {
            chrono::DateTime::<chrono::Local>::from(time)
                .format("%d %b %Y, %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "Unavailable".into())
}

pub(super) fn size_text(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024. * 1024.))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str, kind: EntryKind, day: u32) -> LibraryEntry {
        LibraryEntry {
            name: name.into(),
            path: name.into(),
            kind,
            date: NaiveDate::from_ymd_opt(2026, 10, day).unwrap(),
            modified: None,
            created: None,
            bytes: 1,
        }
    }

    #[test]
    fn selection_bar_keeps_primary_actions_on_screen_at_compact_widths() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut panel = LibraryPanel::default();
        let project = fixture(
            "An exceptionally long Library project title.myimage",
            EntryKind::Project,
            18,
        );
        panel.selection.click(&project.path, &[], false, false);
        panel.entries.push(project);
        for width in [320., 390., 490., 720.] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 80.))),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        assert!(panel.footer(ui).is_none());
                        assert!(
                            ui.min_rect().width() <= width + 1.,
                            "{width} {:?}",
                            ui.min_rect()
                        );
                    });
            });
            let tree = out.platform_output.accesskit_update.unwrap();
            for label in [
                "Move to Album…",
                "Move to Trash…",
                "Quick actions",
                "Clear selection",
                "Open in Editor",
            ] {
                assert!(
                    tree.nodes
                        .iter()
                        .any(|(_, node)| node.label() == Some(label)),
                    "{width} {label}"
                );
            }
        }
    }

    #[test]
    fn grid_and_list_hover_show_file_metadata_and_wait_for_fresh_dimensions() {
        for list in [false, true] {
            let ctx = egui::Context::default();
            let mut panel = LibraryPanel::default();
            let mut entry = fixture("Quarterly report.myimage", EntryKind::Project, 18);
            entry.bytes = 4096;
            entry.path = Path::new("/library").join(&entry.name);
            let texture = ctx.load_texture(
                "preview",
                egui::ColorImage::filled([2, 2], Color32::WHITE),
                egui::TextureOptions::default(),
            );
            panel.previews.insert(
                entry.path.clone(),
                CachedPreview {
                    preview: Preview::Ready {
                        texture,
                        original_size: [1200, 600],
                        album: None,
                    },
                    bytes: 16,
                    used: 0,
                },
            );
            let frame = |panel: &mut LibraryPanel, time, events| {
                ctx.run(
                    egui::RawInput {
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            assert!(
                                panel
                                    .card(
                                        ui,
                                        &entry,
                                        240.,
                                        if list { 72. } else { 160. },
                                        list,
                                        false
                                    )
                                    .is_none()
                            );
                        });
                    },
                )
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
            };
            assert!(
                !frame(&mut panel, 0., vec![])
                    .iter()
                    .any(|text| text == "Dimensions")
            );
            frame(
                &mut panel,
                0.1,
                vec![egui::Event::PointerMoved(Pos2::new(92., 48.))],
            );
            frame(&mut panel, 1., vec![]);
            let tooltip = frame(&mut panel, 1.1, vec![]);
            for text in [
                "Quarterly report.myimage",
                "Size",
                "4.0 KB",
                "18 Oct 2026",
                "Dimensions",
                "1200 × 600 px",
            ] {
                assert!(
                    tooltip.iter().any(|value| value == text),
                    "missing {text}: {tooltip:?}"
                );
            }
            assert!(!tooltip.iter().any(|value| value.contains("/library")));
            panel.outdated_previews.insert(entry.path.clone());
            let refreshing = frame(&mut panel, 1.2, vec![]);
            assert!(refreshing.iter().any(|value| value == "Loading…"));
            assert!(!refreshing.iter().any(|value| value == "1200 × 600 px"));
        }
    }

    #[test]
    fn sidebar_counts_follow_the_index_and_favorites_but_ignore_album_and_search_filters() {
        let mut panel = LibraryPanel::default();
        panel.entries = vec![
            fixture("a.myimage", EntryKind::Project, 17),
            fixture("b.myimage", EntryKind::Project, 18),
            fixture("album.bedizalbum", EntryKind::Album, 19),
        ];
        panel.restore_favorites(vec!["album.bedizalbum".into(), "outside.myimage".into()]);
        assert_eq!(panel.collection_counts(), (2, 0));
        panel.toggle_favorite(Path::new("a.myimage"));
        assert_eq!(panel.collection_counts(), (2, 1));
        panel.search = "b".into();
        panel.update_filter();
        assert_eq!(panel.filtered, [1]);
        assert_eq!(panel.collection_counts, Some((2, 1)));
        panel.restore_favorites(vec!["b.myimage".into()]);
        assert_eq!(panel.collection_counts(), (2, 2));
        panel.files_removed(&["b.myimage".into()]);
        assert_eq!(panel.collection_counts(), (1, 1));
        panel.note_missing(&["a.myimage".into()]);
        assert_eq!(panel.collection_counts(), (0, 0));
        panel.refresh();
        assert_eq!(panel.collection_counts, None);
    }

    #[test]
    #[ignore = "local benchmark for Library redraws with a large in-memory index"]
    fn measure_library_frame_cost() {
        let ctx = egui::Context::default();
        let root = Path::new("synthetic-library");
        let mut panel = LibraryPanel::default();
        panel.root = Some(root.to_owned());
        panel.needs_scan = false;
        for i in 0..10_000 {
            let entry = fixture(
                &format!("2026/10/17/capture-{i:05}.myimage"),
                EntryKind::Project,
                17,
            );
            if i % 100 == 0 {
                panel.preferences.favorites.insert(entry.path.clone());
            }
            panel.entries.push(entry);
        }
        let frame = |panel: &mut LibraryPanel| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 850.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        panel.ui(ui, root);
                    });
                },
            );
        };
        frame(&mut panel);
        frame(&mut panel);
        assert_eq!(panel.collection_counts(), (10_000, 100));
        for recount in [true, false] {
            let start = std::time::Instant::now();
            for _ in 0..20 {
                if recount {
                    panel.collection_counts = None;
                }
                frame(&mut panel);
            }
            if !cfg!(debug_assertions) && !recount {
                assert!(
                    start.elapsed() / 20 < std::time::Duration::from_millis(16),
                    "Slow Library frame {:?}",
                    start.elapsed() / 20
                );
            }
            eprintln!(
                "Library UI frame, 10000 projects, 100 favorites, recount={recount}, {:?}",
                start.elapsed() / 20
            );
        }
    }

    #[test]
    fn collections_dates_search_and_history_combine_and_favorites_persist() {
        let mut panel = LibraryPanel::default();
        panel.entries = vec![
            fixture("Alpha.png", EntryKind::Image, 17),
            fixture("Beta.myimage", EntryKind::Project, 18),
            fixture("Alpha.jpg", EntryKind::Image, 18),
        ];
        panel.toggle_favorite(Path::new("Alpha.jpg"));
        panel.toggle_favorite(Path::new("Beta.myimage"));
        panel.navigate(Location {
            collection: Collection::Favorites,
            date: DateFilter::Day(panel.entries[2].date),
        });
        assert_eq!(panel.filtered.len(), 2);
        panel.search = "alpha".into();
        panel.filter_dirty = true;
        panel.update_filter();
        assert_eq!(panel.filtered, [2]);
        panel.search.clear();
        panel.go_back();
        assert_eq!(panel.location(), Location::default());
        assert_eq!(panel.filtered.len(), 3);
        panel.go_forward();
        assert_eq!(panel.filtered.len(), 2);
        panel.navigate(Location {
            collection: Collection::Projects,
            date: DateFilter::All,
        });
        assert_eq!(panel.filtered, [1]);
        assert!(panel.forward.is_empty());
        let prefs = panel.take_preferences_change().unwrap();
        assert!(panel.take_preferences_change().is_none());
        let stored = serde_json::to_string(&prefs).unwrap();
        assert_eq!(
            serde_json::from_str::<BrowserPreferences>(&stored).unwrap(),
            prefs
        );
        panel.navigate(Location {
            collection: Collection::Favorites,
            date: DateFilter::All,
        });
        panel.toggle_favorite(Path::new("Beta.myimage"));
        panel.update_filter();
        assert_eq!(panel.filtered, [2]);
        assert_eq!(panel.calendar[&2026][&10].len(), 1);
    }

    #[test]
    fn every_sort_key_and_direction_uses_real_metadata_with_missing_dates_last() {
        use std::time::{Duration, UNIX_EPOCH};
        let mut entries = vec![
            fixture("z.png", EntryKind::Image, 1),
            fixture("Alpha.png", EntryKind::Image, 2),
            fixture("beta.png", EntryKind::Image, 3),
        ];
        entries[0].modified = Some(UNIX_EPOCH + Duration::from_secs(10));
        entries[0].created = Some(UNIX_EPOCH + Duration::from_secs(30));
        entries[0].bytes = 9;
        entries[1].modified = Some(UNIX_EPOCH + Duration::from_secs(30));
        entries[1].created = Some(UNIX_EPOCH + Duration::from_secs(10));
        entries[1].bytes = 3;
        entries[2].bytes = 6;
        for (sort, asc, desc) in [
            (SortBy::Modified, [0, 1, 2], [1, 0, 2]),
            (SortBy::Created, [1, 0, 2], [0, 1, 2]),
            (SortBy::Name, [1, 2, 0], [0, 2, 1]),
            (SortBy::Size, [1, 2, 0], [0, 2, 1]),
        ] {
            let mut indices = vec![2, 0, 1];
            library::sort_entries(&entries, &mut indices, sort, false);
            assert_eq!(indices, asc);
            library::sort_entries(&entries, &mut indices, sort, true);
            assert_eq!(indices, desc);
        }
        assert_eq!(date_text(None), "Unavailable");
    }
}
