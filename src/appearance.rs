use crate::tooltip::TooltipExt as _;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

#[path = "toolbar_choices.rs"]
mod toolbar_choices;
pub(crate) use toolbar_choices::{dock_choices, settings_choice};

#[path = "workspace_style.rs"]
mod workspace_style;
pub use workspace_style::{WorkspaceStyle, heading, set_workspace, workspace};

/// A finish changes paint only: existing layout, typography and hit targets stay fixed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiFinish {
    #[default]
    CobaltSatin,
    AmberEnamel,
    JadeGraphite,
    /// The one dark finish: graphite surfaces with a cobalt accent.
    GraphiteNight,
}
impl GuiFinish {
    pub const ALL: [Self; 4] = [
        Self::CobaltSatin,
        Self::AmberEnamel,
        Self::JadeGraphite,
        Self::GraphiteNight,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::CobaltSatin => "Cobalt Satin",
            Self::AmberEnamel => "Amber Enamel",
            Self::JadeGraphite => "Jade Graphite",
            Self::GraphiteNight => "Graphite Night",
        }
    }
    pub fn palette(self) -> Palette {
        let colors = match self {
            Self::CobaltSatin => [
                0x1e293b, 0x586781, 0x2858d0, 0x19253a, 0xf6f7fb, 0xadc5ff, 0xe7efff, 0xdbe2ef,
                0xe9edf5, 0x4377e9, 0xffffff,
            ],
            Self::AmberEnamel => [
                0x332d26, 0x807463, 0x9c5319, 0x2c2924, 0xfaf7f0, 0xf2c086, 0xf7e9d1, 0xd4bfa2,
                0xeae5db, 0xc57c38, 0xffffff,
            ],
            Self::JadeGraphite => [
                0x263e36, 0x678074, 0x21734f, 0x232d2c, 0xf3f8f6, 0x9ae2bd, 0xdff1e7, 0xaccaba,
                0xdfeae5, 0x388b65, 0xffffff,
            ],
            Self::GraphiteNight => [
                0xe9ecf3, 0x9ba4b7, 0x2f62da, 0x14161c, 0x23262e, 0x9cbdff, 0x2d3a5c, 0x3e4453,
                0x1b1d24, 0x4f82f0, 0x2c303a,
            ],
        };
        Palette::from_hex(colors)
    }
}

impl Palette {
    fn from_hex(colors: [u32; 11]) -> Self {
        let colors =
            colors.map(|hex| Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8));
        Palette {
            ink: colors[0],
            muted: colors[1],
            accent: colors[2],
            navy: colors[3],
            paper: colors[4],
            ginger: colors[5],
            cream: colors[6],
            border: colors[7],
            base: colors[8],
            accent_top: colors[9],
            surface: colors[10],
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub ink: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub navy: Color32,
    pub paper: Color32,
    pub ginger: Color32,
    pub cream: Color32,
    pub border: Color32,
    pub base: Color32,
    pub accent_top: Color32,
    /// Raised cards, bars and idle controls: white in the light finishes.
    pub surface: Color32,
}
impl Palette {
    pub fn is_dark(&self) -> bool {
        self.surface.r() < 128
    }
}

/// Fill for raised cards, bars and idle controls.
pub fn surface(ctx: &egui::Context) -> Color32 {
    palette(ctx).surface
}

/// A fixed light tint on the light finishes; the dark finish picks its own equivalent.
pub fn adaptive(
    ctx: &egui::Context,
    light: Color32,
    dark: impl FnOnce(&Palette) -> Color32,
) -> Color32 {
    let p = palette(ctx);
    if p.is_dark() { dark(&p) } else { light }
}

/// The strongest text color: the deep navy on light finishes, the ink on dark ones.
pub fn deep_text(ctx: &egui::Context) -> Color32 {
    let p = palette(ctx);
    if p.is_dark() { p.ink } else { p.navy }
}

pub fn palette(ctx: &egui::Context) -> Palette {
    ctx.data(|data| data.get_temp::<Palette>(egui::Id::new("ui-palette")))
        .unwrap_or_else(|| GuiFinish::default().palette())
}

/// Context-local state also keeps previews and independent application windows isolated.
pub fn set_finish(ctx: &egui::Context, finish: GuiFinish) {
    let p = workspace(ctx).palette(finish);
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("ui-palette"), p));
    let mut style = (*ctx.style()).clone();
    let v = &mut style.visuals;
    v.dark_mode = p.is_dark();
    v.widgets.noninteractive.bg_fill = p.paper;
    v.widgets.noninteractive.weak_bg_fill = p.paper;
    v.code_bg_color = p.base;
    v.override_text_color = Some(p.ink);
    v.weak_text_color = Some(p.muted);
    v.panel_fill = p.paper;
    v.window_fill = p.paper;
    v.window_stroke = Stroke::new(1_f32, p.border);
    v.extreme_bg_color = if p.is_dark() { p.navy } else { p.surface };
    v.faint_bg_color = p.base;
    v.hyperlink_color = p.highlight();
    v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(7);
    v.selection.bg_fill = p.cream;
    v.selection.stroke = Stroke::new(1_f32, p.highlight());
    v.widgets.noninteractive.bg_stroke.color = p.border;
    v.widgets.noninteractive.fg_stroke.color = p.muted;
    for (widget, fill, stroke) in [
        (&mut v.widgets.inactive, p.surface, p.border),
        (&mut v.widgets.hovered, p.cream, p.highlight()),
        (&mut v.widgets.active, p.cream, p.highlight()),
        (&mut v.widgets.open, p.cream, p.highlight()),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke.color = stroke;
        widget.fg_stroke.color = p.ink;
    }
    style
        .text_styles
        .insert(egui::TextStyle::Heading, heading(ctx, 25.));
    style.animation_time = 0.13;
    ctx.set_style(style);
    ctx.request_repaint();
}

/// Paint a satin surface within the existing control rectangle; never changes layout.
pub fn satin(painter: &egui::Painter, rect: Rect, radius: f32, selected: bool, pressed: bool) {
    let mut p = palette(painter.ctx());
    p.accent_top = p.accent.lerp_to_gamma(p.accent_top, 0.20);
    satin_with_palette(painter, rect, radius, selected, pressed, p);
}

/// A local surface may have its own finish without changing the application theme.
pub fn satin_with_palette(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    selected: bool,
    pressed: bool,
    p: Palette,
) {
    let (mut top, mut bottom) = if selected {
        (p.accent_top, p.accent)
    } else {
        (p.surface, p.paper)
    };
    if pressed {
        std::mem::swap(&mut top, &mut bottom);
    }
    if !pressed {
        painter.add(
            egui::Shadow {
                offset: [0, 1],
                blur: 3,
                spread: 0,
                color: Color32::from_black_alpha(22),
            }
            .as_shape(rect, egui::CornerRadius::same(radius as u8)),
        );
    }
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    gradient(painter, rect, radius, top, bottom);
    painter.rect_stroke(
        rect,
        radius as u8,
        Stroke::new(1_f32, if selected { p.accent } else { p.border }),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            rect.left_top() + Vec2::new(radius, 1.),
            rect.right_top() + Vec2::new(-radius, 1.),
        ],
        Stroke::new(
            1_f32,
            Color32::from_white_alpha(if selected {
                50
            } else if p.is_dark() {
                14
            } else {
                180
            }),
        ),
    );
}

/// Paint a vertical gradient inside a rounded rectangle: no shadow, no outline.
pub fn gradient(painter: &egui::Painter, rect: Rect, radius: f32, top: Color32, bottom: Color32) {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), top.lerp_to_gamma(bottom, 0.5));
    for (center, start) in [
        (
            rect.right_top() + Vec2::new(-radius, radius),
            -std::f32::consts::FRAC_PI_2,
        ),
        (rect.right_bottom() - Vec2::splat(radius), 0.),
        (
            rect.left_bottom() + Vec2::new(radius, -radius),
            std::f32::consts::FRAC_PI_2,
        ),
        (rect.left_top() + Vec2::splat(radius), std::f32::consts::PI),
    ] {
        for i in 0..=6 {
            let angle = start + i as f32 / 6. * std::f32::consts::FRAC_PI_2;
            let point = center + Vec2::angled(angle) * radius;
            mesh.colored_vertex(
                point,
                top.lerp_to_gamma(
                    bottom,
                    ((point.y - rect.top()) / rect.height()).clamp(0., 1.),
                ),
            );
        }
    }
    for i in 1..28 {
        mesh.add_triangle(0, i, i + 1);
    }
    mesh.add_triangle(0, 28, 1);
    painter.add(mesh);
}

/// The workspace sits a step below the white bars and cards so they read as raised.
pub fn workspace_fill(ctx: &egui::Context) -> Color32 {
    palette(ctx).paper
}

