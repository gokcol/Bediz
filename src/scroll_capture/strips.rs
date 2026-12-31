//! Single-axis horizontal capture and transposed vertical auto-scroll.
//! Store only newly exposed columns. Moving the viewport or prepending at the
//! left edge never relocates the accepted pixels. The preview samples these
//! strips directly and the output worker flattens them only once.
use super::{FixedBands, JOIN_INSET, JoinError, Stitcher, transpose};
use image::{Rgba, RgbaImage};
use std::collections::VecDeque;

const MEMORY_ERROR: &str = "Not enough memory. Choose Done to keep the accepted sections.";

#[derive(Clone, Default)]
pub(super) struct Strips {
    // Positions are relative to the first viewport, so prepends are negative.
    pieces: VecDeque<(i32, RgbaImage)>,
}

impl Strips {
    fn dimensions(&self) -> (u32, u32) {
        let (x, image) = self.pieces.back().unwrap();
        (
            (x - self.pieces[0].0) as u32 + image.width(),
            image.height(),
        )
    }

    fn locate(&self, x: u32) -> (usize, u32) {
        let x = self.pieces[0].0 + x as i32;
        let i = self.pieces.partition_point(|(start, _)| *start <= x) - 1;
        (i, (x - self.pieces[i].0) as u32)
    }

    // Allocate before committing any pixels, counters or fixed-band changes.
    fn prepare(
        &mut self,
        next: &RgbaImage,
        extra: u32,
        prepend: bool,
    ) -> Result<RgbaImage, JoinError> {
        self.pieces.try_reserve(2).map_err(|_| MEMORY_ERROR)?;
        let stride = extra as usize * 4;
        let start = if prepend {
            0
        } else {
            next.width() as usize * 4 - stride
        };
        let mut data = Vec::new();
        data.try_reserve_exact(stride * next.height() as usize)
            .map_err(|_| MEMORY_ERROR)?;
        for row in next.chunks_exact(next.width() as usize * 4) {
            data.extend_from_slice(&row[start..start + stride]);
        }
        Ok(RgbaImage::from_raw(extra, next.height(), data).unwrap())
    }

    fn push(&mut self, piece: RgbaImage, next: &RgbaImage, prepend: bool, [top, bottom]: [u32; 2]) {
        let (width, h) = self.dimensions();
        let extra = piece.width();
        let overlap = next.width() - extra;
        // Replace the last two shadow pixels just inside the overlap, except
        // on stationary toolbar rows. Tiny steps can span multiple pieces.
        for d in 0..JOIN_INSET.min(overlap / 2) {
            let (to, from) = if prepend {
                (d, extra + d)
            } else {
                (width - 1 - d, overlap - 1 - d)
            };
            let (i, x) = self.locate(to);
            let image = &mut self.pieces[i].1;
            for y in top..h - bottom {
                image.put_pixel(x, y, *next.get_pixel(from, y));
            }
        }
        let start = self.pieces[0].0;
        if prepend {
            self.pieces.push_front((start - extra as i32, piece));
        } else {
            self.pieces.push_back((start + width as i32, piece));
        }
    }

    fn finish(self, transposed: bool, bands: Option<FixedBands>) -> Result<RgbaImage, String> {
        let (w, h) = self.dimensions();
        let body = if transposed { (h, w) } else { (w, h) };
        let (w, h) = bands.as_ref().map_or(body, |b| b.size(body));
        crate::document::validate_dimensions(w, h)?;
        let edges = bands.as_ref().map(|b| b.edges).unwrap_or_default();
        // Copy straight into the final orientation, including room for fixed
        // edges. Release each piece as soon as it has been copied.
        let len = w as usize * h as usize * 4;
        let mut data = Vec::new();
        data.try_reserve_exact(len)
            .map_err(|_| "Not enough memory to assemble this capture. Try a shorter capture.")?;
        data.resize(len, 0);
        let mut target = RgbaImage::from_raw(w, h, data).unwrap();
        let origin = self.pieces[0].0;
        for (x, strip) in self.pieces {
            let offset = (x - origin) as u32;
            if transposed {
                for (x, y, pixel) in strip.enumerate_pixels() {
                    target.put_pixel(y + edges.left, offset + x + edges.top, *pixel);
                }
            } else {
                let start = (offset + edges.left) as usize * 4;
                let rows = target
                    .chunks_exact_mut(w as usize * 4)
                    .skip(edges.top as usize);
                for (row, src) in rows.zip(strip.chunks_exact(strip.width() as usize * 4)) {
                    row[start..start + src.len()].copy_from_slice(src);
                }
            }
        }
        if let Some(bands) = bands {
            bands.paint(&mut target);
        }
        Ok(target)
    }
}

