//! Selection is independent from the open document and from the other browser surface.
use crate::thumbnail_range::Endpoint;
use eframe::egui;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Default)]
pub(super) struct FileSelection {
    pub paths: BTreeSet<PathBuf>,
    anchor: Option<PathBuf>,
    // The moving end of a Shift range can be on either side of the anchor.
    range_end: Option<Endpoint<PathBuf>>,
    // Only valid for a continuous keyboard range in the current gallery order.
    // Recents can reorder independently and uses the path lookup instead.
    gallery_range: Option<(usize, usize)>,
    pub focus: Option<egui::Id>,
}
impl FileSelection {
    pub(super) fn order_changed(&mut self) {
        self.gallery_range = None;
        self.range_end = None;
    }
    pub fn click(&mut self, path: &Path, order: &[PathBuf], toggle: bool, range: bool) {
        self.gallery_range = None;
        if range
            && let Some(a) = self
                .anchor
                .as_ref()
                .and_then(|p| order.iter().position(|q| q == p))
            && let Some(b) = order.iter().position(|q| q == path)
        {
            if !toggle {
                self.paths.clear();
            }
            self.paths
                .extend(order[a.min(b)..=a.max(b)].iter().cloned());
            self.range_end = Some(Endpoint::new(path.to_owned()));
            return;
        }
        if toggle {
            if !self.paths.remove(path) {
                self.paths.insert(path.to_owned());
            }
        } else {
            self.paths.clear();
            self.paths.insert(path.to_owned());
        }
        self.anchor = Some(path.to_owned());
        self.range_end = None;
    }
    pub(super) fn extend_range<'a>(
        &mut self,
        ctx: &egui::Context,
        len: usize,
        row_starts: &[usize],
        path_at: impl Fn(usize) -> &'a PathBuf,
    ) -> Option<usize> {
        let anchor = self.anchor.as_ref()?;
        let current = self.range_end.as_ref();
        let positions = self.gallery_range;
        let target =
            crate::thumbnail_range::target(ctx, len, row_starts, anchor, current, |path| {
                positions
                    .map(|(_, end)| end)
                    .or_else(|| (0..len).find(|&i| path_at(i) == path))
            })?;
        let end = target.item;
        if current.map_or(anchor, |e| &e.item) == path_at(end) {
            // Hitting an edge must leave a non-contiguous selection intact.
            return Some(end);
        }
        let start = if let Some((start, previous)) = positions {
            // Only touch the changed span, including when crossing the anchor.
            let old = start.min(previous)..=start.max(previous);
            let new = start.min(end)..=start.max(end);
            for i in previous.min(end)..=previous.max(end) {
                if !new.contains(&i) {
                    self.paths.remove(path_at(i));
                } else if !old.contains(&i) {
                    self.paths.insert(path_at(i).clone());
                }
            }
            start
        } else {
            let start = (0..len).find(|&i| path_at(i) == anchor)?;
            self.paths.clear();
            self.paths
                .extend((start.min(end)..=start.max(end)).map(|i| path_at(i).clone()));
            start
        };
        self.gallery_range = (!row_starts.is_empty()).then_some((start, end));
        self.range_end = Some(target.map(|i| path_at(i).clone()));
        Some(end)
    }
    pub fn context(&mut self, path: &Path) {
        if !self.paths.contains(path) {
            self.click(path, &[], false, false);
        }
    }
    pub fn retain<'a>(&mut self, order: impl IntoIterator<Item = &'a PathBuf>) {
        self.gallery_range = None;
        // A filter can touch the whole library. Borrow paths, and keep the
        // usual empty/single-selection cases free of temporary allocations.
        if self.paths.len() <= 1 && self.paths.first() == self.anchor.as_ref() {
            if let Some(selected) = self.paths.first()
                && !order.into_iter().any(|p| p == selected)
            {
                self.clear();
            }
            return;
        }
        let visible: std::collections::HashSet<_> = order.into_iter().collect();
        self.paths.retain(|p| visible.contains(p));
        if self.anchor.as_ref().is_some_and(|p| !visible.contains(p)) {
            self.anchor = None;
        }
        if self.anchor.is_none()
            || self
                .range_end
                .as_ref()
                .is_some_and(|end| !visible.contains(&end.item))
        {
            self.range_end = None;
        }
    }
    pub fn clear(&mut self) {
        self.paths.clear();
        self.anchor = None;
        self.range_end = None;
        self.gallery_range = None;
    }
    pub fn select_all<'a>(&mut self, order: impl IntoIterator<Item = &'a PathBuf>) {
        self.gallery_range = None;
        let mut first = None;
        let mut last = None;
        self.paths = order
            .into_iter()
            .map(|path| {
                first.get_or_insert(path);
                last = Some(path);
                path.clone()
            })
            .collect();
        self.anchor = first.cloned();
        self.range_end = last.cloned().map(Endpoint::new);
    }
    pub fn set_group(&mut self, paths: impl IntoIterator<Item = PathBuf>, selected: bool) {
        self.gallery_range = None;
        self.range_end = None;
        let mut first = None;
        for path in paths {
            first.get_or_insert_with(|| path.clone());
            if selected {
                self.paths.insert(path);
            } else {
                self.paths.remove(&path);
            }
        }
        if selected {
            self.anchor = first;
        } else if self
            .anchor
            .as_ref()
            .is_some_and(|path| !self.paths.contains(path))
        {
            self.anchor = self.paths.first().cloned();
        }
    }
    pub fn single(&self) -> Option<&PathBuf> {
        (self.paths.len() == 1)
            .then(|| self.paths.first())
            .flatten()
    }

    pub(super) fn preview_path(&self) -> Option<&PathBuf> {
        self.anchor
            .as_ref()
            .filter(|path| self.paths.contains(*path))
            .or_else(|| self.paths.first())
    }
    pub fn list(&self) -> Vec<PathBuf> {
        self.paths.iter().cloned().collect()
    }
    pub fn keyboard<'a>(
        &mut self,
        ui: &egui::Ui,
        order: impl IntoIterator<Item = &'a PathBuf>,
    ) -> Option<Vec<PathBuf>> {
        let focus = self.focus?;
        if !ui.is_enabled() || egui::Popup::is_any_open(ui.ctx()) {
            return None;
        }
        if !self.paths.is_empty() && crate::thumbnail_range::clear_requested(ui, focus) {
            self.clear();
            return None;
        }
        if !ui.memory(|m| m.has_focus(focus)) {
            return None;
        }
        ui.input_mut(|i| {
            // Recents runs before the canvas. Leave Cmd/Ctrl+Shift+A for annotations.
            let mut select_all = false;
            i.events.retain(|event| {
                let matched = matches!(event, egui::Event::Key {
                    key: egui::Key::A, pressed: true, modifiers, ..
                } if modifiers.matches_exact(egui::Modifiers::COMMAND)
                    || modifiers.matches_exact(egui::Modifiers::CTRL));
                select_all |= matched;
                !matched
            });
            if select_all {
                self.select_all(order);
            }
            if (i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace))
                && !self.paths.is_empty()
            {
                return Some(self.list());
            }
            None
        })
    }
}

