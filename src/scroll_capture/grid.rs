//! Two-dimensional capture of a single rectangular viewport. Movement is
//! measured in source pixels. A wheel event is never a unit of distance.
#[cfg(test)]
mod tests;
use super::edges::StationaryRows;
use super::{FixedEdges, JoinError, ScrollDirection, Stitcher, panorama, similar_frame};
use ScrollDirection::{Down, Left, Right};
use image::{RgbaImage, imageops};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GridConfig {
    pub edges: FixedEdges,
}

impl GridConfig {
    pub fn validate(self, view: (u32, u32)) -> Result<(), &'static str> {
        let (body_w, body_h) = self.edges.body(view);
        if body_w < 96 || body_h < 96 {
            return Err("Leave at least 96 × 96 moving pixels inside the guides.");
        }
        check_size(view)
    }

    // A macOS overlay thumb can straddle a marked boundary. Manual input
    // can also arrive mid-animation, before the thumb is fully visible.
    // Let the latest viewport settle, then check its direction and overlap
    // against the last accepted frame in join_grid as usual.
    pub(crate) fn clear_view(
        self,
        mut view: RgbaImage,
        manual: bool,
        mut sample: impl FnMut() -> Result<RgbaImage, String>,
        mut wait: impl FnMut(Duration),
        stopped: impl Fn() -> bool,
    ) -> Result<Option<RgbaImage>, String> {
        let mut covered = self.has_thumb(&view);
        if !manual && !covered {
            return Ok(Some(view));
        }
        // Count stationary paints, not time since the first scroll event.
        // A keystroke near the deadline gives Excel a new fade animation.
        let mut stationary = 0;
        for _ in 0..32 {
            // auto_step checks the same stop flag after sampling. Return
            // promptly without converting Pause or Finish into an error.
            if stopped() {
                return Ok(Some(view));
            }
            wait(Duration::from_millis(120));
            if stopped() {
                return Ok(Some(view));
            }
            let next = sample()?;
            if view.dimensions() != next.dimensions() {
                return Err("The capture area changed size. Start a new panorama.".into());
            }
            // Never fall back to the first, obscured sample when Excel
            // moves again. Require two clean paints of the same position.
            let next_covered = self.has_thumb(&next);
            if covered == next_covered
                && similar_frame(&view, &next)
                && !panorama::scrollbar_change(&view, &next)
            {
                stationary += 1;
                // Keep permanent scrollbars and stationary document graphics.
                if !covered || stationary >= 16 {
                    return Ok(Some(next));
                }
            } else {
                stationary = 0;
            }
            covered = next_covered;
            view = next;
        }
        // Relinquish the worker during a long gesture. Do not add an
        // unsettled frame to the panorama just because the timer expired.
        Ok(None)
    }

    fn has_thumb(self, image: &RgbaImage) -> bool {
        let (w, h) = image.dimensions();
        // Look near the moving area's right and bottom edges, including
        // the region just outside a guide (above Excel's worksheet tabs).
        let strip = |length: u32, edge: u32, margin: u32, vertical: bool| {
            let color = |x, y| {
                if vertical {
                    image.get_pixel(y, x)
                } else {
                    image.get_pixel(x, y)
                }
            };
            let boundary = edge.saturating_sub(margin);
            for y in (boundary.saturating_sub(36)..(boundary + 36).min(edge)).step_by(2) {
                let mut run = 0;
                let mut tone: u8 = 0;
                for x in (0..length).step_by(4) {
                    let p = color(x, y);
                    let gray = (70..=211).contains(&p[1])
                        && p[0].abs_diff(p[1]) <= 15
                        && p[2].abs_diff(p[1]) <= 15;
                    if !gray || run == 0 || tone.abs_diff(p[1]) > 12 {
                        run = 0;
                        tone = p[1];
                    }
                    if !gray {
                        continue;
                    }
                    run += 1;
                    if run < 16 || run % 8 != 0 {
                        continue;
                    }
                    let center = x - 32;
                    let same = |row| color(center, row)[1].abs_diff(tone) <= 16;
                    let mut lo = y;
                    let mut hi = y + 1;
                    while lo > 0 && y - lo < 29 && same(lo - 1) {
                        lo -= 1;
                    }
                    while hi < edge && hi - lo <= 28 && same(hi) {
                        hi += 1;
                    }
                    if (4..=28).contains(&(hi - lo)) && (lo > 0 || hi < edge) {
                        return true;
                    }
                }
            }
            false
        };
        strip(w, h, self.edges.bottom, false) || strip(h, w, self.edges.right, true)
    }
}

