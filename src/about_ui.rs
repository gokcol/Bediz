//! MyPDF-style About card, centered with a fixed footer and platform update actions.
use super::*;
use egui::{Align, Align2, FontId, Frame, RichText, Sense};

const GITHUB_URL: &str = "https://github.com/gokcol/Bediz";

#[cfg(any(target_os = "macos", test))]
fn mac_review_url(id: Option<&str>) -> Option<String> {
    let id = id?.trim();
    if !id.bytes().all(|b| b.is_ascii_digit()) || id.parse::<u64>().ok()? == 0 {
        return None;
    }
    Some(format!(
        "https://apps.apple.com/app/id{id}?action=write-review"
    ))
}

/// The Store build always knows its own listing. Other Mac builds link to it
/// only when a listing id is supplied at build time.
#[cfg(target_os = "macos")]
fn mac_store_id() -> Option<&'static str> {
    option_env!("BEDIZ_MAC_APP_STORE_ID")
        .or(cfg!(mac_app_store).then_some(crate::updates::MAC_APP_STORE_ID))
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

// Keep this inside the existing information dialogs. No startup prompt, tracking or
// external request unless the user chooses a link.
pub(super) fn review_links(ui: &mut egui::Ui) {
    let p = appearance::palette(ui.ctx());
    ui.horizontal(|ui| {
        let (star, _) = ui.allocate_exact_size(Vec2::splat(18.), Sense::hover());
        appearance::icon(ui.painter(), star.center(), Icon::Favorite, p.accent, 17.);
        ui.label(
            RichText::new("Help others discover Bediz")
                .size(13.)
                .strong()
                .color(p.ink),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 18.;
        ui.spacing_mut().interact_size.y = 28.;
        if !cfg!(mac_app_store) {
            ui.hyperlink_to(RichText::new("Star on GitHub").size(13.), GITHUB_URL);
        }
        #[cfg(target_os = "windows")]
        if ui
            .link(RichText::new("Rate on Microsoft Store").size(13.))
            .clicked()
        {
            open_store_review(ui.ctx());
        }
        #[cfg(target_os = "macos")]
        if let Some(url) = mac_review_url(mac_store_id()) {
            ui.hyperlink_to(RichText::new("Rate on the Mac App Store").size(13.), url);
        }
    });
}

impl MyImageApp {
    pub(super) fn can_open_information(&self) -> bool {
        !self.quitting
            && !self.busy
            && self.pending_capture.is_none()
            && self.selection.is_none()
            && self.scroll_session.is_none()
            && self.recording.is_none()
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
        self.close_capture_launcher(ctx);
        self.finish_edit();
        self.about_open = event == DesktopEvent::About;
        self.updates.open = !self.about_open;
        self.updates.pending_notes = false;
        self.updates.manual_request |= event == DesktopEvent::CheckUpdates;
        self.show(ctx);
    }

    pub(super) fn about_ui(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.about_open {
            return;
        }
        let palette = appearance::palette(ctx);
        let width = (ctx.content_rect().width() - 96.).clamp(220., 420.);
        let body_height = (ctx.content_rect().height() - 144.).clamp(80., 480.);
        let mut close = false;
        let mut show_notes = false;
        let mut check = false;
        let id = egui::Id::new("about-myimage");
        let response = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).anchor(Align2::CENTER_CENTER, Vec2::ZERO))
            .backdrop_color(Color32::from_black_alpha(100))
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .stroke(Stroke::new(1., palette.border))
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
                // Size against the viewport even on the first centered layout pass.
                ui.set_max_height(body_height + 64.);
                ui.spacing_mut().item_spacing = Vec2::new(8., 8.);
                egui::ScrollArea::vertical()
                    .id_salt("about-body")
                    .max_height(body_height)
                    .min_scrolled_height(0.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.add_space((ui.available_width() - 80.) / 2.);
                            ui.add(
                                egui::Image::new(&self.app_icon)
                                    .fit_to_exact_size(Vec2::splat(80.)),
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                                close |= dialogs::close_button(ui);
                            });
                        });
                        ui.vertical_centered(|ui| {
                            ui.add_space(4.);
                            ui.label(
                                RichText::new(crate::branding::NAME)
                                    .size(32.)
                                    .strong()
                                    .color(palette.ink),
                            );
                            ui.label(
                                RichText::new("Capture what you see. Show what matters.")
                                    .size(15.)
                                    .color(palette.muted),
                            );
                            ui.add_space(10.);
                            let notes = crate::updates::notes();
                            Frame::new()
                                .fill(palette.cream)
                                .corner_radius(12)
                                .inner_margin(egui::Margin::symmetric(12, 5))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "Version {} · Build {}",
                                            notes.version, notes.build
                                        ))
                                        .size(12.)
                                        .color(palette.accent),
                                    );
                                });
                            ui.add_space(6.);
                            ui.label(
                                RichText::new("Developed by Orhan Gökçöl")
                                    .size(14.)
                                    .strong()
                                    .color(palette.ink),
                            );
                            ui.add_space(8.);
                        });
                        if ui.available_width() >= 360. {
                            ui.columns(2, |columns| {
                                show_notes =
                                    about_action(&mut columns[0], "What's New", Icon::Info)
                                        .clicked();
                                check = about_action(
                                    &mut columns[1],
                                    crate::updates::CHECK_LABEL,
                                    Icon::Refresh,
                                )
                                .clicked();
                            });
                        } else {
                            show_notes = about_action(ui, "What's New", Icon::Info).clicked();
                            check = about_action(ui, crate::updates::CHECK_LABEL, Icon::Refresh)
                                .clicked();
                        }
                        ui.add_space(8.);
                        ui.separator();
                        ui.add_space(12.);
                        review_links(ui);
                        ui.label(
                            RichText::new("Your images and projects stay on your device.")
                                .size(12.)
                                .color(palette.muted),
                        );
                        ui.add_space(8.);
                    });
                ui.add_space(10.);
                ui.horizontal(|ui| {
                    ui.hyperlink_to("Support", "mailto:orhan.gokcol@hotmail.com");
                    #[cfg(not(mac_app_store))]
                    ui.hyperlink_to(
                        "Privacy",
                        "https://github.com/gokcol/Bediz/blob/main/PRIVACY.md",
                    );
                    #[cfg(mac_app_store)]
                    if ui.link("Privacy").clicked() && !crate::mac_store::open_privacy() {
                        self.error = Some("Could not open the bundled privacy page.".into());
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        close |= dialogs::primary(ui, "Close", Icon::Close).clicked();
                    });
                });
            });
        if close || show_notes || check || response.should_close() {
            self.about_open = false;
        }
        if show_notes || (check && !cfg!(mac_app_store)) {
            self.updates.pending_notes = false;
            self.updates.open = true;
        }
        if check {
            self.start_update_check(ctx, frame);
        }
    }
}

fn about_action(ui: &mut egui::Ui, label: &str, icon: Icon) -> egui::Response {
    let p = appearance::palette(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if response.hovered() || response.has_focus() {
        ui.painter().rect(
            rect,
            8,
            p.cream,
            Stroke::new(1., p.border),
            egui::StrokeKind::Inside,
        );
    }
    let font = FontId::proportional(13.);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, p.ink);
    let left = rect.center().x - (galley.size().x + 28.) * 0.5;
    appearance::icon(
        ui.painter(),
        egui::pos2(left + 9., rect.center().y),
        icon,
        p.ink,
        18.,
    );
    ui.painter().galley(
        egui::pos2(left + 28., rect.center().y - galley.size().y * 0.5),
        galley,
        p.ink,
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(!app.updates.pending_notes && !app.updates.manual_request);

        app.desktop_tx.send(DesktopEvent::WhatsNew).unwrap();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.handle_events(ctx));
        assert!(!app.about_open && app.updates.open);
        assert!(!app.updates.checking() && !app.updates.manual_request);

        app.desktop_tx.send(DesktopEvent::CheckUpdates).unwrap();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.handle_events(ctx));
        assert!(app.updates.open && app.updates.manual_request);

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
