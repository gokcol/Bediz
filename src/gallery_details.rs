//! Shared captions and hover cards for Library and Albums.
use crate::{
    appearance::{self, Icon, TileTone},
    library::EntryKind,
};
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Vec2, layers::PaintList, pos2, vec2,
};
use std::sync::Arc;

pub(crate) fn time_from_stem(stem: &str) -> Option<String> {
    // A collision while saving or restoring a capture adds " (1)", " (2)", etc.
    let stem = stem
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once(" ("))
        .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map_or(stem, |(base, _)| base);
    let (time, suffix) = stem.split_once('-')?;
    if time.len() != 6
        || suffix.len() != 9
        || !time
            .bytes()
            .chain(suffix.bytes())
            .all(|v| v.is_ascii_digit())
        || &time[..2] > "23"
        || &time[2..4] > "59"
        || &time[4..] > "59"
    {
        return None;
    }
    Some(format!("{}:{}:{}", &time[..2], &time[2..4], &time[4..]))
}

pub(crate) fn size_text(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024. * 1024.))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.)
    } else {
        format!("{bytes} B")
    }
}

pub(crate) fn clipped_label(
    ui: &egui::Ui,
    position: Pos2,
    width: f32,
    text: &str,
    size: f32,
    color: Color32,
) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        FontId::proportional(size),
        color,
    );
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(position, galley, color);
}

#[derive(Clone, Copy)]
pub(crate) struct ImageSize {
    pub pixels: Option<[u32; 2]>,
    pub bytes: Option<u64>,
}

impl ImageSize {
    pub fn dimensions(self) -> Option<String> {
        self.pixels.map(|[w, h]| format!("{w} × {h} px"))
    }

    /// Prefer the dimensions when space is tight. Full values are available on hover.
    pub fn line(self, ui: &egui::Ui, width: f32) -> String {
        let Some([w, h]) = self.pixels else {
            return self.bytes.map(size_text).unwrap_or_default();
        };
        let muted = appearance::palette(ui.ctx()).muted;
        let fits = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), FontId::proportional(11.), muted)
                .size()
                .x
                <= width
        };
        let dimensions = format!("{w} × {h} px");
        if let Some(bytes) = self.bytes {
            let size = size_text(bytes);
            let full = format!("{dimensions} · {size}");
            if fits(&full) {
                return full;
            }
            let short = format!("{w}×{h} · {size}");
            if fits(&short) {
                return short;
            }
        }
        if fits(&dimensions) {
            dimensions
        } else {
            format!("{w}×{h}")
        }
    }
}

pub(crate) fn caption_height(has_title: bool) -> f32 {
    if has_title { 39. } else { 26. }
}

pub(crate) fn paint_caption(ui: &egui::Ui, rect: Rect, title: Option<&str>, size: ImageSize) {
    let palette = appearance::palette(ui.ctx());
    let width = (rect.width() - 18.).max(1.);
    let left = rect.left() + 9.;
    if let Some(title) = title {
        clipped_label(
            ui,
            egui::pos2(left, rect.bottom() - 36.),
            width,
            title,
            13.,
            palette.ink,
        );
    }
    let text = if size.pixels.is_none() && size.bytes.is_none() {
        "Waiting for capture".to_owned()
    } else {
        size.line(ui, width)
    };
    let color = if title.is_some() {
        palette.muted
    } else {
        palette.ink
    };
    clipped_label(
        ui,
        egui::pos2(left, rect.bottom() - 20.),
        width,
        &text,
        11.,
        color,
    );
}

pub(crate) fn original_text(day: Option<chrono::NaiveDate>, time: Option<String>) -> String {
    let date = day.map(|d| d.format("%d %b %Y").to_string());
    match (date, time) {
        (Some(date), Some(time)) => format!("{date} · {time}"),
        (Some(value), None) | (None, Some(value)) => value,
        (None, None) => "Date unknown".into(),
    }
}

