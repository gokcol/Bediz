use super::*;
use crate::scroll_capture::{PanSample, ScrollSpeed, transpose};
use image::Rgba;
use std::cell::Cell;
use std::sync::atomic::AtomicBool;

const VIEW: (u32, u32) = (200, 160);
const EDGES: FixedEdges = FixedEdges {
    left: 28,
    right: 12,
    top: 17,
    bottom: 15,
};

fn sheet(size: (u32, u32), edges: FixedEdges, offset: (i32, u32)) -> RgbaImage {
    // An independent reference sheet. Edge strips move along just one
    // axis, their intersections never move. Real rows repeat at 16 pixels.
    let index = |p: u32, n: u32, before: u32, after: u32, delta: i32| {
        if p < before {
            p
        } else if p >= n - after {
            30000 + p - (n - after)
        } else {
            (p as i32 + delta + 1000) as u32
        }
    };
    RgbaImage::from_fn(size.0, size.1, |x, y| {
        let x = index(x, size.0, edges.left, edges.right, offset.0);
        let y = index(y, size.1, edges.top, edges.bottom, offset.1 as i32);
        let value = (x / 32 * 5197 + y / 16 * 4739).wrapping_mul(1_838_423);
        let ink = if x % 32 == 0 || y % 16 == 0 {
            184
        } else if (4..=24).contains(&(x % 32))
            && (4..=11).contains(&(y % 16))
            && value.rotate_left(y % 16) & (1 << (x % 32)) != 0
        {
            36
        } else {
            255
        };
        Rgba([ink, ink, ink, 255])
    })
}

fn run_grid(config: GridConfig, auto: bool) {
    let first = sheet(VIEW, config.edges, (0, 0));
    let mut stitch = Stitcher::grid(first, config);
    let mut turns = vec![];
    let mut i = 0;
    let mut end = None;
    let mut width = None;
    while let Some(direction) = stitch.grid_progress().unwrap().direction {
        assert!(i < 90);
        if turns.last() != Some(&direction) {
            turns.push(direction);
        }
        let p = stitch.grid_progress().unwrap();
        let (x, y) = p.origin;
        if p.setting_width() && x >= 305 {
            stitch.mark_grid_edge();
            width = Some(VIEW.0 + x as u32);
            continue;
        }
        if end.is_none() && y > 111 && direction.horizontal() {
            stitch.mark_grid_edge();
            end = Some(VIEW.1 + y);
            continue;
        }
        if end.is_some() {
            assert!(direction.horizontal(), "scrolled down past Finish");
        }
        let next = match direction {
            Right => (x + if i % 2 == 0 { 43 } else { 53 }, y),
            Left => (x - 61, y),
            Down => (x, y + if i % 2 == 0 { 24 } else { 46 }),
            _ => unreachable!(),
        };
        let frame = sheet(VIEW, config.edges, next);
        if auto {
            let before = sheet(VIEW, config.edges, (x, y));
            let sent = Cell::new(false);
            stitch.speed = if i % 2 == 0 {
                ScrollSpeed::Precise
            } else {
                ScrollSpeed::Balanced
            };
            assert!(
                stitch
                    .auto_step(
                        direction,
                        &AtomicBool::new(false),
                        || Ok((
                            if sent.get() {
                                frame.clone()
                            } else {
                                before.clone()
                            },
                            PanSample::default()
                        )),
                        |retry| {
                            assert!(!retry && !sent.replace(true));
                            Ok(true)
                        },
                        |_| {}
                    )
                    .unwrap()
            );
        } else {
            assert!(
                stitch.observe_window(frame.clone()).unwrap(),
                "step {i} {direction:?} {next:?}"
            );
            assert!(!stitch.observe_window(frame).unwrap());
        }
        assert_eq!(stitch.grid_progress().unwrap().origin, next);
        i += 1;
    }
    assert!(turns.starts_with(&[Right, Down, Left, Down, Right]));
    let size = (width.unwrap(), end.unwrap());
    assert_eq!(stitch.image.dimensions(), size);
    let expected = sheet(size, config.edges, (0, 0));
    let mismatch = stitch
        .image
        .enumerate_pixels()
        .find(|(x, y, c)| *c != expected.get_pixel(*x, *y));
    assert!(mismatch.is_none(), "first incorrect pixel {mismatch:?}");
}

