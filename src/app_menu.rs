//! Compact Studio Contrast app controls, separate from the image workspace.
use super::*;
use crate::appearance::settings_choice;
use crate::library::{DayStyle, LibraryLayout};
use crate::storage::EditorDock;
use egui::{Align2, FontId, RichText, Sense};

pub(super) fn config(ctx: &egui::Context) -> egui::containers::menu::MenuConfig {
    let palette = appearance::palette(ctx);
    egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .style(move |style: &mut egui::Style| {
            egui::containers::menu::menu_style(style);
            style.spacing.menu_margin = egui::Margin::ZERO;
            style.visuals.window_fill = palette.paper;
            style.visuals.window_stroke = Stroke::new(1_f32, palette.border);
            style.visuals.menu_corner_radius = egui::CornerRadius::same(8);
            style.visuals.popup_shadow = egui::Shadow {
                offset: [0, 8],
                blur: 26,
                spread: 0,
                color: Color32::from_black_alpha(70),
            };
        })
}

pub(super) fn row(
    ui: &mut egui::Ui,
    label: &str,
    icon: Icon,
    enabled: bool,
    trailing: &str,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
        });
        let active = response.hovered() || response.has_focus();
        if active {
            ui.painter().rect(
                rect,
                5,
                appearance::palette(ui.ctx()).cream,
                Stroke::new(1_f32, appearance::palette(ui.ctx()).border),
                egui::StrokeKind::Inside,
            );
        }
        let badge =
            Rect::from_center_size(rect.left_center() + Vec2::new(17., 0.), Vec2::splat(24.));
        ui.painter().rect_filled(
            badge,
            5,
            if active {
                crate::appearance::surface(ui.ctx())
            } else {
                appearance::palette(ui.ctx()).base
            },
        );
        appearance::icon(
            ui.painter(),
            badge.center(),
            icon,
            if active {
                appearance::palette(ui.ctx()).highlight()
            } else {
                crate::appearance::deep_text(ui.ctx())
            },
            14.,
        );
        ui.painter().text(
            rect.left_center() + Vec2::new(37., 0.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.),
            crate::appearance::deep_text(ui.ctx()),
        );
        ui.painter().text(
            rect.right_center() - Vec2::new(10., 0.),
            Align2::RIGHT_CENTER,
            trailing,
            FontId::proportional(11.),
            crate::appearance::palette(ui.ctx()).muted,
        );
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    })
    .inner
}

