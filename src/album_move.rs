use super::*;
use crate::{image_loading::FileVersion, library_files, project_store};
use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hash, Hasher},
};

#[derive(Clone)]
pub(crate) struct MoveReceipt {
    pub(crate) album: PathBuf,
    entries: Vec<MovedProject>,
}

impl MoveReceipt {
    pub(crate) fn changes_entry(&self, id: u64) -> bool {
        self.entries
            .iter()
            .any(|item| item.entry.id == id && item.change != SlotChange::Existing)
    }

    // Other entries and album metadata can change without invalidating this move.
    pub(crate) fn applies_to(&self, album: &Album) -> bool {
        self.entries.iter().all(|project| {
            let id = project.entry.id;
            album.moved_projects.get(&id) == Some(&project.fingerprint)
                && album.filled(id).ok() == Some(&project.entry)
        })
    }

    #[cfg(test)]
    pub(crate) fn stage_for_test(album: &Path, source: &Path) -> Self {
        // Create a real receipt without ever sending files to the system Trash.
        let (_, saved) =
            save_projects(album, vec![source.to_owned()], source.parent().unwrap()).unwrap();
        Self {
            album: album.to_owned(),
            entries: saved.into_iter().map(|(project, _)| project).collect(),
        }
    }
}

pub(crate) struct MoveOutcome {
    pub(crate) album: Album,
    pub(crate) files: library_files::Outcome,
    pub(crate) receipt: MoveReceipt,
}

#[derive(Clone)]
struct MovedProject {
    source: PathBuf,
    entry: Entry,
    fingerprint: u64,
    change: SlotChange,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotChange {
    Existing,
    Added,
    FilledPlaceholder,
}

fn file_version(path: &Path) -> Result<FileVersion, String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !path.is_absolute() || !metadata.is_file() {
        return Err("Choose a regular file in your library or albums.".into());
    }
    FileVersion::from_metadata(&metadata).ok_or_else(|| "Could not inspect the file.".into())
}

fn unchanged(path: &Path, version: &FileVersion) -> bool {
    file_version(path).is_ok_and(|current| &current == version)
}

fn matches_saved_project(
    archive: &mut ZipArchive<File>,
    id: u64,
    source: &Path,
    bytes: u64,
) -> Result<bool, String> {
    let mut saved = archive
        .by_name(&project_name(id))
        .map_err(|error| error.to_string())?;
    if saved.size() != bytes {
        return Ok(false);
    }
    let mut original = File::open(source).map_err(|error| error.to_string())?;
    let mut left = [0; 64 * 1024];
    let mut right = [0; 64 * 1024];
    let mut remaining = bytes;
    while remaining > 0 {
        let count = remaining.min(left.len() as u64) as usize;
        saved
            .read_exact(&mut left[..count])
            .map_err(|error| error.to_string())?;
        original
            .read_exact(&mut right[..count])
            .map_err(|error| error.to_string())?;
        if left[..count] != right[..count] {
            return Ok(false);
        }
        remaining -= count as u64;
    }
    Ok(true)
}

