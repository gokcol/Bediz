//! Saved Library queries. No image data or physical album membership is changed.
use super::*;
use crate::{
    appearance::Icon,
    dialogs::{self, Dialog},
    gallery_details::size_text,
    library::BrowserPreferences,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Kind {
    #[default]
    All,
    Images,
    Videos,
    Steps,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct SmartAlbum {
    pub(super) id: u64,
    pub(super) name: String,
    kind: Kind,
    contains: String,
    favorites: bool,
    days: u32,
    mib: u32,
}
impl SmartAlbum {
    pub(super) fn matches(
        &self,
        e: &LibraryEntry,
        prefs: &BrowserPreferences,
        today: NaiveDate,
    ) -> bool {
        let kind = match e.kind {
            EntryKind::Image | EntryKind::Project => Kind::Images,
            EntryKind::Recording => Kind::Videos,
            EntryKind::StepRecording => Kind::Steps,
            EntryKind::Album => return false,
        };
        (self.kind == Kind::All || self.kind == kind)
            && (!self.favorites || prefs.favorites.contains(&e.path))
            && e.bytes >= u64::from(self.mib) * 1024 * 1024
            && (self.days == 0 || (0..i64::from(self.days)).contains(&(today - e.date).num_days()))
            && (self.contains.is_empty() || e.name.to_lowercase().contains(&self.contains))
    }

    fn summary(&self) -> String {
        let mut s = vec![format!("{:?}", self.kind)];
        if self.favorites {
            s.push("Favorites".into());
        }
        if self.days > 0 {
            s.push(if self.days == 1 {
                "Today".into()
            } else {
                format!("Last {} days", self.days)
            });
        }
        if self.mib > 0 {
            s.push(format!("≥ {} MiB", self.mib));
        }
        if !self.contains.is_empty() {
            s.push(format!("“{}”", self.contains));
        }
        s.join(" · ")
    }
}

pub(crate) enum Organizer {
    Smart,
    Edit(SmartAlbum),
    Remove(SmartAlbum),
    Storage,
    Deleted,
}

#[derive(Default)]
pub(super) struct Usage {
    bytes: [u64; 4],
    counts: [usize; 4],
    largest: Vec<usize>,
}
impl Usage {
    fn read(entries: &[LibraryEntry]) -> Self {
        let mut result = Self::default();
        for (i, e) in entries.iter().enumerate() {
            let k = match e.kind {
                EntryKind::Image | EntryKind::Project => 0,
                EntryKind::Recording => 1,
                EntryKind::Album => 2,
                EntryKind::StepRecording => 3,
            };
            result.bytes[k] = result.bytes[k].saturating_add(e.bytes);
            result.counts[k] += 1;
            let pos = result
                .largest
                .partition_point(|&j| entries[j].bytes >= e.bytes);
            if pos < 12 {
                result.largest.insert(pos, i);
                result.largest.truncate(12);
            }
        }
        result
    }

    fn show(&self, ui: &mut egui::Ui, entries: &[LibraryEntry]) -> Option<LibraryAction> {
        let total = self.bytes.iter().copied().fold(0u64, u64::saturating_add);
        ui.strong(format!(
            "{}  ·  {}",
            size_text(total),
            file_count(entries.len())
        ));

        // Both sections share the same size column. Reserve the scroll gutter
        // before laying out either section so that showing the bar never shifts it.
        let scroll = &ui.spacing().scroll;
        let gutter = scroll
            .allocated_width()
            .max(scroll.bar_width + scroll.bar_inner_margin);
        let width = (ui.available_width() - gutter).max(0.);
        let names = ["Images and projects", "Videos", "Albums", "Step captures"];
        for (i, name) in names.into_iter().enumerate() {
            let fraction = self.bytes[i] as f32 / total.max(1) as f32;
            storage_row(
                ui,
                width,
                name,
                Some(self.counts[i]),
                self.bytes[i],
                |ui, w| {
                    let fill = if fraction == 0. {
                        ui.visuals().extreme_bg_color
                    } else {
                        appearance::palette(ui.ctx()).accent
                    };
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .fill(fill)
                            .desired_width(w)
                            .desired_height(7.),
                    );
                },
            );
        }
        ui.separator();
        ui.strong("Largest files");
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt("storage-largest-files")
            .auto_shrink([false, true])
            .max_height(220.)
            .show(ui, |ui| {
                for &idx in &self.largest {
                    let e = &entries[idx];
                    ui.push_id(&e.path, |ui| {
                        storage_row(ui, width, &e.name, None, e.bytes, |ui, _| {
                            if appearance::document_icon_button(ui, "Reveal file", Icon::Open)
                                .clicked()
                            {
                                action = Some(LibraryAction::Reveal(e.path.clone()));
                            }
                            if appearance::document_icon_button(ui, "Review file", Icon::View)
                                .clicked()
                            {
                                action = Some(LibraryAction::Open(e.path.clone()));
                            }
                            if appearance::document_icon_button(ui, "Move to Trash…", Icon::Trash)
                                .clicked()
                            {
                                action = Some(LibraryAction::ReviewTrash(e.path.clone()));
                            }
                        })
                        .hover_hint(e.path.display().to_string());
                    });
                }
            });
        action
    }
}

fn file_count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "file" } else { "files" })
}

