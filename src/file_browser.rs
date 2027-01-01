use super::*;
use crate::appearance::Icon as DialogIcon;
use crate::dialogs::{self, Dialog};
use crate::library_files::{self, Operation, Outcome};
use crate::library_panel::{MovePicker, PickerAction};

pub(super) struct NewMoveAlbum {
    pub(super) paths: Vec<PathBuf>,
    pub(super) picker: MovePicker,
    pub(super) name: String,
    pub(super) layout: crate::album::Layout,
    pub(super) error: Option<String>,
}

pub(super) enum FileDialog {
    ImportNotes(Vec<String>),
    Storage,
    ChangeStorage {
        destination: PathBuf,
        move_existing: bool,
    },
    Trash {
        paths: Vec<PathBuf>,
        skip_confirmation: bool,
    },
    MoveToAlbum {
        paths: Vec<PathBuf>,
        picker: MovePicker,
    },
    NewMoveAlbum(Box<NewMoveAlbum>),
    MoveToLibrary {
        album: PathBuf,
        ids: std::collections::BTreeSet<u64>,
    },
    Rename {
        path: PathBuf,
        name: String,
        error: Option<String>,
    },
    AlbumDetails {
        path: PathBuf,
        title: String,
        description: String,
    },
    Info(PathBuf),
}
impl MyImageApp {
    fn leave_unavailable_video(&mut self, paths: &[PathBuf], fallback: View) -> bool {
        if self.video_workspace_active()
            && !self.editing_video_frame()
            && self
                .video_path
                .as_ref()
                .is_some_and(|path| paths.contains(path))
        {
            // The hidden session can still save any pending video edits.
            self.view = fallback;
            return true;
        }
        false
    }

    pub(super) fn sync_library_references(&mut self) {
        let missing = self.library.take_missing_paths();
        if !missing.is_empty() {
            self.settings.recent_files.retain(|p| !missing.contains(p));
            let mut removed = Vec::new();
            for path in &missing {
                if self.library.album_offline(path) {
                    if self.settings.album_capture.disconnected(path) {
                        self.status = "Album drive disconnected. Refresh Albums and re-enable the destination after reconnecting.".into();
                    }
                } else {
                    removed.push(path.clone());
                }
            }
            self.settings.album_capture.forget(&removed);
            self.leave_unavailable_video(&missing, View::VideoStart);
            if self.albums.forget(&missing) && self.view == View::Album {
                self.view = View::Albums;
            }
        }
        let preferences = self.library.take_preferences_change();
        let changed = preferences.is_some() || !missing.is_empty();
        if let Some(preferences) = preferences {
            self.settings.library = preferences;
        }
        if changed {
            self.persist_settings();
        }
        // The open in-memory document is intentionally untouched, including edits.
    }

