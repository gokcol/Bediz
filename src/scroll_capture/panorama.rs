//! Horizontal stitching with a tracked viewport inside the accepted image.
use super::{Axis, JoinError, Stitcher, crop, match_offset, moving_regions_with_margin};
use crate::selection::PixelRect;
use image::RgbaImage;

const ALIGNMENT_ERROR: &str = "Return to the last matched rows and columns, then Resume.";
const AUTO_ALIGNMENT_ERROR: &str =
    "Auto-scroll paused. Return to the last matched view, or choose Manual or Done.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScrollDirection {
    Left,
    Right,
    Up,
    Down,
}

impl ScrollDirection {
    pub(crate) fn sign(self) -> i32 {
        match self {
            Self::Left | Self::Up => -1,
            Self::Right | Self::Down => 1,
        }
    }

    pub(crate) fn horizontal(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct PanSample {
    /// Change from the first position reported by the same scrollbar.
    pub scrollbar: Option<f64>,
    pub vertical_scrollbar: Option<f64>,
    pub bottom_on_retry: bool,
    pub gesture: i64,
}

impl PanSample {
    pub fn transposed(self) -> Self {
        Self {
            scrollbar: self.vertical_scrollbar,
            vertical_scrollbar: self.scrollbar,
            bottom_on_retry: false,
            gesture: 0,
        }
    }

    pub fn same_scroll_position(self, other: Self) -> bool {
        // Values are relative to the first reading, so a scrollbar that
        // becomes available mid-step can already signal motion.
        let close =
            |a: Option<f64>, b: Option<f64>| (a.unwrap_or(0.) - b.unwrap_or(0.)).abs() <= 1e-8;
        close(self.scrollbar, other.scrollbar)
            && close(self.vertical_scrollbar, other.vertical_scrollbar)
    }

    fn directed_scroll(self, anchor: Self) -> Option<i32> {
        let delta = self.scrollbar? - anchor.scrollbar.unwrap_or(0.);
        (delta.abs() > 1e-8).then_some(delta.signum() as i32)
    }

    fn direction(self, anchor: Self) -> Option<i32> {
        self.directed_scroll(anchor).or_else(|| {
            let delta = self.gesture.saturating_sub(anchor.gesture);
            (delta != 0).then_some(delta.signum() as i32)
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Track {
    view_x: i64,
    content: Option<PixelRect>,
    find_window_content: bool,
    anchor: PanSample,
    off_axis: bool,
}

impl Stitcher {
    pub fn panorama(image: RgbaImage, whole_window: bool) -> Self {
        let size = image.dimensions();
        Self {
            window_size: Some(size),
            preserve_bounds: !whole_window,
            panorama: Some(Track {
                view_x: 0,
                content: None,
                find_window_content: whole_window,
                anchor: PanSample::default(),
                off_axis: false,
            }),
            ..Self::new(image)
        }
    }

    pub fn reset_pan_anchor(&mut self, pan: PanSample) {
        if let Some(track) = &mut self.panorama {
            track.anchor = pan;
        }
    }

    pub fn panorama_off_axis(&self) -> bool {
        self.panorama.is_some_and(|track| track.off_axis)
    }

    pub fn verify_pan_anchor(&self, frame: &RgbaImage, pan: PanSample) -> Result<(), String> {
        let track = self.panorama.unwrap();
        let cropped = track.content.map(|area| crop(frame, area));
        let frame = cropped.as_ref().unwrap_or(frame);
        let stationary = pan.same_scroll_position(track.anchor);
        let cross_axis = pan.vertical_scrollbar.is_some_and(|position| {
            (position - track.anchor.vertical_scrollbar.unwrap_or(0.)).abs() > 1e-8
        });
        let same_view = settled_pan_anchor(&self.last, frame, !self.preserve_bounds && stationary)
            || (stationary && self.bands.is_some() && scrollbar_change(&self.last, frame));
        if cross_axis || !same_view {
            return Err("The view changed since the last match. Return to it, then Resume.".into());
        }
        Ok(())
    }

    pub fn prepare_pan_step(&mut self, frame: &RgbaImage, pan: PanSample) -> Result<(), String> {
        if self.sections == 1 {
            // The selection overlay may have frozen Excel while a cell outline
            // or the window's focus was different. Use the live first view.
            self.last = frame.clone();
            self.image = frame.clone();
            self.pending = None;
            self.missing_overlap = false;
            self.reset_pan_anchor(pan);
            Ok(())
        } else {
            self.verify_pan_anchor(frame, pan)?;
            // AX often publishes the primary scrollbar after the pixels.
            // Only rebase its value when the accepted view is still visible.
            self.reset_pan_anchor(pan);
            Ok(())
        }
    }

    pub fn observe_pan_step(
        &mut self,
        frame: &RgbaImage,
        pan: PanSample,
        direction: ScrollDirection,
    ) -> Result<bool, String> {
        if Some(frame.dimensions()) != self.window_size {
            return Err(
                "The capture area changed size. Choose Done to keep what was captured.".into(),
            );
        }
        let joined = self.join_panorama(frame, pan, Some(direction.sign()))?;
        if self.panorama_off_axis() {
            return Err("Return to the last matched view, then Resume auto-scroll.".into());
        }
        self.missing_overlap = false;
        Ok(joined)
    }

    pub(super) fn join_panorama(
        &mut self,
        frame: &RgbaImage,
        pan: PanSample,
        required_direction: Option<i32>,
    ) -> Result<bool, JoinError> {
        let track = self.panorama.as_mut().unwrap();
        let vertical_motion = pan
            .vertical_scrollbar
            .is_some_and(|now| (now - track.anchor.vertical_scrollbar.unwrap_or(0.)).abs() > 1e-8);
        track.off_axis = vertical_motion;
        if vertical_motion {
            return Ok(false);
        }
        let mut track = *track;
        let scrollbar_direction = pan.directed_scroll(track.anchor);
        if self
            .one_way
            .zip(scrollbar_direction)
            .is_some_and(|(lock, actual)| lock != actual)
        {
            return Err(JoinError::Overlap(
                "Fast scroll is one way. Choose Done or restart.",
            ));
        }
        if required_direction
            .zip(scrollbar_direction)
            .is_some_and(|(expected, actual)| expected != actual)
        {
            return Err(AUTO_ALIGNMENT_ERROR.into());
        }
        let direction = required_direction.or_else(|| pan.direction(track.anchor));
        let alignment_error = match (required_direction, scrollbar_direction) {
            (Some(_), _) => AUTO_ALIGNMENT_ERROR,
            (_, Some(1)) => {
                "Scrolled right. Return to the same rows and pan left a little, then Resume."
            }
            (_, Some(-1)) => {
                "Scrolled left. Return to the same rows and pan right a little, then Resume."
            }
            _ => ALIGNMENT_ERROR,
        };
        let mut previous_content = None;
        let cropped = track.content.map(|area| crop(frame, area));
        let next = cropped.as_ref().unwrap_or(frame);
        let rows = motion_rows(&self.last, next);
        if rows.is_empty() {
            return if scrollbar_direction.is_some() || required_direction.is_some() {
                Err(JoinError::Overlap(alignment_error))
            } else {
                Ok(false)
            };
        }

        // Whole windows often have fixed headers and sidebars. Find the moving
        // area once, then keep the same pixel boundary for the rest of the pan.
        let moving = track
            .find_window_content
            .then(|| {
                moving_regions_with_margin(&self.last, frame, 0)
                    .into_iter()
                    .filter(|area| (area.width, area.height) != frame.dimensions())
                    .find_map(|area| {
                        let previous = crop(&self.last, area);
                        let next = crop(frame, area);
                        let shift = match_rows(
                            &previous,
                            &next,
                            &motion_rows(&previous, &next),
                            direction,
                        )?;
                        if shift == 0 {
                            return None;
                        }
                        Some((area, previous, next, shift))
                    })
            })
            .flatten();
        let (next, shift) = if let Some((area, previous, next, shift)) = moving {
            track.content = Some(area);
            previous_content = Some(previous);
            (next, shift)
        } else {
            let Some(shift) = match_rows(&self.last, next, &rows, direction) else {
                if pan.vertical_scrollbar.is_none()
                    && (match_offset(&self.last, next, Axis::Vertical, None)
                        .or_else(|| match_offset(next, &self.last, Axis::Vertical, None)))
                    .is_some()
                {
                    self.panorama.as_mut().unwrap().off_axis = true;
                    return Ok(false);
                }
                return Err(JoinError::Overlap(alignment_error));
            };
            if shift == 0 {
                return if scrollbar_direction.is_some() || required_direction.is_some() {
                    Err(JoinError::Overlap(alignment_error))
                } else {
                    Ok(false)
                };
            }
            (cropped.unwrap_or_else(|| frame.clone()), shift)
        };

        if self.one_way.is_some_and(|sign| sign != shift.signum()) {
            return Err(JoinError::Overlap(
                "Fast scroll is one way. Choose Done or restart.",
            ));
        }
        if required_direction.is_some_and(|expected| {
            expected != shift.signum() || shift.unsigned_abs() > next.width() / 2
        }) {
            return Err(AUTO_ALIGNMENT_ERROR.into());
        }

        let accepted = previous_content.as_ref().unwrap_or(&self.image);
        let next_x = track.view_x + i64::from(shift);
        let left = next_x.min(0);
        let right = (next_x + i64::from(next.width())).max(i64::from(accepted.width()));
        let width = right - left;
        let width = width as u32;
        // Automatic vertical capture is transposed here. Both kinds of
        // fixed strips therefore extend the first dimension of this image.
        let margin = self.bands.as_ref().map_or(0, |b| {
            let (x, y) = b.size((0, 0));
            x + y
        });
        if crate::document::validate_dimensions(width + margin, next.height()).is_err() {
            return Err(
                "This capture reached the image size limit. Choose Done to keep the captured area."
                    .into(),
            );
        }
        let [top, bottom] = self.bands.as_mut().map_or([0, 0], |bands| {
            bands.observe_pan(&self.last, &next, (-left) as u32)
        });
        let grew = width > accepted.width();
        if grew {
            // Copy whole scanlines. Reprocessing every old pixel separately
            // gets progressively slower on long automatic scrolls.
            let mut joined = RgbaImage::new(width, next.height());
            let old_x = (-left) as usize * 4;
            let new_x = (next_x - left) as usize * 4;
            let overlap = accepted.width() + next.width() - width;
            let inset = super::JOIN_INSET.min(overlap / 2) as usize * 4;
            let keep = if old_x > 0 {
                inset..accepted.width() as usize * 4
            } else {
                0..accepted.width() as usize * 4 - inset
            };
            for (y, ((row, old), new)) in joined
                .chunks_exact_mut(width as usize * 4)
                .zip(accepted.chunks_exact(accepted.width() as usize * 4))
                .zip(next.chunks_exact(next.width() as usize * 4))
                .enumerate()
            {
                row[new_x..new_x + new.len()].copy_from_slice(new);
                // Keep the complete original toolbar, including its outer
                // pixels. Only scrolling rows need the overlap inset.
                if y < top as usize || y >= (next.height() - bottom) as usize {
                    row[old_x..old_x + old.len()].copy_from_slice(old);
                } else {
                    row[old_x + keep.start..old_x + keep.end].copy_from_slice(&old[keep.clone()]);
                }
            }
            self.image = joined;
            self.sections += 1;
        }
        // Returning over the assembled area updates our position without
        // changing the accepted pixels or adding another section.
        track.view_x = next_x - left;
        track.anchor = pan;
        track.find_window_content = false;
        self.panorama = Some(track);
        self.last = next;
        if self.speed == super::ScrollSpeed::Fast {
            self.one_way = Some(shift.signum());
        }
        Ok(grew)
    }
}

pub(crate) fn settled_pan_frames(previous: &RgbaImage, next: &RgbaImage) -> bool {
    settled_pan_anchor(previous, next, false)
}

fn settled_pan_anchor(previous: &RgbaImage, next: &RgbaImage, allow_scrollbar: bool) -> bool {
    if previous.dimensions() != next.dimensions() {
        return false;
    }
    // Whole-window captures can include a fading overlay scrollbar. After
    // transposing vertical captures this is always the trailing row band.
    // Only tolerate it between steps, never as evidence of a settled step.
    let edge = (next.height() / 24).min(24);
    motion_rows(previous, next)
        .first()
        .is_none_or(|&y| allow_scrollbar && y >= next.height() - edge)
}

pub(crate) fn transpose(image: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(image.height(), image.width(), |x, y| *image.get_pixel(y, x))
}

fn color_changed(a: &[u8], b: &[u8], threshold: u8) -> bool {
    (0..3).any(|channel| a[channel].abs_diff(b[channel]) > threshold)
}

// Excel can fade both overlay scrollbars between accepted frames. The
// horizontal thumb is just above the sheet tabs, not at the very bottom.
// Only forgive changes confined to long, narrow, dense strips. Real motion
// in even a small part of the worksheet must still go through alignment.
pub(super) fn scrollbar_change(a: &RgbaImage, b: &RgbaImage) -> bool {
    let (w, h) = a.dimensions();
    if w < 96 || h < 96 || b.dimensions() != (w, h) {
        return false;
    }
    struct Strip {
        x: std::ops::Range<u32>,
        y: std::ops::Range<u32>,
        pixels: u32,
    }
    impl Strip {
        fn fits(&self, horizontal: bool) -> bool {
            if self.pixels == 0 {
                return true;
            }
            let (width, height) = (self.x.end - self.x.start, self.y.end - self.y.start);
            let (length, depth) = if horizontal {
                (width, height)
            } else {
                (height, width)
            };
            (3..=28).contains(&depth)
                && length >= 64.max(depth * 5)
                && self.pixels * 4 >= length * depth * 3
        }
    }
    let empty = || Strip {
        x: w..0,
        y: h..0,
        pixels: 0,
    };
    let mut horizontal = empty();
    let mut vertical = empty();
    let stride = w as usize * 4;
    for (y, (a, b)) in a
        .chunks_exact(stride)
        .zip(b.chunks_exact(stride))
        .enumerate()
    {
        if a == b {
            continue;
        }
        let y = y as u32;
        let mut first = w;
        let mut last = 0;
        let mut count = 0;
        for (x, (p, q)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
            if color_changed(p, q, 14) {
                first = first.min(x as u32);
                last = x as u32 + 1;
                count += 1;
            }
        }
        if count == 0 {
            continue;
        }
        let strip = if count >= 48 && y >= h * 3 / 4 {
            &mut horizontal
        } else if first >= w * 3 / 4 && last - first <= 28 {
            &mut vertical
        } else {
            return false;
        };
        strip.x.start = strip.x.start.min(first);
        strip.x.end = strip.x.end.max(last);
        strip.y.start = strip.y.start.min(y);
        strip.y.end = y + 1;
        strip.pixels += count;
    }
    horizontal.pixels + vertical.pixels > 0 && horizontal.fits(true) && vertical.fits(false)
}

pub(super) fn motion_rows(previous: &RgbaImage, next: &RgbaImage) -> Vec<u32> {
    let width = next.width() as usize;
    let stride = width * 4;
    let mut rows = Vec::new();
    for (y, (a, b)) in previous
        .chunks_exact(stride)
        .zip(next.chunks_exact(stride))
        .enumerate()
    {
        if a == b {
            continue;
        }
        let mut edge_count = 0;
        let mut first = width;
        let mut last = 0;
        for x in 2..width {
            if edge_count != 0 && x - last < 6 {
                continue;
            }
            let i = x * 4;
            if color_changed(&a[i..], &b[i..], 16)
                && (color_changed(&a[i..], &a[i - 8..], 20)
                    || color_changed(&b[i..], &b[i - 8..], 20))
            {
                edge_count += 1;
                first = first.min(x);
                last = x;
            }
        }
        // A caret or scrollbar thumb only contributes a few isolated edges.
        if edge_count >= 5 && last.saturating_sub(first) >= (width / 12).max(12) {
            rows.push(y as u32);
        }
    }
    rows
}

pub(super) fn match_rows(
    previous: &RgbaImage,
    next: &RgbaImage,
    rows: &[u32],
    direction: Option<i32>,
) -> Option<i32> {
    if rows.is_empty() {
        return None;
    }
    // Focus on rows with moving detail. A worksheet's repeating grid and
    // empty rows can otherwise bury the shift visible in its column letters.
    let height = rows.len().clamp(32, 96);
    let focus = |image: &RgbaImage| {
        RgbaImage::from_fn(image.width(), height as u32, |x, y| {
            let source_y = rows[y as usize * (rows.len() - 1) / (height - 1)];
            *image.get_pixel(x, source_y)
        })
    };
    match_offset(&focus(previous), &focus(next), Axis::Horizontal, direction)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(x: u32, y: u32) -> image::Rgba<u8> {
        let seed = x
            .wrapping_mul(1973)
            .wrapping_add(y * 9277)
            .wrapping_mul(26699);
        image::Rgba([
            (seed % 251) as u8,
            ((seed >> 8) % 251) as u8,
            ((seed >> 16) % 251) as u8,
            255,
        ])
    }

    #[test]
    fn scrollbar_fade_between_window_steps_is_not_page_motion() {
        let before = RgbaImage::from_fn(240, 560, pixel);
        let mut after = before.clone();
        for y in 546..556 {
            for x in 22..154 {
                after.put_pixel(x, y, image::Rgba([60, 60, 60, 255]));
            }
        }
        let window = Stitcher::panorama(before.clone(), true);
        let region = Stitcher::panorama(before.clone(), false);
        assert!(!settled_pan_frames(&before, &after));
        assert!(
            window
                .verify_pan_anchor(&after, PanSample::default())
                .is_ok()
        );
        assert!(
            region
                .verify_pan_anchor(&after, PanSample::default())
                .is_err()
        );
        let moved = PanSample {
            scrollbar: Some(0.05),
            ..Default::default()
        };
        assert!(window.verify_pan_anchor(&after, moved).is_err());
        let shifted = RgbaImage::from_fn(240, 560, |x, y| pixel(x + 8, y));
        assert!(
            window
                .verify_pan_anchor(&shifted, PanSample::default())
                .is_err()
        );
    }

    #[test]
    fn pans_in_both_directions_and_revisits_without_duplication() {
        let frame = |x| RgbaImage::from_fn(240, 96, |col, y| pixel(x + col, y));
        let mut capture = Stitcher::panorama(frame(150), false);
        assert!(!capture.observe_window(frame(150)).unwrap());
        assert!(capture.observe_window(frame(240)).unwrap());
        let accepted = capture.image.clone();
        assert!(!capture.observe_window(frame(180)).unwrap());
        assert_eq!(capture.image, accepted);
        for x in [80, 20] {
            assert!(capture.observe_window(frame(x)).unwrap());
        }
        for x in [120, 220] {
            assert!(!capture.observe_window(frame(x)).unwrap());
        }
        assert!(capture.observe_window(frame(320)).unwrap());
        assert_eq!(capture.sections, 5);
        assert_eq!(
            capture.image,
            RgbaImage::from_fn(540, 96, |x, y| pixel(x + 20, y))
        );
    }

    #[test]
    fn whole_window_panorama_excludes_fixed_chrome() {
        let frame = |offset| {
            RgbaImage::from_fn(300, 180, |x, y| {
                if (36..288).contains(&x) && (42..160).contains(&y) {
                    pixel(x - 36 + offset, y - 42)
                } else {
                    image::Rgba([40, 43, 48, 255])
                }
            })
        };
        let mut capture = Stitcher::panorama(frame(0), true);
        for x in [100, 210] {
            assert!(capture.observe_window(frame(x)).unwrap());
        }
        assert_eq!(capture.image, RgbaImage::from_fn(462, 118, pixel));
    }

    #[test]
    fn ambiguous_repeating_columns_leave_the_image_unchanged() {
        let frame = |offset| RgbaImage::from_fn(192, 96, |x, y| pixel((x + offset) % 16, y));
        let original = frame(0);
        let mut capture = Stitcher::panorama(original.clone(), false);
        assert!(!capture.observe_window(frame(7)).unwrap());
        assert!(!capture.observe_window(frame(7)).unwrap());
        assert!(capture.needs_overlap());
        assert_eq!(capture.image, original);
        assert_eq!(capture.sections, 1);
    }

    // A spreadsheet can scroll by whole columns while the regular grid stays
    // in exactly the same place. The small column headings carry the motion.
    fn worksheet_pixel(x: u32, y: u32) -> image::Rgba<u8> {
        let col = x / 80;
        let within_col = x % 80;
        let ink = if within_col == 79 || y % 24 == 23 {
            216
        } else if (32..48).contains(&within_col) && (6..11).contains(&y) {
            let bit = (within_col - 32) / 2 + (y - 6) / 2;
            if (col.wrapping_mul(1777) >> (bit % 10)) & 1 == 1 {
                28
            } else {
                243
            }
        } else if y < 24 {
            243
        } else {
            255
        };
        image::Rgba([ink, ink, ink, 255])
    }

    #[test]
    fn aligns_spreadsheet_columns_from_the_headers_on_a_sparse_sheet() {
        let frame = |offset| RgbaImage::from_fn(1280, 768, |x, y| worksheet_pixel(x + offset, y));
        let first = frame(0);
        let next = frame(320);
        assert!(super::super::similar_frame(&first, &next));
        {
            assert!(!settled_pan_frames(&first, &next));
            let mut auto = Stitcher::panorama(first.clone(), false);
            assert!(
                auto.observe_pan_step(&next, PanSample::default(), ScrollDirection::Right)
                    .unwrap()
            );
            assert_eq!(auto.image, RgbaImage::from_fn(1600, 768, worksheet_pixel));
        }
        let mut capture = Stitcher::panorama(first, false);
        assert!(capture.observe_window(next).unwrap());
        assert_eq!(
            capture.image,
            RgbaImage::from_fn(1600, 768, worksheet_pixel)
        );
    }

    #[test]
    fn moving_only_the_scrollbar_does_not_count_as_horizontal_content() {
        let frame = |left| {
            RgbaImage::from_fn(1280, 768, |x, y| {
                if y >= 756 {
                    let shade = if (left..left + 270).contains(&x) {
                        140
                    } else {
                        235
                    };
                    image::Rgba([shade, shade, shade, 255])
                } else {
                    worksheet_pixel(x, y)
                }
            })
        };
        let first = frame(0);
        let mut capture = Stitcher::panorama(first.clone(), false);
        assert!(!capture.observe_window(frame(200)).unwrap());
        assert!(!capture.observe_window(frame(200)).unwrap());
        assert_eq!(capture.image, first);
    }

    #[test]
    fn scrollbar_position_resolves_direction_before_the_pan_gesture() {
        let frame = |offset| RgbaImage::from_fn(132, 96, |x, y| pixel((x + offset) % 104, y));
        let mut fallback = Stitcher::panorama(frame(0), false);
        assert!(!fallback.observe_window(frame(40)).unwrap());
        assert!(!fallback.observe_window(frame(40)).unwrap());
        assert!(fallback.needs_overlap());

        for scrollbar in [Some(0.2), None] {
            let mut capture = Stitcher::panorama(frame(0), false);
            let gesture = if scrollbar.is_some() { -80 } else { 80 };
            assert!(
                capture
                    .observe(
                        frame(40),
                        PanSample {
                            scrollbar,
                            gesture,
                            ..Default::default()
                        }
                    )
                    .unwrap()
            );
            assert_eq!(
                capture.image,
                RgbaImage::from_fn(172, 96, |x, y| pixel(x % 104, y))
            );
        }
    }

    #[test]
    fn scrollbar_movement_alone_cannot_stitch_identical_frames() {
        let frame = RgbaImage::from_fn(128, 64, pixel);
        let mut capture = Stitcher::panorama(frame.clone(), false);
        let pan = PanSample {
            scrollbar: Some(-0.2),
            gesture: 80,
            ..Default::default()
        };
        assert!(!capture.observe(frame.clone(), pan).unwrap());
        assert!(!capture.observe(frame.clone(), pan).unwrap());
        assert!(capture.needs_overlap());
        assert_eq!(capture.image, frame);
    }

    #[test]
    fn vertical_drift_preserves_the_preview_and_resumes_on_the_original_rows() {
        let frame = |x, y| RgbaImage::from_fn(240, 120, |col, row| pixel(x + col, y + row));
        for native in [false, true] {
            let mut capture = Stitcher::panorama(frame(0, 40), false);
            assert!(capture.observe_window(frame(80, 40)).unwrap());
            let accepted = capture.image.clone();
            for (dy, delta) in [(18, -0.1), (64, 0.2)] {
                // A native vertical position also catches mixed movement in
                // either direction, even if frozen headings still align.
                let drift = frame(if native { 130 } else { 80 }, dy);
                let pan = PanSample {
                    vertical_scrollbar: native.then_some(delta),
                    ..Default::default()
                };
                for _ in 0..2 {
                    assert!(!capture.observe(drift.clone(), pan).unwrap());
                    assert!(capture.panorama_off_axis());
                    assert_eq!(capture.image, accepted);
                }
            }
            assert!(capture.observe_window(frame(160, 40)).unwrap());
            assert!(!capture.panorama_off_axis());
            assert_eq!(
                capture.image,
                RgbaImage::from_fn(400, 120, |x, y| pixel(x, y + 40))
            );
        }
    }

    #[test]
    fn auto_scroll_checks_the_anchor_and_each_step_in_both_directions() {
        let frame = |x| RgbaImage::from_fn(240, 120, |col, row| pixel(x + col, row));
        let start = frame(100);
        let mut capture = Stitcher::panorama(start.clone(), false);
        let pan = PanSample::default();
        assert!(capture.verify_pan_anchor(&start, pan).is_ok());
        assert!(capture.verify_pan_anchor(&frame(160), pan).is_err());
        assert!(!settled_pan_frames(&start, &frame(160)));
        assert!(settled_pan_frames(&start, &start));
        for unexpected in [&start, &frame(40), &frame(245), &frame(380)] {
            assert!(
                capture
                    .observe_pan_step(unexpected, pan, ScrollDirection::Right)
                    .is_err()
            );
            assert_eq!(capture.image, start);
        }
        assert!(
            capture
                .observe_pan_step(&frame(160), pan, ScrollDirection::Right)
                .unwrap()
        );
        assert!(
            !capture
                .observe_pan_step(&start, pan, ScrollDirection::Left)
                .unwrap()
        );
        assert!(capture.verify_pan_anchor(&start, pan).is_ok());
        assert!(
            capture
                .observe_pan_step(&frame(40), pan, ScrollDirection::Left)
                .unwrap()
        );
        assert_eq!(capture.sections, 3);
        assert_eq!(
            capture.image,
            RgbaImage::from_fn(360, 120, |x, y| pixel(x + 40, y))
        );
    }

    #[test]
    fn auto_scroll_starts_from_the_live_view_and_preserves_matched_sections() {
        let frame = |x| RgbaImage::from_fn(240, 120, |col, row| pixel(x + col, row));
        let mut capture = Stitcher::panorama(frame(0), false);
        let before = PanSample {
            scrollbar: Some(0.02),
            ..Default::default()
        };
        let after = PanSample {
            scrollbar: Some(0.05),
            ..Default::default()
        };
        capture.prepare_pan_step(&frame(50), before).unwrap();
        assert_eq!(capture.image, frame(50));
        assert!(before.same_scroll_position(before));
        assert!(!before.same_scroll_position(after));
        assert!(
            capture
                .observe_pan_step(&frame(110), after, ScrollDirection::Right)
                .unwrap()
        );
        let accepted = capture.image.clone();
        assert!(capture.prepare_pan_step(&frame(170), after).is_err());
        assert_eq!(capture.image, accepted);
    }

    #[test]
    fn vertical_auto_scroll_keeps_row_order_and_stops_on_horizontal_drift() {
        let frame = |y| RgbaImage::from_fn(144, 216, |col, row| pixel(col, row + y));
        let mut capture = Stitcher::panorama(transpose(&frame(100)), false);
        let pan = |vertical, horizontal| {
            PanSample {
                scrollbar: Some(horizontal),
                vertical_scrollbar: Some(vertical),
                bottom_on_retry: false,
                gesture: 0,
            }
            .transposed()
        };
        assert!(
            capture
                .observe_pan_step(&transpose(&frame(155)), pan(0.2, 0.), ScrollDirection::Down)
                .unwrap()
        );
        let accepted = capture.image.clone();
        assert!(
            capture
                .observe_pan_step(
                    &transpose(&frame(175)),
                    pan(0.3, 0.1),
                    ScrollDirection::Down
                )
                .is_err()
        );
        assert_eq!(capture.image, accepted);
        assert!(
            !capture
                .observe_pan_step(&transpose(&frame(100)), pan(0., 0.), ScrollDirection::Up)
                .unwrap()
        );
        assert!(
            capture
                .observe_pan_step(&transpose(&frame(45)), pan(-0.2, 0.), ScrollDirection::Up)
                .unwrap()
        );
        assert_eq!(
            transpose(&capture.image),
            RgbaImage::from_fn(144, 326, |x, y| pixel(x, y + 45))
        );
    }
}
