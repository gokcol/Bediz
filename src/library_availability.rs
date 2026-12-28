//! Background checks keep stale thumbnails and externally deleted files out of
//! Recents without adding filesystem I/O to every interactive frame.
use super::*;
use std::time::{Duration, Instant};
const CHECK_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
pub(super) enum WatchSet {
    Recents,
    Albums,
    Previews,
}
pub(super) type Snapshots = [Vec<PathBuf>; 3];

// Keep at most one snapshot of each active set. Only the worker runs
// periodically; a timer never needs to draw the editor to check file metadata.
#[derive(Default)]
pub(super) struct Watched {
    version: u64,
    sets: Snapshots,
    due: Option<Instant>,
}

impl Watched {
    pub(super) fn next(&mut self, requests: &Receiver<Request>) -> Option<Request> {
        match self.due {
            None => requests.recv().ok(),
            Some(due) => match requests.recv_timeout(due.saturating_duration_since(Instant::now()))
            {
                Ok(request) => Some(request),
                Err(mpsc::RecvTimeoutError::Disconnected) => None,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.due = None;
                    Some(Request::Recheck(self.version))
                }
            },
        }
    }

    pub(super) fn replace(
        &mut self,
        version: u64,
        group: WatchSet,
        paths: Vec<PathBuf>,
    ) -> Vec<PathBuf> {
        if self.version != version {
            self.sets = Default::default();
            self.version = version;
            self.due = None;
        }
        let set = &mut self.sets[group as usize];
        let old = std::mem::replace(set, paths);
        let known: HashSet<_> = old.iter().collect();
        let missing = set
            .iter()
            .filter(|p| !known.contains(p) && crate::library_files::is_missing(p))
            .cloned()
            .collect::<Vec<_>>();
        self.reschedule(&missing);
        missing
    }

    pub(super) fn check(&mut self) -> Vec<PathBuf> {
        let missing = self
            .sets
            .iter()
            .flatten()
            .collect::<HashSet<_>>()
            .into_iter()
            .filter(|p| crate::library_files::is_missing(p))
            .cloned()
            .collect::<Vec<_>>();
        self.due = None;
        self.reschedule(&missing);
        missing
    }

    fn reschedule(&mut self, missing: &[PathBuf]) {
        if !missing.is_empty() {
            for set in &mut self.sets {
                set.retain(|p| !missing.contains(p));
            }
        }
        if self.sets.iter().all(Vec::is_empty) {
            self.due = None;
        } else {
            self.due
                .get_or_insert_with(|| Instant::now() + CHECK_INTERVAL);
        }
    }
}

impl Reply {
    // Called only by the library worker. Check each missing album folder once
    // per batch. A network lookup must never block repainting the editor.
    pub(super) fn missing(version: u64, paths: Vec<PathBuf>) -> Self {
        let mut folders = HashMap::new();
        let offline = paths
            .iter()
            .filter(|path| crate::album::is_album(path))
            .filter(|path| {
                path.parent().is_some_and(|folder| {
                    !*folders.entry(folder).or_insert_with(|| folder.is_dir())
                })
            })
            .cloned()
            .collect();
        Self::Missing(version, paths, offline)
    }
}

impl LibraryPanel {
    pub(super) fn record_missing(&mut self, mut paths: Vec<PathBuf>, offline: Vec<PathBuf>) {
        // Pending thumbnail and watch requests can report the same removal.
        paths.retain(|path| !self.offline_albums.contains(path));
        self.offline_albums.extend(offline);
        for path in &paths {
            self.album_titles.remove(path);
        }
        self.note_missing(&paths);
    }

    pub(crate) fn album_offline(&self, path: &Path) -> bool {
        self.offline_albums.contains(path)
    }

    #[cfg(test)]
    pub(crate) fn report_missing_album(&mut self, path: &Path) {
        let Reply::Missing(_, paths, offline) = Reply::missing(0, vec![path.to_owned()]) else {
            unreachable!()
        };
        self.record_missing(paths, offline);
    }

