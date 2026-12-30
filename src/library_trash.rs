//! Undo refers to an exact file by its read handle. No access to the user's
//! Trash folder or app-managed backup is required. Dropping the receipt or
//! exiting the app closes the handles without touching the native Trash.
use super::Outcome;
#[cfg(target_os = "macos")]
use std::os::macos::fs::FileTimesExt;
#[cfg(target_os = "windows")]
use std::os::windows::fs::FileTimesExt;
use std::{
    fs::{self, File, FileTimes},
    io::{self, Seek},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Default)]
pub(crate) struct TrashUndo(Vec<HeldFile>);

impl TrashUndo {
    pub(super) fn push(&mut self, file: HeldFile) {
        self.0.push(file);
    }

    pub(crate) fn files(&self) -> impl Iterator<Item = (&Path, u64)> {
        self.0.iter().map(|item| (item.path.as_path(), item.bytes))
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// Run on the file worker. Only failed entries remain eligible for retry.
    pub(crate) fn restore(self) -> Outcome {
        let mut result = Outcome::default();
        for mut item in self.0 {
            match item.restore() {
                Ok(()) => result.created.push(item.path),
                Err(error) => {
                    let reason = if error.kind() == io::ErrorKind::AlreadyExists {
                        "The name is already in use. Move the other file aside and retry.".into()
                    } else {
                        error.to_string()
                    };
                    result
                        .errors
                        .push(format!("Cannot restore {}. {reason}", item.path.display()));
                    result.undo_trash.get_or_insert_default().push(item);
                }
            }
        }
        result
    }
}

pub(super) struct HeldFile {
    path: PathBuf,
    folder: PathBuf,
    source: File,
    bytes: u64,
    modified: SystemTime,
}

impl HeldFile {
    pub(super) fn open(path: &Path) -> io::Result<Self> {
        let mut options = File::options();
        options.read(true);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Storage::FileSystem::{
                FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
            };
            options.share_mode((FILE_SHARE_DELETE | FILE_SHARE_READ | FILE_SHARE_WRITE).0);
        }
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let source = options.open(path)?;
        #[cfg(target_os = "macos")]
        {
            use std::os::fd::AsRawFd;
            // open() uses the lowest available descriptor. Reserve headroom
            // for Finder and the rest of Bediz during very large deletions.
            // SAFETY: sysconf reads a process limit and takes no pointers.
            let limit = unsafe { libc::sysconf(libc::_SC_OPEN_MAX) };
            if limit > 0 && i64::from(source.as_raw_fd()) + 32 >= limit {
                return Err(io::Error::other("Too many files open for Undo."));
            }
        }
        let metadata = source.metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::other("Only regular files can be restored."));
        }
        Ok(Self {
            path: path.to_owned(),
            folder: fs::canonicalize(path.parent().unwrap())?,
            source,
            bytes: metadata.len(),
            modified: metadata.modified()?,
        })
    }

    fn check_source(&self) -> io::Result<()> {
        let current = self.source.metadata()?;
        if current.len() != self.bytes || current.modified()? != self.modified {
            return Err(io::Error::other("The file has changed since deletion."));
        }
        Ok(())
    }

    fn restore(&mut self) -> io::Result<()> {
        // Never recreate a disconnected volume or follow a redirected folder.
        if fs::canonicalize(self.path.parent().unwrap())? != self.folder {
            return Err(io::Error::other("The original folder has changed."));
        }
        if self.path.symlink_metadata().is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.check_source()?;
        #[cfg(target_os = "macos")]
        if self.try_clone()? {
            return Ok(());
        }
        self.stream_copy()
    }

    #[cfg(target_os = "macos")]
    fn try_clone(&self) -> io::Result<bool> {
        use std::{ffi::CString, os::fd::AsRawFd, os::unix::ffi::OsStrExt};
        let destination = CString::new(self.path.as_os_str().as_bytes())?;
        // SAFETY: the descriptor and NUL-terminated pathname live through
        // the call. fclonefileat creates a new APFS clone exclusively.
        let status = unsafe {
            libc::fclonefileat(
                self.source.as_raw_fd(),
                libc::AT_FDCWD,
                destination.as_ptr(),
                0,
            )
        };
        if status == 0 {
            return Ok(true);
        }
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::AlreadyExists {
            return Err(error);
        }
        Ok(false)
    }

    fn stream_copy(&mut self) -> io::Result<()> {
        let mut staged = tempfile::NamedTempFile::new_in(&self.folder)?;
        self.source.rewind()?;
        if io::copy(&mut self.source, staged.as_file_mut())? != self.bytes {
            return Err(io::Error::other("Could not read the entire file."));
        }
        self.check_source()?;
        let file = staged.as_file();
        let metadata = self.source.metadata()?;
        let mut times = FileTimes::new().set_modified(self.modified);
        if let Ok(created) = metadata.created() {
            times = times.set_created(created);
        }
        file.set_times(times)?;
        #[cfg(unix)]
        file.set_permissions(metadata.permissions())?;
        file.sync_all()?;
        staged.persist_noclobber(&self.path).map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Operation, run_with, trash_for_test};
    use super::*;

    #[test]
    fn restore_returns_only_successful_unique_deletions_including_companions() {
        let folder = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let paths: Vec<_> = ["a.myimage", "a.png", "b.bedizalbum", "c.mp4", "d.mov"]
            .map(|name| {
                let path = folder.path().join(name);
                fs::write(&path, name).unwrap();
                path
            })
            .into();
        let mut selected = paths.clone();
        let missing = folder.path().join("missing.mp4");
        selected.extend([paths[0].clone(), missing.clone()]);
        let result = trash_for_test(selected, bin.path());
        assert_eq!(result.missing, [missing]);
        assert_eq!(result.removed, paths);
        assert!(result.errors.is_empty());
        let receipt = result.undo_trash.unwrap();
        assert_eq!(receipt.len(), paths.len());
        assert!(paths.iter().all(|p| !p.exists()));
        let restored = receipt.restore();
        assert!(restored.errors.is_empty(), "{:?}", restored.errors);
        assert_eq!(restored.created, paths);
        assert!(restored.undo_trash.is_none());
        for path in paths {
            let name = path.file_name().unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), name.to_str().unwrap());
            assert!(bin.path().join(name).is_file());
        }
    }

    #[test]
    fn replacement_survives_and_only_blocked_entries_are_retried() {
        let folder = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let first = folder.path().join("first.myimage");
        let second = folder.path().join("second.myimage");
        fs::write(&first, b"original").unwrap();
        fs::write(&second, b"other").unwrap();
        let result = trash_for_test(vec![first.clone(), second.clone()], bin.path());
        fs::write(&first, b"replacement").unwrap();
        let restored = result.undo_trash.unwrap().restore();
        assert_eq!(restored.created, [second]);
        assert_eq!(restored.errors.len(), 1);
        assert_eq!(fs::read(&first).unwrap(), b"replacement");
        let retry = restored.undo_trash.unwrap();
        assert_eq!(retry.len(), 1);
        fs::rename(&first, folder.path().join("renamed.myimage")).unwrap();
        assert_eq!(retry.restore().created, std::slice::from_ref(&first));
        assert_eq!(fs::read(first).unwrap(), b"original");
    }

    #[test]
    fn failed_trash_and_expired_receipts_never_move_files_again() {
        let folder = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let image = folder.path().join("image.myimage");
        fs::write(&image, b"image").unwrap();
        let failed = run_with(Operation::Trash(vec![image.clone()]), true, |_| {
            Err("Trash unavailable".into())
        });
        assert!(failed.undo_trash.is_none());
        assert_eq!(failed.errors.len(), 1);
        drop(trash_for_test(vec![image.clone()], bin.path()));
        assert!(!image.exists());
        assert_eq!(
            fs::read(bin.path().join("image.myimage")).unwrap(),
            b"image"
        );
    }

    #[test]
    fn changed_trashed_file_is_never_published_as_the_original() {
        let folder = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let image = folder.path().join("image.myimage");
        fs::write(&image, b"image").unwrap();
        let deleted = trash_for_test(vec![image.clone()], bin.path());
        fs::write(bin.path().join("image.myimage"), b"changed").unwrap();
        let restored = deleted.undo_trash.unwrap().restore();
        assert!(restored.created.is_empty());
        assert_eq!(restored.errors.len(), 1);
        assert!(!image.exists());
    }

    #[test]
    fn stream_copy_is_exclusive_and_rewinds_after_a_collision() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("movie.mp4");
        let bytes = vec![19; 256 * 1024];
        fs::write(&path, &bytes).unwrap();
        let mut held = HeldFile::open(&path).unwrap();
        fs::rename(&path, dir.path().join("moved.mp4")).unwrap();
        fs::write(&path, b"new").unwrap();
        assert_eq!(
            held.stream_copy().unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&path).unwrap(), b"new");
        fs::rename(&path, dir.path().join("new.mp4")).unwrap();
        held.stream_copy().unwrap();
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(path.metadata().unwrap().modified().unwrap(), held.modified);
    }
}
