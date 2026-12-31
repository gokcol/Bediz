//! Album collection, organization, and hand-off to the existing image editor.
use super::*;
use crate::{
    album::{self, Album, Change, Layout},
    appearance::TileTone,
    gallery_details::{self, ImageSize},
    library_panel::AlbumAction,
};
use std::{
    collections::{BTreeSet, HashMap},
    path::Path,
};

#[path = "album_gallery.rs"]
mod gallery;

#[path = "album_setup.rs"]
mod setup;

#[derive(Clone)]
pub(super) struct Target {
    pub path: PathBuf,
    pub title: String,
}

#[derive(Clone)]
pub(super) struct EditTarget {
    pub path: PathBuf,
    pub id: u64,
}

// Keep the editable project's size with its preview so both are refreshed on edit.
pub(super) struct EntryPreview<T = egui::TextureHandle> {
    image: Option<T>,
    bytes: Option<u64>,
}

fn image_size(entry: &album::Entry, preview: Option<&EntryPreview>) -> ImageSize {
    ImageSize {
        pixels: entry.size,
        bytes: preview.and_then(|p| p.bytes),
    }
}

fn capture_hover(entry: &album::Entry, preview: Option<&EntryPreview>) -> gallery_details::Card {
    let kind = crate::library::EntryKind::Project;
    let mut item = gallery_details::Card::new(kind, &entry.title);
    item.note = entry.note.clone();
    let size = image_size(entry, preview);
    if let Some(dimensions) = size.dimensions() {
        let bytes = match preview {
            None => "Loading…".into(),
            Some(_) => size
                .bytes
                .map_or_else(|| "Unavailable".into(), gallery_details::size_text),
        };
        let stamp = gallery_details::original_text(entry.capture_date(), entry.capture_time());
        item.fields = Some(gallery_details::Fields {
            size: bytes,
            original: ("Original", stamp),
            modified: entry.modified_at,
            dimensions,
        });
    } else {
        item.note = format!("Waiting for capture\n{}", entry.note);
    }
    item
}

struct Opened {
    path: PathBuf,
    album: Album,
    previews: HashMap<u64, EntryPreview>,
    gallery: gallery::Gallery,
    arranging: bool,
}

struct UndoMove {
    receipt: album::MoveReceipt,
    favorites: Vec<PathBuf>,
}

#[derive(Default)]
pub(super) struct State {
    open: Option<Opened>,
    pub editing: Option<EditTarget>,
    name: String,
    layout: Layout,
    details: Option<(u64, String, String)>,
    /// The entry awaiting a Remove confirmation, exactly as the prompt showed it.
    remove: Option<album::Entry>,
    preview_loading: bool,
    revision: u64,
    undo_move: Option<UndoMove>,
}

pub(super) enum Event {
    Opened(Result<(PathBuf, Album), String>),
    CreatedForMove(
        Box<super::file_browser::NewMoveAlbum>,
        Result<(PathBuf, Album), String>,
    ),
    Changed(PathBuf, Result<Album, String>),
    EntryOpened(EditTarget, Result<(Document, String), String>),
    EntrySaved(EditTarget, document::EditState, Result<Album, String>),
    Exported(PathBuf, Result<(), String>),
    Previews(u64, Vec<(u64, EntryPreview<egui::ColorImage>)>),
    Captured(Target, CaptureResult),
    Moved(PathBuf, Result<album::MoveOutcome, String>),
    MoveUndone(PathBuf, Result<(Album, Vec<PathBuf>), String>),
    Restored(PathBuf, Result<(Album, Vec<PathBuf>), String>),
}

pub(super) enum CaptureResult {
    Collected(Album),
    Standalone(CaptureOutput, String),
    Failed(String),
}

#[derive(Clone)]
struct EntryDrag(u64);

impl State {
    pub(super) fn remap(&mut self, prepared: &crate::storage_move::PreparedMove) {
        self.undo_move = None;
        if let Some(open) = &mut self.open {
            prepared.remap(&mut open.path);
        }
        if let Some(target) = &mut self.editing {
            prepared.remap(&mut target.path);
        }
    }

    pub(super) fn title(&self) -> Option<&str> {
        self.open.as_ref().map(|opened| opened.album.title.as_str())
    }

    pub(super) fn path(&self) -> Option<&Path> {
        self.open.as_ref().map(|opened| opened.path.as_path())
    }

    pub(super) fn review_move_to_library(
        &self,
        ui: &mut egui::Ui,
        path: &Path,
        ids: &BTreeSet<u64>,
    ) -> bool {
        let Some(open) = self.open.as_ref().filter(|open| open.path == path) else {
            ui.label("This album is no longer open. Reopen it to choose the images to move.");
            return false;
        };
        let mut selected = open
            .album
            .entries
            .iter()
            .filter(|entry| entry.size.is_some() && ids.contains(&entry.id));
        if ids.is_empty() || selected.clone().count() != ids.len() {
            ui.label("The album changed. Select the images again before moving them.");
            return false;
        }
        let palette = appearance::palette(ui.ctx());
        egui::Frame::new()
            .fill(palette.base)
            .corner_radius(10)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.), egui::Sense::hover());
                    appearance::icon(
                        ui.painter(),
                        r.center(),
                        Icon::Album,
                        appearance::satin_ink(ui.ctx(), TileTone::Teal),
                        19.,
                    );
                    ui.add(
                        egui::Label::new(egui::RichText::new(&open.album.title).strong()).wrap(),
                    )
                    .hover_hint(path.display().to_string());
                });
                // Only draw previews already in the gallery cache, even for large selections.
                for entry in selected.clone().take(3) {
                    ui.horizontal(|ui| {
                        let size = Vec2::new(48., 28.);
                        if let Some(texture) =
                            open.previews.get(&entry.id).and_then(|p| p.image.as_ref())
                        {
                            ui.add(
                                egui::Image::new(texture)
                                    .fit_to_exact_size(size)
                                    .corner_radius(4),
                            );
                        } else {
                            let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                            appearance::icon(
                                ui.painter(),
                                r.center(),
                                Icon::Capture,
                                palette.muted,
                                17.,
                            );
                        }
                        ui.add(egui::Label::new(&entry.title).truncate())
                            .hover_hint(&entry.title);
                    });
                }
                if ids.len() > 3 {
                    ui.weak(format!("and {} more", ids.len() - 3));
                }
            });
        ui.label(if ids.len() == 1 {
            "This image will leave the album and appear in Library as an editable project."
        } else {
            "These images will leave the album and appear in Library as separate editable projects."
        });
        if selected.any(|entry| !entry.note.is_empty()) {
            ui.strong("Album notes on the selected images will be lost.");
        }
        true
    }

    pub(super) fn rename(&mut self, old: &Path, new: &Path) {
        if let Some(undo) = &mut self.undo_move
            && undo.receipt.album == old
        {
            undo.receipt.album = new.to_owned();
        }
        if let Some(open) = &mut self.open
            && open.path == old
        {
            open.path = new.to_owned();
        }
        if let Some(target) = &mut self.editing
            && target.path == old
        {
            target.path = new.to_owned();
        }
    }

    pub(super) fn forget(&mut self, paths: &[PathBuf]) -> bool {
        if self
            .undo_move
            .as_ref()
            .is_some_and(|undo| paths.contains(&undo.receipt.album))
        {
            self.undo_move = None;
        }
        // A missing entry being edited keeps its association so Save fails
        // visibly and Save Project As can recover it to a separate file.
        let close = self
            .open
            .as_ref()
            .is_some_and(|open| paths.contains(&open.path));
        if close {
            self.open = None;
            self.details = None;
            self.remove = None;
            self.revision += 1;
        }
        close
    }

    fn validate_undo(&mut self, path: &Path, album: &Album) {
        if self
            .undo_move
            .as_ref()
            .is_some_and(|undo| undo.receipt.album == path && !undo.receipt.applies_to(album))
        {
            self.undo_move = None;
        }
    }

    fn apply(&mut self, path: &Path, album: Album, changed_image: Option<u64>) {
        self.validate_undo(path, &album);
        if let Some(open) = &mut self.open
            && open.path == path
        {
            open.album = album;
            // The prompt names one entry. If that entry changed underneath it
            // (a capture can fill an empty slot under the same id), confirming
            // would delete something the user never saw.
            if self
                .remove
                .as_ref()
                .is_some_and(|seen| !open.album.entries.contains(seen))
            {
                self.remove = None;
            }
            open.gallery.retain(&open.album.entries);
            self.revision += 1;
            open.previews.retain(|id, _| {
                Some(*id) != changed_image
                    && open
                        .album
                        .entries
                        .iter()
                        .any(|entry| entry.id == *id && entry.size.is_some())
            });
        }
    }
}

