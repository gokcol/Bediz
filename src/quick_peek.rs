//! A held preview is independent of browser selection, editor state and playback.
use super::{
    CachedPreview, EntryKind, LibraryEntry, PreparedThumbnail, Preview, appearance, library,
};
use crate::appearance::{Icon, TileTone};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Vec2, pos2, vec2};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};

type Decoded = Result<PreparedThumbnail, String>;

struct Request {
    path: PathBuf,
    size: [u32; 2],
    reply: mpsc::Sender<Decoded>,
}

#[derive(Default)]
pub(super) struct QuickPeek {
    target: Option<PathBuf>,
    preview: Option<Preview>,
    loading: Option<mpsc::Receiver<Decoded>>,
    next: Arc<Mutex<Option<Request>>>,
    worker: Option<mpsc::SyncSender<()>>,
}

impl QuickPeek {
    pub(super) fn active(&self) -> bool {
        self.target.is_some()
    }

    pub(super) fn clear(&mut self) {
        if self.target.take().is_some() {
            self.loading = None;
            self.preview = None;
            self.next.lock().unwrap().take();
        }
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        cached: Option<&CachedPreview>,
    ) {
        if self.target.as_deref() != Some(path) {
            self.clear();
            self.target = Some(path.to_owned());
            if let Err(error) = self.request(ctx, path) {
                self.preview = Some(Preview::Failed(error));
            }
        }
        if let Some(loading) = &self.loading {
            let response = match loading.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.worker = None;
                    Some(Err("Preview interrupted".into()))
                }
            };
            if let Some(result) = response {
                self.loading = None;
                self.preview = Some(match result {
                    Ok(image) => Preview::Ready {
                        texture: ctx.load_texture(
                            "quick-peek",
                            image.image,
                            egui::TextureOptions::LINEAR,
                        ),
                        original_size: image.original_size,
                        album: image.album,
                    },
                    Err(error) => Preview::Failed(error),
                });
            }
        }
        let preview = self
            .preview
            .as_ref()
            .or_else(|| cached.map(|item| &item.preview));
        paint(ctx, path, preview);
    }

    fn request(&mut self, ctx: &egui::Context, path: &Path) -> Result<(), String> {
        // One lazy decoder, one replaceable request. Never hold the slot lock
        // during I/O. Dropping a preview's receiver discards any late reply.
        if self.worker.is_none() {
            let (wake, rx) = mpsc::sync_channel(1);
            let next = Arc::clone(&self.next);
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name("bediz-quick-peek".into())
                .spawn(move || {
                    while rx.recv().is_ok() {
                        let request = next.lock().unwrap().take();
                        if let Some(request) = request
                            && request
                                .reply
                                .send(decode(&request.path, request.size))
                                .is_ok()
                        {
                            ctx.request_repaint();
                        }
                    }
                })
                .map_err(|error| error.to_string())?;
            self.worker = Some(wake);
        }
        let (reply, loading) = mpsc::channel();
        let pixels = ctx.content_rect().size() * ctx.pixels_per_point();
        let max_side = ctx.input(|i| i.max_texture_side).max(1) as u32;
        let size = [
            (pixels.x as u32).clamp(1, 1440.min(max_side)),
            (pixels.y as u32).clamp(1, 1024.min(max_side)),
        ];
        *self.next.lock().unwrap() = Some(Request {
            path: path.to_owned(),
            size,
            reply,
        });
        self.loading = Some(loading);
        // Full means a wake-up is already waiting for the latest request.
        if let Err(mpsc::TrySendError::Disconnected(_)) = self.worker.as_ref().unwrap().try_send(())
        {
            self.worker = None;
            self.loading = None;
            return Err("Preview interrupted".into());
        }
        Ok(())
    }
}

fn decode(path: &Path, [width, height]: [u32; 2]) -> Decoded {
    let kind = library::entry_kind(path).ok_or("Unsupported file type")?;
    if kind == EntryKind::Project {
        return project_preview(&crate::document::load_project(path)?, width, height);
    }
    if kind == EntryKind::Album {
        // Render the first filled entry at preview resolution.
        let mut reader = crate::album::Reader::open(path)?;
        if let Some(id) = reader
            .album
            .entries
            .iter()
            .find(|e| e.size.is_some())
            .map(|e| e.id)
        {
            let mut preview = project_preview(&reader.document(id)?, width, height)?;
            preview.album = Some(library::AlbumSummary {
                captures: reader.album.captures(),
                entries: reader.album.entries.len(),
                title: reader.album.title,
                description: reader.album.description,
            });
            return Ok(preview);
        }
    }
    let entry = LibraryEntry {
        path: path.to_owned(),
        name: String::new(),
        kind,
        date: chrono::NaiveDate::default(),
        modified: None,
        created: None,
        bytes: 0,
    };
    library::thumbnail_at(&entry, width, height).map(PreparedThumbnail::from)
}

