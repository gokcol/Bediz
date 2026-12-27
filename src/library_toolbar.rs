//! Sorting, filtered selection and thumbnail density share a row when space allows.
use super::*;
use appearance::Icon;

fn order_label(sort: SortBy, descending: bool) -> &'static str {
    match (sort, descending) {
        (SortBy::Modified | SortBy::Created, true) => "Newest first",
        (SortBy::Modified | SortBy::Created, false) => "Oldest first",
        (SortBy::Name, true) => "Z to A",
        (SortBy::Name, false) => "A to Z",
        (SortBy::Size, true) => "Largest first",
        (SortBy::Size, false) => "Smallest first",
    }
}

impl LibraryPanel {
    pub(super) fn gallery_toolbar(&mut self, ui: &mut egui::Ui) {
        let p = appearance::palette(ui.ctx());
        let classic = self.preferences.layout == LibraryLayout::Classic;
        let thumbnails = self.preferences.layout != LibraryLayout::PreviewDesk
            && (!classic || self.preferences.view == GalleryView::Grid);
        let mut changed = false;
        egui::Frame::NONE
            .fill(p.surface)
            .stroke(Stroke::new(1., p.border))
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(7., 3.);
                ui.spacing_mut().interact_size.y = 28.;
                ui.spacing_mut().button_padding = Vec2::new(6., 3.);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let width = ui.available_width();
                ui.set_width(width);
                // Reserve for the longest field/order and selection states so selecting
                // cards never shifts the viewport under the pointer.
                let tabs = classic && width >= 540.;
                let sort_width = if tabs { 445. } else { 250. };
                let controls = if classic { 75. } else { 0. };
                let sizes = if thumbnails { 162. } else { 0. };
                let notices = if self.warnings.is_empty() { 0. } else { 75. };
                let stacked = width < sort_width + controls + sizes + 220. + notices;
                if stacked {
                    ui.horizontal(|ui| {
                        changed |= self.sort_controls(ui, tabs, width < controls + 250.);
                        if classic {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    changed |= self.view_switch(ui);
                                },
                            );
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let compact = width - sizes < 220. + notices;
                    if compact {
                        ui.spacing_mut().item_spacing.x = 4.;
                    }
                    self.selection_controls(ui, compact);
                    if !stacked {
                        ui.separator();
                        changed |= self.sort_controls(ui, tabs, false);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if classic && !stacked {
                            changed |= self.view_switch(ui);
                            if thumbnails {
                                ui.separator();
                            }
                        }
                        if thumbnails {
                            // Resizing only changes geometry. Leave the filtered order,
                            // selected items and scroll position intact.
                            self.preferences_dirty |=
                                density_controls(ui, &mut self.preferences.tile_size);
                        }
                    });
                });
            });
        if changed {
            self.preferences_dirty = true;
            self.filter_dirty = true;
            self.update_filter();
        }
    }

    fn selection_controls(&mut self, ui: &mut egui::Ui, compact: bool) {
        let p = appearance::palette(ui.ctx());
        let count = self.filtered.len();
        let selected = self.selection.paths.len();
        let mut all = count > 0 && selected == count;
        let notices = self.warnings.len();
        if compact && notices > 0 {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(16.), egui::Sense::hover());
            let ink = appearance::satin_ink(ui.ctx(), appearance::TileTone::Clay);
            appearance::icon(ui.painter(), rect.center(), Icon::Info, ink, 15.);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "Library notices")
            });
            response.hover_hint_ui(|ui| {
                ui.label(self.warnings.join("\n"));
            });
        } else if !compact {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(19.), egui::Sense::hover());
            appearance::icon(
                ui.painter(),
                rect.center(),
                Icon::Library,
                p.highlight(),
                17.,
            );
        }
        ui.label(
            RichText::new(crate::gallery_date::item_count(count))
                .font(appearance::heading(ui.ctx(), 13.))
                .color(p.ink),
        );
        if !compact {
            ui.separator();
        }
        let label = if all { "Deselect" } else { "Select all" };
        let toggle = ui
            .add_enabled_ui(count > 0, |ui| {
                appearance::style_checkbox(ui, selected > 0);
                ui.add(
                    egui::Checkbox::new(&mut all, RichText::new(label).size(12.))
                        .indeterminate(selected > 0 && selected < count),
                )
            })
            .inner
            .hover_hint(if all {
                "Clear the selection (Esc)"
            } else {
                "Select every item matching the current filters"
            });
        if toggle.changed() {
            self.cancel_marquee();
            if all {
                self.selection
                    .select_all(self.filtered.iter().map(|&i| &self.entries[i].path));
            } else {
                self.selection.clear();
            }
            self.selection.focus = Some(toggle.id);
            toggle.request_focus();
        }
        if !compact && notices > 0 {
            ui.label(
                RichText::new(format!(
                    "{notices} notice{}",
                    if notices == 1 { "" } else { "s" }
                ))
                .size(12.)
                .color(appearance::satin_ink(ui.ctx(), appearance::TileTone::Clay)),
            )
            .hover_hint_ui(|ui| {
                ui.label(self.warnings.join("\n"));
            });
        }
    }

    fn sort_controls(&mut self, ui: &mut egui::Ui, tabs: bool, compact: bool) -> bool {
        let prefs = &mut self.preferences;
        let previous = (prefs.sort, prefs.descending);
        if tabs {
            for sort in SortBy::ALL {
                if sort_tab(ui, sort.label(), prefs.sort == sort).clicked() {
                    if prefs.sort == sort {
                        prefs.descending = !prefs.descending;
                    }
                    prefs.sort = sort;
                }
            }
        } else {
            egui::ComboBox::from_id_salt("library-sort")
                .selected_text(RichText::new(prefs.sort.label()).size(12.5))
                .width(120.)
                .show_ui(ui, |ui| {
                    for sort in SortBy::ALL {
                        ui.selectable_value(&mut prefs.sort, sort, sort.label());
                    }
                })
                .response
                .hover_hint("Sort items within each capture date");
        }
        if prefs.sort != previous.0 {
            prefs.descending = prefs.sort != SortBy::Name;
        }
        let label = order_label(prefs.sort, prefs.descending);
        let icon = if prefs.descending {
            Icon::Down
        } else {
            Icon::Up
        };
        let hint = format!(
            "Reverse order · {}",
            order_label(prefs.sort, !prefs.descending)
        );
        let order = if compact {
            icon_button(ui, &hint, icon, true, false)
        } else {
            appearance::action_button(ui, label, icon, true, false).hover_hint(hint)
        };
        if order.clicked() {
            prefs.descending = !prefs.descending;
        }
        previous != (prefs.sort, prefs.descending)
    }

    fn view_switch(&mut self, ui: &mut egui::Ui) -> bool {
        let previous = self.preferences.view;
        for (view, name, icon) in [
            (GalleryView::List, "List view", Icon::List),
            (GalleryView::Grid, "Grid view", Icon::Library),
        ] {
            if icon_button(ui, name, icon, true, self.preferences.view == view).clicked() {
                self.preferences.view = view;
            }
        }
        previous != self.preferences.view
    }
}