fn save_projects(
    path: &Path,
    projects: Vec<PathBuf>,
    root: &Path,
) -> Result<(Album, Vec<(MovedProject, FileVersion)>), String> {
    if !is_album(path)
        || projects.is_empty()
        || projects.iter().any(|p| !project_store::is_project(p))
    {
        return Err("Select image projects and a destination album.".into());
    }
    let version = file_version(path)?;
    let mut reader = Reader::open(path)?;
    let mut saved = Vec::new();
    let file = temporary(
        path.parent().ok_or("The album has no parent folder.")?,
        &mut reader.album,
        Some(reader.archive),
        None,
        |album, archive, writer| {
            let archive = archive.ok_or("Could not read the destination album.")?;
            for source in projects.into_iter().collect::<BTreeSet<_>>() {
                let result = (|| -> Result<_, String> {
                    let version = file_version(&source)?;
                    // Track which revision was moved so a failed Trash operation can be retried.
                    // Store a fingerprint rather than the original absolute path in the album.
                    let mut hash = DefaultHasher::new();
                    source.hash(&mut hash);
                    version.hash(&mut hash);
                    let fingerprint = hash.finish();
                    let already_saved = album.moved_projects.iter().find_map(|(&id, &saved)| {
                        (saved == fingerprint
                            && album.filled(id).is_ok()
                            && matches_saved_project(archive, id, &source, version.bytes)
                                .unwrap_or(false))
                        .then_some(id)
                    });
                    let (entry, change) = if let Some(id) = already_saved {
                        (album.filled(id)?.clone(), SlotChange::Existing)
                    } else {
                        let mut file = File::open(&source).map_err(|error| error.to_string())?;
                        let document = document::read_project_from(
                            BufReader::new(&mut file),
                            version.bytes,
                            document::MAX_PROJECT_BYTES,
                        )?;
                        let title = source.file_stem().unwrap_or_default().to_string_lossy();
                        let next_id = album.next_id;
                        let entry = album.capture_slot(&title)?;
                        entry.size = Some(document.output_size());
                        // Filling a named placeholder retains its title, so read the source stem.
                        entry.captured_time = crate::gallery_details::time_from_stem(&title);
                        entry.modified_at = file
                            .metadata()
                            .ok()
                            .and_then(|metadata| metadata.modified().ok())
                            .filter(valid_modified_time);
                        entry.captured_on = crate::library::capture_date(root, &source)
                            .or_else(|| {
                                entry.modified_at.map(|modified| {
                                    chrono::DateTime::<chrono::Local>::from(modified).date_naive()
                                })
                            })
                            .map(|date| date.to_string());
                        let id = entry.id;
                        let entry = entry.clone();
                        file.rewind().map_err(|error| error.to_string())?;
                        writer
                            .start_file(project_name(id), STORED)
                            .map_err(|error| error.to_string())?;
                        let bytes = io::copy(&mut file.take(version.bytes + 1), writer)
                            .map_err(|error| error.to_string())?;
                        if bytes != version.bytes || !unchanged(&source, &version) {
                            return Err("The project changed during the move.".into());
                        }
                        write_preview(writer, id, &document)?;
                        album.moved_projects.insert(id, fingerprint);
                        let change = if id < next_id {
                            SlotChange::FilledPlaceholder
                        } else {
                            SlotChange::Added
                        };
                        (entry, change)
                    };
                    Ok((entry, fingerprint, change, version))
                })();
                let (entry, fingerprint, change, version) =
                    result.map_err(|error| format!("{}: {error}", source.display()))?;
                saved.push((
                    MovedProject {
                        source,
                        entry,
                        fingerprint,
                        change,
                    },
                    version,
                ));
            }
            Ok(())
        },
    )?;
    storage::replace(file, path, &version)?;
    Ok((reader.album, saved))
}

pub(crate) fn move_projects(
    path: &Path,
    projects: Vec<PathBuf>,
    root: &Path,
) -> Result<MoveOutcome, String> {
    let (album, saved) = save_projects(path, projects, root)?;
    let mut result = library_files::Outcome::default();
    let mut entries = Vec::with_capacity(saved.len());
    for (project, version) in saved {
        let source = &project.source;
        if library_files::is_missing(source) {
            result.missing.push(source.clone());
        } else if unchanged(source, &version) {
            let retired = library_files::run(library_files::Operation::Trash(vec![source.clone()]));
            result.removed.extend(retired.removed);
            result.missing.extend(retired.missing);
            result.errors.extend(retired.errors);
        } else {
            result.errors.push(format!(
                "{} changed during the move. Check the standalone project before retrying.",
                source.display()
            ));
        }
        entries.push(project);
    }
    Ok(MoveOutcome {
        album,
        files: result,
        receipt: MoveReceipt {
            album: path.to_owned(),
            entries,
        },
    })
}

fn stage_project(
    reader: &mut Reader,
    entry: &Entry,
    folder: &Path,
) -> Result<tempfile::NamedTempFile, String> {
    reader.document(entry.id)?;
    fs::create_dir_all(folder)
        .map_err(|error| format!("Cannot create library folder {}: {error}", folder.display()))?;
    let mut source = reader
        .archive
        .by_name(&project_name(entry.id))
        .map_err(|error| error.to_string())?;
    let mut file = tempfile::NamedTempFile::new_in(folder).map_err(|error| error.to_string())?;
    io::copy(&mut source, &mut file)
        .and_then(|_| match entry.modified_at {
            Some(modified) => file.as_file().set_modified(modified),
            None => Ok(()),
        })
        .and_then(|_| file.as_file().sync_all())
        .map_err(|error| format!("Cannot save {}: {error}", entry.title))?;
    Ok(file)
}

