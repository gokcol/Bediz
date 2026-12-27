//! Each successful join must reproduce the source, including the last few
//! pixels. A refusal, interruption or bad sample must leave the last good view.
use super::{PanSample, ScrollDirection, Stitcher, transpose};
use image::{Rgba, RgbaImage};
use std::{
    cell::Cell,
    sync::atomic::{AtomicBool, Ordering},
};

fn source(w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| {
        let n = (x * 137 + y * 7919 + (x % 7) * y).wrapping_mul(82_931);
        Rgba([n as u8, (n >> 8) as u8, (n >> 16) as u8, 255])
    })
}

fn view(x: u32) -> RgbaImage {
    image::imageops::crop_imm(&source(800, 99), x, 0, 161, 99).to_image()
}

#[test]
fn repeated_small_scrolls_reversals_and_overshoots_never_duplicate_content() {
    for horizontal in [false, true] {
        let orient = |image: RgbaImage| if horizontal { image } else { transpose(&image) };
        let mut s = if horizontal {
            Stitcher::panorama(view(0), false)
        } else {
            Stitcher::region(orient(view(0)))
        };
        let mut extent = 0;
        for offset in [
            1, 4, 5, 10, 10, 31, 88, 145, 62, 62, 145, 178, 508, 508, 220, 270, 341, 342,
        ] {
            let good = s.snapshot();
            let added = s.observe_window(orient(view(offset))).unwrap();
            if offset == 508 || offset <= extent {
                assert!(!added);
                assert_eq!(s.snapshot(), good);
            } else {
                assert!(added, "no progress at {offset}, horizontal={horizontal}");
                extent = offset;
            }
            assert_eq!(s.snapshot(), orient(source(161 + extent, 99)));
        }
    }
}

#[test]
fn blocked_or_removed_target_never_replaces_initial_image_or_retries() {
    for blocked in [true, false] {
        let mut s = Stitcher::panorama(view(0), false);
        let mut calls = 0;
        let result = s.auto_step(
            ScrollDirection::Right,
            &AtomicBool::new(false),
            || Ok((view(500), PanSample::default())),
            |retry| {
                assert!(!retry);
                calls += 1;
                if blocked {
                    Err("Target obscured".into())
                } else {
                    Ok(false)
                }
            },
            |_| panic!("no movement expected"),
        );
        assert_eq!(result.is_err(), blocked);
        assert_eq!(calls, 1);
        assert_eq!(s.snapshot(), view(0));
        assert_eq!(s.sections, 1);
        assert!(s.observe_window(view(33)).unwrap());
        assert_eq!(s.snapshot(), source(194, 99));
    }
}

#[test]
fn resize_capture_failure_or_pause_during_sampling_preserves_accepted_pixels() {
    for at in [0, 1, 3] {
        for failure in ["resize", "disconnected", "pause"] {
            let stop = AtomicBool::new(false);
            let mut s = Stitcher::panorama(view(0), false);
            assert!(s.observe_window(view(31)).unwrap());
            let mut samples = 0;
            let mut sends = 0;
            let result = s.auto_step(
                ScrollDirection::Right,
                &stop,
                || {
                    let index = samples;
                    samples += 1;
                    if index == at {
                        match failure {
                            "resize" => return Ok((source(160, 99), PanSample::default())),
                            "disconnected" => return Err("Window closed".into()),
                            _ => stop.store(true, Ordering::Release),
                        }
                    }
                    Ok((view(if index == 0 { 31 } else { 62 }), PanSample::default()))
                },
                |_| {
                    sends += 1;
                    Ok(true)
                },
                |_| {},
            );
            assert_eq!(sends, usize::from(at != 0));
            if failure == "pause" {
                assert_eq!(result, Ok(false));
            } else {
                assert!(result.is_err());
            }
            assert_eq!(s.sections, 2);
            assert_eq!(s.snapshot(), source(192, 99));
        }
    }
}

#[test]
fn end_of_page_stops_after_one_retry_and_permits_reversing_and_continuing() {
    let mut s = Stitcher::panorama(view(0), false);
    let pos = Cell::new(0);
    for (direction, next) in [
        (ScrollDirection::Right, 50),
        (ScrollDirection::Right, 60),
        (ScrollDirection::Right, 60),
        (ScrollDirection::Left, 26),
        (ScrollDirection::Left, 0),
        (ScrollDirection::Left, 0),
        (ScrollDirection::Right, 43),
        (ScrollDirection::Right, 108),
    ] {
        let old = pos.get();
        let mut sends = vec![];
        let result = s.auto_step(
            direction,
            &AtomicBool::new(false),
            || Ok((view(pos.get()), PanSample::default())),
            |retry| {
                sends.push(retry);
                pos.set(next);
                Ok(true)
            },
            |_| {},
        );
        if next == old {
            assert!(result.is_err());
            assert_eq!(sends, [false, true]);
        } else {
            result.unwrap();
            assert_eq!(sends, [false]);
        }
    }
    assert_eq!(s.snapshot(), source(269, 99));
}

