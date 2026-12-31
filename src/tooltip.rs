//! Bediz hover hints. Gallery details have their own timing so adjacent
//! thumbnails can share one card. Other hints use egui's normal delay.
use crate::{
    appearance,
    gallery_details::{Card, PreparedCard},
};
use eframe::egui::{self, Response, Tooltip, Ui, WidgetText};
use std::sync::Arc;

pub(crate) trait TooltipExt: Sized {
    fn hover_hint(self, text: impl Into<WidgetText>) -> Self;
    fn disabled_hint(self, text: impl Into<WidgetText>) -> Self;
    fn hover_hint_ui(self, contents: impl FnOnce(&mut Ui)) -> Self;
    fn gallery_hint(self, contents: impl FnOnce() -> Card) -> Self;
}

impl TooltipExt for Response {
    fn hover_hint(self, text: impl Into<WidgetText>) -> Self {
        self.hover_hint_ui(|ui| {
            ui.label(text);
        })
    }

    fn disabled_hint(self, text: impl Into<WidgetText>) -> Self {
        show(Tooltip::for_disabled(&self), |ui| {
            ui.label(text);
        });
        self
    }

    fn hover_hint_ui(self, contents: impl FnOnce(&mut Ui)) -> Self {
        show(Tooltip::for_enabled(&self), contents);
        self
    }

    fn gallery_hint(self, contents: impl FnOnce() -> Card) -> Self {
        if self.hovered() && self.enabled() {
            show_gallery(&self, contents);
        }
        self
    }
}

// Keep one read-only card per gallery layer. Its paint never participates in
// hit testing, even when it covers the next thumbnail.
#[derive(Clone)]
struct GalleryHover {
    item: egui::Id,
    pass: u64,
    show_at: f64,
    shown_at: Option<f64>,
    anchor: egui::Pos2,
    rect: egui::Rect,
    card: Option<Arc<PreparedCard>>,
    grid: Option<(egui::Id, egui::Pos2)>,
    gap_until: Option<f64>,
}

fn gallery_id(ctx: &egui::Context, layer: egui::LayerId) -> egui::Id {
    egui::Id::new(("gallery-details", ctx.viewport_id(), layer))
}

fn hover_input(ctx: &egui::Context) -> Option<(f64, egui::Pos2, bool)> {
    if egui::Popup::is_any_open(ctx) {
        return None;
    }
    ctx.input(|i| {
        if !i.focused
            || i.pointer.any_down()
            || i.any_touches()
            || i.key_down(egui::Key::Space)
            || i.pointer.time_since_last_click() < i.pointer.time_since_last_movement() + 0.1
        {
            return None;
        }
        Some((
            i.time,
            i.pointer.hover_pos()?,
            i.zoom_delta() != 1. || i.time_since_last_scroll() == 0.,
        ))
    })
}

fn show_gallery(response: &Response, contents: impl FnOnce() -> Card) {
    const DWELL: f64 = 0.12;
    let ctx = &response.ctx;
    let id = gallery_id(ctx, response.layer_id);
    let Some((now, pointer, scrolling)) = hover_input(ctx) else {
        ctx.data_mut(|data| data.remove::<GalleryHover>(id));
        return;
    };
    let pass = ctx.cumulative_pass_nr();
    let mut hover = ctx
        .data(|data| data.get_temp::<GalleryHover>(id))
        .unwrap_or(GalleryHover {
            item: response.id,
            pass,
            show_at: now + DWELL,
            shown_at: None,
            anchor: pointer,
            rect: response.rect,
            card: None,
            grid: None,
            gap_until: None,
        });
    let continuous = pass <= hover.pass + 1;
    if scrolling {
        hover.show_at = now + DWELL;
    } else if !continuous || hover.item != response.id {
        // An idle window can go seconds between two consecutive passes.
        let comparing = hover
            .shown_at
            .is_some_and(|last| continuous || now - last < 0.2);
        hover.show_at = if comparing { now } else { now + DWELL };
    }
    if hover.shown_at.is_none()
        || !continuous
        || hover.item != response.id
        || hover.rect != response.rect
    {
        hover.anchor = pointer;
    }
    hover.item = response.id;
    hover.pass = pass;
    hover.rect = response.rect;
    hover.gap_until = None;
    hover.shown_at = (now >= hover.show_at).then_some(now);
    if now < hover.show_at {
        ctx.request_repaint_after_secs((hover.show_at - now) as f32);
    } else {
        let card = PreparedCard::prepare(ctx, id, contents(), hover.card.as_ref());
        card.paint(ctx, id, hover.anchor);
        hover.card = Some(card);
    }
    ctx.data_mut(|data| data.insert_temp(id, hover));
}

