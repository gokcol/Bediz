//! A portable album contains an ordered manifest and one editable project per capture.
use crate::{
    document::{self, Document},
    render,
};
use image::{ImageEncoder, RgbaImage};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Seek, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

#[path = "album_storage.rs"]
mod storage;

pub(crate) const EXTENSION: &str = "bedizalbum";
pub(crate) const TITLE_LIMIT: usize = 120;
pub(crate) const NOTE_LIMIT: usize = 360;
pub(crate) const DESCRIPTION_LIMIT: usize = 500;
const MAX_ENTRIES: usize = 1000;
const MAX_MANIFEST: u64 = 4 * 1024 * 1024;
const MAX_PREVIEW: u64 = 1024 * 1024;
const MANIFEST: &str = "album.json";
pub(crate) const PREVIEW_SIZE: [u32; 2] = [384, 256];
const STORED: SimpleFileOptions =
    SimpleFileOptions::DEFAULT.compression_method(CompressionMethod::Stored);

pub(crate) const MAX_READY_ALBUMS: usize = 10;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CapturePreferences {
    albums: BTreeMap<PathBuf, Collection>,
    selected: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Collection {
    title: String,
    ready: bool,
    // A path on a disconnected drive can later refer to a different album.
    #[serde(default)]
    needs_confirmation: bool,
}

impl CapturePreferences {
    /// None indicates an album that has never been enabled.
    pub(crate) fn ready(&self, path: &Path) -> Option<bool> {
        self.albums
            .get(path)
            .map(|album| album.ready && !album.needs_confirmation)
    }

    pub(crate) fn destinations(&self) -> impl Iterator<Item = (&Path, &str)> {
        self.albums
            .iter()
            .filter(|(_, album)| album.ready && !album.needs_confirmation)
            .map(|(path, album)| (path.as_path(), album.title.as_str()))
    }

    pub(crate) fn known_paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.albums.keys()
    }

    pub(crate) fn update_title(&mut self, path: &Path, title: &str) {
        if let Some(album) = self.albums.get_mut(path) {
            album.title = title.to_owned();
        }
    }

    pub(crate) fn selected(&self) -> Option<(&Path, &str)> {
        let path = self.selected.as_deref()?;
        let album = self.albums.get(path)?;
        album.ready.then_some((path, &album.title))
    }

    pub(crate) fn choose(&mut self, path: Option<&Path>) -> bool {
        if self.selected.as_deref() == path
            || path.is_some_and(|path| self.ready(path) != Some(true))
        {
            return false;
        }
        self.selected = path.map(Path::to_owned);
        true
    }

    pub(crate) fn set_ready(&mut self, path: &Path, title: &str, ready: bool) -> bool {
        if ready
            && self.ready(path) != Some(true)
            && self.destinations().count() >= MAX_READY_ALBUMS
        {
            return false;
        }
        self.albums.insert(
            path.to_owned(),
            Collection {
                title: title.to_owned(),
                ready,
                needs_confirmation: false,
            },
        );
        if !ready && self.selected.as_deref() == Some(path) {
            self.choose(None);
        }
        true
    }

    pub(crate) fn disconnected(&mut self, path: &Path) -> bool {
        let Some(album) = self.albums.get_mut(path) else {
            return false;
        };
        album.ready && !std::mem::replace(&mut album.needs_confirmation, true)
    }

    pub(crate) fn needs_confirmation(&self, path: &Path) -> bool {
        self.albums
            .get(path)
            .is_some_and(|album| album.needs_confirmation)
    }

    pub(crate) fn forget(&mut self, paths: &[PathBuf]) {
        self.albums.retain(|path, _| !paths.contains(path));
        if self
            .selected
            .as_ref()
            .is_some_and(|path| paths.contains(path))
        {
            self.choose(None);
        }
    }

    pub(crate) fn restore_destination(&mut self, saved: &Self, path: &Path) {
        if self.albums.contains_key(path) {
            return;
        }
        if let Some(album) = saved.albums.get(path) {
            if !self.set_ready(path, &album.title, album.ready) {
                self.set_ready(path, &album.title, false);
            }
            if self.selected.is_none() && saved.selected.as_deref() == Some(path) {
                self.choose(Some(path));
            }
            if album.needs_confirmation {
                self.disconnected(path);
            }
        }
    }

    pub(crate) fn remap(&mut self, mut rename: impl FnMut(&mut PathBuf)) {
        if let Some(selected) = &mut self.selected {
            rename(selected);
        }
        self.albums = std::mem::take(&mut self.albums)
            .into_iter()
            .map(|(mut path, collection)| {
                rename(&mut path);
                (path, collection)
            })
            .collect();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Layout {
    #[default]
    Walkthrough,
    ContactSheet,
    FieldNotes,
    Comparison,
    Storyboard,
}

impl Layout {
    pub(crate) const ALL: [Self; 5] = [
        Self::Walkthrough,
        Self::ContactSheet,
        Self::FieldNotes,
        Self::Comparison,
        Self::Storyboard,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Walkthrough => "Walkthrough",
            Self::ContactSheet => "Contact sheet",
            Self::FieldNotes => "Field notes",
            Self::Comparison => "Comparison",
            Self::Storyboard => "Storyboard",
        }
    }

    pub(crate) fn page(self) -> PageLayout {
        match self {
            Self::Walkthrough => PageLayout::new([1240, 1754], [1, 1], 1040, false),
            Self::ContactSheet => PageLayout::new([1240, 1754], [2, 2], 478, false),
            Self::FieldNotes => PageLayout::new([1240, 1754], [1, 2], 500, true),
            Self::Comparison => PageLayout::new([1754, 1240], [2, 1], 650, false),
            Self::Storyboard => PageLayout::new([1754, 1240], [3, 2], 296, false),
        }
    }
}

/// Shared page geometry for the template picker and the actual PDF.
#[derive(Clone, Copy)]
pub(crate) struct PageLayout {
    pub size: [u32; 2],
    pub columns: usize,
    rows: usize,
    image_height: u32,
    notes_beside: bool,
}

pub(crate) struct PageSlot {
    pub title: [u32; 4],
    pub image: [u32; 4],
    pub note: [u32; 4],
}

impl PageLayout {
    pub(crate) const MARGIN: u32 = 42;

    fn new(size: [u32; 2], grid: [usize; 2], image_height: u32, notes_beside: bool) -> Self {
        Self {
            size,
            columns: grid[0],
            rows: grid[1],
            image_height,
            notes_beside,
        }
    }

    pub(crate) fn entries(self) -> usize {
        self.columns * self.rows
    }

    pub(crate) fn slot(self, index: usize) -> PageSlot {
        let margin = Self::MARGIN;
        let width = (self.size[0] - (self.columns as u32 + 1) * margin) / self.columns as u32;
        let row_height = (self.size[1] - 254) / self.rows as u32;
        let x = margin + (index % self.columns) as u32 * (width + margin);
        let y = 148 + (index / self.columns) as u32 * row_height;
        let image_y = y + 70;
        let image_width = if self.notes_beside {
            width * 3 / 5
        } else {
            width
        };
        let note = if self.notes_beside {
            [
                x + image_width + margin,
                image_y,
                width - image_width - margin,
                self.image_height,
            ]
        } else {
            [
                x,
                image_y + self.image_height + 12,
                width,
                row_height - self.image_height - 94,
            ]
        };
        PageSlot {
            title: [x, y, width, 66],
            image: [x, image_y, image_width, self.image_height],
            note,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) note: String,
    pub(crate) size: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) captured_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) captured_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) modified_at: Option<SystemTime>,
}

