use crate::gallery_details::clipped_label;
use crate::tooltip::TooltipExt as _;
use crate::{
    appearance,
    library::{self, EntryKind, LibraryEntry, LibraryIndex, LibraryLayout},
};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Stroke, Vec2};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
};

const MAX_PENDING: usize = 16;
const MAX_TEXTURES: usize = 128;
const MAX_TEXTURE_BYTES: usize = 32 * 1024 * 1024;
const MAX_REPLIES_PER_FRAME: usize = 2;
#[path = "library_organizer.rs"]
mod organizer;
pub(crate) use organizer::{Organizer, SmartAlbum};
#[path = "library_actions.rs"]
mod actions;
#[path = "album_browser.rs"]
mod albums;
pub(crate) use albums::AlbumAction;
#[path = "album_picker.rs"]
mod picker;
pub(crate) use picker::{MovePicker, PickerAction};
#[path = "library_availability.rs"]
mod availability;
#[path = "library_browser.rs"]
mod browser;
#[path = "library_desk.rs"]
mod desk;
#[path = "library_gallery.rs"]
mod gallery;
#[path = "quick_peek.rs"]
mod quick_peek;
#[path = "library_selection.rs"]
mod selection;
#[path = "recent_strip.rs"]
mod strip;
#[path = "thumbnail_zoom.rs"]
mod thumbnail_zoom;
use browser::{Collection, Location};
use selection::FileSelection;

pub enum LibraryAction {
    Open(PathBuf),
    Copy(PathBuf),
    Storage,
    Trash(Vec<PathBuf>),
    ReviewTrash(PathBuf),
    MoveToAlbum(Vec<PathBuf>),
    Duplicate(Vec<PathBuf>),
    Rename(PathBuf),
    Info(PathBuf),
    Reveal(PathBuf),
    RevealLibrary(PathBuf),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DateFilter {
    #[default]
    All,
    Year(i32),
    Month(i32, u32),
    Day(NaiveDate),
}

impl DateFilter {
    fn includes(self, date: NaiveDate) -> bool {
        match self {
            Self::All => true,
            Self::Year(year) => date.year() == year,
            Self::Month(year, month) => date.year() == year && date.month() == month,
            Self::Day(day) => date == day,
        }
    }
}

type Calendar = BTreeMap<i32, BTreeMap<u32, BTreeMap<NaiveDate, usize>>>;

// A dense viewport can show hundreds of projects. Keep enough texture slots
// for the visible cards and a batch of in-flight requests, within the same
// byte budget. Use discrete resolutions so the slider can move smoothly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PreviewBudget(u32);

impl Default for PreviewBudget {
    fn default() -> Self {
        Self(384)
    }
}

impl PreviewBudget {
    fn for_visible(count: usize) -> Self {
        let pixels = (MAX_TEXTURE_BYTES / 4) / count.saturating_add(MAX_PENDING);
        // The source thumbnails fit a 3:2 box. Round down to a multiple of
        // 24 so both dimensions remain integral and resizing is infrequent.
        let width = (pixels * 3 / 2).isqrt() / 24 * 24;
        Self((width as u32).clamp(24, Self::default().0))
    }

    fn slots(self) -> usize {
        let bytes = (self.0 * (self.0 * 2 / 3) * 4) as usize;
        (MAX_TEXTURE_BYTES / bytes).max(MAX_TEXTURES)
    }

    fn prepare(self, mut thumbnail: library::Thumbnail) -> PreparedThumbnail {
        let (width, height) = (self.0, self.0 * 2 / 3);
        if thumbnail.image.width() > width || thumbnail.image.height() > height {
            thumbnail.image = library::fit_image(&thumbnail.image, width, height);
        }
        thumbnail.into()
    }
}

enum Request {
    Scan(u64, PathBuf),
    CheckPaths(u64, availability::WatchSet, Vec<PathBuf>),
    Recheck(u64),
    AlbumTitles(u64, Vec<PathBuf>),
    Thumbnail(u64, LibraryEntry, PreviewBudget),
    DeskPreview(u64, LibraryEntry),
}

enum Reply {
    Scan(u64, Result<LibraryIndex, String>),
    Missing(u64, Vec<PathBuf>, Vec<PathBuf>),
    AlbumTitles(u64, Vec<(PathBuf, Option<String>)>),
    Thumbnail(
        u64,
        PathBuf,
        PreviewBudget,
        Result<PreparedThumbnail, String>,
    ),
    DeskPreview(u64, PathBuf, Result<PreparedThumbnail, String>),
}

struct PreparedThumbnail {
    image: egui::ColorImage,
    original_size: [u32; 2],
    album: Option<library::AlbumSummary>,
}

impl From<library::Thumbnail> for PreparedThumbnail {
    fn from(thumbnail: library::Thumbnail) -> Self {
        Self {
            image: crate::image_loading::color_image(&thumbnail.image),
            original_size: thumbnail.original_size,
            album: thumbnail.album,
        }
    }
}

struct Worker {
    requests: SyncSender<Request>,
    replies: Receiver<Reply>,
}

// A save triggers a rescan. Reuse both positive and negative results for
// unchanged albums so we don't reopen every archive for each new screenshot.
type StepTitles = crate::session_cache::Cache<Option<String>, 1024, { 512 * 1024 }>;

fn identify_walkthroughs(
    entries: &mut [LibraryEntry],
    cache: &std::sync::Mutex<StepTitles>,
    cancelled: impl Fn() -> bool,
) {
    for entry in entries.iter_mut().filter(|e| e.kind == EntryKind::Album) {
        if cancelled() {
            break;
        }
        let title = StepTitles::get_or_build(cache, &entry.path, None, || {
            let title = crate::album::step_recording_title(&entry.path);
            let cost = title.as_ref().map_or(0, String::capacity);
            Ok((title, cost))
        });
        if let Ok(title) = title
            && let Some(title) = title.as_ref()
        {
            entry.kind = EntryKind::StepRecording;
            entry.name.clone_from(title);
        }
    }
}

impl Worker {
    fn start(
        ctx: egui::Context,
        generation: Arc<AtomicU64>,
        thumbnails: library::Thumbnails,
    ) -> Result<Self, String> {
        let (requests, receive) = mpsc::sync_channel(MAX_PENDING + 1);
        let (send, replies) = mpsc::channel();
        std::thread::Builder::new()
            .name("myimage-library".into())
            .spawn(move || {
                let mut watch = availability::Watched::default();
                let step_titles = std::sync::Mutex::new(StepTitles::default());
                let mut decoded = 0u64;
                while let Some(request) = watch.next(&receive) {
                    let version = match &request {
                        Request::Scan(version, _)
                        | Request::AlbumTitles(version, _)
                        | Request::Thumbnail(version, _, _)
                        | Request::DeskPreview(version, _)
                        | Request::Recheck(version)
                        | Request::CheckPaths(version, _, _) => *version,
                    };
                    if version != generation.load(Ordering::Relaxed) {
                        continue;
                    }
                    let reply = match request {
                        Request::AlbumTitles(version, paths) => Reply::AlbumTitles(
                            version,
                            paths
                                .into_iter()
                                .take_while(|_| version == generation.load(Ordering::Relaxed))
                                .map(|path| {
                                    let title = crate::album::Reader::open(&path)
                                        .ok()
                                        .map(|reader| reader.album.title);
                                    (path, title)
                                })
                                .collect(),
                        ),
                        Request::CheckPaths(version, group, paths) => {
                            Reply::missing(version, watch.replace(version, group, paths))
                        }
                        Request::Recheck(version) => {
                            // Use the existing background file check after large thumbnail batches.
                            if decoded >= 16 * 1024 * 1024 {
                                crate::session_cache::release_unused();
                                decoded = 0;
                            }
                            Reply::missing(version, watch.check())
                        }
                        Request::Scan(version, root) => Reply::Scan(
                            version,
                            library::scan(&root).map(|mut index| {
                                identify_walkthroughs(&mut index.entries, &step_titles, || {
                                    version != generation.load(Ordering::Relaxed)
                                });
                                index
                            }),
                        ),
                        Request::Thumbnail(version, entry, budget) => {
                            let result = if entry.kind == EntryKind::Project {
                                thumbnails.project_counted(&entry.path, &mut decoded)
                            } else {
                                library::thumbnail(&entry)
                            }
                            .map(|thumbnail| budget.prepare(thumbnail));
                            if result.is_err() && crate::library_files::is_missing(&entry.path) {
                                Reply::missing(version, vec![entry.path])
                            } else {
                                Reply::Thumbnail(version, entry.path, budget, result)
                            }
                        }
                        Request::DeskPreview(version, entry) => Reply::DeskPreview(
                            version,
                            entry.path.clone(),
                            desk::prepare_preview(&entry),
                        ),
                    };
                    if matches!(&reply, Reply::Missing(_, paths, _) if paths.is_empty()) {
                        continue;
                    }
                    if version == generation.load(Ordering::Relaxed) {
                        if send.send(reply).is_err() {
                            break;
                        }
                        // The worker wakes the UI only when there is new information.
                        ctx.request_repaint();
                    }
                }
            })
            .map_err(|error| format!("Could not start the library worker: {error}"))?;
        Ok(Self { requests, replies })
    }
}

enum Preview {
    Ready {
        texture: egui::TextureHandle,
        original_size: [u32; 2],
        album: Option<library::AlbumSummary>,
    },
    Failed(String),
}

struct CachedPreview {
    budget: PreviewBudget,
    preview: Preview,
    bytes: usize,
    used: u64,
}

pub(crate) struct RecentDrag(pub PathBuf);

// Membership and sort order are independent of the current search or day.
// Only store a second copy of names which need case folding or a time alias.
struct BrowseIndex {
    collection: Collection,
    sort: library::SortBy,
    descending: bool,
    order: Vec<usize>,
    names: Vec<Option<Box<str>>>,
}

impl BrowseIndex {
    fn new(
        entries: &[LibraryEntry],
        collection: Collection,
        prefs: &library::BrowserPreferences,
    ) -> Self {
        let today = chrono::Local::now().date_naive();
        let rule = collection.rule(prefs);
        let mut order: Vec<_> = entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                rule.map_or_else(
                    || collection.includes(e, prefs),
                    |r| r.matches(e, prefs, today),
                )
                .then_some(i)
            })
            .collect();
        library::sort_entries(entries, &mut order, prefs.sort, prefs.descending);
        // Stable grouping keeps the requested order inside each day.
        order.sort_by(|&a, &b| {
            let dates = entries[a].date.cmp(&entries[b].date);
            if prefs.descending {
                dates.reverse()
            } else {
                dates
            }
        });
        Self {
            collection,
            sort: prefs.sort,
            descending: prefs.descending,
            order,
            names: Vec::new(),
        }
    }

    fn filter(
        &mut self,
        entries: &[LibraryEntry],
        date: DateFilter,
        search: &str,
        out: &mut Vec<usize>,
    ) {
        let query = search.trim().to_lowercase();
        if !query.is_empty() && self.names.is_empty() {
            self.names = self
                .order
                .iter()
                .map(|&i| {
                    let entry = &entries[i];
                    let name = &entry.name;
                    if entry.kind == EntryKind::StepRecording {
                        // A walkthrough can be renamed independently of its file.
                        let file = entry.path.file_name().unwrap_or_default().to_string_lossy();
                        Some(format!("{name}\0{file}").to_lowercase().into_boxed_str())
                    } else if let Some(time) = capture_time(name) {
                        // NUL cannot occur in a filename. Don't join matches across aliases.
                        Some(format!("{}\0{time}", name.to_lowercase()).into_boxed_str())
                    } else if name.is_ascii() && !name.bytes().any(|c| c.is_ascii_uppercase()) {
                        None
                    } else {
                        Some(name.to_lowercase().into_boxed_str())
                    }
                })
                .collect();
        }
        out.clear();
        out.extend(self.order.iter().enumerate().filter_map(|(pos, &i)| {
            let entry = &entries[i];
            (date.includes(entry.date)
                && (query.is_empty()
                    || self.names[pos]
                        .as_deref()
                        .unwrap_or(&entry.name)
                        .contains(&query)))
            .then_some(i)
        }));
    }
}

