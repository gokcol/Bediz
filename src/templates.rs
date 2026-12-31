use crate::appearance::{self, Icon, TileTone};
use crate::document::{Annotation, AnnotationKind, Document, Point};
use eframe::egui::{self, Color32, Rect, Vec2};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Blank,
    Single,
    TwoSteps,
    ThreeSteps,
    FourSteps,
    BeforeAfter,
    Landscape,
}
pub const KINDS: [Kind; 7] = [
    Kind::Blank,
    Kind::Single,
    Kind::TwoSteps,
    Kind::ThreeSteps,
    Kind::FourSteps,
    Kind::BeforeAfter,
    Kind::Landscape,
];
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Blank => "Blank canvas",
            Self::Single => "Visual overview",
            Self::TwoSteps => "Two-step guide",
            Self::ThreeSteps => "Three-step guide",
            Self::FourSteps => "Four-step guide",
            Self::BeforeAfter => "Before / after",
            Self::Landscape => "Landscape walkthrough",
        }
    }
    fn size(self) -> [u32; 2] {
        match self {
            Self::Blank => [1200, 800],
            Self::BeforeAfter | Self::Landscape => [1600, 1000],
            _ => [1000, 1400],
        }
    }
    fn slots(self) -> Vec<[f32; 4]> {
        match self {
            Self::Blank => vec![],
            Self::Single => vec![[70., 220., 860., 790.]],
            Self::TwoSteps => vec![[70., 210., 860., 420.], [70., 790., 860., 420.]],
            Self::ThreeSteps => (0..3)
                .map(|i| [70., 210. + i as f32 * 380., 500., 270.])
                .collect(),
            Self::FourSteps => (0..4)
                .map(|i| {
                    [
                        70. + (i % 2) as f32 * 450.,
                        220. + (i / 2) as f32 * 560.,
                        410.,
                        390.,
                    ]
                })
                .collect(),
            Self::BeforeAfter => vec![[70., 230., 700., 560.], [830., 230., 700., 560.]],
            Self::Landscape => (0..3)
                .map(|i| [65. + i as f32 * 510., 230., 460., 500.])
                .collect(),
        }
    }
}
#[derive(Clone)]
pub struct Spec {
    pub kind: Kind,
    pub title: String,
    pub size: [u32; 2],
    pub background: [u8; 4],
}
pub struct CreatePanel {
    kind: Kind,
    last_card_click: Option<f64>,
    title: String,
    size: [u32; 2],
    background: [u8; 4],
}
impl Default for CreatePanel {
    fn default() -> Self {
        Self {
            kind: Kind::TwoSteps,
            last_card_click: None,
            title: "How to get started".into(),
            size: Kind::Blank.size(),
            background: [255; 4],
        }
    }
}
impl Kind {
    fn tone(self) -> TileTone {
        match self {
            Self::Blank => TileTone::Slate,
            Self::Single | Self::FourSteps => TileTone::Blue,
            Self::TwoSteps | Self::Landscape => TileTone::Teal,
            Self::ThreeSteps => TileTone::Violet,
            Self::BeforeAfter => TileTone::Clay,
        }
    }