// SystemTime serializes as a duration since 1970. Bound untrusted timestamps to
// the end of year 9999 before passing them to chrono or the host filesystem.
fn valid_modified_time(time: &SystemTime) -> bool {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .is_ok_and(|elapsed| elapsed.as_secs() < 253_402_300_800)
}

impl Entry {
    pub(crate) fn capture_date(&self) -> Option<chrono::NaiveDate> {
        chrono::NaiveDate::parse_from_str(self.captured_on.as_deref()?, "%Y-%m-%d").ok()
    }

    pub(crate) fn capture_time(&self) -> Option<String> {
        self.size?;
        // Older albums kept the time only in the generated project title.
        self.captured_time
            .clone()
            .or_else(|| crate::gallery_details::time_from_stem(&self.title))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Album {
    version: u32,
    next_id: u64,
    pub(crate) title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) description: String,
    pub(crate) layout: Layout,
    // Older manifests did not distinguish ordinary walkthroughs from sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    step_recording: Option<bool>,
    pub(crate) entries: Vec<Entry>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    moved_projects: BTreeMap<u64, u64>,
}

pub(crate) enum Change {
    Placeholder,
    AlbumDetails {
        title: String,
        description: String,
    },
    Details {
        id: u64,
        title: String,
        note: String,
    },
    Move {
        id: u64,
        index: usize,
    },
    Remove(Entry),
    Layout(Layout),
}

pub(crate) fn is_album(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION))
}

/// Identify a Step Recorder session on the Library worker. Names and layouts
/// are editable, and ordinary walkthroughs also label captures "Step 1".
pub(crate) fn step_recording_title(path: &Path) -> Option<String> {
    let Reader {
        album, mut archive, ..
    } = Reader::open(path).ok()?;
    if album.captures() == 0 {
        return None;
    }
    let recorded = album.step_recording.unwrap_or_else(|| {
        // Older sessions have a numbered click marker and a separate highlight.
        // Bound work per archive even if it contains hundreds of large projects.
        album
            .entries
            .iter()
            .filter(|e| e.captured_on.is_some() && !album.moved_projects.contains_key(&e.id))
            .take(3)
            .any(|entry| legacy_step(&mut archive, entry.id))
    });
    recorded.then_some(album.title)
}

fn legacy_step(archive: &mut ZipArchive<File>, id: u64) -> bool {
    use document::AnnotationKind;
    let Ok(file) = archive.by_name(&project_name(id)) else {
        return false;
    };
    let size = file.size();
    let Ok(layers) = document::read_project_annotations(file, size, 64 * 1024) else {
        return false;
    };
    layers
        .iter()
        .any(|a| a.kind == AnnotationKind::Ellipse && a.layer.name == "Click highlight")
        && layers.iter().any(|a| {
            a.kind == AnnotationKind::Step
                && u64::from(a.step_number) == id
                && a.layer.name == format!("Click {id}")
        })
}

fn project_name(id: u64) -> String {
    format!("entries/{id}.myimage")
}

