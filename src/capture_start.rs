//! Take independent display snapshots before revealing any of the overlays.
//! Keep the desktop order even if the second monitor responds first.
use super::*;
use std::{sync::atomic::AtomicUsize, time::Instant};

pub(super) struct Snapshots {
    pub frames: Vec<CapturedFrame>,
    pub unavailable: usize,
}

const MAX_PARALLEL: usize = 4;
const MONITOR_GRACE: Duration = Duration::from_millis(1500);

// A driver call can outlive a canceled request. Bound outstanding calls even
// if the user presses the shortcut repeatedly while a device is unresponsive.
static CALLS: AtomicUsize = AtomicUsize::new(0);
struct Call;
impl Call {
    #[allow(
        deprecated,
        reason = "try_update requires Rust 1.95, above our minimum version"
    )]
    fn reserve() -> Result<Self, String> {
        CALLS
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < 2 * (MAX_PARALLEL + 1)).then_some(n + 1)
            })
            .map(|_| Self)
            .map_err(|_| {
                "The display is still responding to an earlier capture. Try again shortly.".into()
            })
    }
}
impl Drop for Call {
    fn drop(&mut self) {
        CALLS.fetch_sub(1, Ordering::Relaxed);
    }
}

pub(super) fn start(
    targets: Vec<DisplayInfo>,
    mode: capture::CaptureMode,
    demo: bool,
    pointer: bool,
    cancel: Arc<AtomicBool>,
) -> Result<Snapshots, String> {
    use capture::CaptureMode::*;
    let needs_windows = mode != Text && !(mode == FullScreen && targets.len() == 1);
    let required = matches!(mode, Window | Scrolling);
    // Window enumeration is independent of both display geometry and pixels.
    let window_list = if needs_windows && !demo {
        let (tx, rx) = mpsc::channel();
        let slot = Call::reserve()?;
        std::thread::Builder::new()
            .spawn(move || {
                let windows = capture::windows();
                drop(slot);
                let _ = tx.send(windows);
            })
            .map_err(|e| e.to_string())?;
        Some(rx)
    } else {
        None
    };

    let mut batch = snapshots(targets, cancel, MONITOR_GRACE, move |id| {
        if !demo {
            return capture::capture_display(id, pointer);
        }
        Ok(match mode {
            Scrolling => image::RgbaImage::from_fn(1600, 1000, capture_session::demo_scroll_pixel),
            Text => screen_text::demo_image(),
            _ => demo_image(),
        })
    })?;
    if let Some(rx) = window_list {
        let result = rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "The desktop did not return its window list. Try again.".to_owned())
            .and_then(|r| r);
        let windows = if required {
            result?
        } else {
            result.unwrap_or_default()
        };
        if required && windows.is_empty() {
            return Err("No capturable window is available on this desktop.".into());
        }
        for frame in &mut batch.frames {
            frame.windows.clone_from(&windows);
        }
    } else if demo && needs_windows {
        for frame in &mut batch.frames {
            let display = &frame.display;
            frame.windows.push(capture::WindowInfo {
                id: display.id,
                name: "Demo window".into(),
                x: display.x + (display.width / 8) as i32,
                y: display.y + (display.height / 8) as i32,
                width: display.width * 3 / 4,
                height: display.height * 3 / 4,
            });
        }
    }
    Ok(batch)
}

