//! Temporary Undo for interactive Trash operations. The file worker owns the
//! open handles while restoring. Keep the workspace and current edits intact.
use super::*;
use crate::library_files::{Outcome, TrashUndo};
use std::{collections::HashSet, time::Instant};

const UNDO_WINDOW: Duration = Duration::from_secs(20);

pub(super) struct Undo {
    receipt: TrashUndo,
    before: Box<Before>,
    expires: Instant,
}

struct Before {
    order: Vec<PathBuf>,
    favorites: HashSet<PathBuf>,
    hidden: HashSet<PathBuf>,
    destinations: Option<crate::album::CapturePreferences>,
}

pub(super) struct Restored {
    before: Box<Before>,
    result: Outcome,
}

impl Before {
    fn restore_order(&self, recent: &mut Vec<PathBuf>, restored: &HashSet<&PathBuf>) {
        // Insert beside surviving neighbors. A new capture or a later edit
        // keeps its place even if it happened during the Undo window.
        for (index, path) in self.order.iter().enumerate().rev() {
            if !restored.contains(path) || recent.contains(path) {
                continue;
            }
            let position = self.order[index + 1..]
                .iter()
                .find_map(|next| recent.iter().position(|p| p == next))
                .or_else(|| {
                    self.order[..index]
                        .iter()
                        .rev()
                        .find_map(|prev| recent.iter().position(|p| p == prev).map(|i| i + 1))
                })
                .unwrap_or(recent.len());
            recent.insert(position, path.clone());
        }
        recent.truncate(24);
    }
}

impl MyImageApp {
    pub(super) fn offer_trash_undo(
        &mut self,
        ctx: &egui::Context,
        receipt: TrashUndo,
        removed: &[PathBuf],
    ) {
        let prefs = &self.settings.library;
        let mut order = self.settings.recent_files.clone();
        for path in self.library.recent_order(&self.settings.recent_files) {
            if !order.contains(path) {
                order.push(path.clone());
            }
        }
        let before = Box::new(Before {
            order,
            favorites: removed
                .iter()
                .filter(|p| prefs.favorites.contains(*p))
                .cloned()
                .collect(),
            hidden: removed
                .iter()
                .filter(|p| prefs.hidden_recents.contains(*p))
                .cloned()
                .collect(),
            destinations: removed
                .iter()
                .any(|p| crate::album::is_album(p))
                .then(|| self.settings.album_capture.clone()),
        });
        self.undo_trash = Some(Undo {
            receipt,
            before,
            expires: Instant::now() + UNDO_WINDOW,
        });
        ctx.request_repaint_after(UNDO_WINDOW);
    }

