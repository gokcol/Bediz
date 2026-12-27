//! Preview Desk reuses the Library worker and keeps one bounded preview texture.
use super::*;

#[derive(Default)]
pub(super) struct DeskPreview {
    target: Option<PathBuf>,
    pending: Option<(u64, PathBuf)>,
    preview: Option<Preview>,
}

impl DeskPreview {
    pub(super) fn clear(&mut self) {
        self.target = None;
        self.preview = None;
    }

    pub(super) fn invalidate(&mut self, path: &Path) {
        if self.target.as_deref() == Some(path) {
            self.clear();
        }
    }

    pub(super) fn receive(
        &mut self,
        ctx: &egui::Context,
        generation: u64,
        path: PathBuf,
        result: Result<PreparedThumbnail, String>,
    ) {
        if !self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.0 == generation && pending.1 == path)
        {
            return;
        }
        self.pending = None;
        if self.target.as_ref() != Some(&path) {
            return;
        }
        self.preview = Some(match result {
            Ok(image) => Preview::Ready {
                texture: ctx.load_texture(
                    "library-desk-preview",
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

pub(super) fn prepare_preview(entry: &LibraryEntry) -> Result<PreparedThumbnail, String> {
    library::thumbnail_at(entry, 960, 640).map(PreparedThumbnail::from)
}

impl LibraryPanel {
    pub(super) fn preview_desk(&mut self, ui: &mut egui::Ui) {
        let selected = self.selection.preview_path();
        let Some(entry) = selected
            .and_then(|path| {
                self.filtered
                    .iter()
                    .map(|&index| &self.entries[index])
                    .find(|entry| &entry.path == path)
            })
            .or_else(|| self.filtered.first().map(|&index| &self.entries[index]))
            .cloned()
        else {
            self.clear_desk_preview();
            return;
        };
        if self.desk.target.as_ref() != Some(&entry.path) {
            self.desk.target = Some(entry.path.clone());
            self.desk.preview = None;
        }
        let generation = self.generation.load(Ordering::Relaxed);
        if self.desk.preview.is_none()
            && !self.scanning
            && self
                .desk
                .pending
                .as_ref()
                .is_none_or(|pending| pending.0 != generation)
            && let Some(worker) = &self.worker
            && worker
                .requests
                .try_send(Request::DeskPreview(generation, entry.clone()))
                .is_ok()
        {
            self.desk.pending = Some((generation, entry.path.clone()));
        }
        let preview = self
            .desk
            .preview
            .as_ref()
            .filter(|preview| matches!(preview, Preview::Ready { .. }))
            .or_else(|| {
                self.previews
                    .get(&entry.path)
                    .filter(|_| !self.outdated_previews.contains(&entry.path))
                    .map(|cached| &cached.preview)
            });
        let palette = appearance::palette(ui.ctx());
        let width = ui.available_width().max(1.);
        let height = (ui.available_height() - 49.).max(45.);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        response
            .pointer_hint_ui(|ui| browser::file_hover(ui, &entry, self.root.as_deref(), preview));
        ui.painter().rect(
            rect,
            10.,
            palette.base,
            Stroke::new(1., palette.border),
            egui::StrokeKind::Inside,
        );
        paint_preview(ui, rect.shrink(9.), preview);
        ui.add(egui::Label::new(RichText::new(self.display_name(&entry)).strong()).truncate());
        let detail = match preview {
            Some(Preview::Ready {
                original_size: [width, height],
                album: None,
                ..
            }) => {
                format!(
                    "{width} × {height} px · {}",
                    crate::gallery_details::size_text(entry.bytes)
                )
            }
            Some(Preview::Ready {
                album: Some(album), ..
            }) if entry.kind == EntryKind::StepRecording => {
                format!(
                    "Step Recorder · {} {}",
                    album.captures,
                    if album.captures == 1 { "step" } else { "steps" }
                )
            }
            Some(Preview::Ready {
                album: Some(album), ..
            }) => format!("Capture album · {} captures", album.captures),
            _ => crate::gallery_details::size_text(entry.bytes),
        };
        ui.add(egui::Label::new(RichText::new(detail).small().color(palette.muted)).truncate());
    }
}

pub(super) fn paint_preview(ui: &egui::Ui, rect: Rect, preview: Option<&Preview>) {
    if let Some(Preview::Ready { texture, .. }) = preview {
        let size = texture.size_vec2();
        let scale = (rect.width() / size.x).min(rect.height() / size.y).max(0.);
        ui.painter().image(
            texture.id(),
            Rect::from_center_size(rect.center(), size * scale),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            Color32::WHITE,
        );
    } else {
        appearance::icon(
            ui.painter(),
            rect.center(),
            appearance::Icon::View,
            appearance::palette(ui.ctx()).muted,
            22.,
        );
    }
}
