//! Guided scrolling capture. Failed or ambiguous matches never modify accepted pixels.
use image::RgbaImage;

// A window can cast a thin shadow onto the outermost document pixels.
// Place seams inside the matched overlap so that edge is included only once.
const JOIN_INSET: u32 = 2;

mod automatic;
pub(crate) use automatic::ScrollSpeed;
mod edges;
pub(crate) use edges::{FixedBands, FixedEdges};
mod grid;
pub(crate) use grid::{GridConfig, GridProgress};
#[cfg(test)]
mod multi_pane_tests;
mod panorama;
#[cfg(test)]
mod robustness_tests;
mod strips;
mod window;
pub(crate) use panorama::PanSample;
pub(crate) use panorama::{ScrollDirection, settled_pan_frames, transpose};

// Losing overlap is recoverable while the user is scrolling. A capture
// failure or an image-size limit must still stop collection immediately.
#[derive(Debug)]
enum JoinError {
    Overlap(&'static str),
    Stop(String),
}

impl From<String> for JoinError {
    fn from(message: String) -> Self {
        Self::Stop(message)
    }
}

impl From<&str> for JoinError {
    fn from(message: &str) -> Self {
        Self::Stop(message.to_owned())
    }
}

impl From<JoinError> for String {
    fn from(error: JoinError) -> Self {
        match error {
            JoinError::Overlap(message) => message.to_owned(),
            JoinError::Stop(message) => message,
        }
    }
}

#[derive(Clone)]
pub struct Stitcher {
    pub(crate) bands: Option<FixedBands>,
    pub(crate) speed: ScrollSpeed,
    // Also applies to late frames after Pause, Manual or Done.
    pub(crate) one_way: Option<i32>,
    // The flat buffer moves into strips on the first horizontal extension.
    image: RgbaImage,
    strips: strips::Strips,
    last: RgbaImage,
    pub sections: usize,
    // Source pixels at accepted joins, [columns, rows].
    joins: [Vec<u32>; 2],
    window_size: Option<(u32, u32)>,
    window_area: Option<crate::selection::PixelRect>,
    pending: Option<RgbaImage>,
    missing_overlap: bool,
    preserve_bounds: bool,
    footer_height: u32,
    window_tracks: Option<window::WindowTracks>,
    panorama: Option<panorama::Track>,
    grid: Option<grid::Grid>,
}
impl Stitcher {
    pub fn new(image: RgbaImage) -> Self {
        Self {
            speed: ScrollSpeed::default(),
            bands: None,
            one_way: None,
            last: image.clone(),
            image,
            strips: strips::Strips::default(),
            sections: 1,
            joins: Default::default(),
            window_size: None,
            window_area: None,
            pending: None,
            missing_overlap: false,
            preserve_bounds: false,
            footer_height: 0,
            window_tracks: None,
            panorama: None,
            grid: None,
        }
    }
    pub fn window(image: RgbaImage) -> Self {
        let size = image.dimensions();
        let mut stitch = Self::new(image);
        stitch.window_size = Some(size);
        // Each pane tracks its own last frame. Reuse the outer matching
        // buffer as the reference for detecting new panes.
        let initial = std::mem::take(&mut stitch.last);
        stitch.window_tracks = Some(window::WindowTracks::new(initial));
        stitch
    }
    pub fn region(image: RgbaImage) -> Self {
        let (width, height) = image.dimensions();
        Self {
            preserve_bounds: true,
            window_size: Some((width, height)),
            window_area: Some(crate::selection::PixelRect {
                x: 0,
                y: 0,
                width,
                height,
            }),
            ..Self::new(image)
        }
    }
    pub fn pane_count(&self) -> usize {
        self.window_tracks.as_ref().map_or(0, |window| window.len())
    }
    pub fn needs_overlap(&self) -> bool {
        self.missing_overlap || self.panorama_off_axis()
    }

    /// Collect reliable overlaps while the user scrolls. A changing/animated frame
    /// may fail transiently; report an alignment problem only once it settles.
    pub fn observe_window(&mut self, frame: RgbaImage) -> Result<bool, String> {
        self.observe(frame, PanSample::default())
    }

    pub fn observe_down_step(&mut self, frame: &RgbaImage) -> Result<bool, String> {
        let added = self.join_window(frame)?;
        self.missing_overlap = false;
        Ok(added)
    }

