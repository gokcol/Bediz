//! Five-second Calico vignettes, drawn in points on the app's overlay.
use super::{CREAM, GINGER, INK, PINK, Pose, TAU, ellipse, face, paint_cat};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, vec2};

const MINT: Color32 = Color32::from_rgb(47, 203, 178);
const ROSE: Color32 = Color32::from_rgb(248, 88, 119);
const GOLD: Color32 = Color32::from_rgb(255, 193, 60);
const VIOLET: Color32 = Color32::from_rgb(147, 116, 244);

fn ease(t: f32, from: f32, to: f32) -> f32 {
    let u = ((t - from) / (to - from)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn jump(t: f32, from: f32, to: f32) -> f32 {
    let u = ((t - from) / (to - from)).clamp(0., 1.);
    4. * u * (1. - u)
}

fn shadow(p: &Painter, at: Pos2, radius: f32) {
    p.add(Shape::ellipse_filled(
        at,
        vec2(radius, 6.),
        Color32::from_black_alpha(32),
    ));
}

fn sparkle(p: &Painter, at: Pos2, radius: f32, color: Color32) {
    for i in 0..4 {
        let d = Vec2::angled(i as f32 * TAU / 4.) * radius;
        let cross = d.rot90() * 0.24;
        p.add(Shape::convex_polygon(
            vec![at + d, at + cross, at - cross],
            color,
            Stroke::NONE,
        ));
    }
}

fn heart(p: &Painter, at: Pos2, r: f32) {
    for sign in [-1., 1.] {
        p.circle_filled(at + vec2(sign * 0.43, -0.27) * r, 0.56 * r, ROSE);
    }
    p.add(Shape::convex_polygon(
        vec![
            at + vec2(-0.88, 0.06) * r,
            at + vec2(0.88, 0.06) * r,
            at + Vec2::Y * r,
        ],
        ROSE,
        Stroke::NONE,
    ));
}

fn paw(p: &Painter, at: Pos2, wave: bool) {
    ellipse(p, at, vec2(10., 9.), CREAM, Stroke::new(1.8_f32, INK));
    if wave {
        p.circle_filled(at + vec2(0., 2.5), 3.5, PINK);
        for dx in [-4., 0., 4.] {
            p.circle_filled(at + vec2(dx, -3.), 1.6, PINK);
        }
    } else {
        for dx in [-2., 2.] {
            p.line_segment(
                [at + vec2(dx, 3.), at + vec2(dx, 7.)],
                Stroke::new(1_f32, INK),
            );
        }
    }
}

pub(super) fn butterfly(p: &Painter, bounds: Rect, t: f32) {
    let base = bounds.center() + vec2(-30., 41.);
    let leap = jump(t, 0.21, 0.49);
    let cat = base
        + vec2(
            -95. * (1. - ease(t, 0.04, 0.49)) + 61. * ease(t, 0.82, 1.),
            -61. * leap,
        );
    let land = ease(t, 0.34, 0.58) - ease(t, 0.72, 0.94);
    let flight = base
        + vec2(
            64. + 66. * (TAU * t * 1.35).cos(),
            -82. + 32. * (TAU * t * 3.).sin(),
        );
    let bug = flight.lerp(cat + vec2(29., -47.), land);
    let look = (bug - cat - vec2(29., -15.)).normalized() * 1.9;
    let over_target = (0.21..=0.82).contains(&t);
    if over_target {
        shadow(p, Pos2::new(cat.x, base.y + 42.), 42. - 17. * leap);
    }
    let pose = if leap > 0. {
        Pose::Pounce(leap)
    } else if over_target {
        Pose::Perch
    } else {
        Pose::Run
    };
    paint_cat(p, cat, 1., t * 5., pose, look);
    let flap = 0.36 + 0.64 * (TAU * t * 14.).sin().abs();
    for side in [-1., 1.] {
        for (y, size, color) in [(-5., 9., VIOLET), (5., 6., ROSE)] {
            let wing = bug + vec2(side * flap * size, y);
            ellipse(
                p,
                wing,
                vec2(flap * size, size),
                color,
                Stroke::new(1.3_f32, INK),
            );
            p.circle_filled(wing + vec2(0., -1.), 1.6, CREAM);
        }
        p.line_segment(
            [bug, bug + vec2(4. * side, -12.)],
            Stroke::new(1.2_f32, INK),
        );
    }
    p.line_segment(
        [bug - Vec2::Y * 8., bug + Vec2::Y * 8.],
        Stroke::new(4_f32, INK),
    );
    let affection = jump(t, 0.54, 0.81);
    if affection > 0. {
        heart(
            p,
            cat + vec2(75., -22. - 37. * ease(t, 0.54, 0.81)),
            10. * affection,
        );
    }
}

pub(super) fn snapshot(p: &Painter, at: Pos2, t: f32) {
    let lift = ease(t, 0.13, 0.31) - ease(t, 0.44, 0.57);
    let print = ease(t, 0.53, 0.77);
    let flash = jump(t, 0.32, 0.42);
    shadow(p, at + vec2(0., 63.), 55.);
    ellipse(
        p,
        at + vec2(0., 23.),
        vec2(33., 39.),
        CREAM,
        Stroke::new(2_f32, INK),
    );
    face(
        p,
        at + vec2(0., -18. + (t * TAU * 3.).sin() * 2.),
        1.,
        5. * t,
        vec2(print * 2., 1.),
        flash > 0.,
    );
    let camera = at + vec2(-16. * print, 27. - 39. * lift);
    let panel = |center, size, fill| {
        p.rect(
            Rect::from_center_size(center, size),
            5,
            fill,
            Stroke::new(2_f32, INK),
            StrokeKind::Inside,
        );
    };
    panel(camera - vec2(0., 19.), vec2(30., 15.), MINT);
    panel(camera, vec2(75., 48.), MINT);
    p.circle(camera, 17., CREAM, Stroke::new(2_f32, INK));
    p.circle_filled(camera, 12., Color32::from_rgb(45, 61, 93));
    p.circle_filled(camera - vec2(4., 4.), 3.7, Color32::WHITE);
    let lamp = camera + vec2(25., -13.);
    panel(lamp, vec2(16., 12.), CREAM);
    paw(p, camera - vec2(35., 0.), false);
    if print > 0. {
        for (width, color) in [(15., INK), (11_f32, CREAM)] {
            p.line_segment(
                [
                    camera + vec2(32., 4.),
                    camera + vec2(35. + 28. * print, -27. * print),
                ],
                Stroke::new(width, color),
            );
        }
        let photo = camera + vec2(17. + 68. * print, -45. * print);
        panel(photo, vec2(46., 55.), Color32::WHITE);
        p.rect_filled(
            Rect::from_center_size(photo - vec2(0., 5.), Vec2::splat(35.)),
            2,
            Color32::from_rgb(52, 63, 103),
        );
        heart(p, photo - vec2(0., 5.), 11.);
        sparkle(p, photo + vec2(31., -31.), 10. * print, GOLD);
    }
    paw(p, camera + vec2(35. + 28. * print, -27. * print), false);
    if flash > 0. {
        sparkle(p, lamp, 46. * flash, GOLD);
        sparkle(p, lamp, 32. * flash, Color32::WHITE);
    }
}

pub(super) fn box_surprise(p: &Painter, at: Pos2, t: f32) {
    let peek = 0.3 * jump(t, 0.04, 0.25) + ease(t, 0.26, 0.4) + 0.15 * jump(t, 0.36, 0.49)
        - ease(t, 0.81, 0.96);
    let wave = ease(t, 0.44, 0.55) - ease(t, 0.71, 0.81);
    let rim = at + vec2(0., 6.);
    let edge = Stroke::new(2_f32, INK);
    shadow(p, rim + vec2(0., 55.), 68.);
    p.rect(
        Rect::from_center_size(rim, vec2(107., 29.)),
        5,
        Color32::from_rgb(121, 74, 48),
        edge,
        StrokeKind::Inside,
    );
    // The front panel occludes the head as Calico ducks back into the box.
    if peek > 0. {
        let center = rim + vec2(-7. * wave, 37. - 66. * peek);
        let mut opening = p.clip_rect();
        opening.set_bottom(rim.y);
        face(
            &p.with_clip_rect(opening),
            center,
            1.,
            t * 5.,
            Vec2::ZERO,
            wave > 0.8,
        );
    }
    p.rect(
        Rect::from_center_size(rim + vec2(0., 27.), vec2(107., 55.)),
        4,
        Color32::from_rgb(228, 161, 90),
        edge,
        StrokeKind::Inside,
    );
    p.rect_filled(
        Rect::from_center_size(rim + vec2(0., 27.), vec2(16., 51.)),
        0,
        Color32::from_rgb(249, 201, 131),
    );
    p.rect(
        Rect::from_center_size(rim + vec2(0., 7.), vec2(115., 17.)),
        3,
        Color32::from_rgb(248, 186, 109),
        edge,
        StrokeKind::Inside,
    );
    heart(p, rim + vec2(0., 34.), 9.);
    if peek > 0.65 {
        paw(p, rim + vec2(-31., 1.), false);
        let hand = rim + vec2(31. + wave * (t * TAU * 8.).sin() * 8., 1. - 30. * wave);
        for (width, color) in [(14., INK), (10_f32, CREAM)] {
            p.line_segment([rim + vec2(30., 1.), hand], Stroke::new(width, color));
        }
        paw(p, hand, wave > 0.3);
        for side in [-1., 1.] {
            sparkle(
                p,
                rim + vec2(57. * side, -52. + 8. * side),
                wave * 11.,
                if side < 0. { GOLD } else { MINT },
            );
        }
    }
}

pub(super) fn skateboard(p: &Painter, bounds: Rect, t: f32) {
    let leap = jump(t, 0.27, 0.73);
    let distance = (bounds.width() - 180.).clamp(0., 1100.);
    let floor = bounds.center() + vec2(0., 90.);
    let origin = floor + vec2((t - 0.5) * distance, 0.);
    let deck = origin - vec2(0., 12. + 85. * leap);
    shadow(p, origin, 53. - leap * 22.);
    let cone = floor - vec2(0., 2.);
    p.add(Shape::convex_polygon(
        vec![
            cone - vec2(12., 0.),
            cone + vec2(12., 0.),
            cone - vec2(0., 28.),
        ],
        GINGER,
        Stroke::new(1.5_f32, INK),
    ));
    p.line_segment(
        [cone - vec2(6., 11.), cone + vec2(6., -11.)],
        Stroke::new(5_f32, CREAM),
    );
    p.line_segment(
        [cone - vec2(15., 0.), cone + vec2(15., 0.)],
        Stroke::new(3_f32, INK),
    );
    for side in [-1., 1.] {
        let hub = deck + vec2(31. * side, 6.);
        p.circle(hub, 7., GINGER, Stroke::new(2_f32, INK));
        let spoke = Vec2::angled(t * distance / 7.) * 4.;
        p.line_segment([hub - spoke, hub + spoke], Stroke::new(2_f32, INK));
    }
    for i in 0..3 {
        let end = deck - vec2(60., 8. + 9. * i as f32);
        p.line_segment(
            [
                end - vec2(12. + (TAU * t * 9. + i as f32).sin() * 7., 0.),
                end,
            ],
            Stroke::new(2_f32, MINT),
        );
    }
    p.rect(
        Rect::from_center_size(deck, vec2(102., 9.)),
        5,
        MINT,
        Stroke::new(2_f32, INK),
        StrokeKind::Inside,
    );
    paint_cat(
        p,
        deck - vec2(0., 44.),
        1.,
        t * 5.,
        Pose::Perch,
        vec2(1.8, 0.8),
    );
}

pub(super) fn balloons(p: &Painter, bounds: Rect, t: f32) {
    let sway = (TAU * t * 2.).sin();
    let span = (bounds.width() - 180.).clamp(0., 620.);
    let rise = (bounds.height() - 212.).clamp(0., 340.);
    let cat = bounds.center()
        + vec2(
            (t - 0.5) * span + sway * 10.,
            45. + rise * (0.5 - jump(t, 0., 1.)),
        );
    let knot = cat + vec2(-9., -14.);
    let bunch = cat + vec2(-8. - sway * 16., -91.);
    for (x, y, color) in [(-30., 3., VIOLET), (30., 3., MINT), (0., -16., ROSE)] {
        let center = bunch + vec2(x, y + 4. * (TAU * 3. * t + x).cos());
        let tie = center + vec2(0., 25.);
        p.line_segment([knot, tie], Stroke::new(1.4_f32, INK));
        p.circle_filled(tie, 3., color);
        ellipse(p, center, vec2(21., 25.), color, Stroke::new(1.7_f32, INK));
        ellipse(
            p,
            center - vec2(8., 11.),
            vec2(3., 6.),
            Color32::from_white_alpha(190),
            Stroke::NONE,
        );
    }
    paint_cat(p, cat, 1., t * 5., Pose::Float, vec2(-1., -1.6));
    p.circle(knot, 4., ROSE, Stroke::new(1.2_f32, INK));
    for i in 0..6 {
        let phase = (3. * t + i as f32 / 6.).fract();
        let side = if i % 2 == 0 { -1. } else { 1. };
        let at = bunch + vec2((77. + 8. * (TAU * phase).sin()) * side, phase * 115.);
        sparkle(p, at, 7. * jump(phase, 0., 1.), [GOLD, ROSE, MINT][i % 3]);
    }
}
