//! Windows playback controls, independent of the native video surface.
use crate::appearance::{self, Icon};
use eframe::egui::{self, Rect};

pub(super) fn deck(ui: &mut egui::Ui, controls: impl FnOnce(&mut egui::Ui)) -> Rect {
    let canvas = ui.available_rect_before_wrap();
    // Leave room for playback and both editing rows. At larger interface
    // sizes a row may wrap, so allow the deck to scroll within its own bounds.
    let desired = if canvas.width() < 680. { 158. } else { 122. };
    let height = (canvas.height() * 0.5)
        .clamp(84., desired)
        .min(canvas.height().max(0.));
    let mut frame = canvas;
    frame.max.y -= height;
    let bounds = Rect::from_min_max(frame.left_bottom(), canvas.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
        ui.shrink_clip_rect(bounds);
        ui.spacing_mut().item_spacing = egui::vec2(6., 4.);
        ui.spacing_mut().button_padding = egui::vec2(7., 4.);
        ui.spacing_mut().interact_size.y = 28.;
        egui::ScrollArea::vertical()
            .id_salt("video-playback-controls")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.);
                controls(ui);
            });
    });
    frame
}

pub(super) fn primary_actions(
    ui: &mut egui::Ui,
    can_annotate: bool,
) -> (egui::Response, egui::Response) {
    let annotate =
        appearance::action_button(ui, "Annotate This Frame", Icon::Pencil, can_annotate, true);
    let export = appearance::action_button(ui, "Export MP4", Icon::SaveAs, true, true);
    (annotate, export)
}

pub(super) fn seek_bar(ui: &mut egui::Ui, position: &mut f64, duration: f64) -> egui::Response {
    let duration_label = clock(duration);
    let clock_width = ui
        .painter()
        .layout_no_wrap(
            duration_label.clone(),
            egui::TextStyle::Monospace.resolve(ui.style()),
            appearance::palette(ui.ctx()).ink,
        )
        .size()
        .x
        .ceil();
    let reserve = clock_width + ui.spacing().item_spacing.x;
    let show_duration = ui.available_width() >= reserve * 2. + 64.;
    if ui.available_width() >= reserve + 64. {
        ui.monospace(clock(*position));
    }
    let remaining = ui.available_width() - if show_duration { reserve } else { 0. };
    ui.spacing_mut().slider_width = remaining.max(40.);
    let ready = duration.is_finite() && duration > 0.;
    let slider = appearance::playback_slider(ui, position, if ready { duration } else { 1. });
    if show_duration {
        ui.monospace(duration_label);
    }
    slider
}

fn clock(seconds: f64) -> String {
    let ms = if seconds.is_finite() {
        (seconds * 1_000.) as u64
    } else {
        0
    };
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1_000 % 60,
        ms % 1_000
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{GuiFinish, WorkspaceStyle};

    #[test]
    fn windows_video_export_and_playback_track_are_visible_in_compact_and_full_layouts() {
        for style in WorkspaceStyle::ALL {
            for (w, h) in [(480., 180.), (760., 260.), (1120., 530.)] {
                let ctx = egui::Context::default();
                appearance::apply(&ctx);
                appearance::set_workspace(&ctx, style, GuiFinish::default());
                let p = appearance::palette(&ctx);
                let mut position = 25.;
                let mut export = Rect::NOTHING;
                let mut slider = Rect::NOTHING;
                let mut clicked = false;
                let mut render = |events, target: &mut Rect, seek: &mut Rect| {
                    ctx.run(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(w, h),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let available = ui.available_rect_before_wrap();
                                let video = deck(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let _ = appearance::icon_button(ui, "Play", Icon::Play);
                                        let _ = appearance::action_button(
                                            ui,
                                            "Mute",
                                            Icon::Volume,
                                            true,
                                            false,
                                        );
                                        egui::ComboBox::from_id_salt("speed")
                                            .width(56.)
                                            .selected_text("1×")
                                            .show_ui(ui, |_| {});
                                        *seek = seek_bar(ui, &mut position, 100.).rect;
                                    });
                                    ui.separator();
                                    ui.horizontal_wrapped(|ui| {
                                        let (annotate, export) = primary_actions(ui, true);
                                        assert!(annotate.rect.right() < export.rect.left());
                                        *target = export.rect;
                                        clicked |= export.clicked();
                                    });
                                    ui.label("Save Video Project");
                                });
                                assert!(available.contains_rect(*target), "{w}×{h} {target:?}");
                                assert!(available.contains_rect(*seek));
                                assert!(
                                    video.bottom() <= seek.top() && seek.bottom() <= target.top()
                                );
                            });
                        },
                    )
                };
                let output = render(vec![], &mut export, &mut slider);
                for color in [p.muted, p.highlight()] {
                    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                        egui::Shape::Rect(r) if r.rect.height() == 5. && r.fill == color && slider.contains_rect(r.rect))));
                }
                assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                    egui::Shape::Circle(c) if c.radius == 6. && slider.contains(c.center))));
                let pos = export.center();
                for pressed in [true, false] {
                    render(
                        vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                pressed,
                                button: egui::PointerButton::Primary,
                                modifiers: Default::default(),
                            },
                        ],
                        &mut export,
                        &mut slider,
                    );
                }
                assert!(clicked, "Export MP4 unreachable at {w}×{h}");
            }
        }
    }
}