impl MyImageApp {
    fn album_work(
        &mut self,
        ctx: &egui::Context,
        status: &str,
        work: impl FnOnce() -> Event + Send + 'static,
    ) {
        self.busy = true;
        self.error = None;
        self.status = status.into();
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(WorkEvent::Album(work()));
            crate::runtime::wake_root(&ctx);
        });
    }

    pub(super) fn begin_open_album(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.album_work(ctx, "Opening album…", move || {
            Event::Opened(album::Reader::open(&path).map(|reader| (path, reader.album)))
        });
    }

    pub(super) fn open_album_entry(&mut self, ctx: &egui::Context, path: PathBuf, id: u64) {
        if !self.can_replace_image(ctx, PendingAction::AlbumEntry(path.clone(), id)) {
            return;
        }
        self.album_work(ctx, "Opening album entry…", move || {
            let result = (|| {
                let mut reader = album::Reader::open(&path)?;
                let document = reader.document(id)?;
                let title = reader
                    .album
                    .entries
                    .iter()
                    .find(|entry| entry.id == id)
                    .ok_or("This entry is no longer in the album.")?
                    .title
                    .clone();
                Ok((document, title))
            })();
            Event::EntryOpened(EditTarget { path, id }, result)
        });
    }

    pub(super) fn save_album_entry(&mut self, ctx: &egui::Context, target: EditTarget) {
        let Some(document) = self.document.clone() else {
            return;
        };
        self.project_session.saving = true;
        self.album_work(ctx, "Saving album entry…", move || {
            let result = album::save_entry(&target.path, target.id, &document);
            Event::EntrySaved(target, document.edit_state(), result)
        });
    }

    pub(super) fn change_album(&mut self, ctx: &egui::Context, path: PathBuf, change: Change) {
        if let Change::Remove(entry) = &change
            && self
                .albums
                .editing
                .as_ref()
                .is_some_and(|target| target.path == path && target.id == entry.id)
            && self.has_unsaved_edits()
        {
            self.error = Some("Save the open entry before removing it from the album.".into());
            return;
        }
        self.album_work(ctx, "Saving album…", move || {
            Event::Changed(path.clone(), album::change(&path, change))
        });
    }

    fn import_album_image(&mut self, ctx: &egui::Context, path: PathBuf) {
        let root = self.settings.output_dir.clone();
        let Some(source) = rfd::FileDialog::new()
            .set_title("Add image or capture to album")
            .set_directory(&self.settings.output_dir)
            .add_filter(
                "Images and editable projects",
                &[
                    "myimage", "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "heic",
                    "heif",
                ],
            )
            .pick_file()
        else {
            return;
        };
        self.album_work(ctx, "Adding image to album…", move || {
            let result = (|| {
                let prepared = crate::image_loading::LoadCache::default().open(&source, 384)?;
                let title = source
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or_default();
                let modified = std::fs::metadata(&source).and_then(|m| m.modified()).ok();
                let date = crate::library::capture_date(&root, &source)
                    .or_else(|| modified.map(|t| DateTime::<Local>::from(t).date_naive()));
                album::append_import(&path, &prepared.document, title, date, modified)
            })();
            Event::Changed(path, result)
        });
    }

    pub(super) fn move_library_projects(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        sources: Vec<PathBuf>,
    ) {
        if self.busy {
            return;
        }
        let includes_open_project = [&self.project_path, &self.last_path]
            .into_iter()
            .flatten()
            .any(|source| sources.contains(source));
        if includes_open_project
            && !self.can_replace_image(
                ctx,
                PendingAction::MoveToAlbum(path.clone(), sources.clone()),
            )
        {
            return;
        }
        let root = self.settings.output_dir.clone();
        self.album_work(ctx, "Moving images to album…", move || {
            let result = album::move_projects(&path, sources, &root);
            Event::Moved(path, result)
        });
    }

    pub(super) fn restore_album_projects(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        ids: BTreeSet<u64>,
    ) {
        if self.busy || ids.is_empty() {
            return;
        }
        if self
            .albums
            .editing
            .as_ref()
            .is_some_and(|target| target.path == path && ids.contains(&target.id))
            && !self.can_replace_image(
                ctx,
                PendingAction::RestoreAlbumProjects(path.clone(), ids.clone()),
            )
        {
            return;
        }
        let root = self.settings.output_dir.clone();
        self.album_work(ctx, "Moving images to Library…", move || {
            let result = album::restore_projects(&path, &ids, &root);
            Event::Restored(path, result)
        });
    }

    pub(super) fn can_undo_album_move(&self) -> bool {
        self.albums.undo_move.is_some()
            && !self.editing_video_frame()
            && !self.editor.has_modal()
            && matches!(
                self.view,
                View::Library
                    | View::Albums
                    | View::Album
                    | View::Home
                    | View::Viewer
                    | View::Editor
                    | View::Video
            )
    }

    // The status bar lays out its trailing controls from right to left. Place Undo
    // first so even a long album title only consumes the space left for text.
    pub(super) fn album_move_status(&mut self, ui: &mut egui::Ui) {
        if appearance::action_button(
            ui,
            "Undo move",
            Icon::Back,
            !self.busy && self.workspace_unobscured(),
            false,
        )
        .hover_hint(if cfg!(target_os = "macos") {
            "Undo the last move to an album (⌘Z or Ctrl+Z)"
        } else {
            "Undo the last move to an album (Ctrl+Z)"
        })
        .clicked()
        {
            self.undo_album_move(ui.ctx());
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&self.status)
                        .size(12.5)
                        .color(appearance::palette(ui.ctx()).muted),
                )
                .truncate(),
            )
            .hover_hint(&self.status);
        });
    }

    pub(super) fn undo_album_move(&mut self, ctx: &egui::Context) {
        if self.busy || !self.workspace_unobscured() || !self.can_undo_album_move() {
            return;
        }
        let Some(undo) = &self.albums.undo_move else {
            return;
        };
        let receipt = undo.receipt.clone();
        if self
            .albums
            .editing
            .as_ref()
            .is_some_and(|target| target.path == receipt.album && receipt.changes_entry(target.id))
        {
            self.finish_edit();
            if self.has_unsaved_edits() {
                self.error = Some("This album entry has unsaved edits. Save it and use Move to Library to keep your edits.".into());
                return;
            }
        }
        self.album_work(ctx, "Undoing album move…", move || {
            let result = album::undo_move(&receipt);
            Event::MoveUndone(receipt.album, result)
        });
    }

    pub(super) fn album_move_shortcut(&mut self, ctx: &egui::Context) {
        if self.busy
            || !self.workspace_unobscured()
            || !self.can_undo_album_move()
            || self.undo_trash.is_some()
            || !self.browser_undo_has_priority(ctx)
            || egui::Popup::is_any_open(ctx)
            || ctx
                .memory(|memory| memory.focused())
                .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
        {
            return;
        }
        if Self::take_browser_undo(ctx) {
            self.undo_album_move(ctx);
        }
    }

    pub(super) fn take_browser_undo(ctx: &egui::Context) -> bool {
        ctx.input_mut(|input| {
            let before = input.events.len();
            input.events.retain(|event| {
                !matches!(event, egui::Event::Key { key: egui::Key::Z, pressed: true, repeat: false, modifiers, .. }
                    if (modifiers.ctrl || modifiers.command || modifiers.mac_cmd) && !modifiers.shift && !modifiers.alt)
            });
            input.events.len() != before
        })
    }

    fn export_album_pdf(&mut self, ctx: &egui::Context, path: PathBuf, title: &str) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Export album PDF")
            .set_file_name(format!("{title}.pdf"))
            .add_filter("PDF", &["pdf"]);
        if let Some(parent) = path.parent() {
            dialog = dialog.set_directory(parent);
        }
        let Some(mut destination) = dialog.save_file() else {
            return;
        };
        if destination.extension().is_none() {
            destination.set_extension("pdf");
        }
        if !destination
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
        {
            self.error = Some("Choose a filename ending in .pdf.".into());
            return;
        }
        self.album_work(ctx, "Exporting album PDF…", move || {
            let result = album::export_pdf(&path, &destination);
            Event::Exported(destination, result)
        });
    }

    pub(super) fn queue_album_capture(
        &mut self,
        ctx: &egui::Context,
        target: Target,
        at: DateTime<Local>,
        prepare: impl FnOnce() -> Result<image::RgbaImage, String> + Send + 'static,
    ) {
        self.restore_window(ctx, self.desktop.is_some());
        let size = self.settings.capture_output_size;
        let folder = self.settings.output_dir.clone();
        let disconnected = self.settings.album_capture.needs_confirmation(&target.path);
        self.album_work(ctx, &format!("Adding to {}…", target.title), move || {
            let result = match prepare() {
                Ok(image) => {
                    let image = Arc::new(size.apply(image));
                    let document = Document {
                        image: image.clone(),
                        annotations: Vec::new(),
                        geometry: Default::default(),
                    };
                    let result = if disconnected {
                        Err("The drive disconnected. Check the album in Albums and enable it again before capturing.".into())
                    } else {
                        album::append_capture(&target.path, &document, at)
                    };
                    match result {
                        Ok(album) => CaptureResult::Collected(album),
                        Err(error) => {
                            let path = crate::project_store::capture(image.clone(), &folder, at);
                            CaptureResult::Standalone(
                                CaptureOutput {
                                    image,
                                    path,
                                    destination: capture::CaptureDestination::Editor,
                                    clipboard: Ok(()),
                                },
                                error,
                            )
                        }
                    }
                }
                Err(error) => CaptureResult::Failed(error),
            };
            Event::Captured(target, result)
        });
    }

    fn album_changed(&mut self, path: &Path, album: Album, changed_image: Option<u64>) {
        self.settings.album_capture.update_title(path, &album.title);
        self.albums.apply(path, album, changed_image);
        self.library.file_saved(path);
        self.remember_recent(path.to_owned());
    }

    fn album_projects_returned(&mut self, path: &Path, album: Album, projects: Vec<PathBuf>) {
        if self.albums.editing.as_ref().is_some_and(|target| {
            target.path == path
                && !album
                    .entries
                    .iter()
                    .any(|entry| entry.id == target.id && entry.size.is_some())
        }) {
            self.clear_current_image();
            if self.view == View::Editor {
                self.view = View::Album;
            }
        }
        self.album_changed(path, album, None);
        for project in projects {
            self.library.file_saved(&project);
            self.library.unhide_recent(&project);
            storage::remember_recent(&mut self.settings, project);
        }
        if let Some(preferences) = self.library.take_preferences_change() {
            self.settings.library = preferences;
        }
        self.persist_settings();
    }

    pub(super) fn album_event(&mut self, ctx: &egui::Context, event: Event) {
        if let Event::Previews(revision, previews) = event {
            self.albums.preview_loading = false;
            if revision == self.albums.revision
                && let Some(open) = &mut self.albums.open
            {
                for (id, preview) in previews {
                    let image = preview.image.map(|pixels| {
                        ctx.load_texture(
                            format!("album-preview-{id}"),
                            pixels,
                            egui::TextureOptions::LINEAR,
                        )
                    });
                    open.previews.insert(
                        id,
                        EntryPreview {
                            image,
                            bytes: preview.bytes,
                        },
                    );
                }
            }
            return;
        }
        self.busy = false;
        match event {
            Event::CreatedForMove(mut draft, Ok((path, album))) => {
                self.album_changed(&path, album, None);
                draft.picker.review_created(path);
                self.file_dialog = Some(FileDialog::MoveToAlbum {
                    paths: draft.paths,
                    picker: draft.picker,
                });
                self.status = "Album created".into();
            }
            Event::CreatedForMove(mut draft, Err(error)) => {
                draft.error = Some(error);
                self.file_dialog = Some(FileDialog::NewMoveAlbum(draft));
                self.status = "Album could not be created".into();
            }
            Event::Opened(Ok((path, album))) => {
                self.albums.validate_undo(&path, &album);
                self.albums.open = Some(Opened {
                    path: path.clone(),
                    album,
                    previews: HashMap::new(),
                    gallery: gallery::Gallery::default(),
                    arranging: false,
                });
                self.albums.revision += 1;
                self.albums.details = None;
                self.albums.remove = None;
                self.view = View::Album;
                self.library.file_saved(&path);
                self.remember_opened_recent(path);
                self.status = "Album ready".into();
            }
            Event::Changed(path, Ok(album)) => {
                if self.albums.editing.as_ref().is_some_and(|target| {
                    target.path == path && !album.entries.iter().any(|entry| entry.id == target.id)
                }) {
                    self.clear_current_image();
                }
                self.album_changed(&path, album, None);
                self.status = "Album saved".into();
            }
            Event::EntryOpened(target, Ok((document, title))) => {
                self.install_document(document, Some(target.path.clone()));
                self.last_path = None;
                self.draft_title = title;
                self.albums.editing = Some(target);
                self.view = View::Editor;
                self.status = "Album entry · edits save to the album".into();
            }
            Event::EntrySaved(target, saved, Ok(album)) => {
                self.album_changed(&target.path, album, Some(target.id));
                self.history.mark_saved(&saved);
                self.project_session = Default::default();
                if !self.has_unsaved_edits() {
                    self.clear_recovery();
                }
                self.status = "Album entry saved".into();
                if let Some(action) = self.after_save.take() {
                    self.perform_action(ctx, action, false);
                }
            }
            Event::EntrySaved(_, _, Err(error)) => {
                self.error = Some(error);
                self.status = "Album entry not saved · edits are still open".into();
                self.project_save_failed();
                self.pending_action = self.after_save.take();
            }
            Event::Exported(path, Ok(())) => {
                self.status = format!("Album PDF saved to {}", path.display())
            }
            Event::Captured(target, CaptureResult::Collected(album)) => {
                self.status = format!("Added to {} · {} captures", target.title, album.captures());
                self.album_changed(&target.path, album, None);
                if self.hidden.load(Ordering::Relaxed)
                    && let Some(desktop) = &self.desktop
                {
                    desktop.capture_feedback(&self.status);
                }
            }
            Event::Captured(target, CaptureResult::Standalone(mut output, error)) => {
                self.settings
                    .album_capture
                    .set_ready(&target.path, &target.title, false);
                self.persist_settings();
                let error = format!("Could not add to {}: {error}", target.title);
                match &mut output.path {
                    Ok(path) => {
                        self.library.file_saved(path);
                        self.remember_recent(path.clone());
                        self.status = format!("{} paused · capture saved separately", target.title);
                        self.error = Some(error);
                        if self.hidden.load(Ordering::Relaxed)
                            && let Some(desktop) = &self.desktop
                        {
                            desktop.capture_feedback(&self.status);
                        }
                    }
                    Err(save) => {
                        *save = format!("{error}. The separate save also failed: {save}");
                        self.open_captured_image(ctx, output);
                    }
                }
            }
            Event::Captured(_, CaptureResult::Failed(error)) => {
                self.error = Some(error);
                self.restore_window(ctx, false);
            }
            Event::Moved(
                path,
                Ok(album::MoveOutcome {
                    album,
                    files,
                    receipt,
                }),
            ) => {
                let moved = files.removed.len() + files.missing.len();
                let title = album.title.clone();
                let favorites = files
                    .removed
                    .iter()
                    .chain(&files.missing)
                    .filter(|path| self.settings.library.favorites.contains(*path))
                    .cloned()
                    .collect();
                self.file_operation_finished(ctx, files);
                self.undo_trash = None;
                self.album_changed(&path, album, None);
                self.albums.undo_move = Some(UndoMove { receipt, favorites });
                if let Some(error) = self.error.take() {
                    self.status = format!("Saved in {title} · {moved} standalone files removed");
                    self.error = Some(format!(
                        "Images were saved in {title}. Some standalone files could not be moved to Trash.\n\n{error}"
                    ));
                } else {
                    let images = if moved == 1 { "image" } else { "images" };
                    self.status = format!("Moved {moved} {images} to {title}");
                }
            }
            Event::Moved(_, Err(error)) => {
                self.error = Some(error);
                self.status = "Images could not be moved".into();
            }
            Event::Restored(path, Ok((album, projects))) => {
                let count = projects.len();
                self.album_projects_returned(&path, album, projects);
                self.status = if count == 1 {
                    "Moved 1 image to Library".into()
                } else {
                    format!("Moved {count} images to Library")
                };
            }
            Event::MoveUndone(path, Ok((album, projects))) => {
                if let Some(undo) = self.albums.undo_move.take() {
                    self.library.restore_favorites(undo.favorites);
                }
                self.album_projects_returned(&path, album, projects);
                self.status = "Move undone · images restored to Library".into();
            }
            Event::MoveUndone(_, Err(error)) => {
                self.error = Some(error);
                self.status = "Could not undo the album move".into();
            }
            Event::Restored(_, Err(error)) => {
                self.error = Some(error);
                self.status = "Images could not be moved to Library".into();
            }
            Event::Opened(Err(error))
            | Event::Changed(_, Err(error))
            | Event::EntryOpened(_, Err(error))
            | Event::Exported(_, Err(error)) => {
                self.error = Some(error);
                self.status = "Album operation could not finish".into();
            }
            Event::Previews(_, _) => unreachable!(),
        }
        if !self.busy && std::mem::take(&mut self.quit_after_work) {
            self.request_quit(ctx);
        }
    }

    fn set_album_collection(&mut self, path: &Path, title: &str, ready: bool, select: bool) {
        if !self.settings.album_capture.set_ready(path, title, ready) {
            self.error =
                Some("Pause another album before enabling this one. Up to 10 can be ready.".into());
            return;
        }
        if select {
            self.settings.album_capture.choose(Some(path));
        }
        self.status = if select {
            format!("Capture destination set to {title}")
        } else if ready {
            format!("{title} is ready in the capture destination menu")
        } else {
            format!("Collection paused for {title}")
        };
        self.persist_settings();
    }

    pub(super) fn album_manager_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let action = self.library.albums_ui(
            ui,
            &self.settings.output_dir,
            &self.settings.recent_files,
            &self.settings.album_capture,
        );
        self.sync_library_references();
        match action {
            Some(AlbumAction::New) => {
                self.albums.name.clear();
                self.view = View::NewAlbum;
            }
            Some(AlbumAction::Open(path)) => self.open_path(ctx, path, true),
            Some(AlbumAction::SetReady(path, title, ready)) => {
                self.set_album_collection(&path, &title, ready, false);
            }
            Some(AlbumAction::ChooseDestination(path, title)) => {
                self.set_album_collection(&path, &title, true, true);
            }
            Some(AlbumAction::Details(path, title, description)) => {
                self.file_dialog = Some(file_browser::FileDialog::AlbumDetails {
                    path,
                    title,
                    description,
                });
            }
            Some(AlbumAction::Export(path, name)) => self.export_album_pdf(ctx, path, &name),
            Some(AlbumAction::Reveal(path)) => {
                self.library_action(ctx, LibraryAction::Reveal(path))
            }
            None => {}
        }
    }

    pub(super) fn album_workspace_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(open) = &mut self.albums.open else {
            self.view = View::Albums;
            return;
        };
        let path = open.path.clone();
        let title = open.album.title.clone();
        let ready = self.settings.album_capture.ready(&path);
        let ready_count = self.settings.album_capture.destinations().count();
        let can_enable = ready == Some(true) || ready_count < album::MAX_READY_ALBUMS;
        let (collection_action, collection_icon) = match ready {
            Some(true) => ("Pause collecting", Icon::Pause),
            Some(false) => ("Resume collecting", Icon::Play),
            None => ("Enable collecting", Icon::Capture),
        };
        let mut toggle_collection = false;
        let mut requested = None;
        let mut open_entry = None;
        let mut export = false;
        let mut import = false;
        let mut restore = false;
        let mut visible_ids = Vec::new();
        ui.horizontal_wrapped(|ui| {
            if appearance::action_button(ui, "Back to Albums", Icon::Back, true, false).clicked() {
                self.view = View::Albums;
            }
            ui.separator();
            if appearance::action_button(ui, "Album details…", Icon::Pencil, true, false).clicked()
            {
                self.file_dialog = Some(file_browser::FileDialog::AlbumDetails {
                    path: path.clone(),
                    title: title.clone(),
                    description: open.album.description.clone(),
                });
            }
            if appearance::action_button(
                ui,
                collection_action,
                collection_icon,
                can_enable,
                ready != Some(true),
            )
            .hover_hint(if can_enable {
                "Manage whether this album appears in the capture destination menu"
            } else {
                "Pause another album before enabling this one. Up to 10 can be ready."
            })
            .clicked()
            {
                toggle_collection = true;
            }
            if appearance::action_button(ui, "Add placeholder", Icon::Create, true, false).clicked()
            {
                requested = Some(Change::Placeholder);
            }
            import = appearance::action_button(ui, "Add image…", Icon::Open, true, false).clicked();
            export = appearance::action_button(
                ui,
                "Export PDF…",
                Icon::SaveAs,
                !open.album.entries.is_empty(),
                false,
            )
            .clicked();
            if open.arranging {
                egui::ComboBox::from_id_salt("album-layout")
                    .selected_text(open.album.layout.label())
                    .show_ui(ui, |ui| {
                        for layout in Layout::ALL {
                            if ui
                                .selectable_label(open.album.layout == layout, layout.label())
                                .clicked()
                                && open.album.layout != layout
                            {
                                requested = Some(Change::Layout(layout));
                            }
                        }
                    })
                    .response
                    .hover_hint("PDF layout");
            }
        });
        ui.add_space(6.);
        if !open.album.description.is_empty() {
            ui.add(egui::Label::new(&open.album.description).truncate())
                .hover_hint(&open.album.description);
            ui.add_space(4.);
        }
        let collecting = ready == Some(true)
            && self
                .settings
                .album_capture
                .selected()
                .is_some_and(|(selected, _)| selected == path);
        if let Some(ready) = ready {
            ui.label(
                egui::RichText::new(if collecting {
                    "Current capture destination"
                } else if ready {
                    "Ready in the capture destination menu"
                } else {
                    "Collection paused"
                })
                .color(if ready {
                    appearance::satin_ink(ctx, TileTone::Teal)
                } else {
                    appearance::palette(ctx).muted
                }),
            );
        }
        let captures = open.album.captures();
        let placeholders = open.album.entries.len() - captures;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut open.arranging, false, "Browse by date");
            ui.selectable_value(&mut open.arranging, true, "Arrange pages");
            if captures + placeholders > 0 {
                ui.weak(if placeholders == 0 {
                    format!(
                        "{captures} {}",
                        if captures == 1 { "capture" } else { "captures" }
                    )
                } else {
                    format!("{captures} captures · {placeholders} waiting")
                });
            }
            if !open.arranging && !open.gallery.selected.is_empty() {
                ui.separator();
                ui.label(format!("{} selected", open.gallery.selected.len()));
                restore =
                    appearance::action_button(ui, "Move to Library", Icon::Library, true, true)
                        .hover_hint("Return the selected captures to Library as editable projects")
                        .clicked();
                if appearance::icon_button(ui, "Clear selection", Icon::Close).clicked() {
                    open.gallery.clear();
                }
            }
        });
        ui.separator();
        if let Some((id, title, note)) = &mut self.albums.details {
            let mut close = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Title");
                ui.add(
                    egui::TextEdit::singleline(title)
                        .char_limit(album::TITLE_LIMIT)
                        .desired_width(240.),
                );
                ui.label("Note");
                ui.add(
                    egui::TextEdit::singleline(note)
                        .char_limit(album::NOTE_LIMIT)
                        .desired_width(300.),
                );
                if appearance::action_button(ui, "Save details", Icon::Save, true, true).clicked() {
                    requested = Some(Change::Details {
                        id: *id,
                        title: title.clone(),
                        note: note.clone(),
                    });
                    close = true;
                }
                close |=
                    appearance::action_button(ui, "Cancel", Icon::Close, true, false).clicked();
            });
            if close {
                self.albums.details = None;
            }
            ui.separator();
        }
        if let Some(entry) = self.albums.remove.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(if entry.title.trim().is_empty() {
                    "Remove this entry and its artwork from the album?".to_owned()
                } else {
                    format!(
                        "Remove “{}” and its artwork from the album?",
                        entry.title.trim()
                    )
                });
                if appearance::action_button(ui, "Remove entry", Icon::Trash, true, true).clicked()
                {
                    requested = Some(Change::Remove(entry));
                    self.albums.remove = None;
                }
                if appearance::action_button(ui, "Cancel", Icon::Close, true, false).clicked() {
                    self.albums.remove = None;
                }
            });
            ui.separator();
        }
        if open.album.entries.is_empty() {
            ui.add_space(28.);
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.), egui::Sense::hover());
                appearance::sculpted_icon(
                    ui.painter(),
                    rect.center(),
                    Icon::Capture,
                    TileTone::Teal,
                    46.,
                    None,
                );
                ui.add_space(8.);
                ui.heading("Ready for your first capture");
                ui.label(if collecting {
                    "Use your capture shortcut to add a screenshot."
                } else if ready == Some(true) {
                    "Choose this album in the capture destination menu, or add an existing image."
                } else {
                    "Enable collecting, add a placeholder, or bring in an existing image."
                });
            });
        } else if open.arranging {
            let layout = open.album.layout;
            let minimum_width = 250.;
            let gap = ui.spacing().item_spacing.x;
            let fits = ((ui.available_width() + gap) / (minimum_width + gap)) as usize;
            let columns = layout.page().columns.min(fits.max(1));
            let rows = open.album.entries.len().div_ceil(columns);
            let row_height = if layout == Layout::Comparison {
                270.
            } else {
                230.
            };
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .id_salt(("album-rows", &path))
                .show_rows(ui, row_height, rows, |ui, visible_rows| {
                    let gap = ui.spacing().item_spacing.x;
                    let width = ((ui.available_width() - gap * (columns - 1) as f32)
                        / columns as f32)
                        .max(100.);
                    for row in visible_rows {
                        ui.horizontal(|ui| {
                            for index in
                                row * columns..((row + 1) * columns).min(open.album.entries.len())
                            {
                                let entry = &open.album.entries[index];
                                if entry.size.is_some() {
                                    visible_ids.push(entry.id);
                                }
                                ui.push_id(entry.id, |ui| {
                                    let card = album_card(
                                        ui,
                                        entry,
                                        open.previews.get(&entry.id),
                                        index,
                                        open.album.entries.len(),
                                        width,
                                        row_height,
                                    );
                                    if card.edit_image {
                                        open_entry = Some(entry.id);
                                    }
                                    if card.edit_details {
                                        self.albums.details = Some((
                                            entry.id,
                                            entry.title.clone(),
                                            entry.note.clone(),
                                        ));
                                    }
                                    if card.remove {
                                        self.albums.remove = Some(entry.clone());
                                    }
                                    if let Some((id, index)) = card.destination {
                                        requested = Some(Change::Move { id, index });
                                    }
                                });
                            }
                        });
                    }
                    crate::tooltip::finish_gallery(ui);
                });
        } else {
            let tile_size = self.library.zoom_thumbnails(ui);
            let (action, ids) = open.gallery.show(
                ui,
                &path,
                &open.album.entries,
                &open.previews,
                tile_size,
                self.settings.library.day_style,
            );
            visible_ids = ids;
            match action {
                Some(gallery::Action::Open(id)) => open_entry = Some(id),
                Some(gallery::Action::Details(id)) => {
                    if let Some(entry) = open.album.entries.iter().find(|entry| entry.id == id) {
                        self.albums.details = Some((id, entry.title.clone(), entry.note.clone()));
                    }
                }
                Some(gallery::Action::MoveToLibrary) => restore = true,
                None => {}
            }
        }
        // Keep offscreen previews bounded. The album already stores small PNGs for reloads.
        if open.previews.len() > 48 {
            open.previews.retain(|id, _| visible_ids.contains(id));
        }
        let previews: Vec<_> = visible_ids
            .into_iter()
            .filter(|id| !open.previews.contains_key(id))
            .collect();
        let move_ids = restore.then(|| open.gallery.selected.clone());
        if !previews.is_empty() && !self.albums.preview_loading {
            self.albums.preview_loading = true;
            let source = path.clone();
            let revision = self.albums.revision;
            let tx = self.work_tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let mut reader = album::Reader::open(&source).ok();
                let previews = previews
                    .into_iter()
                    .map(|id| {
                        let image = reader
                            .as_mut()
                            .and_then(|reader| reader.preview(id).ok())
                            .map(|image| crate::image_loading::color_image(&image));
                        let bytes = reader.as_ref().and_then(|r| r.project_bytes(id));
                        (id, EntryPreview { image, bytes })
                    })
                    .collect();
                let _ = tx.send(WorkEvent::Album(Event::Previews(revision, previews)));
                ctx.request_repaint();
            });
        }
        if toggle_collection {
            self.set_album_collection(&path, &title, ready != Some(true), false);
        }
        if let Some(id) = open_entry {
            self.open_album_entry(ctx, path, id);
        } else if let Some(ids) = move_ids {
            self.file_dialog = Some(file_browser::FileDialog::MoveToLibrary { album: path, ids });
        } else if let Some(change) = requested {
            self.change_album(ctx, path, change);
        } else if import {
            self.import_album_image(ctx, path);
        } else if export {
            self.export_album_pdf(ctx, path, &title);
        }
    }
}

