//! Browse the captures in an album by date, independently of their PDF order.
use super::*;
use crate::library::TileSize;
use crate::thumbnail_range::Endpoint;
use chrono::NaiveDate;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Gallery {
    pub(super) selected: BTreeSet<u64>,
    collapsed: BTreeSet<NaiveDate>,
    anchor: Option<u64>,
    scroll_anchor: Option<ScrollAnchor>,
    range_end: Option<Endpoint<u64>>,
    focus: Option<egui::Id>,
}

// Preserve the same capture across column changes while pinching, just as in Library.
struct ScrollAnchor {
    index: usize,
    offset: f32,
    height: f32,
}

pub(super) enum Action {
    Open(u64),
    Details(u64),
    MoveToLibrary,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Section {
    Waiting,
    UnknownDate,
    Day(NaiveDate),
}

fn sections(entries: &[album::Entry]) -> BTreeMap<Section, Vec<&album::Entry>> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for entry in entries {
        let section = if entry.size.is_none() {
            Section::Waiting
        } else {
            entry
                .capture_date()
                .map_or(Section::UnknownDate, Section::Day)
        };
        groups.entry(section).or_default().push(entry);
    }
    groups
}

impl Gallery {
    pub(super) fn retain(&mut self, entries: &[album::Entry]) {
        let filled = |id: &u64| entries.iter().any(|e| e.id == *id && e.size.is_some());
        self.selected.retain(filled);
        self.anchor = self.anchor.filter(filled);
        self.range_end = self.range_end.filter(|end| filled(&end.item));
        if self.anchor.is_none() {
            self.range_end = None;
        }
    }