#[test]
fn final_pass_verifies_each_edge_after_pixel_drift_without_hiding_real_gaps() {
    let view = |x, y| sheet(VIEW, EDGES, (x, y));
    for dir in [Left, Right] {
        let mut stitch = Stitcher::grid(view(0, 0), GridConfig { edges: EDGES });
        assert!(stitch.grid_step(&view(74, 0)).unwrap());
        stitch.mark_grid_edge();
        assert!(stitch.grid_step(&view(74, 36)).unwrap());
        let (x, y) = if dir == Left {
            (0, 36)
        } else {
            assert!(stitch.grid_step(&view(0, 36)).unwrap());
            assert!(stitch.grid_step(&view(0, 72)).unwrap());
            (74, 72)
        };
        stitch.mark_grid_edge();
        let mut short = stitch.clone();
        // Actually stopping two pixels short must never finish or leave
        // uncovered pixels in an exported image.
        assert!(short.grid_step(&view(x - dir.sign() * 2, y)).unwrap());
        assert_eq!(short.grid_progress().unwrap().direction, Some(dir));
        assert_eq!(short.finish(false).unwrap().height(), VIEW.1 + y - 36);
        // Simulate a tiny overestimate in the accumulated travel. The frame
        // is exactly aligned with the previous completed strip at the edge.
        stitch.grid.as_mut().unwrap().progress.origin.0 -= dir.sign() * 2;
        assert!(stitch.grid_step(&view(x, y)).unwrap());
        assert_eq!(stitch.grid_progress().unwrap().direction, None);
        assert!(stitch.finish(false).unwrap() == sheet((VIEW.0 + 74, VIEW.1 + y), EDGES, (0, 0)));
    }
}

#[test]
fn excel_scrollbars_crossing_guides_are_sampled_after_the_fade() {
    let size = (500, 360);
    let edges = FixedEdges {
        left: 92,
        top: 108,
        right: 20,
        bottom: 46,
    };
    let config = GridConfig { edges };
    let render = |x, y| sheet(size, edges, (x, y));
    let mut stitch = Stitcher::grid(render(0, 0), config);
    for (x, y) in [(80, 0), (80, 60), (0, 60)] {
        let clean = render(x, y);
        let mut overlay = clean.clone();
        for (a, b, pixel) in overlay.enumerate_pixels_mut() {
            if ((25..238).contains(&a) && (309..323).contains(&b))
                || ((476..490).contains(&a) && (64..215).contains(&b))
            {
                *pixel = Rgba([158, 160, 161, 255]);
            }
        }
        assert!(!config.has_thumb(&clean));
        let mut n = 0;
        let next = config
            .clear_view(
                overlay.clone(),
                true,
                || {
                    n += 1;
                    Ok(if n < 3 {
                        overlay.clone()
                    } else {
                        clean.clone()
                    })
                },
                |_| {},
                || false,
            )
            .unwrap();
        assert_eq!(n, 4);
        let next = next.unwrap();
        assert!(next == clean);
        assert!(stitch.observe_window(next).unwrap());
        if x == 80 {
            stitch.mark_grid_edge();
        }
        assert!(
            config
                .clear_view(overlay.clone(), false, || panic!(), |_| panic!(), || true)
                .unwrap()
                .unwrap()
                == overlay
        );
    }
    assert!(stitch.finish(false).unwrap() == sheet((580, 420), edges, (0, 0)));
}

#[test]
fn manual_panorama_waits_for_excel_to_finish_moving_and_fading() {
    let config = GridConfig { edges: EDGES };
    let render = |y| sheet(VIEW, EDGES, (0, y));
    let overlay = |y, gray| {
        let mut frame = render(y);
        for row in 126..140 {
            for x in 8..180 {
                frame.put_pixel(x, row, Rgba([gray, gray, gray, 255]));
            }
        }
        frame
    };
    for first in [render(11), overlay(11, 161)] {
        let mut stitch = Stitcher::grid(render(0), config);
        stitch.mark_grid_edge();
        let mut samples = [
            overlay(30, 162),
            overlay(38, 215),
            overlay(38, 229),
            render(38),
            render(38),
        ]
        .into_iter();
        let frame = config
            .clear_view(
                first,
                true,
                || Ok(samples.next().unwrap()),
                |_| {},
                || false,
            )
            .unwrap()
            .unwrap();
        assert_eq!(samples.len(), 0);
        assert!(stitch.observe_window(frame).unwrap());
        assert!(stitch.image == sheet((VIEW.0, VIEW.1 + 38), EDGES, (0, 0)));
    }
}