#[derive(Default)]
struct CardAction {
    edit_image: bool,
    edit_details: bool,
    remove: bool,
    destination: Option<(u64, usize)>,
}

fn album_card(
    ui: &mut egui::Ui,
    entry: &album::Entry,
    preview: Option<&EntryPreview>,
    index: usize,
    count: usize,
    width: f32,
    height: f32,
) -> CardAction {
    let mut action = CardAction::default();
    let palette = appearance::palette(ui.ctx());
    let dragging = egui::DragAndDrop::has_payload_of_type::<EntryDrag>(ui.ctx());
    let card = egui::Frame::new()
        .fill(appearance::surface(ui.ctx()))
        .stroke(Stroke::new(1_f32, palette.border))
        .corner_radius(10)
        .inner_margin(10)
        .show(ui, |ui| {
            let content_width = (width - 22.).max(78.);
            ui.set_width(content_width);
            ui.set_min_height(height - 22.);
            ui.horizontal(|ui| {
                let grip = ui.add_sized(
                    [24., 24.],
                    egui::Button::new("")
                        .frame(false)
                        .sense(egui::Sense::drag()),
                );
                grip.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        "Drag to reorder",
                    )
                });
                appearance::icon(
                    ui.painter(),
                    grip.rect.center(),
                    Icon::List,
                    palette.muted,
                    16.,
                );
                grip.dnd_set_drag_payload(EntryDrag(entry.id));
                grip.hover_hint("Drag to reorder")
                    .on_hover_cursor(egui::CursorIcon::Grab);
                ui.add(egui::Label::new(egui::RichText::new(&entry.title).strong()).truncate())
                    .hover_hint(&entry.title);
            });
            let (rect, response) = ui.allocate_exact_size(
                Vec2::new(content_width, height - 126.),
                egui::Sense::click(),
            );
            ui.painter().rect_filled(rect, 6, palette.paper);
            if let Some(texture) = preview.and_then(|p| p.image.as_ref()) {
                let size = texture.size_vec2();
                let fit = (rect.width() / size.x).min(rect.height() / size.y);
                ui.painter().image(
                    texture.id(),
                    Rect::from_center_size(rect.center(), size * fit),
                    Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                    Color32::WHITE,
                );
            } else {
                appearance::icon(
                    ui.painter(),
                    rect.center() - Vec2::new(0., 10.),
                    Icon::Capture,
                    palette.muted,
                    25.,
                );
                ui.painter().text(
                    rect.center() + Vec2::new(0., 17.),
                    egui::Align2::CENTER_CENTER,
                    if entry.size.is_some() {
                        "Capture preview"
                    } else {
                        "Waiting for capture"
                    },
                    egui::FontId::proportional(12.),
                    palette.muted,
                );
            }
            action.edit_image = response.double_clicked() && entry.size.is_some();
            response.gallery_hint(|| capture_hover(entry, preview));
            let (meta, _) = ui.allocate_exact_size(
                Vec2::new(content_width, 18. - ui.spacing().item_spacing.y),
                egui::Sense::hover(),
            );
            if entry.size.is_some() {
                let details = image_size(entry, preview).line(ui, content_width);
                gallery_details::clipped_label(
                    ui,
                    meta.min,
                    content_width,
                    &details,
                    11.,
                    palette.muted,
                );
            }
            ui.add(
                egui::Label::new(if entry.note.is_empty() {
                    " "
                } else {
                    &entry.note
                })
                .truncate(),
            )
            .hover_hint(&entry.note);
            ui.horizontal(|ui| {
                action.edit_image |= ui
                    .add_enabled_ui(entry.size.is_some(), |ui| {
                        appearance::icon_button(ui, "Edit capture", Icon::Edit).clicked()
                    })
                    .inner;
                action.edit_details =
                    appearance::icon_button(ui, "Edit title and note", Icon::Pencil).clicked();
                if ui
                    .add_enabled_ui(index > 0, |ui| {
                        appearance::icon_button(ui, "Move earlier", Icon::Up).clicked()
                    })
                    .inner
                {
                    action.destination = Some((entry.id, index - 1));
                }
                if ui
                    .add_enabled_ui(index + 1 < count, |ui| {
                        appearance::icon_button(ui, "Move later", Icon::Down).clicked()
                    })
                    .inner
                {
                    action.destination = Some((entry.id, index + 1));
                }
                action.remove = appearance::icon_button(ui, "Remove entry", Icon::Trash).clicked();
            });
        });
    if dragging && card.response.contains_pointer() {
        ui.painter().rect_stroke(
            card.response.rect,
            10,
            Stroke::new(2_f32, palette.accent),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(source) = card.response.dnd_release_payload::<EntryDrag>()
        && source.0 != entry.id
    {
        action.destination = Some((source.0, index));
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finish(app: &mut MyImageApp, ctx: &egui::Context) {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while (app.busy || app.albums.preview_loading) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            app.handle_events(ctx);
        }
        assert!(!app.busy);
        assert!(!app.albums.preview_loading);
    }

    fn visible_project_bytes(app: &mut MyImageApp, ctx: &egui::Context, id: u64) -> u64 {
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.album_workspace_ui(ui, ctx));
        });
        finish(app, ctx);
        let preview = &app.albums.open.as_ref().unwrap().previews[&id];
        assert!(preview.image.is_some());
        preview.bytes.unwrap()
    }

    fn staged_move(ctx: &egui::Context, root: &Path) -> (MyImageApp, PathBuf, PathBuf) {
        let mut app = MyImageApp::with_context(ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = root.to_owned();
        app.guide_open = false;
        app.view = View::Library;
        let (path, _) = album::create(root, "Destination", Layout::Walkthrough).unwrap();
        let source = crate::project_store::capture(
            Arc::new(image::RgbaImage::new(64, 48)),
            root,
            Local::now(),
        )
        .unwrap();
        let receipt = album::MoveReceipt::stage_for_test(&path, &source);
        std::fs::remove_file(&source).unwrap();
        app.albums.undo_move = Some(UndoMove {
            receipt,
            favorites: Vec::new(),
        });
        (app, path, source)
    }

    #[test]
    fn ctrl_z_and_cmd_z_restore_the_last_album_move_once() {
        for (view, modifiers) in [
            (View::Library, egui::Modifiers::CTRL),
            (
                View::Home,
                egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND,
            ),
        ] {
            let storage = tempfile::tempdir().unwrap();
            let ctx = egui::Context::default();
            let (mut app, path, source) = staged_move(&ctx, storage.path());
            app.view = view;
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::Z,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    }],
                    ..Default::default()
                },
                |ctx| app.album_move_shortcut(ctx),
            );
            assert!(app.busy);
            finish(&mut app, &ctx);
            assert!(app.error.is_none(), "{:?}", app.error);
            assert_eq!(
                document::load_project(&source).unwrap().output_size(),
                [64, 48]
            );
            assert_eq!(album::Reader::open(&path).unwrap().album.captures(), 0);
            assert!(!app.can_undo_album_move());
        }
    }

    #[test]
    fn synced_capture_survives_stale_remove_confirmation() {
        let storage = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let (mut app, path, _) = staged_move(&ctx, storage.path());
        let updated = album::change(&path, Change::Placeholder).unwrap();
        let placeholder = updated
            .entries
            .iter()
            .find(|e| e.size.is_none())
            .unwrap()
            .clone();
        app.albums.open = Some(Opened {
            path: path.clone(),
            album: updated,
            previews: HashMap::new(),
            gallery: gallery::Gallery::default(),
            arranging: false,
        });
        app.albums.remove = Some(placeholder.clone());
        let doc = crate::document::Document {
            image: Arc::new(image::RgbaImage::new(64, 48)),
            annotations: vec![],
            geometry: Default::default(),
        };
        let filled = album::append_capture(&path, &doc, Local::now()).unwrap();
        assert!(
            filled
                .entries
                .iter()
                .any(|e| e.id == placeholder.id && e.size.is_some())
        );
        let entry = app.albums.remove.take().unwrap();
        app.change_album(&ctx, path.clone(), Change::Remove(entry));
        finish(&mut app, &ctx);
        let after = album::Reader::open(&path).unwrap().album;
        assert_eq!(after.captures(), filled.captures());
        assert!(app.error.as_deref().is_some_and(|e| e.contains("changed")));
    }

    #[test]
    fn disconnected_destination_cannot_write_into_a_different_album() {
        let storage = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = storage.path().to_owned();
        let external = storage.path().join("External");
        std::fs::create_dir(&external).unwrap();
        let (path, _) = album::create(&external, "Private", Layout::Walkthrough).unwrap();
        app.settings.album_capture.set_ready(&path, "Private", true);
        app.settings.album_capture.choose(Some(&path));
        std::fs::rename(&external, storage.path().join("Original")).unwrap();
        app.library.report_missing_album(&path);
        app.sync_library_references();
        assert!(app.settings.album_capture.selected().is_some());
        std::fs::create_dir(&external).unwrap();
        let (other, _) = album::create(&external, "Different", Layout::Walkthrough).unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::rename(&other, &path).unwrap();
        app.save_captured_image(&ctx, image::RgbaImage::new(64, 48), Local::now());
        finish(&mut app, &ctx);
        let after = album::Reader::open(&path).unwrap().album;
        assert_eq!(after.title, "Different");
        assert_eq!(app.settings.album_capture.ready(&path), Some(false));
        assert!(
            app.settings
                .recent_files
                .iter()
                .any(|p| is_project_path(p) && p.is_file())
        );
        assert!(
            app.error
                .as_deref()
                .is_some_and(|e| e.contains("disconnected"))
        );
        assert_eq!(
            after.captures(),
            0,
            "Wrote capture to a different album at the same path"
        );
    }
    #[test]
    fn pending_remove_is_withdrawn_when_its_entry_changes_but_survives_other_changes() {
        let storage = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let (mut app, path, _) = staged_move(&ctx, storage.path());
        let updated = album::change(&path, Change::Placeholder).unwrap();
        let placeholder = updated
            .entries
            .iter()
            .find(|entry| entry.size.is_none())
            .unwrap()
            .clone();
        app.albums.open = Some(Opened {
            path: path.clone(),
            album: updated,
            previews: HashMap::new(),
            gallery: gallery::Gallery::default(),
            arranging: false,
        });
        // The user asks to remove the empty placeholder.
        app.albums.remove = Some(placeholder.clone());
        // An unrelated entry changing leaves the question standing.
        let other = app.albums.open.as_ref().unwrap().album.entries[0].id;
        assert_ne!(other, placeholder.id);
        let updated = album::change(
            &path,
            Change::Details {
                id: other,
                title: "Renamed".into(),
                note: String::new(),
            },
        )
        .unwrap();
        app.albums.apply(&path, updated, None);
        assert_eq!(app.albums.remove.as_ref(), Some(&placeholder));
        // A capture fills the placeholder under the same id: the prompt no
        // longer describes what confirming would delete.
        let mut updated = app.albums.open.as_ref().unwrap().album.clone();
        let slot = updated
            .entries
            .iter_mut()
            .find(|entry| entry.id == placeholder.id)
            .unwrap();
        slot.size = Some([640, 480]);
        app.albums.apply(&path, updated, Some(placeholder.id));
        assert!(app.albums.remove.is_none());
    }

    #[test]
    fn undo_survives_unrelated_changes_but_expires_if_the_moved_entry_changes() {
        let storage = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let (mut app, path, _) = staged_move(&ctx, storage.path());
        let updated = album::change(&path, Change::Placeholder).unwrap();
        app.albums.apply(&path, updated, None);
        assert!(app.can_undo_album_move());
        let updated = album::change(
            &path,
            Change::Details {
                id: 1,
                title: "Changed".into(),
                note: String::new(),
            },
        )
        .unwrap();
        app.albums.apply(&path, updated, None);
        assert!(!app.can_undo_album_move());

        let (mut app, path, _) = staged_move(&ctx, storage.path());
        app.restore_album_projects(&ctx, path, BTreeSet::from([1]));
        finish(&mut app, &ctx);
        assert!(app.error.is_none(), "{:?}", app.error);
        assert!(!app.can_undo_album_move());
    }

    #[test]
    fn long_album_move_status_leaves_the_undo_button_visible() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.status = format!("Moved 3 images to {}", "W".repeat(album::TITLE_LIMIT));
        // The initial zoom pass overrides the first supplied screen rectangle.
        let _ = ctx.run(Default::default(), |_| {});
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(360., 80.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        app.album_move_status(ui);
                    });
                });
            },
        );
        let text = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => Some(text),
                    _ => None,
                })
                .unwrap()
        };
        let message = text(&app.status);
        let undo = text("Undo move");
        assert!(message.galley.elided);
        assert!(message.pos.x + message.galley.size().x < undo.pos.x);
        assert!(undo.pos.x + undo.galley.size().x <= 360.);
    }

    #[test]
    fn album_pinch_shares_library_width_after_settling_and_leaves_arrange_pages_alone() {
        use egui::Event::{PointerMoved, Zoom};
        let root = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.guide_open = false;
        app.updates.open = false;
        let (path, mut album) = album::create(root.path(), "Test", Layout::Walkthrough).unwrap();
        album.entries.push(album::Entry {
            id: 1,
            title: "Example".into(),
            note: String::new(),
            size: Some([640, 480]),
            captured_on: Some("2026-10-28".into()),
            captured_time: None,
            modified_at: None,
        });
        app.album_event(&ctx, Event::Opened(Ok((path, album))));
        let open = app.albums.open.as_mut().unwrap();
        open.previews.insert(
            1,
            EntryPreview {
                image: None,
                bytes: None,
            },
        );
        open.gallery.selected.insert(1);
        let draw = |app: &mut MyImageApp, time, events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1140., 750.))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.workspace_ui(ui, ctx));
                },
            );
            app.settings.library.tile_size.width()
        };
        assert_eq!(draw(&mut app, 0., vec![]), 200);
        let over_grid = PointerMoved(egui::pos2(150., 355.));
        assert_eq!(
            draw(&mut app, 0.1, vec![over_grid.clone(), Zoom(1.25)]),
            200
        );
        assert_eq!(draw(&mut app, 0.2, vec![Zoom(0.5)]), 200);
        assert_eq!(draw(&mut app, 0.5, vec![]), 125);
        let open = app.albums.open.as_mut().unwrap();
        assert_eq!(open.gallery.selected, BTreeSet::from([1]));
        open.arranging = true;
        draw(&mut app, 0.6, vec![over_grid, Zoom(2.)]);
        assert_eq!(draw(&mut app, 1., vec![]), 125);
    }

    #[test]
    fn captured_images_route_into_the_album_and_entry_edits_save_back_to_it() {
        let storage = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = storage.path().to_owned();
        app.settings.capture_destination = capture::CaptureDestination::Clipboard;
        app.settings.capture_output_size = crate::capture_size::OutputSize::Half;
        let (path, _) = album::create(storage.path(), "Demo", Layout::Walkthrough).unwrap();
        let (other, _) = album::create(storage.path(), "Other", Layout::Walkthrough).unwrap();
        app.settings.album_capture.set_ready(&path, "Demo", true);
        app.settings.album_capture.set_ready(&other, "Other", true);
        assert!(app.settings.album_capture.selected().is_none());
        app.settings.album_capture.choose(Some(&path));
        app.view = View::Home;
        let at = Local::now();
        app.save_captured_image(&ctx, image::RgbaImage::new(64, 48), at);
        finish(&mut app, &ctx);
        assert!(app.view == View::Home);
        assert!(app.document.is_none());
        assert_eq!(app.settings.recent_files, std::slice::from_ref(&path));
        assert_eq!(
            crate::library::scan(storage.path()).unwrap().entries.len(),
            2
        );
        assert!(
            album::Reader::open(&other)
                .unwrap()
                .album
                .entries
                .is_empty()
        );

        let reader = album::Reader::open(&path).unwrap();
        let entry = reader.album.entries[0].clone();
        assert_eq!(entry.size, Some([32, 24]));
        assert_eq!(
            entry.capture_time(),
            Some(at.format("%H:%M:%S").to_string())
        );
        app.open_path(&ctx, path.clone(), true);
        finish(&mut app, &ctx);
        assert!(app.view == View::Album);
        let initial_bytes = visible_project_bytes(&mut app, &ctx, entry.id);
        assert_eq!(Some(initial_bytes), reader.project_bytes(entry.id));
        drop(reader);
        let open = app.albums.open.as_mut().unwrap();
        open.gallery.selected.insert(entry.id);
        app.desktop_tx.send(DesktopEvent::Reopen).unwrap();
        let _ = ctx.run(Default::default(), |ctx| app.handle_events(ctx));
        assert!(app.view == View::Album);
        let open = app.albums.open.as_ref().unwrap();
        assert_eq!(open.path, path);
        assert!(open.gallery.selected.contains(&entry.id));
        assert_eq!(open.previews[&entry.id].bytes, Some(initial_bytes));
        app.open_album_entry(&ctx, path.clone(), entry.id);
        finish(&mut app, &ctx);
        let doc = app.document.as_mut().unwrap();
        let before = doc.edit_state();
        let mut label =
            crate::templates::annotation(document::AnnotationKind::Text, [1., 1., 30., 22.]);
        label.text = "Local edit".into();
        label.font_size = 10.;
        doc.annotations.push(label);
        app.history.commit(before, doc);
        assert!(app.has_unsaved_edits());
        app.open_path(&ctx, path.clone(), true);
        finish(&mut app, &ctx);
        assert!(app.view == View::Album);
        assert!(!app.has_unsaved_edits());
        let mut reader = album::Reader::open(&path).unwrap();
        let updated_bytes = visible_project_bytes(&mut app, &ctx, entry.id);
        assert_eq!(Some(updated_bytes), reader.project_bytes(entry.id));
        assert_ne!(updated_bytes, initial_bytes);
        let saved = reader.document(entry.id).unwrap();
        assert_eq!(saved.annotations[0].text, "Local edit");
        assert_eq!(
            crate::library::scan(storage.path()).unwrap().entries.len(),
            2
        );
        app.view = View::Albums;
        app.change_album(
            &ctx,
            path.clone(),
            Change::AlbumDetails {
                title: "Renamed demo".into(),
                description: "Screens from the demo".into(),
            },
        );
        finish(&mut app, &ctx);
        assert_eq!(
            app.settings.album_capture.selected(),
            Some((path.as_path(), "Renamed demo"))
        );
        let reader = album::Reader::open(&path).unwrap();
        assert_eq!(reader.album.title, "Renamed demo");
        assert_eq!(reader.album.description, "Screens from the demo");
        drop(reader);
        assert!(app.view == View::Albums);
        app.set_album_collection(&path, "Renamed demo", false, false);
        assert!(app.settings.album_capture.selected().is_none());
        app.set_album_collection(&other, "Other", true, true);
        app.save_captured_image(&ctx, image::RgbaImage::new(64, 48), Local::now());
        finish(&mut app, &ctx);
        assert_eq!(album::Reader::open(&path).unwrap().album.captures(), 1);
        assert_eq!(album::Reader::open(&other).unwrap().album.captures(), 1);
    }

    #[test]
    fn a_missing_album_routes_the_capture_to_a_recoverable_standalone_project() {
        let storage = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = storage.path().to_owned();
        let missing = storage.path().join("Missing.bedizalbum");
        let other = storage.path().join("Other.bedizalbum");
        app.settings
            .album_capture
            .set_ready(&missing, "Missing album", true);
        app.settings.album_capture.set_ready(&other, "Other", true);
        app.settings.album_capture.choose(Some(&missing));
        app.save_captured_image(&ctx, image::RgbaImage::new(48, 32), Local::now());
        finish(&mut app, &ctx);
        assert!(app.settings.album_capture.selected().is_none());
        assert_eq!(app.settings.album_capture.ready(&missing), Some(false));
        assert_eq!(app.settings.album_capture.ready(&other), Some(true));
        let paths = &app.settings.recent_files;
        assert_eq!(paths.len(), 1);
        assert_eq!(
            document::load_project(&paths[0]).unwrap().output_size(),
            [48, 32]
        );
    }

    #[test]
    fn dropping_on_an_album_card_targets_that_entry_position() {
        let ctx = egui::Context::default();
        let entry = album::Entry {
            id: 2,
            title: "Destination".into(),
            note: String::new(),
            size: None,
            captured_on: None,
            captured_time: None,
            modified_at: None,
        };
        let pointer = egui::pos2(100., 110.);
        let button = |pressed| egui::Event::PointerButton {
            pos: pointer,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut action = CardAction::default();
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(pointer), button(true)],
            vec![button(false)],
        ] {
            if events.len() == 1 {
                egui::DragAndDrop::set_payload(&ctx, EntryDrag(1));
            }
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400., 320.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        action = album_card(ui, &entry, None, 1, 2, 320., 230.);
                    });
                },
            );
        }
        assert_eq!(action.destination, Some((1, 1)));
    }
}