fn restore_project(
    reader: &mut Reader,
    entry: &Entry,
    root: &Path,
    today: chrono::NaiveDate,
) -> Result<PathBuf, String> {
    let folder = root.join(
        entry
            .capture_date()
            .unwrap_or(today)
            .format("%Y/%m/%d")
            .to_string(),
    );
    let mut file = stage_project(reader, entry, &folder)?;
    let stem = file_stem(&entry.title, "Restored capture");
    let base = folder.join("Capture.myimage");
    for index in 0..10000 {
        let name = if index == 0 {
            stem.clone()
        } else {
            format!("{stem} ({index})")
        };
        let target = library_files::rename_target(&base, &name).unwrap_or_else(|_| {
            folder.join(format!("Restored capture {}-{index}.myimage", entry.id))
        });
        match file.persist_noclobber(&target) {
            Ok(_) => return Ok(target),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => file = error.file,
            Err(error) => return Err(format!("Cannot save {}: {}", target.display(), error.error)),
        }
    }
    Err("Could not choose a unique library filename.".into())
}

pub(crate) fn restore_projects(
    path: &Path,
    ids: &BTreeSet<u64>,
    root: &Path,
) -> Result<(Album, Vec<PathBuf>), String> {
    if !is_album(path) || ids.is_empty() {
        return Err("Select captures to move to the library.".into());
    }
    let version = file_version(path)?;
    let reader = Reader::open(path)?;
    let entries = ids
        .iter()
        .map(|&id| reader.album.filled(id).cloned())
        .collect::<Result<Vec<_>, _>>()?;
    let mut album = reader.album.clone();
    album.entries.retain(|entry| !ids.contains(&entry.id));
    album.moved_projects.retain(|id, _| !ids.contains(id));
    let today = chrono::Local::now().date_naive();
    publish_restore(path, &version, reader, album, |reader, output| {
        for entry in &entries {
            let path = restore_project(reader, entry, root, today)?;
            output.push(RestoredFile::new(path));
        }
        Ok(())
    })
}

pub(crate) fn undo_move(receipt: &MoveReceipt) -> Result<(Album, Vec<PathBuf>), String> {
    let path = &receipt.album;
    let version = file_version(path)?;
    let reader = Reader::open(path)?;
    if !receipt.applies_to(&reader.album) {
        return Err("An entry from this move has changed. Use Move to Library in the album to bring back its current version.".into());
    }
    let mut album = reader.album.clone();
    for project in &receipt.entries {
        let id = project.entry.id;
        match project.change {
            SlotChange::Existing => {}
            SlotChange::Added => {
                let index = album.index(id)?;
                album.entries.remove(index);
                album.moved_projects.remove(&id);
            }
            SlotChange::FilledPlaceholder => {
                let index = album.index(id)?;
                let entry = &mut album.entries[index];
                entry.size = None;
                entry.captured_on = None;
                entry.captured_time = None;
                entry.modified_at = None;
                album.moved_projects.remove(&id);
            }
        }
    }
    publish_restore(path, &version, reader, album, |reader, output| {
        for project in &receipt.entries {
            let path = &project.source;
            if let Ok(version) = file_version(path) {
                // A partial move, or a manual restore from Trash, may have left
                // the identical project in place. Leave that file untouched.
                if !matches_saved_project(
                    &mut reader.archive,
                    project.entry.id,
                    path,
                    version.bytes,
                )? {
                    return Err(format!(
                        "A different file occupies {}. Move that file aside before undoing.",
                        path.display()
                    ));
                }
                output.push(RestoredFile {
                    path: path.clone(),
                    version: Some(version),
                    created: false,
                });
            } else {
                let folder = path.parent().ok_or("The project has no parent folder.")?;
                let file = stage_project(reader, &project.entry, folder)?;
                file.persist_noclobber(path).map_err(|error| {
                    format!("Cannot restore {}: {}", path.display(), error.error)
                })?;
                output.push(RestoredFile::new(path.clone()));
            }
        }
        Ok(())
    })
}

struct RestoredFile {
    path: PathBuf,
    version: Option<FileVersion>,
    created: bool,
}

impl RestoredFile {
    fn new(path: PathBuf) -> Self {
        Self {
            version: file_version(&path).ok(),
            path,
            created: true,
        }
    }
}