    pub(super) fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
        self.range_end = None;
    }

    fn pick(&mut self, id: u64, order: &[u64], toggle: bool, extend: bool) {
        if extend
            && let Some(from) = self
                .anchor
                .and_then(|id| order.iter().position(|&item| item == id))
            && let Some(to) = order.iter().position(|&item| item == id)
        {
            if !toggle {
                self.selected.clear();
            }
            self.selected.extend(&order[from.min(to)..=from.max(to)]);
            self.range_end = Some(Endpoint::new(id));
            return;
        }
        if !toggle {
            self.selected.clear();
        }
        if !toggle || !self.selected.remove(&id) {
            self.selected.insert(id);
        }
        self.anchor = Some(id);
        self.range_end = None;
    }

    fn keyboard(&mut self, ui: &egui::Ui, order: &[u64], row_starts: &[usize]) -> Option<usize> {
        let focus = self.focus?;
        if !self.selected.is_empty() && crate::thumbnail_range::clear_requested(ui, focus) {
            self.clear();
            return None;
        }
        if !crate::thumbnail_range::can_select(ui, self.focus) {
            return None;
        }
        let anchor = self.anchor.as_ref()?;
        let target = crate::thumbnail_range::target(
            ui.ctx(),
            order.len(),
            row_starts,
            anchor,
            self.range_end.as_ref(),
            |current| order.iter().position(|id| id == current),
        )?;
        let end = target.map(|i| order[i]);
        if end.item != self.range_end.map_or(*anchor, |e| e.item) {
            self.pick(end.item, order, false, true);
            self.range_end = Some(end);
            ui.ctx().request_repaint();
        }
        Some(target.item)
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        path: &Path,
        entries: &[album::Entry],
        previews: &HashMap<u64, EntryPreview>,
        tile_size: TileSize,
        day_style: crate::library::DayStyle,
    ) -> (Option<Action>, Vec<u64>) {
        let groups = sections(entries);
        let height = tile_size.card_height() * 0.86;
        let gap = ui.spacing().item_spacing;
        let available = (ui.available_width() - 14.).max(40.);
        let days = crate::gallery_date::DayLayout::new(day_style, available);
        let dated_grid = tile_size.fit_columns(days.grid_width(), gap.x);
        let plain_grid = tile_size.fit_columns(available, gap.x);
        let row_step = height + gap.y;
        let mut action = None;
        let mut visible_ids = Vec::new();
        let mut order = Vec::with_capacity(entries.len());
        let mut row_starts = Vec::new();
        let mut row_tops = Vec::new();
        let mut blocks = Vec::new();
        let mut top = 0.;
        for (&section, group) in groups.iter().rev() {
            let grid = if matches!(section, Section::Day(_)) {
                dated_grid
            } else {
                plain_grid
            };
            let (columns, _) = grid;
            let closed = matches!(section, Section::Day(d) if self.collapsed.contains(&d));
            let body = group.len().div_ceil(columns) as f32 * row_step - gap.y;
            let block = days.block(top, body, closed);
            let start = if matches!(section, Section::Day(_)) {
                top = block.frame.bottom() + 12.;
                block.grid.min
            } else {
                let origin = egui::pos2(0., top + 34. + gap.y);
                top = origin.y + body + 12.;
                origin
            };
            blocks.push((section, group, block, start, closed, grid));
            if !closed && section != Section::Waiting {
                for (i, row) in group.chunks(columns).enumerate() {
                    row_starts.push(order.len());
                    row_tops.push(start.y + i as f32 * row_step);
                    order.extend(row.iter().map(|entry| entry.id));
                }
            }
        }
        let target = self.keyboard(ui, &order, &row_starts);
        let row_top = |i| row_tops[row_starts.partition_point(|&start| start <= i) - 1];
        let mut scroll = crate::thumbnail_range::gallery_scroll(
            ui,
            ("album-captures", path),
            target.map(row_top),
            height,
        );
        if let Some(anchor) = &mut self.scroll_anchor
            && anchor.index < order.len()
            && anchor.height != height
            && target.is_none()
        {
            anchor.offset *= height / anchor.height;
            anchor.height = height;
            scroll = scroll.vertical_scroll_offset((row_top(anchor.index) - anchor.offset).max(0.));
        }
        scroll.show_viewport(ui, |ui, viewport| {
            if viewport.top() <= 0.5 {
                self.scroll_anchor = None;
            } else if self.scroll_anchor.as_ref().is_none_or(|a| {
                a.index >= order.len() || (row_top(a.index) - viewport.top() - a.offset).abs() > 1.
            }) {
                let first = row_tops.partition_point(|&y| y + height < viewport.top());
                self.scroll_anchor = row_starts.get(first).map(|&index| ScrollAnchor {
                    index,
                    offset: row_tops[first] - viewport.top(),
                    height,
                });
            }
            let origin = ui.max_rect().min;
            let today = chrono::Local::now().date_naive();
            ui.set_min_height((top - 12.).max(0.));
            for (section, group, block, start, closed, (columns, width)) in blocks {
                if block.frame.top() > viewport.bottom() {
                    break;
                }
                if let Section::Day(date) = section {
                    if !block.frame.intersects(viewport) {
                        continue;
                    }
                    let selected = group
                        .iter()
                        .filter(|e| self.selected.contains(&e.id))
                        .count();
                    let response = block.show(ui, viewport, date, today, group.len(), selected);
                    if response.toggle {
                        if !self.collapsed.remove(&date) {
                            self.collapsed.insert(date);
                        }
                        self.range_end = None;
                        ui.ctx().request_repaint();
                    }
                    if let Some(checkbox) = response.selection {
                        if selected == group.len() {
                            for entry in group {
                                self.selected.remove(&entry.id);
                            }
                            self.anchor = self.selected.first().copied();
                        } else {
                            self.selected.extend(group.iter().map(|e| e.id));
                            self.anchor = Some(group[0].id);
                        }
                        self.range_end = None;
                        self.focus = Some(checkbox.id);
                        checkbox.request_focus();
                        ui.ctx().request_repaint();
                    }
                    if closed {
                        continue;
                    }
                } else {
                    let rect = Rect::from_min_size(
                        origin + Vec2::new(0., block.frame.top()),
                        Vec2::new(available, 34.),
                    );
                    if ui.is_rect_visible(rect) {
                        other_header(ui, rect, section, group.len());
                    }
                }
                for (i, row) in group.chunks(columns).enumerate() {
                    let y = start.y + i as f32 * row_step;
                    if y > viewport.bottom() {
                        break;
                    }
                    if y + height <= viewport.top() {
                        continue;
                    }
                    for (column, &entry) in row.iter().enumerate() {
                        let rect = Rect::from_min_size(
                            origin + Vec2::new(start.x + column as f32 * (width + gap.x), y),
                            Vec2::new(width, height),
                        );
                        let preview = previews.get(&entry.id);
                        if entry.size.is_some() {
                            visible_ids.push(entry.id);
                        }
                        let focus = target.is_some_and(|i| order[i] == entry.id);
                        if let Some(next) = self.card(ui, rect, entry, preview, &order, focus) {
                            action = Some(next);
                        }
                    }
                }
            }
            crate::tooltip::finish_gallery(ui);
        });
        (action, visible_ids)
    }

    fn card(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        entry: &album::Entry,
        preview: Option<&EntryPreview>,
        order: &[u64],
        focus: bool,
    ) -> Option<Action> {
        let id = entry.id;
        let filled = entry.size.is_some();
        let palette = appearance::palette(ui.ctx());
        let response = ui.interact(rect, ui.id().with(("capture", id)), egui::Sense::click());
        if filled && (focus || response.clicked() || response.secondary_clicked()) {
            self.focus = Some(response.id);
            response.request_focus();
        }
        if filled && response.clicked() {
            let modifiers = ui.input(|input| input.modifiers);
            self.pick(
                id,
                order,
                modifiers.command || modifiers.ctrl,
                modifiers.shift,
            );
            ui.ctx().request_repaint();
        }
        if filled && response.secondary_clicked() && !self.selected.contains(&id) {
            self.pick(id, order, false, false);
            ui.ctx().request_repaint();
        }
        let selected = self.selected.contains(&id);
        let highlighted = selected || response.hovered() || response.has_focus();
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                &entry.title,
            )
        });
        ui.painter().rect(
            rect.shrink(1.),
            10,
            if selected {
                palette.cream
            } else {
                palette.surface
            },
            if highlighted {
                Stroke::new(if selected { 2. } else { 1_f32 }, palette.accent)
            } else {
                Stroke::new(1_f32, palette.border)
            },
            egui::StrokeKind::Inside,
        );
        let compact = TileSize::compact_card(rect.width(), rect.height());
        let generated = filled && gallery_details::time_from_stem(&entry.title).is_some();
        let title = (!generated).then_some(entry.title.as_str());
        let image = Rect::from_min_max(
            rect.min + Vec2::splat(5.),
            rect.max
                - Vec2::new(
                    5.,
                    if compact {
                        5.
                    } else {
                        gallery_details::caption_height(title.is_some())
                    },
                ),
        );
        ui.painter().rect_filled(image, 7, palette.base);
        if let Some(preview) = preview.and_then(|p| p.image.as_ref()) {
            let size = preview.size_vec2();
            let fit = (image.width() / size.x).min(image.height() / size.y);
            ui.painter().image(
                preview.id(),
                Rect::from_center_size(image.center(), size * fit),
                Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        } else {
            appearance::icon(
                ui.painter(),
                image.center(),
                Icon::Capture,
                palette.muted,
                24.,
            );
        }
        if !compact {
            gallery_details::paint_caption(ui, rect, title, image_size(entry, preview));
        }
        let response = response.gallery_hint(|| capture_hover(entry, preview));
        if filled && (!compact || selected || response.contains_pointer() || response.has_focus()) {
            let checkbox_area = Rect::from_min_size(rect.min + Vec2::splat(9.), Vec2::splat(24.));
            ui.painter().rect_filled(checkbox_area, 6, palette.surface);
            let mut checked = selected;
            let checkbox = ui
                .push_id(("select", id), |ui| {
                    ui.place(checkbox_area, egui::Checkbox::without_text(&mut checked))
                })
                .inner;
            checkbox.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Checkbox,
                    ui.is_enabled(),
                    checked,
                    format!("Select {}", entry.title),
                )
            });
            if checkbox.changed() {
                self.pick(id, order, true, false);
                self.focus = Some(checkbox.id);
                checkbox.request_focus();
                ui.ctx().request_repaint();
            }
            checkbox.hover_hint("Select capture · Shift+Arrow for a range");
        }
        let mut action = (response.double_clicked() && filled).then_some(Action::Open(id));
        response.context_menu(|ui| {
            if appearance::action_button(ui, "Open in Editor", Icon::Edit, filled, false).clicked()
            {
                action = Some(Action::Open(id));
                ui.close();
            }
            if appearance::action_button(ui, "Edit title and note…", Icon::Pencil, true, false)
                .clicked()
            {
                action = Some(Action::Details(id));
                ui.close();
            }
            let count = if self.selected.contains(&id) {
                self.selected.len()
            } else {
                1
            };
            let label = if count > 1 {
                format!("Move {count} images to Library")
            } else {
                "Move to Library".into()
            };
            if appearance::action_button(ui, &label, Icon::Library, filled, false).clicked() {
                if !self.selected.contains(&id) {
                    self.pick(id, order, false, false);
                }
                action = Some(Action::MoveToLibrary);
                ui.close();
            }
        });
        action
    }
}