#[test]
fn panorama_restarts_the_fade_timer_on_new_input_and_defers_continuous_motion() {
    let config = GridConfig { edges: EDGES };
    let overlay = |y| {
        let mut frame = sheet(VIEW, EDGES, (0, y));
        for row in 126..140 {
            for x in 8..180 {
                frame.put_pixel(x, row, Rgba([162, 162, 162, 255]));
            }
        }
        frame
    };
    let clean = sheet(VIEW, EDGES, (0, 76));
    let mut polls = 0;
    let result = config
        .clear_view(
            overlay(38),
            true,
            || {
                polls += 1;
                Ok(match polls {
                    1..=10 => overlay(38),
                    11..=19 => overlay(76),
                    _ => clean.clone(),
                })
            },
            |_| {},
            || false,
        )
        .unwrap();
    assert_eq!(polls, 21);
    assert!(result.unwrap() == clean);
    let mut y = 0;
    assert!(
        config
            .clear_view(
                overlay(0),
                true,
                || {
                    y += 5;
                    Ok(overlay(y))
                },
                |_| {},
                || false
            )
            .unwrap()
            .is_none()
    );
    let bar = overlay(0);
    assert!(
        config
            .clear_view(bar.clone(), true, || Ok(bar.clone()), |_| {}, || false)
            .unwrap()
            .unwrap()
            == bar
    );
}

#[test]
fn excel_overlay_scrollbars_fade_before_the_next_automatic_step() {
    let size = (500, 360);
    let edges = FixedEdges {
        left: 92,
        top: 108,
        right: 20,
        bottom: 46,
    };
    let first = sheet(size, edges, (0, 0));
    let next = sheet(size, edges, (80, 0));
    let mut bars = first.clone();
    for (x, y, pixel) in bars.enumerate_pixels_mut() {
        if ((25..238).contains(&x) && (316..324).contains(&y))
            || ((487..495).contains(&x) && (64..215).contains(&y))
        {
            *pixel = Rgba([146, 146, 146, 255]);
        }
    }
    assert!(panorama::scrollbar_change(&bars, &first));
    assert!(!panorama::scrollbar_change(&bars, &next));
    let mut changed = first.clone();
    changed.put_pixel(200, 150, Rgba([128, 12, 15, 255]));
    assert!(!panorama::scrollbar_change(&bars, &changed));
    for grid in [true, false] {
        let side_edges = FixedEdges {
            top: 0,
            bottom: 0,
            ..edges
        };
        let view = |frame: &RgbaImage| {
            if grid {
                frame.clone()
            } else {
                side_edges.crop(frame.clone())
            }
        };
        let mut stitch = if grid {
            Stitcher::grid(bars.clone(), GridConfig { edges })
        } else {
            let (body, bands) = side_edges.split(bars.clone());
            let mut stitch = Stitcher::panorama(body, false);
            stitch.bands = bands;
            assert!(
                stitch
                    .verify_pan_anchor(&view(&first), PanSample::default())
                    .is_ok()
            );
            assert!(
                stitch
                    .verify_pan_anchor(
                        &view(&first),
                        PanSample {
                            vertical_scrollbar: Some(0.3),
                            ..Default::default()
                        }
                    )
                    .is_err()
            );
            stitch
        };
        if grid {
            assert!(!stitch.observe_window(first.clone()).unwrap());
            assert!(!stitch.needs_overlap());
        }
        let sent = Cell::new(false);
        let moved = stitch
            .auto_step(
                Right,
                &AtomicBool::new(false),
                || {
                    Ok((
                        view(if sent.get() { &next } else { &first }),
                        PanSample::default(),
                    ))
                },
                |_| {
                    assert!(!sent.replace(true));
                    Ok(true)
                },
                |_| {},
            )
            .unwrap();
        assert!(moved && sent.get());
        assert_eq!(stitch.sections, 2);
    }
}