    // Draw directly at display resolution, even for a custom 4096px canvas.
    fn preview(self, ui: &egui::Ui, bounds: Rect, detail: Option<&CreatePanel>) {
        let p = appearance::palette(ui.ctx());
        let tone = appearance::satin_ink(ui.ctx(), self.tone());
        let painter = ui
            .painter()
            .with_clip_rect(bounds.intersect(ui.clip_rect()));
        painter.rect_filled(
            bounds,
            8,
            p.surface
                .lerp_to_gamma(tone, if p.is_dark() { 0.17 } else { 0.10 }),
        );
        let [w, h] = detail.map_or_else(|| self.size(), CreatePanel::dimensions);
        let scale = ((bounds.width() - 20.) / w as f32).min((bounds.height() - 20.) / h as f32);
        let page = Rect::from_center_size(bounds.center(), Vec2::new(w as f32, h as f32) * scale);
        painter.add(
            egui::Shadow {
                offset: [0, 2],
                blur: 5,
                spread: 0,
                color: Color32::from_black_alpha(42),
            }
            .as_shape(page, 2),
        );
        let mut fill = Color32::WHITE;
        if self == Self::Blank
            && let Some(panel) = detail
        {
            let [r, g, b, a] = panel.background;
            fill = Color32::from_rgba_unmultiplied(r, g, b, a);
            if a < 255 {
                egui::color_picker::show_color_at(&painter, Color32::TRANSPARENT, page);
            }
        }
        painter.rect_filled(page, 2, fill);
        if self == Self::Blank {
            if detail.is_none() {
                appearance::icon(&painter, page.center(), Icon::Create, tone, 19.);
            }
            return;
        }
        let mark = |x, y, width, height, color| {
            painter.rect_filled(
                Rect::from_min_size(
                    page.min + Vec2::new(x, y) * scale,
                    Vec2::new(width, height) * scale,
                ),
                1,
                color,
            );
        };
        let slate = Color32::from_rgb(155, 173, 196);
        if let Some(panel) = detail {
            let title = panel.title.trim();
            painter.with_clip_rect(page.shrink(1.)).text(
                page.min + Vec2::new(70., 47.) * scale,
                egui::Align2::LEFT_TOP,
                if title.is_empty() { self.name() } else { title },
                appearance::heading(ui.ctx(), (48. * scale).max(9.)),
                Color32::from_rgb(0, 115, 128),
            );
        } else {
            mark(70., 58., w as f32 * 0.55, 48., tone);
        }
        mark(70., 148., w as f32 * 0.39, 19., slate);
        for (i, [x, y, sw, sh]) in self.slots().into_iter().enumerate() {
            let slot = Rect::from_min_size(
                page.min + Vec2::new(x, y) * scale,
                Vec2::new(sw, sh) * scale,
            );
            let point = |a: f32, b: f32| slot.min + Vec2::new(slot.width() * a, slot.height() * b);
            let sky = Color32::WHITE.lerp_to_gamma(tone, 0.17);
            painter.rect_filled(slot, 1, sky);
            painter.circle_filled(
                point(0.78, 0.26),
                slot.height().min(slot.width()) * 0.105,
                Color32::from_rgb(250, 178, 74),
            );
            for (peak, height, alpha) in [
                (0.65, 0.46, 0.45),
                (0.29, if i % 2 == 0 { 0.27 } else { 0.41 }, 0.90),
            ] {
                painter.add(egui::Shape::convex_polygon(
                    vec![point(0., 1.), point(peak, height), point(1., 1.)],
                    sky.lerp_to_gamma(tone, alpha),
                    egui::Stroke::NONE,
                ));
            }
            let (cx, cy) = if self == Self::ThreeSteps {
                (610., y + 40.)
            } else {
                (x, y + sh + 24.)
            };
            mark(cx, cy, sw * 0.49, 27., slate);
            mark(
                cx,
                cy + 47.,
                sw * 0.67,
                16.,
                slate.lerp_to_gamma(Color32::WHITE, 0.38),
            );
        }
    }
}