/// A soft shadow cast by the toolbar onto the workspace; paint only, no layout.
pub fn top_shade(ui: &egui::Ui) {
    let clip = ui.clip_rect();
    let rect = Rect::from_min_size(clip.left_top(), Vec2::new(clip.width(), 7.));
    let mut mesh = egui::Mesh::default();
    for (pos, alpha) in [
        (rect.left_top(), 16),
        (rect.right_top(), 16),
        (rect.right_bottom(), 0),
        (rect.left_bottom(), 0),
    ] {
        mesh.colored_vertex(pos, Color32::from_black_alpha(alpha));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(mesh);
}

pub fn calico_tabs(p: &egui::Painter, at: Pos2) {
    for (i, color) in [
        Color32::from_rgb(249, 177, 93),
        Color32::from_rgb(255, 240, 215),
        Color32::from_rgb(36, 34, 33),
    ]
    .into_iter()
    .enumerate()
    {
        p.rect_filled(
            Rect::from_min_size(at + Vec2::new(i as f32 * 11., 0.), Vec2::new(8., 3.)),
            0,
            color,
        );
    }
}

pub fn apply(ctx: &egui::Context) {
    // Anchor the workspace to one base theme so an OS theme event cannot
    // replace the chosen light or dark palette after startup.
    ctx.set_theme(egui::Theme::Light);
    // Use the platform UI face when present without redistributing OS fonts.
    // Annotation typography is rendered independently for portable projects.
    let (font_dir, ui_face, symbols_face) = if cfg!(target_os = "macos") {
        (
            std::path::PathBuf::from("/System/Library/Fonts"),
            "Helvetica.ttc",
            "Apple Symbols.ttf",
        )
    } else {
        (
            std::env::var_os("WINDIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
                .join("Fonts"),
            "segoeui.ttf",
            "seguisym.ttf",
        )
    };
    let mut fonts = crate::text_style::font_definitions();
    let proportional = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    if let Ok(bytes) = std::fs::read(font_dir.join(ui_face)) {
        fonts
            .font_data
            .insert("system-ui".into(), egui::FontData::from_owned(bytes).into());
        proportional.insert(0, "system-ui".into());
    }
    if let Ok(bytes) = std::fs::read(font_dir.join(symbols_face)) {
        fonts.font_data.insert(
            "system-symbols".into(),
            egui::FontData::from_owned(bytes).into(),
        );
        proportional.push("system-symbols".into());
    }
    // Egui ships Hack for monospace. Its arrows make a portable fallback for
    // proportional labels even when the system symbol font is unavailable.
    if fonts.font_data.contains_key("Hack") {
        proportional.push("Hack".into());
    }
    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("bediz-ui-faces"), true));
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.override_text_color = Some(palette(ctx).ink);
    style.visuals.panel_fill = palette(ctx).paper;
    style.visuals.window_fill = Color32::WHITE;
    style.visuals.window_corner_radius = egui::CornerRadius::same(10);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(9);
    style.visuals.window_shadow = egui::Shadow {
        offset: [0, 12],
        blur: 30,
        spread: 1,
        color: Color32::from_black_alpha(65),
    };
    style.visuals.popup_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(45),
    };
    style.visuals.extreme_bg_color = Color32::from_rgb(242, 237, 229);
    style.visuals.faint_bg_color = Color32::from_rgb(246, 240, 230);
    style.visuals.selection.bg_fill = palette(ctx).cream;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, palette(ctx).accent);
    style.visuals.widgets.inactive.bg_fill = Color32::WHITE;
    style.visuals.widgets.inactive.weak_bg_fill = Color32::WHITE;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette(ctx).border);
    style.visuals.widgets.hovered.bg_fill = palette(ctx).cream;
    style.visuals.widgets.hovered.weak_bg_fill = palette(ctx).cream;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette(ctx).accent);
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        widget.corner_radius = egui::CornerRadius::same(6);
    }
    style.spacing.item_spacing = Vec2::new(10.0, 9.0);
    style.spacing.button_padding = Vec2::new(13.0, 9.0);
    style.spacing.interact_size.y = 32.0;
    style
        .text_styles
        .insert(egui::TextStyle::Heading, heading(ctx, 25.));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    ctx.set_style(style);
    set_finish(ctx, GuiFinish::default());
}

/// Keep egui's native keyboard, pointer and accessibility behavior, but paint a
/// small white thumb independently of the larger interaction target.
pub fn value_slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    label: &str,
    suffix: &str,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.;
        let mut response = slider_track(ui, value, range.clone(), label, Track::Value);
        let field = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = Vec2::new(8., 4.);
                ui.spacing_mut().interact_size = Vec2::new(48., 24.);
                ui.add(
                    egui::DragValue::new(value)
                        .range(range)
                        .speed(1.)
                        .max_decimals(1)
                        .suffix(suffix),
                )
                .hover_hint(format!("{label}: drag to adjust; click for an exact value"))
            })
            .inner;
        if field.changed() {
            response.mark_changed();
        }
        response.union(field)
    })
    .inner
}

pub fn zoom_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) -> egui::Response {
    slider_track(ui, value, range, "Zoom", Track::Zoom)
}

pub(crate) fn thumbnail_slider(
    ui: &mut egui::Ui,
    width: &mut u16,
    range: std::ops::RangeInclusive<u16>,
) -> egui::Response {
    slider_track(ui, width, range, "Thumbnail width", Track::Thumbnail)
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn playback_slider(
    ui: &mut egui::Ui,
    position: &mut f64,
    duration: f64,
) -> egui::Response {
    slider_track(
        ui,
        position,
        0.0..=duration,
        "Playback timeline",
        Track::Playback,
    )
    .hover_hint("Playback timeline")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Track {
    Value,
    Zoom,
    Thumbnail,
    Playback,
}

fn slider_track<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    label: &str,
    track: Track,
) -> egui::Response {
    let logarithmic = track == Track::Zoom;
    let playback = track == Track::Playback;
    let thumbnail = track == Track::Thumbnail;
    let start = range.start().to_f64();
    let end = range.end().to_f64();
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size.y = if thumbnail { 28. } else { 24. };
            // Opacity affects paint only; the native slider remains interactive and
            // accessible. Our paint below deliberately does not change its hit area.
            ui.set_opacity(0.);
            ui.add(
                egui::Slider::new(value, range)
                    .show_value(false)
                    .smart_aim(!playback && !thumbnail)
                    .logarithmic(logarithmic)
                    .handle_shape(egui::style::HandleShape::Circle),
            )
        })
        .inner;
    response.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), value.to_f64(), label));
    if ui.is_rect_visible(response.rect) {
        let rect = response.rect;
        let inset = rect.height() / 2.5; // egui's native handle position range
        let left = rect.left() + inset;
        let right = rect.right() - inset;
        let fraction = if logarithmic {
            (value.to_f64() / start).ln() / (end / start).ln()
        } else {
            (value.to_f64() - start) / (end - start)
        }
        .clamp(0., 1.) as f32;
        let center = Pos2::new(egui::lerp(left..=right, fraction), rect.center().y);
        let painter = ui.painter();
        let p = palette(ui.ctx());
        let (thickness, color) = match track {
            Track::Playback => (5., p.muted),
            Track::Thumbnail => (5., p.border),
            _ => (3., p.border),
        };
        let rail = Rect::from_center_size(
            Pos2::new((left + right) * 0.5, center.y),
            Vec2::new(right - left, thickness),
        );
        painter.rect_filled(rail, 3, color);
        painter.rect_filled(
            Rect::from_min_max(rail.min, Pos2::new(center.x, rail.max.y)),
            3,
            p.highlight(),
        );
        if response.has_focus() {
            painter.circle_stroke(center, 10., Stroke::new(1.5_f32, palette(ui.ctx()).accent));
        }
        let radius = if thumbnail { 7. } else { 6. };
        painter.circle_filled(
            center + Vec2::new(0., 1.),
            radius + 0.5,
            Color32::from_black_alpha(22),
        );
        painter.circle_filled(center, radius, Color32::WHITE);
        let stroke = if thumbnail {
            Stroke::new(2_f32, p.highlight())
        } else if response.hovered() || response.dragged() {
            Stroke::new(1.25_f32, p.accent)
        } else {
            Stroke::new(1.25_f32, p.muted)
        };
        painter.circle_stroke(center, radius, stroke);
        // Keep focus for arrow-key adjustments without pinning the readout.
        let adjusting_by_pointer = thumbnail && response.dragged() && response.contains_pointer();
        let adjusting_by_key = thumbnail
            && response.has_focus()
            && ui.input(|i| i.key_down(egui::Key::ArrowLeft) || i.key_down(egui::Key::ArrowRight));
        if adjusting_by_pointer || adjusting_by_key {
            let tip = ui
                .ctx()
                .layer_painter(egui::LayerId::new(egui::Order::Tooltip, response.id));
            let at = Pos2::new(center.x, rect.bottom() + 14.);
            tip.rect_filled(Rect::from_center_size(at, Vec2::new(54., 21.)), 6, p.ink);
            tip.text(
                at,
                egui::Align2::CENTER_CENTER,
                format!("{} px", value.to_f64()),
                heading(ui.ctx(), 11.),
                p.surface,
            );
        }
    }
    response
}

#[derive(Clone, Copy)]
pub enum Icon {
    Search,
    Keyboard,
    Mouse,
    Effects,
    Fit,
    FourCorners,
    Close,
    Check,
    Resize,
    Settings,
    Info,
    Trash,
    Remove,
    Home,
    TextSize,
    Eye,
    Tray,
    Power,
    Favorite,
    Back,
    Forward,
    Refresh,
    Pause,
    Play,
    Stop,
    Video,
    Film,
    List,
    Up,
    Down,
    Capture,
    Camera,
    Microphone,
    #[cfg(any(target_os = "windows", test))]
    Volume,
    Timer,
    Scan,
    ScrollCapture,
    ScrollVertical,
    Panorama,
    PrivacyScan,
    Library,
    Album,
    View,
    Edit,
    Pencil,
    Layers,
    Shield,
    Create,
    Open,
    OpenProject,
    Copy,
    Paste,
    Save,
    SaveAs,
    Print,
    CalendarYear,
    CalendarMonth,
    CalendarDay,
    Pin,
    Unpin,
}

