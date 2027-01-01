//! Library and Recents → album. Only the review page can dispatch a move.
use super::*;
use crate::{
    appearance::{Icon, TileTone},
    dialogs,
    storage::Settings,
};
use egui::{Align, Align2, Layout, Sense, Ui, vec2};

#[derive(Default)]
pub(crate) struct MovePicker {
    pub(crate) destination: Option<PathBuf>,
    pub(crate) reviewing: bool,
    query: String,
    scroll: f32,
}

pub(crate) enum PickerAction {
    KeepOpen,
    Cancel,
    NewAlbum(String),
    Confirm(PathBuf),
}

impl MovePicker {
    pub(crate) fn review_created(&mut self, path: PathBuf) {
        self.query.clear();
        self.scroll = 0.;
        self.destination = Some(path);
        self.reviewing = true;
    }

    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        library: &mut LibraryPanel,
        settings: &Settings,
        paths: &[PathBuf],
    ) -> PickerAction {
        library.update_index(ctx, &settings.output_dir);
        let albums = library.album_entries(
            settings
                .recent_files
                .iter()
                .chain(settings.album_capture.known_paths()),
        );
        let selected = albums
            .iter()
            .position(|e| Some(&e.path) == self.destination.as_ref());
        if let Some(index) = selected {
            library.request_preview(&albums[index]);
        } else if !library.scanning {
            self.destination = None;
            self.reviewing = false;
        }
        // Render only the front of the stack. Never decode a whole multi-selection.
        for path in paths.iter().take(3) {
            if !library.previews.contains_key(path) || library.outdated_previews.contains(path) {
                library.request_preview(&LibraryEntry {
                    path: path.clone(),
                    name: String::new(),
                    kind: EntryKind::Project,
                    date: chrono::Local::now().date_naive(),
                    modified: None,
                    created: None,
                    bytes: 0,
                });
            }
        }
        let reviewing = self.reviewing;
        let palette = appearance::palette(ctx);
        let width =
            (ctx.content_rect().width() - 64.).clamp(210., if reviewing { 430. } else { 556. });
        let mut action = PickerAction::KeepOpen;
        let modal = egui::Modal::new(egui::Id::new(("album-move", reviewing)))
            .frame(
                dialogs::surface(ctx)
                    .fill(palette.surface)
                    .inner_margin(18)
                    .corner_radius(17),
            )
            .backdrop_color(Color32::from_black_alpha(88))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = vec2(9., 12.);
                let review_title = selected
                    .filter(|_| reviewing)
                    .map(|index| library.album_title(&albums[index].path));
                let close = header(ui, library, paths, review_title.as_deref());
                if reviewing {
                    if let Some(index) = selected {
                        let entry = &albums[index];
                        let height = (ctx.content_rect().height()
                            - if width < 300. { 218. } else { 180. })
                        .max(72.);
                        egui::ScrollArea::vertical()
                            .max_height(height)
                            .min_scrolled_height(0.)
                            .auto_shrink([false, true])
                            .show(ui, |ui| review(ui, library, paths, &entry.path));
                        ui.separator();
                        ui.allocate_ui_with_layout(
                            vec2(width, 35.),
                            Layout::right_to_left(Align::Center).with_main_wrap(true),
                            |ui| {
                                let label = if paths.len() == 1 {
                                    "Move image".to_owned()
                                } else {
                                    format!("Move {} images", paths.len())
                                };
                                if primary(ui, &label, true).clicked() {
                                    action = PickerAction::Confirm(entry.path.clone());
                                }
                                if cancel(ui).clicked() {
                                    action = PickerAction::Cancel
                                }
                                ui.allocate_ui_with_layout(
                                    vec2(ui.available_width().max(68.), 35.),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        if appearance::action_button(
                                            ui,
                                            "Back",
                                            Icon::Back,
                                            true,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            self.reviewing = false;
                                        }
                                    },
                                );
                            },
                        );
                    } else {
                        ui.spinner();
                    }
                } else {
                    self.gallery(ui, library, albums, &mut action);
                }
                if close {
                    action = PickerAction::Cancel
                }
            });
        if modal.should_close() {
            if reviewing && !modal.backdrop_response.clicked() {
                self.reviewing = false;
            } else {
                action = PickerAction::Cancel;
            }
        }
        if self.reviewing != reviewing {
            ctx.request_repaint()
        }
        action
    }

    fn gallery(
        &mut self,
        ui: &mut Ui,
        library: &mut LibraryPanel,
        mut entries: Arc<Vec<LibraryEntry>>,
        action: &mut PickerAction,
    ) {
        let palette = appearance::palette(ui.ctx());
        let total = entries.len();
        let search = egui::Frame::new()
            .fill(palette.base)
            .inner_margin(8)
            .corner_radius(9)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(17.), Sense::hover());
                    appearance::icon(
                        ui.painter(),
                        rect.center(),
                        Icon::Search,
                        palette.muted,
                        16.,
                    );
                    let width = (ui.available_width() - 93.).max(65.);
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text("Search albums")
                            .desired_width(width)
                            .frame(false)
                            .char_limit(crate::album::TITLE_LIMIT),
                    );
                    if edit.changed() {
                        self.scroll = 0.
                    }
                    edit
                })
                .inner
            });
        let search_rect = search.response.rect;
        if search.inner.has_focus() {
            ui.painter().rect_stroke(
                search_rect,
                9,
                Stroke::new(1.5_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        let query = self.query.trim().to_lowercase();
        let mut searching = library.scanning || library.needs_scan;
        if !query.is_empty() {
            searching |= library.request_album_titles(&entries);
            Arc::make_mut(&mut entries)
                .retain(|e| library.album_title(&e.path).to_lowercase().contains(&query));
            if searching {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let count = entries.len();
        ui.painter().text(
            search_rect.right_center() - vec2(11., 0.),
            Align2::RIGHT_CENTER,
            if searching {
                "Searching…".to_owned()
            } else if count == 1 {
                "1 album".into()
            } else {
                format!("{count} albums")
            },
            FontId::proportional(12.),
            appearance::satin_label_color(ui.ctx(), false),
        );
        let columns = if ui.available_width() >= 490. {
            3
        } else if ui.available_width() >= 300. {
            2
        } else {
            1
        };
        let gap = 8.;
        let cell_height = (((ui.available_width() + gap) / columns as f32 - gap - 10.) / 1.88)
            .clamp(65., 100.)
            + 51.;
        // Keep the search field and footer stationary while results change.
        let rows = total.div_ceil(columns).clamp(1, 2);
        let height = ((cell_height + gap) * rows as f32 - gap)
            .min((ui.ctx().content_rect().height() - 235.).max(62.));
        if entries.is_empty() {
            let message = if searching {
                "Finding your albums…"
            } else if total > 0 {
                "No matching albums"
            } else {
                library
                    .error
                    .as_deref()
                    .unwrap_or("Choose New album to create your first album.")
            };
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), height),
                Layout::centered_and_justified(egui::Direction::TopDown),
                |ui| ui.label(RichText::new(message).color(palette.muted)),
            );
        } else {
            let mut visible = Vec::new();
            self.scroll = ui
                .scope(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(gap);
                    egui::ScrollArea::vertical()
                        .id_salt("album-covers")
                        .vertical_scroll_offset(self.scroll)
                        .min_scrolled_height(height)
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show_rows(ui, cell_height, count.div_ceil(columns), |ui, rows| {
                            let width = (ui.available_width() + gap) / columns as f32 - gap;
                            for row in rows {
                                ui.horizontal(|ui| {
                                    for entry in entries.iter().skip(row * columns).take(columns) {
                                        visible.push(entry.path.clone());
                                        library.request_preview(entry);
                                        let selected =
                                            self.destination.as_ref() == Some(&entry.path);
                                        let response = ui
                                            .push_id(&entry.path, |ui| {
                                                card(
                                                    ui,
                                                    library,
                                                    &entry.path,
                                                    selected,
                                                    vec2(width, cell_height),
                                                )
                                            })
                                            .inner;
                                        if response.clicked() {
                                            self.reviewing = selected && response.double_clicked();
                                            self.destination = Some(entry.path.clone());
                                            ui.ctx().request_repaint();
                                        }
                                    }
                                });
                            }
                        })
                        .state
                        .offset
                        .y
                })
                .inner;
            library.check_paths(ui.ctx(), &visible);
        }
        let destination = self
            .destination
            .as_ref()
            .filter(|p| entries.iter().any(|e| &e.path == *p));
        ui.separator();
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 35.),
            Layout::right_to_left(Align::Center).with_main_wrap(true),
            |ui| {
                if primary(ui, "Review move", destination.is_some()).clicked() {
                    self.reviewing = true;
                }
                if cancel(ui).clicked() {
                    *action = PickerAction::Cancel
                }
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width().max(30.), 35.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        let new = if ui.available_width() >= 130. {
                            appearance::action_button(ui, "New album", Icon::Create, true, false)
                        } else {
                            appearance::document_icon_button(ui, "New album", Icon::Create)
                        };
                        if new.clicked() {
                            *action = PickerAction::NewAlbum(self.query.trim().to_owned());
                        }
                        if let Some(path) = destination
                            && ui.available_width() > 100.
                        {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(17.), Sense::hover());
                            appearance::icon(
                                ui.painter(),
                                r.center(),
                                Icon::Album,
                                accent(palette),
                                16.,
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(library.album_title(path))
                                        .size(13.)
                                        .color(palette.ink),
                                )
                                .truncate(),
                            )
                            .hover_hint(path.display().to_string());
                        }
                    },
                );
            },
        );
    }
}

