//! Pinch gestures resize the shared Library and album grid, never the application.
use super::LibraryPanel;
use crate::library::TileSize;
use eframe::egui;
use std::time::Duration;

const SETTLE: Duration = Duration::from_millis(200);

#[derive(Default)]
pub(super) struct Gesture {
    touch_active: bool,
    pending: Option<Resize>,
}

struct Resize {
    width: f32,
    last_change: f64,
}

impl LibraryPanel {
    /// Called in the thumbnail pane before laying out its grid.
    pub(crate) fn zoom_thumbnails(&mut self, ui: &mut egui::Ui) -> TileSize {
        let size = self.preferences.tile_size;
        let (touch, touching, delta, pointer, now, focused) = ui.input(|i| {
            (
                i.multi_touch(),
                i.any_touches(),
                i.zoom_delta(),
                i.pointer.hover_pos().filter(|_| !i.pointer.any_down()),
                i.time,
                i.focused,
            )
        });
        let gesture = &mut self.thumbnail_zoom;
        if touch.is_none() && !gesture.touch_active && delta == 1. {
            return size;
        }
        let center = touch.map(|t| t.center_pos).or(pointer);
        let inside = center.is_some_and(|p| {
            ui.available_rect_before_wrap().contains(p)
                && ui.clip_rect().contains(p)
                && ui.ctx().layer_id_at(p) == Some(ui.layer_id())
        });
        let enabled = focused && ui.is_enabled() && !egui::Popup::is_any_open(ui.ctx());
        // A touchscreen also sends a simulated mouse press for the first finger.
        // Suppress it through the final release, even if only one finger moves.
        let direct = gesture.touch_active || (touch.is_some() && inside && enabled);
        gesture.touch_active = direct && touching && focused;
        if direct {
            self.cancel_marquee();
            let opacity = ui.opacity();
            ui.disable();
            ui.set_opacity(opacity);
        }
        if !enabled || !inside || !delta.is_finite() || delta <= 0. || delta == 1. {
            return size;
        }

        // Keep fractional pixels between ticks so a slow pinch still moves the slider.
        let gesture = &mut self.thumbnail_zoom;
        let width = gesture
            .pending
            .as_ref()
            .filter(|p| p.width.round() as u16 == size.width())
            .map_or(f32::from(size.width()), |p| p.width);
        let width = (width * delta).clamp(f32::from(TileSize::MIN), f32::from(TileSize::MAX));
        gesture.pending = Some(Resize {
            width,
            last_change: now,
        });
        let rounded = width.round() as u16;
        if rounded != size.width() {
            self.preferences.tile_size = TileSize::from_width(rounded);
            ui.ctx().request_repaint();
        }
        self.preferences.tile_size
    }

    /// Native trackpad zoom events have no end marker. Save once after the
    /// gesture settles, even when the user has already switched tabs.
    pub(crate) fn settled_thumbnail_size(&mut self, ctx: &egui::Context) -> Option<TileSize> {
        let gesture = &mut self.thumbnail_zoom;
        let pending = gesture.pending.as_ref()?;
        let remaining = SETTLE.as_secs_f64() - (ctx.input(|i| i.time) - pending.last_change);
        if remaining > 0. {
            ctx.request_repaint_after(Duration::from_secs_f64(remaining));
            return None;
        }
        let pending = gesture.pending.take()?;
        let size = self.preferences.tile_size;
        // Don't commit an unrelated slider drag that started during the delay.
        (size.width() == pending.width.round() as u16).then_some(size)
    }
}