fn preview_name(id: u64) -> String {
    format!("entries/{id}.png")
}

fn valid_text(text: &str, limit: usize) -> bool {
    text.chars().count() <= limit
}

fn title(text: &str, fallback: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        fallback.into()
    } else {
        text.chars().take(TITLE_LIMIT).collect()
    }
}

impl Album {
    pub(crate) fn captures(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.size.is_some())
            .count()
    }

    fn add_empty(&mut self, proposed_title: &str) -> Result<usize, String> {
        if self.entries.len() >= MAX_ENTRIES {
            return Err(format!("This album already has {MAX_ENTRIES} entries."));
        }
        let index = self.entries.len();
        let id = self.next_id;
        self.next_id = id
            .checked_add(1)
            .ok_or("The album has no available entry IDs.")?;
        let noun = if self.layout == Layout::Walkthrough {
            "Step"
        } else {
            "Capture"
        };
        self.entries.push(Entry {
            id,
            title: title(proposed_title, &format!("{noun} {id}")),
            note: String::new(),
            size: None,
            captured_on: None,
            captured_time: None,
            modified_at: None,
        });
        Ok(index)
    }

    fn capture_slot(&mut self, proposed_title: &str) -> Result<&mut Entry, String> {
        let index = match self.entries.iter().position(|entry| entry.size.is_none()) {
            Some(index) => index,
            None => self.add_empty(proposed_title)?,
        };
        Ok(&mut self.entries[index])
    }

    fn index(&self, id: u64) -> Result<usize, String> {
        self.entries
            .iter()
            .position(|entry| entry.id == id)
            .ok_or_else(|| "This entry is no longer in the album.".into())
    }

    fn filled(&self, id: u64) -> Result<&Entry, String> {
        let entry = &self.entries[self.index(id)?];
        if entry.size.is_none() {
            return Err("This entry is waiting for a capture.".into());
        }
        Ok(entry)
    }
}

pub(crate) struct Reader {
    pub(crate) album: Album,
    archive: ZipArchive<File>,
    version: Option<crate::image_loading::FileVersion>,
}

