//! Family About card. See docs/APP-EXPERIENCE-STANDARD.md.
use super::*;
use crate::updates::{self, Edition};
use egui::{Align, Align2, FontId, Frame, RichText, Sense};

#[cfg(not(mac_app_store))]
const GITHUB_URL: &str = "https://github.com/gokcol/Bediz";

#[cfg(any(mac_app_store, test))]
fn mac_review_url(id: Option<&str>) -> Option<String> {
    let id = id?.trim();
    if !id.bytes().all(|b| b.is_ascii_digit()) || id.parse::<u64>().ok()? == 0 {
        return None;
    }
    Some(format!(
        "https://apps.apple.com/app/id{id}?action=write-review"
    ))
}

#[cfg(target_os = "windows")]
fn open_store_review(ctx: &egui::Context) {
    use windows::{
        Win32::UI::{
            Shell::{SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW, ShellExecuteExW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
        core::w,
    };
    // egui's web links launch a browser. Ask Windows to handle the Store protocol directly.
    let mut request = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: w!("ms-windows-store://review/?ProductId=9PL3HWB23J38"),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: The request is initialized and both strings are static and NUL-terminated.
    if unsafe { ShellExecuteExW(&mut request) }.is_err() {
        ctx.open_url(egui::OpenUrl::new_tab(crate::updates::STORE_URL));
    }
}

fn open_review(ctx: &egui::Context) {
    #[cfg(target_os = "windows")]
    if Edition::current() == Edition::MicrosoftStore {
        return open_store_review(ctx);
    }
    #[cfg(mac_app_store)]
    if let Some(url) = mac_review_url(Some(updates::MAC_APP_STORE_ID)) {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
    #[cfg(not(mac_app_store))]
    ctx.open_url(egui::OpenUrl::new_tab(GITHUB_URL));
}

pub(super) fn review_links(ui: &mut egui::Ui) {
    let edition = Edition::current();
    if about_action(
        ui,
        edition.review_label(),
        edition.review_detail(),
        Icon::Favorite,
        true,
    )
    .clicked()
    {
        open_review(ui.ctx());
    }
}

impl MyImageApp {
    pub(super) fn can_open_information(&self) -> bool {
        !self.quitting
            && !self.busy
            && self.pending_capture.is_none()
            && self.selection.is_none()
            && self.scroll_session.is_none()
            && self.recording.is_none()
            && !self.steps.active()
            && self.capture_hotkey_editor.is_none()
            && !self.guide_open
            && !self.help.open
            && !self.appearance_open
            && !self.recovery.prompt
            && self.pending_action.is_none()
            && self.file_dialog.is_none()
            && !self.save_as_panel.open
            && !self.screen_text.open
            && !self.editor.has_modal()
            && self.error.is_none()
    }

    pub(super) fn open_information_from_menu(&mut self, ctx: &egui::Context, event: DesktopEvent) {
        // A menu event queued just before capture/dialog activation must not
        // replace it. About and release notes can switch directly between each other.
        if !self.can_open_information() {
            return;
        }
        if cfg!(mac_app_store) && event == DesktopEvent::CheckUpdates {
            Self::open_mac_app_store(ctx);
            return;
        }
        self.close_capture_launcher(ctx);
        self.finish_edit();
        self.about_open = event == DesktopEvent::About;
        self.updates.open = matches!(event, DesktopEvent::WhatsNew | DesktopEvent::CheckUpdates);
        self.updates.showing_status = event == DesktopEvent::CheckUpdates;
        self.updates.manual_request = event == DesktopEvent::CheckUpdates;
        if event == DesktopEvent::Settings {
            self.settings_tab = app_menu::SettingsTab::for_view(self.view);
            self.startup.reset();
            self.appearance_open = true;
        }
        self.show(ctx);
    }

    pub(super) fn about_ui(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.about_open {
            return;
        }
        let p = appearance::palette(ctx);
        let edition = Edition::current();
        let width = (ctx.content_rect().width() - 60.).clamp(232., 400.);
        let body_height = (ctx.content_rect().height() - 122.).clamp(68., 475.);
        let (mut close, mut show_notes, mut check) = (false, false, false);
        let id = egui::Id::new("about-myimage");
        let response = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).anchor(Align2::CENTER_CENTER, Vec2::ZERO))
            .backdrop_color(Color32::from_black_alpha(100))
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1_f32, p.border))
                    .corner_radius(if cfg!(target_os = "windows") { 10 } else { 17 })
                    .inner_margin(16)
                    .shadow(egui::Shadow {
                        offset: [0, 16],
                        blur: 42,
                        spread: 0,
                        color: Color32::from_black_alpha(55),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.set_max_height(body_height + 64.);
                ui.spacing_mut().item_spacing = Vec2::new(8., 5.);
                egui::ScrollArea::vertical()
                    .id_salt("about-body")
                    .max_height(body_height)
                    .min_scrolled_height(0.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        Frame::new()
                            .fill(p.cream)
                            .corner_radius(12)
                            .inner_margin(11)
                            .show(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    let size = if width < 300. {
                                        42.
                                    } else if width < 380. {
                                        58.
                                    } else {
                                        74.
                                    };
                                    ui.add(
                                        egui::Image::new(&self.app_icon)
                                            .fit_to_exact_size(Vec2::splat(size)),
                                    );
                                    ui.vertical(|ui| {
                                        ui.set_width((ui.available_width() - 37.).max(80.));
                                        ui.spacing_mut().item_spacing.y = 3.;
                                        ui.label(
                                            RichText::new(crate::branding::NAME)
                                                .size(23.)
                                                .strong()
                                                .color(p.ink),
                                        );
                                        ui.label(
                                            RichText::new("Screen capture and annotation")
                                                .size(12.)
                                                .color(p.muted),
                                        );
                                        version_button(ui);
                                    });
                                    close |= dialogs::close_button(ui);
                                });
                            });
                        ui.add_space(3.);
                        show_notes = about_action(
                            ui,
                            "What's New",
                            "Highlights of this version",
                            Icon::Effects,
                            false,
                        )
                        .clicked();
                        ui.separator();
                        let hint = if self.updates.notification(&self.settings.updates).is_some() {
                            "Update available"
                        } else {
                            edition.check_detail()
                        };
                        check = about_action(
                            ui,
                            edition.check_label(),
                            hint,
                            Icon::Refresh,
                            edition == Edition::MacAppStore,
                        )
                        .clicked();
                        ui.separator();
                        review_links(ui);
                        ui.add_space(4.);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("Developed by Orhan Gökçöl")
                                    .size(11.5)
                                    .color(p.muted),
                            );
                            ui.hyperlink_to(
                                RichText::new("Support").size(12.),
                                "mailto:orhan.gokcol@hotmail.com",
                            );
                            #[cfg(not(mac_app_store))]
                            ui.hyperlink_to(
                                RichText::new("Privacy").size(12.),
                                "https://github.com/gokcol/Bediz/blob/main/PRIVACY.md",
                            );
                            #[cfg(mac_app_store)]
                            if ui.link(RichText::new("Privacy").size(12.)).clicked()
                                && !crate::mac_store::open_privacy()
                            {
                                self.error =
                                    Some("Could not open the bundled privacy page.".into());
                            }
                        });
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(edition.label()).size(12.).color(p.muted));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        close |= dialogs::primary(ui, "Close", Icon::Close).clicked();
                    });
                });
            });
        let switch = show_notes || (check && edition != Edition::MacAppStore);
        if close || switch || response.should_close() {
            self.about_open = false;
        }
        if switch {
            self.updates.showing_status = check;
            self.updates.open = true;
        }
        if check {
            self.start_update_check(ctx, frame);
        }
    }
}

