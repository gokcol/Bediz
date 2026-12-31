//! Reversible area operations sample the composition below them.
use crate::document::{Annotation, AnnotationKind, LayerRegionEdit, Point};
use crate::rotation::Rotation;
use eframe::egui::{Pos2, Rect, Vec2};
use image::{Pixel, Rgba, RgbaImage};

fn bounds(a: Point, b: Point, scale: [f32; 2]) -> [i64; 4] {
    [
        (a.x * scale[0]).floor() as i64,
        (a.y * scale[1]).floor() as i64,
        (b.x * scale[0]).ceil() as i64,
        (b.y * scale[1]).ceil() as i64,
    ]
}
fn clipped(rect: [i64; 4], image: &RgbaImage) -> [u32; 4] {
    [
        rect[0].clamp(0, image.width() as i64) as u32,
        rect[1].clamp(0, image.height() as i64) as u32,
        rect[2].clamp(0, image.width() as i64) as u32,
        rect[3].clamp(0, image.height() as i64) as u32,
    ]
}

fn rect([left, top, right, bottom]: [i64; 4]) -> Rect {
    Rect::from_min_max(
        Pos2::new(left as f32, top as f32),
        Pos2::new(right as f32, bottom as f32),
    )
}
/// Even/odd scan conversion supports concave and self-crossing lassos. Work is
/// bounded by path points per row, rather than path points per image pixel.
pub(crate) fn spans(
    mask: &[Point],
    rect: [i64; 4],
    y: u32,
    left: u32,
    right: u32,
) -> Vec<(u32, u32)> {
    if mask.is_empty() {
        return vec![(left, right)];
    }
    let py = (y as f64 + 0.5 - rect[1] as f64) / (rect[3] - rect[1]).max(1) as f64;
    let mut crossings = Vec::new();
    for (a, b) in mask
        .iter()
        .zip(mask.iter().cycle().skip(1))
        .take(mask.len())
    {
        if (a.y as f64 > py) != (b.y as f64 > py) {
            let x = a.x as f64
                + (b.x as f64 - a.x as f64) * (py - a.y as f64) / (b.y as f64 - a.y as f64);
            crossings.push((rect[0] as f64 + x * (rect[2] - rect[0]) as f64 - 0.5).ceil() as i64);
        }
    }
    crossings.sort_unstable();
    crossings
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| {
            (
                p[0].clamp(left as i64, right as i64) as u32,
                p[1].clamp(left as i64, right as i64) as u32,
            )
        })
        .filter(|(a, b)| b > a)
        .collect()
}
/// Intersect a lasso with a saved wand mask. Runs preserve holes and disconnected islands.
pub(crate) fn masked_spans(
    edit: &Annotation,
    rect: [i64; 4],
    y: u32,
    left: u32,
    right: u32,
) -> Vec<(u32, u32)> {
    let base = spans(&edit.area_mask, rect, y, left, right);
    let Some(mask) = &edit.pixel_mask else {
        return base;
    };
    let ny = (y as f64 + 0.5 - rect[1] as f64) / (rect[3] - rect[1]).max(1) as f64;
    if !(0.0..1.).contains(&ny) {
        return vec![];
    }
    let row = (ny * mask.height as f64).floor() as u32;
    let first = mask.runs.partition_point(|r| r[0] < row);
    let mut out = Vec::new();
    for &[_, l, r] in mask.runs[first..].iter().take_while(|r| r[0] == row) {
        let map = |x: u32| {
            (rect[0] as f64 + x as f64 / mask.width as f64 * (rect[2] - rect[0]) as f64 - 0.5)
                .ceil()
                .clamp(left as f64, right as f64) as u32
        };
        let (l, r) = (map(l), map(r));
        for &(a, b) in &base {
            let (a, b) = (a.max(l), b.min(r));
            if b > a {
                out.push((a, b));
            }
        }
    }
    out
}
fn clear(image: &mut RgbaImage, rect: [i64; 4], edit: &Annotation) {
    let [x, y, r, b] = clipped(rect, image);
    for py in y..b {
        for (left, right) in masked_spans(edit, rect, py, x, r) {
            for px in left..right {
                image.put_pixel(px, py, Rgba([0; 4]));
            }
        }
    }
}
pub fn apply(image: &mut RgbaImage, edit: &Annotation, scale: [f32; 2]) -> Result<(), String> {
    let destination = bounds(edit.start, edit.end, scale);
    if edit.kind == AnnotationKind::DeleteArea {
        clear(image, destination, edit);
        return Ok(());
    }
    let Some([a, b]) = edit.area_source else {
        return Err("Area move has no source.".into());
    };
    let source = bounds(a, b, scale);
    if edit.layer.area_angle != 0 {
        rotate_region(
            image,
            source,
            [rect(source).center(), rect(destination).center()],
            scale,
            edit.layer.area_angle,
            RotationMask::Area(edit),
        );
        return Ok(());
    }
    let [x, y, r, b] = clipped(source, image);
    if r <= x || b <= y || destination[2] <= destination[0] || destination[3] <= destination[1] {
        return Ok(());
    }
    // Snapshot before clearing so overlapping moves never smear the source.
    let pixels = image::imageops::crop_imm(image, x, y, r - x, b - y).to_image();
    clear(image, source, edit);
    let [dx, dy, dr, db] = clipped(destination, image);
    for py in dy..db {
        for (left, right) in masked_spans(edit, destination, py, dx, dr) {
            for px in left..right {
                let sx = source[0]
                    + ((px as i64 - destination[0]) * (source[2] - source[0]))
                        / (destination[2] - destination[0]);
                let sy = source[1]
                    + ((py as i64 - destination[1]) * (source[3] - source[1]))
                        / (destination[3] - destination[1]);
                if sx >= x as i64 && sx < r as i64 && sy >= y as i64 && sy < b as i64 {
                    image.put_pixel(
                        px,
                        py,
                        *pixels.get_pixel((sx - x as i64) as u32, (sy - y as i64) as u32),
                    );
                }
            }
        }
    }
    Ok(())
}