impl Reader {
    pub(crate) fn open(path: &Path) -> Result<Self, String> {
        let file =
            File::open(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
        // Identify the actual open file, even if a sync client replaces its path.
        let version = file
            .metadata()
            .ok()
            .and_then(|m| crate::image_loading::FileVersion::from_metadata(&m));
        let mut archive = storage::open_archive(file).map_err(|e| format!("Invalid album: {e}"))?;
        if archive.len() > MAX_ENTRIES * 2 + 1 {
            return Err("This album contains too many files.".into());
        }
        let album: Album = {
            let mut manifest = archive
                .by_name(MANIFEST)
                .map_err(|e| format!("Missing album manifest: {e}"))?;
            if manifest.size() > MAX_MANIFEST {
                return Err("The album manifest exceeds its size limit.".into());
            }
            let mut bytes = Vec::new();
            (&mut manifest)
                .take(MAX_MANIFEST + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| format!("Could not read the album manifest: {e}"))?;
            serde_json::from_slice(&bytes).map_err(|e| format!("Invalid album manifest: {e}"))?
        };
        if album.version != 1 {
            return Err(format!("Album version {} is not supported.", album.version));
        }
        let mut ids = HashSet::with_capacity(album.entries.len());
        if album.entries.len() > MAX_ENTRIES
            || album.next_id == 0
            || !valid_text(&album.title, TITLE_LIMIT)
            || !valid_text(&album.description, DESCRIPTION_LIMIT)
            || album.entries.iter().any(|entry| {
                entry.id == 0
                    || entry.id >= album.next_id
                    || !ids.insert(entry.id)
                    || !valid_text(&entry.title, TITLE_LIMIT)
                    || !valid_text(&entry.note, NOTE_LIMIT)
                    || (entry.captured_on.is_some()
                        && (entry.size.is_none() || entry.capture_date().is_none()))
                    || entry.captured_time.as_deref().is_some_and(|time| {
                        entry.size.is_none()
                            || time.len() != 8
                            || time.contains(char::is_whitespace)
                            || chrono::NaiveTime::parse_from_str(time, "%H:%M:%S").is_err()
                    })
                    || entry
                        .modified_at
                        .is_some_and(|time| entry.size.is_none() || !valid_modified_time(&time))
            })
        {
            return Err("The album contains invalid entry details.".into());
        }
        if archive.len() != album.captures() * 2 + 1 {
            return Err("The album is missing entry data or contains unexpected files.".into());
        }
        Ok(Self {
            album,
            archive,
            version,
        })
    }

    /// The editable project's size from the archive index, without reading its contents.
    pub(crate) fn project_bytes(&self, id: u64) -> Option<u64> {
        let index = self.archive.index_for_name(&project_name(id))?;
        Some(self.archive.by_index_data(index).ok()?.size())
    }

    pub(crate) fn document(&mut self, id: u64) -> Result<Document, String> {
        self.album.filled(id)?;
        let name = project_name(id);
        let bytes = self
            .archive
            .by_name(&name)
            .map_err(|e| format!("Cannot read album entry: {e}"))?
            .size();
        if bytes > document::MAX_PROJECT_BYTES {
            return Err("This album entry exceeds the 512 MiB project limit.".into());
        }
        let file = self
            .archive
            .by_name_seek(&name)
            .map_err(|e| format!("Cannot open album entry: {e}"))?;
        document::read_project_from(BufReader::new(file), bytes, document::MAX_PROJECT_BYTES)
    }

    pub(crate) fn preview(&mut self, id: u64) -> Result<RgbaImage, String> {
        self.album.filled(id)?;
        let file = self
            .archive
            .by_name(&preview_name(id))
            .map_err(|e| format!("Cannot read album preview: {e}"))?;
        if file.size() > MAX_PREVIEW {
            return Err("This album preview exceeds its size limit.".into());
        }
        let mut bytes = Vec::new();
        file.take(MAX_PREVIEW + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let mut reader =
            image::ImageReader::with_format(io::Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(PREVIEW_SIZE[0]);
        limits.max_image_height = Some(PREVIEW_SIZE[1]);
        limits.max_alloc = Some(4 * MAX_PREVIEW);
        reader.limits(limits);
        reader
            .decode()
            .map(|image| image.into_rgba8())
            .map_err(|e| e.to_string())
    }
}

fn temporary(
    parent: &Path,
    album: &mut Album,
    mut source: Option<ZipArchive<File>>,
    replacement: Option<(u64, &Document)>,
    add_projects: impl FnOnce(
        &mut Album,
        Option<&mut ZipArchive<File>>,
        &mut ZipWriter<&mut File>,
    ) -> Result<(), String>,
) -> Result<tempfile::NamedTempFile, String> {
    let (mut file, prefix) =
        storage::stage(parent, album, &mut source, replacement.map(|(id, _)| id))?;
    let mut writer = prefix.writer(file.as_file_mut())?;
    for entry in album.entries.iter().filter(|entry| entry.size.is_some()) {
        if replacement.is_some_and(|(id, _)| id == entry.id) {
            continue;
        }
        for name in [project_name(entry.id), preview_name(entry.id)] {
            if prefix.keeps(&name) {
                continue;
            }
            let entry = source
                .as_mut()
                .ok_or("The album entry has no source data.")?
                .by_name(&name)
                .map_err(|e| format!("Missing album entry {name}: {e}"))?;
            writer
                .raw_copy_file(entry)
                .map_err(|e| format!("Cannot copy album entry {name}: {e}"))?;
        }
    }
    // Keep the latest edit at the tail, independent of gallery order. Subsequent
    // autosaves can replace just this pair of files and the manifest.
    if let Some((id, document)) = replacement {
        let mut project = tempfile::tempfile().map_err(|e| e.to_string())?;
        let resolved = crate::connectors::resolved(document);
        document::write_project_to(resolved.as_ref(), &mut BufWriter::new(&mut project))?;
        project.rewind().map_err(|e| e.to_string())?;
        writer
            .start_file(project_name(id), STORED)
            .map_err(|e| e.to_string())?;
        io::copy(&mut project, &mut writer).map_err(|e| e.to_string())?;
        write_preview(&mut writer, id, document)?;
    }
    add_projects(album, source.as_mut(), &mut writer)?;
    let json = serde_json::to_vec(album).map_err(|e| e.to_string())?;
    if json.len() as u64 > MAX_MANIFEST {
        return Err("The album details exceed the supported size.".into());
    }
    writer
        .start_file(MANIFEST, STORED)
        .map_err(|e| e.to_string())?;
    writer.write_all(&json).map_err(|e| e.to_string())?;
    writer
        .finish()
        .map_err(|e| format!("Cannot finish album: {e}"))?;
    file.as_file()
        .sync_all()
        .map_err(|e| format!("Cannot flush album: {e}"))?;
    Ok(file)
}

fn write_preview(
    writer: &mut ZipWriter<&mut File>,
    id: u64,
    document: &Document,
) -> Result<(), String> {
    let preview = render::thumbnail(document, PREVIEW_SIZE[0], PREVIEW_SIZE[1])?;
    writer
        .start_file(preview_name(id), STORED)
        .map_err(|e| e.to_string())?;
    image::codecs::png::PngEncoder::new(writer)
        .write_image(
            preview.as_raw(),
            preview.width(),
            preview.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| format!("Cannot write album preview: {e}"))
}

pub(crate) fn create(
    folder: &Path,
    name: &str,
    layout: Layout,
) -> Result<(PathBuf, Album), String> {
    create_album(folder, name, layout, false)
}

pub(crate) fn create_step_recording(folder: &Path, name: &str) -> Result<PathBuf, String> {
    Ok(create_album(folder, name, Layout::Walkthrough, true)?.0)
}

fn create_album(
    folder: &Path,
    name: &str,
    layout: Layout,
    step_recording: bool,
) -> Result<(PathBuf, Album), String> {
    fs::create_dir_all(folder).map_err(|e| format!("Cannot create the album folder: {e}"))?;
    let mut album = Album {
        version: 1,
        next_id: 1,
        title: title(name, "Untitled album"),
        description: String::new(),
        layout,
        step_recording: Some(step_recording),
        entries: Vec::new(),
        moved_projects: BTreeMap::new(),
    };
    let stem = file_stem(&album.title, "Untitled album");
    let mut file = temporary(folder, &mut album, None, None, |_, _, _| Ok(()))?;
    for index in 0..10000 {
        let label = if index == 0 {
            stem.clone()
        } else {
            format!("{stem} ({index})")
        };
        let path = crate::library_files::rename_target(&folder.join("capture.bedizalbum"), &label)
            .unwrap_or_else(|_| folder.join(format!("Album-{index}.bedizalbum")));
        match file.persist_noclobber(&path) {
            Ok(_) => return Ok((path, album)),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => file = error.file,
            Err(error) => return Err(format!("Cannot create album: {}", error.error)),
        }
    }
    Err("Could not choose a unique album filename.".into())
}

fn file_stem(title: &str, fallback: &str) -> String {
    let mut stem = String::new();
    for character in title
        .chars()
        .filter(|c| !c.is_control() && !"/\\:*?\"<>|".contains(*c))
    {
        if stem.len() + character.len_utf8() > 160 {
            break;
        }
        stem.push(character);
    }
    let stem = stem.trim().trim_matches('.').trim();
    if stem.is_empty() {
        fallback.into()
    } else {
        stem.into()
    }
}

fn publish(
    path: &Path,
    mut reader: Reader,
    replacement: Option<(u64, &Document)>,
) -> Result<Album, String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let version = reader
        .version
        .ok_or("Cannot verify the open album. The file has not been changed.")?;
    let staged = temporary(
        parent,
        &mut reader.album,
        Some(reader.archive),
        replacement,
        |_, _, _| Ok(()),
    )?;
    storage::replace(staged, path, &version)?;
    Ok(reader.album)
}

#[cfg(test)]
pub(crate) fn append(
    path: &Path,
    document: &Document,
    proposed_title: &str,
    captured_on: Option<chrono::NaiveDate>,
) -> Result<Album, String> {
    append_entry(path, document, proposed_title, captured_on, None, None)
}

pub(crate) fn append_import(
    path: &Path,
    document: &Document,
    proposed_title: &str,
    captured_on: Option<chrono::NaiveDate>,
    modified: Option<SystemTime>,
) -> Result<Album, String> {
    append_entry(
        path,
        document,
        proposed_title,
        captured_on,
        crate::gallery_details::time_from_stem(proposed_title),
        modified,
    )
}

pub(crate) fn append_capture(
    path: &Path,
    document: &Document,
    at: chrono::DateTime<chrono::Local>,
) -> Result<Album, String> {
    append_entry(
        path,
        document,
        "",
        Some(at.date_naive()),
        Some(at.format("%H:%M:%S").to_string()),
        Some(at.into()),
    )
}

fn append_entry(
    path: &Path,
    document: &Document,
    proposed_title: &str,
    captured_on: Option<chrono::NaiveDate>,
    captured_time: Option<String>,
    modified: Option<SystemTime>,
) -> Result<Album, String> {
    let mut reader = Reader::open(path)?;
    let entry = reader.album.capture_slot(proposed_title)?;
    entry.size = Some(document.output_size());
    entry.captured_on = captured_on.map(|date| date.to_string());
    entry.captured_time = captured_time;
    entry.modified_at = modified.filter(valid_modified_time);
    let id = entry.id;
    publish(path, reader, Some((id, document)))
}

pub(crate) fn save_entry(path: &Path, id: u64, document: &Document) -> Result<Album, String> {
    let mut reader = Reader::open(path)?;
    reader.album.filled(id)?;
    let index = reader.album.index(id)?;
    reader.album.entries[index].size = Some(document.output_size());
    reader.album.entries[index].modified_at = Some(SystemTime::now());
    reader.album.moved_projects.remove(&id);
    publish(path, reader, Some((id, document)))
}

pub(crate) fn change(path: &Path, change: Change) -> Result<Album, String> {
    let mut reader = Reader::open(path)?;
    let album = &mut reader.album;
    match change {
        Change::Placeholder => {
            album.add_empty("")?;
        }
        Change::AlbumDetails {
            title: name,
            description,
        } => {
            album.title = title(&name, &album.title);
            album.description = description.trim().chars().take(DESCRIPTION_LIMIT).collect();
        }
        Change::Details {
            id,
            title: name,
            note,
        } => {
            let index = album.index(id)?;
            let entry = &mut album.entries[index];
            let new_title = title(&name, &entry.title);
            let new_note = note.trim().chars().take(NOTE_LIMIT).collect::<String>();
            if entry.size.is_some() && (new_title != entry.title || new_note != entry.note) {
                entry.captured_time = entry.capture_time();
                entry.modified_at = Some(SystemTime::now());
            }
            entry.title = new_title;
            entry.note = new_note;
        }
        Change::Move { id, index } => {
            let from = album.index(id)?;
            let index = index.min(album.entries.len() - 1);
            if from != index {
                let entry = album.entries.remove(from);
                album.entries.insert(index, entry);
            }
        }
        Change::Remove(expected) => {
            // The fresh archive may include changes that never passed through
            // this window, including a sync that filled a placeholder.
            let index = album.index(expected.id)?;
            if album.entries[index] != expected {
                return Err(
                    "This entry changed. Reopen the album and review it before removing it.".into(),
                );
            }
            album.entries.remove(index);
            album.moved_projects.remove(&expected.id);
        }
        Change::Layout(layout) => album.layout = layout,
    }
    publish(path, reader, None)
}

#[path = "album_move.rs"]
mod library_move;
pub(crate) use library_move::{
    MoveOutcome, MoveReceipt, move_projects, restore_projects, undo_move,
};

#[path = "album_pdf.rs"]
mod pdf;
pub(crate) use pdf::export_pdf;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{document::AnnotationKind, templates};
    use std::sync::Arc;

    fn capture(color: [u8; 4]) -> Document {
        Document {
            image: Arc::new(RgbaImage::from_pixel(48, 32, image::Rgba(color))),
            annotations: vec![],
            geometry: Default::default(),
        }
    }

    #[test]
    fn original_capture_times_survive_edits_and_legacy_title_changes() {
        use chrono::TimeZone;
        let folder = tempfile::tempdir().unwrap();
        let (path, _) = create(folder.path(), "Times", Layout::Walkthrough).unwrap();
        let at = chrono::Local
            .with_ymd_and_hms(2026, 10, 5, 14, 7, 3)
            .unwrap();
        let doc = capture([255; 4]);
        append_capture(&path, &doc, at).unwrap();
        append(&path, &doc, "090713-123456789", Some(at.date_naive())).unwrap();
        append(&path, &doc, "Unknown time", Some(at.date_naive())).unwrap();
        let before = Reader::open(&path).unwrap().album;
        assert_eq!(before.entries[0].modified_at, Some(at.into()));
        assert_eq!(before.entries[1].modified_at, None);
        assert_eq!(before.entries[1].captured_time, None);
        assert_eq!(
            before.entries[1].capture_time().as_deref(),
            Some("09:07:13")
        );
        for entry in before.entries {
            save_entry(&path, entry.id, &capture([50, 11, 128, 255])).unwrap();
            change(
                &path,
                Change::Details {
                    id: entry.id,
                    title: format!("Updated {}", entry.id),
                    note: "Edited".into(),
                },
            )
            .unwrap();
        }
        let after = Reader::open(&path).unwrap().album;
        for (entry, time) in after
            .entries
            .iter()
            .zip([Some("14:07:03"), Some("09:07:13"), None])
        {
            assert_eq!(entry.capture_date(), Some(at.date_naive()));
            assert_eq!(entry.capture_time().as_deref(), time);
        }
    }

    #[test]
    fn modification_times_belong_only_to_edited_entries() {
        let folder = tempfile::tempdir().unwrap();
        let (path, _) = create(folder.path(), "Edits", Layout::Walkthrough).unwrap();
        let original = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let doc = capture([255; 4]);
        for title in ["Image", "Title", "Note", "Unchanged"] {
            append_import(&path, &doc, title, None, Some(original)).unwrap();
        }
        let before = Reader::open(&path).unwrap().album;
        assert!(
            before
                .entries
                .iter()
                .all(|e| e.modified_at == Some(original))
        );
        save_entry(&path, 1, &capture([50, 11, 128, 255])).unwrap();
        for (id, title, note) in [
            (2, "Renamed", ""),
            (3, "Note", "Edited"),
            (4, " Unchanged ", " "),
        ] {
            change(
                &path,
                Change::Details {
                    id,
                    title: title.into(),
                    note: note.into(),
                },
            )
            .unwrap();
        }
        let edited = Reader::open(&path).unwrap().album;
        assert!(
            edited.entries[..3]
                .iter()
                .all(|e| e.modified_at.is_some_and(|t| t > original))
        );
        assert_eq!(edited.entries[3].modified_at, Some(original));
        let reordered = change(&path, Change::Move { id: 4, index: 0 }).unwrap();
        for entry in edited.entries {
            assert_eq!(
                reordered.filled(entry.id).unwrap().modified_at,
                entry.modified_at
            );
        }
    }

    #[test]
    fn unsafe_modified_dates_are_filtered_on_import_and_rejected_on_read() {
        let folder = tempfile::tempdir().unwrap();
        let (path, _) = create(folder.path(), "Dates", Layout::Walkthrough).unwrap();
        let outside_range =
            SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(253_402_300_800);
        append_import(&path, &capture([255; 4]), "", None, Some(outside_range)).unwrap();
        let mut reader = Reader::open(&path).unwrap();
        assert_eq!(reader.album.entries[0].modified_at, None);
        reader.album.entries[0].modified_at = Some(outside_range);
        publish(&path, reader, None).unwrap();
        assert!(Reader::open(&path).is_err());
    }

    #[test]
    fn invalid_capture_times_and_times_on_empty_slots_are_rejected() {
        let folder = tempfile::tempdir().unwrap();
        for (time, empty) in [("24:00:00", false), ("9:20:00", false), ("12:34:56", true)] {
            let (path, _) = create(folder.path(), "Invalid time", Layout::Walkthrough).unwrap();
            if empty {
                change(&path, Change::Placeholder).unwrap();
            } else {
                append(&path, &capture([255; 4]), "", None).unwrap();
            }
            let mut reader = Reader::open(&path).unwrap();
            reader.album.entries[0].captured_time = Some(time.into());
            publish(&path, reader, None).unwrap();
            assert!(Reader::open(&path).is_err());
        }
    }

    #[test]
    fn legacy_step_recordings_require_the_click_layers_even_in_walkthroughs() {
        let folder = tempfile::tempdir().unwrap();
        let (path, _) = create(folder.path(), "Walkthrough", Layout::Walkthrough).unwrap();
        let date = chrono::NaiveDate::from_ymd_opt(2026, 10, 5);
        let mut doc = capture([255; 4]);
        let mut marker = templates::annotation(AnnotationKind::Step, [4., 2., 20., 20.]);
        marker.step_number = 1;
        marker.layer.name = "Click 1".into();
        doc.annotations.push(marker);
        append(&path, &doc, "Step 1", date).unwrap();
        let mut reader = Reader::open(&path).unwrap();
        reader.album.step_recording = None;
        publish(&path, reader, None).unwrap();
        assert_eq!(step_recording_title(&path), None);

        let mut ring = templates::annotation(AnnotationKind::Ellipse, [24., 2., 20., 20.]);
        ring.layer.name = "Click highlight".into();
        doc.annotations.push(ring);
        doc.annotations[0].step_number = 2;
        doc.annotations[0].layer.name = "Click 2".into();
        append(&path, &doc, "Renamed step", date).unwrap();
        assert_eq!(step_recording_title(&path).as_deref(), Some("Walkthrough"));

        // A manually created album stays ordinary even if a step is copied into it.
        let mut reader = Reader::open(&path).unwrap();
        reader.album.step_recording = Some(false);
        publish(&path, reader, None).unwrap();
        assert_eq!(step_recording_title(&path), None);
    }

    #[test]
    fn step_recording_identity_survives_edits_without_listing_empty_albums() {
        let folder = tempfile::tempdir().unwrap();
        let path = create_step_recording(folder.path(), "Original").unwrap();
        assert_eq!(step_recording_title(&path), None);
        append(&path, &capture([255; 4]), "First", None).unwrap();
        change(&path, Change::Layout(Layout::Storyboard)).unwrap();
        change(
            &path,
            Change::AlbumDetails {
                title: "Renamed".into(),
                description: String::new(),
            },
        )
        .unwrap();
        save_entry(&path, 1, &capture([1; 4])).unwrap();
        assert_eq!(step_recording_title(&path).as_deref(), Some("Renamed"));
        let entry = Reader::open(&path).unwrap().album.entries.remove(0);
        change(&path, Change::Remove(entry)).unwrap();
        assert_eq!(step_recording_title(&path), None);
    }

    #[test]
    fn suspended_album_stays_out_of_ready_destinations_until_reconfirmed() {
        let mut prefs = CapturePreferences::default();
        let path = Path::new("missing/Notes.bedizalbum");
        assert!(prefs.set_ready(path, "Notes", true));
        assert!(prefs.choose(Some(path)));
        assert!(prefs.disconnected(path));
        assert!(!prefs.disconnected(path));
        let mut prefs: CapturePreferences =
            serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(prefs.ready(path), Some(false));
        assert_eq!(prefs.destinations().count(), 0);
        assert!(prefs.needs_confirmation(path));
        assert!(prefs.set_ready(path, "Notes", true));
        assert!(!prefs.needs_confirmation(path));
        assert_eq!(prefs.destinations().count(), 1);
        assert_eq!(prefs.selected(), Some((path, "Notes")));
    }

    #[test]
    fn capture_destinations_keep_selection_and_independent_pause_state_across_restart() {
        let mut preferences = CapturePreferences::default();
        let paths = (0..=MAX_READY_ALBUMS)
            .map(|index| PathBuf::from(format!("Album {index}.bedizalbum")))
            .collect::<Vec<_>>();
        let first = &paths[0];
        let second = &paths[1];
        let extra = &paths[MAX_READY_ALBUMS];
        for path in &paths[..MAX_READY_ALBUMS] {
            assert!(preferences.set_ready(path, "Ready album", true));
        }
        assert!(!preferences.set_ready(extra, "Extra", true));
        assert!(!preferences.choose(Some(extra)));
        assert!(preferences.choose(Some(first)));
        assert!(preferences.set_ready(second, "Paused album", false));
        assert_eq!(preferences.selected().unwrap().0, first);
        assert!(preferences.set_ready(extra, "Extra", true));

        let bytes = serde_json::to_vec(&preferences).unwrap();
        let mut restored: CapturePreferences = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored.ready(second), Some(false));
        assert_eq!(restored.selected(), Some((first.as_path(), "Ready album")));
        assert!(!restored.set_ready(second, "Paused album", true));
        assert!(restored.set_ready(first, "Ready album", false));
        assert!(restored.selected().is_none());
        assert!(restored.set_ready(second, "Resumed album", true));
        assert!(restored.choose(Some(second)));
        let moved = PathBuf::from("Moved album.bedizalbum");
        restored.remap(|path| {
            if path == second {
                *path = moved.clone();
            }
        });
        assert_eq!(
            restored.selected(),
            Some((moved.as_path(), "Resumed album"))
        );
        restored.forget(std::slice::from_ref(&moved));
        assert!(restored.selected().is_none());
        assert_eq!(restored.ready(extra), Some(true));
    }