fn check_size(size: (u32, u32)) -> Result<(), &'static str> {
    if size.0 > 32_768 || size.1 > 32_768 || area(size) > 100_000_000 {
        return Err(
            "Panorama size limit reached. Keep the current area or restart with a smaller selection.",
        );
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    SettingWidth,
    Scanning,
    LastPass,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct GridProgress {
    pub direction: Option<ScrollDirection>,
    pub size: (u32, u32),
    pub origin: (i32, u32),
    phase: Phase,
}

impl GridProgress {
    pub fn setting_width(self) -> bool {
        self.phase == Phase::SettingWidth
    }

    pub fn last_pass(self) -> bool {
        self.phase == Phase::LastPass && self.direction.is_some()
    }
}

#[derive(Clone)]
pub(super) struct Grid {
    config: GridConfig,
    // A sweep starts at the outer edge. Its next downward move must still
    // overlap the last full-width strip, even if the app snaps to whole cells.
    row_y: u32,
    sweep: ScrollDirection,
    progress: GridProgress,
    // Each scan line has one contiguous interval of accepted moving pixels.
    // Keep the previous pixels at every seam, including when reversing.
    spans: Vec<(u32, u32)>,
    filled: u64,
    complete_height: u32,
    // Only the part of a marked band that stayed still for the *entire*
    // first sweep can be a toolbar rather than scrolling column labels.
    stationary: StationaryRows,
}

fn area((w, h): (u32, u32)) -> u64 {
    u64::from(w) * u64::from(h)
}

impl Grid {
    fn new(config: GridConfig, view: (u32, u32)) -> Self {
        let edges = config.edges;
        Self {
            config,
            spans: vec![(edges.left, view.0 - edges.right); view.1 as usize],
            row_y: 0,
            sweep: Right,
            filled: area(view),
            complete_height: view.1,
            stationary: StationaryRows::new(edges.top, edges.bottom),
            progress: GridProgress {
                direction: Some(Right),
                phase: Phase::SettingWidth,
                size: view,
                origin: (0, 0),
            },
        }
    }

    fn reverse(&self) -> ScrollDirection {
        if self.sweep == Right { Left } else { Right }
    }

    // A one-pixel difference between a frozen display and a live region can
    // accumulate across a sweep. At the physical edge there is no extra
    // column to scroll. Check the actual pixels in the previous complete
    // strip before correcting the offset. Never fill a gap by rounding.
    fn edge_delta(&self, image: &RgbaImage, frame: &RgbaImage, measured: i32) -> i32 {
        let p = self.progress;
        if p.setting_width() || !matches!(p.direction, Some(Left | Right)) {
            return measured;
        }
        let edge = if self.sweep == Left {
            0
        } else {
            image.width() - frame.width()
        };
        let expected = edge as i32 - p.origin.0;
        if expected == measured
            || expected.abs_diff(measured) > 4
            || expected.signum() != measured.signum()
        {
            return measured;
        }
        let e = self.config.edges;
        let end = self.complete_height.saturating_sub(p.origin.1 + e.bottom);
        let mut matches = 0;
        let mut differences = 0;
        // Exclude frozen panes and blank pixels. Only count detail that
        // actually distinguishes the two possible positions.
        for y in (e.top..end).step_by(3) {
            for x in (e.left + 4..frame.width() - e.right - 4).step_by(3) {
                let sample = frame.get_pixel(x, y);
                let aligned = image.get_pixel(edge + x, p.origin.1 + y);
                let other = image.get_pixel(
                    (edge as i32 + x as i32 + measured - expected) as u32,
                    p.origin.1 + y,
                );
                if (0..3).any(|i| aligned[i].abs_diff(other[i]) > 32) {
                    if (0..3).all(|i| aligned[i].abs_diff(sample[i]) <= 12) {
                        matches += 1;
                    } else {
                        differences += 1;
                    }
                }
            }
        }
        if matches >= 32 && matches > differences * 4 {
            expected
        } else {
            measured
        }
    }

    fn next(&self, view: (u32, u32), delta: i32) -> Result<GridProgress, JoinError> {
        let mut p = self.progress;
        let (mut x, mut y) = p.origin;
        let end_x = (p.size.0 - view.0) as i32;
        let moving_height = self.config.edges.body(view).1;
        if p.setting_width() {
            x += delta;
            p.size.0 = view.0 + x as u32;
        } else if p.direction == Some(Down) {
            y += delta as u32;
            if y - self.row_y > moving_height {
                return Err(JoinError::Overlap(
                    "Scroll up a little to overlap the previous strip.",
                ));
            }
            p.size.1 = view.1 + y;
            // Turn after 1/4 of the moving height to leave overlap for
            // another step even when a spreadsheet snaps to a whole row.
            if end_x > 0 && y - self.row_y >= moving_height.div_ceil(4) {
                p.direction = Some(self.reverse());
            }
        } else {
            x += delta;
            if (self.sweep == Right && x >= end_x) || (self.sweep == Left && x <= 0) {
                p.direction = (!p.last_pass()).then_some(Down);
            }
        }
        check_size(p.size)?;
        p.origin = (x, y);
        Ok(p)
    }

    // The first sweep grows only in width. Once the right edge is set,
    // only the height can grow. Move fixed strips to the new outside edge
    // in place so each new row doesn't require copying the whole panorama.
    fn grow(&mut self, image: &mut RgbaImage, size: (u32, u32)) -> Result<(), JoinError> {
        let (w, h) = image.dimensions();
        if size == (w, h) {
            return Ok(());
        }
        let mut pixels = std::mem::take(image).into_raw();
        let len = (area(size) * 4) as usize;
        let extra = len - pixels.len();
        if !super::reserve_growth(&mut pixels, extra) {
            *image = RgbaImage::from_raw(w, h, pixels).unwrap();
            return Err("Not enough memory to extend the panorama.".into());
        }
        pixels.resize(len, 0);
        let edges = self.config.edges;
        let (width, height) = size;
        if w != width {
            debug_assert_eq!(height, h);
            let right = edges.right as usize * 4;
            let stride = w as usize * 4;
            let new_stride = width as usize * 4;
            for row in (0..h as usize).rev() {
                let start = row * stride;
                let split = start + stride - right;
                let dest = row * new_stride;
                pixels.copy_within(split..start + stride, dest + new_stride - right);
                pixels.copy_within(start..split, dest);
                // place() immediately fills the entire new vertical strip.
            }
        } else {
            let footer = (h - edges.bottom) as usize;
            let new_footer = (height - edges.bottom) as usize;
            let stride = w as usize * 4;
            pixels.copy_within(footer * stride..h as usize * stride, new_footer * stride);
            pixels[footer * stride..new_footer * stride].fill(0);
            self.spans.resize(height as usize, (0, 0));
            self.spans.copy_within(footer..h as usize, new_footer);
            self.spans[footer..new_footer].fill((0, 0));
        }
        *image = RgbaImage::from_raw(width, height, pixels).unwrap();
        Ok(())
    }

    fn place(&mut self, target: &mut RgbaImage, frame: &RgbaImage, next: GridProgress) {
        let (x, y) = next.origin;
        let (width, height) = next.size;
        let FixedEdges {
            left,
            right,
            top,
            bottom,
        } = self.config.edges;
        let end_y = (frame.height() + y).min(height) - bottom;
        let old_end = (frame.height() + self.progress.origin.1).min(height) - bottom;
        // Downward steps also reveal new row labels, even at the far right.
        if old_end < end_y {
            for (source, dest, len) in [(0, 0, left), (frame.width() - right, width - right, right)]
            {
                if len > 0 {
                    let labels =
                        imageops::crop_imm(frame, source, old_end - y, len, end_y - old_end);
                    imageops::replace(target, &*labels, i64::from(dest), i64::from(old_end));
                    self.filled += area((len, end_y - old_end));
                }
            }
        }
        let start = left + x.max(0) as u32;
        let end = width.min((x + frame.width() as i32) as u32) - right;
        let start_y = if y == 0 { 0 } else { y + top };
        // Top and bottom follow the first horizontal sweep only. All four
        // corners stay at their original values throughout the capture.
        let footer = if y == 0 { height - bottom } else { height };
        for row in (start_y..end_y).chain(footer..height) {
            let (a, b) = &mut self.spans[row as usize];
            let (from, to) = if *a == *b {
                *a = start;
                *b = end;
                (start, end)
            } else if start < *a {
                let old = *a;
                *a = start;
                (start, old)
            } else if end > *b {
                let old = *b;
                *b = end;
                (old, end)
            } else {
                continue;
            };
            let dst = ((row * width + from) * 4) as usize;
            let source_x = (from as i32 - x) as u32;
            let source_y = if row >= footer {
                frame.height() - (height - row)
            } else {
                row - y
            };
            let src = ((source_y * frame.width() + source_x) * 4) as usize;
            let bytes = ((to - from) * 4) as usize;
            target.as_mut()[dst..dst + bytes].copy_from_slice(&frame.as_raw()[src..src + bytes]);
            self.filled += u64::from(to - from);
        }
        if self.progress.direction == Some(Down)
            && let Some(dir @ (Left | Right)) = next.direction
        {
            self.row_y = y;
            self.sweep = dir;
        }
        if width == frame.width() {
            self.row_y = y;
        }
        debug_assert!(next.direction.is_some() || self.filled == area(next.size));
        if self.filled == area(next.size) {
            self.complete_height = height;
        }
        self.progress = next;
    }
}

impl Stitcher {
    pub(super) fn same_grid_view(&self, frame: &RgbaImage) -> bool {
        similar_frame(&self.last, frame) || panorama::scrollbar_change(&self.last, frame)
    }

    pub(crate) fn grid(image: RgbaImage, config: GridConfig) -> Self {
        let view = image.dimensions();
        debug_assert!(config.validate(view).is_ok());
        Self {
            grid: Some(Grid::new(config, view)),
            window_size: Some(view),
            preserve_bounds: true,
            ..Self::new(image)
        }
    }

    pub(super) fn grid_edges(&self) -> Option<FixedEdges> {
        self.grid.as_ref().map(|g| g.config.edges)
    }
    pub(crate) fn grid_progress(&self) -> Option<GridProgress> {
        self.grid.as_ref().map(|grid| grid.progress)
    }

    /// If the last pass cannot be completed, the user can explicitly
    /// keep the last full rectangle. Move the original footer back too.
    pub(super) fn into_flat_image(self) -> RgbaImage {
        let Some(grid) = self.grid else {
            return self.image;
        };
        let (width, height) = self.image.dimensions();
        let keep = grid.complete_height;
        if height == keep {
            return self.image;
        }
        let mut pixels = self.image.into_raw();
        let stride = width as usize * 4;
        let footer = grid.config.edges.bottom;
        pixels.copy_within(
            (height - footer) as usize * stride..,
            (keep - footer) as usize * stride,
        );
        pixels.truncate(keep as usize * stride);
        RgbaImage::from_raw(width, keep, pixels).unwrap()
    }

    /// Set the right boundary, or lock the bottom and finish the current
    /// strip. No further downward input is allowed after Finish.
    pub(crate) fn mark_grid_edge(&mut self) {
        let grid = self.grid.as_mut().expect("panorama capture");
        if grid.progress.setting_width() {
            let edges = grid.config.edges;
            let extra = grid.progress.size.0 - self.last.width();
            if extra > 0 {
                grid.stationary.widen(
                    &mut self.image,
                    edges.left..self.last.width() - edges.right,
                    0,
                    extra,
                );
            }
            grid.progress.phase = Phase::Scanning;
            grid.progress.direction = Some(Down);
        } else {
            grid.progress.phase = Phase::LastPass;
            if grid.filled == area(grid.progress.size) {
                grid.progress.direction = None;
            } else if grid.progress.direction == Some(Down) {
                grid.sweep = grid.reverse();
                grid.progress.direction = Some(grid.sweep);
            }
        }
    }

    pub(crate) fn grid_step(&mut self, frame: &RgbaImage) -> Result<bool, String> {
        let result = self.join_grid(frame);
        self.missing_overlap = matches!(result, Err(JoinError::Overlap(_)));
        result.map_err(Into::into)
    }

    pub(super) fn join_grid(&mut self, frame: &RgbaImage) -> Result<bool, JoinError> {
        if self.same_grid_view(frame) {
            return Ok(false);
        }
        let grid = self.grid.as_mut().expect("grid capture");
        let Some(direction) = grid.progress.direction else {
            return Ok(false);
        };
        // Along each axis, remove only its stationary band. The other band's
        // row numbers or column letters are valuable evidence on sparse sheets.
        fn focus(
            image: &RgbaImage,
            edges: FixedEdges,
            direction: ScrollDirection,
        ) -> std::borrow::Cow<'_, RgbaImage> {
            let (w, h) = image.dimensions();
            let (bw, bh) = edges.body((w, h));
            if direction.horizontal() && bw == w {
                return std::borrow::Cow::Borrowed(image);
            }
            std::borrow::Cow::Owned(if direction.horizontal() {
                imageops::crop_imm(image, edges.left, 0, bw, h).to_image()
            } else {
                RgbaImage::from_fn(bh, w, |x, y| *image.get_pixel(y, x + edges.top))
            })
        }
        let a = focus(&self.last, grid.config.edges, direction);
        let b = focus(frame, grid.config.edges, direction);
        let rows = panorama::motion_rows(&a, &b);
        let measured = panorama::match_rows(&a, &b, &rows, None);
        // Both matching crops can be viewport-sized. Release them before growth.
        drop((a, b));
        // Excel repaints the selection border when a different cell is
        // focused. A stationary sheet is not a lost overlap.
        if measured == Some(0) {
            return Ok(false);
        }
        let delta = measured
            .filter(|shift| shift.signum() == direction.sign())
            .ok_or(JoinError::Overlap(
                "Return to the previous view. Follow the arrow in small steps.",
            ))?;
        let delta = grid.edge_delta(&self.image, frame, delta);
        let next = grid.next(frame.dimensions(), delta)?;
        let (w, h) = self.image.dimensions();
        grid.grow(&mut self.image, next.size)?;
        if next.size.0 > w {
            self.joins[0].push(w - grid.config.edges.right);
        }
        if next.size.1 > h {
            self.joins[1].push(h - grid.config.edges.bottom);
        }
        grid.place(&mut self.image, frame, next);
        if next.setting_width() {
            let columns = grid.config.edges.left..frame.width() - grid.config.edges.right;
            grid.stationary.observe(&self.last, frame, columns);
        }
        self.last.clone_from(frame);
        self.sections += 1;
        Ok(true)
    }
}
