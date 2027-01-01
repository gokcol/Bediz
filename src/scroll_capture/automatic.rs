//! One automatic step at a time. Scrollbar updates and rendered pixels can
//! arrive in either order, particularly with smooth scrolling and PDF viewers.
use super::{PanSample, ScrollDirection, Stitcher, settled_pan_frames};
use image::RgbaImage;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum ScrollSpeed {
    Precise,
    #[default]
    Balanced,
    Fast,
}

impl ScrollSpeed {
    pub(crate) const ALL: [Self; 3] = [Self::Precise, Self::Balanced, Self::Fast];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Precise => "Precise",
            Self::Balanced => "Balanced",
            Self::Fast => "Fast",
        }
    }

    pub(crate) fn hint(self) -> &'static str {
        match self {
            Self::Precise => "Wait longer for slow pages and detailed tables to settle.",
            Self::Balanced => "Use a steady pace for everyday captures.",
            Self::Fast => "Scroll in one direction with less waiting. Check the preview for seams.",
        }
    }

    // Only the scroll request and timing change. The source, match and
    // output buffers always use the captured pixel dimensions.
    pub(crate) fn points(self, span: f32) -> i32 {
        let (fraction, limit) = match self {
            Self::Precise => (0.12, 48.),
            Self::Balanced => (0.20, 84.),
            Self::Fast => (0.40, 360.),
        };
        (span * fraction).round().clamp(8., limit) as i32
    }

    pub(crate) fn interval(self) -> Duration {
        Duration::from_millis(match self {
            Self::Precise => 250,
            Self::Balanced => 200,
            Self::Fast => 60,
        })
    }
}

