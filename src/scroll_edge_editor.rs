//! Visual setup for scroll capture. The outer selection stays untouched.
//! Only Apply copies these temporary pixel margins back to the scroll plan.
use super::*;

const MINT: Color32 = Color32::from_rgb(70, 237, 205);
const INK: Color32 = Color32::from_rgb(13, 40, 54);

pub(super) enum Action {
    Editing,
    Apply(FixedEdges),
    Cancel,
}

#[derive(Clone, Copy)]
struct Gesture {
    anchor: Pos2,
    original: FixedEdges,
    // Same order as RegionDrag::edges.
    sides: [bool; 4],
}

pub(super) struct Editor {
    view: (u32, u32),
    mode: ScrollMode,
    current: FixedEdges,
    drag: Option<Gesture>,
    toolbar: CaptureToolbar,
}

impl Editor {
    pub(super) fn new(view: (u32, u32), mode: ScrollMode, edges: FixedEdges) -> Self {
        let (w, h) = edges.body(view);
        let (min_w, min_h) = mode.minimum_size();
        Self {
            view,
            mode,
            current: if w >= min_w && h >= min_h {
                edges
            } else {
                FixedEdges::default()
            },
            drag: None,
            toolbar: CaptureToolbar::default(),
        }
    }

    fn sides(&self) -> [bool; 4] {
        let x = self.mode != ScrollMode::Vertical;
        let y = self.mode != ScrollMode::Horizontal;
        [x, x, y, y]
    }

    fn handles(&self, body: Rect) -> [Rect; 4] {
        let vertical = Vec2::new(12., body.height().clamp(12., 40.));
        let horizontal = Vec2::new(body.width().clamp(12., 40.), 12.);
        [
            Rect::from_center_size(body.left_center(), vertical),
            Rect::from_center_size(body.right_center(), vertical),
            Rect::from_center_size(body.center_top(), horizontal),
            Rect::from_center_size(body.center_bottom(), horizontal),
        ]
    }

    fn hit(&self, outer: Rect, p: Pos2) -> [bool; 4] {
        let body = scroll_body_bounds(outer, self.view, self.current);
        let lines = RegionDrag::edges(body, p);
        let grips = self.handles(body);
        let active = self.sides();
        std::array::from_fn(|i| active[i] && (lines[i] || grips[i].expand(5.).contains(p)))
    }

    fn adjust(&mut self, outer: Rect, p: Pos2) {
        let Some(Gesture {
            anchor,
            original,
            sides: [l, r, t, b],
        }) = self.drag
        else {
            return;
        };
        let (w, h) = self.view;
        let (min_w, min_h) = self.mode.minimum_size();
        let sx = w as f32 / outer.width();
        let sy = h as f32 / outer.height();
        let d = p - anchor;
        if l || r || t || b {
            // Relative motion keeps a handle from jumping when grabbed off center.
            let margin = |size: u32, delta: f32, max: u32| {
                (size as f32 + delta).round().clamp(0., max as f32) as u32
            };
            let mut e = original;
            if l {
                e.left = margin(e.left, d.x * sx, w - min_w - e.right);
            } else if r {
                e.right = margin(e.right, -d.x * sx, w - min_w - e.left);
            }
            if t {
                e.top = margin(e.top, d.y * sy, h - min_h - e.bottom);
            } else if b {
                e.bottom = margin(e.bottom, -d.y * sy, h - min_h - e.top);
            }
            self.current = e;
        } else {
            // Drawing around the body sets both ends of each scrolling axis.
            // The unused coordinate can stay constant for a single-axis drag.
            let drawn = Rect::from_two_pos(outer.clamp(anchor), outer.clamp(p));
            let mut e = FixedEdges::default();
            if self.mode != ScrollMode::Vertical {
                e.left = ((drawn.left() - outer.left()) * sx).round() as u32;
                e.right = ((outer.right() - drawn.right()) * sx).round() as u32;
            }
            if self.mode != ScrollMode::Horizontal {
                e.top = ((drawn.top() - outer.top()) * sy).round() as u32;
                e.bottom = ((outer.bottom() - drawn.bottom()) * sy).round() as u32;
            }
            let (bw, bh) = e.body(self.view);
            self.current = if bw >= min_w && bh >= min_h {
                e
            } else {
                original
            };
        }
    }