/// The anchor is in gallery-content coordinates, so it stays fixed while scrolling.
pub(super) struct Marquee {
    start: egui::Pos2,
    before: FileSelection,
    toggle: bool,
    additive: bool,
    layout: (usize, egui::Vec2, egui::Vec2),
}

pub(super) struct GalleryLayout<'a> {
    pub origin: egui::Pos2,
    pub viewport: egui::Rect,
    pub columns: usize,
    pub card: egui::Vec2,
    pub gap: egui::Vec2,
    pub cards: &'a [egui::Rect],
    pub day_checkboxes: &'a [egui::Rect],
}
impl super::LibraryPanel {
    pub(super) fn cancel_marquee(&mut self) {
        if let Some(drag) = self.marquee.take() {
            self.selection = drag.before;
        }
    }

    pub(super) fn marquee_selection(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        layout: &GalleryLayout<'_>,
    ) -> Option<egui::Rect> {
        let (down, released, pointer, focused) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.button_released(egui::PointerButton::Primary),
                i.pointer.interact_pos(),
                i.focused,
            )
        });
        if self.marquee.is_some()
            && (!ui.is_enabled()
                || !focused
                || (!down && !released)
                || self
                    .marquee
                    .as_ref()
                    .is_some_and(|d| d.layout != (layout.columns, layout.card, layout.gap))
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)))
        {
            self.cancel_marquee();
            return None;
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && ui.is_enabled()
            && focused
            && !egui::Popup::is_any_open(ui.ctx())
            && let Some(start) = ui.input(|i| i.pointer.press_origin())
            && layout.viewport.contains(start)
        {
            let local = start - layout.origin.to_vec2();
            // Checkboxes and stars remain separate actions, even if a press slips.
            let on_control = (0..self.filtered.len()).any(|index| {
                egui::Rect::from_min_size(
                    layout.cards[index].right_top() + egui::vec2(-26., 4.),
                    egui::Vec2::splat(22.),
                )
                .contains(local)
                    || egui::Rect::from_min_size(
                        layout.cards[index].min + egui::Vec2::splat(4.),
                        egui::Vec2::splat(22.),
                    )
                    .contains(local)
            });
            let on_control = on_control
                || layout
                    .day_checkboxes
                    .iter()
                    .any(|rect| rect.contains(local));
            if !on_control {
                let modifiers = ui.input(|i| i.modifiers);
                self.marquee = Some(Marquee {
                    start: local,
                    before: self.selection.clone(),
                    toggle: modifiers.command || modifiers.ctrl,
                    additive: modifiers.shift,
                    layout: (layout.columns, layout.card, layout.gap),
                });
                response.request_focus();
                self.selection.focus = Some(response.id);
            }
        }
        if let Some(drag) = &self.marquee {
            let pointer = pointer?;
            let end = layout.viewport.clamp(pointer) - layout.origin.to_vec2();
            let region = egui::Rect::from_two_pos(drag.start, end);
            let hits: BTreeSet<_> = self
                .filtered
                .iter()
                .enumerate()
                .filter(|(index, _)| region.intersects(layout.cards[*index]))
                .map(|(_, &index)| self.entries[index].path.clone())
                .collect();
            self.selection.paths = if drag.toggle {
                drag.before
                    .paths
                    .symmetric_difference(&hits)
                    .cloned()
                    .collect()
            } else if drag.additive {
                drag.before.paths.union(&hits).cloned().collect()
            } else {
                hits
            };
            self.selection.gallery_range = None;
            self.selection.range_end = None;
            self.selection.anchor = self
                .filtered
                .iter()
                .map(|&index| &self.entries[index].path)
                .find(|path| self.selection.paths.contains(*path))
                .cloned();
            if down && pointer.x >= layout.viewport.left() && pointer.x <= layout.viewport.right() {
                let edge = 28.;
                let speed = if pointer.y < layout.viewport.top() + edge {
                    ((layout.viewport.top() + edge - pointer.y) / edge).clamp(0., 1.) * 620.
                } else if pointer.y > layout.viewport.bottom() - edge {
                    -((pointer.y - layout.viewport.bottom() + edge) / edge).clamp(0., 1.) * 620.
                } else {
                    0.
                };
                if speed != 0. {
                    let dt = ui.input(|i| i.stable_dt).min(0.05);
                    ui.scroll_with_delta_animation(
                        egui::vec2(0., speed * dt),
                        egui::style::ScrollAnimation::none(),
                    );
                    ui.ctx().request_repaint();
                }
            }
            Some(
                region
                    .translate(layout.origin.to_vec2())
                    .intersect(layout.viewport),
            )
        } else {
            if response.clicked() {
                if !ui.input(|i| i.modifiers.shift || i.modifiers.command || i.modifiers.ctrl) {
                    self.selection.clear();
                }
                self.selection.focus = Some(response.id);
                response.request_focus();
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_range_keys_only_visit_changed_paths_until_the_order_changes() {
        let ctx = egui::Context::default();
        let order: Vec<_> = (0..50_000).map(|i| PathBuf::from(i.to_string())).collect();
        let starts: Vec<_> = (0..order.len()).step_by(5).collect();
        let mut selection = FileSelection::default();
        selection.click(&order[49_980], &order, false, false);
        let step = |selection: &mut FileSelection, key| {
            let reads = std::cell::Cell::new(0);
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed: true,
                        repeat: true,
                        modifiers: egui::Modifiers::SHIFT,
                    }],
                    ..Default::default()
                },
                |ctx| {
                    selection.extend_range(ctx, order.len(), &starts, |i| {
                        reads.set(reads.get() + 1);
                        &order[i]
                    });
                },
            );
            reads.get()
        };
        use egui::Key::*;
        step(&mut selection, ArrowDown);
        assert_eq!(selection.paths.len(), 6);
        for key in [ArrowLeft, ArrowUp, ArrowUp, ArrowRight] {
            assert!(step(&mut selection, key) <= 10);
        }
        assert_eq!(
            selection.paths,
            order[49_975..=49_980].iter().cloned().collect()
        );
        selection.retain(order.iter());
        assert!(selection.gallery_range.is_none());
        step(&mut selection, ArrowDown);
        assert_eq!(selection.single(), Some(&order[49_980]));
    }

    #[test]
    fn focused_thumbnails_leave_shift_select_all_for_the_canvas() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        let order = ["one", "two"].map(PathBuf::from);
        let mut selection = FileSelection::default();
        for shift in [true, false] {
            let input = egui::RawInput {
                events: vec![Event::Key {
                    key: Key::A,
                    physical_key: Some(Key::A),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers {
                        shift,
                        ..Modifiers::COMMAND
                    },
                }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let thumbnail = ui.button("Thumbnail");
                    thumbnail.request_focus();
                    selection.focus = Some(thumbnail.id);
                    selection.keyboard(ui, &order);
                    assert_eq!(ui.input(|i| i.key_pressed(Key::A)), shift);
                });
            });
            if shift {
                assert!(selection.paths.is_empty());
            } else {
                assert_eq!(selection.list(), order);
            }
        }
    }

    #[test]
    fn empty_and_single_selection_filter_without_allocating_an_order_copy() {
        let order = ["a", "b", "c"].map(PathBuf::from);
        let mut s = FileSelection::default();
        s.retain(
            order
                .iter()
                .inspect(|_| panic!("empty selection walked the index")),
        );
        s.click(&order[1], &order, false, false);
        s.retain(order.iter().inspect(|path| assert_ne!(**path, order[2])));
        assert_eq!(s.single(), Some(&order[1]));
        s.retain(&order[..1]);
        assert!(s.paths.is_empty());
        assert!(s.anchor.is_none());

        // Toggling an item off leaves an independent range anchor.
        s.click(&order[0], &order, false, false);
        s.click(&order[1], &order, true, false);
        s.click(&order[1], &order, true, false);
        s.retain(&order[..1]);
        assert_eq!(s.single(), Some(&order[0]));
        assert!(s.anchor.is_none());
    }

    #[test]
    fn toggles_ranges_and_context_keep_the_intended_batch() {
        let order: Vec<PathBuf> = ["a", "b", "c", "d"].map(PathBuf::from).into();
        let mut s = FileSelection::default();
        s.click(&order[0], &order, false, false);
        s.click(&order[2], &order, true, false);
        assert_eq!(s.list(), vec![order[0].clone(), order[2].clone()]);
        s.context(&order[0]);
        assert_eq!(s.paths.len(), 2);
        s.click(&order[2], &order, true, false);
        assert_eq!(s.list(), vec![order[0].clone()]);
        s.click(&order[0], &order, false, false);
        s.click(&order[3], &order, false, true);
        assert_eq!(s.list(), order);
        s.retain(&order[1..3]);
        assert_eq!(s.list(), order[1..3]);
        s.context(&order[3]);
        assert_eq!(s.single(), Some(&order[3]));
    }
}