// add_sized centers short labels. Use explicit cell layouts instead, keeping
// native label selection, accessibility and ellipses for long filenames.
fn storage_cell(
    ui: &mut egui::Ui,
    width: f32,
    text: impl Into<egui::WidgetText>,
    right: bool,
) -> egui::Response {
    let layout = if right {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    ui.allocate_ui_with_layout(Vec2::new(width, 30.), layout, |ui| {
        ui.set_width(width);
        ui.add(egui::Label::new(text).truncate())
    })
    .inner
}

fn storage_row(
    ui: &mut egui::Ui,
    width: f32,
    name: &str,
    count: Option<usize>,
    bytes: u64,
    trailing: impl FnOnce(&mut egui::Ui, f32),
) -> egui::Response {
    // The bar occupies the same space as three 30-point document buttons.
    let gap = ui.spacing().item_spacing.x;
    let controls = 3. * 30. + 2. * gap;
    let amount = 104.;
    let count_width = 79.;
    let leading = width - controls - amount - 2. * gap;
    let compact = leading < 144. + count_width + gap;
    let label = |ui: &mut egui::Ui, available: f32| {
        if let Some(n) = count {
            let response = storage_cell(ui, (available - count_width - gap).max(0.), name, false);
            storage_cell(ui, count_width, RichText::new(file_count(n)).weak(), true);
            response
        } else {
            storage_cell(ui, available, name, false)
        }
    };
    let details = |ui: &mut egui::Ui, space: f32| {
        storage_cell(ui, space, size_text(bytes), true);
        trailing(ui, controls);
    };
    if compact {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            let response = ui.horizontal(|ui| label(ui, width)).inner;
            ui.horizontal(|ui| details(ui, (width - controls - gap).max(0.)));
            response
        })
        .inner
    } else {
        ui.horizontal(|ui| {
            let response = label(ui, leading);
            details(ui, amount);
            response
        })
        .inner
    }
}