impl Stitcher {
    pub(crate) fn dimensions(&self) -> (u32, u32) {
        if self.strips.pieces.is_empty() {
            self.image.dimensions()
        } else {
            self.strips.dimensions()
        }
    }

    pub(crate) fn get_pixel(&self, x: u32, y: u32) -> &Rgba<u8> {
        if self.strips.pieces.is_empty() {
            self.image.get_pixel(x, y)
        } else {
            let (i, local_x) = self.strips.locate(x);
            self.strips.pieces[i].1.get_pixel(local_x, y)
        }
    }

    pub(crate) fn first_view(&self) -> &RgbaImage {
        debug_assert_eq!(self.sections, 1);
        &self.image
    }

    pub(super) fn extend_pan(
        &mut self,
        first_crop: Option<RgbaImage>,
        next: &RgbaImage,
        extra: u32,
        prepend: bool,
    ) -> Result<(), JoinError> {
        let strips = &mut self.strips;
        let piece = strips.prepare(next, extra, prepend)?;
        if strips.pieces.is_empty() {
            let first = std::mem::take(&mut self.image);
            strips.pieces.push_back((0, first_crop.unwrap_or(first)));
        }
        let bounds = self.bands.as_mut().map_or([0, 0], |bands| {
            bands.observe_pan(&self.last, next, if prepend { extra } else { 0 })
        });
        strips.push(piece, next, prepend, bounds);
        Ok(())
    }

    pub(crate) fn review_positions(&self, transposed: bool) -> ([Vec<u32>; 2], super::FixedEdges) {
        let mut marks = self.joins.clone();
        if let Some((origin, _)) = self.strips.pieces.front() {
            marks[0].extend(
                self.strips
                    .pieces
                    .iter()
                    .skip(1)
                    .map(|(x, _)| (x - origin) as u32),
            );
        }
        if transposed {
            marks.swap(0, 1);
        }
        if let Some(edges) = self.grid_edges() {
            return (marks, edges);
        }
        let edges = self.bands.as_ref().map(|b| b.edges).unwrap_or_default();
        for x in &mut marks[0] {
            *x += edges.left;
        }
        for y in &mut marks[1] {
            *y += edges.top;
        }
        (marks, edges)
    }
    pub(crate) fn finish(mut self, transposed: bool) -> Result<RgbaImage, String> {
        let bands = self.bands.take();
        if !self.strips.pieces.is_empty() {
            let strips = std::mem::take(&mut self.strips);
            drop(self); // release last frame and pending samples before allocating output
            return strips.finish(transposed, bands);
        }
        let body = self.into_flat_image();
        let body = if transposed { transpose(&body) } else { body };
        match bands {
            Some(bands) => bands.compose(body),
            None => Ok(body),
        }
    }

