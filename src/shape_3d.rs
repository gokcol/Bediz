//! The same perspective projection drives the editor, its hit targets and export.
//! Start with a small indexed solid, cull rear faces and light only the nearest
//! surface. No camera, background render thread or external 3D runtime.
use crate::{
    arrow_style::patterned_paths,
    document::{Annotation, AnnotationKind as Kind},
    shape_fill::ShapeFill,
};
use eframe::egui::{self, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::TAU,
    sync::{Arc, OnceLock},
};
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Pixmap, Transform};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct View {
    /// Keep the original flat drawing for legacy projects until a view is chosen.
    pub projected: bool,
    pub tilt: i16,
    pub turn: i16,
}

impl View {
    pub fn flat(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(self) -> bool {
        (-180..=180).contains(&self.tilt) && (-180..=180).contains(&self.turn)
    }
}

#[derive(Clone, Copy, Default)]
struct V(f32, f32, f32);
impl V {
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
    fn dot(self, b: Self) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    fn cross(self, b: Self) -> Self {
        Self(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }
    fn unit(self) -> Self {
        let d = self.dot(self).sqrt().max(1e-8);
        Self(self.0 / d, self.1 / d, self.2 / d)
    }
    fn yaw(self, (s, c): (f32, f32)) -> Self {
        Self(self.0 * c + self.2 * s, self.1, self.2 * c - self.0 * s)
    }
    fn pitch(self, (s, c): (f32, f32)) -> Self {
        Self(self.0, self.1 * c + self.2 * s, self.2 * c - self.1 * s)
    }
    fn light(self) -> f32 {
        // Soft key light from the upper left, plus a small rim highlight.
        let diffuse = self.dot(V(-0.44, -0.64, 0.63)).max(0.);
        let specular = self.dot(V(-0.25, -0.35, 0.903)).max(0.).powi(24);
        0.60 + 0.47 * diffuse + 0.14 * specular
    }
}

#[derive(Default)]
struct Model {
    points: Vec<V>,
    normals: Vec<V>,
    // Adjacent triangles in the same patch share a smooth surface or plane.
    faces: Vec<([usize; 3], usize)>,
}
impl Model {
    fn vertex(&mut self, v: V, normal: V) -> usize {
        let id = self.points.len();
        self.points.push(v);
        self.normals.push(normal);
        id
    }
    fn quad(&mut self, a: usize, b: usize, c: usize, d: usize, patch: usize) {
        self.faces.extend([([a, b, c], patch), ([a, c, d], patch)]);
    }
    fn new(kind: Kind) -> Self {
        let mut m = Self::default();
        match kind {
            Kind::Torus => {
                let (n, k) = (72, 32);
                for i in 0..n {
                    let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
                    for j in 0..k {
                        let (v, u) = (TAU * j as f32 / k as f32).sin_cos();
                        let radius = 0.72 + 0.28 * u;
                        m.vertex(V(c * radius, s * radius, 0.28 * v), V(c * u, s * u, v));
                        let next = (i + 1) % n;
                        let other = (j + 1) % k;
                        m.quad(i * k + j, next * k + j, next * k + other, i * k + other, 0);
                    }
                }
            }
            Kind::Sphere => {
                let (n, k) = (64, 32);
                // Share each pole across all longitudes. Duplicate vertices
                // create false silhouette edges and ink over the pole.
                let north = m.vertex(V(0., -1., 0.), V(0., -1., 0.));
                let south = m.vertex(V(0., 1., 0.), V(0., 1., 0.));
                for j in 1..k {
                    let (y, r) = (TAU * (j as f32 / k as f32 - 0.5) * 0.5).sin_cos();
                    for i in 0..n {
                        let (s, c) = (TAU * i as f32 / n as f32).sin_cos();
                        let v = V(c * r, y, s * r);
                        let a = m.vertex(v, v);
                        let b = 2 + (j - 1) * n + (i + 1) % n;
                        // One equator and meridian make orientation visible.
                        let group = (i >= n / 2) as usize + 2 * (j >= k / 2) as usize;
                        if j == 1 {
                            m.faces.push(([north, a, b], group));
                        }
                        if j == k - 1 {
                            m.faces.push(([a, b, south], group));
                        } else {
                            m.quad(a, b, b + n, a + n, group);
                        }
                    }
                }
            }
            Kind::Tetrahedron => {
                for v in [
                    V(0., -1.25, 0.),
                    V(-1., 0.65, -0.58),
                    V(1., 0.65, -0.58),
                    V(0., 0.65, 1.15),
                ] {
                    m.vertex(v, V::default());
                }
                m.faces.extend([
                    ([0, 1, 2], 0),
                    ([0, 1, 3], 1),
                    ([0, 2, 3], 2),
                    ([1, 2, 3], 3),
                ]);
            }
            _ => {
                let n = match kind {
                    Kind::Prism => 4,
                    Kind::HexagonalPrism => 6,
                    _ => 72,
                };
                let cone = kind == Kind::Cone;
                for i in 0..n {
                    let angle = TAU * (i as f32 + if n == 4 { 0.5 } else { 0. }) / n as f32;
                    let (s, c) = angle.sin_cos();
                    let normal = V(c, if cone { -0.5 } else { 0. }, s).unit();
                    m.vertex(V(c, 1., s), normal);
                    if !cone {
                        m.vertex(V(c, -1., s), normal);
                    }
                }
                let bottom = m.vertex(V(0., 1., 0.), V::default());
                let top = m.vertex(V(0., -1., 0.), V::default());
                for i in 0..n {
                    let (a, b) = (i, (i + 1) % n);
                    if cone {
                        m.faces.extend([([bottom, a, b], 1), ([top, a, b], 0)]);
                    } else {
                        m.faces.extend([
                            ([bottom, 2 * a, 2 * b], 1),
                            ([top, 2 * a + 1, 2 * b + 1], 2),
                        ]);
                        m.quad(
                            2 * a,
                            2 * b,
                            2 * b + 1,
                            2 * a + 1,
                            if n > 6 { 0 } else { i + 3 },
                        );
                    }
                }
            }
        }
        m
    }
}

#[derive(Clone, Copy)]
struct Face {
    ids: [usize; 3],
    light: [f32; 3],
}
struct Projection {
    points: Vec<Pos2>,
    depth: Vec<f32>,
    faces: Vec<Face>,
    lines: Vec<Vec<Pos2>>,
}
type Edge = (usize, usize);
fn pair(a: usize, b: usize) -> Edge {
    (a.min(b), a.max(b))
}
fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

impl Projection {
    fn new(kind: Kind, view: View, rect: Rect, roll: i32) -> Self {
        let model = Model::new(kind);
        let pitch = (view.tilt as f32 + if kind == Kind::Torus { -19. } else { 24. })
            .to_radians()
            .sin_cos();
        let yaw = (view.turn as f32).to_radians().sin_cos();
        let initial = if kind == Kind::Torus {
            0.0_f32
        } else {
            -27.0_f32
        }
        .to_radians()
        .sin_cos();
        let orient = |v: V| v.yaw(initial).pitch(pitch).yaw(yaw);
        let eye = V(0., 0., 7.);
        let vertices: Vec<_> = model.points.into_iter().map(orient).collect();
        let normals: Vec<_> = model.normals.into_iter().map(orient).collect();
        let rotation = crate::rotation::Rotation::new(roll);
        let lit = |v: V| {
            let xy = rotation.vector(Vec2::new(v.0, v.1));
            V(xy.x, xy.y, v.2).light()
        };
        let depth: Vec<_> = vertices.iter().map(|v| 1. / (eye.2 - v.2)).collect();
        let mut points: Vec<_> = vertices
            .iter()
            .zip(&depth)
            .map(|(v, q)| Pos2::new(v.0 * q, v.1 * q))
            .collect();
        // Uniform fit in model space preserves foreshortening when a ring
        // turns edge-on. The user can stretch the object via its handles.
        let extent = Rect::from_points(&points);
        for p in &mut points {
            *p = rect.center() + (*p - extent.center()) * (rect.size() / extent.size().max_elem());
        }
        let mut faces = Vec::new();
        let mut edges = BTreeMap::new();
        for (ids @ [a, b, c], group) in model.faces {
            let normal = vertices[b]
                .sub(vertices[a])
                .cross(vertices[c].sub(vertices[a]))
                .unit();
            // The torus has an inward-facing rim, so use its analytic normal.
            let outward = if kind == Kind::Torus {
                normals[a]
            } else {
                vertices[a]
            };
            let normal = if normal.dot(outward) < 0. {
                V(-normal.0, -normal.1, -normal.2)
            } else {
                normal
            };
            if normal.dot(eye.sub(vertices[a])) <= 0. {
                continue;
            }
            let smooth = matches!(kind, Kind::Torus | Kind::Sphere)
                || group == 0 && matches!(kind, Kind::Cylinder | Kind::Cone);
            let light = ids.map(|i| {
                if smooth && normals[i].dot(normals[i]) > 0.1 {
                    lit(normals[i])
                } else if kind == Kind::Cone && group == 0 {
                    0.95
                } else {
                    lit(normal)
                }
            });
            faces.push(Face { ids, light });
            for edge in [pair(a, b), pair(b, c), pair(c, a)] {
                edges
                    .entry(edge)
                    .and_modify(|g: &mut Option<usize>| {
                        if *g == Some(group) {
                            *g = None;
                        }
                    })
                    .or_insert(Some(group));
            }
        }
        let mut projection = Self {
            points,
            depth,
            faces,
            lines: vec![],
        };
        // Only silhouettes and shared creases are inked. Clip the back of
        // the ring against its front lip when the hole closes in projection.
        let mut visible = BTreeSet::new();
        for ((a, b), group) in edges {
            if group.is_none() {
                continue;
            }
            let p = projection.points[a].lerp(projection.points[b], 0.5);
            if kind == Kind::Torus
                && projection.depth_at(p)
                    > (projection.depth[a] + projection.depth[b]) * 0.5 + 0.0001
            {
                continue;
            }
            visible.insert((a, b));
        }
        // Chain edges so dash spacing continues around the object.
        let mut adjacent = vec![Vec::new(); projection.points.len()];
        for &(a, b) in &visible {
            adjacent[a].push(b);
            adjacent[b].push(a);
        }
        while let Some((a, mut b)) = visible.pop_first() {
            let mut path = vec![projection.points[a], projection.points[b]];
            while let Some(&next) = adjacent[b].iter().find(|&&c| visible.remove(&pair(b, c))) {
                path.push(projection.points[next]);
                b = next;
                if a == b {
                    break;
                }
            }
            projection.lines.push(path);
        }
        projection
    }

