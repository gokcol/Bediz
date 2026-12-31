use super::*;
use crate::updates::{self, Edition, Outcome};
use egui::{Align2, Frame, RichText};

impl MyImageApp {
    fn update_window_parent(frame: &eframe::Frame) -> Option<isize> {
        #[cfg(target_os = "windows")]
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = frame.window_handle()
                && let RawWindowHandle::Win32(handle) = handle.as_raw()
            {
                return Some(handle.hwnd.get());
            }
        }
        let _ = frame;
        None
    }

    pub(super) fn open_mac_app_store(ctx: &egui::Context) {
        ctx.open_url(egui::OpenUrl::new_tab(format!(
            "https://apps.apple.com/app/id{}",
            updates::MAC_APP_STORE_ID
        )));
    }

    pub(super) fn start_update_check(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if cfg!(mac_app_store) {
            Self::open_mac_app_store(ctx);
            return;
        }
        if self.updates.open {
            self.updates.showing_status = true;
        }
        if self.updates.checking() {
            return;
        }
        self.settings.updates.last_attempt = Some(updates::now());
        self.persist_settings();
        self.updates.start(ctx, Self::update_window_parent(frame));
    }

    /// Keep opt-in checks alive in the tray, without opening a window or interrupting capture.
    pub(super) fn poll_update_service(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        self.updates.poll(ctx);
        if std::mem::take(&mut self.updates.manual_request) {
            self.start_update_check(ctx, frame);
        }
        if !cfg!(mac_app_store)
            && !self.demo
            && !self.quitting
            && !self.busy
            && self.pending_capture.is_none()
            && self.selection.is_none()
            && self.scroll_session.is_none()
            && self.recording.is_none()
            && !self.steps.active()
            && !self.updates.open
            && self.editor.autosave_ready()
            && self.settings.updates.due(updates::now())
        {
            self.start_update_check(ctx, frame);
        }
        if !cfg!(mac_app_store) && self.settings.updates.automatic {
            ctx.request_repaint_after(Duration::from_secs(60));
        }
    }

    /// Called only after capture/hidden-window early returns, before workspace input.
    pub(super) fn prepare_updates(&mut self, ctx: &egui::Context) {
        // New installations have no upgrade to announce. Returning users
        // get a badge on the Calico menu, never a modal that takes focus.
        if !self.demo
            && !self.updates.pending_notes
            && self.settings.updates.seen_release.is_none()
            && self.recovery.ready
            && self.workspace_unobscured()
            && !self.busy
            && !ctx.wants_keyboard_input()
        {
            self.settings.updates.seen_release = Some(updates::release_id());
            self.persist_settings();
        }
    }

    pub(super) fn updates_ui(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.updates.open {
            return;
        }
        let mut check = false;
        let mut changed = false;
        let mut close = false;
        let notes = updates::notes();
        let edition = Edition::current();
        let status = self.updates.showing_status && edition != Edition::MacAppStore;
        if !status && self.updates.pending_notes {
            self.updates.pending_notes = false;
            self.settings.updates.seen_release = Some(updates::release_id());
            self.persist_settings();
        }
        let palette = appearance::palette(ctx);
        let width = (ctx.content_rect().width() - 80.).clamp(220., 540.);
        let body_height = (ctx.content_rect().height() - 150.).max(80.);
        let id = egui::Id::new("myimage-updates");
        let response = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).anchor(Align2::CENTER_CENTER, Vec2::ZERO))
            .backdrop_color(Color32::from_black_alpha(100))
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1_f32, palette.border))
                    .corner_radius(18)
                    .inner_margin(24)
                    .shadow(egui::Shadow {
                        offset: [0, 18],
                        blur: 48,
                        spread: 0,
                        color: Color32::from_black_alpha(55),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                // Reserve against the viewport, not the modal's initial centered origin.
                ui.set_max_height(body_height.min(610.) + 64.);
                ui.spacing_mut().item_spacing = Vec2::new(8., 8.);
                egui::ScrollArea::vertical()
                    .id_salt(("updates-body", status))
                    .max_height(body_height.min(610.))
                    .min_scrolled_height(0.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Image::new(&self.app_icon)
                                    .fit_to_exact_size(Vec2::splat(56.)),
                            );
                            ui.add_space(6.);
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 38.).max(80.));
                                ui.label(
                                    RichText::new(if status { "Updates" } else { "What's New" })
                                        .size(28.)
                                        .strong()
                                        .color(palette.ink),
                                );
                                ui.label(
                                    RichText::new(if status {
                                        edition.label().to_owned()
                                    } else {
                                        format!(
                                            "The latest improvements in {}",
                                            crate::branding::NAME
                                        )
                                    })
                                    .size(12.)
                                    .color(palette.muted),
                                );
                            });
                            close |= dialogs::close_button(ui);
                        });
                        ui.add_space(8.);
                        Frame::new()
                            .fill(palette.cream)
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Version {} · Build {} · Installed",
                                        notes.installed.version, notes.installed.build
                                    ))
                                    .size(12.)
                                    .strong()
                                    .color(palette.highlight()),
                                );
                            });
                        ui.add_space(12.);
                        if status {
                            Frame::new()
                                .fill(palette.base)
                                .corner_radius(12)
                                .inner_margin(14)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    changed |= self.update_status(ui, edition);
                                });
                            return;
                        }
                        release_sections(ui, &notes.installed);
                        ui.add_space(6.);
                        ui.label(
                            RichText::new("Earlier releases")
                                .strong()
                                .color(palette.ink),
                        );
                        for release in &notes.history {
                            egui::CollapsingHeader::new(format!(
                                "Version {} · Build {}",
                                release.version, release.build
                            ))
                            .id_salt(("release", release.build))
                            .show(ui, |ui| release_sections(ui, release));
                        }
                        ui.add_space(4.);
                        ui.separator();
                        super::about_ui::review_links(ui);
                        if edition == Edition::MacAppStore {
                            ui.label(
                                RichText::new(edition.check_detail())
                                    .size(12.)
                                    .color(palette.muted),
                            );
                        }
                    });
                ui.add_space(12.);
                ui.separator();
                ui.add_space(4.);
                // Always reachable, even when release notes need to scroll.
                ui.horizontal_wrapped(|ui| {
                    check = dialogs::button(
                        ui,
                        if status {
                            "Check Again"
                        } else {
                            edition.check_label()
                        },
                        Icon::Refresh,
                        dialogs::Action::Primary,
                        !self.updates.checking(),
                    )
                    .clicked();
                    close |= dialogs::secondary(ui, "Close", Icon::Close).clicked();
                });
            });
        if changed {
            self.persist_settings();
        }
        if check {
            self.start_update_check(ctx, frame);
        }
        if close || response.should_close() {
            self.updates.open = false;
            self.updates.showing_status = false;
            if !status
                && self.settings.updates.seen_release.as_deref() != Some(&updates::release_id())
            {
                self.settings.updates.seen_release = Some(updates::release_id());
                self.persist_settings();
            }
        }
    }

    fn update_status(&mut self, ui: &mut egui::Ui, edition: Edition) -> bool {
        let p = appearance::palette(ui.ctx());
        let direct = edition == Edition::Direct;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.), egui::Sense::hover());
            appearance::icon(
                ui.painter(),
                rect.center(),
                Icon::Refresh,
                p.highlight(),
                18.,
            );
            ui.label(
                RichText::new(edition.check_detail())
                    .size(14.)
                    .strong()
                    .color(p.ink),
            );
        });
        let mut changed = false;
        match &self.updates.result {
            Some(Ok(Outcome::Current)) => {
                ui.label(if direct {
                    "You’re up to date with the latest stable GitHub release."
                } else {
                    "Microsoft Store has no update for this installation."
                });
            }
            Some(Ok(Outcome::Available {
                title, notes, url, ..
            })) => {
                ui.label(RichText::new(title).strong().color(p.highlight()));
                egui::ScrollArea::vertical()
                    .id_salt("remote-release-notes")
                    .max_height(120.)
                    .show(ui, |ui| {
                        ui.label(notes);
                    });
                let action = if !direct {
                    "Open Microsoft Store"
                } else if cfg!(target_os = "windows") {
                    "View Windows downloads"
                } else {
                    "Download Mac update"
                };
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(action, url);
                    if let Some(id) = self.updates.notification(&self.settings.updates)
                        && ui.link("Dismiss badge").clicked()
                    {
                        self.settings.updates.dismissed_update = Some(id.to_owned());
                        changed = true;
                    }
                });
            }
            #[cfg(any(target_os = "windows", test))]
            Some(Ok(Outcome::StoreInstallRequired)) => {
                ui.label("This package doesn’t support Microsoft Store update checks.");
            }
            Some(Err(error)) => {
                ui.label(RichText::new(error).color(dialogs::DANGER));
            }
            None if self.updates.checking() => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Checking for updates…");
                });
            }
            None => {}
        }
        changed |= appearance::checkbox(
            ui,
            &mut self.settings.updates.automatic,
            "Check automatically once a day",
        )
        .changed();
        ui.label(
            RichText::new(if direct {
                "Checks contact GitHub. Your images and projects stay on your device."
            } else {
                "Checks use Microsoft Store services. Windows manages Store updates."
            })
            .size(11.5)
            .color(p.muted),
        );
        if !matches!(self.updates.result, Some(Ok(Outcome::Available { .. }))) {
            if direct {
                ui.hyperlink_to("Browse GitHub releases", updates::RELEASES_URL);
            } else {
                ui.hyperlink_to("Open Microsoft Store", updates::STORE_URL);
            }
        }
        changed
    }
}

