//! A shape's interior is independent of its stroke. The original `fill` flag
//! still controls visibility, so switching to Outline preserves the interior.
use eframe::egui::{self, Color32, Pos2, Rect};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};
use tiny_skia::{FillRule, Paint, Pixmap, SpreadMode, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    Solid,
    Gradient,
    Texture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    Right,
    Down,
    DownRight,
    UpRight,
}

impl Direction {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Right, "Left to right"),
        (Self::Down, "Top to bottom"),
        (Self::DownRight, "Top left to bottom right"),
        (Self::UpRight, "Bottom left to top right"),
    ];
    pub fn ends(self, rect: Rect) -> [Pos2; 2] {
        match self {
            Self::Right => [rect.left_center(), rect.right_center()],
            Self::Down => [rect.center_top(), rect.center_bottom()],
            Self::DownRight => [rect.left_top(), rect.right_bottom()],
            Self::UpRight => [rect.left_bottom(), rect.right_top()],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Texture {
    Dots,
    Stripe,
    Grid,
    Checker,
    Weave,
}

impl Texture {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Dots, "Dots"),
        (Self::Stripe, "Diagonal stripes"),
        (Self::Grid, "Grid"),
        (Self::Checker, "Checker"),
        (Self::Weave, "Weave"),
    ];

    // One seamless tile, anchored to the shape in original image pixels.
    fn coverage(self, x: f32, y: f32) -> f32 {
        let diagonal = |v: f32| (v.rem_euclid(8.) - 4.).abs();
        match self {
            Self::Dots => 2.65 - (x - 4.).hypot(y - 4.),
            Self::Stripe => 2.4 - diagonal(x + y),
            Self::Grid => 1.25 - (x - 4.).abs().min((y - 4.).abs()),
            Self::Checker => {
                if (x < 4.) == (y < 4.) {
                    1.
                } else {
                    0.
                }
            }
            Self::Weave => 1.65 - diagonal(x + (y - 4.).abs()),
        }
        .clamp(0., 1.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ShapeFill {
    pub mode: Mode,
    pub colors: [[u8; 3]; 4],
    pub opacity: u8,
    #[serde(deserialize_with = "read_count")]
    pub stops: u8,
    pub direction: Direction,
    pub texture: Texture,
}

fn read_count<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let n = u8::deserialize(d)?;
    if (2..=4).contains(&n) {
        Ok(n)
    } else {
        Err(serde::de::Error::custom(
            "Expected two to four gradient colors",
        ))
    }
}

const TILE: usize = 8;
impl ShapeFill {
    pub fn solid([r, g, b, a]: [u8; 4]) -> Self {
        let base = [r, g, b];
        let target = if u16::from(r) + u16::from(g) * 2 + u16::from(b) > 740 {
            32
        } else {
            255
        };
        let tint = base.map(|v| ((u16::from(v) + target * 3) / 4) as u8);
        Self {
            mode: Mode::Solid,
            colors: [base, tint, [35, 112, 225], [127, 82, 209]],
            opacity: a,
            stops: 2,
            direction: Direction::Right,
            texture: Texture::Dots,
        }
    }
    pub fn rgba(self) -> [u8; 4] {
        let [r, g, b] = self.colors[0];
        [r, g, b, self.opacity]
    }
    pub fn count(self) -> usize {
        match self.mode {
            Mode::Solid => 1,
            Mode::Gradient => self.stops.clamp(2, 4) as usize,
            Mode::Texture => 2,
        }
    }
    fn tile(self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(TILE * TILE * 4);
        for y in 0..TILE {
            for x in 0..TILE {
                let mix = self.texture.coverage(x as f32 + 0.5, y as f32 + 0.5);
                for i in 0..3 {
                    let a = self.colors[0][i] as f32;
                    let b = self.colors[1][i] as f32;
                    bytes.push((a * mix + b * (1. - mix)).round() as u8);
                }
                bytes.push(255);
            }
        }
        bytes
    }

    /// Use the exact endpoints and tile data used by the live mesh. Let the
    /// normal path rasterizer clip concave shapes and the torus hole.
    pub fn paint(
        self,
        overlay: &mut Pixmap,
        path: &tiny_skia::Path,
        rect: Rect,
        transform: Transform,
    ) {
        use tiny_skia::{
            Color, FilterQuality, GradientStop, LinearGradient, Pattern, PixmapRef, Point,
        };
        let mut paint = Paint::default();
        let tile;
        match self.mode {
            Mode::Solid => {
                let [r, g, b, a] = self.rgba();
                paint.set_color_rgba8(r, g, b, a);
            }
            Mode::Gradient => {
                let [from, to] = self.direction.ends(rect);
                let count = self.count();
                let stops = self.colors[..count]
                    .iter()
                    .enumerate()
                    .map(|(i, &[r, g, b])| {
                        GradientStop::new(
                            i as f32 / (count - 1) as f32,
                            Color::from_rgba8(r, g, b, self.opacity),
                        )
                    })
                    .collect();
                let Some(shader) = LinearGradient::new(
                    Point::from_xy(from.x, from.y),
                    Point::from_xy(to.x, to.y),
                    stops,
                    SpreadMode::Pad,
                    Transform::identity(),
                ) else {
                    return;
                };
                paint.shader = shader;
            }
            Mode::Texture => {
                tile = self.tile();
                let image = PixmapRef::from_bytes(&tile, TILE as u32, TILE as u32)
                    .expect("fixed-size RGBA tile");
                paint.shader = Pattern::new(
                    image,
                    SpreadMode::Repeat,
                    FilterQuality::Bilinear,
                    self.opacity as f32 / 255.,
                    Transform::from_translate(rect.left(), rect.top()),
                );
            }
        }
        overlay.fill_path(path, &paint, FillRule::Winding, transform, None);
    }

    /// At most four texels per gradient, or one tiny repeating tile. Never
    /// rasterize a canvas-size texture when dragging a shape or editing a stop.
    pub fn decorate(self, ctx: &egui::Context, mesh: &mut egui::Mesh, rect: Rect) {
        if !rect.is_positive() {
            return;
        }
        let tint = Color32::from_white_alpha(self.opacity);
        match self.mode {
            Mode::Solid => {
                let [r, g, b, a] = self.rgba();
                for v in &mut mesh.vertices {
                    v.color = Color32::from_rgba_unmultiplied(r, g, b, a);
                }
                return;
            }
            Mode::Gradient => {
                let [from, to] = self.direction.ends(rect);
                let delta = to - from;
                let n = self.count() as f32;
                for v in &mut mesh.vertices {
                    let t = (v.pos - from).dot(delta) / delta.length_sq().max(f32::MIN_POSITIVE);
                    v.uv = egui::pos2((0.5 + t * (n - 1.)) / n, 0.5);
                    v.color = tint;
                }
            }
            Mode::Texture => {
                for v in &mut mesh.vertices {
                    v.uv = ((v.pos - rect.min) / TILE as f32).to_pos2();
                    v.color = tint;
                }
            }
        }
        // Hold handles for the frame even if the inspector closes. Allocate
        // outside the egui memory lock. Unused textures expire automatically.
        let key = Self {
            opacity: 255,
            direction: Direction::Right,
            ..self
        };
        let cached = ctx.memory_mut(|m| {
            m.caches
                .cache::<egui::cache::FrameCache<Slot, Brushes>>()
                .get(key)
        });
        mesh.texture_id = cached
            .get_or_init(|| {
                let (image, options) = if self.mode == Mode::Texture {
                    (
                        egui::ColorImage::from_rgba_unmultiplied([TILE, TILE], &self.tile()),
                        egui::TextureOptions::LINEAR_REPEAT,
                    )
                } else {
                    (
                        egui::ColorImage::from_rgb(
                            [self.count(), 1],
                            self.colors[..self.count()].as_flattened(),
                        ),
                        egui::TextureOptions::LINEAR,
                    )
                };
                ctx.load_texture("Bediz shape fill", image, options)
            })
            .id();
    }
}

type Slot = Arc<OnceLock<egui::TextureHandle>>;
#[derive(Default)]
struct Brushes;
impl egui::cache::ComputerMut<ShapeFill, Slot> for Brushes {
    fn compute(&mut self, _: ShapeFill) -> Slot {
        Slot::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        document::{self, AnnotationKind, Document},
        markup_tests::object,
        render, shapes,
    };
    use image::RgbaImage;

    fn sample(kind: AnnotationKind, brush: ShapeFill) -> Document {
        let mut shape = object(kind, [16., 16.], [112., 112.]);
        shape.color = [230, 10, 15, 64];
        shape.stroke_width = 4.;
        shape.shape_fill = Some(brush);
        Document {
            image: Arc::new(RgbaImage::new(128, 128)),
            annotations: vec![shape],
            geometry: Default::default(),
        }
    }

    #[test]
    fn border_and_interior_have_independent_colors_and_opacity() {
        let mut doc = sample(
            AnnotationKind::Rectangle,
            ShapeFill::solid([0, 0, 255, 144]),
        );
        let flat = render::flatten(&doc).unwrap();
        assert_eq!(flat.get_pixel(64, 64).0, [0, 0, 255, 144]);
        assert_eq!(flat.get_pixel(15, 64)[3], 64);
        assert!(flat.get_pixel(15, 64)[0] > 220);
        doc.annotations[0].fill = false;
        let outline = render::flatten(&doc).unwrap();
        assert_eq!(outline.get_pixel(64, 64)[3], 0);
        assert_eq!(outline.get_pixel(15, 64), flat.get_pixel(15, 64));
        doc.annotations[0].fill = true;
        doc.annotations[0].color[3] = 0;
        let no_border = render::flatten(&doc).unwrap();
        assert_eq!(no_border.get_pixel(15, 64)[3], 0);
        assert_eq!(no_border.get_pixel(64, 64), flat.get_pixel(64, 64));
        doc.annotations[0].color[3] = 64;
        doc.annotations[0].shape_fill.as_mut().unwrap().opacity = 0;
        assert_eq!(render::flatten(&doc).unwrap(), outline);
    }

    fn gradient() -> ShapeFill {
        ShapeFill {
            mode: Mode::Gradient,
            colors: [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255; 3]],
            stops: 4,
            ..ShapeFill::solid([255; 4])
        }
    }

    #[test]
    fn gradients_reach_every_stop_in_all_four_directions() {
        let rect = Rect::from_min_max(egui::pos2(16., 16.), egui::pos2(112., 112.));
        for (direction, _) in Direction::ALL {
            for stops in 2..=4 {
                let brush = ShapeFill {
                    direction,
                    stops,
                    ..gradient()
                };
                let mut doc = sample(AnnotationKind::Rectangle, brush);
                doc.annotations[0].color[3] = 0;
                let image = render::flatten(&doc).unwrap();
                let [a, b] = direction.ends(rect);
                for i in 0..stops {
                    let p = a.lerp(b, i as f32 / (stops - 1) as f32);
                    let pixel =
                        image.get_pixel(p.x.clamp(16., 111.) as u32, p.y.clamp(16., 111.) as u32);
                    assert_eq!(pixel[3], 255);
                    for (actual, expected) in pixel.0[..3].iter().zip(brush.colors[i as usize]) {
                        assert!(
                            actual.abs_diff(expected) <= 6,
                            "{direction:?} stop {i} of {stops}: {pixel:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn all_shapes_clip_their_live_mesh_and_export_with_the_same_silhouette() {
        let ctx = egui::Context::default();
        for (kind, name) in shapes::CHOICES.into_iter().chain(shapes::THREE_D) {
            let mut doc = sample(kind, ShapeFill::solid([255; 4]));
            doc.annotations[0].color[3] = 0;
            let reference = render::flatten(&doc).unwrap();
            let textures = Texture::ALL.into_iter().map(|(texture, _)| ShapeFill {
                mode: Mode::Texture,
                texture,
                ..gradient()
            });
            for brush in std::iter::once(gradient()).chain(textures) {
                doc.annotations[0].shape_fill = Some(brush);
                let flat = render::flatten(&doc).unwrap();
                let mut red = 0;
                let mut green = 0;
                for (pixel, expected) in flat.pixels().zip(reference.pixels()) {
                    assert!(pixel[3].abs_diff(expected[3]) <= 1, "{name} {brush:?}");
                    if pixel[3] == 255 {
                        red += usize::from(pixel[0] > pixel[1]);
                        green += usize::from(pixel[1] > pixel[0]);
                    }
                }
                assert!(red > 10 && green > 10, "{name} {brush:?} {red} {green}");
                if kind == AnnotationKind::Torus {
                    assert_eq!(flat.get_pixel(64, 64)[3], 0);
                }
                let output = ctx.run(Default::default(), |ctx| {
                    render::paint_annotations(
                        &ctx.layer_painter(egui::LayerId::background()),
                        &doc.annotations,
                        Pos2::ZERO,
                        1.5,
                    );
                });
                assert!(
                    output.shapes.iter().any(|s| matches!(&s.shape,
                    egui::Shape::Mesh(m) if m.is_valid() && !m.indices.is_empty()
                        && m.texture_id != egui::TextureId::default()
                        && m.vertices.iter().all(|v| v.uv.is_finite()))),
                    "{name} {brush:?}"
                );
            }
        }
    }

    #[test]
    fn shape_rotation_turns_the_fill_in_canvas_and_export_and_reopens_editable() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("turned.myimage");
        for (kind, name) in shapes::CHOICES.into_iter().chain(shapes::THREE_D) {
            let mut doc = sample(kind, gradient());
            let shape = &mut doc.annotations[0];
            shape.start.y = 42.;
            shape.end.y = 86.;
            shape.shape_angle = 90_000;
            let image = render::flatten(&doc).unwrap();
            assert_eq!(image.get_pixel(24, 64)[3], 0, "{name}");
            assert!(
                image
                    .enumerate_pixels()
                    .any(|(_, y, p)| y < 38 && p[3] > 100),
                "{name}"
            );
            if kind == AnnotationKind::Rectangle {
                assert!(image.get_pixel(64, 20)[0] > 210);
                assert!(image.get_pixel(64, 20)[1] < 50);
            }
            let out = ctx.run(Default::default(), |ctx| {
                render::paint_annotations(
                    &ctx.layer_painter(egui::LayerId::background()),
                    &doc.annotations,
                    Pos2::ZERO,
                    1.,
                );
            });
            let mesh = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => Some(m),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("No rotated fill for {name}"));
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| (39.0..=89.0).contains(&v.pos.x)),
                "{name}"
            );
            assert!(mesh.vertices.iter().any(|v| v.pos.y < 38.), "{name}");
            document::save_project(&doc, &path).unwrap();
            let reopened = document::load_project(&path).unwrap();
            assert_eq!(reopened.edit_state(), doc.edit_state());
            assert_eq!(render::flatten(&reopened).unwrap(), image);
        }
    }

    #[test]
    fn editable_project_preserves_fills_and_legacy_projects_use_the_outline_color() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("colors.myimage");
        let mut doc = sample(AnnotationKind::Rectangle, gradient());
        doc.annotations[0].shape_fill = None;
        let legacy = serde_json::to_value(&doc.annotations[0]).unwrap();
        assert!(legacy.get("shape_fill").is_none());
        let flat = render::flatten(&doc).unwrap();
        assert_eq!(flat.get_pixel(64, 64), flat.get_pixel(15, 64));
        for mode in [Mode::Solid, Mode::Gradient, Mode::Texture] {
            doc.annotations[0].shape_fill = Some(ShapeFill {
                mode,
                opacity: 137,
                texture: Texture::Weave,
                direction: Direction::UpRight,
                ..gradient()
            });
            document::save_project(&doc, &path).unwrap();
            let reopened = document::load_project(&path).unwrap();
            assert_eq!(reopened.edit_state(), doc.edit_state());
            assert_eq!(
                render::flatten(&reopened).unwrap(),
                render::flatten(&doc).unwrap()
            );
        }
        let mut json = serde_json::to_value(gradient()).unwrap();
        for count in [0, 1, 5, 255] {
            json["stops"] = serde_json::json!(count);
            assert!(serde_json::from_value::<ShapeFill>(json.clone()).is_err());
        }
    }
}