pub(crate) fn date_text(value: Option<std::time::SystemTime>) -> String {
    value
        .map(|time| {
            chrono::DateTime::<chrono::Local>::from(time)
                .format("%d %b %Y · %H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|| "Unavailable".into())
}

/// Only the hovered item supplies these values. No thumbnails or textures are retained.
#[derive(PartialEq)]
pub(crate) struct Card {
    pub kind: EntryKind,
    pub title: String,
    pub fields: Option<Fields>,
    pub note: String,
    pub location: Option<String>,
    pub quick_peek: bool,
}

#[derive(PartialEq)]
pub(crate) struct Fields {
    pub dimensions: String,
    pub size: String,
    pub original: (&'static str, String),
    pub modified: Option<std::time::SystemTime>,
}

impl Card {
    pub fn new(kind: EntryKind, title: &str) -> Self {
        Self {
            kind,
            title: title.to_owned(),
            fields: None,
            note: String::new(),
            location: None,
            quick_peek: false,
        }
    }
}

// One template per gallery layer. Reserve two title lines, so long filenames
// don't move the metrics or dates as the pointer moves down a list.
#[derive(PartialEq)]
struct Template {
    width: f32,
    palette: appearance::Palette,
    icons: crate::icon_style::IconStyle,
    kind: EntryKind,
    original_label: Option<&'static str>,
    note: bool,
    location: bool,
    quick_peek: bool,
}

impl Template {
    fn new(ctx: &egui::Context, item: &Card) -> Self {
        Self {
            width: (ctx.content_rect().width() - 16.).clamp(1., 342.),
            palette: appearance::palette(ctx),
            icons: crate::icon_style::current(ctx),
            kind: item.kind,
            original_label: item.fields.as_ref().map(|f| f.original.0),
            note: !item.note.trim().is_empty(),
            location: item.location.is_some(),
            quick_peek: item.quick_peek,
        }
    }

    // Layouts reference a font atlas that egui can rebuild at any time.
    // A fixed label lets us detect a reset even if the scale didn't change.
    fn font_sample(&self, ctx: &egui::Context) -> Arc<egui::Galley> {
        ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                "Size".into(),
                FontId::proportional(11.),
                self.palette.highlight(),
            )
        })
    }

    fn wide(&self) -> bool {
        self.width >= 242.
    }

    fn metrics(&self) -> [Rect; 2] {
        let width = self.width - 26.;
        if self.wide() {
            let left = ((width - 7.) * 0.6).round();
            [
                Rect::from_min_size(pos2(13., 50.), vec2(left, 51.)),
                Rect::from_min_size(pos2(20. + left, 50.), vec2(width - left - 7., 51.)),
            ]
        } else {
            [50., 107.].map(|y| Rect::from_min_size(pos2(13., y), vec2(width, 51.)))
        }
    }

    fn date_y(&self, row: usize) -> f32 {
        if self.wide() {
            119. + 24. * row as f32
        } else {
            175. + 38. * row as f32
        }
    }

    fn note_y(&self) -> f32 {
        if self.original_label.is_none() {
            50.
        } else if self.wide() {
            159.
        } else {
            243.
        }
    }

    fn location_y(&self) -> f32 {
        self.note_y() + if self.note { 50. } else { 0. }
    }

    fn footer_y(&self) -> f32 {
        self.location_y() + if self.location { 48. } else { 0. }
    }

    fn size(&self) -> Vec2 {
        vec2(
            self.width,
            self.footer_y() + if self.quick_peek { 44. } else { 8. },
        )
    }

    fn paint(&self, painter: &egui::Painter) {
        let p = self.palette;
        let bounds = Rect::from_min_size(Pos2::ZERO, self.size());
        painter.add(appearance::floating_shadow(p).as_shape(bounds, 12));
        painter.rect(
            bounds,
            12,
            p.surface,
            (1., p.border),
            egui::StrokeKind::Inside,
        );
        let (glyph, tone) = match self.kind {
            EntryKind::Project => (Icon::Layers, TileTone::Blue),
            EntryKind::Image => (Icon::View, TileTone::Teal),
            EntryKind::Recording => (Icon::Video, TileTone::Clay),
            EntryKind::StepRecording => (Icon::List, TileTone::Violet),
            EntryKind::Album => (Icon::Album, TileTone::Teal),
        };
        appearance::sculpted_icon(painter, pos2(26., 26.), glyph, tone, 26., None);
        let label = |pos, glyph, text: &str, size, color| {
            appearance::icon(painter, pos, glyph, color, 14.);
            painter.text(
                pos + vec2(13., 0.),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(size),
                color,
            );
        };
        if let Some(original) = self.original_label {
            let first = match self.kind {
                EntryKind::StepRecording => (Icon::List, "Step Recorder"),
                EntryKind::Album => (Icon::Album, "Type"),
                _ => (Icon::Resize, "Dimensions"),
            };
            for (rect, (glyph, text)) in self
                .metrics()
                .into_iter()
                .zip([first, (Icon::Save, "Size")])
            {
                painter.rect_filled(rect, 8, p.surface.lerp_to_gamma(p.highlight(), 0.08));
                label(rect.min + vec2(17., 14.), glyph, text, 11., p.highlight());
            }
            let muted = appearance::satin_label_color(painter.ctx(), false);
            label(
                pos2(20., self.date_y(0)),
                Icon::CalendarMonth,
                original,
                12.,
                muted,
            );
            label(
                pos2(20., self.date_y(1)),
                Icon::Pencil,
                "Modified",
                12.,
                muted,
            );
        }
        if self.location {
            appearance::icon(
                painter,
                pos2(20., self.location_y() + 20.),
                Icon::Open,
                p.muted,
                14.,
            );
        }
        if self.quick_peek {
            let y = self.footer_y();
            painter.hline(13. ..=self.width - 13., y, (1., p.border));
            appearance::icon(painter, pos2(20., y + 21.), Icon::Eye, p.highlight(), 14.);
            painter.text(
                pos2(34., y + 21.),
                Align2::LEFT_CENTER,
                "Quick Peek",
                appearance::heading(painter.ctx(), 12.),
                p.ink,
            );
            let key = Rect::from_min_size(pos2(self.width - 64., y + 10.), vec2(51., 22.));
            painter.rect(key, 5, p.paper, (1., p.border), egui::StrokeKind::Inside);
            painter.text(
                key.center(),
                Align2::CENTER_CENTER,
                "Space",
                FontId::proportional(11.),
                p.ink,
            );
            painter.text(
                key.left_center() - vec2(7., 0.),
                Align2::RIGHT_CENTER,
                "Hold",
                FontId::proportional(11.),
                p.muted,
            );
        }
    }

    fn values(&self, painter: &egui::Painter, item: &Card) {
        let p = self.palette;
        let heading = appearance::heading(painter.ctx(), 14.);
        let block = |pos: Pos2, width: f32, text: &str, font, color, rows| {
            let mut job =
                egui::text::LayoutJob::simple(text.to_owned(), font, color, width.max(1.));
            job.wrap.max_rows = rows;
            let galley = painter.layout_job(job);
            painter.galley(pos - vec2(0., galley.size().y / 2.), galley, color);
        };
        block(
            pos2(46., 26.),
            self.width - 59.,
            &item.title,
            heading.clone(),
            appearance::deep_text(painter.ctx()),
            2,
        );
        if let Some(fields) = &item.fields {
            let first = match self.kind {
                EntryKind::StepRecording => "Walkthrough",
                EntryKind::Album => "Capture album",
                _ => &fields.dimensions,
            };
            for (rect, value) in self.metrics().into_iter().zip([first, &fields.size]) {
                block(
                    rect.min + vec2(10., 35.),
                    rect.width() - 20.,
                    value,
                    heading.clone(),
                    p.ink,
                    1,
                );
            }
            for (i, value) in [&fields.original.1, &date_text(fields.modified)]
                .into_iter()
                .enumerate()
            {
                let y = self.date_y(i);
                let (pos, anchor) = if self.wide() {
                    (pos2(self.width - 13., y), Align2::RIGHT_CENTER)
                } else {
                    (pos2(13., y + 17.), Align2::LEFT_CENTER)
                };
                painter.text(pos, anchor, value, FontId::proportional(12.5), p.ink);
            }
        }
        if self.note {
            block(
                pos2(13., self.note_y() + 22.),
                self.width - 26.,
                item.note.trim(),
                FontId::proportional(12.),
                appearance::satin_label_color(painter.ctx(), false),
                3,
            );
        }
        if let Some(path) = &item.location {
            block(
                pos2(34., self.location_y() + 20.),
                self.width - 47.,
                path,
                FontId::proportional(11.5),
                p.muted,
                3,
            );
        }
    }
}

struct Fixed {
    template: Template,
    font: Arc<egui::Galley>,
    paint: PaintList,
}

pub(crate) struct PreparedCard {
    fixed: Arc<Fixed>,
    item: Card,
    values: PaintList,
}

impl PreparedCard {
    pub fn still_valid(&self, ctx: &egui::Context) -> bool {
        let template = &self.fixed.template;
        *template == Template::new(ctx, &self.item)
            && Arc::ptr_eq(&template.font_sample(ctx), &self.fixed.font)
    }

    pub fn prepare(
        ctx: &egui::Context,
        id: egui::Id,
        item: Card,
        previous: Option<&Arc<Self>>,
    ) -> Arc<Self> {
        let template = Template::new(ctx, &item);
        let font = template.font_sample(ctx);
        // Record the two parts separately, in card-local coordinates.
        let scratch = egui::LayerId::new(egui::Order::Tooltip, id.with("layout"));
        let painter = egui::Painter::new(ctx.clone(), scratch, Rect::EVERYTHING);
        let take = || ctx.graphics_mut(|g| std::mem::take(g.entry(scratch)));
        let fixed = if let Some(old) = previous
            && old.fixed.template == template
            && Arc::ptr_eq(&font, &old.fixed.font)
        {
            if old.item == item {
                return old.clone();
            }
            old.fixed.clone()
        } else {
            template.paint(&painter);
            Arc::new(Fixed {
                template,
                font,
                paint: take(),
            })
        };
        fixed.template.values(&painter, &item);
        Arc::new(Self {
            fixed,
            item,
            values: take(),
        })
    }

    pub fn paint(&self, ctx: &egui::Context, id: egui::Id, pointer: Pos2) {
        let size = self.fixed.template.size();
        let screen = ctx.content_rect();
        let bounds = screen.shrink(8.);
        let anchor = Rect::from_pos(pointer);
        let align = egui::RectAlign::find_best_align(
            egui::RectAlign::MENU_ALIGNS.into_iter(),
            bounds,
            anchor,
            12.,
            size,
        )
        .unwrap_or_default();
        let offset = align
            .align_rect(&anchor, size, 12.)
            .min
            .min(bounds.max - size)
            .max(bounds.min)
            .round()
            .to_vec2();
        let shapes = self
            .fixed
            .paint
            .all_entries()
            .chain(self.values.all_entries())
            .map(|s| {
                let mut shape = s.shape.clone();
                // Text is already laid out. A general transform copies every glyph.
                if let egui::Shape::Text(t) = &mut shape {
                    t.pos += offset;
                } else {
                    shape.translate(offset);
                }
                shape
            });
        let layer = egui::LayerId::new(egui::Order::Tooltip, id);
        ctx.graphics_mut(|g| g.entry(layer).extend(screen, shapes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{appearance::WorkspaceStyle, tooltip::TooltipExt as _};

    #[test]
    fn reuse_fixed_details_until_the_style_or_structure_changes() {
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let id = egui::Id::new("reuse");
        let mut previous: Option<Arc<PreparedCard>> = None;
        let mut next = |name, dimensions, workspace| {
            appearance::set_workspace(&ctx, workspace, Default::default());
            let _ = ctx.run(Default::default(), |ctx| {
                let mut item = Card::new(EntryKind::Project, name);
                item.fields = Some(Fields {
                    dimensions: String::from(dimensions),
                    size: "4.0 KB".into(),
                    original: ("Original", "18 Oct 2026".into()),
                    modified: None,
                });
                previous = Some(PreparedCard::prepare(ctx, id, item, previous.as_ref()));
            });
            previous.clone().unwrap()
        };
        let first = next("Short", "Loading…", WorkspaceStyle::Daylight);
        let same = next("Short", "Loading…", WorkspaceStyle::Daylight);
        assert!(Arc::ptr_eq(&first, &same));
        let loaded = next("Short", "1200 × 600 px", WorkspaceStyle::Daylight);
        assert!(!Arc::ptr_eq(&first, &loaded));
        assert!(Arc::ptr_eq(&first.fixed, &loaded.fixed));
        let second = next(
            "A different item with a two-line title",
            "800 × 400 px",
            WorkspaceStyle::Daylight,
        );
        assert!(Arc::ptr_eq(&first.fixed, &second.fixed));
        let night = next("Short", "1200 × 600 px", WorkspaceStyle::NightStudio);
        assert!(!Arc::ptr_eq(&first.fixed, &night.fixed));
    }

    #[test]
    fn small_tiles_near_the_window_edge_show_full_width_single_line_details() {
        for (workspace, width) in [
            (WorkspaceStyle::Daylight, 980.),
            (WorkspaceStyle::Linen, 480.),
            (WorkspaceStyle::NightStudio, 264.),
        ] {
            let ctx = egui::Context::default();
            appearance::apply(&ctx);
            appearance::set_workspace(&ctx, workspace, Default::default());
            let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 360.));
            let tile = Rect::from_min_size(screen.max - Vec2::splat(64.), Vec2::splat(56.));
            let modified = Some(std::time::UNIX_EPOCH);
            let frame = |time, events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            ui.interact(tile, ui.id().with("thumbnail"), egui::Sense::click())
                                .gallery_hint(|| {
                                    let mut item =
                                        Card::new(EntryKind::Project, &"A long title ".repeat(18));
                                    item.fields = Some(Fields {
                                        size: "1.7 MB".into(),
                                        original: ("Original", "18 Oct 2026 · 09:07:13".into()),
                                        modified,
                                        dimensions: "2560 × 1440 px".into(),
                                    });
                                    item.quick_peek = true;
                                    item
                                });
                        });
                    },
                )
            };
            frame(0., vec![]);
            frame(
                0.1,
                vec![egui::Event::PointerMoved(tile.max - Vec2::splat(2.))],
            );
            frame(1., vec![]);
            let out = frame(1.2, vec![]);
            let bounds = |label: &str| {
                let text = out
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.job.text == label => Some(t),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{workspace:?} missing {label}"));
                // Matching the source string alone misses wrapping within a cell.
                assert_eq!(text.galley.rows.len(), 1, "{workspace:?} {label}");
                assert!(!text.galley.elided);
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                assert!(screen.contains_rect(rect), "{workspace:?} {label} {rect:?}");
                rect
            };
            let dimensions = bounds("2560 × 1440 px");
            let size = bounds("1.7 MB");
            assert!(dimensions.right() < size.left());
            assert!((dimensions.top() - size.top()).abs() <= 1.);
            let original = bounds("18 Oct 2026 · 09:07:13");
            assert!(bounds("Original").right() < original.left());
            assert!((bounds(&date_text(modified)).right() - original.right()).abs() <= 1.);
            assert!(original.right() - dimensions.left() > width.min(342.) - 60.);
            assert!(bounds("Modified").bottom() < bounds("Space").top());
        }
    }
}