    fn depth_at(&self, p: Pos2) -> f32 {
        self.faces
            .iter()
            .map(|face| {
                let [a, b, c] = face.ids.map(|i| self.points[i]);
                let det = cross(b - a, c - a);
                if det.abs() < 1e-8 {
                    return 0.;
                }
                let v = cross(p - a, c - a) / det;
                let w = cross(b - a, p - a) / det;
                if v < 0. || w < 0. || v + w > 1. {
                    return 0.;
                }
                let [x, y, z] = face.ids.map(|i| self.depth[i]);
                x * (1. - v - w) + y * v + z * w
            })
            .fold(0., f32::max)
    }

    fn shade(&self, canvas: &mut Pixmap, scale: Vec2) {
        let w = canvas.width() as usize;
        let h = canvas.height() as usize;
        let mut z = vec![0f32; w * h];
        let mut light = vec![0u8; w * h];
        for face in &self.faces {
            let [a, b, c] = face
                .ids
                .map(|i| (self.points[i].to_vec2() * scale).to_pos2());
            let det = cross(b - a, c - a);
            if det.abs() < 1e-8 {
                continue;
            }
            let [za, zb, zc] = face.ids.map(|i| self.depth[i]);
            let [la, lb, lc] = face.light;
            let bounds = Rect::from_points(&[a, b, c]);
            let x0 = bounds.left().floor() as usize;
            let x1 = (bounds.right().ceil() as usize).min(w);
            let dv = (c.y - a.y) / det;
            let dw = (a.y - b.y) / det;
            for y in bounds.top().floor() as usize..(bounds.bottom().ceil() as usize).min(h) {
                let offset = Pos2::new(x0 as f32 + 0.5, y as f32 + 0.5) - a;
                let v0 = cross(offset, c - a) / det;
                let w0 = cross(b - a, offset) / det;
                for x in x0..x1 {
                    let v = v0 + dv * (x - x0) as f32;
                    let r = w0 + dw * (x - x0) as f32;
                    let u = 1. - v - r;
                    if u.min(v).min(r) < -0.00001 {
                        continue;
                    }
                    let depth = u * za + v * zb + r * zc;
                    let k = y * w + x;
                    if depth > z[k] {
                        z[k] = depth;
                        light[k] = ((u * la + v * lb + r * lc) * 200.) as u8;
                    }
                }
            }
        }
        for (pixel, l) in canvas
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(light)
        {
            if l == 0 {
                pixel.fill(0);
                continue;
            }
            let a = u16::from(pixel[3]);
            for c in &mut pixel[..3] {
                let base = u16::from(*c);
                *c = if l < 200 {
                    (base * u16::from(l) + 100) / 200
                } else {
                    base + (a - base) * u16::from(l - 200) / 90
                } as u8;
            }
        }
    }
}

// Pointer movement and arrow connections use the same silhouette. Cache a
// few normalized geometries, never any screenshot data or depth buffers.
fn interaction_geometry(kind: Kind, view: View) -> std::rc::Rc<Projection> {
    type Entry = (Kind, View, std::rc::Rc<Projection>);
    thread_local! {
        static CACHE: std::cell::RefCell<Vec<Entry>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    CACHE.with_borrow_mut(|cache| {
        if let Some(i) = cache.iter().position(|(k, v, _)| *k == kind && *v == view) {
            let entry = cache.remove(i);
            let result = entry.2.clone();
            cache.push(entry);
            return result;
        }
        // Use a fixed side length so the visibility epsilon is independent
        // of the size of a document or its zoom level.
        let projection = std::rc::Rc::new(Projection::new(
            kind,
            view,
            Rect::from_center_size(Pos2::ZERO, Vec2::splat(256.)),
            0,
        ));
        if cache.len() == 4 {
            cache.remove(0);
        }
        cache.push((kind, view, projection.clone()));
        projection
    })
}

/// Outermost intersection of the connector's ray with the visible solid.
/// Taking the farthest crossing skips inner edges and the hole in a torus.
pub(crate) fn attachment(kind: Kind, view: View, size: Vec2, direction: Vec2) -> Option<Vec2> {
    let projection = interaction_geometry(kind, view);
    let dir = direction.normalized();
    let mut distance = 0.0_f32;
    for pair in projection.lines.iter().flat_map(|path| path.windows(2)) {
        let p = pair[0].to_vec2() * size / 256.;
        let edge = (pair[1] - pair[0]) * size / 256.;
        let det = cross(dir, edge);
        if det.abs() < 1e-7 {
            continue;
        }
        let t = cross(p, dir) / det;
        if (0.0..=1.0).contains(&t) {
            distance = distance.max(cross(p, edge) / det);
        }
    }
    (distance > 0.).then_some(dir * distance)
}

pub(crate) fn hit(a: &Annotation, rect: Rect, at: Pos2, tolerance: f32) -> bool {
    if !rect.is_positive() || !rect.expand(tolerance).contains(at) {
        return false;
    }
    let p = interaction_geometry(a.kind, a.view_3d);
    let scale = rect.size() / 256.;
    let relative = at - rect.center();
    (a.fill && p.depth_at((relative / scale).to_pos2()) > 0.)
        || p.lines.iter().any(|line| {
            line.windows(2).any(|s| {
                let edge = (s[1] - s[0]) * scale;
                let offset = relative - s[0].to_vec2() * scale;
                let t = (offset.dot(edge) / edge.length_sq().max(1e-8)).clamp(0., 1.);
                (edge * t - offset).length() <= tolerance
            })
        })
}

fn frame(a: &Annotation) -> Rect {
    Rect::from_two_pos(Pos2::new(a.start.x, a.start.y), Pos2::new(a.end.x, a.end.y))
        .expand(a.stroke_width * 0.5 + 1.)
}

/// Crop the temporary color/depth buffers to the object, with an upper bound
/// even for a large expanded canvas. Supersample small silhouettes.
fn raster(a: &Annotation, max_pixels: f32, max_side: f32, density: f32) -> Option<Pixmap> {
    let outer = frame(a);
    let size = outer.size();
    let rect = Rect::from_min_size(Pos2::ZERO, size).shrink(a.stroke_width * 0.5 + 1.);
    if !rect.is_positive() {
        return None;
    }
    let sampling = (2. * density)
        .min(max_side / size.max_elem())
        .min((max_pixels / outer.area()).sqrt());
    let w = (size.x * sampling).round().max(1.) as u32;
    let h = (size.y * sampling).round().max(1.) as u32;
    let mut pixmap = Pixmap::new(w, h)?;
    let scale = Vec2::new(w as f32, h as f32) / size;
    let transform = Transform::from_scale(scale.x, scale.y);
    let projection = Projection::new(a.kind, a.view_3d, rect, a.shape_angle);
    if a.fill {
        let fill = a.shape_fill.unwrap_or_else(|| ShapeFill::solid(a.color));
        let path = PathBuilder::from_rect(tiny_skia::Rect::from_xywh(
            rect.left(),
            rect.top(),
            rect.width(),
            rect.height(),
        )?);
        fill.paint(&mut pixmap, &path, rect, transform);
        projection.shade(&mut pixmap, scale);
    }
    let [r, g, b, alpha] = a.color;
    if alpha > 0 {
        let mut path = PathBuilder::new();
        for line in projection.lines {
            for points in patterned_paths(&line, false, a.arrow.pattern, a.stroke_width) {
                if let Some((first, rest)) = points.split_first() {
                    path.move_to(first.x, first.y);
                    for p in rest {
                        path.line_to(p.x, p.y);
                    }
                }
            }
        }
        let mut paint = Paint::default();
        paint.set_color_rgba8(r, g, b, alpha);
        let stroke = tiny_skia::Stroke {
            width: a.stroke_width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        if let Some(path) = path.finish() {
            pixmap.stroke_path(&path, &paint, &stroke, transform, None);
        }
    }
    Some(pixmap)
}

pub(crate) fn paint(overlay: &mut Pixmap, a: &Annotation, transform: Transform) {
    let density = transform
        .sx
        .hypot(transform.ky)
        .max(transform.sy.hypot(transform.kx));
    let Some(pixmap) = raster(a, 4_194_304., 4096., density) else {
        return;
    };
    let rect = frame(a);
    let map = transform.pre_translate(rect.min.x, rect.min.y).pre_scale(
        rect.width() / pixmap.width() as f32,
        rect.height() / pixmap.height() as f32,
    );
    overlay.draw_pixmap(
        0,
        0,
        pixmap.as_ref(),
        &tiny_skia::PixmapPaint {
            quality: tiny_skia::FilterQuality::Bilinear,
            ..Default::default()
        },
        map,
        None,
    );
}

// Reuse one texture while an object is idle or moved. Rotation changes the lighting.
// An unused entry lives for only one more frame.
type Slot = Arc<OnceLock<Option<egui::TextureHandle>>>;
#[derive(Default)]
struct Views;
#[derive(Clone, Copy, Hash)]
struct Key {
    kind: u8,
    view: View,
    roll: i32,
    width: u32,
    height: u32,
    border: [u8; 4],
    stroke: u32,
    pattern: u8,
    fill: Option<ShapeFill>,
    budget: u32,
}
impl egui::cache::ComputerMut<Key, Slot> for Views {
    fn compute(&mut self, _: Key) -> Slot {
        Slot::default()
    }
}
pub(crate) fn preview(ctx: &egui::Context, a: &Annotation, budget: u32) -> Option<egui::Shape> {
    let rect = frame(a);
    let key = Key {
        kind: a.kind as u8,
        view: a.view_3d,
        roll: a.shape_angle,
        width: rect.width().to_bits(),
        height: rect.height().to_bits(),
        border: a.color,
        stroke: a.stroke_width.to_bits(),
        pattern: a.arrow.pattern as u8,
        fill: a
            .fill
            .then_some(a.shape_fill.unwrap_or_else(|| ShapeFill::solid(a.color))),
        budget,
    };
    let cached = ctx.memory_mut(|m| {
        m.caches
            .cache::<egui::cache::FrameCache<Slot, Views>>()
            .get(key)
    });
    let texture = cached
        .get_or_init(|| {
            let max_side = ctx.input(|i| i.max_texture_side.min(2048)) as f32;
            let pixmap = raster(a, budget as f32, max_side, 1.)?;
            let image = egui::ColorImage::from_rgba_premultiplied(
                [pixmap.width() as usize, pixmap.height() as usize],
                pixmap.data(),
            );
            Some(ctx.load_texture("Bediz projected shape", image, egui::TextureOptions::LINEAR))
        })
        .as_ref()?;
    Some(egui::Shape::image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
        egui::Color32::WHITE,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        document::{self, Document},
        markup_tests::object,
        render, shapes,
    };
    use image::{Rgba, RgbaImage};

    fn shape(kind: Kind, tilt: i16, turn: i16) -> Annotation {
        let mut a = object(kind, [16., 16.], [176., 176.]);
        a.color = [29, 54, 111, 255];
        a.stroke_width = 2.;
        a.view_3d = View {
            projected: true,
            tilt,
            turn,
        };
        a.shape_fill = Some(ShapeFill::solid([58, 147, 241, 255]));
        a
    }
    fn document(a: Annotation) -> Document {
        Document {
            image: Arc::new(RgbaImage::new(192, 192)),
            annotations: vec![a],
            geometry: Default::default(),
        }
    }
    #[test]
    fn projected_views_are_editable_and_turn_in_depth() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        for (kind, name) in shapes::THREE_D {
            let front = render::flatten(&document(shape(kind, 0, 0))).unwrap();
            let mut d = document(shape(kind, 32, -45));
            let tilted = render::flatten(&d).unwrap();
            assert!(
                front
                    .pixels()
                    .zip(tilted.pixels())
                    .filter(|(p, q)| p != q)
                    .count()
                    > 300,
                "{name}"
            );
            assert!(
                tilted.pixels().filter(|p| p[3] > 100).count() > 450,
                "{name}"
            );
            let mut shades = std::collections::BTreeSet::new();
            for p in tilted.pixels().filter(|p| p[3] == 255 && p[2] > 120) {
                shades.insert(p[2]);
            }
            assert!(shades.len() >= 2, "{name} {shades:?}");
            d.annotations[0].shape_angle = 18_000;
            let path = dir.path().join("view.myimage");
            document::save_project(&d, &path).unwrap();
            let reopened = document::load_project(&path).unwrap();
            assert_eq!(reopened.edit_state(), d.edit_state());
            assert_eq!(
                render::flatten(&reopened).unwrap(),
                render::flatten(&d).unwrap()
            );
            let frame = ctx.run(Default::default(), |ctx| {
                render::paint_annotations(
                    &ctx.layer_painter(egui::LayerId::background()),
                    &reopened.annotations,
                    Pos2::ZERO,
                    1.,
                )
            });
            assert!(frame.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Mesh(m) if !m.indices.is_empty() && m.texture_id!=egui::TextureId::default())));
        }
    }

