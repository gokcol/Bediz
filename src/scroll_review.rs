//! Optional post-stitch review. All edits are in the original capture's
//! pixel coordinates. The review never resizes or rewrites the source.
use super::*;
use crate::scroll_capture::FixedEdges;
use image::RgbaImage;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Band {
    axis: usize,
    start: u32,
    count: u32,
}

pub(super) struct Review {
    image: RgbaImage,
    at: DateTime<Local>,
    marks: [Vec<u32>; 2],
    bounds: [(u32, u32); 2],
    proposed: Band,
    cuts: Vec<Band>,
    overview: Option<egui::TextureHandle>,
    zoom: Option<(Band, bool, egui::TextureHandle)>,
    after: bool,
    inspect: [u32; 2],
}

fn remaining(n: u32, axis: usize, cuts: &[Band]) -> Vec<u32> {
    let mut kept = vec![true; n as usize];
    for band in cuts.iter().filter(|b| b.axis == axis) {
        kept[band.start as usize..(band.start + band.count) as usize].fill(false);
    }
    kept.iter()
        .enumerate()
        .filter_map(|(i, k)| k.then_some(i as u32))
        .collect()
}

// Compact into the consumed image. Peak scratch space is O(width + height).
fn trim(image: RgbaImage, cuts: &[Band]) -> RgbaImage {
    if cuts.is_empty() {
        return image;
    }
    let (w, h) = image.dimensions();
    let xs = remaining(w, 0, cuts);
    let ys = remaining(h, 1, cuts);
    let (nw, nh) = (xs.len() as u32, ys.len() as u32);
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for x in xs {
        let start = x as usize * 4;
        if let Some(last) = spans.last_mut()
            && last.1 == start
        {
            last.1 += 4;
        } else {
            spans.push((start, start + 4));
        }
    }
    let mut out = image.into_raw();
    let mut to = 0;
    for y in ys {
        let row = y as usize * w as usize * 4;
        for &(start, end) in &spans {
            out.copy_within(row + start..row + end, to);
            to += end - start;
        }
    }
    out.truncate(to);
    RgbaImage::from_raw(nw, nh, out).unwrap()
}