impl Stitcher {
    pub(crate) fn auto_step(
        &mut self,
        direction: ScrollDirection,
        stop: &AtomicBool,
        mut sample: impl FnMut() -> Result<(RgbaImage, PanSample), String>,
        mut send: impl FnMut(bool) -> Result<bool, String>,
        mut wait: impl FnMut(Duration),
    ) -> Result<bool, String> {
        let stopped = || stop.load(Ordering::Acquire);
        if stopped() {
            return Ok(false);
        }
        if self.one_way.is_some_and(|sign| sign != direction.sign()) {
            return Err("Fast scroll is one way. Restart to change direction.".into());
        }
        if self.speed == ScrollSpeed::Fast {
            self.one_way = Some(direction.sign());
        }
        // Keep at least a second of observation for an idle target even in
        // Fast. A delayed first repaint must never trigger an early retry.
        let (first_ms, poll_ms, stable_pairs, checks) = match self.speed {
            ScrollSpeed::Precise => (160, 120, 3, 12),
            ScrollSpeed::Balanced => (125, 100, 2, 10),
            ScrollSpeed::Fast => (80, 60, 1, 17),
        };
        let expected = self.window_size;
        let mut sample = || {
            let (image, pan) = sample()?;
            if expected.is_some_and(|size| image.dimensions() != size) {
                return Err(
                    "The capture area changed size. Choose Done to keep what was captured.".into(),
                );
            }
            Ok::<_, String>((image, pan))
        };
        let (baseline, before) = sample()?;
        if stopped() {
            return Ok(false);
        }
        let grid = self.grid_progress();
        let follows_manual = self.panorama.is_none() && grid.is_none();
        let first_pan = self.panorama.is_some() && self.sections == 1;
        if let Some(progress) = grid {
            if progress.direction != Some(direction) {
                return Err("Check the next arrow before resuming.".into());
            }
            // Account for late wheel motion after Pause before sending a new
            // event. It may complete a sweep and change the next direction.
            if !self.same_grid_view(&baseline) {
                wait(Duration::from_millis(100));
                let (current, _) = sample()?;
                if stopped() {
                    return Ok(false);
                }
                if !settled_pan_frames(&baseline, &current) {
                    return Err("Wait for the page to stop moving, then Resume.".into());
                }
                return self.grid_step(&current);
            }
        } else if follows_manual {
            if direction == ScrollDirection::Up {
                return Err(
                    "Choose Done to keep this capture. Start a new capture to auto-scroll up."
                        .into(),
                );
            }
            if self.observe_down_step(&baseline)? {
                return Ok(true);
            }
        } else if !first_pan && let Err(error) = self.prepare_pan_step(&baseline, before) {
            // A slow app can finish painting after we accepted an intermediate
            // view. Require a stationary, overlapping continuation in the same
            // direction. Never send another step until the view is accounted for.
            wait(Duration::from_millis(100));
            let (current, pan) = sample()?;
            if stopped() {
                return Ok(false);
            }
            if !settled_pan_frames(&baseline, &current) {
                return Err(error);
            }
            return self.observe_pan_step(&current, pan, direction);
        }
        let mut bottom_confirmed = false;
        for retry in [false, true] {
            if stopped() || !send(retry)? || stopped() {
                return Ok(false);
            }
            // The live sample can show an intervening window. Do not replace
            // the user's first frame if the target check rejects the event.
            if first_pan && !retry {
                self.prepare_pan_step(&baseline, before)?;
            }
            let mut previous = None;
            let mut saw_motion = false;
            let mut stationary = 0;
            let mut mismatch = None;
            // A late first repaint needs its own settling samples. Give a
            // moving page a single bounded grace period, never another wheel
            // event. An idle page keeps the original retry budget.
            for check in 0..checks + stable_pairs + 2 {
                if check >= checks && (!saw_motion || mismatch.is_some()) {
                    break;
                }
                wait(Duration::from_millis(if check == 0 {
                    first_ms
                } else {
                    poll_ms
                }));
                if stopped() {
                    return Ok(false);
                }
                let (current, pan) = sample()?;
                if stopped() {
                    return Ok(false);
                }
                let moved = !settled_pan_frames(&baseline, &current);
                bottom_confirmed = retry && pan.bottom_on_retry;
                saw_motion |= moved || !pan.same_scroll_position(before);
                if previous
                    .as_ref()
                    .is_some_and(|prev| settled_pan_frames(prev, &current))
                {
                    stationary += 1;
                } else {
                    stationary = 0;
                    mismatch = None;
                }
                // Even Fast requires two matching views, never just a scrollbar tick.
                if moved && stationary >= stable_pairs && mismatch.is_none() {
                    let result = if grid.is_some() {
                        self.grid_step(&current)
                    } else if follows_manual {
                        self.observe_down_step(&current)
                    } else {
                        self.observe_pan_step(&current, pan, direction)
                    };
                    match result {
                        Ok(false) if grid.is_some() => {
                            mismatch = Some(
                                "Couldn’t match the next view. Try smaller steps in Manual.".into(),
                            );
                        }
                        Ok(false) if follows_manual => {
                            mismatch = Some("No new rows matched. Choose Manual or Done.".into());
                        }
                        Ok(added) => return Ok(added),
                        Err(error) => mismatch = Some(error),
                    }
                }
                previous = Some(current);
            }
            if let Some(error) = mismatch {
                return Err(error);
            }
            if saw_motion {
                return Err(
                    "Waiting for a matching view. Check the preview, then Resume or choose Manual."
                        .into(),
                );
            }
            // Only a completely idle viewport can receive the fallback wheel
            // event. A delayed repaint must not cause a second jump.
        }
        if let Some(p) = grid {
            if p.setting_width() {
                return Err(
                    "No movement. Choose Set right edge to continue down, or switch to Manual."
                        .into(),
                );
            }
            // Both wheel attempts stayed still. A short final downward
            // step may have left a partial strip to complete sideways.
            if direction == ScrollDirection::Down && p.origin.1 > 0 && bottom_confirmed {
                self.mark_grid_edge();
                return Ok(true);
            }
            if p.last_pass() {
                return Err(
                    "No movement. Resume, switch to Manual or save the completed rows.".into(),
                );
            }
            return Err("No movement. Resume, switch to Manual or choose Finish.".into());
        }
        Err("No more movement detected. Choose Done or switch to Manual.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    fn frame(offset: u32) -> RgbaImage {
        RgbaImage::from_fn(180, 100, |x, y| {
            let n = ((x + offset) * 1987 + y * 7919).wrapping_mul(8263);
            image::Rgba([n as u8, (n >> 8) as u8, (n >> 16) as u8, 255])
        })
    }
    fn position(value: f64) -> PanSample {
        PanSample {
            scrollbar: Some(value),
            ..Default::default()
        }
    }

    #[test]
    fn auto_scroll_retries_an_ignored_wheel_once_and_checks_the_result() {
        for responds in [false, true] {
            let mut stitch = Stitcher::panorama(frame(0), false);
            let moved = Cell::new(false);
            let mut sends = Vec::new();
            let result = stitch.auto_step(
                ScrollDirection::Down,
                &AtomicBool::new(false),
                || {
                    Ok((
                        frame(if moved.get() { 35 } else { 0 }),
                        PanSample::default(),
                    ))
                },
                |retry| {
                    sends.push(retry);
                    moved.set(retry && responds);
                    Ok(true)
                },
                |_| {},
            );
            assert_eq!(sends, [false, true]);
            assert_eq!(result.is_ok(), responds);
            assert_eq!(stitch.dimensions().0, if responds { 215 } else { 180 });
        }
    }

    #[test]
    fn auto_scroll_keeps_exact_pixels_across_repeated_steps_in_each_direction() {
        use super::super::transpose;
        for speed in ScrollSpeed::ALL {
            for direction in [
                ScrollDirection::Down,
                ScrollDirection::Up,
                ScrollDirection::Left,
                ScrollDirection::Right,
            ] {
                let horizontal = direction.horizontal();
                let (width, height) = if horizontal { (540, 100) } else { (100, 540) };
                let source = RgbaImage::from_fn(width, height, |x, y| {
                    let n = x
                        .wrapping_mul(1973)
                        .wrapping_add(y.wrapping_mul(9277))
                        .wrapping_mul(26699);
                    image::Rgba([n as u8, (n >> 8) as u8, (n >> 16) as u8, 255])
                });
                let offset = Cell::new(if direction.sign() > 0 { 0 } else { 360 });
                let view = || {
                    if horizontal {
                        image::imageops::crop_imm(&source, offset.get(), 0, 180, 100).to_image()
                    } else {
                        transpose(
                            &image::imageops::crop_imm(&source, 0, offset.get(), 100, 180)
                                .to_image(),
                        )
                    }
                };
                let mut stitch = Stitcher::panorama(view(), false);
                stitch.speed = speed;
                for _ in 0..12 {
                    let added = stitch
                        .auto_step(
                            direction,
                            &AtomicBool::new(false),
                            || Ok((view(), PanSample::default())),
                            |retry| {
                                assert!(!retry);
                                offset.set(
                                    offset
                                        .get()
                                        .checked_add_signed(direction.sign() * 30)
                                        .unwrap(),
                                );
                                Ok(true)
                            },
                            |_| {},
                        )
                        .unwrap();
                    assert!(added);
                }
                assert_eq!(stitch.sections, 13);
                let image = stitch.finish(!horizontal).unwrap();
                assert_eq!(image.dimensions(), source.dimensions());
                assert!(image == source);
            }
        }
    }

    #[test]
    fn speed_changes_step_and_settling_time_but_preserves_idle_safety_window() {
        let mut durations = vec![];
        let mut points = vec![];
        for speed in ScrollSpeed::ALL {
            let mut s = Stitcher::panorama(frame(0), false);
            s.speed = speed;
            points.push(speed.points(180.));
            let offset = Cell::new(0);
            let mut elapsed = Duration::ZERO;
            let result = s
                .auto_step(
                    ScrollDirection::Right,
                    &AtomicBool::new(false),
                    || Ok((frame(offset.get()), PanSample::default())),
                    |retry| {
                        assert!(!retry);
                        offset.set(speed.points(180.) as u32);
                        Ok(true)
                    },
                    |duration| elapsed += duration,
                )
                .unwrap();
            assert!(result);
            assert_eq!(s.dimensions().0, 180 + offset.get());
            durations.push(elapsed + speed.interval());
            let waiting = Cell::new(Duration::ZERO);
            let _ = s.auto_step(
                ScrollDirection::Right,
                &AtomicBool::new(false),
                || Ok((frame(offset.get()), PanSample::default())),
                |retry| {
                    if retry {
                        assert!(waiting.get() >= Duration::from_secs(1));
                    }
                    Ok(true)
                },
                |d| waiting.set(waiting.get() + d),
            );
            assert!(waiting.get() >= Duration::from_secs(1));
        }
        assert!(durations.windows(2).all(|t| t[0] > t[1]));
        assert!(points.windows(2).all(|p| p[0] < p[1]));
    }

    #[test]
    fn fast_rejects_reversal_before_input_and_in_passive_samples() {
        use ScrollDirection::*;
        for (direction, opposite) in [(Right, Left), (Left, Right), (Up, Down), (Down, Up)] {
            let mut s = Stitcher::panorama(frame(60), false);
            s.speed = ScrollSpeed::Fast;
            let next = 60u32.checked_add_signed(direction.sign() * 35).unwrap();
            let offset = Cell::new(60);
            assert!(
                s.auto_step(
                    direction,
                    &AtomicBool::new(false),
                    || Ok((frame(offset.get()), PanSample::default())),
                    |_| {
                        offset.set(next);
                        Ok(true)
                    },
                    |_| {}
                )
                .unwrap()
            );
            let before = s.snapshot();
            assert!(
                s.auto_step(
                    opposite,
                    &AtomicBool::new(false),
                    || panic!("sampled"),
                    |_| panic!("sent a reverse step"),
                    |_| {}
                )
                .is_err()
            );
            for sample in [PanSample::default(), position(-f64::from(direction.sign()))] {
                assert!(!s.observe(frame(60), sample).unwrap_or(false));
                assert!(s.last == frame(next));
                assert!(s.snapshot() == before);
                assert_eq!(s.sections, 2);
            }
        }
    }

    #[test]
    fn auto_scroll_waits_for_late_pixels_and_scrollbar_updates_without_double_stepping() {
        for direction in [ScrollDirection::Down, ScrollDirection::Right] {
            let mut stitch = Stitcher::panorama(frame(0), false);
            let steps = Cell::new(0);
            let mut samples = [0, 0, 0, 0, 15, 27, 42, 42, 42].into_iter();
            let result = stitch.auto_step(
                direction,
                &AtomicBool::new(false),
                || {
                    Ok((
                        frame(samples.next().unwrap()),
                        position(steps.get() as f64 * 0.1),
                    ))
                },
                |_| {
                    steps.set(steps.get() + 1);
                    Ok(true)
                },
                |_| {},
            );
            assert!(result.unwrap());
            assert_eq!(steps.get(), 1);
            assert_eq!(stitch.dimensions().0, 222);
            assert_eq!(stitch.sections, 2);
            // The native scrollbar now catches up to the already accepted pixels.
            let mut samples = [42, 84, 84, 84].into_iter();
            assert!(
                stitch
                    .auto_step(
                        direction,
                        &AtomicBool::new(false),
                        || Ok((frame(samples.next().unwrap()), position(0.2))),
                        |_| {
                            steps.set(steps.get() + 1);
                            Ok(true)
                        },
                        |_| {}
                    )
                    .unwrap()
            );
            assert_eq!(steps.get(), 2);
            assert_eq!(stitch.dimensions().0, 264);
        }
    }

    #[test]
    fn last_poll_repaint_settles_without_a_second_wheel_event() {
        for (speed, checks) in [
            (ScrollSpeed::Fast, 17),
            (ScrollSpeed::Balanced, 10),
            (ScrollSpeed::Precise, 12),
        ] {
            let mut stitch = Stitcher::panorama(frame(0), false);
            stitch.speed = speed;
            let mut tick = 0;
            let mut sends = 0;
            let result = stitch.auto_step(
                ScrollDirection::Right,
                &AtomicBool::new(false),
                || {
                    let offset = if tick < checks { 0 } else { 38 };
                    tick += 1;
                    Ok((frame(offset), PanSample::default()))
                },
                |_| {
                    sends += 1;
                    Ok(true)
                },
                |_| {},
            );
            assert_eq!(result, Ok(true));
            assert_eq!(sends, 1);
            assert_eq!(stitch.dimensions(), (218, 100));
        }
    }

    #[test]
    fn auto_scroll_never_retries_a_moving_unmatched_or_cancelled_step() {
        for case in 0..5 {
            let mut stitch = Stitcher::panorama(frame(0), false);
            let stop = AtomicBool::new(false);
            let steps = Cell::new(0);
            let mut tick = 0;
            let result = stitch.auto_step(
                ScrollDirection::Right,
                &stop,
                || {
                    let x = match case {
                        0 => tick * 5,
                        1 if tick > 0 => 170,
                        _ => 0,
                    };
                    tick += 1;
                    let pan = match case {
                        4 if tick == 1 => PanSample::default(),
                        2 | 4 if tick > 1 => position(0.1),
                        _ => position(0.),
                    };
                    Ok((frame(x), pan))
                },
                |_| {
                    steps.set(steps.get() + 1);
                    Ok(true)
                },
                |_| {
                    if case == 3 {
                        stop.store(true, Ordering::Release);
                    }
                },
            );
            if case == 3 {
                assert!(!result.unwrap());
            } else {
                assert!(result.is_err());
            }
            assert_eq!(steps.get(), 1);
            assert_eq!(stitch.snapshot(), frame(0));
        }
    }

    #[test]
    fn auto_scroll_accepts_late_continuation_before_sending_another_step() {
        let mut stitch = Stitcher::panorama(frame(0), false);
        stitch
            .observe_pan_step(&frame(38), position(0.1), ScrollDirection::Right)
            .unwrap();
        assert!(
            stitch
                .auto_step(
                    ScrollDirection::Right,
                    &AtomicBool::new(false),
                    || Ok((frame(56), position(0.2))),
                    |_| panic!("must not send a second step"),
                    |_| {}
                )
                .unwrap()
        );
        assert_eq!(stitch.dimensions().0, 236);
        assert_eq!(
            image::imageops::crop_imm(&stitch.snapshot(), 56, 0, 180, 100).to_image(),
            frame(56)
        );
    }
}