fn project_preview(doc: &crate::document::Document, width: u32, height: u32) -> Decoded {
    let original_size = doc.output_size();
    let [w, h] = original_size;
    // A plain opaque screenshot needs just one reduction. The project renderer
    // supersamples annotations and preserves the edges of transparent pixels.
    let image = if doc.geometry == Default::default()
        && doc.annotations.is_empty()
        && doc.image.pixels().all(|pixel| pixel[3] == 255)
    {
        let ratio = (width as f64 / w as f64).min(height as f64 / h as f64);
        if ratio >= 1. {
            crate::image_loading::color_image(&doc.image)
        } else {
            let scale = |n| (n as f64 * ratio).round().max(1.) as u32;
            crate::image_loading::color_image(&image::imageops::thumbnail(
                &*doc.image,
                scale(w),
                scale(h),
            ))
        }
    } else {
        crate::image_loading::color_image(&crate::render::thumbnail(doc, width, height)?)
    };
    Ok(PreparedThumbnail {
        image,
        original_size,
        album: None,
    })
}

fn paint(ctx: &egui::Context, path: &Path, preview: Option<&Preview>) {
    let screen = ctx.content_rect();
    if screen.width() < 110. || screen.height() < 104. {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("bediz-quick-peek"),
    ));
    let palette = appearance::palette(ctx);
    let (icon, tone, kind) = match library::entry_kind(path) {
        Some(EntryKind::Recording) => (Icon::Film, TileTone::Clay, "Video still"),
        Some(EntryKind::Album) => (Icon::Album, TileTone::Violet, "Album"),
        Some(EntryKind::Project) => (Icon::View, TileTone::Teal, "Project"),
        _ => (Icon::View, TileTone::Teal, "Image"),
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (title, detail, texture) = match preview {
        Some(Preview::Ready {
            texture,
            original_size: [w, h],
            album,
        }) => {
            if let Some(album) = album {
                let count = album.captures;
                let noun = if count == 1 { "capture" } else { "captures" };
                (
                    album.title.as_str(),
                    format!("Album · {count} {noun}"),
                    Some(texture),
                )
            } else {
                (
                    name.as_ref(),
                    format!("{kind} · {w} × {h} px"),
                    Some(texture),
                )
            }
        }
        _ => (name.as_ref(), kind.to_owned(), None),
    };
    let bounds = (screen.size() * 0.89 - vec2(24., 72.)).min(vec2(1200., 850.));
    // Use original dimensions so a cached thumbnail and the sharper image
    // occupy exactly the same space throughout the hold.
    let source = match preview {
        Some(Preview::Ready {
            original_size: [w, h],
            ..
        }) if *w > 0 && *h > 0 => vec2(*w as f32, *h as f32),
        _ => texture.map_or(vec2(500., 280.), |t| t.size_vec2()),
    };
    let scale = (bounds.x / source.x).min(bounds.y / source.y).min(2.);
    let size = source * scale;
    let outer = Rect::from_center_size(
        screen.center(),
        size.max(vec2(360., 104.)).min(bounds) + vec2(24., 72.),
    );
    painter.rect_filled(screen, 0, palette.navy.gamma_multiply(0.66));
    painter.add(
        egui::Shadow {
            offset: [0, 10],
            blur: 36,
            spread: 2,
            color: Color32::from_black_alpha(92),
        }
        .as_shape(outer, egui::CornerRadius::same(16)),
    );
    painter.rect(
        outer,
        16,
        palette.surface,
        egui::Stroke::new(1_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    let header = outer.min + vec2(14., 30.);
    appearance::sculpted_icon(&painter, header + vec2(16., 0.), icon, tone, 32., None);
    let mut right = outer.right() - 14.;
    if outer.width() > 380. {
        let key = Rect::from_center_size(pos2(right - 27., header.y), vec2(54., 24.));
        painter.rect(
            key,
            6,
            palette.base,
            egui::Stroke::new(1_f32, palette.border),
            egui::StrokeKind::Inside,
        );
        painter.text(
            key.center(),
            egui::Align2::CENTER_CENTER,
            "Space",
            FontId::proportional(12.),
            palette.ink,
        );
        let release = painter.text(
            key.left_center() - vec2(7., 0.),
            egui::Align2::RIGHT_CENTER,
            "Release",
            FontId::proportional(12.),
            palette.muted,
        );
        right = release.left() - 12.;
    }
    let label = |text: &str, font: FontId, color, offset| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
        let left = header.x + 42.;
        job.wrap.max_rows = 1;
        job.wrap.max_width = (right - left).max(1.);
        let galley = painter.layout_job(job);
        painter.galley(
            pos2(left, header.y + offset - galley.size().y * 0.5),
            galley,
            color,
        );
    };
    label(title, appearance::heading(ctx, 15.), palette.ink, -9.);
    label(&detail, FontId::proportional(12.), palette.muted, 10.);
    let well = Rect::from_min_max(outer.min + vec2(10., 58.), outer.max - Vec2::splat(10.));
    painter.rect_filled(well, 8, palette.base);
    if let Some(texture) = texture {
        let rect = Rect::from_center_size(well.center(), size);
        crate::editor::paint_checkerboard(&painter, rect);
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    } else {
        let text = if preview.is_some() {
            "Preview unavailable"
        } else {
            "Preparing preview…"
        };
        painter.with_clip_rect(well).text(
            well.center(),
            egui::Align2::CENTER_CENTER,
            text,
            FontId::proportional(14.),
            palette.muted,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn plain_screenshot_fits_both_limits_without_upscaling() {
        let doc = crate::document::Document {
            image: Arc::new(image::RgbaImage::from_pixel(
                240,
                160,
                image::Rgba([22, 40, 64, 255]),
            )),
            geometry: Default::default(),
            annotations: vec![],
        };
        for ([w, h], expected) in [
            ([240, 40], [60, 40]),
            ([120, 160], [120, 80]),
            ([400, 300], [240, 160]),
        ] {
            let preview = project_preview(&doc, w, h).unwrap();
            assert_eq!(preview.image.size, expected);
            assert_eq!(preview.original_size, [240, 160]);
            assert_eq!(preview.image.pixels[0], Color32::from_rgb(22, 40, 64));
        }
    }

    #[test]
    fn album_cover_matches_the_first_saved_projects_rotated_pixels() {
        let root = tempfile::tempdir().unwrap();
        let (album, _) =
            crate::album::create(root.path(), "Road trip", Default::default()).unwrap();
        let empty = decode(&album, [540, 540]).unwrap();
        assert_eq!(empty.album.unwrap().captures, 0);
        let mut doc = crate::document::Document {
            image: Arc::new(image::RgbaImage::from_fn(450, 100, |x, _| {
                image::Rgba([if x < 225 { 128 } else { 64 }, 38, 220, 255])
            })),
            geometry: Default::default(),
            annotations: vec![],
        };
        doc.geometry.quarter_turns = 1;
        crate::album::append(&album, &doc, "First", None).unwrap();
        let project = root.path().join("screen.myimage");
        crate::document::save_project(&doc, &project).unwrap();
        let cover = decode(&album, [540, 540]).unwrap();
        let image = decode(&project, [540, 540]).unwrap();
        assert_eq!(image.original_size, [100, 450]);
        assert_eq!(cover.image.size, [100, 450]);
        assert_eq!(cover.image.pixels, image.image.pixels);
        let summary = cover.album.unwrap();
        assert_eq!(summary.title, "Road trip");
        assert_eq!(summary.captures, 1);
    }

    #[test]
    fn latest_hover_wins_and_release_frees_the_texture() {
        let root = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut peek = QuickPeek::default();
        let path = root.path().join("target.png");
        image::RgbaImage::new(72, 41).save(&path).unwrap();
        let _ = ctx.run(Default::default(), |ctx| {
            for i in 0..32 {
                peek.show(ctx, &root.path().join(format!("stale-{i}.myimage")), None);
            }
            peek.show(ctx, &path, None);
        });
        let start = Instant::now();
        while peek.loading.is_some() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(2));
            let _ = ctx.run(Default::default(), |ctx| peek.show(ctx, &path, None));
        }
        assert!(peek.active());
        let Some(Preview::Ready {
            texture,
            original_size: [72, 41],
            ..
        }) = &peek.preview
        else {
            panic!("The newest hover was not the displayed preview")
        };
        let id = texture.id();
        let frame = ctx.run(Default::default(), |_| peek.clear());
        assert!(!peek.active());
        assert!(peek.loading.is_none() && peek.preview.is_none());
        assert!(frame.textures_delta.free.contains(&id));
    }
}