#[derive(Clone, Copy)]
pub(crate) enum TileTone {
    Blue,
    Teal,
    Clay,
    Violet,
    Slate,
}

impl TileTone {
    fn colors(self) -> (Color32, Color32, Color32) {
        let colors = match self {
            Self::Blue => [0x5e88f5, 0x2850c8, 0xb8e7ff],
            Self::Teal => [0x2ba88f, 0x006b5d, 0xc4f6ca],
            Self::Clay => [0xdd8650, 0xa94730, 0xffe1a6],
            Self::Violet => [0x9a76eb, 0x6740b7, 0xe5d7ff],
            Self::Slate => [0x798fad, 0x455d7f, 0xd9e8ff],
        };
        let [top, bottom, badge] =
            colors.map(|rgb| Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
        (top, bottom, badge)
    }
}

pub(crate) fn floating_shadow(p: Palette) -> egui::Shadow {
    egui::Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(if p.is_dark() { 88 } else { 38 }),
    }
}

/// Colored relief for welcome glyphs and other compact actions.
pub(crate) fn sculpted_tile(painter: &egui::Painter, center: Pos2, tone: TileTone, size: f32) {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    let radius = (size * 0.28).round();
    let (top, bottom, _) = tone.colors();
    let shadow = egui::Shadow {
        offset: [0, (size * 0.055).round() as i8],
        blur: (size * 0.11).round() as u8,
        spread: 0,
        color: Color32::from_black_alpha(if palette(painter.ctx()).is_dark() {
            90
        } else {
            62
        }),
    };
    painter.add(shadow.as_shape(rect, egui::CornerRadius::same(radius as u8)));
    gradient(painter, rect, radius, top, bottom);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1_f32, Color32::from_white_alpha(65)),
        egui::StrokeKind::Inside,
    );
}

/// Use the existing tile color family as a freestanding glyph on the toolbar.
pub(crate) fn satin_ink(ctx: &egui::Context, tone: TileTone) -> Color32 {
    let (_, light_ink, dark_ink) = tone.colors();
    if palette(ctx).is_dark() {
        dark_ink
    } else {
        light_ink
    }
}

pub(crate) fn satin_label_color(ctx: &egui::Context, selected: bool) -> Color32 {
    let palette = palette(ctx);
    if selected {
        palette.ink
    } else {
        palette.muted.lerp_to_gamma(palette.ink, 0.18)
    }
}

pub(crate) fn satin_button(
    ui: &egui::Ui,
    rect: Rect,
    response: &egui::Response,
    selected: bool,
    ink: Color32,
) -> Color32 {
    let painter = ui.painter();
    let tint = if selected {
        0.09
    } else if response.is_pointer_button_down_on() {
        0.08
    } else if response.hovered() {
        0.06
    } else {
        0.
    };
    if tint > 0. {
        painter.rect_filled(rect, 5, surface(ui.ctx()).lerp_to_gamma(ink, tint));
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.),
            5,
            Stroke::new(1_f32, ink),
            egui::StrokeKind::Inside,
        );
    }
    if selected {
        ink.lerp_to_gamma(palette(ui.ctx()).ink, 0.14)
    } else {
        ink
    }
}

pub(crate) fn sculpted_icon(
    painter: &egui::Painter,
    center: Pos2,
    kind: Icon,
    tone: TileTone,
    size: f32,
    detail: Option<Icon>,
) {
    sculpted_tile(painter, center, tone, size);
    let mark_center = center - Vec2::splat(if detail.is_some() { size * 0.05 } else { 0. });
    icon(painter, mark_center, kind, Color32::WHITE, size * 0.56);
    if let Some(detail) = detail {
        let (_, _, badge) = tone.colors();
        let badge_center = center + Vec2::splat(size * 0.37);
        let rect = Rect::from_center_size(badge_center, Vec2::splat(size * 0.36));
        let radius = (size * 0.11).round();
        painter.rect(
            rect,
            radius,
            badge,
            Stroke::new(1_f32, Color32::from_white_alpha(155)),
            egui::StrokeKind::Inside,
        );
        icon(
            painter,
            badge_center,
            detail,
            Color32::from_rgb(23, 34, 57),
            size * 0.22,
        );
    }
}