    #[test]
    fn collection_fills_placeholders_and_keeps_entries_editable_in_one_file() {
        let temp = tempfile::tempdir().unwrap();
        let (path, _) = create(temp.path(), "Başlangıç", Layout::Walkthrough).unwrap();
        let placeholder = change(&path, Change::Placeholder).unwrap().entries[0].id;
        change(
            &path,
            Change::Details {
                id: placeholder,
                title: "İlk adım".into(),
                note: "Ekranı açın".into(),
            },
        )
        .unwrap();
        let red = capture([240, 31, 30, 255]);
        let blue = capture([30, 61, 244, 255]);
        let first = append(&path, &red, "", None).unwrap();
        assert_eq!(first.entries[0].title, "İlk adım");
        assert_eq!(first.entries[0].note, "Ekranı açın");
        let second = append(&path, &blue, "", None).unwrap().entries[1].id;
        change(
            &path,
            Change::Move {
                id: second,
                index: 0,
            },
        )
        .unwrap();

        let mut annotated = red.clone();
        let mut label = templates::annotation(AnnotationKind::Text, [5., 5., 38., 22.]);
        label.text = "Done".into();
        label.font_size = 14.;
        annotated.annotations.push(label);
        save_entry(&path, placeholder, &annotated).unwrap();

        let mut reopened = Reader::open(&path).unwrap();
        assert_eq!(reopened.album.captures(), 2);
        assert_eq!(reopened.album.entries[0].id, second);
        assert_eq!(reopened.document(second).unwrap().image, blue.image);
        assert_eq!(
            reopened.document(placeholder).unwrap().edit_state(),
            annotated.edit_state()
        );
        assert_eq!(
            reopened.preview(second).unwrap().get_pixel(0, 0).0,
            [30, 61, 244, 255]
        );
        let library = crate::library::scan(temp.path()).unwrap();
        assert_eq!(library.entries.len(), 1);
        assert_eq!(library.entries[0].kind, crate::library::EntryKind::Album);
    }

