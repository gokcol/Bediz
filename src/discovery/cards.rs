//! Virtualized search cards. Decode just the visible thumbnails on a single
//! worker, and drop the worker queue and textures with the results.
use super::*;
use egui::{Align2, FontId, Sense, StrokeKind, TextureHandle, Ui};

const CACHE_LIMIT: usize = 24;
const PENDING_LIMIT: usize = 10;

struct Thumbnail {
    key: Item,
    texture: Option<TextureHandle>,
}

pub(super) struct Previews {
    send: mpsc::SyncSender<Item>,
    receive: mpsc::Receiver<(Item, Option<RgbaImage>)>,
    loading: Vec<Item>,
    ready: VecDeque<Thumbnail>,
}

impl Item {
    fn thumbnail(&self, cache: &library::Thumbnails) -> Result<RgbaImage, String> {
        match self.entry {
            Some(id) => album::Reader::open(&self.path)?.preview(id),
            None => Ok(library::fit_image(
                &cache.project(&self.path)?.image,
                272,
                152,
            )),
        }
    }

    pub(super) fn title(&self) -> &str {
        if self.entry.is_some() {
            self.label
                .rsplit_once(" / ")
                .map_or(&self.label, |(_, title)| title)
        } else {
            self.path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&self.label)
        }
    }

    pub(super) fn origin(&self) -> &str {
        if self.entry.is_some() {
            self.label
                .rsplit_once(" / ")
                .map_or("Album", |(name, _)| name)
        } else {
            std::path::Path::new(&self.label)
                .parent()
                .and_then(|p| p.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Library")
        }
    }
}

impl Previews {
    pub(super) fn new(ctx: &egui::Context, cache: library::Thumbnails) -> Self {
        let (send, jobs) = mpsc::sync_channel::<Item>(PENDING_LIMIT);
        let (complete, receive) = mpsc::sync_channel(PENDING_LIMIT);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for item in jobs {
                let image = item.thumbnail(&cache).ok();
                if complete.send((item, image)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            send,
            receive,
            loading: vec![],
            ready: VecDeque::new(),
        }
    }

    pub(super) fn poll(&mut self, ctx: &egui::Context) {
        for _ in 0..4 {
            let Ok((key, image)) = self.receive.try_recv() else {
                break;
            };
            self.loading.retain(|k| k != &key);
            if self.ready.len() >= CACHE_LIMIT {
                self.ready.pop_front();
            }
            self.ready.push_back(Thumbnail {
                key,
                texture: image.map(|i| load_texture(ctx, "search-card", &i)),
            });
        }
        if !self.loading.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn paint(&mut self, ui: &Ui, item: &Item, bounds: Rect) {
        let p = appearance::palette(ui.ctx());
        let painter = ui.painter();
        painter.rect_filled(bounds, 6, p.base);
        if let Some(i) = self.ready.iter().position(|t| t.key == *item) {
            let thumb = self.ready.remove(i).unwrap();
            if let Some(t) = &thumb.texture {
                let room = bounds.shrink(3.).size();
                let scale = (room / t.size_vec2()).min_elem();
                let rect = Rect::from_center_size(bounds.center(), scale * t.size_vec2());
                painter.image(
                    t.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::WHITE,
                );
            } else {
                appearance::icon(painter, bounds.center(), Icon::Info, p.muted, 18.);
            }
            self.ready.push_back(thumb);
        } else {
            if self.loading.len() < PENDING_LIMIT
                && !self.loading.contains(item)
                && self.send.try_send(item.clone()).is_ok()
            {
                self.loading.push(item.clone());
            }
            appearance::icon(painter, bounds.center(), Icon::View, p.muted, 20.);
        }
        painter.rect_stroke(bounds, 6, Stroke::new(1_f32, p.border), StrokeKind::Inside);
    }
}

fn line(ui: &Ui, left: Pos2, width: f32, value: &str, font: FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(value.to_owned(), font, color);
    job.wrap.max_width = width.max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let text = ui.painter().layout_job(job);
    ui.painter()
        .galley(left - Vec2::new(0., text.size().y * 0.5), text, color);
}

fn pill(ui: &Ui, top_left: Pos2, icon: Icon, label: &str, tone: Color32) {
    let p = appearance::palette(ui.ctx());
    let text =
        ui.painter()
            .layout_no_wrap(label.to_owned(), appearance::heading(ui.ctx(), 11.), tone);
    let rect = Rect::from_min_size(top_left, Vec2::new(text.size().x + 31., 21.));
    ui.painter()
        .rect_filled(rect, 10, p.surface.lerp_to_gamma(tone, 0.12));
    appearance::icon(
        ui.painter(),
        rect.left_center() + Vec2::new(11., 0.),
        icon,
        tone,
        12.,
    );
    ui.painter().galley(
        rect.left_center() + Vec2::new(21., -text.size().y / 2.),
        text,
        tone,
    );
}

pub(super) enum Action {
    Open(Item),
    Compare([Item; 2]),
}

pub(super) fn controls(ui: &mut Ui, state: &mut Search, albums: bool) {
    let busy = state.pending.is_some();
    let room = if busy { 68. } else { 214. };
    let remaining = ui.available_size_before_wrap().x;
    if remaining > room + 8. {
        ui.add_space(remaining - room - 8.);
    }
    ui.allocate_ui_with_layout(
        Vec2::new(room, 30.),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            result_buttons(ui, state, albums, busy);
        },
    );
}

fn result_buttons(ui: &mut Ui, state: &mut Search, albums: bool, busy: bool) {
    if !busy {
        let previous = state.order;
        egui::ComboBox::from_id_salt("find-sort")
            .width(132.)
            .selected_text(state.order.label(albums))
            .show_ui(ui, |ui| {
                for order in [
                    Order::Newest,
                    Order::Oldest,
                    Order::Name,
                    Order::ReverseName,
                    Order::Location,
                ] {
                    if ui
                        .selectable_value(&mut state.order, order, order.label(albums))
                        .clicked()
                    {
                        ui.close();
                    }
                }
            })
            .response
            .hover_hint(if state.duplicates {
                "Sort pairs by the first capture"
            } else {
                "Sort results"
            });
        if state.order != previous {
            state.sort_results();
        }
    }
    let p = appearance::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for (view, label, icon) in [
            (GalleryView::Grid, "Thumbnails", Icon::Library),
            (GalleryView::List, "List view", Icon::List),
        ] {
            let selected = state.view == view;
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    selected,
                    label,
                )
            });
            let color = appearance::satin_button(
                ui,
                rect,
                &response,
                selected,
                if selected { p.highlight() } else { p.muted },
            );
            appearance::icon(ui.painter(), rect.center(), icon, color, 17.);
            if response.hover_hint(label).clicked() && !selected {
                state.view = view;
                state.generation = state.generation.wrapping_add(1);
            }
        }
    });
}

