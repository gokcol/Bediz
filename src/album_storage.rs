//! Stage a normal, compact version-1 ZIP without rewriting the unchanged prefix.
//! Only a private temporary file is ever trimmed. Old notes, removed captures and
//! superseded previews must not remain as hidden records in a shared album.
use super::*;
use crate::image_loading::FileVersion;
use std::io::SeekFrom;
use tempfile::NamedTempFile;

// Bediz archives start at byte zero. Auto-detecting a prepended stub with
// zip 9 scans the entire album, even when loading just a gallery thumbnail.
const ZIP_CONFIG: zip::read::Config = zip::read::Config {
    archive_offset: zip::read::ArchiveOffset::Known(0),
};

pub(super) fn open_archive(file: File) -> zip::result::ZipResult<ZipArchive<File>> {
    // Preserve compatibility with nonstandard, prefixed ZIPs.
    ZipArchive::with_config(ZIP_CONFIG, file.try_clone()?).or_else(|_| ZipArchive::new(file))
}

#[derive(Default)]
pub(super) struct Prefix {
    bytes: u64,
    names: HashSet<String>,
    discard: Vec<String>,
}

impl Prefix {
    fn plan(archive: &mut ZipArchive<File>, album: &Album, replace: Option<u64>) -> Option<Self> {
        let keep: HashSet<_> = album
            .entries
            .iter()
            .filter(|entry| entry.size.is_some() && Some(entry.id) != replace)
            .flat_map(|entry| [project_name(entry.id), preview_name(entry.id)])
            .collect();
        let mut prefix = Self::default();
        // Bediz writes contiguous local records in central-directory order.
        // A differently laid out ZIP can still use the original full rewrite.
        for i in 0..archive.len() {
            let file = archive.by_index_raw(i).ok()?;
            let name = file.name().ok()?.into_owned();
            if prefix.discard.is_empty() && keep.contains(&name) {
                if file.header_start() != prefix.bytes
                    || file.compression() != CompressionMethod::Stored
                {
                    return None;
                }
                prefix.bytes = file.data_start()?.checked_add(file.compressed_size())?;
                prefix.names.insert(name);
            } else {
                if file.header_start() < prefix.bytes {
                    return None;
                }
                prefix.discard.push(name);
            }
        }
        (prefix.bytes > 0 && prefix.bytes <= archive.central_directory_start()).then_some(prefix)
    }

    pub(super) fn keeps(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub(super) fn writer<'a>(&self, file: &'a mut File) -> Result<ZipWriter<&'a mut File>, String> {
        if self.bytes == 0 {
            return Ok(ZipWriter::new(file));
        }
        // try_clone shares this file's cursor. The ZIP writer has consumed the
        // directory and has no buffered output yet. Retain only the validated
        // prefix, then append at its end, even when the new manifest is shorter.
        let mut cursor = file.try_clone().map_err(|e| e.to_string())?;
        let mut writer =
            ZipWriter::new_append_with_config(ZIP_CONFIG, file).map_err(|e| e.to_string())?;
        for name in self.discard.iter().rev() {
            writer.hide_file(name).map_err(|e| e.to_string())?;
        }
        cursor.set_len(self.bytes).map_err(|e| e.to_string())?;
        cursor
            .seek(SeekFrom::Start(self.bytes))
            .map_err(|e| e.to_string())?;
        Ok(writer)
    }
}

pub(super) fn stage(
    parent: &Path,
    album: &Album,
    source: &mut Option<ZipArchive<File>>,
    replace: Option<u64>,
) -> Result<(NamedTempFile, Prefix), String> {
    let fresh = || {
        NamedTempFile::new_in(parent)
            .map(|file| (file, Prefix::default()))
            .map_err(|e| e.to_string())
    };
    let Some(prefix) = source
        .as_mut()
        .and_then(|archive| Prefix::plan(archive, album, replace))
    else {
        return fresh();
    };
    let mut input = source.take().unwrap().into_inner();
    let staged = snapshot(parent, &mut input, prefix.bytes)
        .map_err(|e| format!("Cannot stage the album. The original is unchanged. {e}"))?;
    *source = Some(open_archive(input).map_err(|e| format!("Cannot reopen the album: {e}"))?);
    match staged {
        Some(file) => Ok((file, prefix)),
        None => fresh(),
    }
}

