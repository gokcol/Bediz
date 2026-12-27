//! Browse the captures in an album by date, independently of their PDF order.
use super::*;
use crate::library::TileSize;
use crate::thumbnail_range::Endpoint;
use chrono::NaiveDate;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Gallery {
    pub(super) selected: BTreeSet<u64>,
    anchor: Option<u64>,
    range_end: Option<Endpoint<u64>>,
    focus: Option<egui::Id>,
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
        previews: &HashMap<u64, Option<egui::TextureHandle>>,
        tile_size: TileSize,
    ) -> (Option<Action>, Vec<u64>) {
        let groups = sections(entries);
        let (minimum, height) = tile_size.card_size();
        let height = height * 0.86;
        let gap = ui.spacing().item_spacing;
        let available = (ui.available_width() - 14.).max(40.);
        let columns = ((available + gap.x) / (minimum + gap.x)).floor().max(1.) as usize;
        let width = (available - gap.x * (columns - 1) as f32) / columns as f32;
        let header_height = 29.;
        let header_step = header_height + gap.y;
        let row_step = height + gap.y;
        let section_gap = 6.;
        let mut action = None;
        let mut visible_ids = Vec::new();
        let mut order = Vec::with_capacity(entries.len());
        let mut row_starts = Vec::new();
        for (section, group) in groups.iter().rev() {
            if *section != Section::Waiting {
                for row in group.chunks(columns) {
                    row_starts.push(order.len());
                    order.extend(row.iter().map(|entry| entry.id));
                }
            }
        }
        let target = self.keyboard(ui, &order, &row_starts);
        let target_top = target.and_then(|mut index| {
            let mut top = 0.;
            // The non-selectable waiting section follows all filled groups.
            for group in groups.values().rev() {
                top += header_step;
                if index < group.len() {
                    return Some(top + (index / columns) as f32 * row_step);
                }
                index -= group.len();
                top += group.len().div_ceil(columns) as f32 * row_step + section_gap;
            }
            None
        });
        crate::thumbnail_range::gallery_scroll(ui, ("album-captures", path), target_top, height)
            .show_viewport(ui, |ui, viewport| {
                let origin = ui.max_rect().min;
                let mut top = 0.;
                for (section, group) in groups.iter().rev() {
                    if top + header_height > viewport.top() && top < viewport.bottom() {
                        let rect = Rect::from_min_size(
                            origin + Vec2::new(0., top),
                            Vec2::new(available, header_height),
                        );
                        day_header(ui, rect, *section, group.len());
                    }
                    top += header_step;
                    for row in group.chunks(columns) {
                        if top + height > viewport.top() && top < viewport.bottom() {
                            for (column, &entry) in row.iter().enumerate() {
                                let rect = Rect::from_min_size(
                                    origin + Vec2::new(column as f32 * (width + gap.x), top),
                                    Vec2::new(width, height),
                                );
                                let preview = previews.get(&entry.id).and_then(Option::as_ref);
                                if entry.size.is_some() {
                                    visible_ids.push(entry.id);
                                }
                                let focus = target.is_some_and(|i| order[i] == entry.id);
                                if let Some(next) =
                                    self.card(ui, rect, entry, preview, &order, focus)
                                {
                                    action = Some(next);
                                }
                            }
                        }
                        top += row_step;
                    }
                    top += section_gap;
                }
                ui.set_min_height(top);
            });
        (action, visible_ids)
    }

    fn card(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        entry: &album::Entry,
        preview: Option<&egui::TextureHandle>,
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
                Stroke::new(if selected { 2. } else { 1. }, palette.accent)
            } else {
                Stroke::new(1., palette.border)
            },
            egui::StrokeKind::Inside,
        );
        let image = Rect::from_min_max(rect.min + Vec2::splat(5.), rect.max - Vec2::new(5., 38.));
        ui.painter().rect_filled(image, 7, palette.base);
        if let Some(preview) = preview {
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
        let footer = Rect::from_min_max(
            egui::pos2(rect.left() + 9., image.bottom() + 1.),
            rect.max - Vec2::splat(9.),
        );
        ui.place(
            footer,
            egui::Label::new(egui::RichText::new(&entry.title).strong())
                .selectable(false)
                .truncate(),
        );
        let tooltip = if entry.note.is_empty() {
            entry.title.clone()
        } else {
            format!("{}\n{}", entry.title, entry.note)
        };
        let response = response.hover_hint(tooltip);
        if filled {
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

fn day_header(ui: &mut egui::Ui, rect: Rect, section: Section, count: usize) {
    let palette = appearance::palette(ui.ctx());
    ui.painter().rect_filled(rect, 5, palette.base);
    let (label, icon) = match section {
        Section::Day(date) => (
            date.format("%Y / %B / %d · %A").to_string(),
            Icon::CalendarDay,
        ),
        Section::UnknownDate => ("Date unknown".into(), Icon::CalendarDay),
        Section::Waiting => ("Waiting for capture".into(), Icon::Capture),
    };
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
    fn album_shift_arrows_cross_dates_and_skip_waiting_slots() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        let entries: Vec<_> = (1..=15)
            .map(|id| album::Entry {
                id,
                title: format!("Capture {id}"),
                note: String::new(),
                size: (id != 6).then_some([160, 90]),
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
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(775., 760.))),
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
        assert!(labels.contains(&"2026 / October / 06 · Tuesday"));
        assert!(labels.contains(&"2026 / October / 05 · Monday"));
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
        let click = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        for pos in [cards[0].center(), cards[1].min + Vec2::splat(20.)] {
            frame(vec![egui::Event::PointerMoved(pos), click(pos, true)]);
            frame(vec![click(pos, false)]);
        }
        assert_eq!(gallery.selected, BTreeSet::from([2, 4]));
    }
}