pub fn icon(p: &egui::Painter, center: Pos2, kind: Icon, color: Color32, size: f32) {
    use crate::icon_style::{self, Family, Glyph};
    let glyph = match kind {
        Icon::Capture => Some(Glyph::Capture),
        Icon::Copy => Some(Glyph::Copy),
        Icon::Effects => Some(Glyph::Effects),
        Icon::Settings => Some(Glyph::Settings),
        Icon::Library => Some(Glyph::Library),
        _ => None,
    };
    if let Some(glyph) = glyph {
        icon_style::paint(p, center, glyph, color, size);
        return;
    }
    let family = match kind {
        Icon::Open | Icon::OpenProject | Icon::Favorite => Family::Amber,
        Icon::View | Icon::Eye | Icon::Search | Icon::Album | Icon::ScrollCapture => Family::Teal,
        Icon::Create | Icon::Edit | Icon::TextSize => Family::Violet,
        Icon::Home | Icon::Save | Icon::SaveAs => Family::Cobalt,
        _ => Family::Neutral,
    };
    let color = icon_style::color(p.ctx(), color, family);
    let s = Stroke::new(icon_style::current(p.ctx()).width(), color);
    let r = Rect::from_center_size(center, Vec2::splat(size));
    let point = |x, y| r.min + Vec2::new(x * size, y * size);
    match kind {
        Icon::Mouse => {
            p.rect_stroke(
                Rect::from_min_max(point(0.17, 0.04), point(0.83, 0.96)),
                size * 0.33,
                s,
                egui::StrokeKind::Inside,
            );
            p.line_segment([point(0.50, 0.22), point(0.50, 0.43)], s);
        }
        Icon::Keyboard => {
            p.rect_stroke(
                Rect::from_min_max(point(0., 0.13), point(1., 0.87)),
                3,
                s,
                egui::StrokeKind::Middle,
            );
            for y in [0.32, 0.50] {
                for col in 0..5 {
                    p.circle_filled(point(0.16 + col as f32 * 0.17, y), size * 0.046, color);
                }
            }
            p.line_segment([point(0.26, 0.69), point(0.74, 0.69)], s);
        }
        #[cfg(any(target_os = "windows", test))]
        Icon::Volume => {
            p.add(egui::Shape::closed_line(
                vec![
                    point(0.12, 0.36),
                    point(0.32, 0.36),
                    point(0.54, 0.16),
                    point(0.54, 0.84),
                    point(0.32, 0.64),
                    point(0.12, 0.64),
                ],
                s,
            ));
            p.line(
                vec![point(0.69, 0.35), point(0.77, 0.5), point(0.69, 0.65)],
                s,
            );
            p.line(
                vec![point(0.82, 0.24), point(0.94, 0.5), point(0.82, 0.76)],
                s,
            );
        }
        Icon::Microphone => {
            p.rect_stroke(
                Rect::from_min_max(point(0.34, 0.08), point(0.66, 0.64)),
                4.,
                s,
                egui::StrokeKind::Inside,
            );
            p.line(
                vec![
                    point(0.21, 0.43),
                    point(0.21, 0.59),
                    point(0.30, 0.76),
                    point(0.50, 0.81),
                    point(0.70, 0.76),
                    point(0.79, 0.59),
                    point(0.79, 0.43),
                ],
                s,
            );
            p.line_segment([point(0.50, 0.81), point(0.50, 0.96)], s);
            p.line_segment([point(0.33, 0.96), point(0.67, 0.96)], s);
        }
        Icon::Timer => {
            let dial = point(0.50, 0.56);
            p.circle_stroke(dial, size * 0.37, s);
            p.line_segment([point(0.38, 0.04), point(0.62, 0.04)], s);
            p.line_segment([point(0.50, 0.04), point(0.50, 0.18)], s);
            p.line_segment([dial, point(0.50, 0.32)], s);
            p.line_segment([dial, point(0.66, 0.62)], s);
        }
        Icon::Camera => {
            p.line(
                vec![
                    point(0.13, 0.29),
                    point(0.28, 0.29),
                    point(0.37, 0.14),
                    point(0.63, 0.14),
                    point(0.72, 0.29),
                    point(0.87, 0.29),
                    point(0.93, 0.35),
                    point(0.93, 0.81),
                    point(0.87, 0.87),
                    point(0.13, 0.87),
                    point(0.07, 0.81),
                    point(0.07, 0.35),
                    point(0.13, 0.29),
                ],
                s,
            );
            p.circle_stroke(point(0.50, 0.56), size * 0.17, s);
        }
        Icon::ScrollCapture | Icon::ScrollVertical => {
            let center = point(0.5, 0.5);
            let directions = [Vec2::Y, -Vec2::Y, Vec2::X, -Vec2::X];
            let count = if matches!(kind, Icon::ScrollCapture) {
                4
            } else {
                2
            };
            for direction in directions.into_iter().take(count) {
                let tip = center + direction * (size * 0.40);
                let base = tip - direction * (size * 0.17);
                let wing = direction.rot90() * (size * 0.15);
                p.line_segment([center, tip], s);
                p.line_segment([base + wing, tip], s);
                p.line_segment([tip, base - wing], s);
            }
        }
        Icon::Panorama => {
            p.rect_stroke(
                Rect::from_min_max(point(0.04, 0.19), point(0.96, 0.81)),
                2,
                s,
                egui::StrokeKind::Inside,
            );
            p.line_segment([point(0.23, 0.5), point(0.77, 0.5)], s);
            for (tip, inset) in [(0.23, 0.36), (0.77, 0.64)] {
                p.line(
                    vec![point(inset, 0.37), point(tip, 0.5), point(inset, 0.63)],
                    s,
                );
            }
        }
        Icon::Scan | Icon::PrivacyScan => {
            for (corner, x, y) in [
                (r.left_top(), 1., 1.),
                (r.right_top(), -1., 1.),
                (r.right_bottom(), -1., -1.),
                (r.left_bottom(), 1., -1.),
            ] {
                p.line(
                    vec![
                        corner + Vec2::new(x * size * 0.27, 0.),
                        corner,
                        corner + Vec2::new(0., y * size * 0.27),
                    ],
                    s,
                );
            }
            if matches!(kind, Icon::PrivacyScan) {
                p.line(
                    vec![
                        point(0.37, 0.48),
                        point(0.37, 0.35),
                        point(0.44, 0.28),
                        point(0.56, 0.28),
                        point(0.63, 0.35),
                        point(0.63, 0.48),
                    ],
                    s,
                );
                p.rect_stroke(
                    Rect::from_min_max(point(0.29, 0.48), point(0.71, 0.78)),
                    2,
                    s,
                    egui::StrokeKind::Middle,
                );
            }
        }
        Icon::Pencil => {
            p.add(egui::Shape::closed_line(
                vec![
                    point(0.08, 0.92),
                    point(0.16, 0.62),
                    point(0.68, 0.08),
                    point(0.91, 0.30),
                    point(0.38, 0.84),
                ],
                s,
            ));
            p.line_segment([point(0.57, 0.19), point(0.80, 0.41)], s);
        }
        Icon::Album => {
            p.line(
                vec![point(0.06, 0.72), point(0.06, 0.13), point(0.77, 0.13)],
                s,
            );
            p.rect_stroke(
                Rect::from_min_max(point(0.24, 0.31), point(0.94, 0.88)),
                2,
                s,
                egui::StrokeKind::Inside,
            );
            p.line(
                vec![
                    point(0.35, 0.73),
                    point(0.51, 0.56),
                    point(0.65, 0.69),
                    point(0.77, 0.60),
                    point(0.86, 0.72),
                ],
                s,
            );
        }
        Icon::Layers => {
            p.add(egui::Shape::closed_line(
                vec![
                    point(0.08, 0.33),
                    point(0.50, 0.12),
                    point(0.92, 0.33),
                    point(0.50, 0.53),
                ],
                s,
            ));
            for y in [0.53, 0.72] {
                p.line(
                    vec![point(0.08, y), point(0.50, y + 0.20), point(0.92, y)],
                    s,
                );
            }
        }
        Icon::Shield => {
            p.add(egui::Shape::closed_line(
                vec![
                    point(0.50, 0.09),
                    point(0.84, 0.23),
                    point(0.82, 0.61),
                    point(0.71, 0.79),
                    point(0.50, 0.92),
                    point(0.29, 0.79),
                    point(0.18, 0.61),
                    point(0.16, 0.23),
                ],
                s,
            ));
            p.line(
                vec![point(0.32, 0.51), point(0.45, 0.63), point(0.68, 0.39)],
                s,
            );
        }
        Icon::Print => {
            p.rect_stroke(
                Rect::from_min_max(
                    center + Vec2::new(-size * 0.28, -size * 0.46),
                    center + Vec2::new(size * 0.28, -size * 0.1),
                ),
                0,
                s,
                egui::StrokeKind::Inside,
            );
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(size, size * 0.5)),
                2,
                s,
                egui::StrokeKind::Inside,
            );
            p.rect_filled(
                Rect::from_min_max(
                    center + Vec2::new(-size * 0.28, size * 0.05),
                    center + Vec2::new(size * 0.28, size * 0.46),
                ),
                0,
                palette(p.ctx()).paper,
            );
            p.rect_stroke(
                Rect::from_min_max(
                    center + Vec2::new(-size * 0.28, size * 0.05),
                    center + Vec2::new(size * 0.28, size * 0.46),
                ),
                0,
                s,
                egui::StrokeKind::Inside,
            );
            p.circle_filled(
                center + Vec2::new(size * 0.33, -size * 0.06),
                size * 0.04,
                color,
            );
        }
        Icon::CalendarYear | Icon::CalendarMonth | Icon::CalendarDay => {
            let calendar = if matches!(kind, Icon::CalendarYear) {
                p.rect_stroke(
                    r.translate(Vec2::new(-size * 0.12, -size * 0.12))
                        .shrink(size * 0.08),
                    1.,
                    Stroke::new(1.2_f32, color),
                    egui::StrokeKind::Inside,
                );
                r.translate(Vec2::splat(size * 0.06)).shrink(size * 0.08)
            } else {
                r.shrink(size * 0.04)
            };
            p.rect_filled(calendar, 1., Color32::TRANSPARENT);
            p.rect_stroke(
                calendar,
                1.,
                Stroke::new(1.2_f32, color),
                egui::StrokeKind::Inside,
            );
            let header_y = calendar.top() + size * 0.28;
            p.line_segment(
                [
                    Pos2::new(calendar.left(), header_y),
                    Pos2::new(calendar.right(), header_y),
                ],
                Stroke::new(1_f32, color),
            );
            if matches!(kind, Icon::CalendarDay) {
                p.text(
                    calendar.center() + Vec2::new(0., size * 0.15),
                    egui::Align2::CENTER_CENTER,
                    "1",
                    egui::FontId::proportional(size * 0.58),
                    color,
                );
            } else {
                for row in 0..2 {
                    for col in 0..3 {
                        p.circle_filled(
                            Pos2::new(
                                calendar.left() + calendar.width() * (col as f32 + 1.) / 4.,
                                header_y + size * (0.22 + row as f32 * 0.22),
                            ),
                            size * 0.045,
                            color,
                        );
                    }
                }
            }
        }
        Icon::Search => {
            p.circle_stroke(center - Vec2::splat(size * 0.12), size * 0.28, s);
            p.line_segment([center + Vec2::splat(size * 0.1), r.right_bottom()], s);
        }
        Icon::Effects => {
            p.line_segment([r.left_bottom(), r.right_top()], s);
            for (at, radius) in [
                (r.left_top() + Vec2::splat(size * 0.12), size * 0.12),
                (r.right_bottom() - Vec2::splat(size * 0.08), size * 0.1),
            ] {
                p.line_segment([at - Vec2::new(radius, 0.), at + Vec2::new(radius, 0.)], s);
                p.line_segment([at - Vec2::new(0., radius), at + Vec2::new(0., radius)], s);
            }
        }
        Icon::Fit => {
            let d = size * 0.24;
            for (point, delta) in [
                (r.left_top(), Vec2::splat(d)),
                (r.right_top(), Vec2::new(-d, d)),
                (r.left_bottom(), Vec2::new(d, -d)),
                (r.right_bottom(), Vec2::splat(-d)),
            ] {
                p.line_segment([point + Vec2::new(delta.x, 0.), point], s);
                p.line_segment([point, point + Vec2::new(0., delta.y)], s);
            }
            p.rect_stroke(
                r.shrink(size * 0.25),
                1,
                Stroke::new(1_f32, color),
                egui::StrokeKind::Inside,
            );
        }
        Icon::FourCorners => {
            let inset = size * 0.19;
            let corners = [
                r.left_top() + Vec2::new(inset, 0.),
                r.right_top() - Vec2::new(inset, 0.),
                r.right_bottom(),
                r.left_bottom(),
            ];
            p.add(egui::Shape::closed_line(corners.to_vec(), s));
            for point in corners {
                p.circle_filled(point, size * 0.1, color);
            }
        }
        Icon::Close => {
            p.line_segment(
                [
                    r.left_top() + Vec2::splat(size * 0.18),
                    r.right_bottom() - Vec2::splat(size * 0.18),
                ],
                s,
            );
            p.line_segment(
                [
                    r.right_top() + Vec2::new(-size * 0.18, size * 0.18),
                    r.left_bottom() + Vec2::new(size * 0.18, -size * 0.18),
                ],
                s,
            );
        }
        Icon::Check => {
            p.line_segment(
                [r.left_center(), center + Vec2::new(-size * 0.1, size * 0.3)],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-size * 0.1, size * 0.3),
                    r.right_top() + Vec2::new(0., size * 0.15),
                ],
                s,
            );
        }
        Icon::Resize => {
            p.rect_stroke(r.shrink(size * 0.12), 1, s, egui::StrokeKind::Inside);
            p.line_segment([r.left_bottom(), r.right_top()], s);
        }
        Icon::Settings => {
            for (i, offset) in [-0.3, 0., 0.3].iter().enumerate() {
                let y = center.y + size * offset;
                p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], s);
                let at = Pos2::new(
                    center.x + if i == 1 { size * 0.22 } else { -size * 0.22 },
                    y,
                );
                p.circle_filled(at, size * 0.12, color);
            }
        }
        Icon::Info => {
            p.circle_stroke(center, size * 0.48, s);
            p.circle_filled(center - Vec2::new(0., size * 0.23), size * 0.06, color);
            p.line_segment(
                [
                    center - Vec2::new(0., size * 0.04),
                    center + Vec2::new(0., size * 0.28),
                ],
                s,
            );
        }
        Icon::Remove => {
            p.circle_stroke(center, size * 0.48, s);
            p.line_segment(
                [
                    center - Vec2::new(size * 0.25, 0.),
                    center + Vec2::new(size * 0.25, 0.),
                ],
                s,
            );
        }
        Icon::Trash => {
            let at = |x: f32, y: f32| r.min + Vec2::new(x * size, y * size);
            p.line_segment([at(0.05, 0.22), at(0.95, 0.22)], s);
            p.line(
                vec![at(0.35, 0.2), at(0.35, 0.02), at(0.65, 0.02), at(0.65, 0.2)],
                s,
            );
            p.line(
                vec![at(0.18, 0.3), at(0.23, 0.95), at(0.77, 0.95), at(0.82, 0.3)],
                s,
            );
            for x in [0.4, 0.6] {
                p.line_segment([at(x, 0.4), at(x, 0.8)], s);
            }
        }

        Icon::Home => {
            let at = |x: f32, y: f32| r.min + Vec2::new(x * size, y * size);
            p.line(vec![at(0., 0.43), at(0.5, 0.), at(1., 0.43)], s);
            p.line(
                vec![
                    at(0.14, 0.38),
                    at(0.14, 0.96),
                    at(0.39, 0.96),
                    at(0.39, 0.64),
                    at(0.61, 0.64),
                    at(0.61, 0.96),
                    at(0.86, 0.96),
                    at(0.86, 0.38),
                ],
                s,
            );
        }
        Icon::TextSize => {
            let at = |x: f32, y: f32| r.min + Vec2::new(x * size, y * size);
            for (left, top, width) in [(0., 0.4, 0.4), (0.5, 0.05, 0.5)] {
                p.line_segment([at(left, top), at(left + width, top)], s);
                p.line_segment([at(left + width / 2., top), at(left + width / 2., 0.95)], s);
            }
        }

        Icon::Eye => {
            p.add(egui::Shape::ellipse_stroke(
                center,
                Vec2::new(size * 0.5, size * 0.3),
                s,
            ));
            p.circle_filled(center, size * 0.12, color);
        }
        Icon::Tray => {
            let at = |x: f32, y: f32| r.min + Vec2::new(x * size, y * size);
            p.line(
                vec![
                    at(0., 0.45),
                    at(0.2, 0.15),
                    at(0.8, 0.15),
                    at(1., 0.45),
                    at(1., 0.9),
                    at(0., 0.9),
                    at(0., 0.45),
                    at(0.3, 0.45),
                    at(0.4, 0.65),
                    at(0.6, 0.65),
                    at(0.7, 0.45),
                    at(1., 0.45),
                ],
                s,
            );
        }
        Icon::Power => {
            let points = (0..28)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2
                        + 0.65
                        + i as f32 / 27. * (std::f32::consts::TAU - 1.3);
                    center + Vec2::angled(a) * (size * 0.42)
                })
                .collect();
            p.line(points, s);
            p.line_segment([r.center_top(), center], s);
        }
        Icon::Create => {
            p.circle_stroke(center, size * 0.48, s);
            p.line_segment(
                [
                    center - Vec2::new(size * 0.25, 0.),
                    center + Vec2::new(size * 0.25, 0.),
                ],
                s,
            );
            p.line_segment(
                [
                    center - Vec2::new(0., size * 0.25),
                    center + Vec2::new(0., size * 0.25),
                ],
                s,
            );
        }
        Icon::Copy => {
            p.rect_stroke(
                r.translate(Vec2::new(-2., -2.)),
                2,
                s,
                egui::StrokeKind::Inside,
            );
            p.rect_filled(r.translate(Vec2::new(2., 2.)), 2, Color32::WHITE);
            p.rect_stroke(
                r.translate(Vec2::new(2., 2.)),
                2,
                s,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Open | Icon::OpenProject => {
            p.line(
                vec![
                    r.left_bottom(),
                    r.left_top() + Vec2::new(0., size * 0.15),
                    r.left_top() + Vec2::new(size * 0.38, size * 0.15),
                    r.left_top() + Vec2::new(size * 0.5, size * 0.32),
                    r.right_top() + Vec2::new(0., size * 0.32),
                ],
                s,
            );
            p.add(egui::Shape::closed_line(
                vec![
                    r.left_bottom(),
                    r.left_top() + Vec2::new(size * 0.16, size * 0.42),
                    r.right_top() + Vec2::new(size * 0.12, size * 0.42),
                    r.right_bottom(),
                ],
                s,
            ));
            if matches!(kind, Icon::OpenProject) {
                p.line_segment([center - Vec2::new(2., 0.), center + Vec2::new(3., 4.)], s);
            }
        }
        Icon::Save | Icon::SaveAs => {
            p.rect_stroke(r, 2, s, egui::StrokeKind::Inside);
            p.rect_stroke(
                Rect::from_min_max(
                    r.min + Vec2::new(size * 0.25, 0.),
                    r.min + Vec2::new(size * 0.75, size * 0.35),
                ),
                0,
                s,
                egui::StrokeKind::Inside,
            );
            p.rect_stroke(
                Rect::from_min_max(
                    r.min + Vec2::new(size * 0.2, size * 0.55),
                    r.max - Vec2::new(size * 0.2, 1.),
                ),
                0,
                s,
                egui::StrokeKind::Inside,
            );
            if matches!(kind, Icon::SaveAs) {
                p.line_segment(
                    [
                        r.right_bottom() - Vec2::new(3., 0.),
                        r.right_bottom() + Vec2::new(3., -6.),
                    ],
                    Stroke::new(2.5_f32, color),
                );
            }
        }
        Icon::Library => {
            let cell = (size - 5.0) / 2.0;
            for row in 0..2 {
                for column in 0..2 {
                    let tile = Rect::from_min_size(
                        r.min + Vec2::new(column as f32 * (cell + 5.0), row as f32 * (cell + 5.0)),
                        Vec2::splat(cell),
                    );
                    p.rect_stroke(tile, 2, s, egui::StrokeKind::Inside);
                }
            }
        }
        Icon::Capture => {
            let arm = size * 0.3;
            for (corner, dx, dy) in [
                (r.left_top(), 1.0, 1.0),
                (r.right_top(), -1.0, 1.0),
                (r.left_bottom(), 1.0, -1.0),
                (r.right_bottom(), -1.0, -1.0),
            ] {
                p.line_segment([corner + Vec2::new(dx * arm, 0.0), corner], s);
                p.line_segment([corner, corner + Vec2::new(0.0, dy * arm)], s);
            }
            p.circle_stroke(center, size * 0.18, s);
        }
        Icon::View => {
            p.rect_stroke(r, 3, s, egui::StrokeKind::Inside);
            p.circle_filled(r.min + Vec2::new(size * 0.73, size * 0.28), 2.0, color);
            p.line(
                vec![
                    r.min + Vec2::new(3.0, size - 4.0),
                    r.min + Vec2::new(size * 0.38, size * 0.44),
                    r.min + Vec2::new(size * 0.6, size * 0.7),
                    r.min + Vec2::new(size * 0.78, size * 0.55),
                    r.max - Vec2::splat(3.0),
                ],
                s,
            );
        }
        Icon::Edit => {
            let pt = |x: f32, y: f32| r.min + Vec2::new(x * size, y * size);
            // Image frame with an unmistakable pencil nib at its lower corner.
            p.line(
                vec![
                    pt(0.63, 0.04),
                    pt(0.08, 0.04),
                    pt(0.08, 0.92),
                    pt(0.43, 0.92),
                ],
                s,
            );
            p.circle_filled(pt(0.29, 0.28), size * 0.075, color);
            p.line(vec![pt(0.17, 0.69), pt(0.36, 0.48), pt(0.49, 0.62)], s);
            p.add(egui::Shape::convex_polygon(
                vec![
                    pt(0.43, 0.98),
                    pt(0.50, 0.70),
                    pt(0.87, 0.27),
                    pt(1.03, 0.43),
                    pt(0.65, 0.86),
                ],
                Color32::TRANSPARENT,
                s,
            ));
            p.line_segment([pt(0.50, 0.70), pt(0.65, 0.86)], s);
        }
        Icon::Favorite => {
            let points = (0..10)
                .map(|i| {
                    let angle =
                        std::f32::consts::TAU * i as f32 / 10. - std::f32::consts::FRAC_PI_2;
                    center + Vec2::angled(angle) * size * if i % 2 == 0 { 0.5 } else { 0.23 }
                })
                .collect();
            p.add(egui::Shape::closed_line(points, s));
        }
        Icon::Back | Icon::Forward => {
            let direction = if matches!(kind, Icon::Back) { -1. } else { 1. };
            p.line(
                vec![
                    center + Vec2::new(-direction * size * 0.18, -size * 0.35),
                    center + Vec2::new(direction * size * 0.18, 0.),
                    center + Vec2::new(-direction * size * 0.18, size * 0.35),
                ],
                s,
            );
        }
        Icon::Up | Icon::Down => {
            let direction = if matches!(kind, Icon::Up) { -1. } else { 1. };
            p.line_segment(
                [
                    center + Vec2::new(0., -direction * size * 0.4),
                    center + Vec2::new(0., direction * size * 0.4),
                ],
                s,
            );
            p.line(
                vec![
                    center + Vec2::new(-size * 0.3, 0.),
                    center + Vec2::new(0., direction * size * 0.4),
                    center + Vec2::new(size * 0.3, 0.),
                ],
                s,
            );
        }
        Icon::List => {
            for row in 0..3 {
                let y = r.top() + size * (0.15 + row as f32 * 0.35);
                p.circle_filled(Pos2::new(r.left(), y), 1., color);
                p.line_segment(
                    [
                        Pos2::new(r.left() + size * 0.25, y),
                        Pos2::new(r.right(), y),
                    ],
                    s,
                );
            }
        }
        Icon::Pin | Icon::Unpin => {
            // Upright when docked, angled when floating.
            let angle: f32 = if matches!(kind, Icon::Pin) { -0.55 } else { 0. };
            let at = |x: f32, y: f32| {
                center
                    + Vec2::new(
                        x * angle.cos() - y * angle.sin(),
                        x * angle.sin() + y * angle.cos(),
                    ) * size
            };
            p.line(vec![at(-0.25, -0.38), at(0.25, -0.38)], s);
            p.line(
                vec![
                    at(-0.17, -0.38),
                    at(-0.17, -0.04),
                    at(-0.32, 0.12),
                    at(0.32, 0.12),
                    at(0.17, -0.04),
                    at(0.17, -0.38),
                ],
                s,
            );
            p.line_segment([at(0., 0.12), at(0., 0.44)], s);
        }
        Icon::Pause => {
            for dx in [-0.18, 0.18] {
                p.line_segment(
                    [
                        center + Vec2::new(dx, -0.35) * size,
                        center + Vec2::new(dx, 0.35) * size,
                    ],
                    Stroke::new(3_f32, color),
                );
            }
        }
        Icon::Stop => {
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(size * 0.61)),
                2.,
                color,
            );
        }
        Icon::Video => {
            let body = Rect::from_center_size(
                center - Vec2::new(size * 0.12, 0.),
                Vec2::new(size * 0.56, size * 0.56),
            );
            p.rect_stroke(body, 2., s, egui::StrokeKind::Inside);
            p.line(
                vec![
                    body.right_center() - Vec2::new(0., size * 0.11),
                    center + Vec2::new(0.42, -0.29) * size,
                    center + Vec2::new(0.42, 0.29) * size,
                    body.right_center() + Vec2::new(0., size * 0.11),
                ],
                s,
            );
        }
        Icon::Film => {
            let frame = Rect::from_min_max(point(0.09, 0.13), point(0.91, 0.87));
            p.rect_stroke(frame, 3, s, egui::StrokeKind::Inside);
            for x in [0.30, 0.70] {
                p.line_segment([point(x, 0.16), point(x, 0.84)], s);
            }
            for y in [0.38, 0.62] {
                p.line_segment([point(0.12, y), point(0.30, y)], s);
                p.line_segment([point(0.70, y), point(0.88, y)], s);
            }
        }
        Icon::Paste => {
            let clip = Rect::from_min_max(point(0.34, 0.09), point(0.64, 0.27));
            p.line(
                vec![
                    point(0.34, 0.21),
                    point(0.15, 0.21),
                    point(0.15, 0.91),
                    point(0.83, 0.91),
                    point(0.83, 0.21),
                    point(0.64, 0.21),
                ],
                s,
            );
            p.rect_stroke(clip, 2, s, egui::StrokeKind::Middle);
            p.line_segment([point(0.49, 0.42), point(0.49, 0.75)], s);
            p.line(
                vec![point(0.34, 0.61), point(0.49, 0.76), point(0.64, 0.61)],
                s,
            );
        }
        Icon::Play => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    center + Vec2::new(-0.25, -0.38) * size,
                    center + Vec2::new(0.38, 0.) * size,
                    center + Vec2::new(-0.25, 0.38) * size,
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Refresh => {
            let points = (0..24)
                .map(|i| center + Vec2::angled(0.2 + i as f32 / 23. * 5.2) * size * 0.4)
                .collect();
            p.line(points, s);
            let tip = center + Vec2::angled(5.4) * size * 0.4;
            p.line(
                vec![
                    tip + Vec2::new(-size * 0.27, 0.),
                    tip,
                    tip + Vec2::new(0., -size * 0.27),
                ],
                s,
            );
        }
    }
}