fn version_button(ui: &mut egui::Ui) {
    let release = &updates::notes().installed;
    let p = appearance::palette(ui.ctx());
    let version = format!("Version {} · Build {}", release.version, release.build);
    let id = ui.id().with("version-copied");
    let now = ui.input(|i| i.time);
    let copied = ui
        .data(|d| d.get_temp::<f64>(id))
        .is_some_and(|until| now < until);
    let (label, icon) = if copied {
        ("Copied", Icon::Check)
    } else {
        (version.as_str(), Icon::Copy)
    };
    let ink = p.highlight();
    let text = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(12.),
        ink,
        (ui.available_width() - 23.).max(60.),
    );
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), text.size().y.max(24.)),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Copy version and build")
    });
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 6, p.surface);
    }
    appearance::icon(
        ui.painter(),
        rect.left_center() + Vec2::new(text.size().x + 13., 0.),
        icon,
        ink,
        14.,
    );
    ui.painter().galley(
        rect.left_center() - Vec2::new(0., text.size().y * 0.5),
        text,
        ink,
    );
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .hover_hint("Copy version and build")
        .clicked()
    {
        ui.ctx()
            .copy_text(format!("{} · {version}", crate::branding::NAME));
        ui.data_mut(|d| d.insert_temp(id, now + 1.6));
        ui.ctx().request_repaint();
        ui.ctx().request_repaint_after(Duration::from_millis(1650));
    }
}

