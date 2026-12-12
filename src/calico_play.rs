//! A short, input-transparent mascot performance. Never enters the document renderer.
use eframe::egui::{self, Color32, Pos2, Stroke, Vec2};
use std::{
    f32::consts::{PI, TAU},
    time::Duration,
};

#[path = "calico_scenes.rs"]
mod scenes;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Act {
    Butterfly,
    Snapshot,
    Box,
    Skateboard,
    Balloons,
    #[default]
    Run,
    Hop,
    Orbit,
    Peek,
    Zoomies,
}

impl Act {
    pub const ALL: [Self; 10] = [
        Self::Butterfly,
        Self::Snapshot,
        Self::Box,
        Self::Skateboard,
        Self::Balloons,
        Self::Run,
        Self::Hop,
        Self::Orbit,
        Self::Peek,
        Self::Zoomies,
    ];
}

#[derive(Default)]
pub struct CalicoPlay {
    started: Option<f64>,
    act: Act,
    remaining: Vec<Act>,
}

impl CalicoPlay {
    pub fn start(&mut self, now: f64) {
        // Shuffle without replacement. Start each round with one of the new scenes.
        let first = self.remaining.is_empty();
        if first {
            self.remaining.extend(Act::ALL);
        }
        let mut choices = self
            .remaining
            .iter()
            .copied()
            .take(if first { 5 } else { Act::ALL.len() })
            .filter(|act| *act != self.act);
        // The last act has already been removed, except when starting a full round.
        let index = now.to_bits().rotate_right(13) as usize % choices.clone().count();
        let act = choices.nth(index).unwrap();
        self.play_act(now, act);
    }

    pub fn play_act(&mut self, now: f64, act: Act) {
        self.remaining.retain(|item| *item != act);
        self.act = act;
        self.started = Some(now);
    }

    #[cfg(test)]
    pub(crate) fn current_act(&self) -> Option<Act> {
        self.started.map(|_| self.act)
    }

    pub fn stop(&mut self) {
        self.started = None;
    }

    pub fn cancel_on_escape(&mut self, ctx: &egui::Context) {
        if self.started.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.stop();
        }
    }

    fn progress(&mut self, now: f64) -> Option<f32> {
        let elapsed = now - self.started?;
        if !(0.0..5.0).contains(&elapsed) {
            self.stop();
            return None;
        }
        Some(elapsed as f32 / 5.)
    }

    pub fn paint(&mut self, ctx: &egui::Context) {
        let Some(t) = self.progress(ctx.input(|i| i.time)) else {
            return;
        };
        let bounds = ctx.content_rect().shrink(12.);
        let mut p = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("calico-play"),
            ))
            .with_clip_rect(bounds);
        let alpha = (t / 0.055).min((1. - t) / 0.08).clamp(0., 1.);
        p.set_opacity(alpha);
        match self.act {
            Act::Butterfly => scenes::butterfly(&p, bounds, t),
            Act::Snapshot => scenes::snapshot(&p, bounds.center(), t),
            Act::Box => scenes::box_surprise(&p, bounds.center(), t),
            Act::Skateboard => scenes::skateboard(&p, bounds, t),
            Act::Balloons => scenes::balloons(&p, bounds, t),
            act => paint_yarn_act(&p, bounds, act, t),
        }
        // Only the five-second performance requests animation frames. No idle timer.
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

fn paint_yarn_act(p: &egui::Painter, bounds: egui::Rect, act: Act, t: f32) {
    let safe = bounds.shrink(60.);
    let phase = t * TAU;
    let (x, y) = match act {
        Act::Run => (t, 0.92 - 0.05 * (t * PI * 12.).sin().abs()),
        Act::Hop => (t, 0.85 - 0.65 * (t * PI * 3.).sin().abs()),
        Act::Orbit => (0.5 + 0.44 * phase.cos(), 0.5 + 0.39 * phase.sin()),
        Act::Peek => {
            let peek = (t * 4.).fract();
            let right = (t * 4.) as usize % 2 == 1;
            (
                if right {
                    1.03 - 0.09 * (peek * PI).sin()
                } else {
                    -0.03 + 0.09 * (peek * PI).sin()
                },
                0.25 + 0.5 * (t * PI).sin().abs(),
            )
        }
        _ => (0.5 + 0.42 * phase.sin(), 0.5 + 0.3 * (phase * 2.).sin()),
    };
    let at = Pos2::new(
        safe.left() + safe.width() * x,
        safe.top() + safe.height() * y,
    );
    let facing = match act {
        Act::Orbit => -phase.sin(),
        Act::Zoomies => phase.cos(),
        Act::Peek => {
            if x > 0.5 {
                -1.
            } else {
                1.
            }
        }
        _ => 1.,
    }
    .signum();
    // A rolling yarn ball and tiny sparkles turn a traversal into a game.
    if act != Act::Peek {
        let ball = at + Vec2::new(facing * 72., 33. + (phase * 5.).sin() * 9.);
        p.circle_filled(ball, 12., crate::appearance::palette(p.ctx()).ginger);
        for i in 0..3 {
            let shift = i as f32 * 4. - 4.;
            p.line_segment(
                [
                    ball + Vec2::new(-7., shift - 3.),
                    ball + Vec2::new(7., shift + 3.),
                ],
                Stroke::new(1.3, crate::appearance::palette(p.ctx()).accent),
            );
        }
        for i in 0..3 {
            let angle = phase * 3. + i as f32 * TAU / 3.;
            let sparkle = ball + Vec2::angled(angle) * 23.;
            let r = 2. + (phase * 8. + i as f32).sin().abs() * 2.;
            p.line_segment(
                [sparkle - Vec2::X * r, sparkle + Vec2::X * r],
                Stroke::new(1.5, crate::appearance::palette(p.ctx()).accent),
            );
            p.line_segment(
                [sparkle - Vec2::Y * r, sparkle + Vec2::Y * r],
                Stroke::new(1.5, crate::appearance::palette(p.ctx()).accent),
            );
        }
    }
    paint_cat(p, at, facing, t * 5., Pose::Run, Vec2::new(1., 1.));
}

