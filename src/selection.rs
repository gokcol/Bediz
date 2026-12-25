//! Display-independent selection geometry and non-destructive capture masks.
//!
//! Selection coordinates are local to the displayed screenshot, in logical
//! points. No desktop origin or platform scale factor is needed: the screenshot's
//! actual dimensions determine the conversion to image pixels.

use crate::document::Point;
use image::RgbaImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptureShape {
    #[default]
    Rectangle,
    RoundedRectangle,
    Ellipse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FourCornerSelection {
    canvas: PixelRect,
    corners: [[f64; 2]; 4],
    angle: i32,
}

impl FourCornerSelection {
    pub fn from_view(
        corners: [[f32; 2]; 4],
        [min, max]: [[f32; 2]; 2],
        view_size: [f32; 2],
        image_size: [u32; 2],
    ) -> Option<Self> {
        let canvas = selection_to_pixels(min, max, view_size, image_size)?;
        if corners.iter().any(|point| {
            (0..2).any(|axis| {
                !point[axis].is_finite() || !(min[axis]..=max[axis]).contains(&point[axis])
            })
        }) {
            return None;
        }
        let corners = corners.map(|point| {
            std::array::from_fn(|axis| {
                f64::from(point[axis].clamp(0., view_size[axis])) / f64::from(view_size[axis])
                    * f64::from(image_size[axis])
            })
        });
        let turns: [f64; 4] = std::array::from_fn(|i| {
            let [a, b, c] = [corners[i], corners[(i + 1) % 4], corners[(i + 2) % 4]];
            (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
        });
        if !turns.iter().all(|&turn| turn > 0.) && !turns.iter().all(|&turn| turn < 0.) {
            return None;
        }
        Some(Self {
            canvas,
            corners,
            angle: 0,
        })
    }

    pub(crate) fn top_edge(self) -> usize {
        let horizontal = |i| {
            let [dx, dy] = self.edge(i);
            dx.abs() / dx.hypot(dy)
        };
        let a = usize::from(horizontal(0) + horizontal(2) < horizontal(1) + horizontal(3));
        let b = a + 2;
        let height = |i: usize| self.corners[i][1] + self.corners[(i + 1) % 4][1];
        if height(a) <= height(b) { a } else { b }
    }

    fn edge(self, i: usize) -> [f64; 2] {
        let a = self.corners[i];
        let b = self.corners[(i + 1) % 4];
        [b[0] - a[0], b[1] - a[1]]
    }

    pub(crate) fn align_edge(mut self, i: usize) -> Self {
        let [ax, ay] = self.edge(0);
        let [bx, by] = self.edge(1);
        let winding = (ax * by - ay * bx).signum();
        let [dx, dy] = self.edge(i);
        self.angle =
            crate::rotation::degrees(-(winding * dy).atan2(winding * dx).to_degrees() as f32);
        self
    }

    pub(crate) fn angle(self) -> i32 {
        self.angle
    }

    pub(crate) fn corners(self) -> [[f64; 2]; 4] {
        self.corners
    }

    pub(crate) fn canvas(self) -> PixelRect {
        self.canvas
    }

    /// Keep the enclosing canvas and copy the source bytes inside the outline.
    pub fn crop(self, image: &RgbaImage) -> Result<RgbaImage, String> {
        let PixelRect {
            x,
            y,
            width,
            height,
        } = self.canvas;
        crate::document::validate_dimensions(width, height)?;
        let right = x.checked_add(width).filter(|&end| end <= image.width());
        let bottom = y.checked_add(height).filter(|&end| end <= image.height());
        let (Some(right), Some(bottom)) = (right, bottom) else {
            return Err("The capture selection extends beyond the screenshot.".into());
        };
        let mut result = RgbaImage::new(width, height);
        let mut copied = false;
        for source_y in y..bottom {
            let py = f64::from(source_y) + 0.5;
            let mut left = f64::INFINITY;
            let mut end = f64::NEG_INFINITY;
            // A convex outline intersects each row in at most one span. Test
            // pixel centers and leave the rest of the output at zero RGBA.
            for i in 0..4 {
                let a = self.corners[i];
                let b = self.corners[(i + 1) % 4];
                if (a[1] > py) != (b[1] > py) {
                    let px = a[0] + (b[0] - a[0]) * (py - a[1]) / (b[1] - a[1]);
                    left = left.min(px);
                    end = end.max(px);
                }
            }
            let start = ((left - 0.5).ceil() as u32).max(x);
            let end = (((end - 0.5).floor() + 1.) as u32).min(right);
            if start < end {
                let source = (source_y as usize * image.width() as usize + start as usize) * 4;
                let target = ((source_y - y) as usize * width as usize + (start - x) as usize) * 4;
                let len = (end - start) as usize * 4;
                result.as_mut()[target..target + len]
                    .copy_from_slice(&image.as_raw()[source..source + len]);
                copied = true;
            }
        }
        if copied {
            crate::rotation::pixels(result, self.angle)
        } else {
            Err("The four-corner selection is too small. Move its corners farther apart.".into())
        }
    }
}

/// Convert a drag to a bounded image-pixel rectangle, including partially
/// selected pixels. Reversed drags and unequal horizontal/vertical scaling are
/// supported. An empty, fully out-of-bounds, or non-finite selection is rejected.
pub fn selection_to_pixels(
    start: [f32; 2],
    end: [f32; 2],
    view_size: [f32; 2],
    image_size: [u32; 2],
) -> Option<PixelRect> {
    if start
        .iter()
        .chain(end.iter())
        .any(|value| !value.is_finite())
        || view_size
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0)
        || image_size.contains(&0)
    {
        return None;
    }

    let mut lower = [0; 2];
    let mut upper = [0; 2];
    for axis in 0..2 {
        let view_extent = f64::from(view_size[axis]);
        let image_extent = f64::from(image_size[axis]);
        let a = f64::from(start[axis]).clamp(0.0, view_extent);
        let b = f64::from(end[axis]).clamp(0.0, view_extent);
        // Check before rounding: a click at a fractional pixel is still empty.
        if a == b {
            return None;
        }
        lower[axis] = (a.min(b) / view_extent * image_extent).floor() as u32;
        upper[axis] = ((a.max(b) / view_extent * image_extent).ceil() as u32).min(image_size[axis]);
    }

    Some(PixelRect {
        x: lower[0],
        y: lower[1],
        width: upper[0].checked_sub(lower[0]).filter(|size| *size > 0)?,
        height: upper[1].checked_sub(lower[1]).filter(|size| *size > 0)?,
    })
}

/// Reuse the capture buffer when the whole rectangular frame is requested.
/// Partial crops still own only their selected pixels.
pub(crate) fn crop_owned_selection(
    image: RgbaImage,
    rect: PixelRect,
    shape: CaptureShape,
    corner_radius: u32,
) -> Result<RgbaImage, String> {
    if shape == CaptureShape::Rectangle
        && rect.x == 0
        && rect.y == 0
        && rect.width > 0
        && rect.height > 0
        && (rect.width, rect.height) == image.dimensions()
    {
        return Ok(image);
    }
    crop_selection(&image, rect, shape, corner_radius)
}

/// Crop without changing the source image, then multiply its existing alpha by
/// an antialiased shape mask. `corner_radius` is measured in image pixels and is
/// bounded to half the shorter side. Invalid rectangles return an error.
pub fn crop_selection(
    image: &RgbaImage,
    rect: PixelRect,
    shape: CaptureShape,
    corner_radius: u32,
) -> Result<RgbaImage, String> {
    if rect.width == 0 || rect.height == 0 {
        return Err("The capture selection is empty.".to_owned());
    }
    let right = rect.x.checked_add(rect.width);
    let bottom = rect.y.checked_add(rect.height);
    if !matches!(right, Some(right) if right <= image.width())
        || !matches!(bottom, Some(bottom) if bottom <= image.height())
    {
        return Err("The capture selection extends beyond the screenshot.".to_owned());
    }

    let mut cropped =
        image::imageops::crop_imm(image, rect.x, rect.y, rect.width, rect.height).to_image();
    match shape {
        CaptureShape::Rectangle => {}
        CaptureShape::RoundedRectangle => mask_rounded(&mut cropped, corner_radius),
        CaptureShape::Ellipse => mask_ellipse(&mut cropped),
    }
    Ok(cropped)
}

#[derive(Debug, PartialEq)]
pub(crate) enum CaptureRegion {
    Rectangle(PixelRect),
    Ellipse(PixelRect),
    FourCorners(FourCornerSelection),
    Lasso(PixelRect, Vec<Point>),
}

impl CaptureRegion {
    fn canvas(&self) -> PixelRect {
        match self {
            Self::Rectangle(r) | Self::Ellipse(r) | Self::Lasso(r, _) => *r,
            Self::FourCorners(area) => area.canvas(),
        }
    }

    pub(crate) fn crop(&self, image: &RgbaImage) -> Result<RgbaImage, String> {
        let r = self.canvas();
        match self {
            Self::Rectangle(_) => crop_selection(image, r, CaptureShape::Rectangle, 0),
            Self::Ellipse(_) => {
                let mut crop = crop_selection(image, r, CaptureShape::Ellipse, 0)?;
                // Don't leave hidden screenshot data in transparent corners.
                for pixel in crop.pixels_mut().filter(|p| p[3] == 0) {
                    *pixel = image::Rgba([0; 4]);
                }
                Ok(crop)
            }
            Self::FourCorners(area) => area.crop(image),
            Self::Lasso(_, path) => {
                // An empty path means "unmasked" in the editor. Never let an
                // unfinished capture silently include the entire rectangle.
                if path.len() < 3
                    || r.x.saturating_add(r.width) > image.width()
                    || r.y.saturating_add(r.height) > image.height()
                {
                    return Err("Trace a closed outline inside the region.".into());
                }
                crate::document::validate_dimensions(r.width, r.height)?;
                let mut output = RgbaImage::new(r.width, r.height);
                let mut copied = false;
                for y in 0..r.height {
                    let rect = [0, 0, i64::from(r.width), i64::from(r.height)];
                    for (left, right) in crate::area_pixels::spans(path, rect, y, 0, r.width) {
                        let src = ((r.y + y) as usize * image.width() as usize
                            + (r.x + left) as usize)
                            * 4;
                        let dst = (y as usize * r.width as usize + left as usize) * 4;
                        let len = (right - left) as usize * 4;
                        output.as_mut()[dst..dst + len]
                            .copy_from_slice(&image.as_raw()[src..src + len]);
                        copied = true;
                    }
                }
                if !copied {
                    return Err("The lasso is too small. Trace a larger outline.".into());
                }
                Ok(output)
            }
        }
    }

    // Rotation can grow a four-corner crop beyond its original screen frame.
    // Center it on the same source position and include the full rotated image.
    fn placement(&self) -> [i64; 4] {
        let r = self.canvas();
        let mut size = [r.width, r.height];
        if let Self::FourCorners(area) = self {
            size = crate::rotation::Rotation::new(area.angle()).size(size);
        }
        let [w, h] = size.map(i64::from);
        let x = i64::from(r.x) + (i64::from(r.width) - w).div_euclid(2);
        let y = i64::from(r.y) + (i64::from(r.height) - h).div_euclid(2);
        [x, y, x + w, y + h]
    }
}

/// The output-size menu and final composition must agree even after alignment.
pub(crate) fn shaped_bounds(regions: &[CaptureRegion]) -> Option<[i64; 4]> {
    regions.iter().map(CaptureRegion::placement).reduce(
        |[left, top, right, bottom], [x, y, r, b]| {
            [left.min(x), top.min(y), right.max(r), bottom.max(b)]
        },
    )
}

pub(crate) fn crop_shaped_regions(
    image: &RgbaImage,
    regions: &[CaptureRegion],
) -> Result<RgbaImage, String> {
    if regions.is_empty() || regions.len() > 32 {
        return Err("Choose between 1 and 32 capture regions.".into());
    }
    if let [only] = regions {
        return only.crop(image);
    }
    if regions
        .iter()
        .all(|r| matches!(r, CaptureRegion::Rectangle(_)))
    {
        return crop_regions(
            image,
            &regions
                .iter()
                .map(CaptureRegion::canvas)
                .collect::<Vec<_>>(),
        );
    }
    let [left, top, right, bottom] = shaped_bounds(regions).ok_or("No capture regions.")?;
    let width = u32::try_from(right - left).map_err(|_| "Capture is too wide.")?;
    let height = u32::try_from(bottom - top).map_err(|_| "Capture is too tall.")?;
    crate::document::validate_dimensions(width, height)?;
    let mut output = RgbaImage::new(width, height);
    for region in regions {
        let [x, y, ..] = region.placement();
        let crop = region.crop(image)?;
        let origin = [(x - left) as u32, (y - top) as u32];
        // Union coverage. Alpha blending would make overlapping selections
        // opaque and copying transparent holes would erase a previous region.
        for (u, v, pixel) in crop.enumerate_pixels() {
            let dst = output.get_pixel_mut(origin[0] + u, origin[1] + v);
            if pixel[3] > 0 && pixel[3] >= dst[3] {
                *dst = *pixel;
            }
        }
    }
    Ok(output)
}

/// Preserve selected screen positions in one tight image. Gaps are zero RGBA:
/// pixels outside the selected regions are never copied into the output.
pub fn crop_regions(image: &RgbaImage, regions: &[PixelRect]) -> Result<RgbaImage, String> {
    if regions.is_empty() || regions.len() > 32 {
        return Err("Choose between 1 and 32 capture regions.".into());
    }
    let (mut left, mut top, mut right, mut bottom) = (image.width(), image.height(), 0, 0);
    for r in regions {
        let end_x = r.x.checked_add(r.width);
        let end_y = r.y.checked_add(r.height);
        if r.width == 0
            || r.height == 0
            || !matches!(end_x, Some(v) if v <= image.width())
            || !matches!(end_y, Some(v) if v <= image.height())
        {
            return Err("A capture region is empty or outside the screenshot.".into());
        }
        left = left.min(r.x);
        top = top.min(r.y);
        right = right.max(end_x.unwrap());
        bottom = bottom.max(end_y.unwrap());
    }
    let mut output = RgbaImage::new(right - left, bottom - top);
    for r in regions {
        for y in r.y..r.y + r.height {
            // Copy rather than alpha-blend: overlaps must retain source alpha.
            let source = ((y as usize * image.width() as usize) + r.x as usize) * 4;
            let target =
                (((y - top) as usize * output.width() as usize) + (r.x - left) as usize) * 4;
            let len = r.width as usize * 4;
            output.as_mut()[target..target + len]
                .copy_from_slice(&image.as_raw()[source..source + len]);
        }
    }
    Ok(output)
}

fn mask_rounded(image: &mut RgbaImage, requested_radius: u32) {
    let radius = requested_radius.min(image.width().min(image.height()) / 2);
    if radius == 0 {
        return;
    }
    let r = f64::from(radius);
    // Only the four corner squares can change. Integer radii keep mirrored
    // corners disjoint, including odd-sized and very small images.
    for y in 0..radius {
        for x in 0..radius {
            let coverage = ellipse_coverage(x, y, r, r);
            if coverage == MASK_SAMPLES {
                continue;
            }
            let opposite_x = image.width() - 1 - x;
            let opposite_y = image.height() - 1 - y;
            multiply_alpha(image, x, y, coverage);
            multiply_alpha(image, opposite_x, y, coverage);
            multiply_alpha(image, x, opposite_y, coverage);
            multiply_alpha(image, opposite_x, opposite_y, coverage);
        }
    }
}

fn mask_ellipse(image: &mut RgbaImage) {
    let radius_x = f64::from(image.width()) / 2.0;
    let radius_y = f64::from(image.height()) / 2.0;
    let half_width = image.width() / 2 + image.width() % 2;
    for y in 0..image.height() {
        let far_y = (f64::from(y) - radius_y)
            .abs()
            .max((f64::from(y) + 1.0 - radius_y).abs())
            / radius_y;
        // The middle of each row is completely covered. Visit only pixels that
        // could have transparency, and mirror the left edge onto the right.
        let inner_extent = radius_x * (1.0 - far_y * far_y).max(0.0).sqrt();
        let edge_end = ((radius_x - inner_extent).ceil() as u32).min(half_width);
        for x in 0..edge_end {
            let coverage = ellipse_coverage(x, y, radius_x, radius_y);
            multiply_alpha(image, x, y, coverage);
            let opposite_x = image.width() - 1 - x;
            if opposite_x != x {
                multiply_alpha(image, opposite_x, y, coverage);
            }
        }
    }
}

const MASK_GRID: u32 = 8;
const MASK_SAMPLES: u32 = MASK_GRID * MASK_GRID;

/// Coverage of one pixel inside an ellipse centered at (radius_x, radius_y).
/// Most pixels are classified with bounds; only edge pixels need supersampling.
fn ellipse_coverage(x: u32, y: u32, radius_x: f64, radius_y: f64) -> u32 {
    let left = (f64::from(x) - radius_x) / radius_x;
    let right = (f64::from(x) + 1.0 - radius_x) / radius_x;
    let top = (f64::from(y) - radius_y) / radius_y;
    let bottom = (f64::from(y) + 1.0 - radius_y) / radius_y;
    let nearest = |a: f64, b: f64| {
        if a <= 0.0 && b >= 0.0 {
            0.0
        } else {
            a.abs().min(b.abs())
        }
    };
    let near_x = nearest(left, right);
    let near_y = nearest(top, bottom);
    if near_x * near_x + near_y * near_y >= 1.0 {
        return 0;
    }
    let far_x = left.abs().max(right.abs());
    let far_y = top.abs().max(bottom.abs());
    if far_x * far_x + far_y * far_y <= 1.0 {
        return MASK_SAMPLES;
    }

    let mut covered = 0;
    for sample_y in 0..MASK_GRID {
        let dy = top + (f64::from(sample_y) + 0.5) / f64::from(MASK_GRID) / radius_y;
        for sample_x in 0..MASK_GRID {
            let dx = left + (f64::from(sample_x) + 0.5) / f64::from(MASK_GRID) / radius_x;
            if dx * dx + dy * dy <= 1.0 {
                covered += 1;
            }
        }
    }
    covered
}

fn multiply_alpha(image: &mut RgbaImage, x: u32, y: u32, coverage: u32) {
    let pixel = image.get_pixel_mut(x, y);
    pixel[3] = ((u32::from(pixel[3]) * coverage + MASK_SAMPLES / 2) / MASK_SAMPLES) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_corners_keep_the_rectangular_canvas_source_positions_and_alpha() {
        let size = [12, 10];
        let image = RgbaImage::from_fn(size[0], size[1], |x, y| {
            image::Rgba([x as u8, y as u8, 55, 170])
        });
        let corners = [[4., 2.], [8., 3.], [10., 7.], [2., 6.]];
        let canvas = [[1., 1.], [11., 9.]];
        let output = FourCornerSelection::from_view(corners, canvas, [12., 10.], size)
            .unwrap()
            .crop(&image)
            .unwrap();
        assert_eq!(output.dimensions(), (10, 8));
        for (x, y, pixel) in output.enumerate_pixels() {
            let source = *image.get_pixel(x + 1, y + 1);
            assert!(*pixel == source || pixel.0 == [0; 4]);
        }
        assert_eq!(output.get_pixel(4, 3), image.get_pixel(5, 4));
        assert_eq!(output.get_pixel(0, 0).0, [0; 4]);
        assert_eq!(output.get_pixel(8, 1).0, [0; 4]);
        assert_eq!(output.get_pixel(4, 7).0, [0; 4]);
        let mut reversed = corners;
        reversed.reverse();
        assert_eq!(
            FourCornerSelection::from_view(reversed, canvas, [12., 10.], size)
                .unwrap()
                .crop(&image)
                .unwrap(),
            output
        );
        let mut crossing = corners;
        crossing.swap(1, 2);
        assert!(FourCornerSelection::from_view(crossing, canvas, [12., 10.], size).is_none());
    }

    #[test]
    fn four_corner_alignment_levels_the_chosen_edge_in_either_winding() {
        let size = [80, 60];
        let image = RgbaImage::from_pixel(size[0], size[1], image::Rgba([20, 80, 150, 255]));
        let corners = [[15., 10.], [55., 20.], [58., 42.], [10., 34.]];
        for corners in [corners, [corners[2], corners[1], corners[0], corners[3]]] {
            let selection =
                FourCornerSelection::from_view(corners, [[8., 8.], [60., 45.]], [80., 60.], size)
                    .unwrap();
            assert_eq!(selection.angle(), 0);
            let top = selection.top_edge();
            let aligned = selection.align_edge(top);
            assert_eq!(aligned.angle(), -14_036);
            let [dx, dy] = selection.edge(top);
            let leveled = crate::rotation::Rotation::new(aligned.angle())
                .vector(eframe::egui::vec2(dx as f32, dy as f32));
            assert!(leveled.y.abs() < 0.001);
            let pixels = aligned.crop(&image).unwrap();
            assert_eq!(pixels.get_pixel(0, 0).0, [0; 4]);
            assert!(pixels.pixels().any(|p| p.0 == [20, 80, 150, 255]));
        }
    }
    #[test]
    fn multiple_regions_keep_positions_alpha_and_zero_all_gap_pixels() {
        let image = RgbaImage::from_fn(20, 12, |x, y| image::Rgba([x as u8, y as u8, 55, 123]));
        let regions = [
            PixelRect {
                x: 2,
                y: 1,
                width: 4,
                height: 3,
            },
            PixelRect {
                x: 10,
                y: 6,
                width: 5,
                height: 4,
            },
            PixelRect {
                x: 4,
                y: 2,
                width: 4,
                height: 3,
            },
        ];
        let output = crop_regions(&image, &regions).unwrap();
        assert_eq!(output.dimensions(), (13, 9));
        for (x, y, pixel) in output.enumerate_pixels() {
            let (sx, sy) = (x + 2, y + 1);
            let inside = regions
                .iter()
                .any(|r| sx >= r.x && sx < r.x + r.width && sy >= r.y && sy < r.y + r.height);
            assert_eq!(
                *pixel,
                if inside {
                    *image.get_pixel(sx, sy)
                } else {
                    image::Rgba([0; 4])
                }
            );
        }
        assert_eq!(image.get_pixel(5, 3)[3], 123);
    }
    #[test]
    fn shaped_overlap_keeps_source_alpha_and_clears_unselected_rgb() {
        let image = RgbaImage::from_pixel(100, 80, Rgba([45, 67, 128, 137]));
        let ellipse = CaptureRegion::Ellipse(full_rect(100, 80));
        let rect = CaptureRegion::Rectangle(full_rect(60, 50));
        let mixed = crop_shaped_regions(&image, &[rect, ellipse]).unwrap();
        assert_eq!(mixed.get_pixel(50, 40).0, [45, 67, 128, 137]);
        assert_eq!(mixed.get_pixel(0, 0), image.get_pixel(0, 0));
        assert_eq!(mixed.get_pixel(99, 79).0, [0; 4]);
        assert_eq!(
            CaptureRegion::Ellipse(full_rect(100, 80))
                .crop(&image)
                .unwrap()
                .get_pixel(0, 0)
                .0,
            [0; 4]
        );
        assert!(
            CaptureRegion::Lasso(full_rect(100, 80), vec![])
                .crop(&image)
                .is_err()
        );
    }

    #[test]
    fn aligned_corner_region_expands_composite_at_screen_edge() {
        let image = RgbaImage::from_pixel(120, 60, Rgba([3, 4, 5, 255]));
        let area = FourCornerSelection::from_view(
            [[0., 0.], [60., 0.], [60., 20.], [0., 20.]],
            [[0., 0.], [60., 20.]],
            [120., 60.],
            [120, 60],
        )
        .unwrap()
        .align_edge(1);
        let output = crop_shaped_regions(
            &image,
            &[
                CaptureRegion::FourCorners(area),
                CaptureRegion::Rectangle(PixelRect {
                    x: 100,
                    y: 0,
                    width: 20,
                    height: 20,
                }),
            ],
        )
        .unwrap();
        assert_eq!(output.dimensions(), (100, 60));
        assert_eq!(output.get_pixel(0, 0).0, [3, 4, 5, 255]);
        assert_eq!(output.get_pixel(0, 59).0, [3, 4, 5, 255]);
        assert_eq!(output.get_pixel(70, 20).0, [0; 4]);
        assert_eq!(output.get_pixel(99, 20).0, [3, 4, 5, 255]);
    }

    #[test]
    fn multiple_region_crop_rejects_invalid_or_unbounded_inputs() {
        let image = RgbaImage::new(10, 10);
        let valid = PixelRect {
            x: 1,
            y: 1,
            width: 3,
            height: 3,
        };
        assert!(crop_regions(&image, &[]).is_err());
        assert!(crop_regions(&image, &[valid; 33]).is_err());
        for invalid in [
            PixelRect {
                x: u32::MAX,
                ..valid
            },
            PixelRect { width: 0, ..valid },
            PixelRect {
                height: 10,
                ..valid
            },
        ] {
            assert!(crop_regions(&image, &[valid, invalid]).is_err());
        }
        assert_eq!(crop_regions(&image, &[valid]).unwrap().dimensions(), (3, 3));
    }

    use image::Rgba;

    fn full_rect(width: u32, height: u32) -> PixelRect {
        PixelRect {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    #[test]
    fn reverse_drag_and_independent_pixel_scales() {
        let rect = selection_to_pixels([80.25, 40.5], [10.25, 5.25], [100.0, 50.0], [200, 150]);
        assert_eq!(
            rect,
            Some(PixelRect {
                x: 20,
                y: 15,
                width: 141,
                height: 107
            })
        );
    }

    #[test]
    fn clamp_drag_to_all_image_edges() {
        assert_eq!(
            selection_to_pixels([-100.0, 1000.0], [1000.0, -10.0], [100.0, 50.0], [250, 100]),
            Some(full_rect(250, 100)),
        );
        assert_eq!(
            selection_to_pixels([-10.0, 1.0], [-2.0, 10.0], [100.0; 2], [200; 2]),
            None
        );
    }

    #[test]
    fn viewport_local_origin_is_not_a_desktop_coordinate() {
        // A monitor placed left of the primary display still supplies a local
        // screenshot whose top-left pixel is (0, 0).
        assert_eq!(
            selection_to_pixels([0.0, 0.0], [20.0, 10.0], [1920.0, 1080.0], [3840, 2160]),
            Some(full_rect(40, 20)),
        );
    }

    #[test]
    fn fractional_click_empty_dimensions_and_non_finite_inputs_are_rejected() {
        assert_eq!(
            selection_to_pixels([1.2; 2], [1.2; 2], [100.0; 2], [200; 2]),
            None
        );
        assert_eq!(
            selection_to_pixels([1.2, 1.0], [1.2, 5.0], [100.0; 2], [200; 2]),
            None
        );
        for extent in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                selection_to_pixels([0.0; 2], [10.0; 2], [extent, 100.0], [200; 2]),
                None
            );
        }
        assert_eq!(
            selection_to_pixels([f32::NAN, 0.0], [10.0; 2], [100.0; 2], [200; 2]),
            None
        );
        assert_eq!(
            selection_to_pixels([0.0; 2], [f32::INFINITY, 10.0], [100.0; 2], [200; 2]),
            None
        );
        assert_eq!(
            selection_to_pixels([0.0; 2], [10.0; 2], [100.0; 2], [0, 200]),
            None
        );
    }

    #[test]
    fn owned_full_frame_reuses_pixels_and_preserves_crop_and_mask_rules() {
        let source = RgbaImage::from_fn(32, 20, |x, y| Rgba([x as u8, y as u8, 99, 123]));
        let full = full_rect(32, 20);
        let image = source.clone();
        let buffer = image.as_raw().as_ptr();
        let output = crop_owned_selection(image, full, CaptureShape::Rectangle, 8).unwrap();
        assert_eq!(output.as_raw().as_ptr(), buffer);
        assert_eq!(output, source);

        for (rect, shape) in [
            (full_rect(10, 5), CaptureShape::Rectangle),
            (full, CaptureShape::RoundedRectangle),
            (full, CaptureShape::Ellipse),
            (PixelRect { x: 1, ..full }, CaptureShape::Rectangle),
        ] {
            assert_eq!(
                crop_owned_selection(source.clone(), rect, shape, 8),
                crop_selection(&source, rect, shape, 8)
            );
        }
        let empty = RgbaImage::new(0, 0);
        assert!(crop_owned_selection(empty, full_rect(0, 0), CaptureShape::Rectangle, 0).is_err());
    }

    #[test]
    fn rectangular_crop_preserves_source_pixels_and_alpha() {
        let image = RgbaImage::from_fn(4, 3, |x, y| Rgba([x as u8, y as u8, 99, 123]));
        let rect = PixelRect {
            x: 1,
            y: 1,
            width: 2,
            height: 2,
        };
        let cropped = crop_selection(&image, rect, CaptureShape::Rectangle, 12).unwrap();
        assert_eq!(cropped.dimensions(), (2, 2));
        assert_eq!(cropped.get_pixel(0, 0), image.get_pixel(1, 1));
        assert_eq!(cropped.get_pixel(1, 1), image.get_pixel(2, 2));
        assert_eq!(image.dimensions(), (4, 3));
    }

    #[test]
    fn masks_preserve_existing_alpha_and_have_antialiased_edges() {
        for shape in [CaptureShape::RoundedRectangle, CaptureShape::Ellipse] {
            let image = RgbaImage::from_pixel(32, 20, Rgba([20, 40, 60, 127]));
            let cropped = crop_selection(&image, full_rect(32, 20), shape, 8).unwrap();
            assert_eq!(cropped.get_pixel(0, 0)[3], 0);
            assert_eq!(cropped.get_pixel(16, 10)[3], 127);
            assert!(cropped.pixels().any(|pixel| pixel[3] > 0 && pixel[3] < 127));
            for (x, y, pixel) in cropped.enumerate_pixels() {
                assert_eq!(&pixel.0[..3], &[20, 40, 60]);
                assert!(pixel[3] <= 127);
                assert_eq!(pixel[3], cropped.get_pixel(31 - x, y)[3]);
                assert_eq!(pixel[3], cropped.get_pixel(x, 19 - y)[3]);
            }
            assert_eq!(image.get_pixel(0, 0)[3], 127);
        }
    }

    #[test]
    fn rounded_radius_is_bounded_and_zero_means_rectangle() {
        let image = RgbaImage::from_pixel(11, 9, Rgba([1, 2, 3, 255]));
        let oversized = crop_selection(
            &image,
            full_rect(11, 9),
            CaptureShape::RoundedRectangle,
            u32::MAX,
        )
        .unwrap();
        let bounded =
            crop_selection(&image, full_rect(11, 9), CaptureShape::RoundedRectangle, 4).unwrap();
        let zero =
            crop_selection(&image, full_rect(11, 9), CaptureShape::RoundedRectangle, 0).unwrap();
        assert_eq!(oversized, bounded);
        assert_eq!(zero, image);
    }

    #[test]
    fn odd_and_single_pixel_masks_do_not_apply_alpha_twice() {
        let image = RgbaImage::from_pixel(1, 1, Rgba([1, 2, 3, 128]));
        let ellipse = crop_selection(&image, full_rect(1, 1), CaptureShape::Ellipse, 10).unwrap();
        let coverage = ellipse_coverage(0, 0, 0.5, 0.5);
        assert_eq!(
            ellipse.get_pixel(0, 0)[3],
            ((128 * coverage + MASK_SAMPLES / 2) / MASK_SAMPLES) as u8
        );
        let rounded =
            crop_selection(&image, full_rect(1, 1), CaptureShape::RoundedRectangle, 10).unwrap();
        assert_eq!(rounded, image);
        let odd = RgbaImage::from_pixel(7, 9, Rgba([1, 2, 3, 128]));
        let cropped = crop_selection(&odd, full_rect(7, 9), CaptureShape::Ellipse, 0).unwrap();
        assert_eq!(cropped.get_pixel(3, 4)[3], 128);
    }

    #[test]
    fn invalid_bounds_and_integer_overflow_return_errors() {
        let image = RgbaImage::new(10, 10);
        for rect in [
            full_rect(0, 1),
            full_rect(1, 0),
            full_rect(11, 1),
            full_rect(1, 11),
            PixelRect {
                x: 10,
                y: 0,
                width: 1,
                height: 1,
            },
            PixelRect {
                x: 0,
                y: 10,
                width: 1,
                height: 1,
            },
            PixelRect {
                x: u32::MAX,
                y: 0,
                width: 1,
                height: 1,
            },
            PixelRect {
                x: 0,
                y: u32::MAX,
                width: 1,
                height: 1,
            },
        ] {
            assert!(crop_selection(&image, rect, CaptureShape::Ellipse, 4).is_err());
        }
    }
}