    pub fn observe(&mut self, frame: RgbaImage, pan: PanSample) -> Result<bool, String> {
        if Some(frame.dimensions()) != self.window_size {
            return Err("The window changed size. Finish this capture and start another.".into());
        }
        // A stationary page after a wheel jump can stay unmatched for a
        // while. Never rescore the same pixels on every tick. Panorama may
        // receive an updated direction signal even for identical pixels.
        if self.missing_overlap && self.panorama.is_none() && self.pending.as_ref() == Some(&frame)
        {
            return Ok(false);
        }
        let stable = self
            .pending
            .take()
            .is_some_and(|old| similar_frame(&old, &frame));
        let result = if self.grid.is_some() {
            self.join_grid(&frame)
        } else if self.panorama.is_some() {
            self.join_panorama(&frame, pan, None)
        } else {
            self.join_window(&frame)
        };
        // The overlap checks only borrow this sample. Keep its existing buffer
        // for the next stability check, even when alignment failed.
        self.pending = Some(frame);
        self.missing_overlap = self.preserve_bounds && matches!(result, Err(JoinError::Overlap(_)));
        match result {
            Err(JoinError::Overlap(_)) if self.missing_overlap || !stable => Ok(false),
            other => other.map_err(Into::into),
        }
    }
    fn join_window(&mut self, frame: &RgbaImage) -> Result<bool, JoinError> {
        if let Some(window) = &mut self.window_tracks {
            let added = window.observe(frame, &mut self.image)?;
            self.sections += usize::from(added);
            return Ok(added);
        }
        if let Some(rect) = self.window_area {
            if self.last.dimensions() == frame.dimensions() && similar_frame(&self.last, frame) {
                return Ok(false);
            }
            let next = crop(frame, rect);
            if self.last.dimensions() != frame.dimensions() && similar_frame(&self.last, &next) {
                return Ok(false);
            }
            match self.append(next) {
                Ok(added) => {
                    if added && self.footer_height > 0 {
                        let footer = image::imageops::crop_imm(
                            frame,
                            0,
                            frame.height() - self.footer_height,
                            frame.width(),
                            self.footer_height,
                        )
                        .to_image();
                        let y = self.image.height() - self.footer_height;
                        image::imageops::replace(&mut self.image, &footer, 0, i64::from(y));
                    }
                    return Ok(added);
                }
                // A region can include a PDF toolbar or footer. Locate its
                // moving middle before giving up, retaining the selected width
                // and including fixed edges only once in the final image.
                Err(JoinError::Overlap(_))
                    if self.sections == 1 && self.preserve_bounds && self.bands.is_none() => {}
                Err(error) => return Err(error),
            }
        }
        if similar_frame(&self.last, frame) {
            return Ok(false);
        }
        let regions = moving_regions(&self.last, frame);
        if regions.is_empty() {
            return Ok(false);
        }
        for mut rect in regions {
            if self.preserve_bounds {
                rect.x = 0;
                rect.width = frame.width();
            }
            let mut candidate = Self::new(crop(&self.last, rect));
            if candidate.try_candidate(crop(frame, rect))? {
                if self.preserve_bounds {
                    let footer_height = frame.height() - rect.y - rect.height;
                    let height = rect.y + candidate.image.height() + footer_height;
                    if height > 32_768 || u64::from(height) * u64::from(frame.width()) > 100_000_000
                    {
                        return Err("This capture reached the image size limit. Finish it and start another capture.".into());
                    }
                    let mut joined = RgbaImage::new(frame.width(), height);
                    image::imageops::replace(&mut joined, &self.image, 0, 0);
                    image::imageops::replace(&mut joined, &candidate.image, 0, i64::from(rect.y));
                    let footer = image::imageops::crop_imm(
                        frame,
                        0,
                        rect.y + rect.height,
                        frame.width(),
                        footer_height,
                    )
                    .to_image();
                    image::imageops::replace(
                        &mut joined,
                        &footer,
                        0,
                        i64::from(height - footer_height),
                    );
                    self.image = joined;
                    self.footer_height = footer_height;
                } else {
                    self.image = candidate.image;
                }
                self.last = candidate.last;
                self.sections = candidate.sections;
                let offset = if self.preserve_bounds { rect.y } else { 0 };
                self.joins[1] = candidate.joins[1].iter().map(|y| y + offset).collect();
                self.window_area = Some(rect);
                return Ok(true);
            }
        }
        Err(JoinError::Overlap(
            "Cannot find a reliable overlap. Scroll back a little, then continue down more slowly. Keep at least half the previous content visible.",
        ))
    }
    fn try_candidate(&mut self, next: RgbaImage) -> Result<bool, JoinError> {
        // A small changed patch may be a blinking caret rather than a pane.
        if next.height() < 48 || next.width() < 32 {
            return Ok(false);
        }
        match self.append(next) {
            Err(JoinError::Overlap(_)) => Ok(false),
            result => result,
        }
    }
    fn append(&mut self, next: RgbaImage) -> Result<bool, JoinError> {
        if next.dimensions() != self.last.dimensions() || next.height() < 48 || next.width() < 32 {
            return Err(
                "Keep the window and capture region the same size (at least 32 × 48 pixels)."
                    .into(),
            );
        }
        if self.last == next {
            return Ok(false);
        }
        let Some(added) = match_offset(&self.last, &next, Axis::Vertical, None) else {
            return Err(JoinError::Overlap(
                "Could not align this section. Scroll back a little to overlap the previous view.",
            ));
        };
        let added = added as u32;
        let overlap = next.height() - added;
        let height = self
            .image
            .height()
            .checked_add(added)
            .ok_or("Capture is too tall.")?;
        let size = (next.width(), height);
        let (full_w, full_h) = self.bands.as_ref().map_or(size, |b| b.size(size));
        if crate::document::validate_dimensions(full_w, full_h).is_err() {
            return Err(
                "This capture reached the image size limit. Finish it and start another capture."
                    .into(),
            );
        }
        // Grow the accepted rows in place. Repainting an ever taller
        // image on every wheel notch used to stall the next sample.
        let stride = next.width() as usize * 4;
        let old_height = self.image.height();
        let mut bytes = std::mem::take(&mut self.image).into_raw();
        let extra = added as usize * stride;
        if !reserve_growth(&mut bytes, extra) {
            self.image = RgbaImage::from_raw(next.width(), old_height, bytes).unwrap();
            return Err("Not enough memory. Choose Done to keep the accepted sections.".into());
        }
        let inset = JOIN_INSET.min(overlap / 2);
        let insertion = (old_height - self.footer_height - inset) as usize * stride;
        self.joins[1].push(old_height - self.footer_height);
        bytes.truncate(insertion);
        bytes.extend_from_slice(&next.as_raw()[(overlap - inset) as usize * stride..]);
        // join_window supplies the current fixed footer immediately afterward.
        bytes.resize(height as usize * stride, 0);
        self.image = RgbaImage::from_raw(next.width(), height, bytes).unwrap();
        self.last = next;
        self.sections += 1;
        Ok(true)
    }
}

// Small wheel steps should not reallocate every row. Keep the same bounded
// headroom for vertical and two-dimensional capture, retrying without it on
// memory-constrained systems.
fn reserve_growth(bytes: &mut Vec<u8>, extra: usize) -> bool {
    if bytes.capacity() - bytes.len() >= extra {
        return true;
    }
    let spare = (bytes.len() / 4).min(16 * 1024 * 1024);
    bytes.try_reserve_exact(extra.max(spare)).is_ok()
        || (spare > extra && bytes.try_reserve_exact(extra).is_ok())
}

fn crop(image: &RgbaImage, rect: crate::selection::PixelRect) -> RgbaImage {
    image::imageops::crop_imm(image, rect.x, rect.y, rect.width, rect.height).to_image()
}
fn similar_frame(a: &RgbaImage, b: &RgbaImage) -> bool {
    if a.dimensions() != b.dimensions() {
        return false;
    }
    similar_frame_area(
        a,
        b,
        crate::selection::PixelRect {
            x: 0,
            y: 0,
            width: a.width(),
            height: a.height(),
        },
    )
}
fn similar_frame_area(a: &RgbaImage, b: &RgbaImage, area: crate::selection::PixelRect) -> bool {
    // A pointer highlight can cover more than a few sample points. Treat up to
    // two small, localized changes (its old/new positions) as an idle frame.
    // Otherwise a repeated paragraph can falsely match one whole section below
    // itself when only the pointer moved. Scrolling changes are spread across
    // the viewport; don't advance `last` for ignored changes so tiny scrolls
    // accumulate until they provide enough evidence.
    let mut changed = Vec::new();
    for row in 0..64 {
        for col in 0..64 {
            let x = area.x + col * (area.width - 1) / 63;
            let y = area.y + row * (area.height - 1) / 63;
            if a.get_pixel(x, y).0[..3]
                .iter()
                .zip(&b.get_pixel(x, y).0[..3])
                .any(|(x, y)| x.abs_diff(*y) > 8)
            {
                changed.push((col, row));
                if changed.len() > 128 {
                    return false;
                }
            }
        }
    }
    if changed.len() < 8 {
        return true;
    }
    for _ in 0..2 {
        let Some(&(x, y)) = changed.first() else {
            return true;
        };
        changed.retain(|&(cx, cy)| x.abs_diff(cx) > 6 || y.abs_diff(cy) > 6);
    }
    changed.is_empty()
}
fn moving_regions(a: &RgbaImage, b: &RgbaImage) -> Vec<crate::selection::PixelRect> {
    moving_regions_with_margin(a, b, 8)
}

fn moving_regions_with_margin(
    a: &RgbaImage,
    b: &RgbaImage,
    margin: u32,
) -> Vec<crate::selection::PixelRect> {
    let (w, h) = a.dimensions();
    if b.dimensions() != (w, h) {
        return vec![];
    }
    let mut rows = Vec::new();
    for y in 0..h {
        let mut left = w;
        let mut right = 0;
        let mut count = 0;
        for x in 0..w {
            if a.get_pixel(x, y).0[..3]
                .iter()
                .zip(&b.get_pixel(x, y).0[..3])
                .any(|(a, b)| a.abs_diff(*b) > 12)
            {
                left = left.min(x);
                right = x + 1;
                count += 1;
            }
        }
        // Ignore cursor/caret-sized changes and narrow scrollbars.
        if count > 24.max(w / 100) {
            rows.push((y, left, right));
        }
    }
    if rows.is_empty() {
        return vec![];
    }
    let mut ranges = vec![(0, rows.len())];
    // Window activation can change the title bar. Try excluding isolated edge
    // bands only if the full changed region does not produce a reliable join.
    if let Some(i) = (1..rows.len()).find(|&i| rows[i].0 - rows[i - 1].0 > 16)
        && rows[i - 1].0 - rows[0].0 < h / 4
    {
        ranges.push((i, rows.len()));
    }
    if let Some(i) = (1..rows.len())
        .rev()
        .find(|&i| rows[i].0 - rows[i - 1].0 > 16)
        && rows[rows.len() - 1].0 - rows[i].0 < h / 4
    {
        ranges.push((0, i));
    }
    ranges
        .into_iter()
        .filter_map(|(start, end)| {
            let rows = &rows[start..end];
            let left = rows.iter().map(|r| r.1).min()?;
            let right = rows.iter().map(|r| r.2).max()?;
            let top = rows.first()?.0;
            let bottom = rows.last()?.0 + 1;
            if right - left < 32 || bottom - top < 48 {
                return None;
            }
            let left = left.saturating_sub(margin);
            Some(crate::selection::PixelRect {
                x: left,
                y: top,
                width: (right + margin).min(w) - left,
                height: bottom - top,
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Axis {
    Vertical,
    Horizontal,
}

impl Axis {
    fn dimensions(self, image: &RgbaImage) -> (u32, u32) {
        match self {
            Self::Vertical => image.dimensions(),
            Self::Horizontal => (image.height(), image.width()),
        }
    }

    fn pixel(self, image: &RgbaImage, across: u32, along: u32) -> &image::Rgba<u8> {
        match self {
            Self::Vertical => image.get_pixel(across, along),
            Self::Horizontal => image.get_pixel(along, across),
        }
    }
}

fn match_offset(
    previous: &RgbaImage,
    next: &RgbaImage,
    axis: Axis,
    preferred: Option<i32>,
) -> Option<i32> {
    let both_directions = matches!(axis, Axis::Horizontal);
    let (across, along) = axis.dimensions(next);
    if across < 32 || along < 48 || previous.dimensions() != next.dimensions() {
        return None;
    }
    // A thin strip or blank margin alone cannot establish a join.
    let overlaps = 24.max(along / 4)..along;
    let mut candidates = Vec::with_capacity(overlaps.len() * if both_directions { 2 } else { 1 });
    for overlap in overlaps {
        let shift = (along - overlap) as i32;
        candidates.push((difference(previous, next, axis, overlap), shift));
        if both_directions {
            candidates.push((difference(next, previous, axis, overlap), -shift));
        }
    }
    if both_directions {
        // A focus or selection change can alter colors without moving the page.
        candidates.push((difference(previous, next, axis, along), 0));
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Refine the strongest offsets with real edges to distinguish repeated
    // content and ignore blank areas that otherwise dominate the score.
    if let Some(direction) = preferred {
        // Keep candidates in the indicated direction even if a repeating
        // pattern fills the ordinary shortlist with opposite offsets.
        let hinted: Vec<_> = candidates
            .iter()
            .skip(12)
            .filter(|(_, shift)| shift.signum() == direction)
            .take(6)
            .copied()
            .collect();
        candidates.truncate(12);
        candidates.extend(hinted);
    } else {
        candidates.truncate(12);
    }
    for (cost, shift) in &mut candidates {
        let (earlier, later) = if *shift > 0 {
            (previous, next)
        } else {
            (next, previous)
        };
        *cost = edge_difference(earlier, later, axis, along - shift.unsigned_abs());
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (best_score, best_shift) = candidates[0];
    let hinted = preferred.and_then(|direction| {
        (best_shift != 0)
            .then(|| {
                candidates
                    .iter()
                    .copied()
                    .find(|(cost, shift)| shift.signum() == direction && *cost < best_score + 0.6)
            })
            .flatten()
    });
    let (score, shift) = hinted.unwrap_or((best_score, best_shift));
    let ambiguous = candidates.iter().any(|(cost, other)| {
        shift.abs_diff(*other) > 3
            && *cost < score + 0.6
            && (hinted.is_none() || *other == 0 || other.signum() == shift.signum())
    });
    (score.is_finite() && score <= 12. && !ambiguous).then_some(shift)
}

fn difference(previous: &RgbaImage, next: &RgbaImage, axis: Axis, overlap: u32) -> f64 {
    let mut total = 0u64;
    let mut count = 0u64;
    let (across, along) = axis.dimensions(next);
    // Deterministic spread across the overlap; avoid edges and scrollbars.
    for row in 0..64 {
        let y = row * (overlap - 1) / 63;
        for col in 0..48 {
            let x = (col + 1) * (across - 1) / 49;
            let a = axis.pixel(previous, x, along - overlap + y);
            let b = axis.pixel(next, x, y);
            for c in 0..3 {
                total += u64::from(a[c].abs_diff(b[c]));
                count += 1;
            }
        }
    }
    total as f64 / count as f64
}

fn edge_difference(previous: &RgbaImage, next: &RgbaImage, axis: Axis, overlap: u32) -> f64 {
    let mut total = 0u64;
    let mut count = 0u64;
    let (across, along) = axis.dimensions(next);
    let offset = along - overlap;
    // A dense deterministic grid catches small differences such as PDF line
    // numbers. Flat pixels provide no alignment evidence and get no vote.
    for y in (0..overlap - 2).step_by(3) {
        for x in (2..across - 3).step_by(3) {
            let a = axis.pixel(previous, x, offset + y);
            let b = axis.pixel(next, x, y);
            let edge = |image: &RgbaImage, y, pixel: &image::Rgba<u8>| {
                let right = axis.pixel(image, x + 2, y);
                let below = axis.pixel(image, x, y + 2);
                (0..3).any(|c| pixel[c].abs_diff(right[c]) > 18 || pixel[c].abs_diff(below[c]) > 18)
            };
            if edge(previous, offset + y, a) || edge(next, y, b) {
                for c in 0..3 {
                    total += u64::from(a[c].abs_diff(b[c]));
                    count += 1;
                }
            }
        }
    }
    if count < 48 {
        f64::INFINITY
    } else {
        total as f64 / count as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_highlight_changes_do_not_duplicate_repeated_sections() {
        // Local HTML fixture captured on Retina: repeated text with distinct
        // section numbers. Removing its pointer glow used to append 360 pixels.
        let first = image::load_from_memory(include_bytes!(
            "../tests/fixtures/scroll-repeated-sections.png"
        ))
        .unwrap()
        .into_rgba8();
        let mut idle = first.clone();
        let background = *idle.get_pixel(635, 438);
        for y in 438..555 {
            for x in 635..825 {
                idle.put_pixel(x, y, background);
            }
        }
        let mut stitch = Stitcher::region(first.clone());
        assert!(
            !stitch.observe_window(idle.clone()).unwrap(),
            "a cursor change is not scrolling"
        );
        assert!(!stitch.observe_window(idle.clone()).unwrap());
        let mut moved_pointer = idle.clone();
        for y in 830..890 {
            for x in 1400..1460 {
                moved_pointer.put_pixel(x, y, image::Rgba([255; 4]));
            }
        }
        assert!(!stitch.observe_window(moved_pointer).unwrap());
        assert_eq!(stitch.sections, 1);
        assert_eq!(stitch.image, first);

        // A subsequent real scroll still collects new content, even though the
        // accepted previous frame contains the old cursor highlight.
        let mut page = RgbaImage::from_fn(first.width(), first.height() + 120, |x, y| {
            image::Rgba([(x % 251) as u8, (y % 251) as u8, ((x + y) % 251) as u8, 255])
        });
        image::imageops::replace(&mut page, &idle, 0, 0);
        let next =
            image::imageops::crop_imm(&page, 0, 120, first.width(), first.height()).to_image();
        assert!(stitch.observe_window(next).unwrap());
        assert_eq!(stitch.sections, 2);
        assert_eq!(stitch.image.height(), first.height() + 120);
        assert_eq!(
            image::imageops::crop_imm(&stitch.image, 0, first.height(), first.width(), 120)
                .to_image(),
            image::imageops::crop_imm(&page, 0, first.height(), first.width(), 120).to_image()
        );
    }

    #[test]
    #[ignore = "requires CUA screenshots of the synthetic PDF"]
    fn review_pdf_viewer_frames() {
        let root = std::path::PathBuf::from(std::env::var("MYIMAGE_SCROLL_REVIEW_DIR").unwrap());
        let frame = |index| {
            let image = image::ImageReader::open(root.join(format!("frame-{index}.png")))
                .unwrap()
                .with_guessed_format()
                .unwrap()
                .decode()
                .unwrap()
                .into_rgba8();
            // Exclude Preview's thumbnail sidebar, but deliberately retain its
            // toolbar and footer as in the reported selected-region capture.
            image::imageops::crop_imm(&image, 440, 0, image.width() - 460, image.height())
                .to_image()
        };
        let initial = frame(0);
        let initial_height = initial.height();
        let mut stitch = Stitcher::region(initial);
        for index in 1..=12 {
            let next = frame(index);
            let mut added = stitch.observe_window(next.clone()).unwrap();
            if !added {
                added = stitch.observe_window(next).unwrap();
            }
            assert!(added, "frame {index}");
        }
        assert!(stitch.image.height() > initial_height * 3);
        stitch.image.save(root.join("stitched-pdf.png")).unwrap();
        eprintln!(
            "Joined {} sections into {} × {}",
            stitch.sections,
            stitch.image.width(),
            stitch.image.height()
        );
    }
    fn page() -> RgbaImage {
        RgbaImage::from_fn(240, 1200, |x, y| {
            let n = x
                .wrapping_mul(1973)
                .wrapping_add(y.wrapping_mul(9277))
                .wrapping_mul(26699);
            image::Rgba([
                (n % 251) as u8,
                ((n >> 8) % 251) as u8,
                ((n >> 16) % 251) as u8,
                255,
            ])
        })
    }
    #[test]
    fn selected_pdf_region_keeps_toolbar_once_and_collects_all_pages() {
        let mut page = RgbaImage::from_pixel(320, 1800, image::Rgba([255; 4]));
        // Sparse text-like glyphs and blank page gaps, rather than random noise.
        for line in 0..75u32 {
            let y = 35 + line * 22 + (line / 24) * 28;
            for col in 0..36u32 {
                let seed = (line * 1777 + col * 97 + 13) % 251;
                for dy in 0..11 {
                    for dx in 0..5 {
                        if (seed + dx * 3 + dy * 7) % 11 < 5 {
                            page.put_pixel(
                                18 + col * 8 + dx,
                                y + dy,
                                image::Rgba([35, 40, 50, 255]),
                            );
                        }
                    }
                }
            }
        }
        let frame = |offset| {
            let mut frame = RgbaImage::from_pixel(320, 440, image::Rgba([40, 42, 48, 255]));
            image::imageops::replace(
                &mut frame,
                &image::imageops::crop_imm(&page, 0, offset, 320, 360).to_image(),
                0,
                60,
            );
            frame
        };
        let mut stitch = Stitcher::region(frame(0));
        for offset in [80, 180, 320, 440, 600, 750, 920, 1080] {
            assert!(
                stitch.observe_window(frame(offset)).unwrap(),
                "offset {offset}"
            );
        }
        let mut expected = RgbaImage::from_pixel(320, 1520, image::Rgba([40, 42, 48, 255]));
        image::imageops::replace(
            &mut expected,
            &image::imageops::crop_imm(&page, 0, 0, 320, 1440).to_image(),
            0,
            60,
        );
        assert_eq!(stitch.image, expected);
        assert_eq!(stitch.sections, 9);
    }
    #[test]
    fn automatic_partial_window_preserves_exact_area_and_ignores_idle_frames() {
        let page = page();
        let frame = |y| image::imageops::crop_imm(&page, 31, y, 130, 300).to_image();
        let mut stitch = Stitcher::region(frame(40));
        assert!(!stitch.observe_window(frame(40)).unwrap());
        assert!(!stitch.observe_window(frame(40)).unwrap());
        for y in [150, 280, 410] {
            assert!(stitch.observe_window(frame(y)).unwrap());
            assert!(!stitch.observe_window(frame(y)).unwrap());
        }
        assert_eq!(stitch.sections, 4);
        assert_eq!(
            stitch.image,
            image::imageops::crop_imm(&page, 31, 40, 130, 670).to_image()
        );
        let mut caret = frame(410);
        caret.put_pixel(35, 20, image::Rgba([255; 4]));
        assert!(!stitch.observe_window(caret.clone()).unwrap());
        assert!(!stitch.observe_window(caret).unwrap());
    }
    #[test]
    fn automatic_window_capture_collects_continuous_scroll_and_removes_fixed_chrome() {
        let page = page();
        let frame = |offset| {
            let mut window = RgbaImage::from_pixel(280, 480, image::Rgba([30, 40, 50, 255]));
            image::imageops::replace(
                &mut window,
                &image::imageops::crop_imm(&page, 0, offset, 240, 400).to_image(),
                20,
                50,
            );
            window
        };
        let mut stitch = Stitcher::window(frame(0));
        assert!(stitch.observe_window(frame(150)).unwrap());
        assert_eq!(stitch.sections, 2);
        assert!(stitch.observe_window(frame(310)).unwrap());
        assert_eq!(stitch.sections, 3);
        assert_eq!(stitch.image.height(), 710);
        // Eight-pixel horizontal margins are retained; fixed top/bottom rows are not duplicated.
        assert_eq!(
            image::imageops::crop_imm(&stitch.image, 8, 0, 240, 710).to_image(),
            image::imageops::crop_imm(&page, 0, 0, 240, 710).to_image()
        );
        let before = stitch.image.clone();
        let unrelated = RgbaImage::from_pixel(280, 480, image::Rgba([255, 255, 255, 255]));
        assert!(!stitch.observe_window(unrelated.clone()).unwrap());
        let buffer = unrelated.as_raw().as_ptr();
        assert!(stitch.observe_window(unrelated).is_err());
        assert_eq!(stitch.pending.as_ref().unwrap().as_raw().as_ptr(), buffer);
        assert_eq!(stitch.image, before);
        assert!(stitch.observe_window(frame(450)).unwrap());
        assert!(stitch.observe_window(RgbaImage::new(200, 300)).is_err());
    }
    #[test]
    fn whole_window_scroll_excludes_fixed_sidebar_that_blocks_region_alignment() {
        let page = page();
        let frame = |offset| {
            let mut window = RgbaImage::from_pixel(640, 500, image::Rgba([30, 40, 50, 255]));
            // A large stationary sidebar with detailed thumbnails, plus fixed
            // header/footer chrome, as in a document or image viewer. Unlike
            // flat borders, these pixels must not participate in vertical joins.
            for y in 70..470u32 {
                for x in 16..336u32 {
                    let n = x
                        .wrapping_mul(4397)
                        .wrapping_add(y.wrapping_mul(19997))
                        .wrapping_mul(31337);
                    window.put_pixel(
                        x,
                        y,
                        image::Rgba([
                            (n % 251) as u8,
                            ((n >> 8) % 251) as u8,
                            ((n >> 16) % 251) as u8,
                            255,
                        ]),
                    );
                }
            }
            image::imageops::replace(
                &mut window,
                &image::imageops::crop_imm(&page, 0, offset, 240, 400).to_image(),
                360,
                70,
            );
            window
        };

        // Routing Window through the Region path cannot preserve this selected
        // width and align the moving page. It waits without corrupting pixels.
        let first = frame(0);
        let mut region = Stitcher::region(first.clone());
        assert!(!region.observe_window(frame(150)).unwrap());
        assert!(!region.observe_window(frame(150)).unwrap());
        assert!(region.needs_overlap());
        assert_eq!(region.sections, 1);
        assert_eq!(region.image, first);

        // Window capture discovers the moving content and excludes fixed UI.
        let mut window = Stitcher::window(frame(0));
        assert!(window.observe_window(frame(150)).unwrap());
        assert!(window.observe_window(frame(310)).unwrap());
        assert!(!window.observe_window(frame(310)).unwrap());
        assert_eq!(window.sections, 3);
        assert_eq!(window.image.dimensions(), (256, 710));
        assert_eq!(
            image::imageops::crop_imm(&window.image, 8, 0, 240, 710).to_image(),
            image::imageops::crop_imm(&page, 0, 0, 240, 710).to_image()
        );
    }
    #[test]
    fn window_focus_change_does_not_become_a_scrolling_header() {
        let page = page();
        let frame = |offset, active| {
            let mut window = RgbaImage::from_pixel(280, 500, image::Rgba([30, 40, 50, 255]));
            image::imageops::replace(
                &mut window,
                &image::imageops::crop_imm(&page, 0, offset, 240, 400).to_image(),
                20,
                70,
            );
            if active {
                for y in 0..28 {
                    for x in 0..280 {
                        window.put_pixel(x, y, image::Rgba([80, 80, 80, 255]));
                    }
                }
            }
            window
        };
        let mut stitch = Stitcher::window(frame(0, false));
        assert!(!stitch.observe_window(frame(0, true)).unwrap());
        assert!(!stitch.observe_window(frame(0, true)).unwrap());
        assert!(stitch.observe_window(frame(180, true)).unwrap());
        assert_eq!(stitch.image.height(), 580);
        assert_eq!(
            image::imageops::crop_imm(&stitch.image, 8, 0, 240, 580).to_image(),
            image::imageops::crop_imm(&page, 0, 0, 240, 580).to_image()
        );
    }
    #[test]
    fn stitches_variable_overlaps_without_duplicate_rows() {
        let page = page();
        let frame = |y| image::imageops::crop_imm(&page, 0, y, 240, 400).to_image();
        let mut stitch = Stitcher::new(frame(0));
        assert!(!stitch.append(frame(0)).unwrap());
        assert!(stitch.append(frame(180)).unwrap());
        assert!(stitch.append(frame(420)).unwrap());
        assert!(stitch.append(frame(421)).unwrap());
        assert_eq!(stitch.sections, 4);
        assert_eq!(
            stitch.image,
            image::imageops::crop_imm(&page, 0, 0, 240, 821).to_image()
        );
    }
    #[test]
    fn mismatches_leave_accepted_image_unchanged() {
        let page = page();
        let mut stitch = Stitcher::new(image::imageops::crop_imm(&page, 0, 0, 240, 400).to_image());
        let before = stitch.image.clone();
        assert!(stitch.append(RgbaImage::new(240, 400)).is_err());
        assert!(stitch.append(RgbaImage::new(200, 400)).is_err());
        assert_eq!(stitch.image, before);
        assert_eq!(stitch.sections, 1);
    }
    #[test]
    fn a_blank_page_margin_is_not_enough_evidence_to_join_unrelated_content() {
        let mut first = RgbaImage::from_pixel(240, 400, image::Rgba([255; 4]));
        image::imageops::replace(
            &mut first,
            &image::imageops::crop_imm(&page(), 0, 0, 240, 150).to_image(),
            0,
            0,
        );
        let mut next = RgbaImage::from_pixel(240, 400, image::Rgba([255; 4]));
        image::imageops::replace(
            &mut next,
            &image::imageops::crop_imm(&page(), 0, 700, 240, 150).to_image(),
            0,
            250,
        );
        let mut stitch = Stitcher::new(first.clone());
        assert!(stitch.append(next).is_err());
        assert_eq!(stitch.image, first);
        assert_eq!(stitch.sections, 1);
    }
}