impl MyImageApp {
    fn calico_menu(&mut self, ui: &mut egui::Ui) {
        use crate::calico_play::Act;
        let palette = appearance::palette(ui.ctx());
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.), Sense::hover());
        // Keep the picker next to the edge where the submenu opens.
        let (film, title) = rect.split_left_right_at_x(rect.left() + 39.);
        let picker = ui
            .interact(film, ui.id().with("calico-picker"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let play = ui
            .interact(title, ui.id().with("calico-surprise"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        for (response, label) in [
            (&picker, "Choose Calico animation"),
            (&play, "Play with Calico"),
        ] {
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
            });
        }
        let p = ui.painter();
        p.rect(
            rect,
            6,
            palette.cream,
            Stroke::new(1_f32, palette.border),
            egui::StrokeKind::Inside,
        );
        for response in [&picker, &play] {
            if response.hovered() || response.has_focus() {
                p.rect_filled(
                    response.rect.shrink(2.),
                    5,
                    palette.highlight().gamma_multiply(0.16),
                );
            }
        }
        p.line_segment(
            [
                film.right_top() + Vec2::Y * 7.,
                film.right_bottom() - Vec2::Y * 7.,
            ],
            Stroke::new(1_f32, palette.border),
        );
        appearance::icon(p, film.center(), Icon::Film, palette.highlight(), 18.);
        p.text(
            title.left_center() + Vec2::new(10., 0.),
            Align2::LEFT_CENTER,
            "Play with Calico",
            FontId::proportional(13.),
            palette.ink,
        );
        p.text(
            title.right_center() - Vec2::new(12., 0.),
            Align2::RIGHT_CENTER,
            "5s",
            FontId::proportional(11.),
            palette.highlight(),
        );
        if play
            .hover_hint("A five-second surprise · Escape to stop")
            .clicked()
        {
            self.calico.start(ui.input(|i| i.time));
            ui.close();
        }
        egui::containers::menu::SubMenu::new().show(ui, &picker, |ui| {
            egui::Frame::NONE.inner_margin(6).show(ui, |ui| {
                ui.set_width(168.);
                egui::ScrollArea::vertical()
                    .max_height((ui.ctx().content_rect().height() - 32.).max(90.))
                    .show(ui, |ui| {
                        for act in Act::ALL {
                            let (label, icon) = match act {
                                Act::Butterfly => ("Butterfly chase", Icon::Effects),
                                Act::Snapshot => ("Instant photo", Icon::Camera),
                                Act::Box => ("Box surprise", Icon::OpenProject),
                                Act::Skateboard => ("Skateboard", Icon::Forward),
                                Act::Balloons => ("Balloon ride", Icon::Up),
                                Act::Run => ("Yarn dash", Icon::Play),
                                Act::Hop => ("Bunny hops", Icon::ScrollVertical),
                                Act::Orbit => ("In orbit", Icon::Refresh),
                                Act::Peek => ("Peekaboo", Icon::Eye),
                                Act::Zoomies => ("Zoomies", Icon::Favorite),
                            };
                            if row(ui, label, icon, true, "").clicked() {
                                self.calico.play_act(ui.input(|i| i.time), act);
                                ui.close();
                            }
                        }
                    });
            });
        });
    }

    pub(super) fn app_menu_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.set_width(278.);
        ui.set_max_height((ctx.content_rect().height() - 55.).max(200.));
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let (header, _) = ui.allocate_exact_size(Vec2::new(278., 58.), Sense::hover());
        ui.painter().rect_filled(
            header,
            egui::CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            },
            crate::appearance::palette(ui.ctx()).navy,
        );
        appearance::calico_tabs(ui.painter(), header.min + Vec2::new(16., 0.));
        ui.painter().image(
            self.app_icon.id(),
            Rect::from_min_size(header.min + Vec2::new(12., 6.), Vec2::splat(46.)),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            Color32::WHITE,
        );
        ui.painter().text(
            header.min + Vec2::new(69., 10.),
            Align2::LEFT_TOP,
            crate::branding::NAME,
            FontId::proportional(21.),
            Color32::WHITE,
        );
        let build = crate::updates::notes().installed.build;
        ui.painter().text(
            header.min + Vec2::new(70., 36.),
            Align2::LEFT_TOP,
            format!("{}  ·  build {build}", env!("CARGO_PKG_VERSION")),
            FontId::proportional(11.),
            Color32::from_gray(195),
        );
        egui::Frame::new().inner_margin(9).show(ui, |ui| {
            ui.set_width(260.);
            ui.spacing_mut().item_spacing = Vec2::new(5., 3.);
            ui.spacing_mut().interact_size.y = 22.;
            ui.spacing_mut().button_padding = Vec2::new(4., 3.);
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 105.).max(130.))
                .show(ui, |ui| {
                self.calico_menu(ui);
                ui.add_space(5.);
                let can_open = !self.busy && self.capture_hotkey_editor.is_none() && !self.guide_open && !self.help.open && !self.about_open && !self.updates.open && !self.appearance_open && !self.recovery.prompt
                    && self.pending_action.is_none() && self.file_dialog.is_none()
                    && !self.editor.has_modal() && !self.save_as_panel.open;
                if row(ui, "Settings", Icon::Settings, can_open, "›").clicked() {
                    self.settings_tab = SettingsTab::for_view(self.view);
                    self.startup.reset();
                    self.appearance_open = true;
                    ui.close();
                }
                if row(ui, if self.view == View::Viewer { "Return to Editor" } else { "View only" }, if self.view == View::Viewer { Icon::Edit } else { Icon::Eye }, can_open && self.document.is_some(), "›").clicked() {
                    self.finish_edit();
                    self.view = if self.view == View::Viewer { View::Editor } else { View::Viewer };
                    ui.close();
                }
                self.recovery_menu(ui);
                if row(ui, "Storage folder", Icon::Open, can_open, "›").clicked() {
                    self.file_dialog = Some(file_browser::FileDialog::Storage);
                    ui.close();
                }
                if row(ui, "Quick start & shortcuts", Icon::Info, can_open, "›").clicked() {
                    self.guide_open = true;
                    ui.close();
                }
                ui.separator();
                let info = can_open && self.can_open_information();
                if row(ui, "Help & tutorials", Icon::List, info, "F1").clicked() {
                    self.open_help(ctx);
                    ui.close();
                }
                if row(ui, "What's New", Icon::Effects, info, if self.updates.pending_notes { "New" } else { "›" }).clicked() {
                    self.open_information_from_menu(ctx, DesktopEvent::WhatsNew);
                    ui.close();
                }
                let update = self.updates.notification(&self.settings.updates).is_some();
                if row(ui, crate::updates::Edition::current().check_label(), Icon::Refresh, info, if update { "Available" } else { "›" }).clicked() {
                    self.open_information_from_menu(ctx, DesktopEvent::CheckUpdates);
                    ui.close();
                }
                ui.separator();
                if row(ui, &format!("About {}", crate::branding::NAME), Icon::Info, info, "›").clicked() {
                    self.open_information_from_menu(ctx, DesktopEvent::About);
                    ui.close();
                }
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 5.) / 2.;
                    ui.allocate_ui_with_layout(Vec2::new(width, 33.), egui::Layout::top_down(egui::Align::Min), |ui| {
                        if row(ui, "Background", Icon::Tray, self.desktop.is_some(), "").hover_hint("Keep running in the menu bar or tray. Return to your workspace from the app icon or choose Open Editor from the menu.").clicked() {
                            self.hide(ctx);
                            ui.close();
                        }
                    });
                    ui.allocate_ui_with_layout(Vec2::new(width, 33.), egui::Layout::top_down(egui::Align::Min), |ui| {
                        if row(ui, &format!("Quit {}", crate::branding::NAME), Icon::Power, true, "").clicked() {
                            self.request_quit(ctx);
                            ui.close();
                        }
                    });
                });
            });
        });
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum SettingsTab {
    #[default]
    Workspace,
    Tools,
    Capture,
    Library,
}

