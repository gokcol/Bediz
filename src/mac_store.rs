//! The Mac App Store edition keeps private state in its own container.
//! Only the library explicitly selected in the system folder panel gets
//! persistent access. Text paths in projects and Recents grant no access.
use objc2::{rc::Retained, runtime::Bool};
use objc2_foundation::{
    NSData, NSHomeDirectory, NSURL, NSURLBookmarkCreationOptions as Create,
    NSURLBookmarkResolutionOptions as Resolve,
};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
};

pub fn support() -> PathBuf {
    PathBuf::from(NSHomeDirectory().to_string()).join("Library/Application Support/Bediz Store")
}

pub fn library() -> PathBuf {
    PathBuf::from(NSHomeDirectory().to_string()).join("Documents/Bediz")
}

pub fn open_privacy() -> bool {
    let Some(resources) = objc2_foundation::NSBundle::mainBundle().resourcePath() else {
        return false;
    };
    let file = PathBuf::from(resources.to_string()).join("BedizSupport.html");
    let Some(url) = NSURL::from_file_path(file) else {
        return false;
    };
    objc2_app_kit::NSWorkspace::sharedWorkspace().openURL(&url)
}

// Save panels grant access to a single file. As in Seyir, use a
// same-volume replacement directory when we cannot create sibling files.
use objc2_foundation::{NSFileManager, NSSearchPathDirectory, NSSearchPathDomainMask};
use std::{fs, io};
pub(crate) struct ReplacementDir(PathBuf);

impl Drop for ReplacementDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.0);
    }
}

pub(crate) fn staging_file(
    target: &Path,
    parent: &Path,
) -> io::Result<(Option<ReplacementDir>, tempfile::NamedTempFile)> {
    match tempfile::NamedTempFile::new_in(parent) {
        Ok(file) => return Ok((None, file)),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {}
        Err(e) => return Err(e),
    }
    let url = NSURL::from_file_path(target).ok_or_else(|| io::Error::other("Invalid save path"))?;
    let dir = NSFileManager::defaultManager()
        .URLForDirectory_inDomain_appropriateForURL_create_error(
            NSSearchPathDirectory::ItemReplacementDirectory,
            NSSearchPathDomainMask::UserDomainMask,
            Some(&url),
            true,
        )
        .map_err(|e| io::Error::other(e.to_string()))?;
    let dir = ReplacementDir(
        dir.to_file_path()
            .ok_or_else(|| io::Error::other("Invalid staging path"))?,
    );
    let file = tempfile::NamedTempFile::new_in(&dir.0)?;
    Ok((Some(dir), file))
}

struct Access(Retained<NSURL>);

impl Drop for Access {
    fn drop(&mut self) {
        // SAFETY: one stop per successful start on the same retained URL.
        unsafe { self.0.stopAccessingSecurityScopedResource() }
    }
}

thread_local! {
    // The UI thread owns this scope for the whole lifetime of the library,
    // including background thumbnail, recording and project saves.
    static ACTIVE: RefCell<Option<Access>> = const { RefCell::new(None) };
}

pub fn bookmark(folder: &Path) -> Result<Vec<u8>, String> {
    if folder == library() {
        return Ok(Vec::new());
    }
    let url = NSURL::from_directory_path(folder).ok_or("Invalid capture folder.")?;
    url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
        Create::WithSecurityScope,
        None,
        None,
    )
    .map(|bytes| bytes.to_vec())
    .map_err(|err| err.to_string())
}

pub fn restore(folder: &Path, bytes: &mut Vec<u8>) -> Result<(), String> {
    if folder == library() {
        bytes.clear();
        return Ok(());
    }
    let mut stale = Bool::NO;
    // SAFETY: stale stays writable while Foundation resolves this data. Never
    // mount a remote volume or silently follow a renamed library on launch.
    let url = unsafe {
        NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
            &NSData::with_bytes(bytes),
            Resolve::WithSecurityScope | Resolve::WithoutUI | Resolve::WithoutMounting,
            None,
            &mut stale,
        )
    }
    .map_err(|err| err.to_string())?;
    if url.to_file_path().as_deref() != Some(folder) {
        return Err("The saved folder has moved.".into());
    }
    // SAFETY: the resolved URL has a security scope and is retained by Access.
    if !unsafe { url.startAccessingSecurityScopedResource() } {
        return Err("macOS could not restore access to the folder.".into());
    }
    let access = Access(url);
    if stale.as_bool()
        && let Ok(updated) = bookmark(folder)
    {
        *bytes = updated;
    }
    ACTIVE.with(|slot| slot.replace(Some(access)));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "run only from the isolated signed Store test bundle"]
    fn signed_library_round_trip() {
        use crate::{document, export, project_store, storage};
        let root = support();
        let test_id = std::env::var("BEDIZ_STORE_TEST_ID").unwrap();
        assert!(test_id.starts_with("io.github.gokcol.bediz.store.tests."));
        assert!(
            root.to_string_lossy()
                .contains(&format!("/Containers/{test_id}/Data/"))
        );
        let outside = PathBuf::from(std::env::var_os("BEDIZ_STORE_CANARY").unwrap());
        assert_eq!(
            fs::read(&outside).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        let image =
            image::RgbaImage::from_fn(96, 64, |x, y| image::Rgba([x as u8, y as u8, 107, 255]));
        let mut settings = storage::Settings::default();
        let folder = library().join("Test collection");
        match std::env::var("BEDIZ_STORE_PHASE").unwrap().as_str() {
            "save" => {
                fs::create_dir_all(&folder).unwrap();
                settings.output_dir = folder.clone();
                settings.library_bookmark = bookmark(&folder).unwrap();
                let project =
                    project_store::capture(image.into(), &folder, chrono::Local::now()).unwrap();
                settings.recent_files = vec![project];
                storage::save_settings(&settings).unwrap();
            }
            "reopen" => {
                settings = storage::load_settings().unwrap();
                assert_eq!(settings.output_dir, folder);
                restore(&folder, &mut settings.library_bookmark).unwrap();
                let path = &settings.recent_files[0];
                assert!(path.starts_with(&folder));
                let doc = document::load_project(path).unwrap();
                assert_eq!(*doc.image, image);
                let png = folder.join("check.png");
                export::save(&doc, &png, Default::default()).unwrap();
                assert_eq!(image::open(&png).unwrap().to_rgba8(), image);
                fs::remove_file(png).unwrap();
                fs::remove_file(path).unwrap();
            }
            _ => panic!("Unknown phase"),
        }
    }

    #[test]
    fn default_library_is_isolated_and_needs_no_external_grant() {
        let mut settings = crate::storage::Settings::default();
        assert_eq!(settings.output_dir, library());
        assert!(settings.library_bookmark.is_empty());
        restore(&settings.output_dir, &mut settings.library_bookmark).unwrap();
        assert!(bookmark(&library()).unwrap().is_empty());
        assert!(support().ends_with("Application Support/Bediz Store"));
    }

    #[test]
    fn invalid_bookmarks_never_restore_external_access() {
        assert!(restore(Path::new("/Users/Shared"), &mut vec![1, 2, 3]).is_err());
        assert!(ACTIVE.with(|slot| slot.borrow().is_none()));
    }
}
