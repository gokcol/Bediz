//! Positions are measured from the edges of the user's original selection.
//! Keep one copy of each fixed strip outside the single-axis stitcher. This
//! also works when the automatic vertical path transposes its moving pixels.
use image::{Rgba, RgbaImage, imageops};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FixedEdges {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

impl FixedEdges {
    pub fn body(self, (w, h): (u32, u32)) -> (u32, u32) {
        (
            w.saturating_sub(self.left).saturating_sub(self.right),
            h.saturating_sub(self.top).saturating_sub(self.bottom),
        )
    }
    pub fn scaled(self, from: (u32, u32), to: (u32, u32)) -> Self {
        let scale = |v: u32, a: u32, b: u32| (v as f64 * b as f64 / a.max(1) as f64).round() as u32;
        Self {
            top: scale(self.top, from.1, to.1),
            bottom: scale(self.bottom, from.1, to.1),
            left: scale(self.left, from.0, to.0),
            right: scale(self.right, from.0, to.0),
        }
    }
    pub fn crop(self, frame: RgbaImage) -> RgbaImage {
        if self == Self::default() {
            return frame;
        }
        let (w, h) = self.body(frame.dimensions());
        imageops::crop_imm(&frame, self.left, self.top, w, h).to_image()
    }
    pub fn split(self, frame: RgbaImage) -> (RgbaImage, Option<FixedBands>) {
        if self == Self::default() {
            return (frame, None);
        }
        let horizontal = self.left + self.right > 0;
        let (w, h) = frame.dimensions();
        let strip =
            |x, y, width, height| imageops::crop_imm(&frame, x, y, width, height).to_image();
        let (start, end) = if horizontal {
            debug_assert_eq!(self.top + self.bottom, 0);
            (
                strip(0, 0, self.left, h),
                strip(w - self.right, 0, self.right, h),
            )
        } else {
            (
                strip(0, 0, w, self.top),
                strip(0, h - self.bottom, w, self.bottom),
            )
        };
        (
            self.crop(frame),
            Some(FixedBands {
                edges: self,
                controls: StationaryRows::new(h / 2, h / 2),
                prepended: 0,
                view_width: w,
                start,
                end,
            }),
        )
    }
}

#[derive(Clone)]
pub(crate) struct FixedBands {
    pub edges: FixedEdges,
    controls: StationaryRows,
    prepended: u32,
    view_width: u32,
    start: RgbaImage,
    end: RgbaImage,
}

impl FixedBands {
    // In a horizontal capture the selection can include fixed toolbars as
    // well as scrolling column labels. Track the original viewport even if
    // the user pans left. Vertical auto capture passes transposed frames.
    pub(super) fn observe_pan(
        &mut self,
        previous: &RgbaImage,
        next: &RgbaImage,
        prepend: u32,
    ) -> [u32; 2] {
        if self.edges.left + self.edges.right == 0 {
            return [0, 0];
        }
        self.controls.observe(previous, next, 0..next.width());
        self.prepended += prepend;
        self.controls.0
    }

    pub fn size(&self, (w, h): (u32, u32)) -> (u32, u32) {
        (
            w + self.edges.left + self.edges.right,
            h + self.edges.top + self.edges.bottom,
        )
    }
    // Sample just the small preview on the UI thread, including fixed edges.
    pub fn sample(
        &self,
        (w, h): (u32, u32),
        x: u32,
        y: u32,
        body: impl FnOnce(u32, u32) -> Rgba<u8>,
    ) -> Rgba<u8> {
        let FixedEdges { left, top, .. } = self.edges;
        if x < left || y < top {
            *self.start.get_pixel(x, y)
        } else if x >= w + left {
            *self.end.get_pixel(x - w - left, y)
        } else if y >= h + top {
            *self.end.get_pixel(x, y - h - top)
        } else {
            body(x - left, y - top)
        }
    }
    pub fn compose(self, body: RgbaImage) -> Result<RgbaImage, String> {
        let (w, h) = self.size(body.dimensions());
        crate::document::validate_dimensions(w, h)?;
        let mut target = RgbaImage::new(w, h);
        imageops::replace(
            &mut target,
            &body,
            self.edges.left.into(),
            self.edges.top.into(),
        );
        self.paint(&mut target);
        Ok(target)
    }

    pub(super) fn paint(self, target: &mut RgbaImage) {
        let (w, h) = target.dimensions();
        for (strip, x, y) in [
            (&self.start, 0, 0),
            (&self.end, w - self.end.width(), h - self.end.height()),
        ] {
            if strip.width() > 0 && strip.height() > 0 {
                imageops::replace(target, strip, x.into(), y.into());
            }
        }
        if w > self.view_width {
            let start = self.edges.left + self.prepended;
            let end = self.view_width - self.edges.right + self.prepended;
            self.controls.widen(
                target,
                start..end,
                self.prepended,
                w - self.view_width - self.prepended,
            );
        }
    }
}

// An unchanged row at the edge can be part of a toolbar. A row that
// moved even once belongs to the sheet, including its column headings.
#[derive(Clone)]
pub(super) struct StationaryRows([u32; 2]);

impl StationaryRows {
    pub(super) fn new(top: u32, bottom: u32) -> Self {
        Self([top, bottom])
    }

    pub(super) fn observe(
        &mut self,
        previous: &RgbaImage,
        frame: &RgbaImage,
        columns: std::ops::Range<u32>,
    ) {
        debug_assert_eq!(previous.dimensions(), frame.dimensions());
        let stride = frame.width() as usize * 4;
        for (side, limit) in self.0.iter_mut().enumerate() {
            for i in 0..*limit {
                let y = if side == 0 { i } else { frame.height() - 1 - i };
                let base = y as usize * stride;
                let row = base + columns.start as usize * 4..base + columns.end as usize * 4;
                if frame.as_raw()[row.clone()] != previous.as_raw()[row] {
                    *limit = i;
                    break;
                }
            }
        }
    }

    pub(super) fn widen(
        &self,
        target: &mut RgbaImage,
        columns: std::ops::Range<u32>,
        before: u32,
        after: u32,
    ) {
        for (side, &limit) in self.0.iter().enumerate() {
            if limit < 24 || columns.len() < 13 {
                continue;
            }
            let start = if side == 0 {
                0
            } else {
                target.height() - limit
            };
            widen_controls(target, start..start + limit, columns.clone(), before, after);
        }
    }
}

// Keep every original control pixel once. Insert space only in a clear
// vertical gutter, never through a label. Leave ambiguous bands untouched.
fn widen_controls(
    target: &mut RgbaImage,
    rows: std::ops::Range<u32>,
    columns: std::ops::Range<u32>,
    before: u32,
    after: u32,
) {
    let stride = target.width() as usize * 4;
    let mut clear = vec![true; columns.len() - 1];
    let mut detail = false;
    for y in rows.clone() {
        let base = y as usize * stride;
        let line =
            &target.as_raw()[base + columns.start as usize * 4..base + columns.end as usize * 4];
        for (solid, pair) in clear.iter_mut().zip(line.windows(8).step_by(4)) {
            for c in 0..3 {
                let delta = pair[c].abs_diff(pair[c + 4]);
                *solid &= delta <= 4;
                detail |= delta > 32;
            }
        }
    }
    if !detail {
        return;
    }
    let mut run = 0;
    let mut best = 0;
    let mut gap = 0;
    for (i, flat) in clear.into_iter().enumerate() {
        run = if flat { run + 1 } else { 0 };
        if run > best {
            best = run;
            gap = i + 1 - run / 2;
        }
    }
    if best < 12 {
        return;
    }
    let offset = (columns.start as usize + gap) * 4;
    let end = columns.end as usize * 4;
    let start = columns.start as usize * 4;
    let before = before as usize * 4;
    let after = after as usize * 4;
    for y in rows {
        let base = y as usize * stride;
        let row = &mut target.as_mut()[base..base + stride];
        row.copy_within(start..offset, start - before);
        row.copy_within(offset..end, offset + after);
        let (left, gap) = row.split_at_mut(offset - before);
        for pixel in gap[..before + after].as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&left[left.len() - 4..]);
        }
    }
}