impl SettingsTab {
    const ALL: [Self; 4] = [Self::Workspace, Self::Tools, Self::Capture, Self::Library];

    pub(super) fn for_view(view: View) -> Self {
        match view {
            View::Library | View::Albums | View::Album | View::NewAlbum => Self::Library,
            View::Capture | View::VideoStart => Self::Capture,
            _ => Self::Workspace,
        }
    }

    fn control(self) -> (Self, &'static str, Option<Icon>, &'static str) {
        let (title, icon, hint) = match self {
            Self::Workspace => (
                "Workspace",
                Icon::View,
                "Editor toolbar, panel info icons, theme and interface size",
            ),
            Self::Tools => ("Tools", Icon::Edit, "Tool icons and pointer"),
            Self::Capture => ("Capture", Icon::Camera, "Capture Now theme and startup"),
            Self::Library => (
                "Library",
                Icon::Library,
                "Library view, date groups, Trash confirmation and search",
            ),
        };
        (self, title, Some(icon), hint)
    }
}

fn setting_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(appearance::heading(ui.ctx(), 14.)));
}

impl MyImageApp {
    pub(super) fn appearance_ui(&mut self, ctx: &egui::Context) {
        if !self.appearance_open {
            return;
        }
        let mut workspace = self.settings.workspace_style;
        let mut editor_dock = self.settings.editor_dock;
        let mut finish = self.settings.gui_finish;
        let mut size = self.settings.ui_text_size;
        let mut capture_theme = self.settings.capture_theme;
        let mut scroll_speed = self.settings.scroll_speed;
        let mut icon_style = self.settings.icon_style;
        let mut pointer_style = self.settings.pointer_style;
        let mut confirm_trash = self.settings.confirm_trash;
        let mut library_layout = self.settings.library.layout;
        let mut day_style = self.settings.library.day_style;
        let response = Dialog::new(
            "Settings",
            "Changes apply immediately",
            Icon::Settings,
            462.,
        )
        .modal(ctx, egui::Id::new("appearance-settings"), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
            if appearance::segmented_row(
                ui,
                "settings-tabs",
                &mut self.settings_tab,
                &SettingsTab::ALL.map(SettingsTab::control),
            ) && self.settings_tab == SettingsTab::Capture
            {
                self.startup.reset();
            }
            ui.add_space(4.);
            // One stable panel, with independent scrolling on small displays.
            egui::ScrollArea::vertical()
                .id_salt(("settings-body", self.settings_tab))
                .max_height((ctx.content_rect().height() - 222.).clamp(88., 338.))
                .auto_shrink([false, false])
                .show(ui, |ui| match self.settings_tab {
                    SettingsTab::Workspace => {
                        // Keep this reachable even at Very Large on a small display.
                        setting_title(ui, "Interface size");
                        let sizes = storage::UiTextSize::ALL.map(|choice| {
                            (
                                choice,
                                choice.label(),
                                None,
                                "Scale controls and labels without changing images or annotations.",
                            )
                        });
                        appearance::segmented_row(ui, "interface-size", &mut size, &sizes);
                        ui.add_space(4.);
                        setting_title(ui, "Editor toolbar");
                        appearance::dock_choices(ui, &mut editor_dock, 4, egui::Response::clicked);
                        if self.editor.panel_info_setting(ui) {
                            self.persist_settings();
                            ctx.request_repaint();
                        }
                        ui.add_space(4.);
                        workspace_picker(ui, &mut workspace, &mut finish, editor_dock);
                    }
                    SettingsTab::Tools => {
                        tool_settings(ui, &mut icon_style, &mut pointer_style);
                        ui.separator();
                        self.editor.tool_settings_ui(ui);
                    }
                    SettingsTab::Capture => {
                        capture_settings(ui, &mut capture_theme);
                        if !cfg!(mac_app_store) {
                            ui.separator();
                            setting_title(ui, "Auto-scroll speed");
                            ui.horizontal(|ui| {
                                super::capture_session::scroll_speed_picker(ui, &mut scroll_speed)
                            });
                            ui.weak(scroll_speed.hint());
                            ui.weak("All speeds keep the original resolution.");
                        }
                        ui.separator();
                        setting_title(ui, "Startup");
                        self.startup.ui(ui);
                    }
                    SettingsTab::Library => {
                        library_settings(ui, &mut library_layout);
                        ui.separator();
                        day_style_settings(ui, &mut day_style);
                        ui.separator();
                        appearance::checkbox(
                            ui,
                            &mut confirm_trash,
                            "Ask before moving files to Trash",
                        );
                        ui.separator();
                        setting_title(ui, "Search inside captures");
                        self.discovery.index_settings(ui);
                    }
                });
            dialogs::actions(ui, |ui| dialogs::primary(ui, "Done", Icon::Check).clicked())
        });
        if size != self.settings.ui_text_size {
            self.settings.ui_text_size = size;
            ctx.set_zoom_factor(size.factor());
            self.persist_settings();
        }
        if capture_theme != self.settings.capture_theme
            || scroll_speed != self.settings.scroll_speed
        {
            self.settings.scroll_speed = scroll_speed;
            self.settings.capture_theme = capture_theme;
            self.persist_settings();
        }
        if editor_dock != self.settings.editor_dock {
            self.settings.editor_dock = editor_dock;
            self.persist_settings();
            ctx.request_repaint();
        }
        if workspace != self.settings.workspace_style || finish != self.settings.gui_finish {
            self.settings.workspace_style = workspace;
            self.settings.gui_finish = finish;
            appearance::set_workspace(ctx, workspace, finish);
            self.persist_settings();
        }
        if icon_style != self.settings.icon_style {
            self.settings.icon_style = icon_style;
            crate::icon_style::set(ctx, icon_style);
            self.persist_settings();
        }
        if pointer_style != self.settings.pointer_style {
            self.settings.pointer_style = pointer_style;
            self.persist_settings();
        }
        if confirm_trash != self.settings.confirm_trash {
            self.settings.confirm_trash = confirm_trash;
            self.persist_settings();
        }
        if library_layout != self.settings.library.layout
            || day_style != self.settings.library.day_style
        {
            self.library.set_layout(library_layout);
            self.library.set_day_style(day_style);
            self.sync_library_references();
        }
        if response.inner || response.should_close() {
            self.appearance_open = false;
        }
    }
}

