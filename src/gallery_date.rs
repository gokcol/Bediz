//! Day geometry and controls shared by the Library and album galleries.
use crate::{appearance, library::DayStyle, tooltip::TooltipExt as _};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, Ui, Vec2, pos2, vec2};

pub(crate) fn item_count(count: usize) -> String {
    format!("{count} item{}", if count == 1 { "" } else { "s" })
}

fn day_title(date: NaiveDate, today: NaiveDate) -> String {
    match today.signed_duration_since(date).num_days() {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => date.format("%A").to_string(),
    }
}

const RAIL_HEIGHT: f32 = 104.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DayLayout {
    style: DayStyle,
    width: f32,
    timeline: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Block {
    pub frame: Rect,
    pub grid: Rect,
    style: DayStyle,
    collapsed: bool,
    timeline: bool,
}

impl DayLayout {
    pub fn new(style: DayStyle, width: f32) -> Self {
        Self {
            style,
            width,
            timeline: false,
        }
    }

    pub fn timeline(width: f32) -> Self {
        Self {
            style: DayStyle::Rail,
            width,
            timeline: true,
        }
    }

    pub fn grid_width(self) -> f32 {
        self.block(0., 0., false).grid.width()
    }

    /// All measurements are in gallery coordinates. The rail has a minimum
    /// height so a single row of miniature tiles never overlaps the next day.
    pub fn block(self, y: f32, body: f32, collapsed: bool) -> Block {
        let width = self.width;
        let (left, top, right, bottom) = match self.style {
            DayStyle::Framed => (10., 49., 10., 10.),
            DayStyle::Bands => (4., 41., 4., 1.),
            DayStyle::Rail => (if width >= 430. { 126. } else { 102. }, 0., 0., 9.),
        };
        let height = if collapsed {
            if self.style == DayStyle::Framed {
                40.
            } else {
                34.
            }
        } else if self.style == DayStyle::Rail {
            body.max(RAIL_HEIGHT) + bottom
        } else {
            top + body + bottom
        };
        Block {
            style: self.style,
            timeline: self.timeline,
            frame: Rect::from_min_size(pos2(0., y), vec2(width, height)),
            grid: Rect::from_min_size(
                pos2(left, y + top),
                vec2(
                    (width - left - right).max(1.),
                    if collapsed { 0. } else { body },
                ),
            ),
            collapsed,
        }
    }
}

pub(crate) struct DayResponse {
    pub toggle: bool,
    pub selection: Option<egui::Response>,
}

impl Block {
    fn rail(self) -> bool {
        self.style == DayStyle::Rail && !self.collapsed
    }

    pub fn header(self, scroll_top: f32) -> Rect {
        if self.rail() {
            let y = scroll_top
                .min(self.frame.bottom() - RAIL_HEIGHT - 9.)
                .max(self.frame.top());
            Rect::from_min_size(
                pos2(self.frame.left(), y),
                vec2(self.grid.left() - self.frame.left() - 10., RAIL_HEIGHT),
            )
        } else {
            let height = if self.style == DayStyle::Framed {
                40.
            } else {
                34.
            };
            Rect::from_min_size(self.frame.min, vec2(self.frame.width(), height))
        }
    }

    pub fn checkbox(self, scroll_top: f32) -> Rect {
        let rect = self.header(scroll_top);
        let center = if self.rail() {
            rect.right_top() + vec2(-13., 15.)
        } else {
            rect.left_center()
                + vec2(
                    if self.style == DayStyle::Framed {
                        22.
                    } else {
                        18.
                    },
                    0.,
                )
        };
        Rect::from_center_size(center, Vec2::splat(26.))
    }

    pub fn show(
        self,
        ui: &mut Ui,
        viewport: Rect,
        date: NaiveDate,
        today: NaiveDate,
        count: usize,
        selected: usize,
    ) -> DayResponse {
        let origin = ui.max_rect().min.to_vec2();
        let frame = self.frame.translate(origin);
        let rect = self.header(viewport.top()).translate(origin);
        let check = self.checkbox(viewport.top()).translate(origin);
        let p = appearance::palette(ui.ctx());
        let painter = ui.painter().clone();
        let stroke = Stroke::new(
            1_f32,
            if selected > 0 {
                p.highlight()
            } else {
                p.border
            },
        );
        match self.style {
            DayStyle::Framed => {
                painter.rect_filled(frame, 11, p.surface);
                let radius = if self.collapsed { 11 } else { 0 };
                painter.rect_filled(
                    rect,
                    egui::CornerRadius {
                        nw: 11,
                        ne: 11,
                        sw: radius,
                        se: radius,
                    },
                    p.cream.gamma_multiply(0.42),
                );
                if !self.collapsed {
                    painter.hline(frame.x_range(), rect.bottom(), Stroke::new(1_f32, p.border));
                }
                painter.rect_stroke(frame, 11, stroke, egui::StrokeKind::Inside);
            }
            DayStyle::Bands => {
                painter.rect_filled(rect, 6, p.cream);
                painter.rect_filled(
                    Rect::from_min_size(rect.min, vec2(3., rect.height())),
                    2,
                    p.highlight(),
                );
            }
            DayStyle::Rail => {
                painter.hline(
                    frame.x_range(),
                    frame.bottom() - 1.,
                    Stroke::new(1_f32, p.border),
                );
                if self.timeline {
                    let x = frame.left() + 5.;
                    painter.vline(x, frame.y_range(), Stroke::new(2_f32, p.border));
                    painter.circle_filled(pos2(x, rect.top() + 15.), 4., p.highlight());
                } else {
                    painter.rect_filled(
                        Rect::from_min_size(rect.min, vec2(3., rect.height() - 2.)),
                        2,
                        p.highlight(),
                    );
                }
            }
        }
        if !rect.intersects(ui.clip_rect()) {
            return DayResponse {
                toggle: false,
                selection: None,
            };
        }
        // Do not advance the parent cursor: the grid is placed independently.
        let mut row = ui.new_child(egui::UiBuilder::new().id_salt(("day", date)).max_rect(rect));
        row.spacing_mut().interact_size.y = 24.;
        row.spacing_mut().button_padding = vec2(2., 2.);
        let mut checked = selected == count;
        let partial = selected > 0 && !checked;
        appearance::style_checkbox(&mut row, selected > 0);
        let checkbox = row.place(
            check,
            egui::Checkbox::without_text(&mut checked).indeterminate(partial),
        );
        checkbox.widget_info(|| {
            let label = format!("Select projects for {}", date.format("%Y-%m-%d"));
            if partial {
                egui::WidgetInfo::labeled(egui::WidgetType::Checkbox, ui.is_enabled(), label)
            } else {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Checkbox,
                    ui.is_enabled(),
                    checked,
                    label,
                )
            }
        });
        let checkbox = checkbox.hover_hint(if selected == count {
            "Deselect all matching items for this day"
        } else {
            "Select all matching items for this day"
        });
        let mut hit = rect;
        if self.rail() {
            hit.max.x = check.left();
        } else {
            hit.min.x = check.right();
        }
        let button = row
            .interact(hit, row.id().with("collapse"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        button.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                format!(
                    "{} {}",
                    if self.collapsed { "Expand" } else { "Collapse" },
                    date.format("%Y-%m-%d")
                ),
            )
        });
        let accent = p.highlight();
        let hot = button.hovered() || button.has_focus();
        let title_ink = if hot || today == date { accent } else { p.ink };
        let title = day_title(date, today);
        let label = match selected {
            0 => item_count(count),
            n if n == count => format!("{n} selected"),
            n => format!("{n} of {count} selected"),
        };
        let chevron = if self.rail() {
            let start = rect.min + vec2(if self.timeline { 14. } else { 10. }, 0.);
            painter.text(
                start + vec2(0., 14.),
                Align2::LEFT_CENTER,
                date.day(),
                appearance::heading(ui.ctx(), 25.),
                accent,
            );
            painter.text(
                start + vec2(0., 40.),
                Align2::LEFT_CENTER,
                title,
                appearance::heading(ui.ctx(), 13.),
                title_ink,
            );
            painter.text(
                start + vec2(0., 59.),
                Align2::LEFT_CENTER,
                date.format("%b %Y"),
                FontId::proportional(11.5),
                p.muted,
            );
            badge(
                ui,
                Rect::from_min_max(start + vec2(0., 70.), rect.max - vec2(0., 10.)),
                &label,
                selected,
                count,
                true,
                true,
            );
            rect.left_top() + vec2(54., 15.)
        } else {
            let band = self.style == DayStyle::Bands;
            let mut x = check.right() + 4.;
            let cy = rect.center().y;
            let chevron = if band {
                pos2(x + 8., cy)
            } else {
                rect.right_center() - vec2(19., 0.)
            };
            if band {
                x += 24.;
            } else if rect.width() >= 260. {
                let symbol = pos2(x + 13., cy);
                if self.style == DayStyle::Framed {
                    painter.rect_filled(
                        Rect::from_center_size(symbol, Vec2::splat(25.)),
                        7,
                        p.accent,
                    );
                    painter.text(
                        symbol,
                        Align2::CENTER_CENTER,
                        date.day(),
                        appearance::heading(ui.ctx(), 14.),
                        Color32::WHITE,
                    );
                } else {
                    painter.text(
                        symbol,
                        Align2::CENTER_CENTER,
                        date.day(),
                        appearance::heading(ui.ctx(), 18.),
                        accent,
                    );
                }
                x += 35.;
            }
            let end = rect.right() - if band { 9. } else { 35. };
            let wide = end - x >= 322.;
            let relative = date == today || Some(date) == today.pred_opt();
            let formatted = date
                .format(if wide && relative {
                    "%a, %b %-d, %Y"
                } else {
                    "%b %-d, %Y"
                })
                .to_string();
            if wide {
                painter.text(
                    pos2(x, cy),
                    Align2::LEFT_CENTER,
                    title,
                    appearance::heading(ui.ctx(), 14.),
                    title_ink,
                );
                x += 94.;
                if band {
                    painter.vline(x, cy - 8. ..=cy + 8., Stroke::new(1_f32, p.border));
                    x += 12.;
                }
            }
            let text = painter.layout_no_wrap(
                formatted,
                FontId::proportional(12.5),
                if wide { p.muted } else { p.ink },
            );
            let width = text.size().x;
            painter.galley(pos2(x, cy - text.size().y * 0.5), text, p.ink);
            badge(
                ui,
                Rect::from_min_max(pos2(x + width + 6., rect.top()), pos2(end, rect.bottom())),
                &label,
                selected,
                count,
                false,
                !band,
            );
            chevron
        };
        let v = if self.collapsed {
            vec2(0., -4.)
        } else {
            vec2(4., 0.)
        };
        let tip = v.rot90() * -0.48;
        let stroke = Stroke::new(1.65_f32, if hot { accent } else { p.muted });
        for sign in [-1., 1.] {
            painter.line_segment([chevron + v * sign - tip, chevron + tip], stroke);
        }
        DayResponse {
            toggle: button.clicked(),
            selection: checkbox.changed().then_some(checkbox),
        }
    }
}