const INK: Color32 = Color32::from_rgb(45, 37, 32);
const CREAM: Color32 = Color32::from_rgb(255, 248, 232);
const GINGER: Color32 = Color32::from_rgb(236, 143, 57);
const PINK: Color32 = Color32::from_rgb(235, 139, 147);

fn ellipse(p: &egui::Painter, center: Pos2, radii: Vec2, fill: Color32, stroke: Stroke) {
    p.add(egui::Shape::ellipse_filled(center, radii, fill));
    if !stroke.is_empty() {
        p.add(egui::Shape::ellipse_stroke(center, radii, stroke));
    }
}

enum Pose {
    Run,
    Perch,
    Float,
    Pounce(f32),
}

fn paint_cat(p: &egui::Painter, at: Pos2, facing: f32, seconds: f32, pose: Pose, look: Vec2) {
    let bob = if matches!(pose, Pose::Run) {
        (seconds * 15.).sin() * 3.
    } else {
        0.
    };
    let pt = |x, y| at + Vec2::new(x * facing, y + bob);
    if matches!(pose, Pose::Run) {
        ellipse(
            p,
            at + Vec2::new(0., 42.),
            Vec2::new(43., 7.),
            Color32::from_black_alpha(22),
            Stroke::NONE,
        );
    }
    // Swishing tail and alternating paws are articulated independently of the body.
    let tail: Vec<_> = (0..16)
        .map(|i| {
            let q = i as f32 / 15.;
            pt(
                -24. - 29. * (q * PI * 0.64).sin(),
                12. - q * 44. + (seconds * 5. + q * 2.).sin() * 7. * q,
            )
        })
        .collect();
    p.line(tail.clone(), Stroke::new(12., INK));
    p.line(tail[..13].to_vec(), Stroke::new(8., GINGER));
    p.circle_filled(tail[15], 6., INK);
    for i in 0..4 {
        let step = (seconds * 15. + (i % 2) as f32 * PI).sin();
        let x = -22. + i as f32 * 14.;
        let foot = match pose {
            Pose::Run => pt(x + step * 9., 35. - step.max(0.) * 7.),
            Pose::Perch => pt(x, 35.),
            Pose::Float => pt(x + 5. * (seconds * 4. + i as f32).sin(), 40. + step * 2.),
            Pose::Pounce(lift) if i == 3 => pt(x + 25. * lift, 35. - 23. * lift),
            Pose::Pounce(lift) => pt(x + (i as f32 - 1.) * lift * 6., 35. - lift * 5.),
        };
        p.line_segment([pt(x, 22.), foot], Stroke::new(9., INK));
        ellipse(
            p,
            foot,
            Vec2::new(8., 5.),
            if i == 0 { GINGER } else { CREAM },
            Stroke::new(1.3, INK),
        );
    }
    ellipse(
        p,
        pt(-2., 10.),
        Vec2::new(35., 24.),
        CREAM,
        Stroke::new(2., INK),
    );
    ellipse(p, pt(-19., 3.), Vec2::new(15., 16.), GINGER, Stroke::NONE);
    ellipse(p, pt(5., 5.), Vec2::new(12., 16.), INK, Stroke::NONE);
    face(p, pt(29., -15.), facing, seconds, look, false);
}