pub fn nav_button(ui: &mut egui::Ui, label: &str, kind: Icon, selected: bool) -> egui::Response {
    let p = palette(ui.ctx());
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), heading(ui.ctx(), 13.), p.ink);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(43. + text.size().x, 34.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    let solid = selected && workspace(ui.ctx()) == WorkspaceStyle::Linen;
    let ink = if solid {
        p.on_highlight()
    } else if selected {
        p.highlight()
    } else if response.hovered() {
        p.ink
    } else {
        p.muted
    };
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            8,
            if solid {
                p.highlight()
            } else if selected {
                p.cream
            } else {
                p.paper
            },
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            8,
            Stroke::new(1_f32, p.highlight()),
            egui::StrokeKind::Inside,
        );
    }
    icon(
        ui.painter(),
        rect.left_center() + Vec2::new(18., 0.),
        kind,
        ink,
        16.,
    );
    ui.painter().galley_with_override_text_color(
        rect.left_center() + Vec2::new(32., -text.size().y / 2.),
        text,
        ink,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn primary<'a>(ctx: &egui::Context, label: &'a str) -> egui::Button<'a> {
    egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(palette(ctx).accent)
}

/// A compact on/off switch; the label is part of the target.
pub fn toggle(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    let p = palette(ui.ctx());
    let text = ui
        .painter()
        .layout_no_wrap(label.into(), egui::FontId::proportional(13.), p.ink);
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(38. + text.size().x, 24.), egui::Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, label)
    });
    if ui.is_rect_visible(rect) {
        let t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("on"), *value, 0.12);
        let track = Rect::from_min_size(
            egui::pos2(rect.left(), rect.center().y - 8.),
            Vec2::new(28., 16.),
        );
        let off = p.border.lerp_to_gamma(p.muted, 0.35);
        gradient(
            ui.painter(),
            track,
            8.,
            off.lerp_to_gamma(p.accent_top, t),
            off.lerp_to_gamma(p.accent, t),
        );
        let knob = egui::pos2(
            egui::lerp(track.left() + 8.0..=track.right() - 8., t),
            track.center().y,
        );
        ui.painter()
            .circle_filled(knob + Vec2::new(0., 1.), 6.5, Color32::from_black_alpha(36));
        ui.painter().circle_filled(knob, 6., Color32::WHITE);
        ui.painter().galley(
            egui::pos2(track.right() + 10., rect.center().y - text.size().y * 0.5),
            text,
            p.ink,
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(2.),
                6,
                Stroke::new(1.5_f32, p.accent),
                egui::StrokeKind::Inside,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Mutually exclusive choices on one recessed track with a sliding accent pill.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    items: &[(T, &str, Option<Icon>, &str)],
) -> bool {
    segmented_with_palette(ui, name, value, items, palette(ui.ctx()))
}