    #[test]
    fn project_bytes_matches_the_standalone_project_and_skips_empty_entries() {
        let folder = tempfile::tempdir().unwrap();
        let (path, _) = create(folder.path(), "Sizes", Layout::Walkthrough).unwrap();
        let doc = capture([240, 31, 30, 255]);
        let id = append(&path, &doc, "", None).unwrap().entries[0].id;
        let empty = change(&path, Change::Placeholder).unwrap().entries[1].id;
        let mut project = io::Cursor::new(Vec::new());
        document::write_project_to(&doc, &mut project).unwrap();

        let reader = Reader::open(&path).unwrap();
        assert_eq!(
            reader.project_bytes(id),
            Some(project.get_ref().len() as u64)
        );
        assert_eq!(reader.project_bytes(empty), None);
        assert_eq!(reader.project_bytes(u64::MAX), None);
    }

    #[test]
    fn failed_entry_write_preserves_the_published_album() {
        let temp = tempfile::tempdir().unwrap();
        let (path, _) = create(temp.path(), "Failure", Layout::Walkthrough).unwrap();
        append(&path, &capture([255; 4]), "", None).unwrap();
        let before = fs::read(&path).unwrap();
        let mut invalid = capture([0; 4]);
        invalid.image = Arc::new(RgbaImage::new(0, 0));
        assert!(append(&path, &invalid, "", None).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn contact_sheet_export_creates_another_page_when_the_first_is_full() {
        let temp = tempfile::tempdir().unwrap();
        let (path, _) = create(temp.path(), "Field notes", Layout::ContactSheet).unwrap();
        for _ in 0..5 {
            append(&path, &capture([86, 150, 174, 255]), "", None).unwrap();
        }
        let pdf = temp.path().join("Field notes.pdf");
        export_pdf(&path, &pdf).unwrap();
        let bytes = fs::read(pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(
            bytes
                .windows(b"/Count 2".len())
                .any(|chunk| chunk == b"/Count 2")
        );
        assert_eq!(Reader::open(&path).unwrap().album.captures(), 5);
    }

    #[test]
    fn new_layouts_paginate_and_keep_existing_album_entries() {
        let temp = tempfile::tempdir().unwrap();
        let (path, _) = create(temp.path(), "Release notes", Layout::Walkthrough).unwrap();
        let image = capture([86, 150, 174, 255]);
        let id = append(&path, &image, "Original capture", None)
            .unwrap()
            .entries[0]
            .id;
        for _ in 1..7 {
            change(&path, Change::Placeholder).unwrap();
        }
        for (layout, pages, landscape) in [
            (Layout::FieldNotes, 4, false),
            (Layout::Comparison, 4, true),
            (Layout::Storyboard, 2, true),
        ] {
            change(&path, Change::Layout(layout)).unwrap();
            let mut reader = Reader::open(&path).unwrap();
            assert_eq!(reader.album.layout, layout);
            assert_eq!(reader.album.entries.len(), 7);
            assert_eq!(reader.album.entries[0].title, "Original capture");
            assert_eq!(reader.document(id).unwrap().image, image.image);

            let pdf = temp.path().join("Album.pdf");
            export_pdf(&path, &pdf).unwrap();
            let bytes = fs::read(pdf).unwrap();
            let page_count = format!("/Count {pages}");
            assert!(
                bytes
                    .windows(page_count.len())
                    .any(|chunk| chunk == page_count.as_bytes())
            );
            let media_box = String::from_utf8_lossy(&bytes)
                .lines()
                .find(|line| line.contains("/MediaBox"))
                .unwrap()
                .split_once('[')
                .unwrap()
                .1
                .trim_end_matches(']')
                .split_whitespace()
                .map(|coordinate| coordinate.parse::<f32>().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(media_box[2] > media_box[3], landscape);
        }
    }
}
