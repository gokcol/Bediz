//! On-demand, local search. Only visible flattened pixels reach OCR.
//! The worker returns matches and small fingerprints, never a full text index.
use super::*;
use crate::{
    album,
    library::{self, EntryKind},
};
use image::RgbaImage;
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};

#[derive(Clone, Debug)]
struct Item {
    path: PathBuf,
    entry: Option<u64>,
    label: String,
}

impl Item {
    fn pixels(&self) -> Result<RgbaImage, String> {
        match self.entry {
            Some(id) => render::flatten(&album::Reader::open(&self.path)?.document(id)?),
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
    Scanned(Result<Option<Hit>, String>),
    Error(String),
}
struct Hit {
    item: Item,
    paired: Option<(Item, bool)>,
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
                EntryKind::Image | EntryKind::Project if !albums => {
                    let label = e
                        .path
                        .strip_prefix(&root)
                        .unwrap_or(&e.path)
                        .display()
                        .to_string();
                    result.push(Item {
                        path: e.path,
                        entry: None,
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
    summary: String,
}
impl Drop for Search {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl Search {
    pub fn begin(&mut self, duplicates: bool) {
        *self = Self::default();
        self.open = true;
        self.duplicates = duplicates;
    }
    fn start(&mut self, root: PathBuf, albums: bool, current: Option<PathBuf>) {
        let (tx, rx) = mpsc::sync_channel(24);
        self.pending = Some(rx);
        self.hits.clear();
        self.comparison = None;
        self.total = None;
        self.scanned = 0;
        self.skipped = 0;
        self.error = None;
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let query = (!self.duplicates).then(|| fold(&self.query));
        self.summary = query.as_ref().map_or_else(
            || "Duplicate review".into(),
            |q| format!("Text matches for “{q}”"),
        );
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
            for item in entries {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let result = item.pixels().and_then(|pixels| {
                    if let Some(query) = &query {
                        let text = crate::ocr::recognize_cancellable(pixels, cancel.clone())?;
                        Ok(fold(&text)
                            .contains(query)
                            .then_some(Hit { item, paired: None }))
                    } else {
                        Ok(seen
                            .add(item.clone(), Fingerprint::new(&pixels))
                            .map(|pair| Hit {
                                item,
                                paired: Some(pair),
                            }))
                    }
                });
                if tx.send(Progress::Scanned(result)).is_err() {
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
                        Ok(Some(hit)) => self.hits.push(hit),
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
            "Library images and projects"
        };
        let mut open = true;
        let dialog = Dialog::new("Find in captures", scope, Icon::Search, 540.).modal_closable(ctx, egui::Id::new("find-captures"), &mut open, |ui| {
            if let Some(pair) = &mut state.comparison {
                if dialogs::secondary(ui, "Back to matches", Icon::List).clicked() {
                    state.comparison = None;
                } else {
                    pair.show(ui, &mut pick);
                    ui.weak("Choose an image to open it. Both originals are unchanged.");
                }
                return;
            }
            let busy = state.pending.is_some();
            let mut go = false;
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut state.duplicates, false, "Search inside");
                    ui.selectable_value(&mut state.duplicates, true, "Find duplicates");
                });
                if state.duplicates {
                    ui.weak("Compare rendered images locally. Review possible matches before removing anything. No files are changed.");
                } else {
                    ui.weak("Read visible text on this device. OCR results are discarded on close.");
                    let input = ui.add(egui::TextEdit::singleline(&mut state.query).hint_text("Words in a screenshot…").desired_width(f32::INFINITY));
                    go = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                }
            });
            ui.horizontal(|ui| {
                if busy {
                    ui.spinner();
                    if dialogs::secondary(ui, "Stop", Icon::Stop).clicked() {
                        state.cancel.store(true, Ordering::Relaxed);
                        state.pending = None;
                        state.summary.push_str(" · stopped");
                    }
                } else {
                    let enabled = state.duplicates || !state.query.trim().is_empty();
                    if enabled && (dialogs::primary(ui, if state.duplicates { "Compare" } else { "Search" }, Icon::Search).clicked() || go) {
                        state.start(self.settings.output_dir.clone(), albums, current);
                    }
                }
                if let Some(total) = state.total {
                    ui.label(format!("{} / {total} checked · {} matches", state.scanned, state.hits.len()));
                }
            });
            if let Some(error) = &state.error {
                ui.small(format!("{} skipped · {error}", state.skipped));
            }
            if !state.summary.is_empty() {
                ui.separator();
                ui.strong(&state.summary);
            }
            let row_height = if state.hits.first().is_some_and(|h| h.paired.is_some()) { 88. } else { 34. };
            egui::ScrollArea::vertical().max_height(278.).show_rows(ui, row_height, state.hits.len(), |ui, rows| {
                for i in rows {
                    let hit = &state.hits[i];
                    ui.push_id(i, |ui| {
                        if let Some((other, exact)) = &hit.paired {
                            ui.horizontal(|ui| {
                                ui.small(if *exact { "Matching pixels" } else { "Similar · check visually" });
                                if ui.small_button("Compare side by side").clicked() {
                                    state.comparison = Some(Comparison::load([other.clone(), hit.item.clone()]));
                                }
                            });
                            if ui.add(egui::Button::new(&other.label).truncate()).clicked() {
                                pick = Some(other.clone());
                            }
                        }
                        if ui.add(egui::Button::new(&hit.item.label).truncate()).clicked() {
                            pick = Some(hit.item.clone());
                        }
                    });
                }
            });
        });
        if !open || dialog.should_close() || pick.is_some() {
            *state = Search::default();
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
    fn identical_renderings_and_minor_edits_are_distinct_from_unrelated_captures() {
        let mut m = Matches::default();
        let mut a = RgbaImage::from_pixel(100, 100, image::Rgba([70, 40, 10, 255]));
        let item = Item {
            path: "test".into(),
            entry: None,
            label: "image".into(),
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