pub(crate) fn segmented_with_palette<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    items: &[(T, &str, Option<Icon>, &str)],
    p: Palette,
) -> bool {
    segmented_track(ui, name, value, items, p, false)
}

pub(crate) fn segmented_row<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    items: &[(T, &str, Option<Icon>, &str)],
) -> bool {
    segmented_track(ui, name, value, items, palette(ui.ctx()), true)
}

pub(crate) fn segmented_track<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    items: &[(T, &str, Option<Icon>, &str)],
    p: Palette,
    fill_row: bool,
) -> bool {
    let font = egui::FontId::proportional(12.5);
    let mut widths: Vec<f32> = items
        .iter()
        .map(|(_, label, icon, _)| {
            let text = ui
                .painter()
                .layout_no_wrap((*label).into(), font.clone(), p.ink);
            (text.size().x + if icon.is_some() { 44. } else { 24. }).max(42.)
        })
        .collect();
    if fill_row && !widths.is_empty() {
        let extra =
            (ui.available_width() - 4. - widths.iter().sum::<f32>()).max(0.) / widths.len() as f32;
        for width in &mut widths {
            *width += extra;
        }
    }
    let (track, _) = ui.allocate_exact_size(
        Vec2::new(widths.iter().sum::<f32>() + 4., 28.),
        egui::Sense::hover(),
    );
    ui.painter().rect(
        track,
        8,
        p.base,
        Stroke::new(1_f32, p.border),
        egui::StrokeKind::Inside,
    );
    let mut cells = Vec::with_capacity(items.len());
    let mut x = track.left() + 2.;
    for width in &widths {
        cells.push(Rect::from_min_size(
            egui::pos2(x, track.top() + 2.),
            Vec2::new(*width, 24.),
        ));
        x += width;
    }
    if let Some(selected) = items.iter().position(|item| item.0 == *value) {
        let id = ui.id().with(name);
        let left = ui.ctx().animate_value_with_time(
            id.with("x"),
            cells[selected].left() - track.left(),
            0.12,
        );
        let width = ui
            .ctx()
            .animate_value_with_time(id.with("w"), cells[selected].width(), 0.12);
        satin_with_palette(
            ui.painter(),
            Rect::from_min_size(
                egui::pos2(track.left() + left, cells[selected].top()),
                Vec2::new(width, 24.),
            ),
            6.,
            true,
            false,
            p,
        );
    }
    let mut changed = false;
    let mut focused = None;
    for (index, ((choice, label, icon, hint), rect)) in items.iter().zip(cells).enumerate() {
        let selected = *choice == *value;
        let response = ui.interact(rect, ui.id().with((name, *label)), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                *label,
            )
        });
        let color = if selected {
            Color32::WHITE
        } else if response.hovered() {
            p.ink
        } else {
            p.muted.lerp_to_gamma(p.ink, 0.35)
        };
        if !selected && response.hovered() {
            ui.painter().rect_filled(rect.shrink(1.), 6, p.cream);
        }
        let text = ui
            .painter()
            .layout_no_wrap((*label).into(), font.clone(), color);
        let gap = if icon.is_some() { 20. } else { 0. };
        let left = rect.center().x - (text.size().x + gap) * 0.5;
        if let Some(kind) = icon {
            self::icon(
                ui.painter(),
                egui::pos2(left + 7., rect.center().y),
                *kind,
                color,
                14.,
            );
        }
        ui.painter().galley(
            egui::pos2(left + gap, rect.center().y - text.size().y * 0.5),
            text,
            color,
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                6,
                Stroke::new(1.5_f32, p.accent),
                egui::StrokeKind::Inside,
            );
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let response = if hint.is_empty() {
            response
        } else {
            response.hover_hint(*hint)
        };
        if response.clicked() && !selected {
            *value = *choice;
            changed = true;
        }
        if response.has_focus() {
            focused = Some(index);
        }
    }
    if let Some(index) = focused
        && let Some(target) =
            arrow_target(ui, ui.id().with((name, items[index].1)), index, items.len())
    {
        ui.memory_mut(|memory| memory.request_focus(ui.id().with((name, items[target].1))));
        changed |= *value != items[target].0;
        *value = items[target].0;
    }
    changed
}

