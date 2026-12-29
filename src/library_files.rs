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
fn shell_path(path: &Path) -> windows::core::HSTRING {
    use std::os::windows::ffi::OsStrExt;
    // Recents may still contain YYYY/MM/DD from earlier builds. Adapt just
    // the separators for the Shell, preserving the original UTF-16 filename.
    let mut name: Vec<_> = path.as_os_str().encode_wide().collect();
    for unit in &mut name {
        if *unit == u16::from(b'/') {
            *unit = u16::from(b'\\');
        }
    }
    windows::core::HSTRING::from_wide(&name)
}

#[cfg(target_os = "windows")]
fn recycle_flags() -> windows::Win32::UI::Shell::FILEOPERATION_FLAGS {
    use windows::Win32::UI::Shell::*;
    // One file per operation. FOFX_EARLYFAILURE requires FOF_NOERRORUI.
    // Keep the system warning if a volume cannot recycle this file.
    FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING
}

#[cfg(target_os = "windows")]
fn trash(path: &Path) -> Result<(), String> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| format!("Cannot initialize Windows file operations: {e}"))?;
        let result = (|| {
            let op: IFileOperation =
                CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("Cannot start a Recycle Bin operation: {e}"))?;
            op.SetOperationFlags(recycle_flags())
                .map_err(|e| format!("Cannot set Recycle Bin options: {e}"))?;
            let item: IShellItem = SHCreateItemFromParsingName(&shell_path(path), None)
                .map_err(|e| format!("Windows cannot resolve this file path: {e}"))?;
            op.DeleteItem(&item, None)
                .map_err(|e| format!("Cannot queue the file for recycling: {e}"))?;
            op.PerformOperations()
                .map_err(|e| format!("Cannot move the file to the Recycle Bin: {e}"))?;
            if op
                .GetAnyOperationsAborted()
                .map_err(|e| format!("Cannot verify the Recycle Bin operation: {e}"))?
                .as_bool()
                || !is_missing(path)
            {
                return Err("The move to the Recycle Bin was canceled or incomplete.".to_owned());
            }
            Ok(())
        })();
        CoUninitialize();
        result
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
    #[cfg(target_os = "windows")]
    #[test]
    fn recycle_bin_uses_native_paths_and_valid_options() {
        use windows::Win32::UI::Shell::*;
        let mixed =
            Path::new(r"C:\Users\Çağrı Ö.\Pictures\MyImage\2026/10/30\135230-104490100.myimage");
        let native = r"C:\Users\Çağrı Ö.\Pictures\MyImage\2026\10\30\135230-104490100.myimage";
        assert_eq!(shell_path(mixed).to_os_string(), native);
        assert_eq!(shell_path(Path::new(native)).to_os_string(), native);
        let flags = recycle_flags();
        assert!(flags.contains(FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING | FOF_ALLOWUNDO));
        assert!(!flags.contains(FOFX_EARLYFAILURE) || flags.contains(FOF_NOERRORUI));
        assert!(!flags.contains(FOF_NOCONFIRMATION));
    }

    fn check_dated_capture_undo(recycle: impl FnOnce(Vec<PathBuf>) -> Outcome) {
        use chrono::TimeZone;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Çağrı Ö.").join("MyImage");
        let at = chrono::Local
            .with_ymd_and_hms(2026, 10, 30, 13, 52, 30)
            .unwrap();
        let image = std::sync::Arc::new(image::RgbaImage::new(4, 3));
        let fresh = crate::project_store::capture(image.clone(), &root, at).unwrap();
        let folder = root.join("2026").join("10").join("30");
        assert_eq!(fresh.parent().unwrap().as_os_str(), folder.as_os_str());
        // Simulate an old Recents entry which still has forward slashes.
        let previous = root.join("2026/10/30").join("previous.myimage");
        fs::copy(&fresh, &previous).unwrap();
        let neighbor = folder.join("previous.png");
        fs::write(&neighbor, b"export").unwrap();
        let result = recycle(vec![previous.clone(), fresh.clone()]);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert_eq!(result.removed.len(), 2);
        assert!(is_missing(&previous) && is_missing(&fresh));
        assert_eq!(fs::read(&neighbor).unwrap(), b"export");
        let restored = result.undo_trash.unwrap().restore();
        assert!(restored.errors.is_empty(), "{:?}", restored.errors);
        for path in [previous, fresh] {
            assert_eq!(crate::document::load_project(&path).unwrap().image, image);
        }
    }

    #[test]
    fn undo_restores_both_legacy_and_new_dated_captures() {
        let bin = tempfile::tempdir().unwrap();
        check_dated_capture_undo(|paths| trash_for_test(paths, bin.path()));
    }

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "moves two temporary test captures into the Windows Recycle Bin"]
    fn windows_recycle_bin_and_undo_dated_captures() {
        check_dated_capture_undo(|paths| run_with_undo(Operation::Trash(paths)));
    }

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