fn capture_settings(ui: &mut egui::Ui, active: &mut crate::capture_panel::CaptureTheme) {
    setting_title(ui, "Capture Now");
    ui.weak(if cfg!(target_os = "macos") {
        "Choose the look of the capture panel in your menu bar."
    } else {
        "Choose the look of the capture panel in your system tray."
    });
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 18.) / 4.;
        for choice in crate::capture_panel::CaptureTheme::ALL {
            let response = settings_choice(
                ui,
                choice.label(),
                *active == choice,
                width,
                |painter, center| {
                    let look = choice.look();
                    let card = Rect::from_center_size(center, Vec2::new(46., 20.));
                    appearance::gradient(painter, card, 5., look.top, look.palette.paper);
                    painter.rect_stroke(
                        card,
                        5,
                        egui::Stroke::new(1_f32, look.palette.border),
                        egui::StrokeKind::Inside,
                    );
                    appearance::gradient(
                        painter,
                        Rect::from_center_size(center - Vec2::new(8., 0.), Vec2::new(20., 10.)),
                        3.,
                        look.palette.accent_top,
                        look.palette.accent,
                    );
                    painter.circle_filled(
                        center + Vec2::new(14., 0.),
                        5.,
                        egui::Color32::from_rgb(228, 62, 56),
                    );
                },
            );
            if response.clicked() {
                *active = choice;
            }
        }
    });
}