fn accent(p: appearance::Palette) -> Color32 {
    if p.is_dark() { p.ginger } else { p.accent }
}

fn header(
    ui: &mut Ui,
    library: &mut LibraryPanel,
    paths: &[PathBuf],
    destination: Option<&str>,
) -> bool {
    let palette = appearance::palette(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
    let stack = Rect::from_center_size(r.left_center() + vec2(29., 0.), vec2(46., 31.));
    let width = r.width() - 105.;
    let font = if width < 180. { 16. } else { 20. };
    if let Some(title) = destination {
        appearance::sculpted_icon(
            ui.painter(),
            stack.center(),
            Icon::Album,
            TileTone::Teal,
            36.,
            None,
        );
        let heading = if paths.len() == 1 {
            format!("Move this image to {title}?")
        } else {
            format!("Move {} images to {title}?", paths.len())
        };
        let mut job =
            egui::text::LayoutJob::simple(heading, FontId::proportional(font), palette.ink, width);
        job.wrap.max_rows = 2;
        let text = ui.painter().layout_job(job);
        ui.painter().galley(
            r.left_center() + vec2(69., -text.size().y / 2.),
            text,
            palette.ink,
        );
    } else {
        source_stack(ui, library, stack, paths);
        clipped_label(
            ui,
            r.min + vec2(69., 1.),
            width,
            "Move to Album",
            font,
            palette.ink,
        );
        let subtitle = if paths.len() == 1 {
            "1 image selected".into()
        } else {
            format!("{} images selected", paths.len())
        };
        clipped_label(
            ui,
            r.min + vec2(69., 27.),
            width,
            &subtitle,
            12.5,
            appearance::satin_label_color(ui.ctx(), false),
        );
    }
    let close = Rect::from_center_size(r.right_center() - vec2(15., 0.), Vec2::splat(30.));
    let response = ui.interact(close, ui.id().with("close-move"), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Cancel move"));
    ui.painter().circle_filled(
        close.center(),
        15.,
        if response.hovered() || response.has_focus() {
            palette.cream
        } else {
            palette.base
        },
    );
    appearance::icon(ui.painter(), close.center(), Icon::Close, palette.ink, 14.);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint("Cancel move")
        .clicked()
}

fn primary(ui: &mut Ui, label: &str, enabled: bool) -> egui::Response {
    let p = appearance::palette(ui.ctx());
    ui.add_enabled(
        enabled,
        egui::Button::new(
            RichText::new(label)
                .size(13.5)
                .strong()
                .color(Color32::WHITE),
        )
        .min_size(vec2(120., 35.))
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(9),
    )
}
fn cancel(ui: &mut Ui) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new("Cancel").size(13.5))
            .min_size(vec2(73., 35.))
            .corner_radius(9),
    )
}