enum RotationMask<'a> {
    Area(&'a Annotation),
    Isolated(&'a LayerRegionEdit),
}

/// Cut before compositing so a turn around the selection center can overlap its
/// source. An isolated annotation scratch buffer already stores premultiplied RGBA.
fn rotate_region(
    image: &mut RgbaImage,
    source: [i64; 4],
    [pivot, center]: [Pos2; 2],
    scale: [f32; 2],
    angle: i32,
    edit: RotationMask<'_>,
) {
    let [x, y, right, bottom] = clipped(source, image);
    if right <= x || bottom <= y {
        return;
    }
    let mut patch = RgbaImage::new(right - x, bottom - y);
    for py in y..bottom {
        let spans = match edit {
            RotationMask::Isolated(layer) => spans(&layer.mask, source, py, x, right),
            RotationMask::Area(edit) => masked_spans(edit, source, py, x, right),
        };
        for (left, end) in spans {
            for px in left..end {
                patch.put_pixel(px - x, py - y, *image.get_pixel(px, py));
                image.put_pixel(px, py, Rgba([0; 4]));
            }
        }
    }
    let scale = Vec2::from(scale);
    let source = rect(source);
    let rotation = Rotation::new(angle);
    let extent = Rect::from_min_max(
        ((source.min - pivot) / scale).to_pos2(),
        ((source.max - pivot) / scale).to_pos2(),
    );
    let extent = rotation.bounds(extent, Pos2::ZERO);
    let extent = Rect::from_min_max(
        center + extent.min.to_vec2() * scale,
        center + extent.max.to_vec2() * scale,
    );
    let [left, top, right, bottom] = clipped(
        [
            extent.left().floor() as i64,
            extent.top().floor() as i64,
            extent.right().ceil() as i64,
            extent.bottom().ceil() as i64,
        ],
        image,
    );
    let isolated = matches!(edit, RotationMask::Isolated(_));
    let inverse = rotation.inverse();
    let origin = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
    for py in top..bottom {
        for px in left..right {
            let offset = (Pos2::new(px as f32 + 0.5, py as f32 + 0.5) - center) / scale;
            let p = pivot + inverse.vector(offset) * scale - origin;
            let sample = crate::image_effects::sample_rgba(&patch, p.x, p.y, isolated);
            if sample[3] == 0 {
                continue;
            }
            let target = image.get_pixel_mut(px, py);
            if !isolated {
                target.blend(&sample);
            } else {
                let remain = 255 - u16::from(sample[3]);
                for channel in 0..4 {
                    target[channel] = sample[channel]
                        .saturating_add(((u16::from(target[channel]) * remain + 127) / 255) as u8);
                }
            }
        }
    }
}

impl LayerRegionEdit {
    pub(crate) fn bounds(&self, origin: Point) -> eframe::egui::Rect {
        let [left, top, right, bottom] = self.source;
        eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(
                origin.x.round() + left as f32,
                origin.y.round() + top as f32,
            ),
            eframe::egui::pos2(
                origin.x.round() + right as f32,
                origin.y.round() + bottom as f32,
            ),
        )
    }

    pub(crate) fn output_bounds(&self, before: Rect, origin: Point) -> Rect {
        let region = self.bounds(origin);
        let source = before.intersect(region);
        if !source.is_positive() {
            return before;
        }
        if self.angle != 0 {
            before.union(Rotation::new(self.angle).bounds(source, region.center()))
        } else if let Some([x, y]) = self.offset {
            before.union(source.translate(Vec2::new(x as f32, y as f32)))
        } else {
            before
        }
    }
}