fn face(p: &egui::Painter, center: Pos2, facing: f32, seconds: f32, look: Vec2, happy: bool) {
    let pt = |x, y| center + Vec2::new((x - 29.) * facing, y + 15.);
    let triangle = |a: (f32, f32), b: (f32, f32), c: (f32, f32), fill| {
        p.add(egui::Shape::convex_polygon(
            vec![pt(a.0, a.1), pt(b.0, b.1), pt(c.0, c.1)],
            fill,
            Stroke::new(2., INK),
        ));
    };
    triangle((8., -20.), (7., -47.), (27., -29.), GINGER);
    triangle((31., -29.), (50., -44.), (49., -16.), INK);
    triangle((12., -25.), (11., -39.), (22., -29.), PINK);
    triangle((37., -28.), (46., -37.), (45., -24.), PINK);
    ellipse(
        p,
        pt(29., -15.),
        Vec2::new(27., 24.),
        CREAM,
        Stroke::new(2., INK),
    );
    ellipse(p, pt(13., -24.), Vec2::new(11., 13.), GINGER, Stroke::NONE);
    ellipse(p, pt(43., -24.), Vec2::new(11., 13.), INK, Stroke::NONE);
    for x in [19., 39.] {
        if happy || (seconds * 1.5).fract() > 0.92 {
            let lid = vec![
                pt(x - 4., -15.),
                pt(x - 2., -17.),
                pt(x + 2., -17.),
                pt(x + 4., -15.),
            ];
            p.line(lid.clone(), Stroke::new(4., CREAM));
            p.line(lid, Stroke::new(2., INK));
            continue;
        }
        ellipse(
            p,
            pt(x, -16.),
            Vec2::new(5.8, 7.),
            Color32::WHITE,
            Stroke::new(1., INK),
        );
        let pupil = pt(x + look.x, -16. + look.y);
        ellipse(p, pupil, Vec2::new(2.8, 4.5), INK, Stroke::NONE);
        p.circle_filled(pupil + Vec2::new(1., -2.), 1.3, CREAM);
    }
    triangle((25., -6.), (33., -6.), (29., -2.), PINK);
    p.line(
        vec![
            pt(23., 1.),
            pt(26., 3.),
            pt(29., 0.),
            pt(32., 3.),
            pt(35., 1.),
        ],
        Stroke::new(1.3, INK),
    );
    for sign in [-1., 1.] {
        for dy in [-4., 1., 6.] {
            p.line_segment(
                [pt(29. + sign * 13., -2.), pt(29. + sign * 30., dy)],
                Stroke::new(1., INK),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_play_changes_act_and_expires_after_five_seconds() {
        let mut play = CalicoPlay::default();
        for i in 0..20 {
            let old = play.act;
            let now = 100. + i as f64 * 10.;
            play.start(now);
            assert_ne!(play.act, old);
            assert_eq!(play.progress(now), Some(0.));
            assert!(play.progress(now + 4.99).is_some());
            assert!(play.progress(now + 5.).is_none());
            assert!(play.progress(now + 5.01).is_none());
        }
    }

    #[test]
    fn surprises_cover_each_act_once_per_round_even_after_a_direct_pick() {
        let mut play = CalicoPlay::default();
        play.play_act(0., Act::Snapshot);
        assert_eq!(play.current_act(), Some(Act::Snapshot));
        for round in 0..10 {
            let mut seen = Vec::new();
            for i in 0..Act::ALL.len() {
                let old = play.act;
                play.start((round * 10 + i) as f64 * 7.81);
                assert_ne!(old, play.act);
                if i == 0 {
                    assert!(Act::ALL[..5].contains(&play.act));
                }
                assert!(!seen.contains(&play.act));
                seen.push(play.act);
            }
            assert!(Act::ALL.iter().all(|a| seen.contains(a)));
        }
    }

    #[test]
    fn scenes_draw_in_the_overlay_and_escape_only_stops_active_play() {
        let ctx = egui::Context::default();
        let mut play = CalicoPlay::default();
        let draw = |play: &mut CalicoPlay, time, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(512., 320.))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    play.cancel_on_escape(ctx);
                    play.paint(ctx);
                },
            )
        };
        for (index, act) in Act::ALL.into_iter().enumerate() {
            let now = 7. * index as f64;
            play.play_act(now, act);
            for frame in 1..20 {
                let output = draw(&mut play, now + frame as f64 * 0.25, vec![]);
                assert!(!output.shapes.is_empty(), "{act:?}");
                assert!(
                    output
                        .shapes
                        .iter()
                        .all(|item| item.shape.visual_bounding_rect().is_finite())
                );
            }
            assert!(draw(&mut play, now + 5., vec![]).shapes.is_empty());
        }
        let esc = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        play.play_act(71., Act::Box);
        assert!(draw(&mut play, 72., vec![esc.clone()]).shapes.is_empty());
        assert_eq!(play.current_act(), None);
        assert!(!ctx.input(|i| i.key_pressed(egui::Key::Escape)));
        draw(&mut play, 73., vec![esc]);
        assert!(ctx.input(|i| i.key_pressed(egui::Key::Escape)));
    }
}
