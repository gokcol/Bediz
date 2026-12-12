//! Browse the captures in an album by date, independently of their PDF order.
use super::*;
use crate::library::TileSize;
use chrono::NaiveDate;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Gallery {
    pub(super) selected: BTreeSet<u64>,
    anchor: Option<u64>,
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
        self.selected
            .retain(|id| entries.iter().any(|entry| entry.id == *id));
        if self
            .anchor
            .is_some_and(|id| !entries.iter().any(|entry| entry.id == id))
        {
            self.anchor = None;
        }
    }

    pub(super) fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }

    fn pick(&mut self, id: u64, order: &[u64], toggle: bool, extend: bool) {
        if extend
            && let Some(from) = self
                .anchor
                .and_then(|id| order.iter().position(|&item| item == id))
            && let Some(to) = order.iter().position(|&item| item == id)
        {
            if !toggle {
                self.clear();
                self.anchor = Some(order[from]);
            }
            self.selected.extend(&order[from.min(to)..=from.max(to)]);
            return;
        }
        if !toggle {
            self.selected.clear();
        }
        if !toggle || !self.selected.remove(&id) {
            self.selected.insert(id);
        }
        self.anchor = Some(id);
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
        let order: Vec<_> = groups
            .values()
            .rev()
            .flatten()
            .filter(|entry| entry.size.is_some())
            .map(|entry| entry.id)
            .collect();
        let (minimum, height) = tile_size.card_size();
        let height = height * 0.86;
        let gap = ui.spacing().item_spacing;
        let available = (ui.available_width() - 14.).max(40.);
        let columns = ((available + gap.x) / (minimum + gap.x)).floor().max(1.) as usize;
        let width = (available - gap.x * (columns - 1) as f32) / columns as f32;
        let header_height = 29.;
        let mut action = None;
        let mut visible_ids = Vec::new();
        egui::ScrollArea::vertical()
            .id_salt(("album-captures", path))
            .auto_shrink([false; 2])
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
                    top += header_height + gap.y;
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
                                if let Some(next) = self.card(ui, rect, entry, preview, &order) {
                                    action = Some(next);
                                }
                            }
                        }
                        top += height + gap.y;
                    }
                    top += 6.;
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
    ) -> Option<Action> {
        let id = entry.id;
        let filled = entry.size.is_some();
        let palette = appearance::palette(ui.ctx());
        let response = ui.interact(rect, ui.id().with(("capture", id)), egui::Sense::click());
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
        let response = response.on_hover_text(tooltip);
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
                ui.ctx().request_repaint();
            }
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
