//! Shared virtual layout for dated gallery rows and marquee hit testing.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum DatePlacement {
    Header,
    Lane(f32),
    Hidden,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Geometry {
    pub columns: usize,
    pub card: Vec2,
    pub gap: Vec2,
    pub dates: DatePlacement,
}

pub(super) enum RowContent {
    Date(NaiveDate, std::ops::Range<usize>),
    Projects(std::ops::Range<usize>),
}
pub(super) struct Row {
    pub rect: Rect,
    pub content: RowContent,
}
pub(super) struct Gallery {
    pub rows: Vec<Row>,
    pub row_starts: Vec<usize>,
    pub cards: Vec<Rect>,
    pub day_checkboxes: Vec<Rect>,
    pub height: f32,
}
impl Gallery {
    pub fn new(entries: &[LibraryEntry], order: &[usize], geometry: Geometry) -> Self {
        let Geometry {
            columns,
            card,
            gap,
            dates,
        } = geometry;
        let mut gallery = Self {
            rows: Vec::new(),
            row_starts: Vec::new(),
            cards: vec![Rect::NOTHING; order.len()],
            day_checkboxes: Vec::new(),
            height: 0.,
        };
        let width = columns as f32 * card.x + (columns - 1) as f32 * gap.x;
        let gutter = match dates {
            DatePlacement::Lane(width) => width + gap.x,
            _ => 0.,
        };
        let mut first = 0;
        while first < order.len() {
            let date = entries[order[first]].date;
            let end = if dates == DatePlacement::Hidden {
                order.len()
            } else {
                first
                    + order[first..]
                        .iter()
                        .take_while(|&&i| entries[i].date == date)
                        .count()
            };
            if dates != DatePlacement::Hidden {
                let origin = egui::pos2(0., gallery.height);
                let date_card = match dates {
                    DatePlacement::Lane(width) => egui::vec2(width, 57.),
                    _ => egui::vec2(width, 30.),
                };
                gallery.rows.push(Row {
                    rect: Rect::from_min_size(origin, date_card),
                    content: RowContent::Date(date, first..end),
                });
                gallery
                    .day_checkboxes
                    .push(Rect::from_min_size(origin, egui::vec2(28., 30.)));
                if dates == DatePlacement::Header {
                    gallery.height += 30. + gap.y;
                }
            }
            for start in (first..end).step_by(columns) {
                gallery.row_starts.push(start);
                let stop = (start + columns).min(end);
                for index in start..stop {
                    gallery.cards[index] = Rect::from_min_size(
                        egui::pos2(
                            gutter + (index - start) as f32 * (card.x + gap.x),
                            gallery.height,
                        ),
                        card,
                    );
                }
                gallery.rows.push(Row {
                    rect: Rect::from_min_size(
                        egui::pos2(gutter, gallery.height),
                        egui::vec2(width, card.y),
                    ),
                    content: RowContent::Projects(start..stop),
                });
                gallery.height += card.y + gap.y;
            }
            gallery.height += 6.;
            first = end;
        }
        gallery.height = (gallery.height - 6. - gap.y).max(0.);
        gallery
    }

    pub(super) fn visible_rows(&self, rect: Rect) -> impl Iterator<Item = (usize, &Row)> {
        let first = self
            .rows
            .partition_point(|row| row.rect.bottom() < rect.top());
        self.rows
            .iter()
            .enumerate()
            .skip(first)
            .take_while(move |(_, row)| row.rect.top() <= rect.bottom())
    }
}
