//! File operations never delete permanently or modify neighboring exports/projects.
use std::{
    fs, io,
    path::{Path, PathBuf},
};
#[path = "library_trash.rs"]
mod trash_undo;
pub(crate) use trash_undo::TrashUndo;
#[derive(Clone)]
pub enum Operation {
    Trash(Vec<PathBuf>),
    Duplicate(Vec<PathBuf>),
    Rename(PathBuf, String),
}
impl Operation {
    pub fn paths(&self) -> Vec<PathBuf> {
        match self {
            Self::Trash(p) | Self::Duplicate(p) => p.clone(),
            Self::Rename(p, _) => vec![p.clone()],
        }
    }
}
#[derive(Default)]
pub struct Outcome {
    pub removed: Vec<PathBuf>,
    pub missing: Vec<PathBuf>,
    pub renamed: Vec<(PathBuf, PathBuf)>,
    pub created: Vec<PathBuf>,
    pub errors: Vec<String>,
    pub(crate) undo_trash: Option<TrashUndo>,
}
pub fn is_missing(path: &Path) -> bool {
    // Permission errors and unreadable/corrupt files must remain visible.
    matches!(fs::metadata(path), Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory))
}
/// Missing because the file itself was removed. When its folder is missing
/// too, the volume may only be unmounted for a moment (external or network
/// drive), so settings that should survive a remount must not be dropped.
pub fn removed_in_place(path: &Path) -> bool {
    is_missing(path) && path.parent().is_some_and(Path::is_dir)
}
fn regular_file(path: &Path) -> Result<(), String> {
    let m = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !path.is_absolute() || !m.file_type().is_file() {
        return Err("Only regular image/project files can be changed.".into());
    }
    Ok(())
}
pub fn rename_target(path: &Path, stem: &str) -> Result<PathBuf, String> {
    let stem = stem.trim();
    if stem.is_empty()
        || stem == "."
        || stem == ".."
        || stem.ends_with('.')
        || stem
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
    {
        return Err(
            "Enter a name without folder separators or special filename characters.".into(),
        );
    }
    let reserved = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL"].contains(&reserved.as_str())
        || (reserved.len() == 4
            && (reserved.starts_with("COM") || reserved.starts_with("LPT"))
            && matches!(reserved.as_bytes()[3], b'1'..=b'9'))
    {
        return Err("That name is reserved by Windows. Choose another name.".into());
    }
    let mut name = std::ffi::OsString::from(stem);
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    Ok(path.with_file_name(name))
}
fn copy_new(source: &Path, target: &Path) -> Result<(), io::Error> {
    let mut input = fs::File::open(source)?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    if let Err(e) = io::copy(&mut input, &mut output).and_then(|_| output.sync_all()) {
        drop(output);
        let _ = fs::remove_file(target);
        return Err(e);
    }
    Ok(())
}
fn duplicate(path: &Path) -> Result<PathBuf, String> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    for n in 1..=10000 {
        let name = if n == 1 {
            format!("{stem} copy")
        } else {
            format!("{stem} copy {n}")
        };
        let target = rename_target(path, &name)?;
        match copy_new(path, &target) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Too many copies with the same name.".into())
}
fn rename(path: &Path, name: &str) -> Result<PathBuf, String> {
    let target = rename_target(path, name)?;
    if target == path {
        return Ok(target);
    }
    // A hard link reserves the destination atomically, so rename never overwrites a file.
    fs::hard_link(path, &target)
        .map_err(|e| format!("Cannot rename (the name may already exist): {e}"))?;
    if let Err(e) = fs::remove_file(path) {
        let _ = fs::remove_file(&target);
        return Err(e.to_string());
    }
    Ok(target)
}
pub fn run(operation: Operation) -> Outcome {
    run_with(operation, false, trash)
}

/// Only interactive deletions should offer Undo. Migration and album moves
/// have separate recovery semantics and must not create another undo action.
pub fn run_with_undo(operation: Operation) -> Outcome {
    run_with(operation, true, trash)
}

#[cfg(test)]
pub(crate) fn trash_for_test(paths: Vec<PathBuf>, directory: &Path) -> Outcome {
    run_with(Operation::Trash(paths), true, |path| {
        let target = directory.join(path.file_name().unwrap());
        assert!(!target.exists());
        fs::rename(path, target).map_err(|e| e.to_string())
    })
}