fn badge(
    ui: &Ui,
    area: Rect,
    label: &str,
    selected: usize,
    count: usize,
    left: bool,
    filled: bool,
) {
    let p = appearance::palette(ui.ctx());
    let painter = ui.painter();
    let font = appearance::heading(ui.ctx(), 11.5);
    let mut text = painter.layout_no_wrap(label.to_owned(), font.clone(), p.highlight());
    if text.size().x + 14. > area.width() {
        let short = if selected > 0 {
            format!("{selected}/{count}")
        } else {
            count.to_string()
        };
        text = painter.layout_no_wrap(short, font, p.highlight());
    }
    let width = text.size().x + 14.;
    if width > area.width() {
        return;
    }
    let x = if left {
        area.left()
    } else {
        area.right() - width
    };
    let rect = Rect::from_min_size(pos2(x, area.center().y - 10.5), vec2(width, 21.));
    if filled {
        painter.rect_filled(rect, 11, p.cream);
    }
    painter.galley(rect.center() - text.size() * 0.5, text, p.highlight());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_blocks_keep_headers_cards_and_controls_separate() {
        for style in DayStyle::ALL {
            for width in [275., 350., 640., 1240.] {
                let layout = DayLayout::new(style, width);
                for height in [36., 128., 3200.] {
                    let block = layout.block(45., height, false);
                    assert!(block.frame.contains_rect(block.grid));
                    for top in [0., 600., block.frame.bottom() - 1.] {
                        let header = block.header(top);
                        assert!(block.frame.contains_rect(header));
                        assert!(header.contains_rect(block.checkbox(top)));
                        assert!(!block.grid.intersects(header));
                    }
                    let folded = layout.block(45., height, true);
                    assert!(!folded.grid.is_positive());
                    assert!(folded.frame.height() <= 40.);
                }
            }
        }
    }

    #[test]
    fn preferences_load_legacy_sizes_and_save_continuous_widths() {
        use crate::library::{BrowserPreferences, TileSize};
        for (old, width) in [("Small", 148), ("Medium", 200), ("Large", 270)] {
            let json = format!(r#"{{"tile_size":"{old}"}}"#);
            let mut prefs: BrowserPreferences = serde_json::from_str(&json).unwrap();
            assert_eq!(prefs.day_style, DayStyle::Framed);
            assert_eq!(prefs.tile_size.width(), width);
            for style in DayStyle::ALL {
                prefs.day_style = style;
                prefs.tile_size = TileSize::from_width(173);
                let saved = serde_json::to_string(&prefs).unwrap();
                assert_eq!(
                    serde_json::from_str::<BrowserPreferences>(&saved).unwrap(),
                    prefs
                );
            }
        }
        assert_eq!(TileSize::Width(0).width(), 56);
        assert_eq!(TileSize::Width(u16::MAX).width(), 288);
    }

    #[test]
    fn relative_titles_follow_calendar_days_across_new_year() {
        let today = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        assert_eq!(day_title(today, today), "Today");
        assert_eq!(day_title(today.pred_opt().unwrap(), today), "Yesterday");
        assert_eq!(
            day_title(NaiveDate::from_ymd_opt(2026, 12, 27).unwrap(), today),
            "Sunday"
        );
        assert_eq!(day_title(today.succ_opt().unwrap(), today), "Saturday");
    }
}