    #[cfg(test)]
    pub(crate) fn snapshot(&self) -> RgbaImage {
        let mut copy = self.clone();
        copy.bands = None;
        copy.finish(false).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scroll_capture::FixedEdges;

    fn scene(x: u32, y: u32) -> Rgba<u8> {
        let p = (x * 137 + y * 7919 + (x % 7) * y).wrapping_mul(82931);
        Rgba([p as u8, (p >> 8) as u8, (p >> 16) as u8, 255])
    }

    #[test]
    fn sixty_four_pan_steps_only_allocate_new_columns_and_preserve_preview() {
        const WIDTH: u32 = 160;
        const HEIGHT: u32 = 96;
        for left in [false, true] {
            let sample = |start| RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| scene(start + x, y));
            let mut x = if left { 1024 } else { 0 };
            let mut s = Stitcher::panorama(sample(x), false);
            let first = s.image.as_ptr();
            let mut allocations = vec![(0, first)];
            let mut extent = WIDTH;
            for i in 0..64 {
                // Include consecutive one-pixel steps spanning a two-pixel seam.
                let delta = if i % 4 < 2 { 1 } else { 25 };
                x = if left { x - delta } else { x + delta };
                assert!(s.observe_window(sample(x)).unwrap());
                extent += delta;
                let strips = &s.strips.pieces;
                assert!(s.image.is_empty());
                let exposed = if left { strips.front() } else { strips.back() }.unwrap();
                assert_eq!(exposed.1.width(), delta);
                allocations.push((exposed.0, exposed.1.as_ptr()));
                // Previous buffers must still be the original allocations,
                // regardless of the order in which they were accepted.
                assert_eq!(strips.len(), allocations.len());
                for (start, ptr) in &allocations {
                    assert!(
                        strips
                            .iter()
                            .any(|(x, im)| x == start && im.as_ptr() == *ptr)
                    );
                }
                let bytes: usize = strips.iter().map(|(_, im)| im.len()).sum();
                assert_eq!(bytes, (extent * HEIGHT * 4) as usize);
                assert_eq!(s.dimensions(), (extent, HEIGHT));
                for col in 0..extent {
                    let start = if left { x } else { 0 };
                    assert_eq!(*s.get_pixel(col, 19), scene(start + col, 19));
                }
            }
            let start = if left { x } else { 0 };
            let ([joins, rows], _) = s.review_positions(false);
            assert_eq!(joins.len(), 64);
            assert!(rows.is_empty() && joins.windows(2).all(|w| w[0] < w[1]));
            assert_eq!(joins[0], if left { 25 } else { WIDTH });
            let expected = RgbaImage::from_fn(extent, HEIGHT, |col, y| scene(start + col, y));
            assert!(s.finish(false).unwrap() == expected);
        }
    }

    #[test]
    #[ignore = "large synthetic scroll memory and assembly benchmark"]
    fn benchmark_large_scroll() {
        // Model a 2,400 x 2,000 viewport after overlap has been resolved.
        // 30 steps expose 320 new columns each, yielding a 12,000 x 2,000 image.
        let mut frame = RgbaImage::from_pixel(2400, 2000, Rgba([0, 1, 2, 255]));
        let mut capture = Stitcher::panorama(frame.clone(), false);
        let started = std::time::Instant::now();
        for n in 1..=30u8 {
            for row in frame.as_chunks_mut::<{ 2400 * 4 }>().0 {
                row.copy_within(320 * 4.., 0);
                for pixel in row[2080 * 4..].as_chunks_mut::<4>().0 {
                    pixel[0] = n;
                }
            }
            capture.extend_pan(None, &frame, 320, false).unwrap();
            capture.last.clone_from(&frame);
            capture.sections += 1;
        }
        let growth = started.elapsed();
        let retained: usize = capture.strips.pieces.iter().map(|(_, im)| im.len()).sum();
        assert_eq!(retained, 96_000_000);
        drop(frame);
        let started = std::time::Instant::now();
        let image = capture.finish(false).unwrap();
        eprintln!(
            "30 steps {growth:?}, retained {retained} bytes in strips, finish {:?}",
            started.elapsed()
        );
        assert_eq!(image.dimensions(), (12000, 2000));
        for x in 0..12000 {
            let n = if x < 2400 { 0 } else { 1 + (x - 2400) / 320 };
            for y in [0, 999, 1999] {
                assert_eq!(*image.get_pixel(x, y), Rgba([n as u8, 1, 2, 255]));
            }
        }
    }

    #[test]
    fn vertical_auto_restores_fixed_edges_when_growing_above_and_below() {
        let edges = FixedEdges {
            top: 13,
            bottom: 8,
            ..Default::default()
        };
        let sample = |offset: u32, height: u32| {
            RgbaImage::from_fn(96, height, |x, y| {
                if y < edges.top {
                    Rgba([7, 0, y as u8, 255])
                } else if y >= height - edges.bottom {
                    Rgba([0, 7, (height - y) as u8, 255])
                } else {
                    scene(offset + y - edges.top, x)
                }
            })
        };
        let (first, bands) = edges.split(sample(50, 181));
        let mut s = Stitcher::panorama(transpose(&first), false);
        s.bands = bands;
        for y in [0, 50, 100, 150] {
            s.observe_window(transpose(&edges.crop(sample(y, 181))))
                .unwrap();
        }
        let ([cols, rows], _) = s.review_positions(true);
        assert!(cols.is_empty());
        assert_eq!(rows, [63, 223, 273]);
        assert!(s.finish(true).unwrap() == sample(0, 331));
    }
}