#[test]
fn fixed_toolbars_appear_once_while_column_headings_continue_across_the_grid() {
    let edges = FixedEdges {
        top: 60,
        bottom: 34,
        left: 35,
        right: 15,
    };
    let config = GridConfig { edges };
    let view = (300, 220);
    let size = (550, 346);
    let render = |(w, h), offset| {
        let mut pixels = sheet((w, h), edges, offset);
        for (x, y, p) in pixels.enumerate_pixels_mut() {
            if y < 30 || y >= h - 28 {
                let ink = (35..61).contains(&x) || (w - 50..w - 15).contains(&x);
                *p = Rgba(if ink {
                    [30, 50, 90, 255]
                } else {
                    [250, 250, 250, 255]
                });
            }
        }
        pixels
    };
    let mut stitch = Stitcher::grid(render(view, (0, 0)), config);
    for _ in 0..60 {
        let p = stitch.grid_progress().unwrap();
        let (x, y) = p.origin;
        if p.setting_width() && x == 250 || p.direction == Some(Down) && y == 126 {
            stitch.mark_grid_edge();
            continue;
        }
        let next = match p.direction {
            Some(Right) => (x + 50, y),
            Some(Left) => (x - 50, y),
            Some(Down) => (x, y + 42),
            None => break,
            _ => unreachable!(),
        };
        assert!(stitch.grid_step(&render(view, next)).unwrap());
    }
    assert_eq!(stitch.grid_progress().unwrap().direction, None);
    let expected = render(size, (0, 0));
    assert!(stitch.image == expected);

    // Horizontal includes the same toolbars, but only the side guides.
    // Cover extending the output on both sides of the starting viewport.
    let sides = FixedEdges {
        top: 0,
        bottom: 0,
        ..edges
    };
    for path in [[0, 50, 100, 150], [150, 100, 50, 0], [50, 0, 50, 100]] {
        let (body, bands) = sides.split(render(view, (path[0], 0)));
        let mut pan = Stitcher::panorama(body, false);
        pan.bands = bands;
        for x in &path[1..] {
            pan.observe_window(sides.crop(render(view, (*x, 0))))
                .unwrap();
        }
        let actual = pan.finish(false).unwrap();
        let expected = render(
            (view.0 + *path.iter().max().unwrap() as u32, view.1),
            (0, 0),
        );
        assert!(actual == expected, "horizontal path {path:?}");
    }
}

#[test]
fn grid_manual_reverse_sweeps_match_every_cell() {
    run_grid(GridConfig::default(), false);
}

#[test]
fn grid_auto_fixed_edges_survive_overshoot_and_multiple_turns() {
    run_grid(GridConfig { edges: EDGES }, true);
}

#[test]
fn finish_before_the_first_turn_locks_height_and_preserves_fixed_edges() {
    let view = |x, y| sheet(VIEW, EDGES, (x, y));
    let mut stitch = Stitcher::grid(view(0, 0), GridConfig { edges: EDGES });
    assert!(stitch.grid_step(&view(50, 0)).unwrap());
    assert!(stitch.grid_step(&view(89, 0)).unwrap());
    stitch.mark_grid_edge();
    assert!(stitch.grid_step(&view(89, 18)).unwrap());
    assert_eq!(stitch.grid_progress().unwrap().direction, Some(Down));
    stitch.mark_grid_edge();
    assert_eq!(stitch.grid_progress().unwrap().direction, Some(Left));
    assert!(stitch.grid_step(&view(40, 18)).unwrap());
    assert!(stitch.clone().finish(false).unwrap() == sheet((289, 160), EDGES, (0, 0)));
    assert!(stitch.grid_step(&view(-4, 18)).unwrap());
    assert!(stitch.grid_progress().unwrap().direction.is_none());
    assert!(stitch.finish(false).unwrap() == sheet((289, 178), EDGES, (0, 0)));
}

#[test]
fn panorama_can_use_the_starting_width_and_known_bottom() {
    let view = |y| sheet(VIEW, EDGES, (0, y));
    let mut stitch = Stitcher::grid(view(0), GridConfig { edges: EDGES });
    stitch.mark_grid_edge();
    for y in (32..=256).step_by(32) {
        assert!(stitch.grid_step(&view(y)).unwrap());
        assert_eq!(stitch.grid_progress().unwrap().direction, Some(Down));
    }
    let stalled = stitch.auto_step(
        Down,
        &AtomicBool::new(false),
        || Ok((view(256), PanSample::default())),
        |_| Ok(true),
        |_| {},
    );
    assert!(stalled.unwrap_err().contains("Finish"));
    assert_eq!(stitch.grid_progress().unwrap().direction, Some(Down));
    let mut requests = 0;
    let result = stitch.auto_step(
        Down,
        &AtomicBool::new(false),
        || {
            Ok((
                view(256),
                PanSample {
                    bottom_on_retry: true,
                    ..Default::default()
                },
            ))
        },
        |_| {
            requests += 1;
            Ok(true)
        },
        |_| {},
    );
    assert!(result.unwrap());
    assert_eq!(requests, 2);
    assert_eq!(stitch.grid_progress().unwrap().direction, None);
    assert!(stitch.finish(false).unwrap() == sheet((200, 416), EDGES, (0, 0)));
}