fn density_controls(ui: &mut egui::Ui, size: &mut TileSize) -> bool {
    let width = ui.available_width().clamp(104., 252.);
    ui.allocate_ui_with_layout(
        Vec2::new(width, 30.),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            ui.spacing_mut().slider_width = width - 66.; // Two 30 pt buttons plus gaps.
            let previous = size.width();
            let mut value = previous;
            if density_step(ui, false, value > TileSize::MIN) {
                value = value.saturating_sub(16).max(TileSize::MIN);
            }
            let slider =
                appearance::thumbnail_slider(ui, &mut value, TileSize::MIN..=TileSize::MAX)
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if slider.drag_started() {
                // Let the arrow keys fine-tune the width after a pointer drag.
                slider.request_focus();
            }
            if density_step(ui, true, value < TileSize::MAX) {
                value = (value + 16).min(TileSize::MAX);
            }
            if value != previous {
                *size = TileSize::from_width(value);
                ui.ctx().request_repaint();
            }
            // The gallery reflows live. Save once at the end of a drag, or
            // immediately for a button, keyboard or accessibility adjustment.
            slider.drag_stopped() || (value != previous && !slider.dragged())
        },
    )
    .inner
}

fn density_step(ui: &mut egui::Ui, larger: bool, enabled: bool) -> bool {
    let label = if larger {
        "Larger thumbnails"
    } else {
        "Smaller thumbnails"
    };
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
        });
        let p = appearance::palette(ui.ctx());
        let ink = if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 6, p.cream);
            p.highlight()
        } else {
            p.muted
        };
        if larger {
            appearance::icon(ui.painter(), rect.center(), Icon::View, ink, 17.);
        } else {
            for x in [-5., 0., 5.] {
                for y in [-5., 0., 5.] {
                    ui.painter()
                        .circle_filled(rect.center() + egui::vec2(x, y), 1.5, ink);
                }
            }
        }
        response
            .hover_hint(label)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_toolbar_fits_all_layouts_without_a_selection_height_jump() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        appearance::apply(&ctx);
        let mut panel = LibraryPanel::default();
        panel.filtered = (0..10_000).collect();
        panel.preferences.sort = SortBy::Size;
        panel.preferences.descending = false;
        for (layout, view) in LibraryLayout::ALL
            .into_iter()
            .map(|layout| (layout, GalleryView::Grid))
            .chain([(LibraryLayout::Classic, GalleryView::List)])
        {
            panel.preferences.layout = layout;
            panel.preferences.view = view;
            for width in [320., 380., 535., 640., 805., 1000.] {
                for notices in [false, true] {
                    panel.warnings = if notices {
                        vec!["Unreadable file".into(); 10]
                    } else {
                        vec![]
                    };
                    let mut height = None;
                    for selected in [false, true] {
                        panel.selection.paths.clear();
                        if selected {
                            panel.selection.paths.insert("example.myimage".into());
                        }
                        let input = egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(width, 120.),
                            )),
                            ..Default::default()
                        };
                        let output = ctx.run(input, |ctx| {
                            egui::CentralPanel::default().frame(egui::Frame::NONE).show(
                                ctx,
                                |ui| {
                                    let bounds =
                                        ui.scope(|ui| panel.gallery_toolbar(ui)).response.rect;
                                    assert!(
                                        bounds.width() <= width + 1.,
                                        "{layout:?} {width} {notices} {bounds:?}"
                                    );
                                    assert_eq!(
                                        *height.get_or_insert(bounds.height()),
                                        bounds.height()
                                    );
                                    if width >= 1000. {
                                        assert!(bounds.height() <= 42., "{layout:?} {bounds:?}");
                                    }
                                },
                            );
                        });
                        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
                        let slider = nodes
                            .iter()
                            .find(|(_, node)| node.label() == Some("Thumbnail width"));
                        assert_eq!(
                            slider.is_some(),
                            layout != LibraryLayout::PreviewDesk && view != GalleryView::List
                        );
                        if let Some((_, slider)) = slider {
                            let track = slider.bounds().unwrap();
                            assert!(
                                track.x1 - track.x0 >= 64.,
                                "{layout:?} {width} {notices} {track:?}"
                            );
                            assert_eq!(slider.min_numeric_value(), Some(56.));
                            assert_eq!(slider.max_numeric_value(), Some(288.));
                        }
                    }
                }
            }
        }
    }
}