#[test]
fn image_limits_stop_both_axes_without_destroying_the_last_good_result() {
    for horizontal in [true, false] {
        let mut s = if horizontal {
            // Prepend at the left edge of an already full panorama.
            Stitcher::panorama(view(20), false)
        } else {
            Stitcher::region(transpose(&view(0)))
        };
        // Exercise the final append at the limit without thousands of wheel steps.
        let edge = RgbaImage::new(crate::document::MAX_IMAGE_SIDE, 99);
        s.image = if horizontal { edge } else { transpose(&edge) };
        let good = s.snapshot();
        let next = if horizontal {
            view(0)
        } else {
            transpose(&view(20))
        };
        assert!(s.observe_window(next).unwrap_err().contains("size limit"));
        assert_eq!(s.snapshot(), good);
        assert_eq!(s.sections, 1);
    }
}

#[test]
fn window_edge_shadows_are_not_repeated_at_each_join() {
    for (forward, vertical) in [(false, false), (true, false), (true, true)] {
        let frame = |offset| {
            let mut im = view(offset);
            let edge = if forward { im.width() - 1 } else { 0 };
            for y in 0..im.height() {
                let p = im.get_pixel_mut(edge, y);
                for c in &mut p.0[0..3] {
                    *c = c.saturating_sub(24);
                }
            }
            if vertical { transpose(&im) } else { im }
        };
        let start = if forward { 0 } else { 120 };
        let mut s = if vertical {
            Stitcher::region(frame(start))
        } else {
            Stitcher::panorama(frame(start), false)
        };
        for delta in [36, 78, 120] {
            let offset = if forward { delta } else { start - delta };
            assert!(s.observe_window(frame(offset)).unwrap());
        }
        let result = if vertical {
            transpose(&s.snapshot())
        } else {
            s.snapshot()
        };
        assert_eq!(result.dimensions(), (281, 99));
        let start = u32::from(!forward);
        assert_eq!(
            image::imageops::crop_imm(&result, start, 0, 280, 99).to_image(),
            image::imageops::crop_imm(&source(281, 99), start, 0, 280, 99).to_image()
        );
    }
}

#[test]
fn manual_to_automatic_to_manual_keeps_the_same_history() {
    for horizontal in [false, true] {
        let orient = |im: RgbaImage| if horizontal { im } else { transpose(&im) };
        let mut capture = if horizontal {
            Stitcher::panorama(view(0), false)
        } else {
            Stitcher::region(orient(view(0)))
        };
        assert!(capture.observe_window(orient(view(33))).unwrap());
        let position = Cell::new(33);
        let mut sends = 0;
        for next in [67, 108, 120] {
            let result = capture.auto_step(
                if horizontal {
                    ScrollDirection::Right
                } else {
                    ScrollDirection::Down
                },
                &AtomicBool::new(false),
                || Ok((orient(view(position.get())), PanSample::default())),
                |retry| {
                    assert!(!retry);
                    sends += 1;
                    position.set(next);
                    Ok(true)
                },
                |_| {},
            );
            assert!(result.unwrap());
        }
        assert_eq!(sends, 3);
        assert!(!capture.observe_window(orient(view(120))).unwrap());
        assert!(capture.observe_window(orient(view(154))).unwrap());
        assert_eq!(capture.snapshot(), orient(source(315, 99)));
        assert_eq!(capture.sections, 6);
    }
}

#[test]
fn long_capture_with_irregular_steps_matches_source_at_minimum_and_odd_sizes() {
    for (width, height) in [(48, 32), (139, 85)] {
        let reference = source(3000, height);
        let sample =
            |offset| image::imageops::crop_imm(&reference, offset, 0, width, height).to_image();
        let mut across = Stitcher::panorama(sample(0), false);
        let mut down = Stitcher::region(transpose(&sample(0)));
        let mut offset = 0;
        for n in 0..64 {
            offset += (n * 43 + 7) % (width / 2) + 1;
            let viewport = sample(offset);
            assert!(down.observe_window(transpose(&viewport)).unwrap());
            assert!(across.observe_window(viewport).unwrap());
        }
        let expected =
            image::imageops::crop_imm(&reference, 0, 0, width + offset, height).to_image();
        assert_eq!(across.snapshot(), expected);
        assert_eq!(down.image, transpose(&expected));
    }
}