/// Left and right arrows step through a focused group instead of leaving it.
/// Returns the index to move to when one was pressed this frame.
pub fn arrow_target(ui: &egui::Ui, focused: egui::Id, index: usize, count: usize) -> Option<usize> {
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            focused,
            egui::EventFilter {
                horizontal_arrows: true,
                ..Default::default()
            },
        )
    });
    let (left, right) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::ArrowLeft),
            input.key_pressed(egui::Key::ArrowRight),
        )
    });
    if right && index + 1 < count {
        Some(index + 1)
    } else if left && index > 0 {
        Some(index - 1)
    } else {
        None
    }
}

/// egui's checkbox behavior with a squared box that fills with the accent when on.
pub fn checkbox(
    ui: &mut egui::Ui,
    value: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    ui.scope(|ui| {
        style_checkbox(ui, *value);
        ui.checkbox(value, text)
    })
    .inner
}

/// Also used for mixed-state checkboxes in the Library.
pub(crate) fn style_checkbox(ui: &mut egui::Ui, checked: bool) {
    let p = palette(ui.ctx());
    let widgets = &mut ui.visuals_mut().widgets;
    for state in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
    ] {
        state.corner_radius = egui::CornerRadius::same(4);
        if checked {
            state.bg_fill = p.accent;
            state.bg_stroke.color = p.accent;
            state.fg_stroke.color = Color32::WHITE;
        }
    }
}

/// The single most important action on a surface: a vivid capture-red satin button.
pub fn capture_button(ui: &mut egui::Ui, label: &str, size: Vec2) -> egui::Response {
    capture_button_with_icon(ui, label, size, Icon::Capture)
}

pub fn capture_button_with_icon(
    ui: &mut egui::Ui,
    label: &str,
    size: Vec2,
    glyph: Icon,
) -> egui::Response {
    let text = ui.painter().layout_no_wrap(
        label.into(),
        egui::FontId::proportional(if size.y < 36. { 13.5 } else { 14.5 }),
        Color32::WHITE,
    );
    // A zero width fits the label.
    let size = Vec2::new(
        if size.x > 0. {
            size.x
        } else {
            text.size().x + 50.
        },
        size.y,
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if ui.is_rect_visible(rect) {
        let p = palette(ui.ctx());
        let pressed = response.is_pointer_button_down_on();
        let hover =
            ui.ctx()
                .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
        satin_with_palette(
            ui.painter(),
            rect,
            9.,
            true,
            pressed,
            Palette {
                accent: Color32::from_rgb(208, 36, 42),
                accent_top: Color32::from_rgb(250, 96, 76)
                    .lerp_to_gamma(Color32::from_rgb(255, 128, 104), hover),
                ..p
            },
        );
        let left = rect.center().x - (text.size().x + 26.) * 0.5;
        let nudge = if pressed { 1. } else { 0. };
        icon(
            ui.painter(),
            egui::pos2(left + 9., rect.center().y + nudge),
            glyph,
            Color32::WHITE,
            18.,
        );
        ui.painter().galley(
            egui::pos2(left + 26., rect.center().y - text.size().y * 0.5 + nudge),
            text,
            Color32::WHITE,
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(2.),
                11,
                Stroke::new(1.5_f32, p.ginger),
                egui::StrokeKind::Outside,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A compact toolbar action with an accessible name and a hover label.
pub fn icon_button(ui: &mut egui::Ui, label: &str, kind: Icon) -> egui::Response {
    let response = ui.add_sized([24., 22.], egui::Button::new(""));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    icon(
        ui.painter(),
        response.rect.center(),
        kind,
        palette(ui.ctx()).ink,
        14.,
    );
    response.hover_hint(label)
}

pub(crate) fn info_button(
    ui: &mut egui::Ui,
    label: &str,
    kind: Icon,
    tone: TileTone,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(28., 24.), egui::Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), open, label)
    });
    satin_button(ui, rect, &response, open, satin_ink(ui.ctx(), tone));
    sculpted_icon(
        ui.painter(),
        rect.center(),
        kind,
        tone,
        19.,
        Some(Icon::Info),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint(label)
}

pub(crate) fn info_badge(ui: &mut egui::Ui, kind: Icon, tone: TileTone, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    sculpted_icon(ui.painter(), rect.center(), kind, tone, size - 2., None);
}

/// Icon-only document action, aligned with the neighboring 30-point actions.
pub fn document_icon_button(ui: &mut egui::Ui, label: &str, kind: Icon) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if let Some(tone) = document_tone(kind) {
        let ink = satin_button(ui, rect, &response, false, satin_ink(ui.ctx(), tone));
        icon(ui.painter(), rect.center(), kind, ink, 18.);
    } else {
        if response.hovered() || response.has_focus() || response.is_pointer_button_down_on() {
            ui.painter()
                .rect_filled(rect, 6, ui.style().interact(&response).bg_fill);
        }
        icon(
            ui.painter(),
            rect.center(),
            kind,
            palette(ui.ctx()).ink,
            18.,
        );
    }
    response.hover_hint(label)
}

fn document_tone(kind: Icon) -> Option<TileTone> {
    match kind {
        Icon::Open => Some(TileTone::Blue),
        Icon::OpenProject | Icon::Save | Icon::SaveAs => Some(TileTone::Clay),
        Icon::Print => Some(TileTone::Slate),
        Icon::Keyboard => Some(TileTone::Violet),
        Icon::Favorite => Some(TileTone::Clay),
        Icon::View | Icon::Search => Some(TileTone::Teal),
        _ => None,
    }
}

/// Block interaction during background work without flashing the surrounding UI.
/// Restore only this scope's opacity: individually unavailable child controls
/// still use their usual disabled appearance, and dialogs can still dim it.
pub fn input_scope<R>(
    ui: &mut egui::Ui,
    enabled: bool,
    keep_appearance: bool,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    ui.scope(|ui| {
        if !enabled {
            let opacity = ui.opacity();
            ui.disable();
            if keep_appearance {
                ui.set_opacity(opacity);
            }
        }
        contents(ui)
    })
}

pub fn action_button(
    ui: &mut egui::Ui,
    label: &str,
    kind: Icon,
    enabled: bool,
    primary: bool,
) -> egui::Response {
    action_button_with_tone(ui, label, kind, enabled, primary, None)
}

pub fn toolbar_action_button(
    ui: &mut egui::Ui,
    label: &str,
    kind: Icon,
    enabled: bool,
    primary: bool,
) -> egui::Response {
    action_button_with_tone(ui, label, kind, enabled, primary, document_tone(kind))
}