fn snapshots(
    targets: Vec<DisplayInfo>,
    cancel: Arc<AtomicBool>,
    grace: Duration,
    read: impl Fn(u32) -> Result<image::RgbaImage, String> + Send + Sync + 'static,
) -> Result<Snapshots, String> {
    let count = targets.len();
    let mut frames = Vec::with_capacity(count);
    let mut first_error = None;
    let read = Arc::new(read);
    let mut jobs = targets.into_iter().enumerate();
    let (tx, rx) = mpsc::channel();
    let mut pending = 0;
    // The first consent dialog may need a minute. After a successful
    // capture, only wait a short time for a sleeping secondary display.
    let mut deadline = Instant::now() + Duration::from_secs(61);
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err("Capture canceled".into());
        }
        while pending < MAX_PARALLEL
            && let Some((index, display)) = jobs.next()
        {
            let tx = tx.clone();
            let read = read.clone();
            let cancel = cancel.clone();
            let slot = Call::reserve()?;
            std::thread::Builder::new()
                .spawn(move || {
                    if cancel.load(Ordering::Acquire) {
                        return;
                    }
                    let image = read(display.id);
                    drop(slot);
                    let _ = tx.send((index, display, image));
                })
                .map_err(|e| e.to_string())?;
            pending += 1;
        }
        if pending == 0 {
            break;
        }
        let wait = deadline.saturating_duration_since(Instant::now());
        if wait.is_zero() {
            break;
        }
        let Ok((index, display, result)) = rx.recv_timeout(wait.min(Duration::from_millis(100)))
        else {
            continue;
        };
        pending -= 1;
        match result {
            Ok(image) => {
                if frames.is_empty() {
                    deadline = Instant::now() + grace;
                }
                frames.push((
                    index,
                    CapturedFrame {
                        display,
                        image,
                        windows: Vec::new(),
                    },
                ));
            }
            Err(error) => {
                let message = format!("Could not capture {}. {error}", display.name);
                log::warn!("{message}");
                first_error.get_or_insert(message);
            }
        }
    }
    if frames.is_empty() {
        return Err(first_error
            .unwrap_or_else(|| "The display did not respond. Wake it and try again.".into()));
    }
    frames.sort_unstable_by_key(|(index, _)| *index);
    Ok(Snapshots {
        unavailable: count - frames.len(),
        frames: frames.into_iter().map(|(_, frame)| frame).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn display(id: u32) -> DisplayInfo {
        DisplayInfo {
            id,
            name: format!("Screen {id}"),
            x: id as i32 * 20,
            y: 0,
            width: 20,
            height: 10,
            scale_factor: 1.,
            is_primary: id == 1,
        }
    }

    #[test]
    fn partial_fullscreen_requires_a_choice_and_fixed_display_stays_fixed() {
        let ctx = egui::Context::default();
        let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(true)), true);
        app.settings.capture_mode = capture::CaptureMode::FullScreen;
        app.settings.display_id = Some(1);
        app.settings.capture_all_displays = false;
        app.work_tx
            .send(WorkEvent::Displays(Ok(vec![display(2)])))
            .unwrap();
        let _ = ctx.run(Default::default(), |ctx| app.handle_events(ctx));
        assert_eq!(app.settings.display_id, Some(1));
        app.settings.capture_all_displays = true;
        app.pending_capture = Some(true);
        app.work_tx
            .send(WorkEvent::Captured(
                app.generation,
                Local::now(),
                Ok(Snapshots {
                    unavailable: 1,
                    frames: vec![CapturedFrame {
                        display: display(2),
                        image: image::RgbaImage::new(20, 10),
                        windows: Vec::new(),
                    }],
                }),
            ))
            .unwrap();
        let _ = ctx.run(Default::default(), |ctx| app.handle_events(ctx));
        let screens = &app.selection.as_ref().unwrap().screens;
        assert_eq!(screens.len(), 1);
        assert!(screens[0].missing_display);
        assert!(!app.busy);
    }

    #[test]
    fn slow_monitor_does_not_block_healthy_monitors_or_change_their_order() {
        let (release, wait) = mpsc::channel::<()>();
        let wait = std::sync::Mutex::new(wait);
        let result = snapshots(
            (1..=3).map(display).collect(),
            Arc::default(),
            Duration::from_millis(150),
            move |id| {
                if id == 2 {
                    let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(5));
                }
                Ok(image::RgbaImage::from_pixel(
                    1,
                    1,
                    image::Rgba([id as u8; 4]),
                ))
            },
        )
        .unwrap();
        let _ = release.send(());
        assert_eq!(result.unavailable, 1);
        assert_eq!(
            result
                .frames
                .iter()
                .map(|f| (f.display.id, f.image[(0, 0)][0]))
                .collect::<Vec<_>>(),
            [(1, 1), (3, 3)]
        );
    }

    #[test]
    fn disconnected_monitor_is_skipped_only_when_another_target_succeeded() {
        let read = |id| {
            if id == 1 {
                Err("Disconnected".to_owned())
            } else {
                Ok(image::RgbaImage::new(2, 2))
            }
        };
        let fixed = snapshots(vec![display(1)], Arc::default(), MONITOR_GRACE, read);
        assert!(fixed.err().unwrap().contains("Screen 1. Disconnected"));
        let any = snapshots(
            vec![display(1), display(2)],
            Arc::default(),
            MONITOR_GRACE,
            read,
        )
        .unwrap();
        assert_eq!(any.unavailable, 1);
        assert_eq!(any.frames[0].display.id, 2);
        assert!(
            snapshots(
                vec![display(1)],
                Arc::new(AtomicBool::new(true)),
                MONITOR_GRACE,
                |_| panic!()
            )
            .is_err()
        );
    }
}