impl LibraryPanel {
    fn select_smart(&mut self, id: u64) {
        self.search.clear();
        self.selection.clear();
        self.navigate(Location {
            collection: Collection::Smart(id),
            date: DateFilter::All,
        });
        self.update_filter();
    }
    fn save_rule(&mut self, mut r: SmartAlbum) {
        r.name = r.name.trim().to_string();
        r.contains = r.contains.trim().to_lowercase();
        let list = &mut self.preferences.smart_albums;
        if let Some(saved) = list.iter_mut().find(|a| a.id == r.id) {
            *saved = r.clone();
        } else {
            r.id = (1..).find(|id| !list.iter().any(|a| a.id == *id)).unwrap();
            list.push(r.clone());
        }
        self.preferences_dirty = true;
        self.collections_changed();
        self.select_smart(r.id);
    }
    fn remove_rule(&mut self, id: u64) {
        self.preferences.smart_albums.retain(|s| s.id != id);
        self.preferences_dirty = true;
        let removed = Collection::Smart(id);
        self.back.retain(|l| l.collection != removed);
        self.forward.retain(|l| l.collection != removed);
        if self.collection == removed {
            self.collection = Collection::All;
            self.filter = DateFilter::All;
            self.search.clear();
        }
        self.collections_changed();
        self.update_filter();
    }
    pub(crate) fn show_organizer(&mut self, ctx: &egui::Context) -> (bool, Option<LibraryAction>) {
        let Some(mut page) = self.organizer.take() else {
            return (false, None);
        };
        let mut switch = false;
        let mut action = None;
        let mut next = None;
        let mut close = false;
        let (title, subtitle, icon) = match &page {
            Organizer::Smart => (
                "Smart albums",
                "Live views of Library files. Originals stay in place.",
                Icon::Album,
            ),
            Organizer::Edit(_) => (
                "Smart album rules",
                "Show files that match all of these rules.",
                Icon::Edit,
            ),
            Organizer::Remove(_) => (
                "Remove smart album?",
                "Only the saved rules will be removed.",
                Icon::Trash,
            ),
            Organizer::Storage => (
                "Storage",
                "Indexed Library files, including albums and walkthroughs.",
                Icon::Save,
            ),
            Organizer::Deleted => unreachable!(),
        };
        let response=Dialog::new(title,subtitle,icon,540.).modal(ctx,egui::Id::new("library-organizer"),|ui|{
            match &mut page{
                Organizer::Smart=>{
                    if self.preferences.smart_albums.is_empty(){
                        ui.strong("Keep a collection up to date");
                        ui.label("Try favorite images from the last 30 days, or videos larger than 100 MiB.");
                    }
                    let mut open=None;
                    egui::ScrollArea::vertical().max_height(285.).show(ui,|ui|{
                        for r in &self.preferences.smart_albums{
                            ui.push_id(r.id,|ui|{
                                ui.horizontal(|ui|{
                                    ui.vertical(|ui|{
                                        ui.set_width((ui.available_width()-95.).max(100.));
                                        if ui.add(egui::Button::new(RichText::new(&r.name).strong()).truncate()).clicked(){open=Some(r.id);}
                                        ui.add(egui::Label::new(RichText::new(r.summary()).small()).truncate());
                                    });
                                    if appearance::icon_button(ui,"Edit rules",Icon::Edit).clicked(){next=Some(Organizer::Edit(r.clone()));}
                                    if appearance::icon_button(ui,"Remove rules",Icon::Trash).clicked(){next=Some(Organizer::Remove(r.clone()));}
                                });ui.separator();
                            });
                        }
                    });
                    if let Some(id)=open{self.select_smart(id); switch=true;close=true;}
                    dialogs::actions(ui,|ui|{
                        if dialogs::secondary(ui,"Close",Icon::Close).clicked(){close=true;}
                        if dialogs::primary(ui,"New smart album",Icon::Create).clicked(){next=Some(Organizer::Edit(SmartAlbum::default()));}
                    });
                }
                Organizer::Edit(r)=>{
                    ui.label("Album name");
                    ui.add(egui::TextEdit::singleline(&mut r.name).desired_width(f32::INFINITY).char_limit(36).hint_text("Weekly highlights"));
                    ui.horizontal_wrapped(|ui|{
                        for (kind,name) in [(Kind::All,"All files"),(Kind::Images,"Images"),(Kind::Videos,"Videos"),(Kind::Steps,"Step captures")]{
                            ui.selectable_value(&mut r.kind,kind,name);
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut r.contains).desired_width(f32::INFINITY).char_limit(120).hint_text("File name contains…"));
                    ui.checkbox(&mut r.favorites,"Favorites only");
                    ui.horizontal_wrapped(|ui|{
                        ui.label("Capture date");
                        for (n,label) in [(0,"Any"),(1,"Today"),(7,"7 days"),(30,"30 days"),(90,"90 days")] { ui.selectable_value(&mut r.days,n,label); }
                    });
                    ui.horizontal(|ui|{
                        ui.label("Minimum size");
                        ui.add(egui::DragValue::new(&mut r.mib).range(0..=999999).suffix(" MiB"));
                        ui.weak("0 includes every size");
                    });
                    let duplicate=self.preferences.smart_albums.iter().any(|a| a.id!=r.id && a.name.to_lowercase()==r.name.trim().to_lowercase());
                    if duplicate { ui.label("Choose another album name."); }
                    dialogs::actions(ui,|ui|{
                        if dialogs::secondary(ui,"Cancel",Icon::Close).clicked(){next=Some(Organizer::Smart);}
                        if appearance::action_button(ui,"Save and view",Icon::Save,!duplicate && !r.name.trim().is_empty(),true).clicked(){
                            self.save_rule(r.clone()); switch=true;close=true;
                        }
                    });
                }
                Organizer::Remove(r)=>{
                    ui.strong(&r.name);
                    ui.label("All matching files will stay in your Library.");
                    dialogs::actions(ui,|ui|{
                        if dialogs::secondary(ui,"Cancel",Icon::Close).clicked(){next=Some(Organizer::Smart);}
                        if dialogs::primary(ui,"Remove rules",Icon::Trash).clicked(){self.remove_rule(r.id);next=Some(Organizer::Smart);}
                    });
                }
                Organizer::Storage=>{
                    if self.scanning {ui.label("Updating file sizes…");}
                    let usage=self.storage_usage.get_or_insert_with(||Usage::read(&self.entries));
                    action = usage.show(ui, &self.entries);
                    dialogs::actions(ui,|ui|{
                        if dialogs::secondary(ui,"Storage folder",Icon::Open).clicked(){action=Some(LibraryAction::Storage);}
                        if dialogs::primary(ui,"Done",Icon::Close).clicked(){close=true;}
                    });
                }
                Organizer::Deleted=>unreachable!(),
            }
        });
        if !response.should_close() && !close && action.is_none() {
            self.organizer = Some(next.unwrap_or(page));
        }
        (switch, action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(name: &str, kind: EntryKind, age: i64, size: u64) -> LibraryEntry {
        LibraryEntry {
            path: name.into(),
            name: name.into(),
            kind,
            date: chrono::Local::now().date_naive() - chrono::Duration::days(age),
            created: None,
            modified: None,
            bytes: size,
        }
    }
    #[test]
    fn smart_album_is_live_saved_and_removes_only_the_rule() {
        let mut p = LibraryPanel::default();
        p.entries = vec![
            entry("EXCEL", EntryKind::Project, 6, 1048576),
            entry("excel", EntryKind::Image, 7, 2097152),
            entry("Excel", EntryKind::Recording, 1, 2097152),
            entry("Excel2", EntryKind::Image, 5, 999),
        ];
        p.save_rule(SmartAlbum {
            name: " Report ".into(),
            kind: Kind::Images,
            days: 7,
            mib: 1,
            contains: " Excel ".into(),
            favorites: true,
            ..Default::default()
        });
        assert!(p.filtered.is_empty());
        p.preferences
            .favorites
            .extend(p.entries.iter().map(|e| e.path.clone()));
        p.collections_changed();
        p.update_filter();
        assert_eq!(p.filtered, vec![0]);
        let restored: BrowserPreferences =
            serde_json::from_str(&serde_json::to_string(&p.preferences).unwrap()).unwrap();
        assert_eq!(restored.smart_albums, p.preferences.smart_albums);
        p.remove_rule(1);
        assert_eq!(p.entries.len(), 4);
        assert_eq!(p.filtered.len(), 4);
    }
    #[test]
    fn smart_albums_follow_deletion_and_unknown_rules_never_show_all_files() {
        let mut p = LibraryPanel::default();
        p.entries = vec![
            entry("one", EntryKind::Project, 0, 10),
            entry("two", EntryKind::Recording, 0, 15),
        ];
        p.storage_usage = Some(Usage::read(&p.entries));
        p.save_rule(SmartAlbum {
            name: "Video".into(),
            kind: Kind::Videos,
            ..Default::default()
        });
        assert_eq!(p.filtered, vec![1]);
        p.storage_usage = Some(Usage::read(&p.entries));
        p.files_removed(&["two".into()]);
        assert!(p.filtered.is_empty() && p.storage_usage.is_none());
        p.select_smart(42);
        assert!(p.filtered.is_empty());
    }

    #[test]
    #[ignore = "synthetic Library workload"]
    fn benchmark_smart_album_storage() {
        let mut p = LibraryPanel::default();
        p.entries = (0..50_000)
            .map(|i| {
                entry(
                    &format!("Screen {i}"),
                    if i % 2 == 0 {
                        EntryKind::Project
                    } else {
                        EntryKind::Recording
                    },
                    i % 60,
                    i as u64 * 1024,
                )
            })
            .collect();
        let start = std::time::Instant::now();
        p.save_rule(SmartAlbum {
            name: "Recent recordings".into(),
            kind: Kind::Videos,
            contains: "screen".into(),
            days: 30,
            ..Default::default()
        });
        let filtered = start.elapsed();
        let usage = Usage::read(&p.entries);
        assert_eq!(usage.largest[0], 49_999);
        assert_eq!(p.filtered.len(), 12_505);
        let index = p.browse_index.as_ref().unwrap().order.as_ptr();
        let scan = start.elapsed() - filtered;
        for _ in 0..1000 {
            p.update_filter();
        }
        assert_eq!(index, p.browse_index.as_ref().unwrap().order.as_ptr());
        eprintln!(
            "50k files · smart filter {filtered:?} · storage {scan:?} · 1000 cached updates {:?}",
            start.elapsed() - scan - filtered
        );
    }

    #[test]
    fn storage_dialog_aligns_categories_sizes_and_actions_when_scrolling_or_narrow() {
        for (window, extra) in [(920., 0), (920., 12), (420., 12), (320., 12)] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mut panel = LibraryPanel::default();
            panel.organizer = Some(Organizer::Storage);
            panel.entries = vec![
                entry("a.mp4", EntryKind::Recording, 0, 2_100_000_000),
                entry(&"very long name ".repeat(12), EntryKind::Project, 0, 4321),
                entry("image.png", EntryKind::Image, 0, 123),
            ];
            panel
                .entries
                .extend((0..extra).map(|i| entry(&format!("item{i}"), EntryKind::Image, 0, 99)));
            let frame = |panel: &mut LibraryPanel| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(window, 840.))),
                        ..Default::default()
                    },
                    |ctx| {
                        panel.show_organizer(ctx);
                    },
                )
            };
            for _ in 0..3 {
                frame(&mut panel);
            }
            let out = frame(&mut panel);
            let text = |name: &str| {
                out.shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.job.text == name => {
                            Some(t.galley.rect.translate(t.pos.to_vec2()))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {name} at {window}"))
            };
            let left = text("Videos").left();
            for name in [
                "Images and projects",
                "Albums",
                "Step captures",
                "Largest files",
                "a.mp4",
                "image.png",
            ] {
                assert!(
                    (text(name).left() - left).abs() <= 1.,
                    "{name} at {window}: {:?}, expected {left}",
                    text(name)
                );
            }
            assert!((text("1 file").right() - text("0 files").right()).abs() <= 1.);
            let right = text("0 B").right();
            for value in [size_text(2_100_000_000), size_text(4321), size_text(123)] {
                assert!(
                    (text(&value).right() - right).abs() <= 1.,
                    "{value} at {window}"
                );
            }
            let nodes = out.platform_output.accesskit_update.unwrap().nodes;
            let mut last = right as f64;
            for label in ["Reveal file", "Review file", "Move to Trash…"] {
                let icons: Vec<_> = nodes
                    .iter()
                    .filter_map(|(_, n)| (n.label() == Some(label)).then(|| n.bounds()).flatten())
                    .collect();
                assert!(icons.len() >= 3);
                let first = icons[0];
                assert!(first.x0 > last && first.x1 < window as f64);
                assert!(
                    icons
                        .iter()
                        .all(|r| (r.x0 - first.x0).abs() < 1. && (r.x1 - first.x1).abs() < 1.)
                );
                last = first.x1;
            }
        }
    }

    #[test]
    fn storage_breakdown_counts_archives_once_and_ranks_large_files() {
        let mut entries = vec![
            entry("steps", EntryKind::StepRecording, 0, 100),
            entry("album", EntryKind::Album, 0, 150),
            entry("video", EntryKind::Recording, 0, 300),
        ];
        entries.extend((1..=100).map(|i| entry("file", EntryKind::Project, 0, i)));
        let u = Usage::read(&entries);
        assert_eq!(u.bytes, [5050, 300, 150, 100]);
        assert_eq!(u.largest.len(), 12);
        assert_eq!(&u.largest[..3], &[2, 1, 0]);
    }
}
