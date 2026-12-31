//! One color history shared across pickers. Changing a swatch never changes
//! the receiving tool's opacity or expands its inspector.
use crate::{appearance, tooltip::TooltipExt as _};
use eframe::egui::{self, Color32, Sense, Stroke, StrokeKind, Vec2, color_picker, ecolor::Hsva};

fn history_id() -> egui::Id {
    egui::Id::new("bediz-recent-colors")
}
fn history(ctx: &egui::Context) -> Vec<[u8; 3]> {
    ctx.data(|d| d.get_temp(history_id())).unwrap_or_default()
}

pub(crate) fn remember(ctx: &egui::Context, rgb: [u8; 3]) {
    let mut colors = history(ctx);
    colors.retain(|c| *c != rgb);
    colors.insert(0, rgb);
    colors.truncate(7);
    ctx.data_mut(|d| d.insert_temp(history_id(), colors));
}

pub(crate) fn recents(ui: &mut egui::Ui, color: &mut [u8; 3]) -> bool {
    let colors = history(ui.ctx());
    let mut picked = false;
    if !colors.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            ui.small("Recent");
            for rgb @ [r, g, b] in colors {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(22.), Sense::click());
                let p = appearance::palette(ui.ctx());
                let swatch = rect.shrink(2.);
                ui.painter().rect(
                    swatch,
                    5,
                    Color32::from_rgb(r, g, b),
                    Stroke::new(1_f32, p.border),
                    StrokeKind::Inside,
                );
                if rgb == *color || response.hovered() || response.has_focus() {
                    ui.painter().rect_stroke(
                        swatch.expand(1.),
                        6,
                        Stroke::new(1.4_f32, p.accent),
                        StrokeKind::Outside,
                    );
                }
                let name = format!("#{r:02X}{g:02X}{b:02X}");
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        rgb == *color,
                        &name,
                    )
                });
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .hover_hint(name)
                    .clicked()
                {
                    *color = rgb;
                    picked = true;
                }
            }
        });
    }
    picked
}

// Do not crowd Recents with intermediate shades while scrubbing a channel.
pub(crate) fn track(ui: &egui::Ui, id: egui::Id, color: [u8; 3], changed: bool) {
    if ui.input(|i| i.pointer.primary_down()) {
        if changed {
            ui.data_mut(|d| d.insert_temp(id, color));
        }
    } else {
        let pending = ui.data_mut(|d| d.remove_temp::<[u8; 3]>(id));
        if changed || pending == Some(color) {
            remember(ui.ctx(), color);
        }
    }
}

fn hsva([r, g, b, a]: [u8; 4]) -> Hsva {
    Hsva {
        a: a as f32 / 255.,
        ..Hsva::from_srgb([r, g, b])
    }
}

pub(crate) fn button(ui: &mut egui::Ui, color: &mut [u8; 4]) -> egui::Response {
    let size = ui.spacing().interact_size;
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    let id = response.id.with("custom-picker");
    let open = egui::Popup::is_id_open(ui.ctx(), id);
    let [r, g, b, a] = *color;
    let original = [r, g, b];
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "Custom color")
    });
    let visuals = ui.style().interact_selectable(&response, open);
    color_picker::show_color_at(
        ui.painter(),
        Color32::from_rgba_unmultiplied(r, g, b, a),
        rect.shrink(2.),
    );
    ui.painter()
        .rect_stroke(rect.shrink(1.), 2, visuals.fg_stroke, StrokeKind::Inside);
    let initial = *color;
    let enabled = ui.is_enabled();
    let opacity = ui.opacity();
    egui::Popup::menu(&response)
        .id(id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            appearance::input_scope(ui, enabled, true, |ui| {
                ui.set_opacity(opacity);
                ui.spacing_mut().slider_width = 275.;
                // Keep hue at zero saturation and RGB at zero alpha.
                let key = id.with("hsva");
                let mut hsv = ui
                    .data(|d| d.get_temp::<([u8; 4], Hsva)>(key))
                    .filter(|(last, _)| *last == *color)
                    .map_or_else(|| hsva(*color), |(_, hsv)| hsv);
                if color_picker::color_picker_hsva_2d(ui, &mut hsv, color_picker::Alpha::OnlyBlend)
                {
                    *color = hsv.to_srgba_unmultiplied();
                }
                let mut rgb = [color[0], color[1], color[2]];
                if recents(ui, &mut rgb) {
                    color[..3].copy_from_slice(&rgb);
                    hsv = hsva(*color);
                }
                ui.data_mut(|d| d.insert_temp(key, (*color, hsv)));
            });
        });
    if *color != initial {
        response.mark_changed();
    }
    track(
        ui,
        id.with("pending"),
        [color[0], color[1], color[2]],
        color[..3] != original,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_history_is_shared_unique_and_preserves_low_alpha_colors() {
        let ctx = egui::Context::default();
        for i in 0..9 {
            remember(&ctx, [i, 40, 120]);
        }
        remember(&ctx, [3, 40, 120]);
        let colors = history(&ctx);
        assert_eq!(colors.len(), 7);
        assert_eq!(colors[0], [3, 40, 120]);
        assert_eq!(colors[1], [8, 40, 120]);
        assert!(!colors[1..].contains(&colors[0]));
        for alpha in [0, 1, 41, 255] {
            let rgba = [20, 81, 142, alpha];
            assert_eq!(hsva(rgba).to_srgba_unmultiplied(), rgba);
        }
    }

    #[test]
    fn recents_are_inside_picker_and_keep_destination_opacity() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::appearance::apply(&ctx);
        remember(&ctx, [1, 2, 3]);
        let mut color = [99, 20, 30, 112];
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(680., 710.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        button(ui, &mut color);
                    });
                },
            )
        };
        let center = |out: egui::FullOutput, name: &str| {
            out.platform_output
                .accesskit_update
                .unwrap()
                .nodes
                .into_iter()
                .find_map(|(_, n)| {
                    if n.label() != Some(name) {
                        return None;
                    }
                    let b = n.bounds()?;
                    Some(egui::pos2(
                        ((b.x0 + b.x1) * 0.5) as f32,
                        ((b.y0 + b.y1) * 0.5) as f32,
                    ))
                })
        };
        assert!(center(frame(vec![]), "#010203").is_none());
        for name in ["Custom color", "#010203"] {
            for _ in 0..3 {
                frame(vec![]);
            }
            let pos = center(frame(vec![]), name).unwrap_or_else(|| panic!("Missing {name}"));
            for pressed in [true, false] {
                frame(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        }
        assert_eq!(color, [1, 2, 3, 112]);
    }
}
