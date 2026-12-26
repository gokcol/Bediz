use super::*;

/// Each display gets a fresh toolbar when the capture overlay opens.
#[derive(Default)]
pub(in crate::app) struct CaptureToolbar {
    pub(super) last: Option<Rect>,
    manual: Option<Pos2>,
    grab: Option<(Pos2, Vec2)>,
}

impl CaptureToolbar {
    // The selection reads raw events too. Reserve the entire gesture, including
    // a press and release delivered together, before the canvas sees it.
    pub(super) fn handle_input(
        &mut self,
        ctx: &egui::Context,
        id: egui::Id,
        events: &[egui::Event],
        enabled: bool,
    ) -> bool {
        let mut consumed = self.grab.is_some();
        if !enabled {
            self.grab = None;
            return consumed;
        }
        for event in events {
            match *event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    if let Some(bar) = self.last
                        && let Some(grip) = ctx.read_response(id.with("grip"))
                        && grip.enabled()
                        && grip.rect.contains(pos)
                        && ctx.layer_id_at(pos) == Some(grip.layer_id)
                    {
                        self.grab = Some((pos, pos - bar.min));
                        consumed = true;
                    }
                }
                egui::Event::PointerMoved(pos)
                | egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    if let Some((start, offset)) = self.grab
                        && start.distance(pos) > 3.
                    {
                        self.manual = Some(pos - offset);
                    }
                    if matches!(event, egui::Event::PointerButton { .. }) {
                        self.grab = None;
                    }
                }
                egui::Event::WindowFocused(false) | egui::Event::PointerGone => self.grab = None,
                _ => {}
            }
        }
        consumed
    }

    pub(super) fn area(
        &self,
        ctx: &egui::Context,
        id: egui::Id,
        active: Option<Rect>,
        regions: &[Rect],
    ) -> egui::Area {
        let screen = ctx.content_rect();
        let size = self.last.map_or(Vec2::new(490., 48.), |bar| bar.size());
        let pos = self.manual.map_or_else(
            || auto_position(screen, size, active, regions),
            |pos| clamp_origin(screen.shrink(8.), size, pos),
        );
        egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
    }

    pub(super) fn record(&mut self, ctx: &egui::Context, bar: Rect) {
        if self.last.is_none_or(|old| old.size() != bar.size()) {
            ctx.request_repaint();
        }
        self.last = Some(bar);
    }

    pub(super) fn grip(&mut self, ui: &mut egui::Ui, id: egui::Id, ink: Color32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(24., 30.), egui::Sense::hover());
        let grip = ui.interact(rect, id.with("grip"), egui::Sense::click_and_drag());
        grip.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Other,
                ui.is_enabled(),
                "Move capture toolbar",
            )
        });
        if grip.double_clicked_by(egui::PointerButton::Primary) {
            self.manual = None;
            ui.ctx().request_repaint();
        }
        let active = grip.hovered() || self.grab.is_some();
        if active {
            ui.painter().rect_filled(rect, 6, ink.gamma_multiply(0.13));
        }
        let color = if active {
            ink
        } else {
            ink.gamma_multiply(0.72)
        };
        for x in [-2.6, 2.6] {
            for y in [-5., 0., 5.] {
                ui.painter()
                    .circle_filled(rect.center() + Vec2::new(x, y), 1.4, color);
            }
        }
        let cursor = if self.grab.is_some() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Grab
        };
        grip.on_hover_and_drag_cursor(cursor)
            .hover_hint("Drag to move · Double-click for automatic placement");
    }
}

fn clamp_origin(available: Rect, size: Vec2, pos: Pos2) -> Pos2 {
    pos.clamp(available.min, (available.max - size).max(available.min))
}

pub(super) fn auto_position(
    screen: Rect,
    size: Vec2,
    active: Option<Rect>,
    regions: &[Rect],
) -> Pos2 {
    let available = screen.shrink(8.);
    let home = clamp_origin(
        available,
        size,
        screen.center_bottom() - Vec2::new(size.x / 2., size.y + 24.),
    );
    if active.is_none() && clear(Rect::from_min_size(home, size), regions, 10.) {
        return home;
    }
    let Some(selected) = active.or_else(|| regions.last().copied()) else {
        return home;
    };
    let offset_x = selected.center().x - size.x / 2.;
    let offset_y = selected.center().y - size.y / 2.;
    let below = Pos2::new(offset_x, selected.bottom() + 12.);
    let candidates = [
        below,
        Pos2::new(offset_x, selected.top() - size.y - 12.),
        Pos2::new(selected.right() + 12., offset_y),
        Pos2::new(selected.left() - size.x - 12., offset_y),
    ];
    for pos in candidates {
        let pos = clamp_origin(available, size, pos);
        if clear(Rect::from_min_size(pos, size), regions, 10.) {
            return pos;
        }
    }
    // A gap between several regions may be offset from every centered position.
    if let Some(rect) = free_rect(available, size, below, regions, 8.)
        .or_else(|| free_rect(screen.shrink(2.), size, below, regions, 8.))
        .or_else(|| free_rect(screen.shrink(2.), size, below, regions, 2.))
    {
        return rect.min;
    }
    // Nearly full screen. Leave the bottom resize handle usable even here.
    clamp_origin(
        available,
        size,
        Pos2::new(offset_x, selected.bottom() - size.y - 16.),
    )
}

fn clear(rect: Rect, obstacles: &[Rect], gap: f32) -> bool {
    obstacles
        .iter()
        .all(|r| !r.expand(gap - 0.5).intersects(rect))
}

/// The closest free placement either keeps the preferred coordinate or
/// touches an obstacle's padded edge on each axis. No pixel-by-pixel search.
pub(super) fn free_rect(
    available: Rect,
    size: Vec2,
    ideal: Pos2,
    obstacles: &[Rect],
    gap: f32,
) -> Option<Rect> {
    if size.x > available.width() || size.y > available.height() {
        return None;
    }
    let origin = clamp_origin(available, size, ideal);
    let preferred = Rect::from_min_size(origin, size);
    if clear(preferred, obstacles, gap) {
        return Some(preferred);
    }
    let xs = std::iter::once(origin.x).chain(
        obstacles
            .iter()
            .flat_map(|r| [r.left() - size.x - gap, r.right() + gap]),
    );
    let ys = std::iter::once(origin.y).chain(
        obstacles
            .iter()
            .flat_map(|r| [r.top() - size.y - gap, r.bottom() + gap]),
    );
    let mut best = None;
    let mut distance = f32::INFINITY;
    for y in ys {
        for x in xs.clone() {
            let rect = Rect::from_min_size(Pos2::new(x, y), size);
            let d = origin.distance_sq(rect.min);
            if d < distance && available.contains_rect(rect) && clear(rect, obstacles, gap) {
                best = Some(rect);
                distance = d;
            }
        }
    }
    best
}
