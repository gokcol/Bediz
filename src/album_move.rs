use super::*;
use crate::{image_loading::FileVersion, library_files, project_store};
use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hash, Hasher},
};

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
) -> Result<(Album, Vec<(PathBuf, FileVersion)>), String> {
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
                let result = (|| -> Result<FileVersion, String> {
                    let version = file_version(&source)?;
                    // Track which revision was moved so a failed Trash operation can be retried.
                    // Store a fingerprint rather than the original absolute path in the album.
                    let mut hash = DefaultHasher::new();
                    source.hash(&mut hash);
                    version.hash(&mut hash);
                    let fingerprint = hash.finish();
                    let already_saved = album.moved_projects.iter().any(|(&id, &saved)| {
                        saved == fingerprint
                            && album.filled(id).is_ok()
                            && matches_saved_project(archive, id, &source, version.bytes)
                                .unwrap_or(false)
                    });
                    if !already_saved {
                        let mut file = File::open(&source).map_err(|error| error.to_string())?;
                        let document = document::read_project_from(
                            BufReader::new(&mut file),
                            version.bytes,
                            document::MAX_PROJECT_BYTES,
                        )?;
                        let title = source.file_stem().unwrap_or_default().to_string_lossy();
                        let entry = album.capture_slot(&title)?;
                        entry.size = Some(document.output_size());
                        let id = entry.id;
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
                    }
                    Ok(version)
                })();
                let version = result.map_err(|error| format!("{}: {error}", source.display()))?;
                saved.push((source, version));
            }
            Ok(())
        },
    )?;
    if !unchanged(path, &version) {
        return Err("The destination album changed during the move. Try again.".into());
    }
    file.persist(path)
        .map_err(|error| format!("Cannot save album {}: {}", path.display(), error.error))?;
    Ok((reader.album, saved))
}

pub(crate) fn move_projects(
    path: &Path,
    projects: Vec<PathBuf>,
) -> Result<(Album, library_files::Outcome), String> {
    let (album, saved) = save_projects(path, projects)?;
    let mut result = library_files::Outcome::default();
    for (source, version) in saved {
        if library_files::is_missing(&source) {
            result.missing.push(source);
        } else if unchanged(&source, &version) {
            let retired = library_files::run(library_files::Operation::Trash(vec![source]));
            result.removed.extend(retired.removed);
            result.missing.extend(retired.missing);
            result.errors.extend(retired.errors);
        } else {
            result.errors.push(format!(
                "{} changed during the move. Check the standalone project before retrying.",
                source.display()
            ));
        }
    }
    Ok((album, result))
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
        assert!(save_projects(&path, sources.clone()).is_err());
        assert_eq!(fs::read(&path).unwrap(), original_album);
        assert!(annotated.is_file() && second.is_file());

        document::save_project(&doc, &second).unwrap();
        let (album, saved) = save_projects(&path, sources.clone()).unwrap();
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
        let (retried, saved) = save_projects(&path, sources).unwrap();
        assert_eq!(retried.captures(), 2);
        assert_eq!(saved.len(), 2);
    }
}