fn snapshot(parent: &Path, input: &mut File, keep: u64) -> io::Result<Option<NamedTempFile>> {
    #[cfg(target_os = "macos")]
    {
        use std::{ffi::CString, os::fd::AsRawFd, os::unix::ffi::OsStrExt};
        let cloned = tempfile::Builder::new().make_in(parent, |path| {
            let name = CString::new(path.as_os_str().as_bytes())?;
            // SAFETY: input and the NUL-terminated destination are live for
            // the call. The clone is created exclusively, never as a hard link.
            if unsafe { libc::fclonefileat(input.as_raw_fd(), libc::AT_FDCWD, name.as_ptr(), 0) }
                != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
        match cloned {
            Ok(cloned) => {
                let path = cloned.into_temp_path();
                let file = File::options().read(true).write(true).open(&path)?;
                return Ok(Some(NamedTempFile::from_parts(file, path)));
            }
            Err(e) if e.kind() == io::ErrorKind::StorageFull => return Err(e),
            Err(_) => {} // A non-APFS volume may not support clones.
        }
    }
    // One large buffered transfer avoids per-project copy loops on volumes
    // without cloning. Don't duplicate a large tail just to discard it.
    let len = input.metadata()?.len();
    if keep < len.saturating_sub(1024 * 1024) {
        return Ok(None);
    }
    let mut file = NamedTempFile::new_in(parent)?;
    input.rewind()?;
    let mut reader = BufReader::with_capacity(512 * 1024, input);
    if io::copy(&mut reader, file.as_file_mut())? != len {
        return Err(io::Error::other(
            "The album changed while it was being saved.",
        ));
    }
    Ok(Some(file))
}

/// Serialize the check and atomic replacement across Bediz workers. The file
/// version also detects a replacement by another app during a slow write.
pub(super) fn replace(
    file: NamedTempFile,
    path: &Path,
    expected: &FileVersion,
) -> Result<(), String> {
    static PUBLISH: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = PUBLISH.lock().unwrap_or_else(|e| e.into_inner());
    let current = fs::symlink_metadata(path)
        .ok()
        .filter(|meta| meta.is_file())
        .and_then(|meta| FileVersion::from_metadata(&meta));
    if current.as_ref() != Some(expected) {
        return Err("The album changed during the save. Reopen it before retrying.".into());
    }
    // tempfile uses MoveFileExW alone, which refuses to replace a file
    // while another reader holds it open. std::fs::rename also tries the
    // Windows POSIX rename operation with delete-sharing readers. Never
    // remove the destination first or fall back to copying over live data.
    #[cfg(windows)]
    let saved = (|| -> io::Result<()> {
        let (handle, staged) = file.keep().map_err(|e| e.error)?;
        drop(handle);
        if let Err(error) = fs::rename(&staged, path) {
            let _ = fs::remove_file(staged);
            return Err(error);
        }
        Ok(())
    })();
    #[cfg(not(windows))]
    let saved = file.persist(path).map(|_| ()).map_err(|e| e.error);
    saved.map_err(|e| format!("Cannot save album {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Cursor, sync::Arc, time::Instant};

    fn capture() -> Document {
        let mut pixel = 1u32;
        let image = RgbaImage::from_fn(160, 120, |_, _| {
            pixel = pixel.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Rgba(pixel.to_le_bytes())
        });
        Document {
            image: Arc::new(image),
            annotations: vec![],
            geometry: Default::default(),
        }
    }

    #[test]
    fn failed_and_abandoned_saves_leave_the_previous_album_intact() {
        let dir = tempfile::tempdir().unwrap();
        let (path, _) = create(dir.path(), "Original", Layout::Walkthrough).unwrap();
        append(&path, &capture(), "", None).unwrap();
        let before = fs::read(&path).unwrap();
        let mut reader = Reader::open(&path).unwrap();
        let err = temporary(
            dir.path(),
            &mut reader.album,
            Some(reader.archive),
            None,
            |_, _, writer| {
                writer.start_file("partial", STORED).unwrap();
                writer.write_all(b"incomplete data").unwrap();
                Err(io::Error::from(io::ErrorKind::StorageFull).to_string())
            },
        )
        .unwrap_err();
        assert_eq!(err, io::Error::from(io::ErrorKind::StorageFull).to_string());

        let mut reader = Reader::open(&path).unwrap();
        reader.album.title = "Unpublished".into();
        let staged = temporary(
            dir.path(),
            &mut reader.album,
            Some(reader.archive),
            None,
            |_, _, _| Ok(()),
        )
        .unwrap();
        assert_eq!(
            Reader::open(staged.path()).unwrap().album.title,
            "Unpublished"
        );
        drop(staged);
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn replacing_album_preserves_an_open_readers_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let (path, _) = create(dir.path(), "Open", Layout::Walkthrough).unwrap();
        let original = fs::read(&path).unwrap();
        let mut reader = fs::File::open(&path).unwrap();
        change(&path, Change::Placeholder).unwrap();
        let mut snapshot = Vec::new();
        std::io::Read::read_to_end(&mut reader, &mut snapshot).unwrap();
        assert_eq!(snapshot, original);
        assert_eq!(Reader::open(&path).unwrap().album.entries.len(), 1);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn later_album_change_wins_over_a_stale_save() {
        let dir = tempfile::tempdir().unwrap();
        let (path, _) = create(dir.path(), "Shared", Layout::Walkthrough).unwrap();
        append(&path, &capture(), "", None).unwrap();
        let mut stale = Reader::open(&path).unwrap();
        stale.album.description = "Overwrite".into();
        change(&path, Change::Placeholder).unwrap();
        let newer = fs::read(&path).unwrap();
        assert!(publish(&path, stale, None).unwrap_err().contains("changed"));
        assert_eq!(fs::read(&path).unwrap(), newer);
    }

    fn many_captures(count: usize) -> (tempfile::TempDir, PathBuf) {
        // Encode the project once. This exercises a real archive without
        // benchmarking the same image encoder hundreds of times.
        let dir = tempfile::tempdir().unwrap();
        let (path, mut album) = create(dir.path(), "Scale", Layout::Walkthrough).unwrap();
        let doc = capture();
        let mut project = Cursor::new(Vec::new());
        document::write_project_to(&doc, &mut project).unwrap();
        let mut preview = Cursor::new(Vec::new());
        doc.image
            .write_to(&mut preview, image::ImageFormat::Png)
            .unwrap();
        let file = temporary(dir.path(), &mut album, None, None, |album, _, writer| {
            for _ in 0..count {
                let entry = album.capture_slot("Page")?;
                entry.size = Some(doc.output_size());
                writer.start_file(project_name(entry.id), STORED).unwrap();
                writer.write_all(project.get_ref()).unwrap();
                writer.start_file(preview_name(entry.id), STORED).unwrap();
                writer.write_all(preview.get_ref()).unwrap();
            }
            Ok(())
        })
        .unwrap();
        file.persist(&path).unwrap();
        (dir, path)
    }

    #[test]
    fn large_album_reuses_records_and_never_accumulates_stale_data() {
        let (_dir, path) = many_captures(64);
        let before = path.metadata().unwrap().len();
        assert!(before > 4 * 1024 * 1024);
        let reader = Reader::open(&path).unwrap();
        let original_manifest_len = serde_json::to_vec(&reader.album).unwrap().len() as u64;
        let (mut staged, prefix) = stage(
            path.parent().unwrap(),
            &reader.album,
            &mut Some(reader.archive),
            None,
        )
        .unwrap();
        assert_eq!(prefix.names.len(), 128);
        assert!(prefix.bytes > before * 99 / 100);
        let mut writer = prefix.writer(staged.as_file_mut()).unwrap();
        writer.start_file(MANIFEST, STORED).unwrap();
        writer
            .write_all(&serde_json::to_vec(&reader.album).unwrap())
            .unwrap();
        writer.finish().unwrap();
        assert_eq!(Reader::open(staged.path()).unwrap().album.captures(), 64);
        drop(staged);

        let started = Instant::now();
        let secret = "private note to be removed";
        for note in [secret, "", secret, ""] {
            change(
                &path,
                Change::Details {
                    id: 1,
                    title: "Page".into(),
                    note: note.into(),
                },
            )
            .unwrap();
        }
        eprintln!(
            "4 metadata updates to {before} bytes took {:?}",
            started.elapsed()
        );
        let bytes = fs::read(&path).unwrap();
        // The first edit adds a modification timestamp to this legacy entry.
        // Only the current manifest may change the file length.
        let updated = Reader::open(&path).unwrap().album;
        assert!(updated.entries[0].modified_at.is_some());
        let current_manifest_len = serde_json::to_vec(&updated).unwrap().len() as u64;
        assert_eq!(
            bytes.len() as u64 - current_manifest_len,
            before - original_manifest_len
        );
        assert!(
            !bytes
                .windows(secret.len())
                .any(|window| window == secret.as_bytes())
        );

        let doc = capture();
        append(&path, &doc, "Extra", None).unwrap();
        save_entry(&path, 3, &doc).unwrap();
        let mut current = Reader::open(&path).unwrap();
        assert_eq!(current.album.entries[2].id, 3);
        assert_eq!(current.album.captures(), 65);
        let next = Prefix::plan(&mut current.archive, &current.album, Some(3)).unwrap();
        assert_eq!(next.names.len(), 128);
        assert_eq!(
            next.discard,
            [project_name(3), preview_name(3), MANIFEST.to_owned()]
        );
        assert_eq!(current.document(65).unwrap().image, doc.image);
        assert_eq!(current.preview(1).unwrap(), *doc.image);
    }

    #[test]
    #[ignore = "local disk benchmark; compare on the same volume"]
    fn benchmark_album_metadata_save() {
        let (_dir, path) = many_captures(256);
        let parent = path.parent().unwrap();
        let bytes = path.metadata().unwrap().len();
        let started = Instant::now();
        let mut old = Reader::open(&path).unwrap();
        old.album.title = "Renamed".into();
        let mut copy = NamedTempFile::new_in(parent).unwrap();
        let mut writer = ZipWriter::new(copy.as_file_mut());
        for i in 0..old.archive.len() {
            let file = old.archive.by_index(i).unwrap();
            if file.name_raw() != MANIFEST.as_bytes() {
                writer.raw_copy_file(file).unwrap();
            }
        }
        writer.start_file(MANIFEST, STORED).unwrap();
        writer
            .write_all(&serde_json::to_vec(&old.album).unwrap())
            .unwrap();
        writer.finish().unwrap().sync_all().unwrap();
        let full = started.elapsed();
        drop(old);
        let started = Instant::now();
        change(
            &path,
            Change::AlbumDetails {
                title: "Renamed".into(),
                description: String::new(),
            },
        )
        .unwrap();
        let updated = started.elapsed();
        assert_eq!(
            copy.as_file().metadata().unwrap().len(),
            path.metadata().unwrap().len()
        );
        eprintln!(
            "256 captures, {bytes} bytes: full rewrite {full:?}, incremental save {updated:?}"
        );
    }
}