fn tool_settings(
    ui: &mut egui::Ui,
    icons: &mut crate::icon_style::IconStyle,
    pointer: &mut crate::pointer_style::PointerStyle,
) {
    setting_title(ui, "Tool icons");
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 12.) / 3.;
        for choice in crate::icon_style::IconStyle::ALL {
            let response = settings_choice(
                ui,
                choice.label(),
                *icons == choice,
                width,
                |painter, center| {
                    for (i, glyph) in [
                        crate::icon_style::Glyph::Arrow,
                        crate::icon_style::Glyph::Callout,
                        crate::icon_style::Glyph::Magnify,
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        crate::icon_style::preview(
                            painter,
                            center + Vec2::new((i as f32 - 1.) * 22., 0.),
                            glyph,
                            appearance::palette(painter.ctx()).ink,
                            17.,
                            choice,
                        );
                    }
                },
            );
            if response.clicked() {
                *icons = choice;
            }
        }
    });
    ui.separator();
    setting_title(ui, "Pointer");
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 6.) / 2.;
        for choice in crate::pointer_style::PointerStyle::ALL {
            if pointer_choice(ui, choice, *pointer == choice, width).clicked() {
                *pointer = choice;
            }
        }
    });
    ui.weak("Calico adds a cat accent to drawing, text and resize pointers.");
}

fn library_settings(ui: &mut egui::Ui, layout: &mut LibraryLayout) {
    setting_title(ui, "Library view");
    for choices in LibraryLayout::ALL.chunks(3) {
        let count = choices.len() as f32;
        let width = (ui.available_width() - (count - 1.) * ui.spacing().item_spacing.x) / count;
        ui.horizontal(|ui| {
            for &choice in choices {
                let response = settings_choice(
                    ui,
                    choice.label(),
                    choice == *layout,
                    width,
                    |painter, center| {
                        let palette = appearance::palette(painter.ctx());
                        let accent = palette.highlight();
                        let muted = palette.muted;
                        let block = |x, y, w, h, color| {
                            painter.rect_filled(
                                Rect::from_min_size(center + Vec2::new(x, y), Vec2::new(w, h)),
                                1,
                                color,
                            );
                        };
                        match choice {
                            LibraryLayout::PreviewDesk => {
                                block(-23., -11., 30., 22., accent);
                                for y in [-11., -3., 5.] {
                                    block(10., y, 13., 6., muted);
                                }
                            }
                            LibraryLayout::DateTimeline => {
                                block(-20., -11., 2., 22., muted);
                                for y in [-9., 3.] {
                                    painter.circle_filled(
                                        center + Vec2::new(-19., y + 3.),
                                        3.,
                                        accent,
                                    );
                                    for x in [-12., 0., 12.] {
                                        block(x, y, 10., 7., accent);
                                    }
                                }
                            }
                            LibraryLayout::ContactSheet => {
                                for y in [-11., -3., 5.] {
                                    for x in [-23., -11., 1., 13.] {
                                        block(x, y, 10., 6., accent);
                                    }
                                }
                            }
                            LibraryLayout::GalleryCards => {
                                for x in [-23., -7., 9.] {
                                    block(x, -10., 14., 16., accent);
                                    block(x, 8., 10., 2., muted);
                                }
                            }
                            LibraryLayout::Classic => {
                                for x in [-23., -7., 9.] {
                                    block(x, -10., 14., 9., accent);
                                    block(x, 1., 14., 9., accent);
                                }
                            }
                        }
                    },
                );
                if response.clicked() {
                    *layout = choice;
                }
            }
        });
    }
}