    fn input(&mut self, events: &[egui::Event], outer: Rect, bar: Rect) {
        for event in events {
            match *event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } if !bar.contains(pos) => {
                    let sides = self.hit(outer, pos);
                    if outer.contains(pos) || sides.contains(&true) {
                        self.drag = Some(Gesture {
                            anchor: pos,
                            original: self.current,
                            sides,
                        });
                    }
                }
                egui::Event::PointerMoved(pos) => self.adjust(outer, pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    self.adjust(outer, pos);
                    self.drag = None;
                }
                egui::Event::WindowFocused(false) | egui::Event::PointerGone => self.drag = None,
                _ => {}
            }
        }
    }

    fn paint(&self, ctx: &egui::Context, texture: egui::TextureId, outer: Rect, bar: Rect) {
        let painter = ctx.layer_painter(egui::LayerId::background());
        let screen = ctx.content_rect();
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
        painter.image(texture, screen, uv, Color32::WHITE);
        painter.rect_filled(screen, 0, Color32::from_black_alpha(130));
        painter
            .with_clip_rect(outer)
            .image(texture, screen, uv, Color32::WHITE);
        let body = scroll_body_bounds(outer, self.view, self.current);
        // Four disjoint strips give the corners the same tint as the sides.
        for band in [
            Rect::from_min_max(outer.min, Pos2::new(outer.right(), body.top())),
            Rect::from_min_max(Pos2::new(outer.left(), body.bottom()), outer.max),
            Rect::from_min_max(Pos2::new(outer.left(), body.top()), body.left_bottom()),
            Rect::from_min_max(body.right_top(), Pos2::new(outer.right(), body.bottom())),
        ] {
            if band.is_positive() {
                painter.rect_filled(band, 0, Color32::from_rgba_unmultiplied(5, 91, 111, 98));
            }
        }
        paint_capture_outline(&painter, outer, false);
        for (width, color) in [(3.5, INK), (1.5_f32, MINT)] {
            painter.rect_stroke(body, 0, Stroke::new(width, color), egui::StrokeKind::Middle);
        }
        let pointer = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|p| !bar.contains(*p));
        let active = self
            .drag
            .map(|d| d.sides)
            .or_else(|| pointer.map(|p| self.hit(outer, p)))
            .unwrap_or_default();
        let [l, r, t, b] = active;
        if self.drag.is_some()
            || pointer.is_some_and(|p| outer.contains(p) || active.contains(&true))
        {
            ctx.set_cursor_icon(match (l || r, t || b) {
                (true, true) if (l && t) || (r && b) => egui::CursorIcon::ResizeNwSe,
                (true, true) => egui::CursorIcon::ResizeNeSw,
                (true, false) => egui::CursorIcon::ResizeHorizontal,
                (false, true) => egui::CursorIcon::ResizeVertical,
                _ => egui::CursorIcon::Crosshair,
            });
        }
        for (i, grip) in self.handles(body).into_iter().enumerate() {
            if !self.sides()[i] {
                continue;
            }
            painter.rect_filled(grip, 6, if active[i] { Color32::WHITE } else { MINT });
            painter.rect_stroke(grip, 6, Stroke::new(1.5_f32, INK), egui::StrokeKind::Middle);
            let size = if i < 2 {
                Vec2::new(2., grip.height() * 0.45)
            } else {
                Vec2::new(grip.width() * 0.45, 2.)
            };
            painter.rect_filled(Rect::from_center_size(grip.center(), size), 1, INK);
        }
        if matches!(self.mode, ScrollMode::Grid(_)) {
            for corner in [
                body.left_top(),
                body.left_bottom(),
                body.right_top(),
                body.right_bottom(),
            ] {
                painter.circle_filled(corner, 5., MINT);
                painter.circle_stroke(corner, 5., Stroke::new(1.5_f32, INK));
            }
        }
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        texture: egui::TextureId,
        outer: Rect,
        look: &CaptureLook,
    ) -> Action {
        if !outer.is_positive() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return Action::Cancel;
        }
        let id = egui::Id::new(("scroll-edge-editor", ctx.viewport_id()));
        let events = ctx.input(|i| i.events.clone());
        let moving_bar = self
            .toolbar
            .handle_input(ctx, id, &events, self.drag.is_none());
        let mut cancel = false;
        let mut apply = ctx.input(|i| i.key_pressed(egui::Key::Enter));
        let p = look.palette;
        let bar = self
            .toolbar
            .area(ctx, id, Some(outer), &[outer])
            .show(ctx, |ui| {
                apply_look(ui, look);
                egui::Frame::popup(ui.style())
                    .fill(p.paper)
                    .stroke(Stroke::new(1_f32, p.border))
                    .corner_radius(12)
                    .inner_margin(9)
                    .show(ui, |ui| {
                        ui.set_max_width((ctx.content_rect().width() - 42.).max(220.));
                        ui.horizontal_wrapped(|ui| {
                            self.toolbar.grip(ui, id, p.ink);
                            ui.vertical(|ui| {
                                ui.set_width((ctx.content_rect().width()-90.).clamp(180., 330.));
                                ui.spacing_mut().item_spacing.y = 3.;
                                ui.strong(match self.mode {
                                    ScrollMode::Vertical => "Drag from the first scrolling row to the last",
                                    ScrollMode::Horizontal => "Draw around the scrolling columns",
                                    ScrollMode::Grid(_) => "Draw around the scrolling area",
                                });
                                if self.current == FixedEdges::default() {
                                    ui.small("Or pull an edge inward to mark a fixed strip.");
                                } else {
                                    let FixedEdges {left,right,top,bottom}=self.current;
                                    ui.small(match self.mode {
                                        ScrollMode::Vertical => format!("Fixed     Top {top} px   ·   Bottom {bottom} px"),
                                        ScrollMode::Horizontal=> format!("Fixed     Left {left} px   ·   Right {right} px"),
                                        ScrollMode::Grid(_) => format!("Top {top}   ·   Bottom {bottom}   ·   Left {left}   ·   Right {right} px"),
                                    });
                                }
                            });
                            if capture_icon(ui, "Reset fixed edges", Icon::Refresh, false).clicked()
                            {
                                self.current = FixedEdges::default();
                                self.drag = None;
                            }
                            cancel =
                                capture_icon(ui, "Cancel marking", Icon::Close, false).clicked();
                            apply |=
                                action_button(ui, 90., Icon::Check, "Apply", true, look).clicked();
                        });
                    });
            })
            .response
            .rect;
        self.toolbar.record(ctx, bar);
        let previous = self.current;
        if !moving_bar {
            self.input(&events, outer, bar);
        }
        if self.current != previous {
            ctx.request_repaint();
        }
        self.paint(ctx, texture, outer, bar);
        if cancel {
            Action::Cancel
        } else if apply && self.drag.is_none() {
            Action::Apply(self.current)
        } else {
            Action::Editing
        }
    }
}
