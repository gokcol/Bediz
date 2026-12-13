//! Sparse overrides on half-open character ranges. Offsets match egui's
//! CCursor, including for non-ASCII text. Only LayoutJob needs byte offsets.
use crate::document::{Annotation, AnnotationKind, MAX_FONT_SIZE};
use crate::text_style::{Alignment, FontFace, TextStyle};
use eframe::egui::{self, Color32, FontDefinitions, TextBuffer, text::LayoutJob};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, ops::Range, rc::Rc};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TextRun {
    pub start: usize,
    pub end: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<FontFace>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
}

impl TextRun {
    fn same_format(&self, other: &Self) -> bool {
        self.color == other.color
            && self.size == other.size
            && self.face == other.face
            && self.bold == other.bold
            && self.italic == other.italic
            && self.underline == other.underline
    }

    fn apply_style(&self, style: &mut TextStyle) {
        if let Some(face) = &self.face {
            style.set_face(face.clone());
        }
        style.bold = self.bold.unwrap_or(style.bold);
        style.italic = self.italic.unwrap_or(style.italic);
        style.underline = self.underline.unwrap_or(style.underline);
    }

    /// Append one region, eliding plain text and coalescing adjacent equal runs.
    fn push(self, out: &mut Vec<Self>) {
        if self.start >= self.end || self.same_format(&Self::default()) {
            return;
        }
        if let Some(prev) = out.last_mut()
            && prev.end == self.start
            && prev.same_format(&self)
        {
            prev.end = self.end;
        } else {
            out.push(self);
        }
    }
}

pub(crate) fn validate_runs(a: &Annotation) -> Result<(), String> {
    if a.text_runs.is_empty() {
        return Ok(());
    }
    if !matches!(a.kind, AnnotationKind::Text | AnnotationKind::Callout) {
        return Err("Formatted text requires a text box or callout.".into());
    }
    let len = a.text.chars().count();
    let mut end = 0;
    for run in &a.text_runs {
        if run.start < end
            || run.end > len
            || run.start >= run.end
            || run
                .size
                .is_some_and(|size| !(1.0..=MAX_FONT_SIZE).contains(&size))
            || matches!(&run.face, Some(FontFace::System(name)) if name.trim().is_empty() || name.len()>512 || name.chars().any(char::is_control))
        {
            return Err("Invalid text formatting range, font or size.".into());
        }
        end = run.end;
    }
    Ok(())
}

pub(crate) fn scale_sizes(a: &mut Annotation, factor: f32) {
    a.font_size = (a.font_size * factor).clamp(1., MAX_FONT_SIZE);
    for run in &mut a.text_runs {
        if let Some(size) = &mut run.size {
            *size = (*size * factor).clamp(1., MAX_FONT_SIZE);
        }
    }
}

