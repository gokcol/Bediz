//! On-demand, local search. Only visible flattened pixels reach OCR.
//! Normalized search text is bounded, session-only and can be cleared in Settings.
use super::*;
#[path = "discovery/cards.rs"]
mod cards;
use crate::{
    album,
    library::{self, EntryKind, GalleryView},
};
use image::RgbaImage;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    path: PathBuf,
    entry: Option<u64>,
    label: String,
    date: Option<chrono::NaiveDate>,
    modified: Option<std::time::SystemTime>,
}

impl Item {
    fn pixels(&self) -> Result<RgbaImage, String> {
        match self.entry {
            Some(id) => render::flatten_owned(album::Reader::open(&self.path)?.document(id)?),
            None => library::visible_pixels(&self.path),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Fingerprint {
    size: (u32, u32),
    pixels: u64,
    edges: u64,
    means: [u8; 3],
}
impl Fingerprint {
    fn new(image: &RgbaImage) -> Self {
        let mut hash = DefaultHasher::new();
        image.as_raw().hash(&mut hash);
        let mini = image::imageops::thumbnail(image, 9, 8);
        let mut edges = 0u64;
        let mut sum = [0u32; 3];
        for (x, y, p) in mini.enumerate_pixels() {
            for c in 0..3 {
                sum[c] += u32::from(p[c]);
            }
            if x < 8 {
                let luma = |p: &image::Rgba<u8>| {
                    u32::from(p[0]) * 3 + u32::from(p[1]) * 6 + u32::from(p[2])
                };
                edges = (edges << 1) | u64::from(luma(p) > luma(mini.get_pixel(x + 1, y)));
            }
        }
        Self {
            size: image.dimensions(),
            pixels: hash.finish(),
            edges,
            means: sum.map(|n| (n / 72) as u8),
        }
    }
    fn similar(self, other: Self) -> bool {
        let aspect = |f: Self| f.size.0 as f32 / f.size.1 as f32;
        (aspect(self) / aspect(other) - 1.).abs() < 0.02
            && (self.edges ^ other.edges).count_ones() <= 4
            && self
                .means
                .into_iter()
                .zip(other.means)
                .all(|(a, b)| a.abs_diff(b) <= 6)
    }
}

// Retain compact hashes only. Check both the file version and the entry
// identity, since a single album contains many independent images.
type CacheKey = (PathBuf, Option<u64>);
type FileVersion = crate::image_loading::FileVersion;
type TextIndex = crate::session_cache::Cache<String, 4096, { 4 * 1024 * 1024 }>;
const MAX_FINGERPRINTS: usize = 4096;

#[derive(Default)]
struct Fingerprints {
    entries: HashMap<CacheKey, (FileVersion, Fingerprint)>,
    order: std::collections::VecDeque<CacheKey>,
}
impl Fingerprints {
    fn get_or_compute(cache: &std::sync::Mutex<Self>, item: &Item) -> Result<Fingerprint, String> {
        let version = FileVersion::read(&item.path);
        let key = (item.path.clone(), item.entry);
        if let Some(version) = &version
            && let Ok(cache) = cache.lock()
            && let Some((saved, fp)) = cache.entries.get(&key)
            && saved == version
        {
            return Ok(*fp);
        }
        // Never hold the cache lock while loading, flattening or hashing an image.
        let fp = Fingerprint::new(&item.pixels()?);
        if let Some(version) = version
            && FileVersion::read(&item.path).as_ref() == Some(&version)
            && let Ok(mut cache) = cache.lock()
            && cache.entries.insert(key.clone(), (version, fp)).is_none()
        {
            cache.order.push_back(key);
            if cache.entries.len() > MAX_FINGERPRINTS
                && let Some(key) = cache.order.pop_front()
            {
                cache.entries.remove(&key);
            }
        }
        Ok(fp)
    }
}

#[derive(Default)]
struct Matches {
    exact: HashMap<((u32, u32), u64), usize>,
    // Five disjoint bands: any pair differing by <=4 bits shares at least one.
    bands: HashMap<(usize, u16), Vec<usize>>,
    images: Vec<(Fingerprint, Item)>,
}
impl Matches {
    fn add(&mut self, item: Item, fp: Fingerprint) -> Option<(Item, bool)> {
        let key = (fp.size, fp.pixels);
        if let Some(&id) = self.exact.get(&key) {
            return Some((self.images[id].1.clone(), true));
        }
        let id = self.images.len();
        let mut similar = None;
        for band in 0..5 {
            let list = self
                .bands
                .entry((band, ((fp.edges >> (13 * band)) & 8191) as u16))
                .or_default();
            if similar.is_none() {
                similar = list.iter().rev().take(128).find_map(|&i| {
                    fp.similar(self.images[i].0)
                        .then(|| (self.images[i].1.clone(), false))
                });
            }
            list.push(id);
        }
        self.images.push((fp, item));
        self.exact.insert(key, id);
        similar
    }
}
fn fold(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace("i\u{307}", "i")
}
enum Progress {
    Total(usize),
    Scanned(Result<Option<Box<Hit>>, String>),
    Error(String),
}
struct Snippet {
    before: String,
    term: String,
    after: String,
}
impl Snippet {
    // Keep a short context only. Never slice the original OCR text at
    // offsets from the folded string, which may have a different byte count.
    #[cfg(test)]
    fn find(text: &str, query: &str) -> Option<Self> {
        Self::in_index(&fold(text), query)
    }
    fn in_index(text: &str, query: &str) -> Option<Self> {
        if query.is_empty() {
            return None;
        }
        let (prefix, suffix) = text.split_once(query)?;
        let start = prefix.char_indices().rev().nth(13).map_or(0, |(i, _)| i);
        let end = suffix
            .char_indices()
            .nth(62)
            .map_or(suffix.len(), |(i, _)| i);
        Some(Self {
            before: format!("{}{}", if start > 0 { "…" } else { "" }, &prefix[start..]),
            term: query.to_owned(),
            after: format!(
                "{}{}",
                &suffix[..end],
                if end < suffix.len() { "…" } else { "" }
            ),
        })
    }
}
struct Hit {
    snippet: Option<Snippet>,
    item: Item,
    paired: Option<(Item, bool)>,
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Order {
    #[default]
    Newest,
    Oldest,
    Name,
    ReverseName,
    Location,
}

impl Order {
    fn label(self, albums: bool) -> &'static str {
        match self {
            Self::Newest => "Newest first",
            Self::Oldest => "Oldest first",
            Self::Name => "Name A–Z",
            Self::ReverseName => "Name Z–A",
            Self::Location if albums => "Album",
            Self::Location => "Folder",
        }
    }

    fn apply(self, hits: &mut [Hit]) {
        use std::cmp::Reverse;
        // Sort by the first capture shown. Keep each duplicate pair together.
        match self {
            Self::Newest | Self::Oldest => hits.sort_by(|a, b| {
                let key = |item: &Item| (item.date, item.modified, item.entry);
                let (a, b) = (&a.item, &b.item);
                a.date
                    .is_none()
                    .cmp(&b.date.is_none())
                    .then_with(|| {
                        let order = key(a).cmp(&key(b));
                        if self == Self::Newest {
                            order.reverse()
                        } else {
                            order
                        }
                    })
                    .then_with(|| a.label.cmp(&b.label))
            }),
            Self::Name => hits.sort_by_cached_key(|h| fold(h.item.title())),
            Self::ReverseName => hits.sort_by_cached_key(|h| Reverse(fold(h.item.title()))),
            Self::Location => {
                hits.sort_by_cached_key(|h| (fold(h.item.origin()), fold(h.item.title())))
            }
        }
    }
}

fn items(
    root: PathBuf,
    albums: bool,
    current: Option<PathBuf>,
    tx: &mpsc::SyncSender<Progress>,
    cancel: &AtomicBool,
) -> Result<Vec<Item>, String> {
    let mut paths = Vec::new();
    let mut result = Vec::new();
    if let Some(path) = current {
        paths.push(path);
    } else {
        let index = library::scan(&root)?;
        for msg in index.warnings {
            let _ = tx.send(Progress::Error(msg));
        }
        for e in index.entries {
            match e.kind {
                EntryKind::Album if albums => paths.push(e.path),
                // Library shows editable projects. Imported PNGs and exports
                // may include content hidden or cropped out of a project.
                EntryKind::Project if !albums => {
                    let label = e
                        .path
                        .strip_prefix(&root)
                        .unwrap_or(&e.path)
                        .display()
                        .to_string();
                    result.push(Item {
                        path: e.path,
                        entry: None,
                        date: Some(e.date),
                        modified: e.modified,
                        label,
                    });
                }
                _ => {}
            }
        }
    }
    for path in paths {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        match album::Reader::open(&path) {
            Ok(reader) => {
                for entry in reader.album.entries.iter().filter(|e| e.size.is_some()) {
                    let label = format!("{} / {} · #{}", reader.album.title, entry.title, entry.id);
                    result.push(Item {
                        path: path.clone(),
                        entry: Some(entry.id),
                        date: entry.capture_date(),
                        modified: None,
                        label,
                    });
                }
            }
            Err(e) => {
                let _ = tx.send(Progress::Error(e));
            }
        }
    }
    Ok(result)
}

struct Comparison {
    items: [Item; 2],
    textures: Vec<egui::TextureHandle>,
    pending: mpsc::Receiver<Result<RgbaImage, String>>,
    error: Option<String>,
}

impl Comparison {
    fn load(items: [Item; 2]) -> Self {
        let (tx, pending) = mpsc::sync_channel(2);
        let pair = items.clone();
        std::thread::spawn(move || {
            for item in pair {
                let result = item.pixels().map(|image| {
                    let scale = (480. / image.width() as f32)
                        .min(288. / image.height() as f32)
                        .min(1.);
                    image::imageops::thumbnail(
                        &image,
                        (scale * image.width() as f32).round().max(1.) as u32,
                        (scale * image.height() as f32).round().max(1.) as u32,
                    )
                });
                let failed = result.is_err();
                if tx.send(result).is_err() || failed {
                    break;
                }
            }
        });
        Self {
            items,
            pending,
            textures: vec![],
            error: None,
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, pick: &mut Option<Item>) {
        while self.textures.len() < 2 && self.error.is_none() {
            match self.pending.try_recv() {
                Ok(Ok(image)) => {
                    self.textures
                        .push(load_texture(ui.ctx(), "duplicate-review", &image))
                }
                Ok(Err(e)) => self.error = Some(e),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("Preview interrupted".into())
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx().request_repaint_after(Duration::from_millis(50));
                    return;
                }
            }
        }
        if let Some(e) = &self.error {
            ui.label(e);
            return;
        }
        ui.columns(2, |columns| {
            for (i, ui) in columns.iter_mut().enumerate() {
                let texture = &self.textures[i];
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 140.),
                    egui::Sense::click(),
                );
                let size = texture.size_vec2();
                let ratio = (rect.width() / size.x).min(rect.height() / size.y);
                ui.painter().image(
                    texture.id(),
                    Rect::from_center_size(rect.center(), size * ratio),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::WHITE,
                );
                if response.on_hover_text(&self.items[i].label).clicked()
                    || ui
                        .add(egui::Button::new(&self.items[i].label).truncate())
                        .clicked()
                {
                    *pick = Some(self.items[i].clone());
                }
            }
        });
    }
}

#[derive(Default)]
pub(super) struct Search {
    pub open: bool,
    duplicates: bool,
    query: String,
    pending: Option<mpsc::Receiver<Progress>>,
    cancel: Arc<AtomicBool>,
    comparison: Option<Comparison>,
    hits: Vec<Hit>,
    total: Option<usize>,
    scanned: usize,
    skipped: usize,
    error: Option<String>,
    stopped: bool,
    focus: bool,
    generation: u64,
    order: Order,
    view: GalleryView,
    previews: Option<cards::Previews>,
    fingerprints: Arc<std::sync::Mutex<Fingerprints>>,
    index: Arc<std::sync::Mutex<TextIndex>>,
}
impl Drop for Search {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl Search {
    pub(super) fn index_settings(&mut self, ui: &mut egui::Ui) {
        let count = self.index.lock().unwrap_or_else(|e| e.into_inner()).len();
        ui.horizontal_wrapped(|ui| {
            let count_text = match count {
                0 => "No indexed captures".to_owned(),
                1 => "1 indexed capture".to_owned(),
                n => format!("{n} indexed captures"),
            };
            ui.weak(count_text);
            ui.add_enabled_ui(count != 0, |ui| {
                if dialogs::secondary(ui, "Clear search index", Icon::Trash).clicked() {
                    self.clear_index();
                }
            });
        });
        ui.small("Search reuses text from unchanged captures in memory until you clear it or quit Bediz.");
    }
    pub(super) fn clear_index(&mut self) {
        // Swap ownership so an older, canceled OCR job cannot repopulate this index.
        self.index = Default::default();
    }
    fn reset(&mut self) {
        let fingerprints = self.fingerprints.clone();
        let index = self.index.clone();
        *self = Self::default();
        self.fingerprints = fingerprints;
        self.index = index;
    }
    pub fn begin(&mut self, duplicates: bool) {
        self.reset();
        self.open = true;
        self.duplicates = duplicates;
        self.focus = !duplicates;
    }
    fn sort_results(&mut self) {
        self.order.apply(&mut self.hits);
        self.generation = self.generation.wrapping_add(1);
    }
    fn clear_results(&mut self) {
        self.hits.clear();
        self.previews = None;
        self.comparison = None;
        self.total = None;
        self.scanned = 0;
        self.skipped = 0;
        self.error = None;
        self.stopped = false;
        self.generation = self.generation.wrapping_add(1);
    }
    fn start(&mut self, root: PathBuf, albums: bool, current: Option<PathBuf>) {
        let (tx, rx) = mpsc::sync_channel(24);
        self.pending = Some(rx);
        self.clear_results();
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let query = (!self.duplicates).then(|| fold(&self.query));
        let index = self.index.clone();
        let fingerprints = self.fingerprints.clone();
        std::thread::spawn(move || {
            let entries = match items(root, albums, current, &tx, &cancel) {
                Ok(list) => list,
                Err(e) => {
                    let _ = tx.send(Progress::Error(e));
                    return;
                }
            };
            if tx.send(Progress::Total(entries.len())).is_err() {
                return;
            }
            let mut seen = Matches::default();
            for (position, item) in entries.into_iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let result = if let Some(query) = &query {
                    TextIndex::get_or_build(&index, &item.path, item.entry, || {
                        let text =
                            crate::ocr::recognize_cancellable(item.pixels()?, cancel.clone())?;
                        let normalized = fold(&text);
                        let cost = normalized.capacity();
                        Ok((normalized, cost))
                    })
                    .map(|text| {
                        Snippet::in_index(&text, query).map(|snippet| Hit {
                            item,
                            paired: None,
                            snippet: Some(snippet),
                        })
                    })
                } else {
                    // Avoid evicting every earlier result on each sequential
                    // pass through a collection larger than the cache.
                    let fp = if position < MAX_FINGERPRINTS {
                        Fingerprints::get_or_compute(&fingerprints, &item)
                    } else {
                        item.pixels().map(|pixels| Fingerprint::new(&pixels))
                    };
                    fp.map(|fp| {
                        seen.add(item.clone(), fp).map(|pair| Hit {
                            item,
                            paired: Some(pair),
                            snippet: None,
                        })
                    })
                };
                if tx
                    .send(Progress::Scanned(result.map(|hit| hit.map(Box::new))))
                    .is_err()
                {
                    break;
                }
            }
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.pending else {
            return;
        };
        for _ in 0..64 {
            match rx.try_recv() {
                Ok(Progress::Total(total)) => self.total = Some(total),
                Ok(Progress::Error(e)) => {
                    self.skipped += 1;
                    self.error = Some(e);
                }
                Ok(Progress::Scanned(result)) => {
                    self.scanned += 1;
                    match result {
                        Ok(Some(hit)) => self.hits.push(*hit),
                        Ok(None) => {}
                        Err(e) => {
                            self.skipped += 1;
                            self.error = Some(e);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.sort_results();
                    return;
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

impl MyImageApp {
    pub(super) fn discovery_ui(&mut self, ctx: &egui::Context) {
        let state = &mut self.discovery;
        if !state.open {
            return;
        }
        state.poll(ctx);
        let mut pick = None;
        let current = (self.view == View::Album)
            .then(|| self.albums.path().map(PathBuf::from))
            .flatten();
        let albums = matches!(self.view, View::Albums | View::Album);
        let scope = if current.is_some() {
            "This album"
        } else if albums {
            "All albums"
        } else {
            "Library projects"
        };
        let mut open = true;
        let dialog = Dialog::new("Find in captures", scope, Icon::Search, 632.).modal_closable(
            ctx,
            egui::Id::new("find-captures"),
            &mut open,
            |ui| {
                if let Some(pair) = &mut state.comparison {
                    if dialogs::secondary(ui, "Back to matches", Icon::Back).clicked() {
                        state.comparison = None;
                    } else {
                        pair.show(ui, &mut pick);
                        ui.weak("Choose an image to open it. Both originals are unchanged.");
                    }
                    return;
                }
                let busy = state.pending.is_some();
                let mut go = false;
                let mut stop = false;
                let p = appearance::palette(ui.ctx());
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if appearance::segmented(
                            ui,
                            "search-method",
                            &mut state.duplicates,
                            &[
                                (
                                    false,
                                    "Search inside",
                                    Some(Icon::Scan),
                                    "Find words in a screenshot",
                                ),
                                (
                                    true,
                                    "Find duplicates",
                                    Some(Icon::Copy),
                                    "Review matching and similar images",
                                ),
                            ],
                        ) {
                            state.clear_results();
                        }
                    });
                    if ui.available_size_before_wrap().x > 130. {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::new(126., 24.), egui::Sense::hover());
                        appearance::icon(
                            ui.painter(),
                            r.left_center() + Vec2::new(12., 0.),
                            Icon::Shield,
                            p.highlight(),
                            15.,
                        );
                        ui.painter().text(
                            r.left_center() + Vec2::new(25., 0.),
                            egui::Align2::LEFT_CENTER,
                            "On this device",
                            egui::FontId::proportional(12.),
                            p.muted,
                        );
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if state.duplicates {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    "Compare visible pixels. No files will be removed.",
                                )
                                .color(p.muted)
                                .size(13.),
                            )
                            .wrap(),
                        );
                    } else {
                        let width = (ui.available_width() - 138.).max(96.);
                        let input = ui.add_enabled(
                            !busy,
                            egui::TextEdit::singleline(&mut state.query)
                                .char_limit(160)
                                .hint_text("Words in a screenshot…")
                                .desired_width(width)
                                .margin(egui::Margin::symmetric(10, 8)),
                        );
                        if std::mem::take(&mut state.focus) {
                            input.request_focus();
                        }
                        if input.changed() {
                            state.clear_results();
                        }
                        go = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    }
                    if busy {
                        stop = dialogs::secondary(ui, "Stop", Icon::Stop).clicked();
                    } else {
                        let enabled = state.duplicates || !state.query.trim().is_empty();
                        ui.add_enabled_ui(enabled, |ui| {
                            if dialogs::primary(
                                ui,
                                if state.duplicates {
                                    "Compare"
                                } else {
                                    "Search"
                                },
                                if state.duplicates {
                                    Icon::Copy
                                } else {
                                    Icon::Search
                                },
                            )
                            .clicked()
                                || go
                            {
                                state.start(self.settings.output_dir.clone(), albums, current);
                            }
                        });
                    }
                });
                if stop {
                    state.cancel.store(true, Ordering::Relaxed);
                    state.pending = None;
                    state.stopped = true;
                    state.sort_results();
                }
                let busy = state.pending.is_some();
                if let Some(total) = state.total {
                    let count = state.hits.len();
                    let unit = match (state.duplicates, count == 1) {
                        (true, true) => "pair",
                        (true, false) => "pairs",
                        (false, true) => "match",
                        (false, false) => "matches",
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{count} {unit}"))
                                .font(appearance::heading(ctx, 13.))
                                .color(p.ink),
                        );
                        if busy {
                            ui.spinner();
                        }
                        ui.small(format!(
                            "{} / {total} checked{}",
                            state.scanned,
                            if state.stopped { " · stopped" } else { "" }
                        ));
                        if busy && total > 0 && ui.available_size_before_wrap().x >= 196. {
                            ui.add(
                                egui::ProgressBar::new(state.scanned as f32 / total as f32)
                                    .desired_width(112.)
                                    .desired_height(5.)
                                    .fill(p.highlight()),
                            );
                        }
                        if !state.hits.is_empty() {
                            cards::controls(ui, state, albums);
                        }
                    });
                    if !busy && !state.stopped && state.hits.is_empty() && state.skipped == 0 {
                        cards::empty(ui, state.duplicates);
                    }
                } else if busy {
                    ui.spinner();
                }
                if let Some(error) = &state.error {
                    ui.small(format!("{} skipped · {error}", state.skipped));
                }
                if !state.hits.is_empty() {
                    if state.view == GalleryView::Grid {
                        state
                            .previews
                            .get_or_insert_with(|| {
                                cards::Previews::new(ctx, self.library.thumbnails.clone())
                            })
                            .poll(ctx);
                    } else {
                        state.previews = None;
                    }
                    let row_height = if state.view == GalleryView::Grid {
                        94.
                    } else {
                        48.
                    };
                    let height = (ctx.content_rect().height() - 272.).clamp(105., 394.);
                    egui::ScrollArea::vertical()
                        .id_salt(("capture-results", state.generation))
                        .max_height(height)
                        .auto_shrink([false, true])
                        .show_rows(ui, row_height, state.hits.len(), |ui, rows| {
                            ui.set_width((ui.available_width() - 10.).max(150.));
                            for i in rows {
                                if let Some(action) = cards::row(
                                    ui,
                                    state.previews.as_mut(),
                                    &state.hits[i],
                                    row_height,
                                ) {
                                    match action {
                                        cards::Action::Open(item) => pick = Some(item),
                                        cards::Action::Compare(pair) => {
                                            state.comparison = Some(Comparison::load(pair))
                                        }
                                    }
                                }
                            }
                        });
                }
            },
        );
        if !open || dialog.should_close() || pick.is_some() {
            state.reset();
        }
        if let Some(item) = pick {
            if let Some(id) = item.entry {
                self.open_album_entry(ctx, item.path, id);
            } else {
                self.open_path(ctx, item.path, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeat_search_reuses_text_and_clear_detaches_inflight_workers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.myimage");
        let mut search = Search::default();
        // A cache miss on this fixture would fail before reaching system OCR.
        std::fs::write(&path, b"fixture").unwrap();
        TextIndex::get_or_build(&search.index, &path, None, || {
            Ok(("annual report".to_owned(), 13))
        })
        .unwrap();
        for query in ["Annual", "report"] {
            search.begin(false);
            search.query = query.to_string();
            search.start(dir.path().to_path_buf(), false, None);
            let ctx = egui::Context::default();
            let start = std::time::Instant::now();
            while search.pending.is_some() {
                search.poll(&ctx);
                assert!(start.elapsed().as_secs() < 5);
                std::thread::yield_now();
            }
            assert_eq!(search.hits.len(), 1, "{:?}", search.error);
            search.reset();
        }
        let previous = search.index.clone();
        search.clear_index();
        assert_eq!(previous.lock().unwrap().len(), 1);
        assert_eq!(search.index.lock().unwrap().len(), 0);
    }

    #[test]
    fn fingerprint_cache_survives_search_dialog_and_invalidates_changed_projects() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cached.myimage");
        let item = Item {
            path: path.clone(),
            entry: None,
            label: "Test".into(),
            date: None,
            modified: None,
        };
        let mut state = Search::default();
        let mut doc = Document {
            image: Arc::new(RgbaImage::from_pixel(60, 40, image::Rgba([255; 4]))),
            annotations: vec![],
            geometry: Default::default(),
        };
        document::save_project(&doc, &path).unwrap();
        let fp = Fingerprints::get_or_compute(&state.fingerprints, &item).unwrap();
        state.reset();
        state.begin(true);
        assert_eq!(state.fingerprints.lock().unwrap().entries.len(), 1);
        assert_eq!(
            fp.pixels,
            Fingerprints::get_or_compute(&state.fingerprints, &item)
                .unwrap()
                .pixels
        );
        doc.image = Arc::new(RgbaImage::from_pixel(91, 70, image::Rgba([0; 4])));
        document::save_project(&doc, &path).unwrap();
        let next = Fingerprints::get_or_compute(&state.fingerprints, &item).unwrap();
        assert_ne!(next.pixels, fp.pixels);
        assert_eq!(next.size, (91, 70));
        assert_eq!(state.fingerprints.lock().unwrap().order.len(), 1);
    }

    #[test]
    fn duplicate_scan_respects_library_and_album_scope_without_removing_either_copy() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        let image = RgbaImage::from_pixel(80, 40, image::Rgba([10, 20, 30, 255]));
        let path = album::create(&folder.join("Albums"), "Demo", album::Layout::Walkthrough)
            .unwrap()
            .0;
        for title in ["One", "Two"] {
            image.save(folder.join(format!("{title}.png"))).unwrap();
            let doc = Document {
                image: Arc::new(image.clone()),
                annotations: vec![],
                geometry: Default::default(),
            };
            document::save_project(&doc, &folder.join(format!("{title}.myimage"))).unwrap();
            album::append(&path, &doc, title, None).unwrap();
        }
        for (albums, current) in [(false, None), (true, None), (true, Some(path.clone()))] {
            let mut state = Search::default();
            state.begin(true);
            state.start(folder.into(), albums, current);
            let ctx = egui::Context::default();
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while state.pending.is_some() {
                assert!(std::time::Instant::now() < deadline);
                state.poll(&ctx);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(state.total, Some(2), "{:?}", state.error);
            assert_eq!(state.fingerprints.lock().unwrap().entries.len(), 2);
            assert_eq!(state.hits.len(), 1);
            let hit = &state.hits[0];
            let (other, exact) = hit.paired.as_ref().unwrap();
            assert!(*exact);
            assert_eq!(hit.item.entry.is_some(), albums);
            assert_ne!(other.label, hit.item.label);
            let pair = Comparison::load([other.clone(), hit.item.clone()]);
            for _ in 0..2 {
                assert_eq!(
                    pair.pending
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap()
                        .unwrap(),
                    image
                );
            }
        }
        assert_eq!(album::Reader::open(&path).unwrap().album.entries.len(), 2);
        assert!(folder.join("One.png").exists() && folder.join("Two.png").exists());
    }

    #[test]
    fn result_controls_fit_the_dialog_in_both_views() {
        let ctx = egui::Context::default();
        for width in [320., 390., 604.] {
            for view in [GalleryView::Grid, GalleryView::List] {
                let mut state = Search::default();
                state.begin(false);
                state.view = view;
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 400.))),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            let row = ui.horizontal_wrapped(|ui| {
                                ui.label("127 matches");
                                ui.small("204 / 204 checked");
                                cards::controls(ui, &mut state, false);
                            });
                            assert!(
                                row.response.rect.width() <= width + 1.,
                                "{:?}",
                                row.response.rect
                            );
                        });
                });
            }
        }
    }

    #[test]
    fn result_order_uses_capture_metadata_and_keeps_pairs_together() {
        let item = |name: &str, id: u64, day: u32| Item {
            path: "demo.bedizalbum".into(),
            label: name.to_string(),
            entry: Some(id),
            date: chrono::NaiveDate::from_ymd_opt(2026, 12, day),
            modified: None,
        };
        let other = item("A / Second", 4, 9);
        let mut hits = [
            item("Z / apple", 1, 10),
            item("B / Coconut", 2, 11),
            item("C / Banana", 3, 0),
        ]
        .map(|item| Hit {
            paired: (item.entry == Some(2)).then_some((other.clone(), true)),
            item,
            snippet: None,
        });
        assert_eq!(Search::default().view, GalleryView::Grid);
        for (order, expected) in [
            (Order::Newest, [2, 1, 3]),
            (Order::Oldest, [1, 2, 3]),
            (Order::Name, [1, 3, 2]),
            (Order::ReverseName, [2, 3, 1]),
            (Order::Location, [2, 3, 1]),
        ] {
            order.apply(&mut hits);
            assert_eq!(hits.each_ref().map(|h| h.item.entry.unwrap()), expected);
            let paired = hits.iter().find(|h| h.item.entry == Some(2)).unwrap();
            assert_eq!(paired.paired.as_ref().unwrap().0, other);
        }
    }

    #[test]
    fn snippet_handles_turkish_and_truncates_long_context() {
        let sample = format!("{} İSTANBUL \n Test {}", "ş".repeat(250), "猫".repeat(200));
        let hit = Snippet::find(&sample, "istanbul test").unwrap();
        assert!(hit.before.starts_with('…') && hit.after.ends_with('…'));
        assert!(hit.before.chars().count() <= 15 && hit.after.chars().count() <= 63);
        assert_eq!(hit.term, "istanbul test");
        assert!(Snippet::find("abc", "xyz").is_none());
    }

    #[test]
    fn identical_renderings_and_minor_edits_are_distinct_from_unrelated_captures() {
        let mut m = Matches::default();
        let mut a = RgbaImage::from_pixel(100, 100, image::Rgba([70, 40, 10, 255]));
        let item = Item {
            path: "test".into(),
            entry: None,
            label: "image".into(),
            date: None,
            modified: None,
        };
        let fp = Fingerprint::new(&a);
        assert!(m.add(item.clone(), fp).is_none());
        assert!(m.add(item.clone(), fp).unwrap().1);
        a.put_pixel(1, 1, image::Rgba([255; 4]));
        assert!(!m.add(item.clone(), Fingerprint::new(&a)).unwrap().1);
        assert!(
            m.add(item, Fingerprint::new(&RgbaImage::new(100, 100)))
                .is_none()
        );
        assert_eq!(fold("İSTANBUL\n Test"), "istanbul test");
    }
}