fn day_style_settings(ui: &mut egui::Ui, active: &mut DayStyle) {
    ui.horizontal_wrapped(|ui| {
        setting_title(ui, "Date groups");
        ui.label(
            RichText::new("Gallery Cards, Classic and Albums")
                .size(11.5)
                .color(appearance::palette(ui.ctx()).muted),
        );
    });
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
        for style in DayStyle::ALL {
            let hint = match style {
                DayStyle::Framed => "Draw a border around each day and its captures",
                DayStyle::Bands => "Separate days with compact, tinted headers",
                DayStyle::Rail => "Show dates beside the thumbnails",
            };
            let response = settings_choice(
                ui,
                style.label(),
                *active == style,
                width,
                |painter, center| day_style_preview(painter, center, style),
            );
            if response.hover_hint(hint).clicked() {
                *active = style;
            }
        }
    });
}

fn day_style_preview(painter: &egui::Painter, center: Pos2, style: DayStyle) {
    let palette = appearance::palette(painter.ctx());
    let accent = palette.highlight();
    let rect = |x, y, w, h| Rect::from_min_size(center + Vec2::new(x, y), Vec2::new(w, h));
    let tile = |x, y, w, h| painter.rect_filled(rect(x, y, w, h), 1, palette.muted);
    match style {
        DayStyle::Framed => {
            painter.rect(
                rect(-24., -12., 48., 24.),
                4,
                palette.surface,
                Stroke::new(1.5_f32, accent),
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(rect(-20., -8., 16., 3.), 1, accent);
            painter.rect_filled(rect(12., -8., 8., 3.), 1, accent);
            for x in [-20., -6., 8.] {
                tile(x, -2., 12., 10.);
            }
        }
        DayStyle::Bands => {
            for y in [-12., 1.] {
                painter.rect_filled(rect(-24., y, 48., 4.), 1, accent.gamma_multiply(0.3));
                painter.rect_filled(rect(-24., y, 12., 4.), 1, accent);
                for x in [-24., -12., 0., 12.] {
                    tile(x, y + 6., 10., 5.);
                }
            }
        }
        DayStyle::Rail => {
            for y in [-11., 1.] {
                painter.rect_filled(rect(-24., y, 2., 10.), 1, accent);
                painter.rect_filled(rect(-20., y, 8., 5.), 1, accent);
                tile(-20., y + 7., 8., 2.);
                for x in [-9., 2., 13.] {
                    tile(x, y, 9., 10.);
                }
            }
        }
    }
}

fn pointer_choice(
    ui: &mut egui::Ui,
    choice: crate::pointer_style::PointerStyle,
    selected: bool,
    width: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::RadioButton,
            ui.is_enabled(),
            selected,
            choice.label(),
        )
    });
    let palette = appearance::palette(ui.ctx());
    ui.painter().rect(
        rect,
        6,
        if selected {
            palette.cream
        } else {
            palette.base
        },
        Stroke::new(
            if selected { 1.5 } else { 1_f32 },
            if selected || response.hovered() || response.has_focus() {
                palette.highlight()
            } else {
                palette.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    crate::pointer_style::preview(
        ui.painter(),
        Rect::from_min_size(rect.min + Vec2::new(7., 3.), Vec2::splat(26.)),
        choice,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 40., rect.center().y),
        Align2::LEFT_CENTER,
        choice.label(),
        FontId::proportional(12.),
        palette.ink,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn workspace_picker(
    ui: &mut egui::Ui,
    active: &mut appearance::WorkspaceStyle,
    finish: &mut appearance::GuiFinish,
    dock: EditorDock,
) {
    use appearance::WorkspaceStyle;
    let theme = appearance::palette(ui.ctx());
    ui.horizontal(|ui| {
        setting_title(ui, "Theme");
        if *active == WorkspaceStyle::Daylight {
            ui.spacing_mut().interact_size.y = 24.;
            ui.spacing_mut().button_padding.y = 3.;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("daylight-colors")
                    .selected_text(finish.label())
                    .width(136.)
                    .show_ui(ui, |ui| {
                        for choice in appearance::GuiFinish::ALL {
                            ui.horizontal(|ui| {
                                let p = choice.palette();
                                let (swatch, _) =
                                    ui.allocate_exact_size(Vec2::new(24., 14.), Sense::hover());
                                ui.painter().rect_filled(swatch, 4, p.cream);
                                ui.painter()
                                    .circle_filled(swatch.center(), 5., p.highlight());
                                ui.selectable_value(finish, choice, choice.label());
                            });
                        }
                    })
                    .response
                    .hover_hint("Daylight colors");
            });
        }
    });
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
        for style in WorkspaceStyle::ALL {
            let selected = *active == style;
            let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 75.), Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::RadioButton,
                    ui.is_enabled(),
                    selected,
                    style.label(),
                )
            });
            let stroke = if selected || response.hovered() || response.has_focus() {
                Stroke::new(if selected { 2. } else { 1_f32 }, theme.highlight())
            } else {
                Stroke::new(1_f32, theme.border)
            };
            ui.painter().rect(
                rect,
                10,
                if selected { theme.cream } else { theme.surface },
                stroke,
                egui::StrokeKind::Inside,
            );
            let preview =
                Rect::from_min_max(rect.min + Vec2::splat(6.), rect.max - Vec2::new(6., 28.));
            workspace_preview(ui.painter(), preview, style, *finish, dock);
            if selected {
                let badge = preview.right_top() + Vec2::new(-9., 9.);
                ui.painter().circle_filled(badge, 8., theme.highlight());
                appearance::icon(ui.painter(), badge, Icon::Check, theme.on_highlight(), 10.);
            }
            ui.painter().text(
                rect.center_bottom() - Vec2::new(0., 14.),
                Align2::CENTER_CENTER,
                style.label(),
                appearance::heading(ui.ctx(), 12.),
                theme.ink,
            );
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .hover_hint(if dock == EditorDock::Classic {
                    style.description()
                } else {
                    match style {
                        WorkspaceStyle::Daylight => "Choose from four color palettes.",
                        WorkspaceStyle::NightStudio => "Dark surfaces with lavender accents.",
                        WorkspaceStyle::Linen => "Warm paper tones and green accents.",
                    }
                })
                .clicked()
            {
                *active = style;
            }
        }
    });
}