// Visit the styled ranges and all intervening plain text once, in order.
fn sections(runs: &[TextRun], len: usize, mut visit: impl FnMut(Range<usize>, &TextRun)) {
    let plain = TextRun::default();
    let mut cursor = 0;
    for run in runs {
        let start = run.start.min(len);
        let end = run.end.min(len);
        if cursor < start {
            visit(cursor..start, &plain);
        }
        if start < end {
            visit(start..end, run);
        }
        cursor = end;
        if cursor == len {
            break;
        }
    }
    if cursor < len {
        visit(cursor..len, &plain);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Formatting {
    pub style: TextStyle,
    pub color: [u8; 4],
    pub size: f32,
}

impl Formatting {
    pub fn base(a: &Annotation) -> Self {
        Self {
            style: a.text_style.clone(),
            color: if a.kind == AnnotationKind::Callout {
                a.text_color
            } else {
                a.color
            },
            size: a.font_size,
        }
    }

    pub fn selected(a: &Annotation, range: &Range<usize>) -> Self {
        let mut selected = Self::base(a);
        if range.is_empty() || a.text_runs.is_empty() {
            return selected;
        }
        // Mixed emphasis appears unpressed, so clicking Bold makes the whole
        // selection bold while keeping other mixed attributes intact.
        sections(&a.text_runs, range.end, |part, run| {
            if part.end <= range.start {
                return;
            }
            if part.contains(&range.start) {
                run.apply_style(&mut selected.style);
                selected.color = run.color.unwrap_or(selected.color);
                selected.size = run.size.unwrap_or(selected.size);
            } else {
                selected.style.bold &= run.bold.unwrap_or(a.text_style.bold);
                selected.style.italic &= run.italic.unwrap_or(a.text_style.italic);
                selected.style.underline &= run.underline.unwrap_or(a.text_style.underline);
            }
        });
        selected
    }

    /// Change only the requested attributes. Alignment and path geometry
    /// always belong to the paragraph. A caret alone targets the whole box.
    pub fn apply(
        &self,
        a: &mut Annotation,
        range: Range<usize>,
        old: &Self,
        picked_color: bool,
        picked_face: bool,
    ) {
        if self == old && !picked_color && !picked_face {
            return;
        }
        a.text_style.alignment = self.style.alignment;
        a.text_style.path.clone_from(&self.style.path);
        let len = a.text.chars().count();
        let all = range.is_empty() || range == (0..len);
        let target = if all { 0..len } else { range };
        let change = |run: &mut TextRun, base: &Self| {
            if self.color != old.color || picked_color {
                run.color = (self.color != base.color).then_some(self.color);
            }
            if self.size != old.size {
                run.size = (self.size != base.size).then_some(self.size);
            }
            if self.style.face() != old.style.face() || picked_face {
                run.face =
                    (self.style.face() != base.style.face()).then(|| self.style.face().clone());
            }
            if self.style.bold != old.style.bold {
                run.bold = (self.style.bold != base.style.bold).then_some(self.style.bold);
            }
            if self.style.italic != old.style.italic {
                run.italic = (self.style.italic != base.style.italic).then_some(self.style.italic);
            }
            if self.style.underline != old.style.underline {
                run.underline =
                    (self.style.underline != base.style.underline).then_some(self.style.underline);
            }
        };
        if all {
            // The first character of a full selection can have overrides.
            // Never copy its untouched attributes to the rest of the box.
            if picked_color || self.color != old.color {
                if a.kind == AnnotationKind::Callout {
                    a.text_color = self.color;
                } else {
                    a.color = self.color;
                }
            }
            if self.size != old.size {
                a.font_size = self.size;
            }
            if picked_face || self.style.face() != old.style.face() {
                a.text_style.set_face(self.style.face().clone());
            }
            if self.style.bold != old.style.bold {
                a.text_style.bold = self.style.bold;
            }
            if self.style.italic != old.style.italic {
                a.text_style.italic = self.style.italic;
            }
            if self.style.underline != old.style.underline {
                a.text_style.underline = self.style.underline;
            }
            if a.text_runs.is_empty() {
                return;
            }
        }
        let base = Self::base(a);
        let mut out = Vec::new();
        sections(&a.text_runs, len, |part, run| {
            let emit = |start, end| TextRun {
                start,
                end,
                ..run.clone()
            };
            emit(part.start, part.end.min(target.start)).push(&mut out);
            let mut middle = emit(part.start.max(target.start), part.end.min(target.end));
            change(&mut middle, &base);
            middle.push(&mut out);
            emit(part.start.max(target.end), part.end).push(&mut out);
        });
        a.text_runs = out;
    }
}

pub(crate) fn with_system_fonts(
    a: &Annotation,
    fonts: &FontDefinitions,
) -> Option<FontDefinitions> {
    let mut result = a.text_style.with_system_font(fonts);
    let mut tried = std::collections::HashSet::new();
    for run in &a.text_runs {
        if let FontFace::System(name) = run.face.as_ref().unwrap_or_else(|| a.text_style.face()) {
            let bold = run.bold.unwrap_or(a.text_style.bold);
            if !tried.insert((name, bold)) {
                continue;
            }
            let mut style = a.text_style.clone();
            run.apply_style(&mut style);
            if let Some(defs) = style.with_system_font(result.as_ref().unwrap_or(fonts)) {
                result = Some(defs);
            }
        }
    }
    result
}

pub(crate) fn layout_job(
    a: &Annotation,
    text: &str,
    size: f32,
    width: f32,
    color: Color32,
    fonts: &FontDefinitions,
) -> LayoutJob {
    job_with_runs(a, &a.text_runs, text, size, width, color, fonts)
}

fn job_with_runs(
    a: &Annotation,
    runs: &[TextRun],
    text: &str,
    size: f32,
    width: f32,
    color: Color32,
    fonts: &FontDefinitions,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    job.halign = match a.text_style.alignment {
        Alignment::Left => egui::Align::Min,
        Alignment::Center => egui::Align::Center,
        Alignment::Right => egui::Align::Max,
    };
    if runs.is_empty() || text.is_empty() {
        job.append(text, 0., a.text_style.format(size, color, fonts));
        return job;
    }
    let mut rest = text;
    sections(runs, text.chars().count(), |range, run| {
        let mut style = a.text_style.clone();
        run.apply_style(&mut style);
        let ink = run.color.map_or(color, |[r, g, b, a]| {
            Color32::from_rgba_unmultiplied(r, g, b, a)
        });
        let px = run.size.map_or(size, |s| (size * s / a.font_size).max(1.));
        let end = rest
            .char_indices()
            .nth(range.len())
            .map_or(rest.len(), |(i, _)| i);
        job.append(&rest[..end], 0., style.format(px, ink, fonts));
        rest = &rest[end..];
    });
    job
}

// Use the editor's exact insertion/deletion offsets. Inferring a diff from the
// strings would misplace styles when typing next to repeated letters.
struct Buffer {
    text: String,
    runs: Rc<RefCell<Vec<TextRun>>>,
    replacement: Option<TextRun>,
}

impl TextBuffer for Buffer {
    fn is_mutable(&self) -> bool {
        true
    }
    fn as_str(&self) -> &str {
        &self.text
    }
    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Self>()
    }

    fn insert_text(&mut self, text: &str, at: usize) -> usize {
        let len = self.text.insert_text(text, at);
        if len == 0 {
            return 0;
        }
        // A replacement takes the first selected letter's formatting. For
        // typing, continue the previous letter, or the first at line start.
        let mut runs = self.runs.borrow_mut();
        let inherit = self.replacement.take().filter(|r| r.start == at);
        if runs.is_empty() && inherit.is_none() {
            return len;
        }
        let i = runs.partition_point(|run| run.end <= at);
        let inherited = inherit.unwrap_or_else(|| {
            let prev = at.saturating_sub(1);
            let mut run = runs
                .iter()
                .find(|run| run.start <= prev && prev < run.end)
                .cloned()
                .unwrap_or_default();
            run.start = at;
            run
        });
        let mut out = Vec::with_capacity(runs.len() + 1);
        for run in runs.drain(..i) {
            run.push(&mut out);
        }
        if let Some(run) = runs.first()
            && run.start < at
        {
            TextRun {
                end: at,
                ..run.clone()
            }
            .push(&mut out);
        }
        TextRun {
            start: at,
            end: at + len,
            ..inherited
        }
        .push(&mut out);
        for mut run in runs.drain(..) {
            run.start = run.start.max(at) + len;
            run.end += len;
            run.push(&mut out);
        }
        *runs = out;
        len
    }

    fn delete_char_range(&mut self, range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        self.text.delete_char_range(range.clone());
        let mut runs = self.runs.borrow_mut();
        if runs.is_empty() {
            return;
        }
        let mut inherited = runs
            .iter()
            .find(|r| r.start <= range.start && range.start < r.end)
            .cloned()
            .unwrap_or_default();
        inherited.start = range.start;
        self.replacement = Some(inherited);
        let slide = |i: usize| i.min(range.start) + i.saturating_sub(range.end);
        let mut out = Vec::with_capacity(runs.len());
        for mut run in runs.drain(..) {
            run.start = slide(run.start);
            run.end = slide(run.end);
            run.push(&mut out);
        }
        *runs = out;
    }
}

// The widget re-runs layout immediately after editing the buffer, so both
// paths need to see the same runs during this one synchronous call.
pub(crate) fn edit<R>(
    a: &mut Annotation,
    draw: impl FnOnce(
        &mut dyn TextBuffer,
        &dyn Fn(&str, f32, f32, Color32, &FontDefinitions) -> LayoutJob,
    ) -> R,
) -> R {
    let runs = Rc::new(RefCell::new(std::mem::take(&mut a.text_runs)));
    let mut buffer = Buffer {
        text: std::mem::take(&mut a.text),
        runs: runs.clone(),
        replacement: None,
    };
    let result = draw(&mut buffer, &|text, size, width, color, fonts| {
        job_with_runs(a, &runs.borrow(), text, size, width, color, fonts)
    });
    a.text = buffer.text;
    a.text_runs = runs.take();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(kind: AnnotationKind) -> Annotation {
        let mut a = crate::markup_tests::object(kind, [5., 5.], [400., 250.]);
        a.text = "Bir İstanbul\n2026".into();
        a
    }

    fn change(a: &mut Annotation, range: Range<usize>, modify: impl FnOnce(&mut Formatting)) {
        let old = Formatting::selected(a, &range);
        let mut new = old.clone();
        modify(&mut new);
        new.apply(a, range, &old, false, false);
        validate_runs(a).unwrap();
    }

    #[test]
    fn overlapping_phrases_keep_independent_faces_colors_emphasis_and_sizes() {
        let mut a = example(AnnotationKind::Callout);
        let original = a.clone();
        let red = [214, 26, 17, 220];
        change(&mut a, 4..12, |f| {
            f.style.set_face(FontFace::Lato);
            f.style.italic = true;
            f.size = 39.;
            f.color = red;
        });
        change(&mut a, 6..15, |f| f.style.underline = true);
        assert_eq!(a.text_runs.len(), 3);
        assert_eq!(a.color, original.color);
        assert_eq!(a.text_color, original.text_color);
        assert_eq!(
            Formatting::selected(&a, &(0..3)),
            Formatting::base(&original)
        );
        let overlap = Formatting::selected(&a, &(6..12));
        assert!(overlap.style.italic && overlap.style.underline);
        assert_eq!(overlap.style.face(), &FontFace::Lato);
        assert_eq!(overlap.color, red);
        assert_eq!(overlap.size, 39.);
        assert!(!Formatting::selected(&a, &(4..15)).style.underline);
        let job = layout_job(
            &a,
            &a.text,
            14.,
            400.,
            Color32::WHITE,
            &crate::text_style::font_definitions(),
        );
        assert_eq!(job.text, a.text);
        assert_eq!(&job.text[job.sections[1].byte_range.clone()], "İs");
        assert_eq!(job.sections[1].format.font_id.size, 19.5);
        change(&mut a, 6..15, |f| f.style.underline = false);
        assert_eq!(a.text_runs.len(), 1);
        // A box-wide color should leave the local font and size intact.
        change(&mut a, 0..0, |f| f.color = [0, 13, 62, 255]);
        assert_eq!(a.text_runs[0].color, None);
        assert_eq!(a.text_runs[0].size, Some(39.));
        scale_sizes(&mut a, 2.);
        assert_eq!(a.text_runs[0].size, Some(78.));
        assert_eq!(a.font_size, 56.);
        change(&mut a, 4..12, |f| {
            f.size = 56.;
            f.style.set_face(FontFace::SansSerif);
            f.style.italic = false;
        });
        assert!(a.text_runs.is_empty());
    }

    #[test]
    fn editing_next_to_identical_letters_preserves_the_styled_occurrence() {
        let mut a = example(AnnotationKind::Text);
        a.text = "aaaaa".into();
        change(&mut a, 2..4, |f| f.style.bold = true);
        edit(&mut a, |buffer, _| {
            buffer.insert_text("a", 1);
            buffer.delete_char_range(0..1);
            buffer.insert_text("ç😊", 3);
        });
        assert_eq!(a.text, "aaaç😊aa");
        assert_eq!(
            a.text_runs,
            vec![TextRun {
                start: 2,
                end: 6,
                bold: Some(true),
                ..Default::default()
            }]
        );
        edit(&mut a, |buffer, _| {
            buffer.delete_char_range(2..6);
            buffer.insert_text("eski", 2);
        });
        assert_eq!(a.text, "aaeskia");
        assert_eq!(a.text_runs[0].end, 6);
        edit(&mut a, |buffer, _| buffer.delete_char_range(1..7));
        assert!(a.text_runs.is_empty());
        assert_eq!(a.text, "a");
    }

    #[test]
    fn full_selection_changes_one_property_even_if_first_word_is_styled() {
        let mut a = example(AnnotationKind::Text);
        change(&mut a, 0..3, |f| {
            f.style.set_face(FontFace::CrimsonText);
            f.color = [245, 2, 4, 255];
            f.style.bold = true;
        });
        let len = a.text.chars().count();
        change(&mut a, 0..len, |f| {
            f.style.bold = true;
            f.style.alignment = Alignment::Right;
        });
        assert_eq!(a.text_style.alignment, Alignment::Right);
        assert_eq!(a.text_style.face(), &FontFace::SansSerif);
        assert!(a.text_style.bold);
        assert_eq!(a.text_runs[0].bold, None);
        assert!(a.text_runs[0].color.is_some());
        let old = Formatting::selected(&a, &(0..len));
        old.apply(&mut a, 0..len, &old, true, true);
        assert!(a.text_runs.is_empty());
        assert_eq!(a.text_style.face(), &FontFace::CrimsonText);
        assert_eq!(a.color, [245, 2, 4, 255]);
    }
}