pub(super) fn row(
    ui: &mut Ui,
    previews: Option<&mut Previews>,
    hit: &Hit,
    height: f32,
) -> Option<Action> {
    let p = appearance::palette(ui.ctx());
    let pair = hit.paired.as_ref();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let hovered = response.hovered() || response.has_focus();
    let accent = p.highlight();
    let (fill, edge) = if hovered {
        (p.surface.lerp_to_gamma(accent, 0.05), accent)
    } else {
        (p.surface, p.border)
    };
    ui.painter()
        .rect(rect, 10, fill, Stroke::new(1_f32, edge), StrokeKind::Inside);
    let inner = rect.shrink(9.);
    let width = inner.width();
    let center = rect.center().y;
    let right = inner.right() - if width > 340. { 34. } else { 0. };
    let compact = previews.is_none();
    let x = if let Some(previews) = previews {
        let preview_width = if pair.is_some() {
            (width * 0.19).min(114.)
        } else {
            (width * 0.30).min(138.)
        };
        let mut cover = Rect::from_min_size(inner.min, Vec2::new(preview_width, inner.height()));
        previews.paint(ui, &hit.item, cover);
        if let Some((other, _)) = pair {
            cover = cover.translate(Vec2::new(preview_width + 5., 0.));
            previews.paint(ui, other, cover);
        }
        cover.right() + 12.
    } else {
        let icon = if pair.is_some() {
            Icon::Copy
        } else if hit.item.entry.is_some() {
            Icon::Album
        } else {
            Icon::Library
        };
        appearance::icon(
            ui.painter(),
            inner.left_center() + Vec2::new(10., 0.),
            icon,
            accent,
            16.,
        );
        inner.left() + 28.
    };
    let available = right - x;
    let label = if let Some((other, exact)) = pair {
        let (name, tone, icon) = if *exact {
            (
                "Matching pixels",
                if p.is_dark() {
                    Color32::from_rgb(89, 222, 195)
                } else {
                    Color32::from_rgb(0, 111, 94)
                },
                Icon::Check,
            )
        } else {
            (
                "Similar",
                if p.is_dark() {
                    Color32::from_rgb(255, 193, 105)
                } else {
                    Color32::from_rgb(157, 86, 16)
                },
                Icon::Eye,
            )
        };
        let mut name_width = available;
        if compact && available > 250. {
            pill(ui, Pos2::new(right - 123., center - 10.5), icon, name, tone);
            name_width -= 130.;
        } else if compact {
            appearance::icon(ui.painter(), Pos2::new(right - 8., center), icon, tone, 14.);
            name_width -= 20.;
        } else if available > 135. {
            pill(ui, Pos2::new(x, inner.top()), icon, name, tone);
        } else {
            line(
                ui,
                Pos2::new(x, center - 26.),
                available,
                name,
                FontId::proportional(11.),
                tone,
            );
        }
        for (i, item) in [&hit.item, other].into_iter().enumerate() {
            let name = if other.title() == hit.item.title() {
                &item.label
            } else {
                item.title()
            };
            line(
                ui,
                Pos2::new(
                    x,
                    center
                        + if compact {
                            -9. + i as f32 * 18.
                        } else {
                            -1. + i as f32 * 23.
                        },
                ),
                name_width,
                name,
                appearance::heading(ui.ctx(), 13.),
                p.ink,
            );
        }
        format!(
            "Compare side by side · {} and {} · {name}",
            hit.item.label, other.label
        )
    } else {
        let item = &hit.item;
        let date = item.date.map(|d| d.format("%b %-d, %Y").to_string());
        let show_date = available > 240. && date.is_some();
        let title_y = if compact { center - 9. } else { center };
        if show_date {
            ui.painter().text(
                Pos2::new(right, if compact { title_y } else { center - 25. }),
                Align2::RIGHT_CENTER,
                date.as_deref().unwrap_or_default(),
                FontId::proportional(11.),
                p.muted,
            );
        }
        if !compact {
            let source = if item.entry.is_some() {
                Icon::Album
            } else {
                Icon::Library
            };
            let pos = Pos2::new(x, center - 25.);
            appearance::icon(ui.painter(), pos + Vec2::new(7., 0.), source, accent, 14.);
            line(
                ui,
                pos + Vec2::new(19., 0.),
                available - 19. - if show_date { 92. } else { 0. },
                item.origin(),
                FontId::proportional(12.),
                p.muted,
            );
        }
        line(
            ui,
            Pos2::new(x, title_y),
            available - if compact && show_date { 92. } else { 0. },
            item.title(),
            appearance::heading(ui.ctx(), if compact { 13. } else { 15. }),
            p.ink,
        );
        if let Some(snippet) = &hit.snippet {
            snippet.paint(
                ui,
                Pos2::new(x, center + if compact { 9. } else { 25. }),
                available,
            );
        }
        format!("Open {}", item.label)
    };
    if width > 340. {
        let center = inner.right_center() - Vec2::new(13., 0.);
        if hovered {
            ui.painter().circle_filled(center, 13., accent);
        }
        appearance::icon(
            ui.painter(),
            center,
            if pair.is_some() {
                Icon::Eye
            } else {
                Icon::Forward
            },
            if hovered { p.on_highlight() } else { p.muted },
            16.,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &label)
    });
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint(label)
        .clicked()
    {
        return Some(match pair {
            Some((other, _)) => Action::Compare([hit.item.clone(), other.clone()]),
            None => Action::Open(hit.item.clone()),
        });
    }
    None
}

