//! Shared image captions for the Library and captures inside an album.
use crate::appearance;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Vec2};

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

pub(crate) fn file_details(
    ui: &mut egui::Ui,
    title: &str,
    size: String,
    original: (&str, String),
    modified: Option<std::time::SystemTime>,
    format: (&str, String),
) {
    ui.set_max_width(ui.available_width().min(292.));
    ui.spacing_mut().item_spacing.y = 4.;
    ui.add(egui::Label::new(RichText::new(title).strong()).wrap());
    ui.separator();
    egui::Grid::new("file-hover-metadata")
        .spacing(Vec2::new(14., 3.))
        .show(ui, |ui| {
            for (label, value) in [
                format,
                ("Size", size),
                original,
                ("Modified", date_text(modified)),
            ] {
                ui.weak(label);
                ui.label(value);
                ui.end_row();
            }
        });
}