fn other_header(ui: &mut egui::Ui, rect: Rect, section: Section, count: usize) {
    let (label, icon) = match section {
        Section::Day(_) => unreachable!(),
        Section::UnknownDate => ("Date unknown", Icon::CalendarMonth),
        Section::Waiting => ("Waiting for capture", Icon::Capture),
    };
    let palette = appearance::palette(ui.ctx());
    ui.painter().rect_filled(rect, 5, palette.base);
    appearance::icon(
        ui.painter(),
        rect.left_center() + Vec2::new(16., 0.),
        icon,
        palette.accent,
        16.,
    );
    let text = Rect::from_min_max(rect.min + Vec2::new(30., 0.), rect.max - Vec2::new(42., 0.));
    ui.place(
        text,
        egui::Label::new(egui::RichText::new(label).strong()).truncate(),
    );
    ui.painter().text(
        rect.right_center() - Vec2::new(9., 0.),
        egui::Align2::RIGHT_CENTER,
        count,
        egui::FontId::proportional(12.),
        palette.muted,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn album_pinch_keeps_the_same_capture_visible_across_column_changes() {
        let ctx = egui::Context::default();
        let mut gallery = Gallery::default();
        let path = Path::new("Test.bedizalbum");
        let entries: Vec<_> = (1..=180)
            .map(|id| album::Entry {
                id,
                title: format!("Capture {id}"),
                note: String::new(),
                size: Some([160, 90]),
                captured_on: Some("2026-12-21".into()),
                captured_time: None,
                modified_at: None,
            })
            .collect();
        let mut anchor = None;
        for width in [200, 250, 160, 95, 288, 135, 200] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(760., 415.))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if anchor.is_none() {
                            let id = ui.make_persistent_id(egui::Id::new(("album-captures", path)));
                            let mut state = egui::scroll_area::State::default();
                            state.offset.y = 1650.;
                            state.store(ctx, id);
                        }
                        let (_, shown) = gallery.show(
                            ui,
                            path,
                            &entries,
                            &HashMap::new(),
                            TileSize::from_width(width),
                            crate::library::DayStyle::default(),
                        );
                        let id = *anchor.get_or_insert(shown[0]);
                        assert!(
                            id > 1 && shown.contains(&id),
                            "width {width}, expected {id} in {shown:?}"
                        );
                    });
                },
            );
        }
    }

    #[test]
    fn cards_show_full_image_and_project_size_and_keep_details_on_small_tiles() {
        let ctx = egui::Context::default();
        let mut gallery = Gallery::default();
        let mut entry = album::Entry {
            id: 2,
            title: "090713-123456789".into(),
            note: "Original caption".into(),
            size: Some([1200, 600]),
            captured_on: Some("2026-10-18".into()),
            captured_time: None,
            modified_at: None,
        };
        let preview = EntryPreview {
            image: Some(ctx.load_texture(
                "thumbnail",
                egui::ColorImage::filled([4, 2], Color32::WHITE),
                egui::TextureOptions::default(),
            )),
            bytes: Some(4096),
        };
        let mut frame = |entry: &album::Entry, width: f32, time, events| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 160.));
                        gallery.card(ui, rect, entry, Some(&preview), &[2], false);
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
        for (width, t) in [(290., 0.), (200., 0.05)] {
            let card = frame(&entry, width, t, vec![]);
            assert!(
                card.iter().any(|s| s == "1200 × 600 px · 4.0 KB"),
                "{card:?}"
            );
            assert!(
                !card
                    .iter()
                    .any(|s| s.contains("Captured") || s.contains("09:07") || s.contains("2026"))
            );
        }
        entry.captured_time = Some("09:07:13".into());
        entry.modified_at = Some(std::time::SystemTime::now());
        entry.title = "Sample title".into();
        let narrow = frame(&entry, 100., 0.1, vec![]);
        assert!(
            narrow
                .iter()
                .any(|s| s.contains("1200") && s.contains("600"))
        );
        assert!(narrow.iter().any(|s| s == "Sample title"));
        frame(
            &entry,
            72.,
            0.2,
            vec![egui::Event::PointerMoved(Pos2::new(52., 80.))],
        );
        let tooltip = frame(&entry, 72., 0.38, vec![]);
        for label in [
            "Sample title",
            "Original caption",
            "Size",
            "4.0 KB",
            "Original",
            "18 Oct 2026 · 09:07:13",
            "Modified",
            &gallery_details::date_text(entry.modified_at),
            "Dimensions",
            "1200 × 600 px",
        ] {
            assert!(
                tooltip.iter().any(|s| s == label),
                "missing {label}: {tooltip:?}"
            );
        }
    }

    #[test]
    fn album_shift_arrows_cross_dates_and_skip_waiting_slots() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        let entries: Vec<_> = (1..=15)
            .map(|id| album::Entry {
                id,
                title: format!("Capture {id}"),
                note: String::new(),
                size: (id != 6).then_some([160, 90]),
                captured_time: None,
                modified_at: None,
                captured_on: (id != 1).then(|| format!("2026-10-0{}", if id > 12 { 6 } else { 5 })),
            })
            .collect();
        let mut gallery = Gallery::default();
        let frame = |gallery: &mut Gallery, events| {
            let mut shown = Vec::new();
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(555., 420.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let (action, ids) = gallery.show(
                            ui,
                            Path::new("Demo.bedizalbum"),
                            &entries,
                            &HashMap::new(),
                            TileSize::Medium,
                            crate::library::DayStyle::default(),
                        );
                        assert!(action.is_none());
                        shown = ids;
                    });
                },
            );
            (out, shown)
        };
        let keys = |key, count| {
            (0..count)
                .map(|i| Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: i > 0,
                    modifiers: if key == Key::Escape {
                        Modifiers::NONE
                    } else {
                        Modifiers::SHIFT
                    },
                })
                .collect()
        };
        let (out, _) = frame(&mut gallery, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == "Capture 14" => {
                    Some(t.pos + Vec2::new(30., -40.))
                }
                _ => None,
            })
            .unwrap();
        for pressed in [true, false] {
            frame(
                &mut gallery,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(gallery.selected, BTreeSet::from([14]));
        // Two columns, then a single capture before the next day's full row.
        frame(&mut gallery, keys(Key::ArrowDown, 1));
        assert_eq!(gallery.selected, BTreeSet::from([14, 15]));
        frame(&mut gallery, keys(Key::ArrowDown, 1));
        assert_eq!(gallery.selected, BTreeSet::from([14, 15, 2, 3]));
        frame(&mut gallery, keys(Key::ArrowUp, 2));
        assert_eq!(gallery.selected, BTreeSet::from([14]));
        frame(&mut gallery, keys(Key::ArrowRight, 2));
        assert_eq!(gallery.selected, BTreeSet::from([14, 15, 2]));
        frame(&mut gallery, keys(Key::ArrowLeft, 3));
        assert_eq!(gallery.selected, BTreeSet::from([13, 14]));
        let (_, shown) = frame(&mut gallery, keys(Key::ArrowRight, 20));
        assert!(shown.contains(&1));
        assert_eq!(gallery.selected.len(), 13);
        assert!(!gallery.selected.contains(&6));
        frame(&mut gallery, keys(Key::ArrowLeft, 1));
        assert!(!gallery.selected.contains(&1));
        frame(&mut gallery, keys(Key::Escape, 1));
        assert!(gallery.selected.is_empty());
    }

    #[test]
    fn date_headers_and_thumbnail_selection_follow_the_gallery_order() {
        let ctx = egui::Context::default();
        let entry = |id, title: &str, date: Option<&str>| album::Entry {
            id,
            title: title.into(),
            note: String::new(),
            size: Some([160, 90]),
            captured_on: date.map(str::to_owned),
            captured_time: None,
            modified_at: None,
        };
        let entries = [
            entry(1, "Older", Some("2026-10-05")),
            entry(2, "Current", Some("2026-10-06")),
            entry(3, "Earlier capture", None),
            entry(4, "Another current capture", Some("2026-10-06")),
        ];
        let mut gallery = Gallery::default();
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(625., 760.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let (_, visible) = gallery.show(
                            ui,
                            Path::new("Demo.bedizalbum"),
                            &entries,
                            &HashMap::new(),
                            TileSize::Medium,
                            crate::library::DayStyle::default(),
                        );
                        assert_eq!(visible, [2, 4, 1, 3]);
                    });
                },
            )
        };
        let output = frame(vec![]);
        let labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(labels.iter().any(|s| s.ends_with("Oct 6, 2026")));
        assert!(labels.iter().any(|s| s.ends_with("Oct 5, 2026")));
        assert!(labels.contains(&"Date unknown"));
        let cards: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(shape)
                    if (shape.rect.height() - (194. * 0.86 - 2.)).abs() < 0.01 =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .collect();
        // The first day's two cards fill the frame, and a single capture on
        // the next day stays aligned to the same column.
        let first = cards[0];
        let second = cards[1];
        assert!((first.left() - (625. - 14. - second.right())).abs() < 0.1);
        assert_eq!(first.x_range(), cards[2].x_range());
        let click = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        for (pos, badge) in [
            (cards[0].center(), "1 of 2 selected"),
            (cards[1].min + Vec2::splat(20.), "2 selected"),
        ] {
            frame(vec![egui::Event::PointerMoved(pos), click(pos, true)]);
            frame(vec![click(pos, false)]);
            assert!(frame(vec![]).shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == badge)
            }));
        }
        assert_eq!(gallery.selected, BTreeSet::from([2, 4]));
    }
}
