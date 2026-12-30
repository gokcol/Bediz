//! Background masks are ordinary saved, undoable transparent fills. Only the
//! selected pixels of the visible composition are eligible for removal.
use super::*;

#[derive(Clone, Copy)]
pub(crate) enum Method {
    Edges,
    #[cfg(target_os = "macos")]
    Subject,
}

#[cfg(target_os = "macos")]
fn subject(pixels: &RgbaImage) -> Result<Vec<u8>, String> {
    unsafe extern "C" {
        fn bediz_foreground_mask(pixels: *const u8, width: i32, height: i32, mask: *mut u8)
        -> bool;
    }
    let (w, h) = pixels.dimensions();
    let mut mask = vec![0; w as usize * h as usize];
    // SAFETY: tightly packed RGBA and matching single-channel mask. Synchronous call only.
    if !unsafe { bediz_foreground_mask(pixels.as_ptr(), w as i32, h as i32, mask.as_mut_ptr()) } {
        return Err("No clear subject found. Select a smaller area or try Match edges.".into());
    }
    Ok(mask)
}

// Estimate the dominant background using quantized border votes. A second
// pass accepts neighboring shades, but can never jump an enclosed boundary.
fn border_color(image: &RgbaImage) -> Result<Rgba<u8>, String> {
    let (w, h) = image.dimensions();
    let mut votes = vec![[0u32; 4]; 4096];
    let mut count = 0;
    let mut vote = |p: &Rgba<u8>| {
        if p[3] < 128 {
            return;
        }
        let k = ((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4);
        votes[k][0] += 1;
        count += 1;
        for i in 0..3 {
            votes[k][i + 1] += u32::from(p[i]);
        }
    };
    for x in 0..w {
        vote(image.get_pixel(x, 0));
        vote(image.get_pixel(x, h - 1));
    }
    for y in 1..h - 1 {
        vote(image.get_pixel(0, y));
        vote(image.get_pixel(w - 1, y));
    }
    let [n, r, g, b] = votes.into_iter().max_by_key(|v| v[0]).unwrap();
    if n == 0 || n * 10 < count {
        return Err(
            "The border has too many colors. Select an area with a clearer background.".into(),
        );
    }
    Ok(Rgba([(r / n) as u8, (g / n) as u8, (b / n) as u8, 255]))
}

pub(crate) fn remove(
    image: &RgbaImage,
    a: &Annotation,
    method: Method,
    tolerance: u8,
) -> Result<FillRegion, String> {
    let rect = [a.start.x, a.start.y, a.end.x, a.end.y].map(|f| f as i64);
    let [l, t, r, b] = rect;
    if l < 0
        || t < 0
        || r > i64::from(image.width())
        || b > i64::from(image.height())
        || r - l < 3
        || b - t < 3
        || (r - l) * (b - t) > 32_000_000
    {
        return Err("Select a background area between 3 × 3 and 32 million pixels.".into());
    }
    let (w, h) = ((r - l) as u32, (b - t) as u32);
    let pixels = image::imageops::crop_imm(image, l as u32, t as u32, w, h).to_image();
    let spans = |y: u32| {
        crate::area_pixels::masked_spans(a, rect, t as u32 + y, l as u32, r as u32)
            .into_iter()
            .map(|(x, z)| (x - l as u32, z - l as u32))
            .collect::<Vec<Span>>()
    };
    let mut bits = Bits::new((w * h) as usize);
    let mut opaque = 0usize;
    let mut runs = Vec::new();
    let mut push = |run: [u32; 3]| -> Result<(), String> {
        if runs.len() >= MAX_RUNS {
            return Err("This mask is too detailed. Try a smaller selection.".into());
        }
        runs.push(run);
        Ok(())
    };
    match method {
        Method::Edges => {
            let color = border_color(&pixels)?;
            for y in 0..h {
                for (start, end) in spans(y) {
                    for x in start..end {
                        let p = *pixels.get_pixel(x, y);
                        opaque += usize::from(p[3] > 0);
                        if p[3] == 0 || matches(p, color, tolerance) {
                            bits.set((y * w + x) as usize, true);
                        }
                    }
                }
            }
            let mut work = Vec::new();
            let mut visit = |x: u32, y: u32, work: &mut Vec<[u32; 3]>| -> Result<u32, String> {
                if !bits.get((y * w + x) as usize) {
                    return Ok(x + 1);
                }
                let run = take_run(&mut bits, w, x, y);
                push(run)?;
                work.push(run);
                Ok(run[2])
            };
            for x in 0..w {
                visit(x, 0, &mut work)?;
                visit(x, h - 1, &mut work)?;
            }
            for y in 1..h - 1 {
                visit(0, y, &mut work)?;
                visit(w - 1, y, &mut work)?;
            }
            while let Some([y, left, right]) = work.pop() {
                for row in [y.checked_sub(1), (y + 1 < h).then_some(y + 1)]
                    .into_iter()
                    .flatten()
                {
                    let mut x = left;
                    while x < right {
                        x = visit(x, row, &mut work)?;
                    }
                }
            }
            runs.sort_unstable();
        }
        #[cfg(target_os = "macos")]
        Method::Subject => {
            let mask = subject(&pixels)?;
            for y in 0..h {
                for (start, end) in spans(y) {
                    let mut left = None;
                    for x in start..end {
                        opaque += usize::from(pixels.get_pixel(x, y)[3] > 0);
                        if mask[(y * w + x) as usize] == 0 {
                            left.get_or_insert(x);
                        } else if let Some(l) = left.take() {
                            push([y, l, x])?;
                        }
                    }
                    if let Some(l) = left {
                        push([y, l, end])?;
                    }
                }
            }
        }
    }
    if runs.is_empty() {
        return Err("No background was found inside this area.".into());
    }
    if a.fill_edge != 0 {
        runs = adjust_edges(&runs, w, h, a.fill_edge, spans)?;
    }
    let removed = runs
        .iter()
        .map(|&[y, l, r]| (l..r).filter(|&x| pixels.get_pixel(x, y)[3] > 0).count())
        .sum::<usize>();
    if removed == 0 || removed == opaque {
        return Err("No distinct foreground. Change the selection or lower the tolerance.".into());
    }
    let [y, x, _] = runs[0];
    let result = FillRegion {
        width: w,
        height: h,
        seed: Point {
            x: (x as f32 + 0.5) / w as f32,
            y: (y as f32 + 0.5) / h as f32,
        },
        global: false,
        tolerance,
        runs: Arc::new(runs),
    };
    result.validate()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(target_os = "macos")]
    #[ignore = "requires the on-device Apple Vision service"]
    fn calico_foreground_uses_on_device_vision() {
        let icon = image::open("assets/branding/myimage-calico-logo-v1.png")
            .unwrap()
            .thumbnail(512, 512)
            .to_rgba8();
        let mut picture = RgbaImage::from_pixel(640, 640, Rgba([255; 4]));
        image::imageops::overlay(
            &mut picture,
            &icon,
            (640 - icon.width() as i64) / 2,
            (640 - icon.height() as i64) / 2,
        );
        let foreground = subject(&picture).unwrap();
        assert_eq!(foreground.len(), 640 * 640);
        assert_eq!(foreground[0], 0);
        assert!(foreground.iter().filter(|&&v| v == 1).count() > 4096);
    }
    #[test]
    fn edge_background_preserves_holes_and_limits_removal_to_selection() {
        let mut pixels = RgbaImage::from_pixel(80, 60, Rgba([250; 4]));
        let mut a = crate::markup_tests::object(
            crate::document::AnnotationKind::Fill,
            [10., 10.],
            [70., 50.],
        );
        a.color = [0; 4];
        assert!(remove(&pixels, &a, Method::Edges, 10).is_err());
        for x in 25..55 {
            for y in 17..43 {
                if x == 25 || x == 54 || y == 17 || y == 42 {
                    pixels.put_pixel(x, y, Rgba([10, 10, 10, 255]));
                }
            }
        }
        a.fill_region = Some(remove(&pixels, &a, Method::Edges, 10).unwrap());
        apply(&mut pixels, &a, [1., 1.]).unwrap();
        assert_eq!(pixels.get_pixel(14, 12)[3], 0);
        assert_eq!(pixels.get_pixel(40, 30)[3], 250);
        assert_eq!(pixels.get_pixel(25, 30)[3], 255);
        assert_eq!(pixels.get_pixel(9, 30)[3], 250);
    }
}
