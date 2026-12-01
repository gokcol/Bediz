//! Clockwise rotations in image coordinates where Y points down.
use eframe::egui::{Pos2, Rect, Vec2};
use image::{GenericImageView, Rgba, RgbaImage};

pub(crate) const HALF_TURN: i32 = 180_000;

pub(crate) fn valid(angle: i32) -> bool {
    (-HALF_TURN..=HALF_TURN).contains(&angle)
}

pub(crate) fn degrees(angle: f32) -> i32 {
    (angle.clamp(-180., 180.) * 1000.).round() as i32
}

#[derive(Clone, Copy)]
pub(crate) struct Rotation {
    sin: f64,
    cos: f64,
}

impl Rotation {
    pub(crate) fn new(angle: i32) -> Self {
        let (sin, cos) = match angle {
            0 => (0., 1.),
            90_000 => (1., 0.),
            -90_000 => (-1., 0.),
            HALF_TURN | -180_000 => (0., -1.),
            _ => (f64::from(angle) * std::f64::consts::PI / 180_000.).sin_cos(),
        };
        Self { sin, cos }
    }

    pub(crate) fn inverse(self) -> Self {
        Self {
            sin: -self.sin,
            ..self
        }
    }

    pub(crate) fn vector(self, v: Vec2) -> Vec2 {
        let (x, y) = (f64::from(v.x), f64::from(v.y));
        Vec2::new(
            (self.cos * x - self.sin * y) as f32,
            (self.sin * x + self.cos * y) as f32,
        )
    }

    pub(crate) fn around(self, point: Pos2, center: Pos2) -> Pos2 {
        center + self.vector(point - center)
    }

    pub(crate) fn bounds(self, rect: Rect, center: Pos2) -> Rect {
        Rect::from_points(
            &[
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ]
            .map(|p| self.around(p, center)),
        )
    }

    pub(crate) fn size(self, [w, h]: [u32; 2]) -> [u32; 2] {
        let (w, h) = (f64::from(w), f64::from(h));
        let (s, c) = (self.sin.abs(), self.cos.abs());
        [(w * c + h * s).ceil() as u32, (w * s + h * c).ceil() as u32]
    }
}

pub(crate) fn pixels(image: RgbaImage, angle: i32) -> Result<RgbaImage, String> {
    // Integer turns can preserve the source bytes, including alpha.
    match angle {
        0 => return Ok(image),
        90_000 => return Ok(image::imageops::rotate90(&image)),
        -90_000 => return Ok(image::imageops::rotate270(&image)),
        HALF_TURN | -180_000 => return Ok(image::imageops::rotate180(&image)),
        _ => {}
    }
    let rotation = Rotation::new(angle);
    let [w, h] = rotation.size([image.width(), image.height()]);
    crate::document::validate_dimensions(w, h)?;
    let inverse = rotation.inverse();
    let source_center = Vec2::new(image.width() as f32, image.height() as f32) * 0.5;
    let target_center = Vec2::new(w as f32, h as f32) * 0.5;
    Ok(RgbaImage::from_fn(w, h, |x, y| {
        let target = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - target_center;
        let source = source_center + inverse.vector(target);
        crate::image_effects::sample(&image, source.x - 0.5, source.y - 0.5)
    }))
}