fn source_stack(ui: &Ui, library: &mut LibraryPanel, rect: Rect, paths: &[PathBuf]) {
    let p = appearance::palette(ui.ctx());
    for (index, path) in paths.iter().take(3).enumerate().rev() {
        let r = rect.translate(match index {
            2 => vec2(-5., -5.),
            1 => vec2(5., -2.),
            _ => vec2(0., 3.),
        });
        ui.painter().rect_filled(r.expand(2.), 7, p.surface);
        ui.painter().rect_stroke(
            r.expand(2.),
            7,
            Stroke::new(1_f32, p.border),
            egui::StrokeKind::Outside,
        );
        cover(ui, library, path, r, 5, Icon::View);
    }
}

/// Center-crop for the thumbnail only, keeping the actual project intact.
pub(super) fn cover(
    ui: &Ui,
    library: &mut LibraryPanel,
    path: &Path,
    rect: Rect,
    radius: u8,
    fallback: Icon,
) {
    let p = appearance::palette(ui.ctx());
    let painter = ui.painter();
    painter.rect_filled(rect, radius, p.base);
    if let Some(cached) = library.previews.get_mut(path) {
        cached.used = library.frame;
        if let Preview::Ready { texture, album, .. } = &cached.preview
            && album.as_ref().is_none_or(|album| album.captures > 0)
        {
            let size = texture.size_vec2();
            let fit = rect.size() / size;
            let uv = Rect::from_center_size(egui::pos2(0.5, 0.5), fit / fit.max_elem());
            painter.add(
                egui::epaint::RectShape::filled(rect, radius, Color32::WHITE)
                    .with_texture(texture.id(), uv),
            );
            return;
        }
    }
    painter.rect_filled(rect, radius, p.cream);
    appearance::sculpted_icon(
        painter,
        rect.center(),
        fallback,
        TileTone::Teal,
        (rect.height() * 0.54).min(35.),
        None,
    );
}