    pub(super) fn expire_trash_undo(&mut self, ctx: &egui::Context) {
        if let Some(undo) = &self.undo_trash {
            let remaining = undo.expires.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.undo_trash = None;
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
    }

    fn can_restore_trash(&self) -> bool {
        !self.busy
            && !self.quit_after_work
            && self.workspace_unobscured()
            && !self.editor.has_modal()
            && !self.editing_video_frame()
    }

    pub(super) fn trash_status(&mut self, ui: &mut egui::Ui) {
        let Some(undo) = &self.undo_trash else { return };
        let count = undo.receipt.len();
        let seconds = undo
            .expires
            .saturating_duration_since(Instant::now())
            .as_secs_f32()
            .ceil() as u32;
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let enabled = self.can_restore_trash();
        if appearance::icon_button(ui, "Dismiss Undo", Icon::Close).clicked() {
            self.undo_trash = None;
            return;
        }
        if appearance::action_button(ui, "Undo delete", Icon::Back, enabled, true)
            .hover_hint("Restore to the original folder. The system Trash keeps its copy.")
            .clicked()
        {
            self.restore_trash(ui.ctx());
            return;
        }
        if ui.available_width() >= 40. {
            ui.small(format!("{seconds} s"));
        }
        if ui.available_width() >= 100. {
            let label = if count == 1 {
                "1 file moved to Trash".into()
            } else {
                format!("{count} files moved to Trash")
            };
            ui.add(egui::Label::new(egui::RichText::new(label).size(12.5)).truncate());
        }
    }

    pub(super) fn trash_shortcut(&mut self, ctx: &egui::Context) {
        if self.undo_trash.is_none()
            || !self.can_restore_trash()
            || egui::Popup::is_any_open(ctx)
            || ctx
                .memory(|m| m.focused())
                .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
            || ctx.input(|i| !i.focused || i.pointer.any_down())
        {
            return;
        }
        if self.browser_undo_has_priority(ctx) && Self::take_browser_undo(ctx) {
            self.restore_trash(ctx);
        }
    }

    // Let the editor and video timeline keep their own Undo commands.
    pub(super) fn browser_undo_has_priority(&self, ctx: &egui::Context) -> bool {
        match self.view {
            View::Home | View::Library | View::Albums | View::Album | View::Viewer => true,
            View::Editor => {
                self.library.recents_have_focus(ctx)
                    || self.document.as_ref().is_none_or(|doc| {
                        !self.history.can_undo() && self.editor.can_browse_recents(ctx, doc)
                    })
            }
            View::Video => self.library.recents_have_focus(ctx),
            _ => false,
        }
    }

    fn restore_trash(&mut self, ctx: &egui::Context) {
        if !self.can_restore_trash() {
            return;
        }
        self.expire_trash_undo(ctx);
        let Some(Undo {
            receipt, before, ..
        }) = self.undo_trash.take()
        else {
            return;
        };
        self.busy = true;
        self.error = None;
        self.status = "Restoring files…".into();
        let tx = self.work_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = receipt.restore();
            let _ = tx.send(WorkEvent::TrashRestored(Box::new(Restored {
                before,
                result,
            })));
            crate::runtime::wake_root(&ctx);
        });
    }

    pub(super) fn trash_restored(&mut self, restored: Restored) {
        self.busy = false;
        let Restored { before, result } = restored;
        if !result.created.is_empty() {
            before.restore_order(
                &mut self.settings.recent_files,
                &result.created.iter().collect(),
            );
            for path in &result.created {
                self.library.restore_trash_preferences(
                    path,
                    before.favorites.contains(path),
                    before.hidden.contains(path),
                );
                self.library.file_saved(path);
                if let Some(saved) = &before.destinations {
                    self.settings.album_capture.restore_destination(saved, path);
                }
            }
            if let Some(prefs) = self.library.take_preferences_change() {
                self.settings.library = prefs;
            }
            self.persist_settings();
        }
        if let Some(receipt) = result.undo_trash {
            self.undo_trash = Some(Undo {
                receipt,
                before,
                expires: Instant::now() + UNDO_WINDOW,
            });
        }
        self.status = match result.created.len() {
            0 => "Could not restore files".into(),
            1 => "Restored 1 file".into(),
            count => format!("Restored {count} files"),
        };
        if !result.errors.is_empty() {
            self.error = Some(result.errors.join("\n"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn browser(ctx: &egui::Context, dir: &std::path::Path) -> MyImageApp {
        let mut app = MyImageApp::with_context(ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.guide_open = false;
        app.view = View::Library;
        app.settings.output_dir = dir.to_owned();
        app
    }

    fn complete_restore(app: &mut MyImageApp) {
        assert!(app.busy);
        let WorkEvent::TrashRestored(event) =
            app.work_rx.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("missing restore event")
        };
        app.trash_restored(*event);
        assert!(!app.busy);
    }

    #[test]
    fn browser_undo_restores_batch_in_order_and_keeps_new_captures_and_destination() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let mut app = browser(&ctx, dir.path());
        let [photo, album, clip, new, other] = [
            "image.myimage",
            "a.bedizalbum",
            "movie.mp4",
            "new.myimage",
            "b.bedizalbum",
        ]
        .map(|name| dir.path().join(name));
        for path in [&photo, &album, &clip, &other] {
            fs::write(path, "original").unwrap();
        }
        app.settings.recent_files = vec![photo.clone(), album.clone(), clip.clone()];
        app.settings.library.favorites.insert(photo.clone());
        app.library = LibraryPanel::with_preferences(app.settings.library.clone());
        let prefs = &mut app.settings.album_capture;
        assert!(prefs.set_ready(&album, "A", true) && prefs.choose(Some(&album)));
        app.file_operation_finished(
            &ctx,
            crate::library_files::trash_for_test(vec![photo.clone(), album.clone()], bin.path()),
        );
        assert_eq!(app.settings.recent_files, std::slice::from_ref(&clip));
        assert!(!app.settings.library.favorites.contains(&photo));
        assert!(!photo.exists() && !album.exists());
        assert_eq!(app.settings.album_capture.ready(&album), None);
        fs::write(&new, "new").unwrap();
        app.settings.recent_files.insert(0, new.clone());
        let prefs = &mut app.settings.album_capture;
        assert!(prefs.set_ready(&other, "B", true) && prefs.choose(Some(&other)));
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Z,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::CTRL,
                }],
                ..Default::default()
            },
            |ctx| app.trash_shortcut(ctx),
        );
        complete_restore(&mut app);
        assert!(app.undo_trash.is_none() && app.error.is_none());
        assert_eq!(fs::read_to_string(&photo).unwrap(), "original");
        assert_eq!(fs::read_to_string(&album).unwrap(), "original");
        assert!(app.settings.library.favorites.contains(&photo));
        assert_eq!(app.settings.album_capture.ready(&album), Some(true));
        assert_eq!(
            app.settings.album_capture.selected(),
            Some((other.as_path(), "B"))
        );
        assert_eq!(app.settings.recent_files, [new, photo, album, clip]);
    }

    #[test]
    fn name_collision_allows_retry_without_overwriting_and_expiry_closes_undo() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let mut app = browser(&ctx, dir.path());
        let path = dir.path().join("project.myimage");
        fs::write(&path, "original").unwrap();
        app.settings.recent_files.push(path.clone());
        app.file_operation_finished(
            &ctx,
            crate::library_files::trash_for_test(vec![path.clone()], bin.path()),
        );
        fs::write(&path, "new file").unwrap();
        app.restore_trash(&ctx);
        complete_restore(&mut app);
        assert_eq!(fs::read_to_string(&path).unwrap(), "new file");
        assert!(app.undo_trash.is_some() && app.error.is_some());
        fs::rename(&path, dir.path().join("moved.myimage")).unwrap();
        app.restore_trash(&ctx);
        complete_restore(&mut app);
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
        assert!(app.undo_trash.is_none() && app.error.is_none());
        let second = tempfile::tempdir().unwrap();
        app.file_operation_finished(
            &ctx,
            crate::library_files::trash_for_test(vec![path.clone()], second.path()),
        );
        app.undo_trash.as_mut().unwrap().expires = Instant::now();
        app.restore_trash(&ctx);
        assert!(app.undo_trash.is_none() && !app.busy && !path.exists());
    }
}
