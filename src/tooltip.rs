//! Bediz hover hints. Keep egui's hover timing, popup placement and enabled
//! state handling, and scope the compact typography to the hint itself.
use crate::appearance;
use eframe::egui::{self, Response, Tooltip, Ui, WidgetText};

pub(crate) trait TooltipExt: Sized {
    fn hover_hint(self, text: impl Into<WidgetText>) -> Self;
    fn disabled_hint(self, text: impl Into<WidgetText>) -> Self;
    fn hover_hint_ui(self, contents: impl FnOnce(&mut Ui)) -> Self;
    fn pointer_hint_ui(self, contents: impl FnOnce(&mut Ui)) -> Self;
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

    fn pointer_hint_ui(self, contents: impl FnOnce(&mut Ui)) -> Self {
        show(Tooltip::for_enabled(&self).at_pointer().gap(12.), contents);
        self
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
        .stroke(egui::Stroke::new(1., p.border))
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