pub struct LibraryPanel {
    pub(crate) organizer: Option<Organizer>,
    smart_day: Option<NaiveDate>,
    storage_usage: Option<organizer::Usage>,
    pub(crate) thumbnails: library::Thumbnails,
    album_index: Option<albums::AlbumIndex>,
    root: Option<PathBuf>,
    preferences: library::BrowserPreferences,
    preferences_dirty: bool,
    thumbnail_zoom: thumbnail_zoom::Gesture,
    collection: Collection,
    back: Vec<Location>,
    forward: Vec<Location>,
    generation: Arc<AtomicU64>,
    worker: Option<Worker>,
    needs_scan: bool,
    scanning: bool,
    entries: Vec<LibraryEntry>,
    calendar: Calendar,
    browse_index: Option<BrowseIndex>,
    collection_counts: Option<browser::CollectionCounts>,
    filter: DateFilter,
    search: String,
    filtered: Vec<usize>,
    gallery: Option<(gallery::Geometry, gallery::Gallery)>,
    collapsed_days: HashSet<NaiveDate>,
    filter_dirty: bool,
    reset_scroll: bool,
    selection: FileSelection,
    marquee: Option<selection::Marquee>,
    recent_selection: FileSelection,
    recent_scroll_to: Option<PathBuf>,
    recent_filter: strip::Filter,
    peek: quick_peek::QuickPeek,
    peek_hover: Option<Rect>,
    peek_target: Option<PathBuf>,
    pending: HashSet<PathBuf>,
    outdated_previews: HashSet<PathBuf>,
    preserve_scan_scroll: bool,
    checked_paths: availability::Snapshots,
    missing_paths: HashSet<PathBuf>,
    offline_albums: HashSet<PathBuf>,
    // Keep searched names independently of texture eviction. None records an
    // unreadable manifest so a bad album cannot keep the worker busy forever.
    album_titles: HashMap<PathBuf, Option<String>>,
    reading_album_titles: bool,
    previews: HashMap<PathBuf, CachedPreview>,
    preview_budget: PreviewBudget,
    desk: desk::DeskPreview,
    preview_bytes: usize,
    frame: u64,
    error: Option<String>,
    warnings: Vec<String>,
}

impl Default for LibraryPanel {
    fn default() -> Self {
        Self {
            thumbnails: Default::default(),
            organizer: None,
            smart_day: None,
            storage_usage: None,
            album_index: None,
            root: None,
            preferences: Default::default(),
            preferences_dirty: false,
            thumbnail_zoom: Default::default(),
            collection: Collection::All,
            back: Vec::new(),
            forward: Vec::new(),
            generation: Arc::new(AtomicU64::new(0)),
            worker: None,
            needs_scan: true,
            scanning: false,
            entries: Vec::new(),
            calendar: Calendar::new(),
            browse_index: None,
            collection_counts: None,
            filter: DateFilter::All,
            search: String::new(),
            filtered: Vec::new(),
            gallery: None,
            collapsed_days: HashSet::new(),
            filter_dirty: true,
            reset_scroll: true,
            selection: FileSelection::default(),
            marquee: None,
            recent_selection: FileSelection::default(),
            recent_scroll_to: None,
            recent_filter: Default::default(),
            peek: Default::default(),
            peek_hover: None,
            peek_target: None,
            pending: HashSet::new(),
            outdated_previews: HashSet::new(),
            preserve_scan_scroll: false,
            checked_paths: Default::default(),
            missing_paths: HashSet::new(),
            offline_albums: HashSet::new(),
            album_titles: HashMap::new(),
            reading_album_titles: false,
            previews: HashMap::new(),
            preview_budget: PreviewBudget::default(),
            desk: Default::default(),
            preview_bytes: 0,
            frame: 0,
            error: None,
            warnings: Vec::new(),
        }
    }
}

impl Drop for LibraryPanel {
    fn drop(&mut self) {
        // Cancel queued work before the sender and receiver disconnect.
        self.generation.fetch_add(1, Ordering::Relaxed);
    }
}

impl LibraryPanel {
    #[cfg(test)]
    pub(crate) fn showcase_filter(&mut self, query: &str, selected: Option<PathBuf>) {
        self.search = query.into();
        self.filter_dirty = true;
        self.selection.set_group(selected, true);
    }

    pub(crate) fn set_day_style(&mut self, style: library::DayStyle) {
        if self.preferences.day_style != style {
            self.cancel_marquee();
            self.preferences.day_style = style;
            self.preferences_dirty = true;
        }
    }

    pub(crate) fn set_layout(&mut self, layout: LibraryLayout) {
        if self.preferences.layout != layout {
            self.cancel_marquee();
            self.preferences.layout = layout;
            self.selection.order_changed();
            self.preferences_dirty = true;
            self.desk.clear();
        }
    }

    pub(crate) fn clear_desk_preview(&mut self) {
        self.desk.clear();
        self.preview_budget = PreviewBudget::default();
    }

    pub fn recents_have_focus(&self, ctx: &egui::Context) -> bool {
        self.recent_selection
            .focus
            .is_some_and(|id| ctx.memory(|memory| memory.has_focus(id)))
    }

    pub fn navigate_recent_to(&mut self, path: PathBuf) {
        self.recent_selection.click(&path, &[], false, false);
        self.recent_scroll_to = Some(path);
    }