impl Snippet {
    fn paint(&self, ui: &Ui, left: Pos2, width: f32) {
        let p = appearance::palette(ui.ctx());
        let mut job = egui::text::LayoutJob::default();
        let regular = egui::TextFormat::simple(FontId::proportional(12.), p.muted);
        if width > 210. {
            job.append(&self.before, 0., regular.clone());
        }
        let emphasis = egui::TextFormat {
            background: p.surface.lerp_to_gamma(p.highlight(), 0.18),
            color: p.ink,
            font_id: appearance::heading(ui.ctx(), 12.),
            ..Default::default()
        };
        job.append(&self.term, 0., emphasis);
        job.append(&self.after, 0., regular);
        job.wrap.max_width = width.max(1.);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = ui.painter().layout_job(job);
        ui.painter()
            .galley(left - Vec2::new(0., galley.size().y / 2.), galley, p.ink);
    }
}

pub(super) fn empty(ui: &mut Ui, duplicates: bool) {
    let p = appearance::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 84.), Sense::hover());
    ui.painter().rect_filled(rect, 10, p.surface);
    let c = rect.center() - Vec2::new(0., 13.);
    ui.painter()
        .circle_filled(c, 17., p.surface.lerp_to_gamma(p.highlight(), 0.12));
    appearance::icon(
        ui.painter(),
        c,
        if duplicates {
            Icon::Check
        } else {
            Icon::Search
        },
        p.highlight(),
        19.,
    );
    ui.painter().text(
        c + Vec2::new(0., 31.),
        Align2::CENTER_CENTER,
        if duplicates {
            "No duplicate pairs found"
        } else {
            "No matches. Try a shorter phrase."
        },
        FontId::proportional(13.),
        p.muted,
    );
}