impl Review {
    pub(super) fn new(
        image: RgbaImage,
        mut marks: [Vec<u32>; 2],
        edges: FixedEdges,
        at: DateTime<Local>,
    ) -> Self {
        let bounds = [
            (edges.left, image.width() - edges.right),
            (edges.top, image.height() - edges.bottom),
        ];
        for (axis, m) in marks.iter_mut().enumerate() {
            m.retain(|v| *v > bounds[axis].0 && *v < bounds[axis].1);
            m.sort_unstable();
            m.dedup();
        }
        let axis = usize::from(marks[0].is_empty());
        let start = marks[axis]
            .first()
            .copied()
            .unwrap_or((bounds[axis].0 + bounds[axis].1) / 2);
        Self {
            inspect: [image.width() / 2, image.height() / 2],
            image,
            at,
            marks,
            bounds,
            proposed: Band {
                axis,
                start,
                count: 0,
            },
            cuts: vec![],
            overview: None,
            zoom: None,
            after: false,
        }
    }
    fn valid(&self, band: Band) -> bool {
        let (lo, hi) = self.bounds[band.axis];
        let end = band.start.saturating_add(band.count);
        band.count > 0
            && band.start >= lo
            && end <= hi
            && self.cuts.len() < 64
            && !self
                .cuts
                .iter()
                .any(|b| b.axis == band.axis && b.start < end && band.start < b.start + b.count)
            && self
                .cuts
                .iter()
                .filter(|b| b.axis == band.axis)
                .map(|b| b.count)
                .sum::<u32>()
                + band.count
                < hi - lo
    }
    fn detail(&mut self, ctx: &egui::Context) -> &egui::TextureHandle {
        let b = self.proposed;
        if self
            .zoom
            .as_ref()
            .is_none_or(|(prev, after, _)| *prev != b || *after != self.after)
        {
            let (w, h) = self.image.dimensions();
            let mut cuts = self.cuts.clone();
            if self.after && self.valid(b) {
                cuts.push(b);
            }
            let [mut xs, mut ys] = [remaining(w, 0, &cuts), remaining(h, 1, &cuts)];
            let x = if b.axis == 0 {
                xs.partition_point(|&v| v < b.start)
            } else {
                xs.partition_point(|&v| v < self.inspect[0])
            };
            let y = if b.axis == 1 {
                ys.partition_point(|&v| v < b.start)
            } else {
                ys.partition_point(|&v| v < self.inspect[1])
            };
            let crop = |a: &mut Vec<u32>, center: usize, n: usize| {
                let from = center.saturating_sub(n / 2).min(a.len().saturating_sub(n));
                a.drain(..from);
                a.truncate(n);
            };
            crop(&mut xs, x, 600);
            crop(&mut ys, y, 102);
            let detail = RgbaImage::from_fn(xs.len() as u32, ys.len() as u32, |i, j| {
                *self.image.get_pixel(xs[i as usize], ys[j as usize])
            });
            self.zoom = Some((
                b,
                self.after,
                ctx.load_texture(
                    "seam-detail",
                    crate::image_loading::color_image(&detail),
                    egui::TextureOptions::NEAREST,
                ),
            ));
        }
        &self.zoom.as_ref().unwrap().2
    }
    fn body(&mut self, ui: &mut egui::Ui) {
        let dims = [self.image.width(), self.image.height()];
        let mut axis = self.proposed.axis;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut axis, 1, "Rows");
            ui.selectable_value(&mut axis, 0, "Columns");
            if axis != self.proposed.axis {
                let (lo, hi) = self.bounds[axis];
                self.proposed = Band {
                    axis,
                    start: self.marks[axis].first().copied().unwrap_or((lo + hi) / 2),
                    count: 0,
                };
            }
            let pos = self.proposed.start;
            let marks = &self.marks[axis];
            let i = marks.partition_point(|&m| m < pos);
            if ui
                .add_enabled(i > 0, egui::Button::new("‹ Previous"))
                .clicked()
            {
                self.proposed.start = marks[i - 1];
                self.proposed.count = 0;
            }
            let j = marks.partition_point(|&m| m <= pos);
            if ui
                .add_enabled(j < marks.len(), egui::Button::new("Next ›"))
                .clicked()
            {
                self.proposed.start = marks[j];
                self.proposed.count = 0;
            }
            ui.weak(format!("{} joins", marks.len()));
        });
        let (lo, hi) = self.bounds[axis];
        let color = appearance::palette(ui.ctx()).accent;
        let handle = self.overview.get_or_insert_with(|| {
            let scale = (900. / dims[0] as f64).min(420. / dims[1] as f64).min(1.);
            let [w, h] = dims.map(|n| ((n as f64 * scale).round() as u32).max(1));
            let small = RgbaImage::from_fn(w, h, |x, y| {
                *self.image.get_pixel(x * dims[0] / w, y * dims[1] / h)
            });
            ui.ctx().load_texture(
                "scroll-review",
                crate::image_loading::color_image(&small),
                Default::default(),
            )
        });
        let (r, response) = ui.allocate_exact_size(
            Vec2::new(
                ui.available_width(),
                (ui.ctx().content_rect().height() * 0.27).clamp(92., 230.),
            ),
            egui::Sense::click_and_drag(),
        );
        let size = Vec2::new(dims[0] as f32, dims[1] as f32);
        let rect = Rect::from_center_size(r.center(), size * (r.size() / size).min_elem());
        ui.painter()
            .rect_filled(r, 6, appearance::palette(ui.ctx()).border);
        ui.painter().image(
            handle.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
            Color32::WHITE,
        );
        if let Some(p) = response.interact_pointer_pos() {
            let pos = (p - rect.min) / rect.size();
            let inspect = std::array::from_fn(|i| {
                ((pos[i] * dims[i] as f32).round() as u32).min(dims[i] - 1)
            });
            if self.inspect != inspect {
                self.inspect = inspect;
                self.zoom = None;
            }
            self.proposed.start = inspect[axis].clamp(lo, hi - 1);
        }
        let highlight = |b: Band, c: Color32| {
            let mut band = rect;
            let scale = rect.size()[b.axis] / dims[b.axis] as f32;
            band.min[b.axis] += b.start as f32 * scale;
            band.max[b.axis] = band.min[b.axis] + (b.count as f32 * scale).max(2.);
            ui.painter().rect_filled(band.intersect(rect), 0, c);
        };
        for &b in &self.cuts {
            highlight(b, Color32::from_rgba_unmultiplied(212, 48, 59, 170));
        }
        highlight(self.proposed, color.gamma_multiply(0.8));
        let mut focus = self.inspect;
        focus[axis] = self.proposed.start;
        let marker = rect.min
            + rect.size()
                * egui::vec2(
                    focus[0] as f32 / dims[0] as f32,
                    focus[1] as f32 / dims[1] as f32,
                );
        ui.painter().circle(
            marker,
            4.,
            color,
            egui::Stroke::new(1.5_f32, Color32::WHITE),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Start pixel");
            ui.add(egui::DragValue::new(&mut self.proposed.start).range(lo..=hi - 1));
            ui.label("Remove");
            let max = (hi - self.proposed.start).min(hi - lo - 1);
            self.proposed.count = self.proposed.count.min(max);
            ui.add(
                egui::DragValue::new(&mut self.proposed.count)
                    .range(0..=max)
                    .suffix(" px"),
            );
            ui.selectable_value(&mut self.after, false, "Before");
            ui.selectable_value(&mut self.after, true, "After");
        });
        let max = ui.available_width();
        let tex = self.detail(ui.ctx());
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new(tex).max_width(max));
        });
        let valid = self.valid(self.proposed);
        ui.horizontal_wrapped(|ui| {
            if appearance::action_button(ui, "Trim strip", Icon::Remove, valid, true).clicked() {
                self.cuts.push(self.proposed);
                self.proposed.count = 0;
                self.zoom = None;
            }
            if appearance::action_button(ui, "Undo trim", Icon::Back, !self.cuts.is_empty(), false)
                .clicked()
            {
                self.proposed = self.cuts.pop().unwrap();
                self.after = false;
                self.zoom = None;
            }
            let mut size = dims;
            for b in &self.cuts {
                size[b.axis] -= b.count;
            }
            ui.weak(format!(
                "{} × {} px · {} trims",
                size[0],
                size[1],
                self.cuts.len()
            ));
        });
        if self.proposed.count > 0 {
            ui.label(if valid {
                "Choose Trim strip to include this change."
            } else {
                "Keep some content and avoid overlapping earlier trims."
            });
        }
    }
}

