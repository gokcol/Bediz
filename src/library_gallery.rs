//! Virtual layout for dated gallery rows, keyboard ranges and marquee hit testing.
use super::*;
use crate::gallery_date::{Block, DayLayout};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Geometry {
    pub columns: usize,
    pub card: Vec2,
    pub gap: Vec2,
    pub dates: Option<DayLayout>,
}

pub(super) struct Day {
    pub date: NaiveDate,
    pub range: Range<usize>,
    pub block: Block,
}

pub(super) struct Row {
    pub rect: Rect,
    pub range: Range<usize>,
}
pub(super) struct Gallery {
    pub rows: Vec<Row>,
    pub days: Vec<Day>,
    pub row_starts: Vec<usize>,
    // Positions in the filtered order. Hidden items keep their original
    // indices for day selection, but never participate in a Shift range.
    pub expanded: Vec<usize>,
    pub cards: Vec<Rect>,
    pub height: f32,
    pub anchor: Option<(usize, f32)>,
}

impl Gallery {
    pub fn new(
        entries: &[LibraryEntry],
        order: &[usize],
        geometry: Geometry,
        closed: &HashSet<NaiveDate>,
    ) -> Self {
        let Geometry {
            columns,
            card,
            gap,
            dates,
        } = geometry;
        let mut gallery = Self {
            rows: Vec::new(),
            days: Vec::new(),
            row_starts: Vec::new(),
            expanded: Vec::with_capacity(order.len()),
            cards: vec![Rect::NOTHING; order.len()],
            height: 0.,
            anchor: None,
        };
        let width = columns as f32 * card.x + (columns - 1) as f32 * gap.x;
        let mut first = 0;
        while first < order.len() {
            let date = entries[order[first]].date;
            let end = if dates.is_none() {
                order.len()
            } else {
                first
                    + order[first..]
                        .iter()
                        .take_while(|&&i| entries[i].date == date)
                        .count()
            };
            let rows = (end - first).div_ceil(columns);
            let body = rows as f32 * (card.y + gap.y) - gap.y;
            let mut origin = Pos2::ZERO;
            if let Some(layout) = dates {
                let collapsed = closed.contains(&date);
                let block = layout.block(gallery.height, body, collapsed);
                origin = block.grid.min;
                gallery.height = block.frame.bottom() + 12.;
                gallery.days.push(Day {
                    date,
                    range: first..end,
                    block,
                });
                if collapsed {
                    first = end;
                    continue;
                }
            } else {
                gallery.height = body;
            }
            for start in (first..end).step_by(columns) {
                gallery.row_starts.push(gallery.expanded.len());
                let stop = (start + columns).min(end);
                gallery.expanded.extend(start..stop);
                for (column, slot) in gallery.cards[start..stop].iter_mut().enumerate() {
                    *slot = Rect::from_min_size(
                        origin + egui::vec2(column as f32 * (card.x + gap.x), 0.),
                        card,
                    );
                }
                gallery.rows.push(Row {
                    rect: Rect::from_min_size(origin, egui::vec2(width, card.y)),
                    range: start..stop,
                });
                origin.y += card.y + gap.y;
            }
            first = end;
        }
        if let Some(last) = gallery.days.last() {
            gallery.height = last.block.frame.bottom();
        }
        gallery
    }

    pub fn visible_days(&self, rect: Rect) -> impl Iterator<Item = &Day> {
        let first = self
            .days
            .partition_point(|day| day.block.frame.bottom() < rect.top());
        self.days[first..]
            .iter()
            .take_while(move |day| day.block.frame.top() <= rect.bottom())
    }

    pub fn visible_rows(&self, rect: Rect) -> impl Iterator<Item = &Row> {
        let first = self
            .rows
            .partition_point(|row| row.rect.bottom() < rect.top());
        self.rows[first..]
            .iter()
            .take_while(move |row| row.rect.top() <= rect.bottom())
    }

    // Keep one capture in view for the entire drag, including changes to
    // the number of columns. A fresh anchor per tick would drift left.
    pub fn remember_anchor(&mut self, viewport: Rect) {
        if viewport.top() <= 0.5 {
            self.anchor = None;
        } else if self
            .anchor
            .is_none_or(|(i, y)| (self.cards[i].top() - viewport.top() - y).abs() > 1.)
        {
            let anchor = self
                .visible_rows(viewport)
                .next()
                .map(|row| (row.range.start, row.rect.top() - viewport.top()));
            self.anchor = anchor;
        }
    }
}