/// Apply to an isolated, premultiplied layer buffer. The bytes remain
/// premultiplied throughout: only pixel locations and alpha coverage change.
pub(crate) fn edit_isolated_layer(image: &mut RgbaImage, annotation: &Annotation, scale: [f32; 2]) {
    for edit in &annotation.layer.region_edits {
        let rect = edit.bounds(annotation.start);
        let source = bounds(
            Point {
                x: rect.left(),
                y: rect.top(),
            },
            Point {
                x: rect.right(),
                y: rect.bottom(),
            },
            scale,
        );
        if edit.angle != 0 {
            let pivot = self::rect(source).center();
            rotate_region(
                image,
                source,
                [pivot; 2],
                scale,
                edit.angle,
                RotationMask::Isolated(edit),
            );
            continue;
        }
        let [x, y, right, bottom] = clipped(source, image);
        let patch = edit
            .offset
            .filter(|_| right > x && bottom > y)
            .map(|offset| {
                let delta = [
                    (offset[0] as f32 * scale[0]).round() as i64,
                    (offset[1] as f32 * scale[1]).round() as i64,
                ];
                (
                    image::imageops::crop_imm(image, x, y, right - x, bottom - y).to_image(),
                    delta,
                )
            });
        let rows = |py| spans(&edit.mask, source, py, x, right);
        for py in y..bottom {
            for (left, end) in rows(py) {
                for px in left..end {
                    image.put_pixel(px, py, Rgba([0; 4]));
                }
            }
        }
        if let Some((pixels, [dx, dy])) = patch {
            for py in y..bottom {
                let ty = i64::from(py) + dy;
                if !(0..i64::from(image.height())).contains(&ty) {
                    continue;
                }
                for (left, end) in rows(py) {
                    for px in left..end {
                        let tx = i64::from(px) + dx;
                        if (0..i64::from(image.width())).contains(&tx) {
                            image.put_pixel(
                                tx as u32,
                                ty as u32,
                                *pixels.get_pixel(px - x, py - y),
                            );
                        }
                    }
                }
            }
        }
    }
}
pub fn apply_filter(image: &mut RgbaImage, edit: &Annotation) -> Result<(), String> {
    if edit.area_mask.is_empty() && edit.pixel_mask.is_none() {
        return crate::privacy::apply(image, edit);
    }
    let rect = bounds(edit.start, edit.end, [1.; 2]);
    let [x, y, r, b] = clipped(rect, image);
    if r <= x || b <= y {
        return Ok(());
    }
    let original = image::imageops::crop_imm(image, x, y, r - x, b - y).to_image();
    crate::privacy::apply(image, edit)?;
    for py in y..b {
        let mut previous = x;
        for (left, right) in masked_spans(edit, rect, py, x, r) {
            for px in previous..left {
                image.put_pixel(px, py, *original.get_pixel(px - x, py - y));
            }
            previous = right;
        }
        for px in previous..r {
            image.put_pixel(px, py, *original.get_pixel(px - x, py - y));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edit(kind: AnnotationKind) -> Annotation {
        Annotation {
            kind,
            start: Point { x: 2., y: 2. },
            end: Point { x: 12., y: 12. },
            color: [0; 4],
            stroke_width: 1.,
            fill: false,
            text: String::new(),
            font_size: 24.,
            effect_size: 4,
            step_number: 1,
            tail: None,
            text_color: [255; 4],
            points: vec![],
            group_id: None,
            layer: Default::default(),
            group_layer: Default::default(),
            area_source: None,
            area_mask: vec![],
            stamp: None,
            fill_region: None,
            fill_edge: 0,
            shape_angle: 0,
            view_3d: Default::default(),
            shape_fill: None,
            text_runs: Vec::new(),
            text_style: Default::default(),
            callout_style: Default::default(),
            pixel_mask: None,
            arrow: Default::default(),
            studio: Default::default(),
            local_adjustment: Default::default(),
        }
    }
    fn pixels() -> RgbaImage {
        RgbaImage::from_fn(20, 20, |x, y| {
            Rgba([((x + y) % 2 * 240) as u8, x as u8, y as u8, 255])
        })
    }
    #[test]
    fn overlapping_moves_copy_before_clearing_and_roundtrip_original_and_geometry() {
        let original = std::sync::Arc::new(pixels());
        let mut a = edit(AnnotationKind::MoveArea);
        a.area_source = Some([a.start, a.end]);
        a.start.x += 4.;
        a.end.x += 4.;
        let mut doc = crate::document::Document {
            image: original.clone(),
            annotations: vec![a],
            geometry: Default::default(),
        };
        let flat = crate::render::flatten(&doc).unwrap();
        assert_eq!(flat.get_pixel(7, 5), original.get_pixel(3, 5));
        assert_eq!(flat.get_pixel(3, 5)[3], 0);
        doc.geometry.quarter_turns = 1;
        doc.geometry.resize = Some([40, 20]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("area.myimage");
        crate::document::save_project(&doc, &path).unwrap();
        let loaded = crate::document::load_project(&path).unwrap();
        assert_eq!(loaded.edit_state(), doc.edit_state());
        assert_eq!(loaded.image, original);
        assert_eq!(
            crate::render::flatten(&loaded).unwrap(),
            doc.geometry.apply(&flat).unwrap()
        );
        assert_eq!(crate::render::privacy_preview(&loaded, 20).unwrap(), flat);
        assert!(crate::render::thumbnail(&loaded, 10, 10).is_ok());
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&8u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert!(
            crate::document::load_project(&path)
                .unwrap_err()
                .contains("version 9")
        );
    }
    #[test]
    fn lasso_blur_and_pixelate_do_not_change_pixels_outside_the_path() {
        for kind in [AnnotationKind::Blur, AnnotationKind::Pixelate] {
            let original = pixels();
            let mut image = original.clone();
            let mut a = edit(kind);
            a.area_mask = vec![
                Point { x: 0., y: 0. },
                Point { x: 1., y: 0. },
                Point { x: 0., y: 1. },
            ];
            apply_filter(&mut image, &a).unwrap();
            assert_eq!(image.get_pixel(11, 11), original.get_pixel(11, 11));
            assert_ne!(image.get_pixel(4, 4), original.get_pixel(4, 4));
        }
    }
    #[test]
    fn masked_move_preserves_pixels_outside_source_and_destination_silhouettes() {
        let original = pixels();
        let mut image = original.clone();
        let mut a = edit(AnnotationKind::MoveArea);
        a.area_source = Some([a.start, a.end]);
        a.start.x += 5.;
        a.end.x += 5.;
        a.area_mask = vec![
            Point { x: 0., y: 0. },
            Point { x: 1., y: 0. },
            Point { x: 0., y: 1. },
        ];
        apply(&mut image, &a, [1.; 2]).unwrap();
        assert_eq!(image.get_pixel(3, 3)[3], 0);
        assert_eq!(image.get_pixel(8, 3), original.get_pixel(3, 3));
        assert_eq!(image.get_pixel(11, 11), original.get_pixel(11, 11));
        assert_eq!(image.get_pixel(16, 11), original.get_pixel(16, 11));
    }
}