    fn begin_storage_change(
        &mut self,
        ctx: &egui::Context,
        destination: PathBuf,
        move_existing: bool,
    ) {
        if self.busy {
            return;
        }
        self.finish_edit();
        self.busy = true;
        self.error = None;
        self.status = if move_existing {
            "Preparing to move captures and projects…"
        } else {
            "Updating storage…"
        }
        .into();
        let source = self.settings.output_dir.clone();
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::storage_move::prepare(
                &source,
                &destination,
                move_existing,
                |done, total| {
                    let _ = tx.send(WorkEvent::StorageProgress(done, total));
                    ctx.request_repaint();
                },
            );
            let _ = tx.send(WorkEvent::StoragePrepared(result));
            ctx.request_repaint();
        });
    }

    pub(super) fn storage_prepared(
        &mut self,
        ctx: &egui::Context,
        result: Result<crate::storage_move::PreparedMove, String>,
    ) {
        let prepared = match result {
            Ok(prepared) => prepared,
            Err(error) => {
                self.busy = false;
                self.status = "Storage unchanged".into();
                self.error = Some(error);
                return;
            }
        };
        if let Some(preferences) = self.library.take_preferences_change() {
            self.settings.library = preferences;
        }
        let next = prepared.settings(&self.settings);
        #[cfg(mac_app_store)]
        let next = {
            let mut next = next;
            if !self.demo {
                match crate::mac_store::bookmark(&next.output_dir) {
                    Ok(data) => next.library_bookmark = data,
                    Err(e) => {
                        self.busy = false;
                        self.status = "Storage unchanged".into();
                        self.error = Some(format!(
                            "Cannot remember this folder. All originals are intact. {e}"
                        ));
                        return;
                    }
                }
            }
            next
        };
        // Persist references before any originals can be retired, including on restart.
        if !self.demo
            && let Err(error) = storage::save_settings(&next)
        {
            self.busy = false;
            self.status = "Storage unchanged".into();
            self.error = Some(format!(
                "Could not save storage preferences: {error}\nAll originals are intact; verified copies remain in {}.",
                prepared.destination.display()
            ));
            return;
        }
        for path in [&mut self.project_path, &mut self.last_path]
            .into_iter()
            .flatten()
        {
            prepared.remap(path);
        }
        self.albums.remap(&prepared);
        self.undo_trash = None;
        self.deleted.clear();
        self.settings = next;
        self.library = LibraryPanel::with_preferences(self.settings.library.clone());
        if let Some(loader) = &self.image_loader {
            loader.clear();
        }
        let count = prepared.paths.len();
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        self.status = "Storage updated · finishing move…".into();
        std::thread::spawn(move || {
            let warnings = crate::storage_move::retire_originals(prepared);
            let _ = tx.send(WorkEvent::StorageFinished(count, warnings));
            ctx.request_repaint();
        });
    }

    pub(super) fn library_action(&mut self, ctx: &egui::Context, action: LibraryAction) {
        if self.editing_video_frame() {
            return;
        }
        match action {
            LibraryAction::Open(p) => self.open_path(ctx, p, true),
            LibraryAction::Copy(path) => self.copy_library_image(ctx, path),
            LibraryAction::Storage => self.file_dialog = Some(FileDialog::Storage),
            LibraryAction::MoveToAlbum(paths) => {
                self.file_dialog = Some(FileDialog::MoveToAlbum {
                    paths,
                    picker: MovePicker::default(),
                });
            }
            LibraryAction::ReviewTrash(path) => {
                self.file_dialog = Some(FileDialog::Trash {
                    paths: vec![path],
                    skip_confirmation: false,
                });
            }
            LibraryAction::Trash(paths) => {
                if self.settings.confirm_trash {
                    self.file_dialog = Some(FileDialog::Trash {
                        paths,
                        skip_confirmation: false,
                    });
                } else {
                    self.start_file_operation(ctx, Operation::Trash(paths));
                }
            }
            LibraryAction::Duplicate(paths) => {
                self.start_file_operation(ctx, Operation::Duplicate(paths))
            }
            LibraryAction::Rename(path) => {
                let name = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                self.file_dialog = Some(FileDialog::Rename {
                    path,
                    name,
                    error: None,
                });
            }
            LibraryAction::Info(path) => self.file_dialog = Some(FileDialog::Info(path)),
            LibraryAction::Reveal(path) => {
                if let Err(e) = library_files::reveal(&path) {
                    self.error = Some(e);
                }
            }
            LibraryAction::RevealLibrary(path) => {
                if !path.starts_with(&self.settings.output_dir) {
                    self.error=Some("This file is outside your library folder. Use Reveal in Finder/Explorer to locate it.".into());
                } else {
                    self.view = View::Library;
                    self.library.reveal_in_library(path);
                }
            }
        }
    }
    // Missing linked projects must fail the copy rather than expose the
    // original pixels behind a saved redaction.
    pub(super) fn library_copy_path(&self, path: PathBuf) -> PathBuf {
        self.linked_project(&path).cloned().unwrap_or(path)
    }

    fn copy_library_image(&mut self, ctx: &egui::Context, path: PathBuf) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        self.status = "Copying image…".into();
        let path = self.library_copy_path(path);
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = crate::image_clipboard::file_pixels(&path).and_then(|pixels| {
                crate::image_clipboard::write_image(&pixels)?;
                Ok([pixels.width(), pixels.height()])
            });
            let event = if result.is_err() && library_files::is_missing(&path) {
                WorkEvent::MissingOpen(path)
            } else {
                WorkEvent::FileCopied(path, result)
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    pub(super) fn start_file_operation(&mut self, ctx: &egui::Context, op: Operation) {
        if self.busy {
            return;
        }
        let active = op
            .paths()
            .iter()
            .any(|p| self.project_path.as_ref() == Some(p) || self.last_path.as_ref() == Some(p));
        if active && !self.can_replace_image(ctx, PendingAction::Files(op.clone())) {
            return;
        }
        let op = if let Operation::Trash(mut paths) = op {
            let companions = crate::project_store::owned_companions(&self.settings, &paths);
            for source in companions {
                if !paths.contains(&source) {
                    paths.push(source);
                }
            }
            Operation::Trash(paths)
        } else {
            op
        };
        self.busy = true;
        self.status = "Updating files…".into();
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(WorkEvent::Files(library_files::run_with_undo(op)));
            ctx.request_repaint();
        });
    }
    pub(super) fn file_operation_finished(&mut self, ctx: &egui::Context, mut result: Outcome) {
        self.busy = false;
        if let Some(receipt) = result.undo_trash.take() {
            self.offer_trash_undo(ctx, receipt, &result.removed);
        }
        let removed_active = result
            .removed
            .iter()
            .any(|p| self.project_path.as_ref() == Some(p) || self.last_path.as_ref() == Some(p));
        let removed: Vec<_> = result
            .removed
            .iter()
            .chain(&result.missing)
            .cloned()
            .collect();
        // Use the visible item as the pivot before pruning the strip. A video
        // can have a different image still open behind it in the editor.
        let active = if self.leave_unavailable_video(&result.removed, View::Editor) {
            self.video_path.as_ref()
        } else if removed_active && self.view == View::Editor {
            self.project_path.as_ref().or(self.last_path.as_ref())
        } else {
            None
        };
        self.remaining_recents_after_trash = active
            .filter(|_| !self.quit_after_work)
            .map(|path| self.recents_after_trash(path, &removed));
        self.leave_unavailable_video(&result.missing, View::VideoStart);
        self.settings.album_capture.forget(&removed);
        if self.albums.forget(&removed) && self.view == View::Album {
            self.view = View::Albums;
        }
        if removed_active {
            self.clear_current_image();
        }
        self.settings
            .recent_files
            .retain(|p| !result.removed.contains(p) && !result.missing.contains(p));
        self.library.files_removed(&removed);
        for (old, new) in &result.renamed {
            for target in self.settings.project_sources.values_mut() {
                if target == old {
                    *target = new.clone();
                }
            }
            for p in &mut self.settings.recent_files {
                if p == old {
                    *p = new.clone();
                }
            }
            if self.project_path.as_ref() == Some(old) {
                self.project_path = Some(new.clone());
            }
            if self.last_path.as_ref() == Some(old) {
                self.last_path = Some(new.clone());
            }
            self.albums.rename(old, new);
            self.settings.album_capture.remap(|path| {
                if path == old {
                    *path = new.clone();
                }
            });
            self.library.renamed_path(old, new);
        }
        for p in &result.created {
            storage::remember_recent(&mut self.settings, p.clone());
        }
        if let Some(p) = self.library.take_preferences_change() {
            self.settings.library = p;
        }
        self.persist_settings();
        if !result.created.is_empty() || !result.renamed.is_empty() {
            if let Some(loader) = &self.image_loader {
                loader.clear();
            }
            self.library.refresh();
        }
        self.status = if !result.removed.is_empty() {
            format!("Moved {} file(s) to Trash", result.removed.len())
        } else if !result.created.is_empty() {
            format!("Duplicated {} file(s)", result.created.len())
        } else if !result.renamed.is_empty() {
            "File renamed".into()
        } else if !result.missing.is_empty() {
            format!(
                "Removed {} missing file(s) from Library and Recents",
                result.missing.len()
            )
        } else {
            "No files changed".into()
        };
        self.error = (!result.errors.is_empty()).then(|| result.errors.join("\n"));
        self.open_next_recent_after_trash(ctx);
    }
    pub(super) fn file_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.file_dialog.take() else {
            return;
        };
        let mut close = false;
        let mut operation = None;
        let mut confirm_trash = None;
        let mut choose_storage = false;
        let mut storage_change = None;
        let mut album_details = None;
        let mut move_to_library = false;
        let (title, icon) = match dialog {
            FileDialog::ImportNotes(_) => ("Snagit import notes".to_owned(), Icon::Info),
            FileDialog::Storage => ("Storage folder".to_owned(), Icon::OpenProject),
            FileDialog::ChangeStorage { .. } => {
                ("Change storage folder".to_owned(), Icon::OpenProject)
            }
            FileDialog::Trash { ref paths, .. } => (
                format!("Move {} file(s) to Trash?", paths.len()),
                Icon::Trash,
            ),
            FileDialog::NewMoveAlbum(draft) => {
                self.new_move_album_ui(ctx, draft);
                return;
            }
            FileDialog::MoveToAlbum { paths, mut picker } => {
                match picker.show(ctx, &mut self.library, &self.settings, &paths) {
                    PickerAction::Cancel => {}
                    PickerAction::NewAlbum(name) => {
                        self.file_dialog = Some(FileDialog::NewMoveAlbum(Box::new(NewMoveAlbum {
                            paths,
                            picker,
                            name,
                            layout: Default::default(),
                            error: None,
                        })));
                        ctx.request_repaint();
                    }
                    PickerAction::Confirm(path) => {
                        self.move_library_projects(ctx, path, paths);
                    }
                    PickerAction::KeepOpen => {
                        self.file_dialog = Some(FileDialog::MoveToAlbum { paths, picker })
                    }
                }
                return;
            }
            FileDialog::MoveToLibrary { ref ids, .. } => (
                if ids.len() == 1 {
                    "Move this image to Library?".to_owned()
                } else {
                    format!("Move {} images to Library?", ids.len())
                },
                Icon::Library,
            ),
            FileDialog::Rename { .. } => ("Rename file".to_owned(), Icon::Edit),
            FileDialog::AlbumDetails { .. } => ("Album details".to_owned(), Icon::Album),
            FileDialog::Info(_) => ("File info".to_owned(), Icon::Info),
        };
        let subtitle = match &dialog {
            FileDialog::ImportNotes(_) => "Your original .snagx file is unchanged.",
            FileDialog::AlbumDetails { .. } | FileDialog::MoveToLibrary { .. } => "",
            _ => "Your project library.",
        };
        let shown=Dialog::new(&title, subtitle, icon, 470.).modal(ctx,egui::Id::new("library-file-dialog"),|ui| {
            match &mut dialog {
                FileDialog::ImportNotes(notes) => {
                    egui::ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                        for note in notes { ui.label(note.as_str()); ui.add_space(6.); }
                    });
                    ui.weak("Continue to edit and save the imported content as a Bediz project.");
                    if dialogs::primary(ui, "Continue", DialogIcon::Check).clicked() { close = true; }
                }
                FileDialog::Storage => {

                    ui.label("Each project contains its original image and editable changes. PNG/JPEG files are created only when you export.");
                    ui.add_space(8.);
                    ui.strong("Library & captures");
                    ui.label(self.settings.output_dir.display().to_string());
                    ui.strong("New .myimage projects");
                    let projects = storage::projects_folder(&self.settings);
                    ui.label(projects.display().to_string());
                    ui.horizontal_wrapped(|ui| {
                        for (label, folder) in [("Open library folder", self.settings.output_dir.clone()), ("Open projects folder", projects)] {
                            if dialogs::secondary(ui, label, Icon::Open).clicked()
                                && let Err(error) = library_files::open_folder(&folder) {
                                    self.error = Some(error);
                            }
                        }
                    });
                    ui.separator();
                    ui.label("Change storage for future captures and projects, with the option to move your existing library too.");
                    ui.horizontal_wrapped(|ui| {
                        if dialogs::primary(ui, "Change storage folder…", Icon::OpenProject).clicked() {
                            choose_storage = true;
                        }
                        if dialogs::secondary(ui, "Done", DialogIcon::Check).clicked() { close = true; }
                    });
                }
                FileDialog::ChangeStorage { destination, move_existing } => {

                    ui.strong("From"); ui.label(self.settings.output_dir.display().to_string());
                    ui.strong("To"); ui.label(destination.display().to_string());
                    ui.add_space(8.);
                    crate::appearance::checkbox(ui, move_existing, "Move existing captures and projects");
                    if *move_existing {
                        ui.label("Move images and .myimage projects from the current library. Date folders, favorites and Recents follow automatically. Conflicting filenames get a new name.");
                        ui.weak("Files outside this library, linked folders and other file types stay where they are. Open projects keep their unsaved edits.");
                    } else {
                        ui.label("Use this folder for new captures and projects only. Existing files and their Recents stay at their current locations.");
                    }
                    ui.horizontal_wrapped(|ui| {
                        if dialogs::secondary(ui, "Cancel", DialogIcon::Close).clicked() { close = true; }
                        if dialogs::primary(ui, if *move_existing { "Move and switch" } else { "Use folder" }, DialogIcon::OpenProject).clicked() {
                            storage_change = Some((destination.clone(), *move_existing)); close = true;
                        }
                    });
                }
                FileDialog::Trash { paths, skip_confirmation } => {

                    ui.label("You can restore them from your system Trash or Recycle Bin. The selected projects, their embedded images and edits, and any linked legacy captures in Bediz storage will be moved.");
                    egui::ScrollArea::vertical().max_height(180.).show(ui,|ui| {for p in paths.iter() {ui.label(p.file_name().unwrap_or_default().to_string_lossy());}});
                    ui.add_space(8.);
                    crate::appearance::checkbox(ui, skip_confirmation, "Don’t ask again");
                    ui.weak("You can turn Trash confirmations back on in Settings.");
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui| {
                        if dialogs::secondary(ui, "Cancel", DialogIcon::Close).clicked() {close=true;}
                        if dialogs::danger(ui, "Move to Trash", DialogIcon::Trash).clicked() {
                            confirm_trash = Some(!*skip_confirmation);
                            operation=Some(Operation::Trash(paths.clone()));
                            close=true;
                        }
                    });
                }
                FileDialog::MoveToAlbum { .. } | FileDialog::NewMoveAlbum(_) => unreachable!("handled by the cover gallery"),
                FileDialog::MoveToLibrary { album, ids } => {
                    let valid = self.albums.review_move_to_library(ui, album, ids);
                    let label = if ids.len() == 1 {
                        "Move image".to_owned()
                    } else {
                        format!("Move {} images", ids.len())
                    };
                    dialogs::actions(ui, |ui| {
                        close = dialogs::secondary(ui, "Cancel", DialogIcon::Close).clicked();
                        move_to_library = dialogs::button(
                            ui, &label, Icon::Library, dialogs::Action::Primary, valid && !self.busy,
                        ).clicked();
                    });
                }
                FileDialog::Rename{path,name,error} => {

                    ui.label("Name"); ui.text_edit_singleline(name);
                    ui.weak(format!("The .{} extension is kept.",path.extension().unwrap_or_default().to_string_lossy()));
                    if let Some(e)=error.as_ref() { dialogs::notice(ui, DialogIcon::Info, "Name unavailable", e, true); }
                    ui.horizontal_wrapped(|ui| {
                        if dialogs::secondary(ui, "Cancel", DialogIcon::Close).clicked() {close=true;}
                        if dialogs::primary(ui, "Rename", DialogIcon::Check).clicked() {
                            match library_files::rename_target(path,name) {
                                Ok(target) if target!=*path && target.exists()=>*error=Some("A file with this name already exists.".into()),
                                Ok(_)=>{operation=Some(Operation::Rename(path.clone(),name.clone()));close=true;},
                                Err(e)=>*error=Some(e),
                            }
                        }
                    });
                }
                FileDialog::AlbumDetails { path, title, description } => {
                    ui.strong("Title");
                    ui.add(egui::TextEdit::singleline(title)
                        .hint_text("Album title")
                        .desired_width(f32::INFINITY)
                        .char_limit(crate::album::TITLE_LIMIT));
                    ui.add_space(8.);
                    ui.strong("Description");
                    ui.add(egui::TextEdit::multiline(description)
                        .hint_text("What’s inside this album?")
                        .desired_width(f32::INFINITY)
                        .desired_rows(3)
                        .char_limit(crate::album::DESCRIPTION_LIMIT));
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui| {
                        if dialogs::secondary(ui, "Cancel", DialogIcon::Close).clicked() { close = true; }
                        if ui.add_enabled_ui(!title.trim().is_empty(), |ui| {
                            dialogs::primary(ui, "Save details", DialogIcon::Check).clicked()
                        }).inner {
                            album_details = Some((path.clone(), title.clone(), description.clone()));
                            close = true;
                        }
                    });
                }
                FileDialog::Info(path) => {

                    ui.strong(path.file_name().unwrap_or_default().to_string_lossy());
                    ui.label(path.to_string_lossy());
                    match std::fs::metadata(&path) {
                        Ok(m)=>{
                            ui.label(format!("Size: {} bytes",m.len()));
                            for (label,date) in [("Created",m.created()),("Modified",m.modified())] {
                                if let Ok(date)=date {let date: chrono::DateTime<chrono::Local>=date.into();ui.label(format!("{label}: {}",date.format("%Y-%m-%d %H:%M:%S")));}
                            }
                            ui.weak(if path.extension().is_some_and(|e|e.eq_ignore_ascii_case("myimage")) {"Editable project · original image and annotations"} else if crate::library::is_recording(path) {"Video file"} else {"Image file"});
                        }
                        Err(e)=>{ui.label(e.to_string());}
                    }
                    if dialogs::primary(ui, "Done", DialogIcon::Check).clicked(){close=true;}
                }
            }
        });
        if shown.should_close() {
            close = true;
        }
        if move_to_library
            && !close
            && let FileDialog::MoveToLibrary { album, ids } = dialog
        {
            self.restore_album_projects(ctx, album, ids);
            return;
        }
        self.file_dialog = (!close).then_some(dialog);
        if choose_storage {
            self.choose_library_folder();
        }
        if let Some((destination, move_existing)) = storage_change {
            self.begin_storage_change(ctx, destination, move_existing);
        }
        if let Some(confirm) = confirm_trash
            && self.settings.confirm_trash != confirm
        {
            self.settings.confirm_trash = confirm;
            self.persist_settings();
        }
        if let Some(op) = operation {
            self.start_file_operation(ctx, op);
        }
        if let Some((path, title, description)) = album_details {
            self.change_album(
                ctx,
                path,
                crate::album::Change::AlbumDetails { title, description },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        app: &mut MyImageApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 800.))),
                modifiers: match events.last() {
                    Some(egui::Event::PointerButton { modifiers, .. }) => *modifiers,
                    _ => egui::Modifiers::NONE,
                },
                events,
                ..Default::default()
            },
            |ctx| {
                if app.view == View::Album {
                    egui::CentralPanel::default().show(ctx, |ui| app.workspace_ui(ui, ctx));
                }
                app.organizer_ui(ctx);
                app.file_dialog_ui(ctx);
                app.appearance_ui(ctx);
            },
        )
    }

    fn click(app: &mut MyImageApp, ctx: &egui::Context, label: &str) {
        click_with_modifiers(app, ctx, label, egui::Modifiers::NONE);
    }

    fn click_with_modifiers(
        app: &mut MyImageApp,
        ctx: &egui::Context,
        label: &str,
        modifiers: egui::Modifiers,
    ) {
        for _ in 0..3 {
            frame(app, ctx, vec![]);
        }
        let output = frame(app, ctx, vec![]);
        let position = output
            .shapes
            .iter()
            .find_map(|shape| {
                if let egui::Shape::Text(text) = &shape.shape {
                    (text.galley.job.text == label)
                        .then(|| Rect::from_min_size(text.pos, text.galley.size()).center())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("Missing {label}"));
        for pressed in [true, false] {
            frame(
                app,
                ctx,
                vec![
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers,
                    },
                ],
            );
        }
    }

    #[test]
    fn move_to_library_requires_confirmation_and_cancel_keeps_selection() {
        use crate::album;
        let storage = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = storage.path().to_owned();
        app.guide_open = false;
        let (path, _) = album::create(storage.path(), "Demo", album::Layout::Walkthrough).unwrap();
        let doc = Document {
            image: Arc::new(image::RgbaImage::new(64, 48)),
            annotations: Vec::new(),
            geometry: Default::default(),
        };
        album::append(&path, &doc, "First", None).unwrap();
        album::append(&path, &doc, "Second", None).unwrap();
        album::append(&path, &doc, "Third", None).unwrap();
        let album = album::change(
            &path,
            album::Change::Details {
                id: 2,
                title: "Second".into(),
                note: "Only in this album".into(),
            },
        )
        .unwrap();
        app.album_event(
            &ctx,
            album_workspace::Event::Opened(Ok((path.clone(), album))),
        );

        click(&mut app, &ctx, "First");
        click(&mut app, &ctx, "Move to Library");
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToLibrary { album, ids })
            if album == &path && ids.iter().copied().eq([1]))
        );
        assert!(!app.busy);
        click(&mut app, &ctx, "Cancel");
        assert!(app.file_dialog.is_none());
        assert_eq!(album::Reader::open(&path).unwrap().album.captures(), 3);

        click_with_modifiers(&mut app, &ctx, "Second", egui::Modifiers::CTRL);
        click(&mut app, &ctx, "Move to Library");
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToLibrary { album, ids })
            if album == &path && ids.iter().copied().eq([1, 2]))
        );
        assert!(!app.busy);
        let review = frame(&mut app, &ctx, vec![]);
        assert!(review.shapes.iter().any(|shape|
            matches!(&shape.shape, egui::Shape::Text(t) if t.galley.job.text == "Album notes on the selected images will be lost.")));
        click(&mut app, &ctx, "Move 2 images");
        assert!(app.file_dialog.is_none());
        assert!(app.busy);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while app.busy && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
            app.handle_events(&ctx);
        }
        assert!(!app.busy);
        assert!(app.error.is_none(), "{:?}", app.error);
        let album = album::Reader::open(&path).unwrap().album;
        assert_eq!(album.captures(), 1);
        assert_eq!(album.entries[0].title, "Third");
        assert_eq!(app.status, "Moved 2 images to Library");

        // A stale request must never silently shrink a multi-selection.
        app.file_dialog = Some(FileDialog::MoveToLibrary {
            album: path.clone(),
            ids: [1, 3].into_iter().collect(),
        });
        click(&mut app, &ctx, "Move 2 images");
        assert!(!app.busy);
        assert!(app.file_dialog.is_some());
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(app.file_dialog.is_none());
        assert_eq!(album::Reader::open(&path).unwrap().album.captures(), 1);
    }

    #[test]
    fn new_album_keeps_selection_and_waits_for_move_confirmation() {
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = directory.path().to_owned();
        let sources: Vec<_> = (0..2)
            .map(|_| {
                crate::project_store::capture(
                    Arc::new(image::RgbaImage::new(64, 48)),
                    directory.path(),
                    chrono::Local::now(),
                )
                .unwrap()
            })
            .collect();
        app.library_action(&ctx, LibraryAction::MoveToAlbum(sources.clone()));
        click(&mut app, &ctx, "New album");
        click(&mut app, &ctx, "Back");
        let folder = directory.path().join("Albums");
        assert!(!folder.exists());
        click(&mut app, &ctx, "New album");
        click(&mut app, &ctx, "Untitled album");
        frame(&mut app, &ctx, vec![egui::Event::Text("Research".into())]);
        click(&mut app, &ctx, "Storyboard");
        click(&mut app, &ctx, "Create album");
        let WorkEvent::Album(event) = app.work_rx.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("Expected the album creation worker");
        };
        app.album_event(&ctx, event);
        frame(&mut app, &ctx, vec![]);
        let Some(FileDialog::MoveToAlbum { paths, picker }) = &app.file_dialog else {
            panic!("Expected the move confirmation");
        };
        assert_eq!(paths, &sources);
        assert!(picker.reviewing && !app.busy);
        let path = picker.destination.clone().unwrap();
        assert_eq!(path.parent(), Some(folder.as_path()));
        click(&mut app, &ctx, "Cancel");
        assert!(app.file_dialog.is_none() && !app.busy);
        assert!(sources.iter().all(|source| source.exists()));
        let saved = crate::album::Reader::open(&path).unwrap().album;
        assert_eq!(saved.title, "Research");
        assert_eq!(saved.layout, crate::album::Layout::Storyboard);
        assert_eq!(saved.captures(), 0);
    }

    #[test]
    fn new_album_creation_error_preserves_search_name_template_and_sources() {
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = directory.path().to_owned();
        std::fs::write(directory.path().join("Albums"), b"not a directory").unwrap();
        let sources = vec![directory.path().join("Draft.myimage")];
        app.library_action(&ctx, LibraryAction::MoveToAlbum(sources.clone()));
        click(&mut app, &ctx, "Search albums");
        frame(&mut app, &ctx, vec![egui::Event::Text("Project A".into())]);
        click(&mut app, &ctx, "New album");
        click(&mut app, &ctx, "Comparison");
        click(&mut app, &ctx, "Create album");
        let WorkEvent::Album(event) = app.work_rx.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("Expected the album creation worker");
        };
        app.album_event(&ctx, event);
        let Some(FileDialog::NewMoveAlbum(draft)) = &app.file_dialog else {
            panic!("Expected the creation form to stay open");
        };
        assert!(draft.error.is_some() && !app.busy);
        assert_eq!(draft.name, "Project A");
        assert_eq!(draft.layout, crate::album::Layout::Comparison);
        assert_eq!(draft.paths, sources);
        click(&mut app, &ctx, "Back");
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToAlbum { paths, .. }) if paths == &sources)
        );
    }

    #[test]
    fn move_to_album_uses_the_selected_card_only_after_confirmation() {
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.settings.output_dir = directory.path().to_path_buf();
        let create = |title| {
            crate::album::create(directory.path(), title, crate::album::Layout::Walkthrough)
                .unwrap()
                .0
        };
        let first = create("Design notes");
        let second = create("Review");
        app.settings.recent_files = vec![first.clone(), second.clone()];
        let files = vec![
            directory.path().join("missing-a.myimage"),
            directory.path().join("missing-b.myimage"),
        ];
        app.library_action(&ctx, LibraryAction::MoveToAlbum(files.clone()));
        click(&mut app, &ctx, "Review move");
        assert!(!app.busy);
        click(&mut app, &ctx, "Design notes");
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToAlbum { picker, .. }) if !picker.reviewing && picker.destination.as_ref() == Some(&first))
        );
        click(&mut app, &ctx, "Search albums");
        frame(&mut app, &ctx, vec![egui::Event::Text("reviEW".into())]);
        let filtered = frame(&mut app, &ctx, vec![]);
        assert!(
            filtered
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Review"))
        );
        assert!(!filtered.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Design notes")
        ));
        click(&mut app, &ctx, "Review move");
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToAlbum { picker, .. }) if !picker.reviewing)
        );
        click(&mut app, &ctx, "Review");
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToAlbum { picker, .. }) if !picker.reviewing && picker.destination.as_ref() == Some(&second))
        );
        assert!(!app.busy);
        click(&mut app, &ctx, "Review move");
        assert!(!app.busy);
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToAlbum { picker, .. }) if picker.reviewing && picker.destination.as_ref() == Some(&second))
        );
        click(&mut app, &ctx, "Back");
        let back = frame(&mut app, &ctx, vec![]);
        assert!(
            back.shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "reviEW"))
        );
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToAlbum { picker, .. }) if !picker.reviewing && picker.destination.as_ref() == Some(&second))
        );
        // Separate this double-click from the preceding Back button click.
        for _ in 0..40 {
            frame(&mut app, &ctx, vec![]);
        }
        click(&mut app, &ctx, "Review");
        click(&mut app, &ctx, "Review");
        assert!(
            matches!(&app.file_dialog, Some(FileDialog::MoveToAlbum{picker,..}) if picker.reviewing)
        );
        assert!(!app.busy);
        click(&mut app, &ctx, "Cancel");
        assert!(app.file_dialog.is_none());
        assert!(!app.busy);
        app.library_action(&ctx, LibraryAction::MoveToAlbum(files));
        click(&mut app, &ctx, "Review");
        click(&mut app, &ctx, "Review move");
        click(&mut app, &ctx, "Move 2 images");
        assert!(app.file_dialog.is_none());
        assert!(app.busy);
        let WorkEvent::Album(super::super::album_workspace::Event::Moved(path, _)) =
            app.work_rx.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("Expected the album move worker");
        };
        assert_eq!(path, second);
    }

    #[test]
    fn settings_tabs_keep_independent_choices_without_showing_hidden_controls() {
        use crate::app::app_menu::SettingsTab;
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.appearance_open = true;
        let visible = |app: &mut MyImageApp, label: &str| {
            frame(app, &ctx, vec![])
                .shapes
                .into_iter()
                .any(|s| matches!(s.shape, egui::Shape::Text(t) if t.galley.job.text == label))
        };
        click(&mut app, &ctx, "Tools");
        assert_eq!(app.settings_tab, SettingsTab::Tools);
        assert!(!visible(&mut app, "Interface size"));
        click(&mut app, &ctx, "Calico");
        click(&mut app, &ctx, "Precision Outline");
        click(&mut app, &ctx, "Capture");
        assert_eq!(app.settings_tab, SettingsTab::Capture);
        assert!(!visible(&mut app, "Tool icons"));
        click(&mut app, &ctx, "Aurora");
        click(&mut app, &ctx, "Library");
        assert_eq!(app.settings_tab, SettingsTab::Library);
        assert!(!visible(&mut app, "Capture Now"));
        click(&mut app, &ctx, "Date Timeline");
        click(&mut app, &ctx, "Workspace");
        assert_eq!(app.settings_tab, SettingsTab::Workspace);
        assert!(!visible(&mut app, "Library view"));
        assert!(!app.settings.editor_inspector.hide_info_icons);
        click(&mut app, &ctx, "Show panel info icons");
        assert!(app.settings.editor_inspector.hide_info_icons);
        click(&mut app, &ctx, "Done");
        assert!(!app.appearance_open);
        app.appearance_open = true;
        click(&mut app, &ctx, "Show panel info icons");
        assert!(!app.settings.editor_inspector.hide_info_icons);
        click(&mut app, &ctx, "Done");
        assert_eq!(
            app.settings.library.layout,
            crate::library::LibraryLayout::DateTimeline
        );
        assert_eq!(
            app.settings.capture_theme,
            crate::capture_panel::CaptureTheme::Aurora
        );
        assert_eq!(
            app.settings.pointer_style,
            crate::pointer_style::PointerStyle::Calico
        );
        assert_eq!(
            app.settings.icon_style,
            crate::icon_style::IconStyle::PrecisionOutline
        );
    }

    #[test]
    fn library_tools_support_cancel_without_file_changes() {
        use crate::library_panel::Organizer;
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.view = View::Library;
        app.guide_open = false;
        app.library.organizer = Some(Organizer::Smart);
        click(&mut app, &ctx, "New smart album");
        assert!(matches!(app.library.organizer, Some(Organizer::Edit(_))));
        click(&mut app, &ctx, "Cancel");
        assert!(matches!(app.library.organizer, Some(Organizer::Smart)));
        click(&mut app, &ctx, "Close");
        for page in [Organizer::Storage, Organizer::Deleted] {
            assert!(app.library.organizer.is_none());
            app.library.organizer = Some(page);
            click(&mut app, &ctx, "Done");
        }
        assert!(app.library.organizer.is_none() && app.file_dialog.is_none() && !app.busy);
        assert!(app.settings.library.smart_albums.is_empty());
    }

    #[test]
    fn trash_checkbox_commits_only_on_confirm_and_settings_can_restore_the_prompt() {
        let dir = tempfile::tempdir().unwrap();
        // Missing paths exercise the worker without moving any real files to Trash.
        let missing = dir.path().join("already-removed.myimage");
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        let saved_confirmation = app.settings.confirm_trash;
        app.settings.confirm_trash = false;
        app.library_action(&ctx, LibraryAction::ReviewTrash(missing.clone()));
        assert!(
            matches!(app.file_dialog.take(),Some(FileDialog::Trash{paths,skip_confirmation:false}) if paths == [missing.clone()])
        );
        app.settings.confirm_trash = saved_confirmation;
        app.library_action(&ctx, LibraryAction::Trash(vec![missing.clone()]));
        click(&mut app, &ctx, "Don’t ask again");
        assert!(app.settings.confirm_trash);
        click(&mut app, &ctx, "Cancel");
        assert!(app.settings.confirm_trash);
        assert!(app.file_dialog.is_none());
        assert!(!app.busy);

        app.library_action(&ctx, LibraryAction::Trash(vec![missing.clone()]));
        click(&mut app, &ctx, "Don’t ask again");
        click(&mut app, &ctx, "Move to Trash");
        assert!(!app.settings.confirm_trash);
        assert!(app.file_dialog.is_none());
        let WorkEvent::Files(result) = app.work_rx.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("Expected completed file operation");
        };
        assert_eq!(result.missing.as_slice(), std::slice::from_ref(&missing));
        app.file_operation_finished(&ctx, result);

        app.library_action(&ctx, LibraryAction::Trash(vec![missing.clone()]));
        assert!(app.file_dialog.is_none());
        let WorkEvent::Files(result) = app.work_rx.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("Expected operation without confirmation");
        };
        app.file_operation_finished(&ctx, result);
        app.appearance_open = true;
        click(&mut app, &ctx, "Library");
        click(&mut app, &ctx, "Ask before moving files to Trash");
        assert!(app.settings.confirm_trash);
        app.appearance_open = false;
        app.library_action(&ctx, LibraryAction::Trash(vec![missing]));
        assert!(matches!(app.file_dialog, Some(FileDialog::Trash { .. })));
    }
}