fn run_with(
    operation: Operation,
    keep_undo: bool,
    move_to_trash: impl Fn(&Path) -> Result<(), String>,
) -> Outcome {
    let mut outcome = Outcome::default();
    for path in operation
        .paths()
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>()
    {
        if is_missing(&path) {
            outcome.missing.push(path);
            continue;
        }
        let result = regular_file(&path).and_then(|_| match &operation {
            Operation::Trash(_) => {
                let held = keep_undo.then(|| trash_undo::HeldFile::open(&path));
                move_to_trash(&path)?;
                if let Some(Ok(file)) = held {
                    outcome.undo_trash.get_or_insert_default().push(file);
                }
                outcome.removed.push(path.clone());
                Ok(())
            }
            Operation::Duplicate(_) => duplicate(&path).map(|p| outcome.created.push(p)),
            Operation::Rename(_, name) => {
                rename(&path, name).map(|p| outcome.renamed.push((path.clone(), p)))
            }
        });
        if let Err(e) = result {
            if is_missing(&path) {
                outcome.missing.push(path);
            } else {
                outcome.errors.push(format!("{}: {e}", path.display()));
            }
        }
    }
    if keep_undo {
        let unavailable =
            outcome.removed.len() - outcome.undo_trash.as_ref().map_or(0, TrashUndo::len);
        if unavailable > 0 {
            outcome.errors.push(format!(
                "Use the system Trash or Recycle Bin to restore {unavailable} file(s) unavailable for Undo."
            ));
        }
    }
    outcome
}
#[cfg(target_os = "macos")]
fn trash(path: &Path) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    objc2::rc::autoreleasepool(|_| {
        let path = path.to_str().ok_or("The filename is not valid Unicode.")?;
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, None)
            .map_err(|e| e.to_string())
    })
}
#[cfg(target_os = "windows")]
fn trash(path: &Path) -> Result<(), String> {
    use windows::{
        Win32::{System::Com::*, UI::Shell::*},
        core::HSTRING,
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        let result = (|| -> windows::core::Result<()> {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            op.SetOperationFlags(
                FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE | FOF_WANTNUKEWARNING,
            )?;
            let item: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
            op.DeleteItem(&item, None)?;
            op.PerformOperations()?;
            if op.GetAnyOperationsAborted()?.as_bool() || path.exists() {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x800704c7u32 as i32,
                )));
            }
            Ok(())
        })();
        CoUninitialize();
        result.map_err(|e| e.to_string())
    }
}
pub fn open_folder(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| format!("Cannot create {}: {e}", path.display()))?;
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("/usr/bin/open")
        .arg(path)
        .spawn();
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("explorer.exe").arg(path).spawn();
    result.map(|_| ()).map_err(|e| e.to_string())
}

pub fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .spawn();
    #[cfg(target_os = "windows")]
    let result = {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(path);
        std::process::Command::new("explorer.exe").arg(arg).spawn()
    };
    result.map(|_| ()).map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    #[test]
    fn a_deleted_file_is_removed_in_place_but_a_vanished_folder_is_not() {
        let root = tempfile::tempdir().unwrap();
        let volume = root.path().join("External");
        std::fs::create_dir(&volume).unwrap();
        let album = volume.join("Trip.bedizalbum");
        std::fs::write(&album, b"album").unwrap();
        assert!(!super::removed_in_place(&album));
        std::fs::remove_file(&album).unwrap();
        assert!(super::is_missing(&album) && super::removed_in_place(&album));
        // The whole folder goes away, as an unmounted drive does.
        std::fs::write(&album, b"album").unwrap();
        std::fs::remove_dir_all(&volume).unwrap();
        assert!(super::is_missing(&album) && !super::removed_in_place(&album));
    }

    #[test]
    fn missing_files_are_forgotten_without_trash_errors_or_neighbor_changes() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("deleted.png");
        let present = dir.path().join("keep.png");
        std::fs::write(&present, b"keep").unwrap();
        for op in [
            super::Operation::Trash(vec![missing.clone()]),
            super::Operation::Duplicate(vec![missing.clone()]),
            super::Operation::Rename(missing.clone(), "renamed".into()),
        ] {
            let result = super::run(op);
            assert_eq!(result.missing, vec![missing.clone()]);
            assert!(
                result.errors.is_empty()
                    && result.removed.is_empty()
                    && result.created.is_empty()
                    && result.renamed.is_empty()
            );
        }
        assert!(
            !super::is_missing(&present),
            "Unreadable image contents are not a missing file"
        );
        assert!(
            !super::is_missing(dir.path()),
            "An existing directory is not missing"
        );
        assert_eq!(std::fs::read(present).unwrap(), b"keep");
    }
    use super::*;
    #[test]
    fn duplicate_and_rename_preserve_bytes_extension_and_existing_files() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.myimage");
        fs::write(&p, b"editable project").unwrap();
        let a = run(Operation::Duplicate(vec![p.clone(), p.clone()]));
        assert!(a.errors.is_empty());
        assert_eq!(a.created.len(), 1);
        let b = run(Operation::Duplicate(vec![p.clone()]));
        assert_ne!(a.created, b.created);
        assert_eq!(fs::read(&a.created[0]).unwrap(), fs::read(&p).unwrap());
        let conflict = run(Operation::Rename(p.clone(), "a copy".into()));
        assert_eq!(conflict.errors.len(), 1);
        assert!(p.exists());
        let moved = run(Operation::Rename(p.clone(), "renamed".into()));
        assert!(moved.errors.is_empty());
        assert!(!p.exists());
        assert_eq!(moved.renamed[0].1.extension().unwrap(), "myimage");
    }
    #[test]
    fn invalid_names_and_non_files_cannot_mutate_other_paths() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("safe.png");
        fs::write(&p, b"image").unwrap();
        for name in [
            "",
            "..",
            "../escape",
            "C:\\escape",
            "nul",
            "CON.txt",
            "LPT1",
            "trailing.",
        ] {
            assert!(rename_target(&p, name).is_err(), "{name}");
        }
        assert!(
            !run(Operation::Duplicate(vec![d.path().to_owned()]))
                .errors
                .is_empty()
        );
        assert!(p.exists());
        #[cfg(unix)]
        {
            let link = d.path().join("link.png");
            std::os::unix::fs::symlink(&p, &link).unwrap();
            assert!(!run(Operation::Rename(link, "new".into())).errors.is_empty());
            assert!(p.exists());
        }
    }
}