    // The prefetcher only needs the neighbors of the active project. Share the
    // strip's borrowed order so it doesn't rebuild 24 entries and their names.
    pub(crate) fn recent_order<'a>(
        &'a self,
        paths: &'a [PathBuf],
    ) -> impl Iterator<Item = &'a PathBuf> {
        let mut seen = HashSet::with_capacity(24);
        let explicit = paths.iter().take(24).filter(|path| {
            crate::project_store::is_project(path)
                || library::is_recording(path)
                || crate::album::is_album(path)
        });
        let scanned = self
            .entries
            .iter()
            .map(|entry| &entry.path)
            .filter(|path| crate::project_store::is_project(path));
        explicit
            .chain(scanned)
            .filter(move |&path| {
                !self.preferences.hidden_recents.contains(path)
                    && !self.missing_paths.contains(path)
                    && seen.insert(path)
            })
            .take(24)
    }

    pub fn recent_paths(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        self.recent_order(paths).cloned().collect()
    }

    pub fn recents_header(
        &mut self,
        ui: &mut egui::Ui,
        open: &mut bool,
        enabled: bool,
        keep_appearance: bool,
        image_controls: impl FnOnce(&mut egui::Ui),
    ) -> Option<LibraryAction> {
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = Vec2::new(5., 2.);
            ui.spacing_mut().interact_size.y = 22.;
            let label = if *open {
                "Hide recents"
            } else {
                "Show recents"
            };
            let p = appearance::palette(ui.ctx());
            let show_title = ui.available_width() >= 700.;
            let (rect, toggle) = ui.allocate_exact_size(
                Vec2::new(if show_title { 86. } else { 28. }, 24.),
                egui::Sense::click(),
            );
            if toggle.hovered() || toggle.has_focus() {
                ui.painter().rect_filled(rect, 6, p.cream);
            }
            if show_title {
                ui.painter().text(
                    rect.left_center() + Vec2::new(25., 0.),
                    egui::Align2::LEFT_CENTER,
                    "Recents",
                    appearance::heading(ui.ctx(), 13.),
                    p.ink,
                );
            }
            toggle.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), *open, label)
            });
            let center = rect.left_center() + Vec2::new(14., 0.);
            let points = if *open {
                [
                    center + Vec2::new(-4., -2.),
                    center + Vec2::new(0., 2.),
                    center + Vec2::new(4., -2.),
                ]
            } else {
                [
                    center + Vec2::new(-2., -4.),
                    center + Vec2::new(2., 0.),
                    center + Vec2::new(-2., 4.),
                ]
            };
            ui.painter().add(egui::Shape::line(
                points.to_vec(),
                Stroke::new(1.8_f32, p.highlight()),
            ));
            if toggle
                .hover_hint(label)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                *open = !*open;
            }
            let count = self.recent_selection.paths.len();
            if *open && count > 0 {
                ui.small(format!("{count} selected"))
                    .hover_hint("Press Esc to clear the selection");
                appearance::input_scope(ui, enabled, keep_appearance, |ui| {
                    chosen =
                        Self::move_button(ui, &self.recent_selection, ui.available_width() >= 900.);
                    if appearance::icon_button(
                        ui,
                        "Move selected files to Trash…",
                        appearance::Icon::Trash,
                    )
                    .clicked()
                    {
                        chosen = Some(LibraryAction::Trash(self.recent_selection.list()));
                    }
                });
            }
            ui.add_space(10.);
            image_controls(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if appearance::icon_button(ui, "Refresh recents", appearance::Icon::Refresh)
                    .clicked()
                {
                    self.refresh();
                }
                if *open {
                    appearance::input_scope(ui, enabled, keep_appearance, |ui| {
                        self.strip_filters(ui);
                    });
                }
            });
        });
        chosen
    }

    pub fn recents_ui(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        paths: &[PathBuf],
        active: Option<&Path>,
        dirty: bool,
    ) -> Option<LibraryAction> {
        // Keep the strip stable while a file operation owns it. A background
        // missing-file reply must not remove the active item before Trash
        // uses its position to choose the next thumbnail.
        if ui.is_enabled() {
            self.update_index(ui.ctx(), root);
        }
        let order = self.visible_recents(paths);
        if ui.is_enabled() {
            self.schedule_check(ui.ctx(), availability::WatchSet::Recents, &order);
        }
        self.recent_selection.retain(&order);
        // A context menu can close while drawing a thumbnail. That Esc
        // belongs to the menu, even if it is closed by the end of the row.
        let menu_was_open = egui::Popup::is_any_open(ui.ctx());
        let mut chosen = None;
        egui::ScrollArea::horizontal()
            .id_salt(("recent-captures-strip", self.recent_filter))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    if order.is_empty() {
                        self.empty_strip(ui);
                    }
                    for path in &order {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(100., 64.), if matches!(library::entry_kind(path),Some(library::EntryKind::Image | library::EntryKind::Project)) {
                                egui::Sense::click_and_drag()
                            } else { egui::Sense::click() });
                        if response.drag_started_by(egui::PointerButton::Primary) {
                            egui::DragAndDrop::set_payload(ui.ctx(), RecentDrag(path.clone()));
                        }
                        if response.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        }
                        if self.recent_scroll_to.as_ref() == Some(path) && ui.is_enabled() {
                            ui.scroll_to_rect(rect, None);
                            // We handled the arrow. Cancel egui's deferred focus
                            // jump, including on the first key from the canvas.
                            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                            response.request_focus();
                            self.recent_selection.focus = Some(response.id);
                            self.recent_scroll_to = None;
                        }
                        ui.memory_mut(|memory| {
                            memory.set_focus_lock_filter(
                                response.id,
                                egui::EventFilter {
                                    horizontal_arrows: true,
                                    escape: !self.recent_selection.paths.is_empty(),
                                    ..Default::default()
                                },
                            )
                        });
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let is_active = active == Some(path.as_path());
                        let peeking = self.peek_at(&response, path);
                        let normal_click = self.item_interaction(ui, &response, path, true, &order);
                        let selected = self.recent_selection.paths.contains(path);
                        if normal_click && !is_active {
                            chosen = Some(LibraryAction::Open(path.clone()));
                        }
                        let recording = library::is_recording(path);
                        if !ui.input(|i| i.modifiers.ctrl) {
                            response.context_menu(|ui| {
                                if let Some(a) = self.file_menu(ui, path, true) {
                                    chosen = Some(a);
                                }
                            });
                        }
                        let filename = path.file_name().unwrap_or_default().to_string_lossy();
                        let name = self
                            .album_summary(path)
                            .map_or(filename.as_ref(), |album| album.title.as_str());
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                ui.is_enabled(),
                                selected,
                                name,
                            )
                        });
                        let p = appearance::palette(ui.ctx());
                        ui.painter().rect_filled(
                            rect,
                            7,
                            if selected || response.hovered() {
                                p.cream
                            } else {
                                p.base
                            },
                        );
                        let image_rect = Rect::from_min_max(
                            rect.min + Vec2::splat(3.),
                            rect.max - Vec2::new(3., 16.),
                        );
                        if ui.is_enabled() {
                            self.request_preview_with(path, || LibraryEntry {
                                path: path.clone(),
                                name: filename.clone().into_owned(),
                                date: chrono::Local::now().date_naive(),
                                kind: library::entry_kind(path).expect("validated recent"),
                                modified: None,
                                created: None,
                                bytes: 0,
                            });
                        }
                        if let Some(cache) = self.previews.get_mut(path) {
                            cache.used = self.frame;
                            match &cache.preview {
                                Preview::Ready { texture, .. } => {
                                    let size = texture.size_vec2();
                                    let factor = (image_rect.width() / size.x)
                                        .min(image_rect.height() / size.y);
                                    let fitted_rect =
                                        Rect::from_center_size(image_rect.center(), size * factor);
                                    let painter = ui
                                        .painter()
                                        .with_clip_rect(fitted_rect.intersect(ui.clip_rect()));
                                    crate::editor::paint_checkerboard(&painter, fitted_rect);
                                    painter.image(
                                        texture.id(),
                                        fitted_rect,
                                        Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                                        Color32::WHITE,
                                    );
                                }
                                Preview::Failed(_) => {
                                    ui.painter().text(
                                        image_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "Unavailable",
                                        FontId::proportional(10.),
                                        appearance::palette(ui.ctx()).muted,
                                    );
                                }
                            }
                        } else {
                            appearance::icon(
                                ui.painter(),
                                image_rect.center(),
                                appearance::Icon::View,
                                appearance::palette(ui.ctx()).muted,
                                20.,
                            );
                        }
                        if recording {
                            let corner = image_rect.right_bottom() - Vec2::splat(3.);
                            let badge = Rect::from_min_max(corner - Vec2::new(31., 16.), corner);
                            ui.painter()
                                .rect_filled(badge, 4., Color32::from_black_alpha(182));
                            ui.painter().text(
                                badge.center(),
                                egui::Align2::CENTER_CENTER,
                                if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mov")) { "MOV" } else { "MP4" },
                                FontId::proportional(9.),
                                Color32::WHITE,
                            );
                        }
                        if selected || is_active {
                            ui.painter().rect_stroke(
                                rect,
                                7,
                                Stroke::new(if is_active { 2. } else { 1.5_f32 }, p.highlight()),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let label = if is_active && dirty {
                            "Unsaved changes".into()
                        } else {
                            self.album_summary(path)
                                .map_or_else(|| capture_time(&filename).unwrap_or_else(||filename.into_owned()), |album| album.title.clone())
                        };
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            label,
                            FontId::proportional(11.),
                            appearance::palette(ui.ctx()).ink,
                        );
                        job.wrap.max_width = rect.width() - 8.;
                        job.wrap.max_rows = 1;
                        let galley = ui.painter().layout_job(job);
                        ui.painter().galley(
                            egui::pos2(
                                rect.center().x - galley.size().x * 0.5,
                                rect.bottom() - 14.,
                            ),
                            galley,
                            appearance::palette(ui.ctx()).ink,
                        );
                        if is_active {
                            ui.painter().circle_filled(
                                rect.right_top() + Vec2::new(-7., 7.),
                                3.,
                                appearance::palette(ui.ctx()).accent,
                            );
                        }
                        if !peeking {
                            response.hover_hint(format!(
                                "{}\nHold Space for Quick Peek\nCtrl/⌘-click to select · Shift+←/→ for a range\nRight-click for actions",
                                path.display()
                            ));
                        }
                    }
                });
            });
        if !menu_was_open && let Some(paths) = self.recent_selection.keyboard(ui, &order) {
            chosen = Some(LibraryAction::Trash(paths));
        }
        chosen
    }
    fn update_index(&mut self, ctx: &egui::Context, root: &Path) {
        if self.root.as_deref() != Some(root) {
            self.refresh();
            self.root = Some(root.to_owned());
            self.reset_location();
        }
        self.frame = self.frame.wrapping_add(1);
        self.receive(ctx);
        self.request_scan(ctx, root);
    }

    fn album_summary(&self, path: &Path) -> Option<&library::AlbumSummary> {
        match &self.previews.get(path)?.preview {
            Preview::Ready { album, .. } => album.as_ref(),
            Preview::Failed(_) => None,
        }
    }

    // Search also covers albums that have never scrolled into view. Let
    // visible thumbnails run between small batches of manifest-only reads.
    fn request_album_titles(&mut self, entries: &[LibraryEntry]) -> bool {
        if self.scanning || self.needs_scan || self.reading_album_titles {
            return true;
        }
        let Some(worker) = &self.worker else {
            return false;
        };
        let mut paths = Vec::new();
        let mut waiting_for_cover = false;
        for entry in entries {
            let path = &entry.path;
            if !entry.kind.is_album()
                || self.album_titles.contains_key(path)
                || self.missing_paths.contains(path)
            {
                continue;
            }
            if self.pending.contains(path) {
                waiting_for_cover = true;
                continue;
            }
            paths.push(path.clone());
            if paths.len() == MAX_PENDING {
                break;
            }
        }
        if paths.is_empty() {
            return waiting_for_cover;
        }
        let request = Request::AlbumTitles(self.generation.load(Ordering::Relaxed), paths);
        self.reading_album_titles = worker.requests.try_send(request).is_ok();
        true
    }

    pub(crate) fn album_title(&self, path: &Path) -> String {
        if let Some(Some(title)) = self.album_titles.get(path) {
            return title.clone();
        }
        self.album_summary(path).map_or_else(
            || {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            },
            |album| album.title.clone(),
        )
    }

    fn display_name<'a>(&'a self, entry: &'a LibraryEntry) -> &'a str {
        self.album_summary(&entry.path)
            .map_or(entry.name.as_str(), |album| album.title.as_str())
    }

    // Only membership and favorite edits affect the sidebar totals.
    // Searching, sorting and scrolling all reuse them.
    fn collections_changed(&mut self) {
        self.storage_usage = None;
        self.album_index = None;
        self.collection_counts = None;
        self.browse_index = None;
        self.filter_dirty = true;
    }

    pub fn refresh(&mut self) {
        self.offline_albums.clear();
        self.clear_peek();
        self.desk.clear();
        self.cancel_marquee();
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.checked_paths = Default::default();
        self.needs_scan = true;
        self.scanning = false;
        self.entries.clear();
        self.calendar.clear();
        self.filtered.clear();
        self.gallery = None;
        self.collections_changed();
        self.pending.clear();
        self.reading_album_titles = false;
        self.album_titles.clear();
        self.outdated_previews.clear();
        self.preserve_scan_scroll = false;
        self.previews.clear();
        self.preview_budget = PreviewBudget::default();
        self.preview_bytes = 0;
        self.error = None;
        self.warnings.clear();
    }

    /// Remove known files without blanking the rest of the strip or resetting
    /// its scroll position. Discard queued pre-delete work so it cannot restore
    /// deleted entries or thumbnails; only restart a scan if one was in flight.
    pub fn files_removed(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        self.cancel_marquee();
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.checked_paths = Default::default();
        self.needs_scan |= self.scanning;
        self.scanning = false;
        self.pending.clear();
        self.reading_album_titles = false;
        self.preserve_scan_scroll = true;
        self.forget_paths(paths);
        self.entries.retain(|entry| !paths.contains(&entry.path));
        for path in paths {
            self.album_titles.remove(path);
            self.desk.invalidate(path);
            self.outdated_previews.remove(path);
            if let Some(preview) = self.previews.remove(path) {
                self.preview_bytes -= preview.bytes;
            }
        }
        let reset_scroll = self.reset_scroll;
        self.update_filter();
        self.reset_scroll = reset_scroll;
    }

    /// A completed save changes one preview, not every visible library item.
    /// Keep the previous thumbnail on screen while its replacement is prepared.
    pub fn file_saved(&mut self, path: &Path) {
        self.album_index = None;
        self.desk.invalidate(path);
        // Replies queued before the atomic save must not replace its new preview
        // or index. Other cached textures remain valid across this generation.
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.checked_paths = Default::default();
        self.needs_scan = true;
        self.scanning = false;
        self.pending.clear();
        self.reading_album_titles = false;
        self.album_titles.remove(path);
        if self.previews.contains_key(path) {
            self.outdated_previews.insert(path.to_owned());
        }
        self.preserve_scan_scroll = true;
        self.missing_paths.remove(path);
        self.offline_albums.remove(path);
        self.error = None;
    }

    pub fn release_textures(&mut self) {
        self.refresh();
        self.worker = None;
        self.thumbnails = Default::default();
    }

    pub(crate) fn trim_inactive(&mut self) {
        // Keep the visible Recents set to avoid reloading the strip.
        let recents = &self.checked_paths[availability::WatchSet::Recents as usize];
        self.previews.retain(|path, _| recents.contains(path));
        self.preview_bytes = self.previews.values().map(|p| p.bytes).sum();
        self.outdated_previews
            .retain(|path| self.previews.contains_key(path));
        self.gallery = None;
        self.album_index = None;
    }

    fn receive(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.worker else {
            return;
        };
        let mut replies = Vec::new();
        let disconnected = loop {
            if replies.len() >= MAX_REPLIES_PER_FRAME {
                ctx.request_repaint();
                break false;
            }
            match worker.replies.try_recv() {
                Ok(reply) => replies.push(reply),
                Err(mpsc::TryRecvError::Empty) => break false,
                Err(mpsc::TryRecvError::Disconnected) => break true,
            }
        };
        let generation = self.generation.load(Ordering::Relaxed);
        for reply in replies {
            match reply {
                Reply::Missing(version, paths, offline) if version == generation => {
                    self.record_missing(paths, offline);
                }
                Reply::AlbumTitles(version, titles) if version == generation => {
                    self.reading_album_titles = false;
                    self.album_titles.extend(
                        titles
                            .into_iter()
                            .filter(|(path, _)| !self.missing_paths.contains(path)),
                    );
                }
                Reply::Scan(version, result) if version == generation => {
                    self.scanning = false;
                    match result {
                        Ok(index) => {
                            self.entries = index.entries;
                            self.warnings = index.warnings;
                            self.collections_changed();
                            if std::mem::take(&mut self.preserve_scan_scroll) {
                                let reset_scroll = self.reset_scroll;
                                self.update_filter();
                                self.reset_scroll = reset_scroll;
                            }
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                Reply::Thumbnail(version, path, budget, result)
                    if version == generation && !self.missing_paths.contains(&path) =>
                {
                    self.pending.remove(&path);
                    self.outdated_previews.remove(&path);
                    // A temporary decode failure should not blank an existing
                    // thumbnail while the saved project itself remains intact.
                    if result.is_err()
                        && let Some(cached) = self.previews.get_mut(&path)
                        && matches!(cached.preview, Preview::Ready { .. })
                    {
                        // Do not keep retrying a failed size change every frame.
                        cached.budget = budget;
                        continue;
                    }
                    let (preview, bytes) = match result {
                        Ok(thumbnail) => {
                            if let Some(album) = &thumbnail.album {
                                self.album_titles
                                    .insert(path.clone(), Some(album.title.clone()));
                            }
                            let bytes = thumbnail.image.pixels.len() * 4;
                            let texture = ctx.load_texture(
                                format!("library-{generation}-{}", path.display()),
                                thumbnail.image,
                                egui::TextureOptions::LINEAR,
                            );
                            (
                                Preview::Ready {
                                    texture,
                                    original_size: thumbnail.original_size,
                                    album: thumbnail.album,
                                },
                                bytes,
                            )
                        }
                        Err(error) => (Preview::Failed(error), 0),
                    };
                    if let Some(old) = self.previews.insert(
                        path,
                        CachedPreview {
                            budget,
                            preview,
                            bytes,
                            used: self.frame,
                        },
                    ) {
                        self.preview_bytes -= old.bytes;
                    }
                    self.preview_bytes += bytes;
                }
                Reply::DeskPreview(version, path, result) if version == generation => {
                    self.desk.receive(ctx, version, path, result);
                }
                _ => {}
            }
        }
        self.trim_previews();
        if disconnected {
            self.desk.clear();
            self.worker = None;
            self.scanning = false;
            self.pending.clear();
            self.reading_album_titles = false;
            self.error = Some("The library worker stopped. Click Refresh to retry.".into());
        }
    }

    fn prepare_gallery_cache(&mut self, visible_card_estimate: usize) {
        self.preview_budget = PreviewBudget::for_visible(visible_card_estimate);
    }

    fn trim_previews(&mut self) {
        let slots = self.preview_budget.slots();
        if self.previews.len() <= slots && self.preview_bytes <= MAX_TEXTURE_BYTES {
            return;
        }
        // Enlarging the cards may retire hundreds of small textures in one
        // pass. Order them once rather than rescanning the map per eviction.
        let mut by_age: Vec<_> = self.previews.iter().collect();
        by_age.sort_unstable_by_key(|(_, preview)| preview.used);
        let mut bytes = self.preview_bytes;
        let mut evict = Vec::new();
        for (path, preview) in by_age {
            if self.previews.len() - evict.len() <= slots && bytes <= MAX_TEXTURE_BYTES {
                break;
            }
            bytes -= preview.bytes;
            evict.push(path.clone());
        }
        for path in evict {
            if let Some(preview) = self.previews.remove(&path) {
                self.preview_bytes -= preview.bytes;
                self.outdated_previews.remove(&path);
            }
        }
    }

    fn request_scan(&mut self, ctx: &egui::Context, root: &Path) {
        if !self.needs_scan {
            return;
        }
        if self.worker.is_none() {
            match Worker::start(
                ctx.clone(),
                self.generation.clone(),
                self.thumbnails.clone(),
            ) {
                Ok(worker) => {
                    self.checked_paths = Default::default();
                    self.worker = Some(worker);
                }
                Err(error) => {
                    self.needs_scan = false;
                    self.error = Some(error);
                    return;
                }
            }
        }
        let request = Request::Scan(self.generation.load(Ordering::Relaxed), root.to_owned());
        match self.worker.as_ref().unwrap().requests.try_send(request) {
            Ok(()) => {
                self.needs_scan = false;
                self.scanning = true;
            }
            Err(TrySendError::Full(_)) => {
                // A previous generation is draining; retry once it has made progress.
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(TrySendError::Disconnected(_)) => {
                self.worker = None;
                self.needs_scan = false;
                self.error = Some("The library worker stopped. Click Refresh to retry.".into());
            }
        }
    }

    fn request_preview(&mut self, entry: &LibraryEntry) {
        self.request_preview_with(&entry.path, || entry.clone());
    }

    fn request_preview_with(&mut self, path: &Path, entry: impl FnOnce() -> LibraryEntry) {
        if self.scanning
            || self.pending.len() >= MAX_PENDING
            || self.pending.contains(path)
            || (self.previews.get(path).is_some_and(|cached| {
                cached.budget == self.preview_budget || matches!(cached.preview, Preview::Failed(_))
            }) && !self.outdated_previews.contains(path))
        {
            return;
        }
        let Some(worker) = &self.worker else {
            return;
        };
        let request = Request::Thumbnail(
            self.generation.load(Ordering::Relaxed),
            entry(),
            self.preview_budget,
        );
        if worker.requests.try_send(request).is_ok() {
            self.pending.insert(path.to_owned());
        }
    }

    fn update_filter(&mut self) {
        if matches!(self.collection, Collection::Smart(_)) {
            let day = chrono::Local::now().date_naive();
            if self.smart_day != Some(day) {
                self.smart_day = Some(day);
                self.browse_index = None;
                self.filter_dirty = true;
            }
        }
        if !self.filter_dirty {
            return;
        }
        self.cancel_marquee();
        self.gallery = None;
        if self.browse_index.as_ref().is_none_or(|index| {
            index.collection != self.collection
                || index.sort != self.preferences.sort
                || index.descending != self.preferences.descending
        }) {
            let index = BrowseIndex::new(&self.entries, self.collection, &self.preferences);
            self.calendar = build_calendar(index.order.iter().map(|&i| &self.entries[i]));
            self.browse_index = Some(index);
        }
        self.browse_index.as_mut().unwrap().filter(
            &self.entries,
            self.filter,
            &self.search,
            &mut self.filtered,
        );

        self.selection
            .retain(self.filtered.iter().map(|&i| &self.entries[i].path));
        self.filter_dirty = false;
        self.reset_scroll = true;
    }

    fn calendar_ui(&mut self, ui: &mut egui::Ui) {
        let mut filter = self.filter;
        let classic = self.preferences.layout == LibraryLayout::Classic;
        date_button(
            ui,
            &mut filter,
            DateFilter::All,
            "All dates",
            self.calendar
                .values()
                .flat_map(|months| months.values())
                .flat_map(|days| days.values())
                .sum(),
            classic,
        );
        ui.add_space(2.0);
        let newest = self.calendar.keys().next_back().copied();
        for (&year, months) in self.calendar.iter().rev() {
            let count = months.values().flat_map(|days| days.values()).sum();
            egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                ui.make_persistent_id(("library-year", year)),
                Some(year) == newest,
            )
            .show_header(ui, |ui| {
                date_button(
                    ui,
                    &mut filter,
                    DateFilter::Year(year),
                    &year.to_string(),
                    count,
                    classic,
                );
            })
            .body(|ui| {
                let newest_month = months.keys().next_back().copied();
                for (&month, days) in months.iter().rev() {
                    let title = NaiveDate::from_ymd_opt(year, month, 1)
                        .unwrap()
                        .format("%B")
                        .to_string();
                    egui::collapsing_header::CollapsingState::load_with_default_open(
                        ui.ctx(),
                        ui.make_persistent_id(("library-month", year, month)),
                        Some(year) == newest && Some(month) == newest_month,
                    )
                    .show_header(ui, |ui| {
                        date_button(
                            ui,
                            &mut filter,
                            DateFilter::Month(year, month),
                            &title,
                            days.values().sum(),
                            classic,
                        );
                    })
                    .body(|ui| {
                        for (&day, &count) in days.iter().rev() {
                            date_button(
                                ui,
                                &mut filter,
                                DateFilter::Day(day),
                                &day.format("%b %d · %a").to_string(),
                                count,
                                classic,
                            );
                        }
                    });
                }
            });
        }
        if filter != self.filter {
            self.navigate(Location {
                collection: self.collection,
                date: filter,
            });
        }
    }
}

fn build_calendar<'a>(entries: impl IntoIterator<Item = &'a LibraryEntry>) -> Calendar {
    let mut calendar = Calendar::new();
    for entry in entries {
        *calendar
            .entry(entry.date.year())
            .or_default()
            .entry(entry.date.month())
            .or_default()
            .entry(entry.date)
            .or_default() += 1;
    }
    calendar
}

/// The generated name preserves nanoseconds for uniqueness. The full file name
/// stays available in hover text and accessibility labels.
fn capture_time(filename: &str) -> Option<String> {
    let (stem, ext) = filename.rsplit_once('.')?;
    if !ext.eq_ignore_ascii_case("myimage") {
        return None;
    }
    crate::gallery_details::time_from_stem(stem)
}

#[cfg(test)]
fn filter_entries(entries: &[LibraryEntry], filter: DateFilter, search: &str) -> Vec<usize> {
    let mut index = BrowseIndex::new(entries, Collection::All, &Default::default());
    let mut results = Vec::new();
    index.filter(entries, filter, search, &mut results);
    results.sort_unstable();
    results
}

fn date_button(
    ui: &mut egui::Ui,
    filter: &mut DateFilter,
    value: DateFilter,
    name: &str,
    count: usize,
    classic: bool,
) {
    let icon = match value {
        DateFilter::All | DateFilter::Year(_) => appearance::Icon::CalendarYear,
        DateFilter::Month(_, _) => appearance::Icon::CalendarMonth,
        DateFilter::Day(_) => appearance::Icon::CalendarDay,
    };
    if browser::navigation_row(ui, name, count, *filter == value, Some(icon), classic).clicked() {
        *filter = value;
    }
}

fn empty_state(ui: &mut egui::Ui, title: &str, description: &str) {
    let rect = ui.available_rect_before_wrap();
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(Rect::from_center_size(
            rect.center(),
            Vec2::new(rect.width().min(440.0), 140.0),
        )),
        |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                ui.label(RichText::new(title).size(22.0).strong());
                ui.add_space(8.0);
                ui.label(RichText::new(description).color(appearance::palette(ui.ctx()).muted));
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, year: i32, month: u32, day: u32) -> LibraryEntry {
        LibraryEntry {
            path: PathBuf::from(name),
            name: name.into(),
            date: NaiveDate::from_ymd_opt(year, month, day).unwrap(),
            kind: EntryKind::Image,
            modified: None,
            created: None,
            bytes: 0,
        }
    }

    #[test]
    fn library_scan_keeps_media_and_recorder_sessions_separate_from_regular_albums() {
        use crate::album;
        use std::time::Duration;
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        for file in [
            "capture.myimage",
            "image.PNG",
            "demo.mp4",
            "clip.MOV",
            "other.txt",
        ] {
            std::fs::write(root.join(file), b"index test").unwrap();
        }
        let steps = album::create_step_recording(root, "First take").unwrap();
        let (ordinary, _) = album::create(root, "Walkthrough", album::Layout::Walkthrough).unwrap();
        let capture = crate::document::Document {
            image: Arc::new(image::RgbaImage::new(24, 16)),
            geometry: Default::default(),
            annotations: Vec::new(),
        };
        let worker = Worker::start(
            egui::Context::default(),
            Default::default(),
            Default::default(),
        )
        .unwrap();
        let scan = || {
            worker.requests.send(Request::Scan(0, root.into())).unwrap();
            let Reply::Scan(0, Ok(index)) =
                worker.replies.recv_timeout(Duration::from_secs(5)).unwrap()
            else {
                panic!("Expected the Library index")
            };
            let mut panel = LibraryPanel::default();
            panel.entries = index.entries;
            panel.update_filter();
            panel
        };
        assert_eq!(scan().filtered.len(), 4);
        for path in [&steps, &ordinary] {
            album::append(path, &capture, "Step 1", None).unwrap();
            album::append(path, &capture, "Step 2", None).unwrap();
        }
        let mut panel = scan();
        assert_eq!(panel.filtered.len(), 5);
        assert_eq!(panel.album_entries(std::iter::empty()).len(), 2);
        panel.collection = Collection::Steps;
        panel.filter_dirty = true;
        panel.update_filter();
        assert_eq!(panel.filtered.len(), 1);
        let entry = &panel.entries[panel.filtered[0]];
        assert_eq!(entry.path, steps);
        assert_eq!(
            library::thumbnail(entry).unwrap().album.unwrap().captures,
            2
        );
        album::change(
            &steps,
            album::Change::AlbumDetails {
                title: "Revised walkthrough".into(),
                description: String::new(),
            },
        )
        .unwrap();
        let mut panel = scan();
        panel.collection = Collection::Steps;
        for search in ["revised", "first take", "absent"] {
            panel.search = search.into();
            panel.filter_dirty = true;
            panel.update_filter();
            assert_eq!(panel.filtered.len(), usize::from(search != "absent"));
        }
    }

    #[test]
    fn recents_interleave_media_then_fill_from_the_index_without_duplicate_paths() {
        let mut panel = LibraryPanel::default();
        panel.entries = (0..30)
            .map(|i| entry(&format!("{i}.myimage"), 2026, 10, 17))
            .collect();
        panel.preferences.hidden_recents.insert("2.myimage".into());
        panel.missing_paths.insert("3.myimage".into());
        let explicit = [
            "1.myimage",
            "movie.MP4",
            "1.myimage",
            "album.bedizalbum",
            "plain.jpg",
        ]
        .map(PathBuf::from);
        let paths = panel.recent_paths(&explicit);
        assert_eq!(paths.len(), 24);
        assert_eq!(
            paths[..5],
            [
                "1.myimage",
                "movie.MP4",
                "album.bedizalbum",
                "0.myimage",
                "4.myimage"
            ]
            .map(PathBuf::from)
        );
        assert_eq!(paths.last().unwrap(), Path::new("23.myimage"));
    }

    #[test]
    fn large_library_reuses_order_calendar_and_names_across_searches() {
        let mut panel = LibraryPanel::default();
        panel.entries = (0..50_000)
            .map(|i| entry(&format!("Project-{i:05}.png"), 2026, 10, 1 + i % 28))
            .collect();
        panel.entries[42] = entry("090713-123456789.myimage", 2026, 10, 1);
        panel.entries[43] = entry("Überblick.png", 2026, 10, 2);
        panel.search = "project".into();
        panel.update_filter();
        assert_eq!(panel.filtered.len(), 49_998);
        let index = panel.browse_index.as_ref().unwrap();
        let order = index.order.as_ptr();
        let names = index.names.as_ptr();
        let calendar = &panel.calendar[&2026] as *const _;
        let mut elapsed = std::time::Duration::ZERO;
        for query in [
            "",
            "proj",
            "project-1",
            "Project-130",
            "üBeR",
            "09:07",
            "090713",
        ] {
            panel.search = query.into();
            panel.filter_dirty = true;
            let timer = std::time::Instant::now();
            panel.update_filter();
            elapsed += timer.elapsed();
            let index = panel.browse_index.as_ref().unwrap();
            assert_eq!(order, index.order.as_ptr());
            assert_eq!(names, index.names.as_ptr());
            assert_eq!(calendar, &panel.calendar[&2026] as *const _);
            assert!(
                panel
                    .filtered
                    .iter()
                    .all(|&i| panel.entries[i].kind != EntryKind::Album)
            );
            match query {
                "üBeR" => assert_eq!(panel.filtered, [43]),
                "09:07" | "090713" => assert_eq!(panel.filtered, [42]),
                "Project-130" => assert_eq!(panel.filtered.len(), 100),
                _ => {}
            }
        }
        eprintln!("50k library, 7 cached filters: {elapsed:?}");
        panel.collection = Collection::Favorites;
        panel
            .preferences
            .favorites
            .insert(panel.entries[42].path.clone());
        panel.filter_dirty = true;
        panel.update_filter();
        assert_eq!(panel.filtered, [42]);
        assert_eq!(panel.calendar[&2026][&10].len(), 1);
        panel.files_removed(&["090713-123456789.myimage".into()]);
        assert!(panel.filtered.is_empty() && panel.calendar.is_empty());
    }

    #[test]
    fn generated_names_are_readable_and_searchable_without_rewriting_titles() {
        let entry = entry("090713-123456789.myimage", 2026, 10, 17);
        assert_eq!(capture_time(&entry.name).as_deref(), Some("09:07:13"));
        assert_eq!(
            capture_time("090713-123456789 (2).myimage").as_deref(),
            Some("09:07:13")
        );
        for name in [
            "310713-123456789.myimage",
            "design-notes.myimage",
            "090713-123456789.png",
            "Üçüm-123456789.myimage",
        ] {
            assert!(capture_time(name).is_none());
        }
        for term in ["09:07", "090713"] {
            assert_eq!(
                filter_entries(std::slice::from_ref(&entry), DateFilter::Year(2026), term),
                [0]
            );
        }
    }

    #[test]
    fn inactive_cache_keeps_only_the_recents_strip() {
        let mut panel = LibraryPanel::default();
        let ctx = egui::Context::default();
        let path = Path::new("recent.myimage");
        let id = cached_texture(&mut panel, &ctx, path);
        cached_texture(&mut panel, &ctx, Path::new("other.myimage"));
        panel.checked_paths[availability::WatchSet::Recents as usize].push(path.to_owned());
        panel.trim_inactive();
        assert_eq!(texture_id(&panel, path), id);
        assert_eq!(panel.previews.len(), 1);
        assert_eq!(panel.preview_bytes, 64);
    }

    #[test]
    fn calendar_and_filters_keep_year_month_and_search_boundaries() {
        let entries = vec![
            entry("Capture.PNG", 2026, 10, 17),
            entry("notes.myimage", 2026, 10, 17),
            entry("capture.jpg", 2026, 9, 17),
            entry("capture.png", 2025, 10, 17),
        ];
        let calendar = build_calendar(&entries);
        assert_eq!(calendar[&2026][&10][&entries[0].date], 2);
        assert_eq!(
            filter_entries(&entries, DateFilter::Year(2026), ""),
            [0, 1, 2]
        );
        assert_eq!(
            filter_entries(&entries, DateFilter::Month(2026, 10), " CAPTURE "),
            [0]
        );
        assert_eq!(
            filter_entries(&entries, DateFilter::Day(entries[0].date), "notes"),
            [1]
        );
        assert!(filter_entries(&entries, DateFilter::Month(2025, 9), "").is_empty());
    }

    #[test]
    fn filtering_clears_hidden_selection_and_refresh_cancels_old_generation() {
        let mut panel = LibraryPanel::default();
        panel.entries = vec![
            entry("one.png", 2026, 10, 17),
            entry("two.png", 2025, 10, 17),
        ];
        panel.selection.paths.insert(PathBuf::from("two.png"));
        panel.filter = DateFilter::Year(2026);
        panel.update_filter();
        assert!(panel.selection.paths.is_empty());
        panel.pending.insert(PathBuf::from("one.png"));
        let previous = panel.generation.load(Ordering::Relaxed);
        panel.refresh();
        assert_ne!(panel.generation.load(Ordering::Relaxed), previous);
        assert!(panel.pending.is_empty());
        assert!(panel.entries.is_empty());
        assert!(panel.needs_scan);
    }

    #[test]
    fn search_reads_renamed_offscreen_albums_without_loading_covers() {
        use crate::album::{self, Change, Layout};
        use std::time::{Duration, Instant};

        let root = tempfile::tempdir().unwrap();
        let (path, _) = album::create(root.path(), "Old name", Layout::Walkthrough).unwrap();
        // Unreadable manifests in the first batch must not block later matches.
        for i in 0..MAX_PENDING {
            std::fs::write(root.path().join(format!("{i}.bedizalbum")), b"broken").unwrap();
        }
        let mut entries = library::scan(root.path()).unwrap().entries;
        entries.sort_by_key(|entry| entry.path == path);
        assert_eq!(entries.len(), MAX_PENDING + 1);
        let ctx = egui::Context::default();
        let mut panel = LibraryPanel::default();
        for title in ["Design notes", "Revised notes"] {
            album::change(
                &path,
                Change::AlbumDetails {
                    title: title.into(),
                    description: String::new(),
                },
            )
            .unwrap();
            panel.file_saved(&path);
            let start = Instant::now();
            loop {
                panel.update_index(&ctx, root.path());
                if !panel.request_album_titles(&entries) {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(panel.album_title(&path), title);
            assert!(panel.previews.is_empty());
            assert!(panel.pending.is_empty());
        }
        panel.files_removed(std::slice::from_ref(&path));
        assert!(!panel.album_titles.contains_key(&path));
    }

    #[test]
    fn old_thumbnail_reply_cannot_replace_current_generation() {
        let mut panel = LibraryPanel::default();
        let (requests, _request_receiver) = mpsc::sync_channel(MAX_PENDING + 1);
        let (replies, receiver) = mpsc::channel();
        panel.worker = Some(Worker {
            requests,
            replies: receiver,
        });
        panel.refresh();
        let current = panel.generation.load(Ordering::Relaxed);
        let path = PathBuf::from("same-path.png");
        panel.pending.insert(path.clone());
        replies
            .send(Reply::Thumbnail(
                current - 1,
                path.clone(),
                PreviewBudget::default(),
                Err("old failure".into()),
            ))
            .unwrap();
        replies
            .send(Reply::Scan(current - 1, Err("old scan".into())))
            .unwrap();
        panel.receive(&egui::Context::default());
        assert!(panel.pending.contains(&path));
        assert!(panel.previews.is_empty());
        assert!(panel.error.is_none());
        replies
            .send(Reply::Thumbnail(
                current,
                path.clone(),
                PreviewBudget::default(),
                Err("current failure".into()),
            ))
            .unwrap();
        panel.receive(&egui::Context::default());
        assert!(!panel.pending.contains(&path));
        assert!(
            matches!(&panel.previews[&path].preview, Preview::Failed(message) if message == "current failure")
        );
    }

    fn cached_texture(
        panel: &mut LibraryPanel,
        ctx: &egui::Context,
        path: &Path,
    ) -> egui::TextureId {
        let texture = ctx.load_texture(
            path.display().to_string(),
            egui::ColorImage::filled([4, 4], Color32::WHITE),
            egui::TextureOptions::LINEAR,
        );
        let id = texture.id();
        panel.previews.insert(
            path.to_owned(),
            CachedPreview {
                budget: PreviewBudget::default(),
                preview: Preview::Ready {
                    texture,
                    original_size: [64, 64],
                    album: None,
                },
                bytes: 64,
                used: 0,
            },
        );
        panel.preview_bytes += 64;
        id
    }

    fn texture_id(panel: &LibraryPanel, path: &Path) -> egui::TextureId {
        match &panel.previews[path].preview {
            Preview::Ready { texture, .. } => texture.id(),
            Preview::Failed(error) => panic!("Expected a cached thumbnail: {error}"),
        }
    }

    #[test]
    fn trash_keeps_other_thumbnails_filters_and_scroll_and_rejects_stale_replies() {
        let ctx = egui::Context::default();
        for scanning in [false, true] {
            let mut panel = LibraryPanel::default();
            let removed = entry("removed.myimage", 2026, 10, 17);
            let retained = entry("retained.myimage", 2026, 10, 17);
            let other_day = entry("other-day.myimage", 2026, 10, 16);
            panel.entries = vec![removed.clone(), retained.clone(), other_day.clone()];
            panel.filter = DateFilter::Day(retained.date);
            panel.update_filter();
            panel.reset_scroll = false;
            panel.needs_scan = false;
            panel.scanning = scanning;
            panel
                .selection
                .paths
                .extend([removed.path.clone(), retained.path.clone()]);
            panel
                .recent_selection
                .paths
                .extend([removed.path.clone(), other_day.path.clone()]);
            panel.preferences.favorites.insert(removed.path.clone());
            cached_texture(&mut panel, &ctx, &removed.path);
            let texture = cached_texture(&mut panel, &ctx, &retained.path);
            let other_texture = cached_texture(&mut panel, &ctx, &other_day.path);
            let (requests, _receiver) = mpsc::sync_channel(MAX_PENDING + 1);
            let (sender, replies) = mpsc::channel();
            panel.worker = Some(Worker { requests, replies });
            let old_generation = panel.generation.load(Ordering::Relaxed);
            panel.pending.insert(removed.path.clone());
            let stale_entries = panel.entries.clone();
            panel.files_removed(std::slice::from_ref(&removed.path));
            assert_eq!(panel.needs_scan, scanning);
            assert!(!panel.scanning);
            assert!(panel.pending.is_empty());
            assert_eq!(panel.entries, [retained.clone(), other_day.clone()]);
            assert_eq!(panel.filtered, [0]);
            assert_eq!(panel.filter, DateFilter::Day(retained.date));
            assert!(!panel.reset_scroll);
            assert_eq!(
                panel.selection.list().as_slice(),
                std::slice::from_ref(&retained.path)
            );
            assert_eq!(
                panel.recent_selection.list().as_slice(),
                std::slice::from_ref(&other_day.path)
            );
            assert!(!panel.preferences.favorites.contains(&removed.path));
            assert!(!panel.previews.contains_key(&removed.path));
            assert_eq!(panel.preview_bytes, 128);
            assert_eq!(texture_id(&panel, &retained.path), texture);
            assert_eq!(texture_id(&panel, &other_day.path), other_texture);
            assert_eq!(
                panel.recent_paths(&[]),
                [retained.path.clone(), other_day.path.clone()]
            );
            sender
                .send(Reply::Scan(
                    old_generation,
                    Ok(LibraryIndex {
                        entries: stale_entries,
                        warnings: Vec::new(),
                    }),
                ))
                .unwrap();
            sender
                .send(Reply::Thumbnail(
                    old_generation,
                    removed.path.clone(),
                    PreviewBudget::default(),
                    Ok(PreparedThumbnail {
                        image: egui::ColorImage::filled([4, 4], Color32::RED),
                        original_size: [64, 64],
                        album: None,
                    }),
                ))
                .unwrap();
            panel.receive(&ctx);
            assert_eq!(panel.entries, [retained.clone(), other_day.clone()]);
            assert!(!panel.previews.contains_key(&removed.path));
            assert_eq!(texture_id(&panel, &retained.path), texture);
            if scanning {
                sender
                    .send(Reply::Scan(
                        panel.generation.load(Ordering::Relaxed),
                        Ok(LibraryIndex {
                            entries: vec![retained.clone(), other_day.clone()],
                            warnings: Vec::new(),
                        }),
                    ))
                    .unwrap();
                panel.receive(&ctx);
                assert!(!panel.reset_scroll);
                assert_eq!(panel.filtered, [0]);
            }
        }
    }

    #[test]
    fn saving_one_project_keeps_the_strip_until_only_its_thumbnail_is_replaced() {
        let ctx = egui::Context::default();
        let mut panel = LibraryPanel::default();
        let saved = entry("saved.myimage", 2026, 10, 17);
        let other = entry("other.myimage", 2026, 10, 16);
        panel.entries = vec![saved.clone(), other.clone()];
        panel.update_filter();
        panel.reset_scroll = false;
        panel.selection.paths.insert(other.path.clone());
        panel.recent_selection.paths.insert(saved.path.clone());
        let saved_texture = cached_texture(&mut panel, &ctx, &saved.path);
        let other_texture = cached_texture(&mut panel, &ctx, &other.path);
        let (requests, receiver) = mpsc::sync_channel(MAX_PENDING + 1);
        let (sender, replies) = mpsc::channel();
        panel.worker = Some(Worker { requests, replies });
        let old_generation = panel.generation.load(Ordering::Relaxed);
        panel.pending.insert(saved.path.clone());

        panel.file_saved(&saved.path);
        let generation = panel.generation.load(Ordering::Relaxed);
        assert_ne!(generation, old_generation);
        assert_eq!(panel.entries, [saved.clone(), other.clone()]);
        assert_eq!(texture_id(&panel, &saved.path), saved_texture);
        assert_eq!(texture_id(&panel, &other.path), other_texture);
        assert!(panel.pending.is_empty());
        assert!(panel.outdated_previews.contains(&saved.path));

        // A pre-save decode cannot put the old image back into the cache.
        sender
            .send(Reply::Thumbnail(
                old_generation,
                saved.path.clone(),
                PreviewBudget::default(),
                Ok(PreparedThumbnail {
                    image: egui::ColorImage::filled([8, 8], Color32::RED),
                    original_size: [80, 80],
                    album: None,
                }),
            ))
            .unwrap();
        sender
            .send(Reply::Scan(
                generation,
                Ok(LibraryIndex {
                    entries: vec![saved.clone(), other.clone()],
                    warnings: vec![],
                }),
            ))
            .unwrap();
        panel.receive(&ctx);
        assert!(!panel.reset_scroll);
        assert!(panel.selection.paths.contains(&other.path));
        assert!(panel.recent_selection.paths.contains(&saved.path));
        assert_eq!(texture_id(&panel, &saved.path), saved_texture);
        panel.request_preview(&saved);
        panel.request_preview(&other);
        let jobs: Vec<_> = receiver.try_iter().collect();
        assert_eq!(jobs.len(), 1);
        assert!(matches!(&jobs[0], Request::Thumbnail(version, entry, _)
            if *version == generation && entry.path == saved.path));

        sender
            .send(Reply::Thumbnail(
                generation,
                saved.path.clone(),
                PreviewBudget::default(),
                Ok(PreparedThumbnail {
                    image: egui::ColorImage::filled([8, 8], Color32::GREEN),
                    original_size: [80, 80],
                    album: None,
                }),
            ))
            .unwrap();
        panel.receive(&ctx);
        assert_ne!(texture_id(&panel, &saved.path), saved_texture);
        assert_eq!(texture_id(&panel, &other.path), other_texture);
        assert!(!panel.outdated_previews.contains(&saved.path));
        assert!(panel.pending.is_empty());
        assert_eq!(panel.preview_bytes, 8 * 8 * 4 + 4 * 4 * 4);
    }

    #[test]
    fn consecutive_saves_keep_each_pending_preview_refresh_and_reject_old_replies() {
        let ctx = egui::Context::default();
        let mut panel = LibraryPanel::default();
        let first = entry("first.myimage", 2026, 10, 17);
        let second = entry("second.myimage", 2026, 10, 17);
        let first_texture = cached_texture(&mut panel, &ctx, &first.path);
        let second_texture = cached_texture(&mut panel, &ctx, &second.path);
        let (requests, _receiver) = mpsc::sync_channel(MAX_PENDING + 1);
        let (sender, replies) = mpsc::channel();
        panel.worker = Some(Worker { requests, replies });
        panel.file_saved(&first.path);
        panel.request_preview(&first);
        let old_generation = panel.generation.load(Ordering::Relaxed);
        panel.file_saved(&second.path);
        assert!(panel.outdated_previews.contains(&first.path));
        assert!(panel.outdated_previews.contains(&second.path));
        panel.request_preview(&first);
        panel.request_preview(&second);
        assert_eq!(panel.pending.len(), 2);
        sender
            .send(Reply::Thumbnail(
                old_generation,
                first.path.clone(),
                PreviewBudget::default(),
                Err("pre-save result".into()),
            ))
            .unwrap();
        panel.receive(&ctx);
        assert_eq!(texture_id(&panel, &first.path), first_texture);
        assert_eq!(texture_id(&panel, &second.path), second_texture);
        assert!(panel.pending.contains(&first.path));
        assert!(panel.outdated_previews.contains(&first.path));
    }

    #[test]
    fn thumbnail_uploads_are_spread_across_frames() {
        let mut panel = LibraryPanel::default();
        let (requests, _receiver) = mpsc::sync_channel(MAX_PENDING + 1);
        let (sender, replies) = mpsc::channel();
        panel.worker = Some(Worker { requests, replies });
        for index in 0..5 {
            sender
                .send(Reply::Thumbnail(
                    0,
                    PathBuf::from(format!("{index}.png")),
                    PreviewBudget::default(),
                    Ok(PreparedThumbnail {
                        image: egui::ColorImage::filled([16, 16], Color32::RED),
                        original_size: [64, 64],
                        album: None,
                    }),
                ))
                .unwrap();
        }
        let ctx = egui::Context::default();
        panel.receive(&ctx);
        assert_eq!(panel.previews.len(), 2);
        panel.receive(&ctx);
        assert_eq!(panel.previews.len(), 4);
        panel.receive(&ctx);
        assert_eq!(panel.previews.len(), 5);
    }

    #[test]
    fn dense_gallery_keeps_visible_previews_and_upgrades_on_zoom() {
        let ctx = egui::Context::default();
        let mut panel = LibraryPanel::default();
        let (requests, jobs) = mpsc::sync_channel(MAX_PENDING + 1);
        let (sender, replies) = mpsc::channel();
        panel.worker = Some(Worker { requests, replies });
        let entries: Vec<_> = (0..320)
            .map(|i| entry(&format!("{i}.png"), 2026, 10, 17))
            .collect();
        panel.prepare_gallery_cache(entries.len());
        let source = || library::Thumbnail {
            image: image::RgbaImage::new(384, 256),
            original_size: [1920, 1280],
            album: None,
        };
        let dense = panel.preview_budget;
        let small = dense.prepare(source());
        assert_eq!(small.original_size, [1920, 1280]);
        assert!(small.image.width() < 384);
        for item in &entries {
            sender
                .send(Reply::Thumbnail(
                    0,
                    item.path.clone(),
                    dense,
                    Ok(PreparedThumbnail {
                        image: small.image.clone(),
                        original_size: small.original_size,
                        album: None,
                    }),
                ))
                .unwrap();
            panel.receive(&ctx);
        }
        assert!(panel.preview_bytes <= MAX_TEXTURE_BYTES);
        assert_eq!(panel.previews.len(), entries.len());
        for item in &entries {
            panel.request_preview(item);
        }
        assert!(
            jobs.try_recv().is_err(),
            "visible textures should be reused"
        );

        panel.prepare_gallery_cache(12);
        let item = &entries[0];
        let old = texture_id(&panel, &item.path);
        panel.request_preview(item);
        let Request::Thumbnail(generation, _, budget) = jobs.try_recv().unwrap() else {
            panic!("expected a higher-resolution thumbnail");
        };
        assert_eq!(budget, PreviewBudget::default());
        assert_eq!(texture_id(&panel, &item.path), old);
        panel.frame += 1;
        sender
            .send(Reply::Thumbnail(
                generation,
                item.path.clone(),
                budget,
                Ok(budget.prepare(source())),
            ))
            .unwrap();
        panel.receive(&ctx);
        assert_ne!(texture_id(&panel, &item.path), old);
        assert_eq!(panel.previews[&item.path].bytes, 384 * 256 * 4);
        assert!(panel.previews.len() <= MAX_TEXTURES);
        assert!(panel.preview_bytes <= MAX_TEXTURE_BYTES);
    }

    #[test]
    fn thumbnail_work_and_cache_stay_bounded() {
        let mut panel = LibraryPanel::default();
        let (requests, receiver) = mpsc::sync_channel(MAX_PENDING + 1);
        let (_reply_sender, replies) = mpsc::channel();
        panel.worker = Some(Worker { requests, replies });
        for index in 0..1000 {
            panel.request_preview(&entry(&format!("{index}.png"), 2026, 10, 17));
        }
        assert_eq!(panel.pending.len(), MAX_PENDING);
        assert_eq!(receiver.try_iter().count(), MAX_PENDING);
        for index in 0..200 {
            panel.previews.insert(
                PathBuf::from(format!("{index}.png")),
                CachedPreview {
                    budget: PreviewBudget::default(),
                    preview: Preview::Failed("unavailable".into()),
                    bytes: 0,
                    used: index,
                },
            );
        }
        panel.trim_previews();
        assert_eq!(panel.previews.len(), MAX_TEXTURES);
        assert!(!panel.previews.contains_key(Path::new("0.png")));
        assert!(panel.previews.contains_key(Path::new("199.png")));
    }

    #[test]
    fn populated_library_renders_calendar_and_gallery_at_small_and_large_sizes() {
        let ctx = egui::Context::default();
        let root = Path::new("library-fixture");
        let (requests, request_receiver) = mpsc::sync_channel(MAX_PENDING + 1);
        let (reply_sender, replies) = mpsc::channel();
        let mut panel = LibraryPanel::default();
        panel.root = Some(root.to_owned());
        panel.worker = Some(Worker { requests, replies });
        panel.needs_scan = false;
        panel.scanning = true;
        let mut project = entry("editable.myimage", 2026, 10, 17);
        project.kind = EntryKind::Project;
        reply_sender
            .send(Reply::Scan(
                0,
                Ok(LibraryIndex {
                    entries: vec![
                        project,
                        entry("recent.png", 2026, 10, 17),
                        entry("earlier.jpg", 2026, 9, 5),
                        entry("old.webp", 2025, 12, 31),
                    ],
                    warnings: Vec::new(),
                }),
            ))
            .unwrap();

        // These sizes represent the available panel area after the application's
        // navigation and document bar at its minimum and initial window sizes.
        for size in [Vec2::new(820.0, 500.0), Vec2::new(1040.0, 660.0)] {
            for filter in [
                DateFilter::All,
                DateFilter::Year(2026),
                DateFilter::Month(2026, 10),
                DateFilter::Day(NaiveDate::from_ymd_opt(2026, 10, 17).unwrap()),
            ] {
                for (view, tile_size) in [
                    (library::GalleryView::Grid, library::TileSize::Small),
                    (library::GalleryView::Grid, library::TileSize::Medium),
                    (library::GalleryView::Grid, library::TileSize::Large),
                    (library::GalleryView::List, library::TileSize::Medium),
                ] {
                    panel.preferences.view = view;
                    panel.preferences.tile_size = tile_size;
                    panel.filter = filter;
                    panel.filter_dirty = true;
                    let output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                assert!(panel.ui(ui, root).is_none());
                                assert!(ui.min_rect().right() <= size.x);
                                assert!(
                                    ui.min_rect().bottom() <= size.y,
                                    "bounds {:?} in {:?}, {:?}, {:?}",
                                    ui.min_rect(),
                                    size,
                                    view,
                                    tile_size
                                );
                            });
                        },
                    );
                    assert!(!output.shapes.is_empty());
                    assert!(!panel.filtered.is_empty());
                }
            }
        }
        assert!(!panel.scanning);
        assert_eq!(panel.calendar.len(), 2);
        assert!(
            request_receiver
                .try_iter()
                .any(|request| matches!(request, Request::Thumbnail(_, _, _)))
        );
    }
}