    pub(super) fn check_paths(&mut self, ctx: &egui::Context, paths: &[PathBuf]) {
        self.schedule_check(ctx, WatchSet::Albums, paths);
    }
    pub(super) fn check_cached_paths(&mut self, ctx: &egui::Context) {
        if self
            .previews
            .keys()
            .eq(self.checked_paths[WatchSet::Previews as usize].iter())
        {
            return;
        }
        let paths = self.previews.keys().cloned().collect::<Vec<_>>();
        self.schedule_check(ctx, WatchSet::Previews, &paths);
    }
    pub(super) fn schedule_check(
        &mut self,
        ctx: &egui::Context,
        group: WatchSet,
        paths: &[PathBuf],
    ) {
        let Some(worker) = &self.worker else {
            return;
        };
        let previous = &mut self.checked_paths[group as usize];
        if previous == paths {
            return;
        }
        let request = Request::CheckPaths(
            self.generation.load(Ordering::Relaxed),
            group,
            paths.to_vec(),
        );
        match worker.requests.try_send(request) {
            Ok(()) => paths.clone_into(previous),
            Err(mpsc::TrySendError::Full(_)) => {
                ctx.request_repaint_after(Duration::from_millis(100))
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {}
        }
    }

    pub(super) fn note_missing(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        self.forget_paths(paths);
        self.entries.retain(|e| !paths.contains(&e.path));
        for path in paths {
            self.pending.remove(path);
            self.outdated_previews.remove(path);
            if let Some(preview) = self.previews.remove(path) {
                self.preview_bytes -= preview.bytes;
            }
            self.missing_paths.insert(path.clone());
        }
    }

    pub fn take_missing_paths(&mut self) -> Vec<PathBuf> {
        self.missing_paths.drain().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unplugged_album_is_reported_once_until_refresh() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("External").join("Notes.bedizalbum");
        let mut panel = LibraryPanel::default();
        panel.report_missing_album(&path);
        assert_eq!(panel.take_missing_paths(), vec![path.clone()]);
        for _ in 0..3 {
            assert!(panel.album_entries(std::iter::once(&path)).is_empty());
            panel.report_missing_album(&path);
            assert!(panel.take_missing_paths().is_empty());
        }
        std::fs::create_dir(path.parent().unwrap()).unwrap();
        panel.refresh();
        assert_eq!(panel.album_entries(std::iter::once(&path)).len(), 1);
        panel.report_missing_album(&path);
        assert!(!panel.album_offline(&path));
        assert_eq!(panel.take_missing_paths(), vec![path]);
    }
    #[test]
    fn unchanged_files_stay_quiet_and_later_removal_wakes_the_ui() {
        let worker = Worker::start(
            egui::Context::default(),
            Arc::new(AtomicU64::new(0)),
            Default::default(),
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("watched.png");
        std::fs::write(&file, b"test").unwrap();
        worker
            .requests
            .send(Request::CheckPaths(
                0,
                WatchSet::Recents,
                vec![file.clone()],
            ))
            .unwrap();
        worker
            .requests
            .send(Request::CheckPaths(
                0,
                WatchSet::Previews,
                vec![file.clone()],
            ))
            .unwrap();
        // FIFO barrier: unchanged files must not send a reply.
        worker
            .requests
            .send(Request::AlbumTitles(0, vec![]))
            .unwrap();
        assert!(matches!(
            worker.replies.recv_timeout(Duration::from_secs(3)),
            Ok(Reply::AlbumTitles(0, _))
        ));
        std::fs::rename(&file, dir.path().join("moved.png")).unwrap();
        // No UI event or polling request drives this check.
        let reply = worker
            .replies
            .recv_timeout(CHECK_INTERVAL + Duration::from_secs(3));
        assert!(matches!(reply, Ok(Reply::Missing(0, paths, _)) if paths == [file]));
    }
    #[test]
    fn opening_a_scanned_recent_keeps_the_whole_strip_in_order_across_restart() {
        let paths: Vec<PathBuf> = [
            "first.myimage",
            "second.myimage",
            "third.myimage",
            "hidden.myimage",
            "missing.myimage",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        let mut p = LibraryPanel::default();
        p.entries = paths[..4]
            .iter()
            .map(|path| LibraryEntry {
                path: path.clone(),
                name: path.display().to_string(),
                date: chrono::Local::now().date_naive(),
                kind: EntryKind::Project,
                modified: None,
                created: None,
                bytes: 0,
            })
            .collect();
        p.preferences.hidden_recents.insert(paths[3].clone());
        p.missing_paths.insert(paths[4].clone());
        let mut settings = crate::storage::Settings {
            recent_files: vec![paths[0].clone(), paths[4].clone()],
            library: p.preferences.clone(),
            ..Default::default()
        };
        let visible = p.recent_paths(&settings.recent_files);
        assert_eq!(visible, paths[..3]);
        crate::storage::remember_opened_recent(&mut settings, paths[2].clone(), &visible);
        assert_eq!(p.recent_paths(&settings.recent_files), visible);
        crate::storage::remember_opened_recent(&mut settings, paths[1].clone(), &visible);
        assert_eq!(p.recent_paths(&settings.recent_files), visible);
        let round: crate::storage::Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(round.recent_files[..3], paths[..3]);
        crate::storage::remember_recent(&mut settings, paths[2].clone());
        assert_eq!(
            p.recent_paths(&settings.recent_files),
            vec![paths[2].clone(), paths[0].clone(), paths[1].clone()]
        );
        let fresh = PathBuf::from("new.myimage");
        let visible = p.recent_paths(&settings.recent_files);
        crate::storage::remember_opened_recent(&mut settings, fresh.clone(), &visible);
        assert_eq!(p.recent_paths(&settings.recent_files)[0], fresh);
        let visible = p.recent_paths(&settings.recent_files);
        p.unhide_recent(&paths[3]);
        crate::storage::remember_opened_recent(&mut settings, paths[3].clone(), &visible);
        assert_eq!(p.recent_paths(&settings.recent_files)[0], paths[3]);
        assert!(!settings.library.hidden_recents.contains(&paths[3]));
    }

    #[test]
    fn externally_deleted_recents_drop_cached_thumbnails_and_both_selections() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("removed.png");
        let present = dir.path().join("retained.png");
        std::fs::write(&missing, b"image").unwrap();
        std::fs::write(&present, b"image").unwrap();
        let mut p = LibraryPanel::default();
        let paths = vec![missing.clone(), present.clone()];
        p.entries = paths
            .iter()
            .map(|path| LibraryEntry {
                path: path.clone(),
                name: "image.png".into(),
                date: chrono::Local::now().date_naive(),
                kind: EntryKind::Image,
                modified: None,
                created: None,
                bytes: 5,
            })
            .collect();
        p.selection.paths.extend(paths.clone());
        p.recent_selection.paths.extend(paths.clone());
        p.preferences.favorites.insert(missing.clone());
        p.previews.insert(
            missing.clone(),
            CachedPreview {
                budget: Default::default(),
                preview: Preview::Failed("stale thumbnail".into()),
                bytes: 0,
                used: 0,
            },
        );
        std::fs::remove_file(&missing).unwrap();
        let ctx = egui::Context::default();
        p.worker =
            Some(Worker::start(ctx.clone(), p.generation.clone(), p.thumbnails.clone()).unwrap());
        p.check_paths(&ctx, &paths);
        let reply = p
            .worker
            .as_ref()
            .unwrap()
            .replies
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        let Reply::Missing(_, absent, _) = reply else {
            panic!("Expected availability result")
        };
        assert_eq!(absent, vec![missing.clone()]);
        p.note_missing(&absent);
        assert_eq!(p.entries.len(), 1);
        assert_eq!(p.selection.list(), vec![present.clone()]);
        assert_eq!(p.recent_selection.list(), vec![present.clone()]);
        assert!(!p.previews.contains_key(&missing));
        assert!(!p.preferences.favorites.contains(&missing));
        assert_eq!(p.take_missing_paths(), vec![missing]);
        assert!(p.take_missing_paths().is_empty());
        assert_eq!(std::fs::read(present).unwrap(), b"image");
    }
}