#[test]
fn grid_rejects_wrong_direction_lost_overlap_and_oversize() {
    let config = GridConfig { edges: EDGES };
    let view = |x, y| sheet(VIEW, EDGES, (x, y));
    let mut stitch = Stitcher::grid(view(0, 0), config);
    assert!(stitch.observe_window(view(40, 0)).unwrap());
    let accepted = stitch.image.clone();
    for bad in [view(0, 0), view(40, 30), view(75, 30), view(800, 0)] {
        assert!(!stitch.observe_window(bad).unwrap());
        assert!(stitch.needs_overlap());
        assert!(stitch.image == accepted);
        assert_eq!(stitch.grid_progress().unwrap().origin, (40, 0));
    }
    assert!(stitch.observe_window(view(88, 0)).unwrap());
    assert!(!stitch.needs_overlap());
    assert!(config.validate((128, 112)).is_err());
    assert!(config.validate((6000, 6000)).is_ok());
    assert!(config.validate((u32::MAX, u32::MAX)).is_err());
    assert!(check_size((32_769, 100)).is_err());
    assert!(check_size((10_000, 10_001)).is_err());
    assert!(!stitch.observe_window(view(0, 0)).unwrap());
    assert!(stitch.observe_window(RgbaImage::new(201, 160)).is_err());
}

#[test]
fn grid_ambiguous_sheet_and_canceled_step_leave_pixels_intact() {
    let repeating = |phase: u32| {
        RgbaImage::from_fn(192, 144, |x, y| {
            Rgba([((x + phase) % 16 * 16) as u8, y as u8, 16, 255])
        })
    };
    let mut stitch = Stitcher::grid(repeating(0), GridConfig::default());
    assert!(!stitch.observe_window(repeating(5)).unwrap());
    assert!(stitch.needs_overlap());
    assert!(
        !stitch
            .auto_step(
                Right,
                &AtomicBool::new(true),
                || panic!(),
                |_| panic!(),
                |_| panic!()
            )
            .unwrap()
    );
    assert_eq!(stitch.sections, 1);
    assert!(stitch.image == repeating(0));
}

#[test]
fn fixed_edges_vertical_horizontal_single_both_and_transposed() {
    for horizontal in [false, true] {
        for (first, last) in [(20, 0), (0, 10), (20, 10)] {
            let edges = if horizontal {
                FixedEdges {
                    left: first,
                    right: last,
                    ..Default::default()
                }
            } else {
                FixedEdges {
                    top: first,
                    bottom: last,
                    ..Default::default()
                }
            };
            let (base, bands) = edges.split(sheet(VIEW, edges, (0, 0)));
            let bands = bands.unwrap();
            let (delta, expected) = if horizontal {
                ((48, 0), (248, 160))
            } else {
                ((0, 48), (200, 208))
            };
            let next = edges.crop(sheet(VIEW, edges, delta));
            let mut stitch = if horizontal {
                Stitcher::panorama(base, false)
            } else {
                Stitcher::region(base)
            };
            assert!(stitch.observe_window(next).unwrap());
            let body = stitch.finish(false).unwrap();
            let expected = sheet(expected, edges, (0, 0));
            let transposed = transpose(&body);
            for (x, y, c) in expected.enumerate_pixels() {
                assert_eq!(
                    bands.sample(body.dimensions(), x, y, |a, b| *transposed.get_pixel(b, a)),
                    *c
                );
            }
            assert!(bands.compose(body).unwrap() == expected);
        }
    }
}

#[test]
fn grid_reuses_allocations_during_small_width_and_height_steps() {
    let mut grid = Grid::new(GridConfig { edges: EDGES }, VIEW);
    let mut image = sheet(VIEW, EDGES, (0, 0));
    let corner = *image.get_pixel(VIEW.0 - 1, VIEW.1 - 1);
    let mut growths = 0;
    for step in 1_u32..=128 {
        let dimensions = (VIEW.0 + step.min(64), VIEW.1 + step.saturating_sub(64));
        let capacity = image.as_raw().capacity();
        grid.grow(&mut image, dimensions).unwrap();
        growths += usize::from(image.as_raw().capacity() > capacity);
        assert_eq!(image.dimensions(), dimensions);
        // Original fixed corners must follow the changing outside edge.
        assert_eq!(*image.get_pixel(dimensions.0 - 1, dimensions.1 - 1), corner);
    }
    assert!(
        growths <= 4,
        "reallocated {growths} times for 128 small steps"
    );
}