fn about_action(
    ui: &mut egui::Ui,
    label: &str,
    detail: &str,
    icon: Icon,
    external: bool,
) -> egui::Response {
    let p = appearance::palette(ui.ctx());
    let width = ui.available_width();
    let text_width = (width - 86.).max(65.);
    let title = ui
        .painter()
        .layout(label.into(), FontId::proportional(14.), p.ink, text_width);
    let subtitle = ui.painter().layout(
        detail.into(),
        FontId::proportional(12.),
        p.muted,
        text_width,
    );
    let text_height = title.size().y + 3. + subtitle.size().y;
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, (text_height + 16.).max(54.)),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if response.hovered() || response.has_focus() {
        ui.painter().rect(
            rect,
            9,
            p.base,
            Stroke::new(1_f32, p.border),
            egui::StrokeKind::Inside,
        );
    }
    let ink = match (icon, p.is_dark()) {
        (Icon::Favorite, false) => Color32::from_rgb(170, 94, 9),
        (Icon::Favorite, true) => Color32::from_rgb(255, 191, 89),
        (Icon::Refresh, false) => Color32::from_rgb(11, 120, 107),
        (Icon::Refresh, true) => Color32::from_rgb(102, 220, 194),
        _ => p.highlight(),
    };
    let center = rect.left_center() + Vec2::new(26., 0.);
    ui.painter().rect_filled(
        Rect::from_center_size(center, Vec2::splat(33.)),
        10,
        ink.gamma_multiply(0.13),
    );
    appearance::icon(ui.painter(), center, icon, ink, 19.);
    let pos = rect.left_center() + Vec2::new(54., -0.5 * text_height);
    let below = pos + Vec2::new(0., title.size().y + 3.);
    ui.painter().galley(pos, title, p.ink);
    ui.painter().galley(below, subtitle, p.muted);
    let point = rect.right_center() - Vec2::new(17., 0.);
    let line = Stroke::new(1.6_f32, p.muted);
    let at = |x, y| point + Vec2::new(x, y);
    let arrow = if external {
        ui.painter().line_segment([at(-4., 4.), at(4., -4.)], line);
        [at(-4., -4.), at(4., -4.), at(4., 4.)]
    } else {
        [at(-2., -5.), at(3., 0.), at(-2., 5.)]
    };
    ui.painter().add(egui::Shape::line(arrow.to_vec(), line));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_copies_the_installed_build_without_opening_external_links() {
        let ctx = egui::Context::default();
        let mut target = None;
        let release = &updates::notes().installed;
        let version = format!("Version {} · Build {}", release.version, release.build);
        for pass in 0..3 {
            let mut input = egui::RawInput::default();
            if let Some(pos) = target {
                input.events.push(egui::Event::PointerMoved(pos));
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: pass == 1,
                    modifiers: Default::default(),
                });
            }
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, version_button);
            });
            if pass == 0 {
                target = out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == version => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                });
                assert!(target.is_some());
            }
            if pass == 2 {
                assert!(matches!(out.platform_output.commands.as_slice(),
                    [egui::OutputCommand::CopyText(s)] if s == &format!("Bediz · {version}")));
            } else {
                assert!(out.platform_output.commands.is_empty());
            }
        }
    }

    #[test]
    fn native_settings_switches_from_about_without_stacking_or_checking() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.guide_open = false;
        app.about_open = true;
        app.view = View::Library;
        app.desktop_tx.send(DesktopEvent::Settings).unwrap();
        let _ = ctx.run(Default::default(), |ctx| app.handle_events(ctx));
        assert!(app.appearance_open);
        assert!(app.settings_tab == app_menu::SettingsTab::for_view(View::Library));
        assert!(!app.about_open && !app.updates.open && !app.updates.manual_request);
    }

    #[test]
    fn mac_review_requires_a_numeric_listing_id() {
        for id in [
            None,
            Some(""),
            Some("0"),
            Some("com.myimage.app"),
            Some("123?ref=bad"),
        ] {
            assert_eq!(mac_review_url(id), None);
        }
        assert_eq!(
            mac_review_url(Some("1234567890")).as_deref(),
            Some("https://apps.apple.com/app/id1234567890?action=write-review")
        );
    }

    #[cfg(mac_app_store)]
    #[test]
    fn store_edition_does_not_offer_a_github_rating() {
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, review_links);
        });
        assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(t) if t.galley.job.text.contains("GitHub"))));
        assert!(output.platform_output.commands.is_empty());
    }

    #[cfg(not(mac_app_store))]
    #[test]
    fn github_invitation_opens_only_on_click() {
        if Edition::current() != Edition::Direct {
            return;
        }
        let ctx = egui::Context::default();
        let mut click = None;
        for pass in 0..3 {
            let mut input = egui::RawInput::default();
            if let Some(pos) = click {
                input.events.push(egui::Event::PointerMoved(pos));
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: pass == 1,
                    modifiers: Default::default(),
                });
            }
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, review_links);
            });
            if pass == 0 {
                click = output.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == "Star on GitHub" => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                });
                assert!(click.is_some());
            }
            let commands = &output.platform_output.commands;
            if pass < 2 {
                assert!(commands.is_empty());
            } else {
                assert!(
                    matches!(commands.as_slice(), [egui::OutputCommand::OpenUrl(url)] if url.url == GITHUB_URL)
                );
            }
        }
    }

    #[test]
    fn top_menu_routes_to_shared_dialogs_and_respects_busy_work() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(true)), true);
        app.guide_open = false;
        app.updates.pending_notes = true;
        app.desktop_tx.send(DesktopEvent::About).unwrap();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.handle_events(ctx));
        assert!(app.about_open && !app.updates.open);
        assert!(!app.hidden.load(Ordering::Relaxed));
        assert!(app.updates.pending_notes && !app.updates.manual_request);

        app.desktop_tx.send(DesktopEvent::WhatsNew).unwrap();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.handle_events(ctx));
        assert!(!app.about_open && app.updates.open);
        assert!(!app.updates.checking() && !app.updates.manual_request);

        app.desktop_tx.send(DesktopEvent::CheckUpdates).unwrap();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.handle_events(ctx));
        assert!(app.updates.open);
        assert_eq!(app.updates.manual_request, !cfg!(mac_app_store));

        app.updates.manual_request = false;
        for (busy, saving) in [(true, false), (false, true)] {
            app.busy = busy;
            app.save_as_panel.open = saving;
            let generation = app.generation;
            app.desktop_tx.send(DesktopEvent::About).unwrap();
            app.desktop_tx.send(DesktopEvent::CheckUpdates).unwrap();
            let _ = ctx.run(egui::RawInput::default(), |ctx| app.handle_events(ctx));
            assert!(!app.about_open && app.updates.open);
            assert!(!app.updates.manual_request);
            assert_eq!(app.generation, generation);
        }
    }

    #[test]
    fn about_stays_centered_and_bounded_across_window_sizes_and_finishes() {
        for finish in appearance::GuiFinish::ALL {
            let ctx = egui::Context::default();
            appearance::set_finish(&ctx, finish);
            let mut app =
                MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
            app.guide_open = false;
            app.about_open = true;
            assert!(!app.workspace_unobscured());
            for size in [
                Vec2::new(1200., 800.),
                Vec2::new(700., 460.),
                Vec2::new(380., 540.),
            ] {
                for pass in 0..4 {
                    let output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ctx| app.about_ui(ctx, &eframe::Frame::_new_kittest()),
                    );
                    assert!(output.platform_output.commands.is_empty());
                    if pass == 3 {
                        let rect = ctx
                            .memory(|m| m.area_rect(egui::Id::new("about-myimage")))
                            .unwrap();
                        assert!(
                            ctx.content_rect().expand(1.).contains_rect(rect),
                            "{size:?}: {rect:?}"
                        );
                        assert!(
                            rect.center().distance(ctx.content_rect().center()) < 2.,
                            "dialog must remain centered after resize: {rect:?}"
                        );
                    }
                }
            }
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ctx| app.about_ui(ctx, &eframe::Frame::_new_kittest()),
            );
            assert!(!app.about_open);
        }
    }
}