fn card(
    ui: &mut Ui,
    library: &mut LibraryPanel,
    path: &Path,
    selected: bool,
    size: Vec2,
) -> egui::Response {
    let title = library.album_title(path);
    let (r, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            &title,
        )
    });
    let p = appearance::palette(ui.ctx());
    let preview = Rect::from_min_max(r.min + Vec2::splat(5.), r.max - vec2(5., 46.));
    cover(ui, library, path, preview, 11, Icon::Album);
    if selected || response.has_focus() || response.hovered() {
        ui.painter().rect_stroke(
            preview.expand(3.),
            14,
            if selected {
                Stroke::new(2.3_f32, accent(p))
            } else {
                Stroke::new(
                    1_f32,
                    if response.has_focus() {
                        accent(p)
                    } else {
                        p.muted
                    },
                )
            },
            egui::StrokeKind::Inside,
        );
    }
    if selected {
        let center = preview.right_top() + vec2(-18., 18.);
        ui.painter()
            .circle(center, 10., p.accent, Stroke::new(1.5_f32, Color32::WHITE));
        appearance::icon(ui.painter(), center, Icon::Check, Color32::WHITE, 12.);
    }
    let pos = preview.left_bottom();
    clipped_label(
        ui,
        pos + vec2(0., 7.),
        preview.width(),
        &title,
        14.,
        if selected { accent(p) } else { p.ink },
    );
    let caption = match library.album_summary(path) {
        Some(summary) => capture_count(summary.captures),
        None if library.previews.contains_key(path) => "Preview unavailable".into(),
        None => "Loading cover…".into(),
    };
    clipped_label(
        ui,
        pos + vec2(0., 26.),
        preview.width(),
        &caption,
        12.,
        appearance::satin_label_color(ui.ctx(), false),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint_ui(|ui| {
            ui.strong(title);
            if let Some(summary) = library.album_summary(path)
                && !summary.description.is_empty()
            {
                ui.label(&summary.description);
            }
            ui.weak(path.display().to_string());
        })
}

fn capture_count(n: usize) -> String {
    if n == 1 {
        "1 capture".into()
    } else {
        format!("{n} captures")
    }
}