/// Called after a grid has offered all visible tiles. Bridge only a short
/// passage across its gutters, never a tab change, scroll or child action.
pub(crate) fn finish_gallery(ui: &Ui) {
    let ctx = ui.ctx();
    let id = gallery_id(ctx, ui.layer_id());
    let pass = ctx.cumulative_pass_nr();
    let Some(mut hover) = ctx.data(|data| data.get_temp::<GalleryHover>(id)) else {
        return;
    };
    let grid = (ui.id(), ui.max_rect().min);
    if hover.pass == pass {
        if hover.grid != Some(grid) {
            hover.grid = Some(grid);
            ctx.data_mut(|data| data.insert_temp(id, hover));
        }
        return;
    }
    if hover.pass + 1 != pass
        || hover.grid != Some(grid)
        || hover.shown_at.is_none()
        || !ui.is_enabled()
    {
        return;
    }
    let Some((now, pos, false)) = hover_input(ctx) else {
        return;
    };
    if hover.rect.contains(pos)
        || !ui.rect_contains_pointer(hover.rect.expand2(ui.spacing().item_spacing))
    {
        return;
    }
    let until = *hover.gap_until.get_or_insert(now + 0.08);
    if now < until
        && let Some(card) = &hover.card
        && card.still_valid(ctx)
    {
        card.paint(ctx, id, hover.anchor);
        hover.pass = pass;
        ctx.request_repaint_after_secs((until - now) as f32);
        ctx.data_mut(|data| data.insert_temp(id, hover));
    }
}