    #[test]
    fn projected_edges_follow_tilt_and_front_faces_keep_one_layer_of_opacity() {
        let mut ring = shape(Kind::Torus, 109, 0);
        let bounds = Rect::from_min_max(Pos2::new(16., 16.), Pos2::new(176., 176.));
        let edge = attachment(ring.kind, ring.view_3d, bounds.size(), Vec2::Y).unwrap();
        assert!(edge.y > 15. && edge.y < 32.);
        ring.fill = false;
        assert!(hit(&ring, bounds, bounds.center() + edge, 2.));
        assert!(!hit(&ring, bounds, bounds.center(), 2.));
        ring.fill = true;
        ring.color[3] = 0;
        ring.shape_fill = Some(ShapeFill {
            mode: crate::shape_fill::Mode::Texture,
            ..ShapeFill::solid([18, 42, 82, 131])
        });
        let rendered = render::flatten(&document(ring)).unwrap();
        assert_eq!(rendered.get_pixel(96, 96)[3], 131);
        assert!(rendered.pixels().all(|pixel| pixel[3] <= 131));
        assert_ne!(rendered.get_pixel(96, 96), rendered.get_pixel(99, 99));
    }

    #[test]
    fn flat_shapes_reject_invalid_spatial_angles() {
        let mut a = shape(Kind::Ellipse, 12, 20);
        assert!(document::validate_annotation(&a).is_err());
        a.kind = Kind::Cone;
        assert!(document::validate_annotation(&a).is_ok());
        a.view_3d.turn = 181;
        assert!(document::validate_annotation(&a).is_err());
        a.view_3d.turn = 0;
        a.shape_angle = 180_001;
        assert!(document::validate_annotation(&a).is_err());
    }