/// Find the longest straight silhouette edge supported by real alpha transitions.
/// An edge cut off by the selection rectangle does not create a transition.
pub(crate) fn alpha_edge(image: &impl GenericImageView<Pixel = Rgba<u8>>) -> Option<f32> {
    let [w, h] = [image.width(), image.height()];
    let step = w.max(h).div_ceil(768).max(1);
    let size = [w.div_ceil(step), h.div_ceil(step)];
    let opaque = |x, y| image.get_pixel(x * step, y * step)[3] >= 128;
    let mut outline = Vec::new();
    for (major, minor, swap) in [(size[1], size[0], false), (size[0], size[1], true)] {
        for row in 0..major {
            let mut pixels = (0..minor).filter(|&col| {
                if swap {
                    opaque(row, col)
                } else {
                    opaque(col, row)
                }
            });
            let Some(first) = pixels.next() else { continue };
            let last = pixels.next_back().unwrap_or(first);
            let point = |col| {
                let p = Pos2::new(col, row as f32);
                if swap { Pos2::new(p.y, p.x) } else { p }
            };
            if first > 0 {
                outline.push(point(first as f32 - 0.5));
            }
            if last + 1 < minor {
                outline.push(point(last as f32 + 0.5));
            }
        }
    }
    outline.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    outline.dedup();
    if outline.len() < 9 {
        return None;
    }
    let minimum = (Rect::from_points(&outline).size().max_elem() * 0.32).max(8.);
    let mut hull = convex_chain(outline.iter().copied());
    hull.pop();
    let mut reverse = convex_chain(outline.iter().rev().copied());
    reverse.pop();
    hull.extend(reverse);
    hull.iter()
        .zip(hull.iter().cycle().skip(1))
        .filter_map(|(&a, &b)| fit_edge(a, b, &outline, minimum))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, angle)| angle)
}

fn convex_chain(points: impl Iterator<Item = Pos2>) -> Vec<Pos2> {
    let mut hull: Vec<Pos2> = Vec::new();
    for p in points {
        while let [.., a, b] = hull.as_slice() {
            let (edge, next) = (*b - *a, p - *b);
            if edge.x * next.y - edge.y * next.x > 0. {
                break;
            }
            hull.pop();
        }
        hull.push(p);
    }
    hull
}

fn fit_edge(a: Pos2, b: Pos2, outline: &[Pos2], minimum: f32) -> Option<(f32, f32)> {
    let chord = b - a;
    if chord.length_sq() < 9. {
        return None;
    }
    let tangent = chord.normalized();
    let normal = tangent.rot90();
    let mut extent = [f32::INFINITY, f32::NEG_INFINITY];
    let mut count = 0.;
    let mut sum = Vec2::ZERO;
    let mut square = Vec2::ZERO;
    let mut cross = 0.;
    for p in outline {
        let delta = *p - a;
        let y = delta.dot(normal);
        if y.abs() <= 1.1 {
            let x = delta.dot(tangent);
            extent = [extent[0].min(x), extent[1].max(x)];
            count += 1.;
            sum += Vec2::new(x, y);
            square += Vec2::new(x * x, y * y);
            cross += x * y;
        }
    }
    let span = extent[1] - extent[0];
    if span < minimum || count < span * 0.68 {
        return None;
    }
    let variance = square - sum * sum / count;
    let covariance = cross - sum.x * sum.y / count;
    let correction = (2. * covariance).atan2(variance.x - variance.y) * 0.5;
    let angle = (tangent.y.atan2(tangent.x) + correction).to_degrees();
    Some((span, angle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translucent_background_reveals_a_slanted_edge_even_at_the_selection_boundary() {
        let edge = 0.27_f32;
        let image = RgbaImage::from_fn(270, 120, |x, y| {
            let line = 13. + x as f32 * edge;
            Rgba([
                128,
                110,
                98,
                if (line..=line + 24.).contains(&(y as f32)) {
                    255
                } else {
                    0
                },
            ])
        });
        let angle = (alpha_edge(&image).unwrap() + 90.).rem_euclid(180.) - 90.;
        assert!((angle - edge.atan().to_degrees()).abs() < 0.5, "{angle}");
    }

    #[test]
    fn solid_and_round_selections_have_no_straight_transparent_edge() {
        assert!(alpha_edge(&RgbaImage::from_pixel(75, 35, Rgba([0, 0, 0, 255]))).is_none());
        let disk = RgbaImage::from_fn(128, 128, |x, y| {
            let r = (x as f32 - 64.).hypot(y as f32 - 64.);
            Rgba([30, 190, 30, if r < 54. { 255 } else { 0 }])
        });
        assert!(alpha_edge(&disk).is_none());
    }
}