fn publish_restore(
    path: &Path,
    version: &FileVersion,
    reader: Reader,
    mut album: Album,
    restore: impl FnOnce(&mut Reader, &mut Vec<RestoredFile>) -> Result<(), String>,
) -> Result<(Album, Vec<PathBuf>), String> {
    let staged = temporary(
        path.parent().ok_or("The album has no parent folder.")?,
        &mut album,
        Some(reader.archive),
        None,
        |_, _, _| Ok(()),
    )?;
    let mut reader = Reader::open(path)?;
    let mut published = Vec::new();
    let result = (|| {
        if !unchanged(path, version) {
            return Err("The album changed during the move. Try again.".into());
        }
        restore(&mut reader, &mut published)?;
        if published.iter().any(|file| {
            !file
                .version
                .as_ref()
                .is_some_and(|version| unchanged(&file.path, version))
        }) {
            return Err(
                "A restored project could not be verified. The album has been kept.".into(),
            );
        }
        drop(reader);
        storage::replace(staged, path, version)
    })();
    if let Err(error) = result {
        // The album is still intact. Roll back only files that we created and
        // that have not been edited since publication.
        let mut remaining: Vec<_> = published
            .into_iter()
            .filter(|file| file.created)
            .filter_map(|file| {
                if file
                    .version
                    .is_some_and(|version| unchanged(&file.path, &version))
                    && fs::remove_file(&file.path).is_ok()
                {
                    None
                } else {
                    Some(file.path.display().to_string())
                }
            })
            .collect();
        if !remaining.is_empty() {
            remaining.truncate(5);
            return Err(format!(
                "{error}\n\nThe album still contains its captures. Check these copies in Library before retrying:\n{}",
                remaining.join("\n")
            ));
        }
        return Err(error);
    }
    Ok((album, published.into_iter().map(|file| file.path).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn library_batch_saves_editable_projects_atomically_and_retries_without_duplicates() {
        let directory = tempfile::tempdir().unwrap();
        let (path, _) = create(directory.path(), "Demo", Layout::Walkthrough).unwrap();
        let mut doc = Document {
            image: Arc::new(RgbaImage::from_pixel(
                80,
                60,
                image::Rgba([3, 120, 200, 255]),
            )),
            annotations: Vec::new(),
            geometry: Default::default(),
        };
        let mut text =
            crate::templates::annotation(document::AnnotationKind::Text, [0., 0., 55., 25.]);
        text.text = "An editable note".into();
        doc.annotations.push(text);
        let annotated = directory.path().join("A annotated.myimage");
        let second = directory.path().join("B second.myimage");
        document::save_project(&doc, &annotated).unwrap();
        fs::write(&second, b"corrupted").unwrap();
        let sources = vec![annotated.clone(), second.clone()];
        let original_album = fs::read(&path).unwrap();
        assert!(save_projects(&path, sources.clone(), directory.path()).is_err());
        assert_eq!(fs::read(&path).unwrap(), original_album);
        assert!(annotated.is_file() && second.is_file());

        document::save_project(&doc, &second).unwrap();
        let (album, saved) = save_projects(&path, sources.clone(), directory.path()).unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(album.captures(), 2);
        let mut reader = Reader::open(&path).unwrap();
        let entry = &album.entries[0];
        assert_eq!(entry.title, "A annotated");
        let restored = reader.document(entry.id).unwrap();
        assert_eq!(restored.image, doc.image);
        assert_eq!(restored.edit_state(), doc.edit_state());
        assert!(reader.preview(entry.id).is_ok());

        // The originals still exist, as they would after an interrupted move.
        let (retried, saved) = save_projects(&path, sources, directory.path()).unwrap();
        assert_eq!(retried.captures(), 2);
        assert_eq!(saved.len(), 2);
    }

    #[test]
    fn undo_restores_the_original_paths_and_reopens_a_filled_placeholder() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let (album, _) = create(root, "Undo", Layout::Walkthrough).unwrap();
        change(&album, Change::Placeholder).unwrap();
        change(
            &album,
            Change::Details {
                id: 1,
                title: "First step".into(),
                note: "Leave this slot for later".into(),
            },
        )
        .unwrap();
        let doc = Document {
            image: Arc::new(RgbaImage::from_pixel(5, 6, image::Rgba([88, 162, 48, 255]))),
            annotations: Vec::new(),
            geometry: Default::default(),
        };
        let first = root.join("090713-123456789.myimage");
        let second = root.join("second.myimage");
        let modified = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        for path in [&first, &second] {
            document::save_project(&doc, path).unwrap();
            File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(modified)
                .unwrap();
        }
        let original = fs::read(&first).unwrap();
        let (moved, saved) =
            save_projects(&album, vec![first.clone(), second.clone()], root).unwrap();
        assert_eq!(moved.entries[0].title, "First step");
        assert_eq!(moved.entries[0].capture_time().as_deref(), Some("09:07:13"));
        assert_eq!(moved.entries[0].modified_at, Some(modified));
        assert_eq!(moved.entries[1].capture_time(), None);
        let receipt = MoveReceipt {
            album: album.clone(),
            entries: saved.into_iter().map(|(project, _)| project).collect(),
        };
        // Simulate one successful Trash operation and an occupied path for the other project.
        fs::remove_file(&first).unwrap();
        fs::write(&second, b"unrelated file").unwrap();
        let after_move = fs::read(&album).unwrap();
        assert!(undo_move(&receipt).is_err());
        assert!(!first.exists());
        assert_eq!(fs::read(&second).unwrap(), b"unrelated file");
        assert_eq!(fs::read(&album).unwrap(), after_move);

        document::save_project(&doc, &second).unwrap();
        let (undone, paths) = undo_move(&receipt).unwrap();
        assert_eq!(paths, [first.clone(), second.clone()]);
        assert_eq!(fs::metadata(&first).unwrap().modified().unwrap(), modified);
        assert_eq!(fs::read(first).unwrap(), original);
        assert_eq!(fs::read(second).unwrap(), original);
        assert_eq!(undone.entries.len(), 1);
        assert_eq!(undone.entries[0].id, 1);
        assert_eq!(undone.entries[0].title, "First step");
        assert_eq!(undone.entries[0].note, "Leave this slot for later");
        assert_eq!(undone.entries[0].captured_time, None);
        assert_eq!(undone.entries[0].modified_at, None);
        assert_eq!(undone.captures(), 0);
        assert!(undo_move(&receipt).is_err());
    }

    #[test]
    fn return_to_library_preserves_exact_projects_and_dates_and_rolls_back_on_failure() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("Library");
        let (path, _) = create(directory.path(), "Demo", Layout::Walkthrough).unwrap();
        let mut doc = Document {
            image: Arc::new(RgbaImage::from_pixel(
                80,
                60,
                image::Rgba([3, 120, 200, 255]),
            )),
            annotations: Vec::new(),
            geometry: Default::default(),
        };
        let mut text =
            crate::templates::annotation(document::AnnotationKind::Text, [0., 0., 55., 25.]);
        text.text = "Keep this editable".into();
        doc.annotations.push(text);
        let date = |day| chrono::NaiveDate::from_ymd_opt(2026, 10, day).unwrap();
        let modified = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        append_import(&path, &doc, "First", Some(date(5)), Some(modified)).unwrap();
        append(&path, &doc, "Second", Some(date(6))).unwrap();
        change(&path, Change::Placeholder).unwrap();
        let original = fs::read(&path).unwrap();
        let mut reader = Reader::open(&path).unwrap();
        let mut project_bytes = Vec::new();
        reader
            .archive
            .by_name(&project_name(1))
            .unwrap()
            .read_to_end(&mut project_bytes)
            .unwrap();
        drop(reader);

        let first = root.join("2026/10/05/First.myimage");
        fs::create_dir_all(first.parent().unwrap()).unwrap();
        fs::write(&first, b"existing project").unwrap();
        let blocked = root.join("2026/10/06");
        fs::write(&blocked, b"blocked folder").unwrap();
        assert!(restore_projects(&path, &BTreeSet::from([1, 2]), &root).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(first.parent().unwrap()).unwrap().count(), 1);
        assert_eq!(fs::read(&first).unwrap(), b"existing project");
        fs::remove_file(blocked).unwrap();

        assert!(restore_projects(&path, &BTreeSet::from([1, 3]), &root).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        let (album, paths) = restore_projects(&path, &BTreeSet::from([1, 2]), &root).unwrap();
        assert_eq!(
            paths,
            [
                root.join("2026/10/05/First (1).myimage"),
                root.join("2026/10/06/Second.myimage"),
            ]
        );
        assert_eq!(fs::read(&paths[0]).unwrap(), project_bytes);
        assert_eq!(
            fs::metadata(&paths[0]).unwrap().modified().unwrap(),
            modified
        );
        assert_eq!(
            document::load_project(&paths[1]).unwrap().edit_state(),
            doc.edit_state()
        );
        assert_eq!(album.entries.len(), 1);
        assert_eq!(Reader::open(&path).unwrap().album.entries[0].id, 3);
    }
}
