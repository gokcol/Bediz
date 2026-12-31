//! Shared preview tiles for Settings and the editor toolbar menu.
use crate::{appearance, storage::EditorDock, tooltip::TooltipExt as _};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2};

/// Compact preview tile; the complete name and selected state remain accessible.
pub(crate) fn settings_choice(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    width: f32,
    preview: impl FnOnce(&egui::Painter, Pos2),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 58.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::RadioButton,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    let palette = appearance::palette(ui.ctx());
    let highlighted = selected || response.hovered() || response.has_focus();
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
            if highlighted {
                palette.highlight()
            } else {
                palette.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    preview(ui.painter(), egui::pos2(rect.center().x, rect.top() + 18.));
    ui.painter().text(
        egui::pos2(rect.center().x, rect.bottom() - 15.),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.),
        palette.ink,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn dock_choices(
    ui: &mut egui::Ui,
    active: &mut EditorDock,
    columns: usize,
    activate: impl Fn(&egui::Response) -> bool,
) -> bool {
    let style = appearance::workspace(ui.ctx());
    let p = appearance::palette(ui.ctx());
    let mut clicked = false;
    for row in EditorDock::ALL.chunks(columns) {
        ui.horizontal(|ui| {
            let gaps = (columns - 1) as f32 * ui.spacing().item_spacing.x;
            let width = (ui.available_width() - gaps) / columns as f32;
            for &dock in row {
                let hint = match dock {
                    EditorDock::Magnetic => "Drag More tools to snap the dock to any canvas edge.",
                    EditorDock::Floating => {
                        "Drag More tools to place the dock anywhere on the canvas."
                    }
                    EditorDock::Focus => "Hover or tap the bottom tab to show hidden tools.",
                    EditorDock::Classic => style.description(),
                };
                let response = settings_choice(
                    ui,
                    dock.label(),
                    *active == dock,
                    width,
                    |painter, center| {
                        paint_dock_preview(painter, center, style, dock, p);
                    },
                );
                if activate(&response.hover_hint(hint)) {
                    *active = dock;
                    clicked = true;
                }
            }
        });
    }
    clicked
}

fn paint_dock_preview(
    painter: &egui::Painter,
    center: Pos2,
    style: appearance::WorkspaceStyle,
    dock: EditorDock,
    p: appearance::Palette,
) {
    let frame = Rect::from_center_size(center, Vec2::new(50., 26.));
    painter.rect(
        frame,
        4,
        p.surface,
        Stroke::new(1_f32, p.muted.gamma_multiply(0.55)),
        egui::StrokeKind::Inside,
    );
    let (x, y, w, h) = match dock {
        EditorDock::Magnetic => (-22., -10., 6., 20.),
        EditorDock::Floating => (-15., 0., 30., 8.),
        EditorDock::Focus => (-8., 4., 16., 7.),
        EditorDock::Classic => match style {
            appearance::WorkspaceStyle::Daylight => (-24., -12., 48., 7.),
            appearance::WorkspaceStyle::NightStudio => (-16., 4., 32., 7.),
            appearance::WorkspaceStyle::Linen => (-24., -12., 7., 24.),
        },
    };
    let bar = Rect::from_min_size(center + Vec2::new(x, y), Vec2::new(w, h));
    painter.rect_filled(bar, 3, p.highlight());
    if dock == EditorDock::Focus {
        let tip = bar.center() - Vec2::Y;
        for x in [-2.5, 2.5] {
            painter.line_segment(
                [tip, tip + Vec2::new(x, 2.)],
                Stroke::new(1.3_f32, p.on_highlight()),
            );
        }
    } else {
        let step = if w > h { Vec2::X * 5. } else { Vec2::Y * 4. };
        for i in -2..=2 {
            painter.circle_filled(bar.center() + i as f32 * step, 1.15, p.on_highlight());
        }
    }
}