fn action_button_with_tone(
    ui: &mut egui::Ui,
    label: &str,
    kind: Icon,
    enabled: bool,
    primary: bool,
    tone: Option<TileTone>,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let text = ui.painter().layout_no_wrap(
            label.into(),
            egui::FontId::proportional(12.),
            palette(ui.ctx()).ink,
        );
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(text.size().x + 40., 30.), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
        });
        let toolbar_ink = tone.map(|tone| satin_ink(ui.ctx(), tone));
        let color = if toolbar_ink.is_some() {
            satin_label_color(ui.ctx(), primary || response.hovered())
        } else if primary {
            Color32::WHITE
        } else {
            palette(ui.ctx()).ink
        };
        let center = rect.left_center() + Vec2::new(15., 0.);
        if let Some(ink) = toolbar_ink {
            let ink = satin_button(ui, rect, &response, false, ink);
            let kind = if matches!(kind, Icon::Save) {
                Icon::Layers
            } else {
                kind
            };
            icon(ui.painter(), center, kind, ink, 17.);
        } else {
            let visuals = ui.style().interact(&response);
            ui.painter().rect(
                rect,
                6,
                if primary {
                    palette(ui.ctx()).accent
                } else if response.hovered() {
                    visuals.bg_fill
                } else {
                    Color32::TRANSPARENT
                },
                if primary || response.hovered() || response.has_focus() {
                    visuals.bg_stroke
                } else {
                    Stroke::NONE
                },
                egui::StrokeKind::Inside,
            );
            if primary {
                satin(
                    ui.painter(),
                    rect,
                    6.,
                    true,
                    response.is_pointer_button_down_on(),
                );
            }
            icon(ui.painter(), center, kind, color, 14.);
        }
        ui.painter().text(
            rect.left_center() + Vec2::new(29., 0.),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.),
            color,
        );
        response
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proportional_ui_font_renders_arrow_keys_and_menu_symbols() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let font = egui::FontId::proportional(13.);
            ctx.fonts_mut(|fonts| {
                for symbol in "←→↑↓▾›⏵⌘⇧".chars() {
                    assert!(fonts.has_glyph(&font, symbol), "missing UI symbol {symbol}");
                }
                #[cfg(target_os = "macos")]
                assert!(fonts.has_glyph(&font, '⌃'), "missing Mac Control symbol");
            });
        });
    }

    #[test]
    fn finishes_are_context_local_and_preserve_control_geometry() {
        let ctx = egui::Context::default();
        let other = egui::Context::default();
        apply(&ctx);
        apply(&other);
        ctx.set_zoom_factor(1.3);
        let original = (*ctx.style()).clone();
        let mut reference = None;
        for finish in GuiFinish::ALL {
            set_finish(&ctx, finish);
            let style = ctx.style();
            assert_eq!(style.spacing.item_spacing, original.spacing.item_spacing);
            assert_eq!(
                style.spacing.button_padding,
                original.spacing.button_padding
            );
            assert_eq!(style.spacing.interact_size, original.spacing.interact_size);
            assert_eq!(style.text_styles, original.text_styles);
            assert_eq!(
                palette(&other).accent,
                GuiFinish::CobaltSatin.palette().accent
            );
            let mut rectangles = Vec::new();
            // Settle font/layout state, as a real application does over its first frames.
            for _ in 0..2 {
                rectangles.clear();
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 700.))),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            rectangles.push(nav_button(ui, "Editor", Icon::Edit, true).rect);
                            rectangles.push(icon_button(ui, "Copy", Icon::Copy).rect);
                            rectangles
                                .push(action_button(ui, "Capture", Icon::Capture, true, true).rect);
                            rectangles.push(crate::dialogs::primary(ui, "Done", Icon::Check).rect);
                        });
                    },
                );
            }
            assert_eq!(ctx.zoom_factor(), 1.3);
            if let Some(expected) = &reference {
                assert_eq!(&rectangles, expected);
            } else {
                reference = Some(rectangles);
            }
        }
    }

    #[test]
    fn arrow_keys_step_through_a_focused_segmented_control() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut value = 0;
        let mut frame = |events: Vec<egui::Event>| {
            let mut changed = false;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320., 80.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        changed = segmented(
                            ui,
                            "delay",
                            &mut value,
                            &[
                                (0, "Off", None, ""),
                                (3, "3s", None, ""),
                                (5, "5s", None, ""),
                            ],
                        );
                    });
                },
            );
            changed
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![]);
        frame(vec![key(egui::Key::Tab)]);
        frame(vec![]);
        assert!(frame(vec![key(egui::Key::ArrowRight)]));
        frame(vec![]);
        assert!(frame(vec![key(egui::Key::ArrowRight)]));
        frame(vec![]);
        // The last choice is an end stop, and Left steps back.
        assert!(!frame(vec![key(egui::Key::ArrowRight)]));
        assert!(frame(vec![key(egui::Key::ArrowLeft)]));
        assert_eq!(value, 3);
    }

    #[test]
    fn finish_text_and_selected_controls_have_readable_contrast() {
        fn luminance(c: Color32) -> f32 {
            let channel = |n: u8| {
                let n = n as f32 / 255.;
                if n <= 0.04045 {
                    n / 12.92
                } else {
                    ((n + 0.055) / 1.055).powf(2.4)
                }
            };
            channel(c.r()) * 0.2126 + channel(c.g()) * 0.7152 + channel(c.b()) * 0.0722
        }
        let ratio = |a, b| {
            let a = luminance(a);
            let b = luminance(b);
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for workspace in WorkspaceStyle::ALL {
            for finish in GuiFinish::ALL {
                let p = workspace.palette(finish);
                for (text, background) in [
                    (p.highlight(), p.surface),
                    (p.on_highlight(), p.highlight()),
                    (p.highlight(), p.cream),
                    (p.ink, p.paper),
                    (Color32::WHITE, p.accent),
                    (Color32::WHITE, p.accent.lerp_to_gamma(p.accent_top, 0.2)),
                    (p.ginger, p.navy),
                ] {
                    assert!(
                        ratio(text, background) >= 4.5,
                        "{workspace:?} {finish:?}: {text:?} on {background:?} {}",
                        ratio(text, background)
                    );
                }
            }
        }
    }

    #[test]
    fn thumbnail_readout_hides_on_release_even_with_keyboard_focus() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut width = 160;
        let mut frame = |events| {
            let mut response = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let slider = thumbnail_slider(ui, &mut width, 56..=288);
                        if slider.drag_started() {
                            slider.request_focus();
                        }
                        response = Some(slider);
                    });
                },
            );
            let readout = output.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == format!("{width} px"))
            });
            (response.unwrap(), readout)
        };
        let (slider, visible) = frame(vec![]);
        assert!(!visible);
        let pos = slider.rect.center();
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(frame(vec![egui::Event::PointerMoved(pos), pointer(true)]).1);
        assert!(!frame(vec![egui::Event::PointerMoved(pos + Vec2::Y * 50.)]).1);
        assert!(frame(vec![egui::Event::PointerMoved(pos)]).1);
        let (slider, visible) = frame(vec![pointer(false)]);
        assert!(slider.has_focus());
        assert!(!visible);
        let key = |pressed| egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(frame(vec![key(true)]).1);
        assert!(!frame(vec![key(false)]).1);
    }

    #[test]
    fn custom_slider_keeps_native_pointer_keyboard_and_disabled_behavior() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut value = 50.;
        let frame = |value: &mut f32, events, enabled| {
            let mut response = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.add_enabled_ui(enabled, |ui| {
                            response = Some(slider_track(
                                ui,
                                value,
                                1.0..=100.0,
                                "Opacity",
                                Track::Value,
                            ));
                        });
                    });
                },
            );
            (response.unwrap(), output)
        };
        let (response, output) = frame(&mut value, vec![], true);
        assert!(response.rect.height() >= 24.);
        assert!(output.shapes.iter().any(|s| matches!(&s.shape,
            egui::Shape::Circle(c) if c.radius == 6. && c.fill == Color32::WHITE)));
        let target = response.rect.center() + Vec2::new(20., 0.);
        let pointer = |pressed| egui::Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &mut value,
            vec![egui::Event::PointerMoved(target), pointer(true)],
            true,
        );
        let (response, _) = frame(&mut value, vec![pointer(false)], true);
        assert!(value > 50.);
        let before = value;
        ctx.memory_mut(|memory| memory.request_focus(response.id));
        frame(
            &mut value,
            vec![egui::Event::Key {
                key: egui::Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            true,
        );
        assert!(value > before);
        value = 25.;
        frame(&mut value, vec![], false);
        frame(&mut value, vec![pointer(true)], false);
        frame(&mut value, vec![pointer(false)], false);
        assert_eq!(value, 25.);
    }

    #[test]
    fn native_theme_events_keep_the_custom_palette_and_spacing() {
        let ctx = egui::Context::default();
        apply(&ctx);
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let _ = ctx.run(
                egui::RawInput {
                    system_theme: Some(theme),
                    ..Default::default()
                },
                |_| {},
            );
            assert_eq!(ctx.style().visuals.panel_fill, palette(&ctx).paper);
            assert_eq!(
                ctx.style().visuals.selection.stroke.color,
                palette(&ctx).accent
            );
            assert_eq!(ctx.style().spacing.button_padding, Vec2::new(13.0, 9.0));
        }
    }
}