fn show(mut tip: Tooltip<'_>, contents: impl FnOnce(&mut Ui)) {
    if !tip.popup.is_open() {
        return;
    }
    let ctx = tip.popup.ctx();
    let p = appearance::palette(ctx);
    let width = (ctx.content_rect().width() - 24.).clamp(1., 320.);
    let frame = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(7, 4))
        .corner_radius(6)
        .fill(p.surface)
        .stroke(egui::Stroke::new(1_f32, p.border))
        .shadow(egui::Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: egui::Color32::from_black_alpha(if p.is_dark() { 72 } else { 30 }),
        });
    tip.popup = tip.popup.frame(frame);
    tip.width(width + frame.total_margin().sum().x).show(|ui| {
        // A fixed wrap limit prevents long paths and changing labels from
        // oscillating between widths as the popup is measured.
        ui.set_max_width(width);
        let style = ui.style_mut();
        style.override_font_id = Some(egui::FontId::proportional(12.));
        style.wrap_mode = Some(egui::TextWrapMode::Wrap);
        style.spacing.item_spacing.y = 3.;
        style.visuals.override_text_color = Some(p.ink);
        style.visuals.weak_text_color = Some(p.muted.lerp_to_gamma(p.ink, 0.24));
        contents(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{GuiFinish, WorkspaceStyle};
    use crate::storage::UiTextSize;

    fn gallery_frame(ctx: &egui::Context, time: f64, events: Vec<egui::Event>) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                time: Some(time),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::splat(14.);
                    for (index, name) in ["First", "Second"].into_iter().enumerate() {
                        let rect = egui::Rect::from_min_size(
                            egui::pos2(10., 10. + 70. * index as f32),
                            egui::vec2(220., 56.),
                        );
                        ui.interact(rect, ui.id().with(name), egui::Sense::click())
                            .gallery_hint(|| Card::new(crate::library::EntryKind::Image, name));
                    }
                    finish_gallery(ui);
                });
            },
        )
    }

    fn details(output: &egui::FullOutput) -> Vec<&str> {
        output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn gallery_hover_waits_on_the_item_even_when_the_pointer_drifts() {
        let ctx = egui::Context::default();
        gallery_frame(&ctx, 0., vec![]);
        let drift = |time, x| {
            gallery_frame(
                &ctx,
                time,
                vec![egui::Event::PointerMoved(egui::pos2(x, 50.))],
            )
        };
        assert!(details(&drift(0.1, 44.)).is_empty());
        assert!(details(&drift(0.19, 46.)).is_empty());
        let waiting = drift(0.22, 47.);
        assert!(
            waiting.viewport_output[&egui::ViewportId::ROOT]
                .repaint_delay
                .as_secs_f64()
                <= 0.1
        );
        assert_eq!(details(&drift(0.27, 49.)), ["First"]);
        assert_eq!(details(&drift(0.32, 50.)), ["First"]);
        // Cross directly into the previous tooltip's footprint and stop moving.
        let next = gallery_frame(
            &ctx,
            1.,
            vec![egui::Event::PointerMoved(egui::pos2(85., 86.))],
        );
        assert_eq!(details(&next), ["Second"]);
        assert_eq!(details(&gallery_frame(&ctx, 1.08, vec![])), ["Second"]);
        assert!(details(&drift(1.1, 270.)).is_empty());
        assert!(details(&drift(1.5, 45.)).is_empty());
    }

    #[test]
    fn gallery_hover_is_steady_through_gutters_but_expires_outside_items() {
        let ctx = egui::Context::default();
        let frame = |time, x, y| {
            gallery_frame(
                &ctx,
                time,
                vec![egui::Event::PointerMoved(egui::pos2(x, y))],
            )
        };
        let title = |out: &egui::FullOutput| {
            out.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => Some((t.galley.job.text.clone(), t.pos)),
                _ => None,
            })
        };
        gallery_frame(&ctx, 0., vec![]);
        frame(0.1, 44., 50.);
        let first = title(&frame(0.23, 44., 50.)).unwrap();
        assert_eq!(first.0, "First");
        // Small movements and the first gap after idle must not blank the card.
        for (time, y) in [(0.27, 58.), (2., 73.), (2.03, 73.)] {
            assert_eq!(title(&frame(time, 53., y)).as_ref(), Some(&first));
        }
        assert_eq!(details(&frame(2.04, 53., 96.)), ["Second"]);
        assert_eq!(details(&frame(2.06, 53., 73.)), ["Second"]);
        assert!(details(&gallery_frame(&ctx, 2.15, vec![])).is_empty());
        assert!(details(&frame(3., 53., 50.)).is_empty());
    }

    #[test]
    fn gallery_hover_does_not_follow_a_flyby_or_cover_gestures_and_menus() {
        let ctx = egui::Context::default();
        let pos = egui::pos2(50., 80.);
        let frame = |time, events| gallery_frame(&ctx, time, events);
        frame(0., vec![]);
        frame(0.1, vec![egui::Event::PointerMoved(egui::pos2(50., 30.))]);
        frame(0.2, vec![egui::Event::PointerMoved(pos)]);
        assert!(details(&frame(0.3, vec![])).is_empty());
        assert_eq!(details(&frame(0.4, vec![])), ["Second"]);

        let scroll = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., 1.),
            modifiers: egui::Modifiers::NONE,
        };
        assert!(details(&frame(0.5, vec![scroll])).is_empty());
        assert!(details(&frame(0.6, vec![])).is_empty());
        assert_eq!(details(&frame(0.7, vec![])), ["Second"]);
        assert!(details(&frame(0.8, vec![egui::Event::Zoom(1.1)])).is_empty());
        assert_eq!(details(&frame(1., vec![])), ["Second"]);
        egui::Popup::open_id(&ctx, egui::Id::new("menu"));
        assert!(details(&frame(1.1, vec![])).is_empty());
        egui::Popup::close_all(&ctx);
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(details(&frame(1.2, vec![click(true)])).is_empty());
        assert!(details(&frame(1.3, vec![click(false)])).is_empty());
        assert!(details(&frame(2., vec![])).is_empty());
        frame(2.1, vec![egui::Event::PointerMoved(egui::pos2(51., 82.))]);
        assert_eq!(details(&frame(2.3, vec![])), ["Second"]);
    }

    #[test]
    fn hints_are_compact_at_each_ui_scale_and_leave_regular_text_unchanged() {
        for (workspace, finish) in [
            (WorkspaceStyle::Daylight, GuiFinish::CobaltSatin),
            (WorkspaceStyle::Daylight, GuiFinish::GraphiteNight),
            (WorkspaceStyle::NightStudio, GuiFinish::JadeGraphite),
            (WorkspaceStyle::Linen, GuiFinish::AmberEnamel),
        ] {
            for size in UiTextSize::ALL {
                let ctx = egui::Context::default();
                appearance::apply(&ctx);
                appearance::set_workspace(&ctx, workspace, finish);
                ctx.set_zoom_factor(size.factor());
                let enabled = matches!(size, UiTextSize::Normal | UiTextSize::Large);
                let frame = |time, events| {
                    ctx.run(
                        egui::RawInput {
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                ui.add_enabled(enabled, egui::Button::new("Control"))
                                    .hover_hint("Duplicate")
                                    .disabled_hint("Locked");
                                ui.label("Regular text");
                            });
                        },
                    )
                };
                frame(0., vec![]);
                frame(0.1, vec![egui::Event::PointerMoved(egui::pos2(24., 20.))]);
                frame(1., vec![]);
                let output = frame(1.3, vec![]);
                let font_size = |label: &str| {
                    output.shapes.iter().find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.job.text == label => {
                            Some(t.galley.job.sections[0].format.font_id.size)
                        }
                        _ => None,
                    })
                };
                assert_eq!(font_size("Regular text"), Some(14.));
                assert_eq!(font_size("Duplicate"), enabled.then_some(12.));
                assert_eq!(font_size("Locked"), (!enabled).then_some(12.));
                // A shadowed frame is emitted as a pair of shapes.
                let frame = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Vec(pair) => match pair.as_slice() {
                            [_, egui::Shape::Rect(r)]
                                if r.corner_radius == egui::CornerRadius::same(6) =>
                            {
                                Some(r)
                            }
                            _ => None,
                        },
                        _ => None,
                    })
                    .expect("missing tooltip frame and shadow");
                assert_eq!(frame.fill, appearance::palette(&ctx).surface);
                assert!(
                    frame.rect.width() < 110. && frame.rect.height() < 32.,
                    "{workspace:?} {size:?} {:?}",
                    frame.rect
                );
            }
        }
    }
}