    #[test]
    fn edge_on_torus_occludes_the_hole_in_render_and_hit_testing() {
        let rect = Rect::from_min_max(Pos2::new(16., 16.), Pos2::new(176., 176.));
        for (angle, covered) in [(0, false), (109, true)] {
            let a = shape(Kind::Torus, angle, 0);
            assert_eq!(hit(&a, rect, rect.center(), 2.), covered);
            let image = render::flatten(&document(a)).unwrap();
            assert_eq!(image.get_pixel(96, 96)[3] != 0, covered);
        }
    }

    #[test]
    #[ignore = "Draw a local visual test sheet of generated editable shapes"]
    fn shape_view_sheet() {
        let mut annotations = vec![];
        for (i, (kind, _)) in shapes::THREE_D.into_iter().enumerate() {
            for (j, (tilt, turn)) in [(0, 0), (33, 42), (-55, 65), (75, 85)]
                .into_iter()
                .enumerate()
            {
                let mut a = shape(kind, tilt, turn);
                for p in [&mut a.start, &mut a.end] {
                    p.x += i as f32 * 192.;
                    p.y += j as f32 * 192.;
                }
                if j == 2 {
                    a.fill = false;
                }
                if j == 3 {
                    a.shape_fill = Some(ShapeFill {
                        mode: crate::shape_fill::Mode::Gradient,
                        ..ShapeFill::solid([58, 112, 230, 255])
                    });
                }
                annotations.push(a);
            }
        }
        let doc = Document {
            image: Arc::new(RgbaImage::from_pixel(
                192 * 7,
                192 * 4,
                Rgba([245, 248, 253, 255]),
            )),
            annotations,
            geometry: Default::default(),
        };
        let Some(output) = std::env::var_os("BEDIZ_SHAPE_SHEET") else {
            return;
        };
        let path = std::path::PathBuf::from(output);
        document::save_project(&doc, &path.with_extension("myimage")).unwrap();
        let reopened = document::load_project(&path.with_extension("myimage")).unwrap();
        assert_eq!(doc.edit_state(), reopened.edit_state());
        render::flatten(&reopened).unwrap().save(path).unwrap();
    }
}