impl CreatePanel {
    fn dimensions(&self) -> [u32; 2] {
        if self.kind == Kind::Blank {
            self.size
        } else {
            self.kind.size()
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) -> Option<Spec> {
        let mut create = false;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width().min(1060.);
                ui.add_space(10.);
                ui.vertical_centered(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 0.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(width);
                            ui.horizontal(|ui| {
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::splat(32.), egui::Sense::hover());
                                appearance::sculpted_tile(
                                    ui.painter(),
                                    r.center(),
                                    TileTone::Violet,
                                    30.,
                                );
                                appearance::icon(
                                    ui.painter(),
                                    r.center(),
                                    Icon::Create,
                                    Color32::WHITE,
                                    18.,
                                );
                                ui.label(
                                    egui::RichText::new("Create an image")
                                        .font(appearance::heading(ui.ctx(), 22.)),
                                );
                                if width > 390. {
                                    ui.weak(format!("{} templates", KINDS.len()));
                                }
                            });
                            ui.add_space(10.);
                            if width >= 640. {
                                let right = (width * 0.34).clamp(264., 344.);
                                ui.spacing_mut().item_spacing.x = 18.;
                                ui.horizontal_top(|ui| {
                                    let left = width - right - 18.;
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(left, 0.),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(left);
                                            create |= self.gallery(ui);
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(right, 0.),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(right);
                                            create |= self.options(ui);
                                        },
                                    );
                                });
                            } else {
                                create |= self.gallery(ui);
                                ui.add_space(10.);
                                create |= self.options(ui);
                            }
                            ui.add_space(14.);
                        },
                    );
                });
            });
        create.then(|| Spec {
            kind: self.kind,
            title: self.title.trim().into(),
            size: self.dimensions(),
            background: if self.kind == Kind::Blank {
                self.background
            } else {
                [255; 4]
            },
        })
    }

    fn gallery(&mut self, ui: &mut egui::Ui) -> bool {
        let p = appearance::palette(ui.ctx());
        let now = ui.input(|i| i.time);
        let repeated = ui.input(|i| i.pointer.any_click())
            && self.last_card_click.take().is_some_and(|last| {
                now - last < ui.ctx().options(|o| o.input_options.max_double_click_delay)
            });
        let mut create = false;
        let columns = ((ui.available_width() + 10.) / 172.).floor().clamp(1., 3.) as usize;
        let width = ((ui.available_width() + 10.) / columns as f32 - 10.).floor();
        ui.spacing_mut().item_spacing = Vec2::splat(10.);
        for row in KINDS.chunks(columns) {
            ui.horizontal(|ui| {
                for &kind in row {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, 138.), egui::Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            ui.is_enabled(),
                            kind == self.kind,
                            kind.name(),
                        )
                    });
                    if response.clicked() {
                        create = repeated && kind == self.kind;
                        self.last_card_click = (!create).then_some(now);
                        self.kind = kind;
                    }
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let selected = kind == self.kind;
                    let active = response.hovered() || response.has_focus();
                    ui.painter().rect(
                        rect,
                        12,
                        if selected {
                            p.surface.lerp_to_gamma(p.accent, 0.07)
                        } else {
                            p.surface
                        },
                        egui::Stroke::new(
                            if selected { 2. } else { 1_f32 },
                            if selected || active {
                                p.accent
                            } else {
                                p.border
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let mut preview = rect.shrink(7.);
                    preview.max.y -= 29.;
                    kind.preview(ui, preview, None);
                    if selected {
                        let mark = rect.right_top() + Vec2::new(-20., 20.);
                        ui.painter().circle_filled(mark, 9., p.accent);
                        appearance::icon(ui.painter(), mark, Icon::Check, Color32::WHITE, 10.);
                    }
                    ui.painter().text(
                        rect.center_bottom() - Vec2::new(0., 19.),
                        egui::Align2::CENTER_CENTER,
                        kind.name(),
                        appearance::heading(ui.ctx(), if width < 178. { 12. } else { 13. }),
                        if selected { p.highlight() } else { p.ink },
                    );
                    response.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
            });
        }
        ui.weak("Double-click a template to create it right away.");
        create
    }

    fn options(&mut self, ui: &mut egui::Ui) -> bool {
        let p = appearance::palette(ui.ctx());
        egui::Frame::new()
            .inner_margin(14)
            .corner_radius(14)
            .fill(p.surface)
            .stroke((1., p.border))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = Vec2::new(7., 9.);
                ui.label(
                    egui::RichText::new(self.kind.name()).font(appearance::heading(ui.ctx(), 17.)),
                );
                let (bounds, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 182.),
                    egui::Sense::hover(),
                );
                self.kind.preview(ui, bounds, Some(self));
                if self.kind == Kind::Blank {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.size[0])
                                .range(64..=4096)
                                .suffix(" px"),
                        );
                        ui.label("×");
                        ui.add(
                            egui::DragValue::new(&mut self.size[1])
                                .range(64..=4096)
                                .suffix(" px"),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("Background");
                        crate::color_picker::button(ui, &mut self.background);
                    });
                } else {
                    let [w, h] = self.dimensions();
                    ui.weak(format!("{w} × {h} px"));
                }
                ui.label("Title");
                ui.add(
                    egui::TextEdit::singleline(&mut self.title)
                        .desired_width(ui.available_width())
                        .char_limit(100),
                );
                ui.add_space(2.);
                let clicked =
                    appearance::action_button(ui, "Create image", Icon::Create, true, true)
                        .clicked();
                if self.kind != Kind::Blank {
                    ui.weak("Replace images and edit captions in Editor.");
                }
                clicked
            })
            .inner
    }
}
pub(crate) fn annotation(kind: AnnotationKind, rect: [f32; 4]) -> Annotation {
    Annotation {
        kind,
        start: Point {
            x: rect[0],
            y: rect[1],
        },
        end: Point {
            x: rect[0] + rect[2],
            y: rect[1] + rect[3],
        },
        color: [30, 45, 60, 255],
        stroke_width: 3.,
        fill: true,
        text: String::new(),
        font_size: 28.,
        effect_size: 12,
        step_number: 1,
        tail: None,
        text_color: [255; 4],
        points: vec![],
        group_id: None,
        layer: Default::default(),
        group_layer: Default::default(),
        area_source: None,
        area_mask: vec![],
        stamp: None,
        fill_region: None,
        fill_edge: 0,
        shape_angle: 0,
        view_3d: Default::default(),
        shape_fill: None,
        text_runs: Vec::new(),
        text_style: Default::default(),
        callout_style: Default::default(),
        pixel_mask: None,
        arrow: Default::default(),
        studio: Default::default(),
        local_adjustment: Default::default(),
    }
}
pub fn build(spec: &Spec) -> Result<Document, String> {
    if spec.size.iter().any(|&s| !(64..=4096).contains(&s)) {
        return Err("Choose canvas dimensions from 64 to 4096 pixels.".into());
    }
    let mut doc = Document {
        image: Arc::new(image::RgbaImage::from_pixel(
            spec.size[0],
            spec.size[1],
            image::Rgba(spec.background),
        )),
        annotations: vec![],
        geometry: Default::default(),
    };
    if spec.kind == Kind::Blank {
        return Ok(doc);
    }
    let mut title = annotation(
        AnnotationKind::Text,
        [70., 55., spec.size[0] as f32 - 140., 70.],
    );
    title.text = if spec.title.is_empty() {
        spec.kind.name().into()
    } else {
        spec.title.clone()
    };
    title.font_size = 48.;
    title.color = [0, 125, 137, 255];
    title.layer.name = "Title".into();
    doc.annotations.push(title);
    let mut subtitle = annotation(AnnotationKind::Text, [70., 135., 800., 40.]);
    subtitle.text = "Double-click to add a short introduction".into();
    subtitle.font_size = 23.;
    subtitle.color = [100, 116, 132, 255];
    doc.annotations.push(subtitle);
    for (i, rect) in spec.kind.slots().into_iter().enumerate() {
        let mut a = annotation(AnnotationKind::Stamp, rect);
        a.color = [255; 4];
        a.layer.name = format!("Image {} · replace artwork", i + 1);
        a.stamp=Some(crate::stamps::StampSource::Svg{name:format!("Image {} placeholder",i+1),prompt:String::new(),svg:Arc::new(r##"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="320" viewBox="0 0 512 320"><rect width="512" height="320" rx="12" fill="#eaf1f5"/><rect x="176" y="92" width="160" height="116" rx="10" fill="none" stroke="#9aafbb" stroke-width="6"/><circle cx="286" cy="124" r="12" fill="#9aafbb"/><path d="M190 190 L235 138 L275 178 L304 156 L325 190" fill="none" stroke="#9aafbb" stroke-width="7" stroke-linejoin="round"/></svg>"##.into())});
        doc.annotations.push(a);
        let side = spec.kind == Kind::ThreeSteps;
        let (x, y) = if side {
            (610., rect[1] + 40.)
        } else {
            (rect[0], rect[1] + rect[3] + 24.)
        };
        let mut caption = annotation(AnnotationKind::Text, [x, y, rect[2], 45.]);
        caption.text = if spec.kind == Kind::BeforeAfter {
            if i == 0 {
                "Before".into()
            } else {
                "After".into()
            }
        } else {
            format!("{}. Add a step title", i + 1)
        };
        caption.font_size = 28.;
        caption.layer.name = format!("Caption {}", i + 1);
        doc.annotations.push(caption);
        let mut detail = annotation(AnnotationKind::Text, [x, y + 46., rect[2], 42.]);
        detail.text = if side {
            "Explain this step\nin a few words".into()
        } else {
            "Double-click to describe this image".into()
        };
        detail.font_size = 20.;
        detail.color = [100, 116, 132, 255];
        doc.annotations.push(detail);
    }
    crate::document::validate_document(&doc)?;
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(ctx: &egui::Context, panel: &mut CreatePanel, label: &str) -> Option<Spec> {
        let mut created = None;
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1000., 800.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if let Some(spec) = panel.ui(ui) {
                            assert!(created.replace(spec).is_none(), "created twice");
                        }
                    });
                },
            )
        };
        // Allow the grid to measure its columns before hitting the rendered label.
        frame(vec![]);
        let pos = frame(vec![])
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"));
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        created
    }

    #[test]
    fn gallery_and_preview_fit_all_workspaces_and_wrap_on_small_windows() {
        let ctx = egui::Context::default();
        for style in appearance::WorkspaceStyle::ALL {
            appearance::set_workspace(&ctx, style, Default::default());
            for width in [360., 604., 660., 820., 1100., 1600.] {
                let mut panel = CreatePanel {
                    kind: Kind::Landscape,
                    title: "Release notes".into(),
                    ..Default::default()
                };
                let frame = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            Vec2::new(width, 1600.),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            assert!(panel.ui(ui).is_none());
                        });
                    },
                );
                let label = |name: &str| {
                    frame
                        .shapes
                        .iter()
                        .find_map(|s| match &s.shape {
                            egui::Shape::Text(t) if t.galley.text() == name => {
                                Some(Rect::from_min_size(t.pos, t.galley.size()))
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| panic!("Missing {name} at {width}"))
                };
                let button = label("Create image");
                let title = label("Release notes");
                assert!(title.bottom() < button.top());
                for kind in KINDS {
                    let card = label(kind.name());
                    assert!(
                        card.left() >= 0. && card.right() <= width,
                        "{width}: {card:?}"
                    );
                    if width < 640. {
                        assert!(card.bottom() < title.top());
                    } else {
                        assert!(card.right() < button.left(), "{width}: {card:?} {button:?}");
                    }
                }
                assert!(button.right() <= width, "{width}: {button:?}");
            }
        }
    }

    #[test]
    fn double_click_creates_each_template_with_its_defaults() {
        let ctx = egui::Context::default();
        let mut panel = CreatePanel::default();
        for kind in KINDS {
            assert!(click(&ctx, &mut panel, kind.name()).is_none());
            assert_eq!(panel.kind, kind);
            let spec = click(&ctx, &mut panel, kind.name()).unwrap();
            assert_eq!(spec.kind, kind);
            assert_eq!(spec.size, kind.size());
            assert_eq!(spec.background, [255; 4]);
            assert_eq!(spec.title, "How to get started");
        }
    }

    #[test]
    fn switching_cards_only_selects_and_double_click_keeps_edited_values() {
        let ctx = egui::Context::default();
        let mut panel = CreatePanel {
            title: "  Sketch  ".into(),
            size: [640, 480],
            background: [20, 40, 60, 120],
            ..Default::default()
        };
        assert!(click(&ctx, &mut panel, Kind::Landscape.name()).is_none());
        assert!(click(&ctx, &mut panel, Kind::Blank.name()).is_none());
        let spec = click(&ctx, &mut panel, Kind::Blank.name()).unwrap();
        assert_eq!(spec.kind, Kind::Blank);
        assert_eq!(spec.title, "Sketch");
        assert_eq!(spec.size, panel.size);
        assert_eq!(spec.background, panel.background);
        let button = click(&ctx, &mut panel, "Create image").unwrap();
        assert_eq!(button.size, spec.size);
        assert_eq!(button.background, spec.background);
    }
}