fn release_sections(ui: &mut egui::Ui, release: &updates::Release) {
    let p = appearance::palette(ui.ctx());
    for ((title, shared, platform), icon) in
        release
            .sections()
            .into_iter()
            .zip([Icon::Effects, Icon::Settings, Icon::Check])
    {
        if shared.is_empty() && platform.is_empty() {
            continue;
        }
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.), egui::Sense::hover());
            ui.painter().rect_filled(rect, 7, p.cream);
            appearance::icon(ui.painter(), rect.center(), icon, p.highlight(), 15.);
            ui.label(RichText::new(title).size(15.).strong().color(p.ink));
        });
        for line in shared.iter().chain(platform) {
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(24., 17.), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 2., p.muted);
                ui.add(egui::Label::new(RichText::new(line).size(13.).color(p.ink)).wrap());
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checking_never_marks_unread_notes_seen_or_opens_a_store_on_its_own() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        let frame = eframe::Frame::_new_kittest();
        app.guide_open = false;
        app.updates.pending_notes = true;
        app.settings.updates.seen_release = Some("old".into());
        app.updates.result = Some(Ok(Outcome::Current));
        let _ = ctx.run(Default::default(), |ctx| app.prepare_updates(ctx));
        assert!(app.updates.pending_notes && !app.updates.open);
        let input = egui::RawInput::default();
        let out = ctx.run(input, |ctx| {
            app.open_information_from_menu(ctx, DesktopEvent::CheckUpdates);
        });
        if cfg!(mac_app_store) {
            assert!(!app.updates.open && !app.updates.manual_request);
            assert!(matches!(out.platform_output.commands.as_slice(),
                [egui::OutputCommand::OpenUrl(url)] if url.url == format!("https://apps.apple.com/app/id{}", updates::MAC_APP_STORE_ID)));
        } else {
            assert!(app.updates.open && app.updates.manual_request);
            assert!(out.platform_output.commands.is_empty());
            for _ in 0..3 {
                let out = ctx.run(Default::default(), |ctx| app.updates_ui(ctx, &frame));
                assert!(out.platform_output.commands.is_empty());
            }
        }
        assert!(app.updates.pending_notes);
        assert_eq!(app.settings.updates.seen_release.as_deref(), Some("old"));
        app.open_information_from_menu(&ctx, DesktopEvent::WhatsNew);
        let out = ctx.run(Default::default(), |ctx| app.updates_ui(ctx, &frame));
        assert!(out.platform_output.commands.is_empty());
        assert!(
            !app.updates.pending_notes && !app.updates.manual_request && !app.updates.checking()
        );
        assert_eq!(
            app.settings.updates.seen_release,
            Some(updates::release_id())
        );
    }

    #[test]
    fn updates_modal_blocks_workspace_and_escape_marks_notes_seen() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
        app.guide_open = false;
        app.updates.open = true;
        assert!(!app.workspace_unobscured());
        let frame = eframe::Frame::_new_kittest();
        for index in 0..13 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    [
                        Vec2::new(1200., 800.),
                        Vec2::new(700., 460.),
                        Vec2::new(380., 540.),
                    ][(index / 4).min(2)],
                )),
                ..Default::default()
            };
            if index == 12 {
                input.events.push(egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let output = ctx.run(input, |ctx| app.updates_ui(ctx, &frame));
            if index % 4 == 3 {
                let rect = ctx
                    .memory(|m| m.area_rect(egui::Id::new("myimage-updates")))
                    .unwrap();
                assert!(
                    ctx.content_rect().expand(1.).contains_rect(rect),
                    "update dialog must fit a small workspace: {rect:?}"
                );
                assert!(
                    rect.center().distance(ctx.content_rect().center()) < 2.,
                    "dialog must stay centered: {rect:?}, screen: {:?}",
                    ctx.content_rect()
                );
            }
            assert!(
                output.platform_output.commands.is_empty(),
                "opening or dismissing notes must not launch a download"
            );
        }
        assert!(!app.updates.open);
        assert_eq!(
            app.settings.updates.seen_release,
            Some(updates::release_id())
        );
        assert!(!app.settings.updates.automatic);
        assert!(app.workspace_unobscured());
    }
}
