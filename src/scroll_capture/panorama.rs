//! Horizontal stitching with a tracked viewport inside the accepted image.
use super::{Axis, Stitcher, crop, match_offset, moving_regions_with_margin, similar_frame};
use crate::selection::PixelRect;
use image::RgbaImage;

const ALIGNMENT_ERROR: &str = "Could not line up the panorama. Pan back and resume with about half the previous view still visible. A Region around the moving content can help.";

#[derive(Clone, Copy)]
pub(super) struct Track {
    view_x: i64,
    content: Option<PixelRect>,
    find_window_content: bool,
}

impl Stitcher {
    pub fn panorama(image: RgbaImage, whole_window: bool) -> Self {
        let size = image.dimensions();
        Self {
            window_size: Some(size),
            panorama: Some(Track {
                view_x: 0,
                content: None,
                find_window_content: whole_window,
            }),
            ..Self::new(image)
        }
    }

    pub(super) fn join_panorama(&mut self, frame: &RgbaImage) -> Result<bool, String> {
        let mut track = self.panorama.unwrap();
        let mut previous_content = None;
        let cropped = track.content.map(|area| crop(frame, area));
        let next = cropped.as_ref().unwrap_or(frame);
        if similar_frame(&self.last, next) {
            return Ok(false);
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
                        let shift = match_offset(&previous, &next, Axis::Horizontal, true)?;
                        Some((area, previous, next, shift))
                    })
            })
            .flatten();
        let (next, shift) = if let Some((area, previous, next, shift)) = moving {
            track.content = Some(area);
            previous_content = Some(previous);
            (next, shift)
        } else {
            let shift =
                match_offset(&self.last, next, Axis::Horizontal, true).ok_or(ALIGNMENT_ERROR)?;
            (cropped.unwrap_or_else(|| frame.clone()), shift)
        };

        let accepted = previous_content.as_ref().unwrap_or(&self.image);
        let next_x = track.view_x + i64::from(shift);
        let left = next_x.min(0);
        let right = (next_x + i64::from(next.width())).max(i64::from(accepted.width()));
        let width = right - left;
        let width = width as u32;
        if crate::document::validate_dimensions(width, next.height()).is_err() {
            return Err("This panorama reached the image size limit. Choose Done to keep the captured area.".into());
        }
        let grew = width > accepted.width();
        if grew {
            let mut joined = RgbaImage::new(width, next.height());
            image::imageops::replace(&mut joined, &next, next_x - left, 0);
            image::imageops::replace(&mut joined, accepted, -left, 0);
            self.image = joined;
            self.sections += 1;
        }
        // Returning over the assembled area updates our position without
        // changing the accepted pixels or adding another section.
        track.view_x = next_x - left;
        track.find_window_content = false;
        self.panorama = Some(track);
        self.last = next;
        Ok(grew)
    }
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
        assert!(capture.observe_window(frame(7)).is_err());
        assert_eq!(capture.image, original);
        assert_eq!(capture.sections, 1);
    }
}