/// Draw the actual tool placement at thumbnail size without loading any images.
fn workspace_preview(
    painter: &egui::Painter,
    rect: Rect,
    style: appearance::WorkspaceStyle,
    finish: appearance::GuiFinish,
    dock: EditorDock,
) {
    use appearance::WorkspaceStyle;
    let p = style.palette(finish);
    let at = |x, y| rect.min + rect.size() * Vec2::new(x, y);
    let block = |x, y, w, h, radius: u8, color| {
        painter.rect_filled(
            Rect::from_min_max(at(x, y), at(x + w, y + h)),
            radius,
            color,
        );
    };
    painter.rect_filled(rect, 6, p.stage());
    block(0., 0., 1., 0.16, 3, p.surface);
    block(0.04, 0.055, 0.19, 0.05, 1, p.highlight());
    block(0.78, 0.20, 0.19, 0.74, 3, p.surface);
    for (i, length) in [0.114, 0.078, 0.125, 0.095].into_iter().enumerate() {
        block(0.81, 0.31 + i as f32 * 0.14, length, 0.038, 1, p.muted);
    }
    let (x, y) = match (dock, style) {
        (EditorDock::Classic, WorkspaceStyle::Daylight) => (0.12, 0.42),
        (EditorDock::Magnetic, _) | (EditorDock::Classic, WorkspaceStyle::Linen) => (0.18, 0.32),
        _ => (0.12, 0.24),
    };
    block(x, y, 0.51, 0.44, 3, p.surface);
    block(x + 0.035, y + 0.065, 0.20, 0.31, 2, p.cream);
    painter.circle_filled(at(x + 0.14, y + 0.22), 5., p.highlight());
    block(x + 0.27, y + 0.12, 0.18, 0.05, 1, p.ink);
    block(x + 0.27, y + 0.24, 0.13, 0.04, 1, p.muted);
    let (x, y, w, h) = match (dock, style) {
        (EditorDock::Classic, WorkspaceStyle::Daylight) => (0., 0.16, 0.77, 0.15),
        (EditorDock::Classic, WorkspaceStyle::Linen) => (0., 0.16, 0.10, 0.84),
        (EditorDock::Magnetic, _) => (0.025, 0.23, 0.10, 0.68),
        (EditorDock::Focus, _) => (0.31, 0.75, 0.16, 0.17),
        _ => (0.15, 0.73, 0.47, 0.18),
    };
    block(x, y, w, h, 4, p.surface);
    let count = if dock == EditorDock::Focus { 2 } else { 5 };
    for i in 0..count {
        let t = (i as f32 + 0.5) / count as f32;
        let (u, v) = if h > w { (0.5, t) } else { (t, 0.5) };
        painter.circle_filled(
            at(x + u * w, y + v * h),
            if i == 1 { 2.6 } else { 1.6 },
            if i == 1 { p.highlight() } else { p.muted },
        );
    }
    painter.rect_stroke(
        rect,
        6,
        Stroke::new(1_f32, p.border),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
fn click_setting(ctx: &egui::Context, app: &mut MyImageApp, label: &str) {
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(760., 490.));
    let frame = |app: &mut MyImageApp, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| app.appearance_ui(ctx),
        )
    };
    frame(app, vec![]);
    let controls = frame(app, vec![]).platform_output.accesskit_update.unwrap();
    let bounds = controls
        .nodes
        .iter()
        .find_map(|(_, node)| {
            if node.label()? == label {
                node.bounds()
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("Missing choice {label}"));
    let pos = Pos2::new(
        (bounds.x0 + bounds.x1) as f32 * 0.5,
        (bounds.y0 + bounds.y1) as f32 * 0.5,
    );
    assert!(screen.contains(pos));
    for pressed in [true, false] {
        frame(
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    assert!(app.appearance_open);
}

#[test]
fn workspace_settings_switch_all_editor_docks_without_changing_the_theme_or_pins() {
    let ctx = egui::Context::default();
    let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
    app.appearance_open = true;
    ctx.enable_accesskit();
    ctx.set_zoom_factor(1.);
    let pins = app.settings.editor_toolbar.clone();
    for theme in appearance::WorkspaceStyle::ALL {
        app.settings.workspace_style = theme;
        appearance::set_workspace(&ctx, theme, app.settings.gui_finish);
        for dock in [
            EditorDock::Floating,
            EditorDock::Focus,
            EditorDock::Classic,
            EditorDock::Magnetic,
        ] {
            click_setting(&ctx, &mut app, dock.label());
            assert_eq!(app.settings.editor_dock, dock);
            assert_eq!(app.settings.workspace_style, theme);
            assert_eq!(app.settings.editor_toolbar, pins);
        }
    }
}

#[test]
fn library_settings_switch_date_groups_independently_of_view_and_size() {
    let ctx = egui::Context::default();
    let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
    app.appearance_open = true;
    app.settings_tab = SettingsTab::Library;
    ctx.enable_accesskit();
    ctx.set_zoom_factor(1.);
    let original = app.settings.library.clone();
    assert_eq!(original.day_style, DayStyle::Framed);
    for style in [DayStyle::Bands, DayStyle::Rail, DayStyle::Framed] {
        click_setting(&ctx, &mut app, style.label());
        assert_eq!(app.settings.library.day_style, style);
        assert_eq!(app.settings.library.layout, original.layout);
        assert_eq!(app.settings.library.tile_size, original.tile_size);
    }
}

#[test]
fn settings_opens_the_category_for_the_current_workspace() {
    for view in [View::Library, View::Albums, View::Album, View::NewAlbum] {
        assert_eq!(SettingsTab::for_view(view), SettingsTab::Library);
    }
    for view in [View::Capture, View::VideoStart] {
        assert_eq!(SettingsTab::for_view(view), SettingsTab::Capture);
    }
    for view in [
        View::Home,
        View::Editor,
        View::Viewer,
        View::Create,
        View::Video,
    ] {
        assert_eq!(SettingsTab::for_view(view), SettingsTab::Workspace);
    }
}