fn review(ui: &mut Ui, library: &mut LibraryPanel, paths: &[PathBuf], destination: &Path) {
    let p = appearance::palette(ui.ctx());
    let (r, preview) = ui.allocate_exact_size(vec2(ui.available_width(), 144.), Sense::hover());
    ui.painter().rect_filled(r, 12, p.base);
    let target = library.album_title(destination);
    let width = r.width() * 0.5 - 27.;
    let image = vec2((width - 8.).min(110.), 62.);
    let left = r.left() + r.width() * 0.25;
    let right = r.right() - r.width() * 0.25;
    let y = r.top() + 47.;
    source_stack(
        ui,
        library,
        Rect::from_center_size(egui::pos2(left, y), image),
        paths,
    );
    appearance::icon(
        ui.painter(),
        egui::pos2(r.center().x, y),
        Icon::Forward,
        accent(p),
        24.,
    );
    cover(
        ui,
        library,
        destination,
        Rect::from_center_size(egui::pos2(right, y), image),
        7,
        Icon::Album,
    );
    let n = paths.len();
    let selected = format!("{n} selected");
    let count = library
        .album_summary(destination)
        .map(|s| capture_count(s.captures))
        .unwrap_or_default();
    for (x, title, detail) in [(left, "Images", selected), (right, &target, count)] {
        for (dy, text, font, color) in [
            (91., title, 14., p.ink),
            (
                112.,
                detail.as_str(),
                12.,
                appearance::satin_label_color(ui.ctx(), false),
            ),
        ] {
            let mut job = egui::text::LayoutJob::simple_singleline(
                text.to_owned(),
                FontId::proportional(font),
                color,
            );
            job.wrap.max_rows = 1;
            job.wrap.max_width = width;
            job.wrap.break_anywhere = true;
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(
                egui::pos2(x - galley.size().x * 0.5, r.top() + dy),
                galley,
                color,
            );
        }
    }
    preview.hover_hint(format!("{target}\n{}", destination.display()));
    // Long or similar names need a readable destination even at compact widths.
    if ui
        .painter()
        .layout_no_wrap(target.clone(), FontId::proportional(14.), p.ink)
        .size()
        .x
        > width
    {
        ui.add(egui::Label::new(RichText::new(&target).strong()).wrap());
    }
    let trash = if cfg!(target_os = "windows") {
        "the Recycle Bin"
    } else {
        "Trash"
    };
    let line = if n == 1 {
        format!("The project stays editable in the album. The standalone file goes to {trash}.")
    } else {
        format!("Projects stay editable in the album. The standalone files go to {trash}.")
    };
    for (icon, text) in [
        (Icon::Layers, line.as_str()),
        (
            Icon::Back,
            "You can undo your last move during this session.",
        ),
    ] {
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(17.), Sense::hover());
            appearance::icon(
                ui.painter(),
                r.center(),
                icon,
                appearance::satin_label_color(ui.ctx(), false),
                15.,
            );
            ui.add(egui::Label::new(RichText::new(text).size(13.5).color(p.ink)).wrap());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_gallery_reflows_and_keeps_actions_on_screen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut settings = Settings {
            output_dir: tmp.path().into(),
            ..Default::default()
        };
        for n in 1..=6 {
            let (path, _) = crate::album::create(
                tmp.path(),
                &format!("Album {n}"),
                crate::album::Layout::Walkthrough,
            )
            .unwrap();
            settings.recent_files.push(path);
        }
        let ctx = egui::Context::default();
        appearance::apply(&ctx);
        let mut library = LibraryPanel::default();
        let paths = vec![tmp.path().join("unavailable.myimage")];
        for (size, columns) in [
            (vec2(1000., 750.), 3),
            (vec2(480., 480.), 2),
            (vec2(320., 415.), 1),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            for reviewing in [false, true] {
                let mut picker = MovePicker {
                    destination: Some(settings.recent_files[0].clone()),
                    reviewing,
                    ..Default::default()
                };
                let mut frame = || {
                    ctx.run(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ctx| {
                            assert!(matches!(
                                picker.show(ctx, &mut library, &settings, &paths),
                                PickerAction::KeepOpen
                            ));
                        },
                    )
                };
                for _ in 0..3 {
                    frame();
                }
                let output = frame();
                let text: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|s| {
                        if let egui::Shape::Text(t) = &s.shape {
                            Some((
                                t.galley.job.text.as_str(),
                                Rect::from_min_size(t.pos, t.galley.size()),
                            ))
                        } else {
                            None
                        }
                    })
                    .collect();
                for label in if reviewing {
                    vec!["Back", "Cancel", "Move image"]
                } else if size.x >= 480. {
                    vec!["Search albums", "New album", "Cancel", "Review move"]
                } else {
                    vec!["Search albums", "Cancel", "Review move"]
                } {
                    let (_, r) = text
                        .iter()
                        .find(|(s, _)| *s == label)
                        .unwrap_or_else(|| panic!("Missing {label} at {size:?}: {text:?}"));
                    assert!(
                        screen.contains_rect(*r),
                        "{label} is outside {screen:?}: {r:?}"
                    );
                }
                if !reviewing {
                    let row_y = text
                        .iter()
                        .find(|(s, _)| s.starts_with("Album "))
                        .unwrap()
                        .1
                        .top();
                    assert_eq!(text.iter().filter(|(s,r)|s.starts_with("Album ")&&(r.top()-row_y).abs()<1.).count(),columns,"{text:?}");
                }
            }
        }
    }
}