impl MyImageApp {
    pub(super) fn scroll_review_ui(&mut self, ctx: &egui::Context) {
        let Some(review) = &mut self.scroll_review else {
            return;
        };
        let mut save = false;
        let mut original = false;
        let response = Dialog::new(
            "Review joins",
            "Click to inspect a join. Trim repeated rows or columns. Esc keeps the original.",
            Icon::ScrollCapture,
            658.,
        )
        .modal(ctx, egui::Id::new("seam-review"), |ui| {
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 202.).max(120.))
                .show(ui, |ui| review.body(ui));
            dialogs::actions(ui, |ui| {
                original = dialogs::secondary(ui, "Keep original", Icon::Back).clicked();
                save = appearance::action_button(
                    ui,
                    "Save trimmed",
                    Icon::Save,
                    !review.cuts.is_empty() && review.proposed.count == 0,
                    true,
                )
                .clicked();
            });
        });
        if save || original || response.should_close() {
            let Review {
                image, at, cuts, ..
            } = *self.scroll_review.take().unwrap();
            self.queue_capture_output(ctx, at, move || {
                Ok(if save { trim(image, &cuts) } else { image })
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_axis_trim_preserves_edges_and_rejects_overlaps() {
        let image = RgbaImage::from_fn(60, 50, |x, y| image::Rgba([x as u8, y as u8, 1, 255]));
        let mut review = Review::new(
            image,
            [vec![10, 54], vec![20, 48]],
            FixedEdges {
                left: 7,
                right: 8,
                top: 4,
                bottom: 5,
            },
            Local::now(),
        );
        assert_eq!(review.marks, [vec![10], vec![20]]);
        for cut in [
            Band {
                axis: 0,
                start: 10,
                count: 3,
            },
            Band {
                axis: 1,
                start: 20,
                count: 10,
            },
        ] {
            assert!(review.valid(cut));
            review.cuts.push(cut);
            assert!(!review.valid(cut));
        }
        assert!(!review.valid(Band {
            axis: 0,
            start: 51,
            count: 2
        }));
        assert!(!review.valid(Band {
            axis: 1,
            start: 3,
            count: 2
        }));
        let out = trim(review.image, &review.cuts);
        assert_eq!(out.dimensions(), (57, 40));
        for (x, y, p) in out.enumerate_pixels() {
            assert_eq!(
                p.0,
                [
                    (x + 3 * u32::from(x >= 10)) as u8,
                    (y + 10 * u32::from(y >= 20)) as u8,
                    1,
                    255
                ]
            );
        }
    }
}
