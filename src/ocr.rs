//! Local text recognition of the already-composited selected pixels.
use crate::privacy_scan::Finding;
use image::RgbaImage;
use std::{
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// The native service is bounded even when an installed OCR model misbehaves.
pub const JOB_TIMEOUT: Duration = Duration::from_secs(30);
const CANCELED: &str = "Text recognition canceled.";
const TIMED_OUT: &str =
    "Text recognition took too long. Try a smaller region; if this repeats, quit and reopen Bediz.";
static NATIVE_BUSY: LazyLock<Arc<AtomicBool>> = LazyLock::new(|| Arc::new(AtomicBool::new(false)));

#[derive(Clone)]
struct Control {
    canceled: Arc<AtomicBool>,
    deadline: Instant,
}

impl Control {
    fn check(&self) -> Result<(), String> {
        if self.canceled.load(Ordering::Acquire) {
            Err(CANCELED.into())
        } else if Instant::now() >= self.deadline {
            Err(TIMED_OUT.into())
        } else {
            Ok(())
        }
    }
}

struct NativePermit(Arc<AtomicBool>);
impl Drop for NativePermit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
pub fn recognize(pixels: RgbaImage) -> Result<String, String> {
    recognize_cancellable(pixels, Arc::new(AtomicBool::new(false)))
}

/// Canceling the review or screen capture also asks the native request to stop. Only
/// one request may occupy the native engine at a time, including a canceled
/// request that the operating system has not yet unwound.
pub fn recognize_cancellable(
    pixels: RgbaImage,
    canceled: Arc<AtomicBool>,
) -> Result<String, String> {
    supervise(
        pixels,
        canceled,
        JOB_TIMEOUT,
        NATIVE_BUSY.clone(),
        recognize_native,
    )
}

#[derive(Default)]
pub(crate) struct PrivacyFindings {
    pub(crate) matches: Vec<Finding>,
    pub(crate) errors: Vec<String>,
}

pub(crate) fn scan_privacy(
    pixels: RgbaImage,
    faces: bool,
    text: bool,
    canceled: Arc<AtomicBool>,
) -> Result<PrivacyFindings, String> {
    let (results, completed) = mpsc::channel();
    let outcome = supervise(
        pixels,
        canceled,
        JOB_TIMEOUT,
        NATIVE_BUSY.clone(),
        move |pixels, control| {
            let pixels = prepare_cancellable(pixels, &control)?;
            #[cfg(target_os = "macos")]
            use macos as native;
            #[cfg(target_os = "windows")]
            use windows as native;
            if faces {
                let report = |matches| {
                    // Publish each completed pass in case a later native pass stalls.
                    let _ = results.send(Ok(matches));
                };
                if let Err(error) = native::detect_faces(&pixels, &control, report) {
                    let _ = results.send(Err(format!("Face detection: {error}")));
                }
            }
            if text {
                control.check()?;
                let result = native::detect_private_text(&pixels, &control)
                    .map_err(|error| format!("Sensitive text detection: {error}"));
                let _ = results.send(result);
            }
            Ok(())
        },
    );
    let mut findings = PrivacyFindings::default();
    if let Err(error) = outcome {
        if error != TIMED_OUT {
            return Err(error);
        }
        findings
            .errors
            .push("The scan timed out. Review the results so far or try a smaller area.".into());
    }
    for result in completed.try_iter() {
        match result {
            Ok(matches) => findings.matches.extend(matches),
            Err(error) => findings.errors.push(error),
        }
    }
    Ok(findings)
}

fn scan_face_tiles(
    image: &RgbaImage,
    control: &Control,
    mut detect: impl FnMut(&RgbaImage) -> Result<Vec<Finding>, String>,
    mut report: impl FnMut(Vec<Finding>),
) -> Result<(), String> {
    use eframe::egui::{Pos2, Rect, vec2};

    let image_size = vec2(image.width() as f32, image.height() as f32);
    let unit = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
    let mut seen: Vec<Finding> = Vec::new();
    let mut merge = |findings: Vec<Finding>| {
        let start = seen.len();
        for mut finding in findings {
            if !finding.bounds.is_finite() {
                continue;
            }
            finding.bounds = finding.bounds.intersect(unit);
            if !finding.bounds.is_positive() {
                continue;
            }
            if !seen.iter().any(|other| {
                let overlap = other.bounds.intersect(finding.bounds);
                overlap.is_positive()
                    && overlap.area() >= other.bounds.area().min(finding.bounds.area()) * 0.65
            }) {
                seen.push(finding);
            }
        }
        if start < seen.len() {
            report(seen[start..].to_vec());
        }
    };
    control.check()?;
    merge(detect(image)?);

    // Let the native model see each part at a larger scale. Overlap keeps
    // heads near a tile boundary intact in at least one of the passes.
    let axis = |length: u32| {
        if length < 960 {
            vec![(0, length)]
        } else {
            let tile = length * 5 / 8;
            vec![(0, tile), (length - tile, tile)]
        }
    };
    let xs = axis(image.width());
    let ys = axis(image.height());
    if xs.len() * ys.len() == 1 {
        return Ok(());
    }
    let mut error = None;
    for &(y, height) in &ys {
        for &(x, width) in &xs {
            control.check()?;
            let tile = image::imageops::crop_imm(image, x, y, width, height).to_image();
            match detect(&tile) {
                Ok(mut results) => {
                    let size = vec2(width as f32, height as f32);
                    let origin = vec2(x as f32, y as f32);
                    results.retain_mut(|finding| {
                        let min = finding.bounds.min.to_vec2() * size;
                        let max = finding.bounds.max.to_vec2() * size;
                        // These may be cut off by our artificial crop edges.
                        if (x != 0 && min.x <= 2.)
                            || (y != 0 && min.y <= 2.)
                            || (x + width != image.width() && max.x >= size.x - 2.)
                            || (y + height != image.height() && max.y >= size.y - 2.)
                        {
                            return false;
                        }
                        finding.bounds = Rect::from_min_max(
                            ((min + origin) / image_size).to_pos2(),
                            ((max + origin) / image_size).to_pos2(),
                        );
                        true
                    });
                    merge(results);
                }
                Err(detail) => {
                    control.check()?;
                    error.get_or_insert(detail);
                }
            }
        }
    }
    error.map_or(Ok(()), |detail| {
        Err(format!("Some areas could not be rescanned. {detail}"))
    })
}

fn recognize_native(pixels: RgbaImage, control: Control) -> Result<String, String> {
    let start = Instant::now();
    control.check()?;
    let pixels = prepare_cancellable(pixels, &control)?;
    log::info!(
        "OCR pixels prepared in {:?}; starting native recognition",
        start.elapsed()
    );
    control.check()?;
    #[cfg(target_os = "macos")]
    let text = macos::recognize_cancellable(&pixels, &control)?;
    #[cfg(target_os = "windows")]
    let text = windows::recognize_cancellable(&pixels, &control)?;
    control.check()?;
    Ok(text.trim().to_owned())
}

fn supervise<T: Send + 'static>(
    pixels: RgbaImage,
    canceled: Arc<AtomicBool>,
    timeout: Duration,
    busy: Arc<AtomicBool>,
    native: impl FnOnce(RgbaImage, Control) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let start = Instant::now();
    let control = Control {
        canceled,
        deadline: start + timeout,
    };
    control.check()?;
    busy.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| "Previous text recognition is still stopping. Please try again shortly; if it stays unavailable, quit and reopen Bediz.".to_string())?;
    let permit = NativePermit(busy);
    let worker_control = control.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("myimage-ocr-native".into())
        .spawn(move || {
            let result = native(pixels, worker_control);
            log::info!(
                "Native OCR finished after {:?}; successful: {}",
                start.elapsed(),
                result.is_ok()
            );
            drop(permit);
            let _ = tx.send(result);
        })
        .map_err(|error| format!("Could not start text recognition: {error}"))?;
    loop {
        match rx.recv_timeout(Duration::from_millis(25)) {
            Ok(result) => {
                control.check()?;
                return result;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("Text recognition stopped unexpectedly. Please try again.".into());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Err(error) = control.check() {
                    log::warn!("OCR ended after {:?}: {error}", start.elapsed());
                    return Err(error);
                }
            }
        }
    }
}

#[cfg(test)]
fn prepare(pixels: RgbaImage) -> Result<RgbaImage, String> {
    prepare_cancellable(
        pixels,
        &Control {
            canceled: Arc::new(AtomicBool::new(false)),
            deadline: Instant::now() + JOB_TIMEOUT,
        },
    )
}

fn prepare_cancellable(mut pixels: RgbaImage, control: &Control) -> Result<RgbaImage, String> {
    let (width, height) = pixels.dimensions();
    if width < 2 || height < 2 {
        return Err("Select a larger area containing text.".into());
    }
    crate::document::validate_dimensions(width, height)?;
    // Flatten transparency onto white so excluded lasso/magic-wand pixels never
    // leak through to recognition. Avoid premultiplied dark fringes when scaling.
    for row in pixels.rows_mut() {
        control.check()?;
        for pixel in row {
            if pixel[3] == 255 {
                continue;
            }
            let alpha = u32::from(pixel[3]);
            for channel in &mut pixel.0[..3] {
                *channel = ((u32::from(*channel) * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
            }
            pixel[3] = 255;
        }
    }
    // Both platform engines accept a bounded bitmap. Retain aspect ratio and
    // cap its longest side; no recognition job holds an unbounded native image.
    if width.max(height) > 4000 {
        let scale = 4000. / f64::from(width.max(height));
        pixels = image::imageops::resize(
            &pixels,
            (f64::from(width) * scale).round().max(1.) as u32,
            (f64::from(height) * scale).round().max(1.) as u32,
            image::imageops::FilterType::Lanczos3,
        );
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_face_passes_recover_missed_faces_without_duplicate_or_cut_off_boxes() {
        use crate::privacy_scan::Kind;
        use eframe::egui::{Rect, pos2};

        let face = |left, right| Finding {
            kind: Kind::Face,
            bounds: Rect::from_min_max(pos2(left, 0.2), pos2(right, 0.4)),
        };
        let control = Control {
            canceled: Arc::new(AtomicBool::new(false)),
            deadline: Instant::now() + JOB_TIMEOUT,
        };
        let mut reports = Vec::new();
        let mut pass = 0;
        scan_face_tiles(
            &RgbaImage::new(1600, 600),
            &control,
            |pixels| {
                pass += 1;
                let matches = match pass {
                    1 => {
                        assert_eq!(pixels.dimensions(), (1600, 600));
                        vec![face(0.2, 0.3)]
                    }
                    2 => {
                        assert_eq!(pixels.dimensions(), (1000, 600));
                        vec![face(0.32, 0.48), face(0.9, 1.)]
                    }
                    3 => vec![face(0.5, 0.7)],
                    _ => panic!("unexpected extra face pass"),
                };
                Ok(matches)
            },
            |matches| reports.push(matches),
        )
        .unwrap();
        assert_eq!(pass, 3);
        assert_eq!(reports.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1]);
        assert_eq!(reports[0][0].bounds, face(0.2, 0.3).bounds);
        assert_eq!(reports[1][0].bounds, face(0.6875, 0.8125).bounds);
    }
    #[test]
    fn transparent_mask_pixels_are_removed_before_recognition() {
        let mut pixels = RgbaImage::from_pixel(3, 2, image::Rgba([0, 0, 0, 0]));
        pixels.put_pixel(1, 0, image::Rgba([0, 0, 0, 128]));
        pixels.put_pixel(2, 0, image::Rgba([12, 34, 56, 255]));
        let prepared = prepare(pixels).unwrap();
        assert_eq!(prepared.get_pixel(0, 0).0, [255; 4]);
        assert_eq!(prepared.get_pixel(1, 0).0, [127, 127, 127, 255]);
        assert_eq!(prepared.get_pixel(2, 0).0, [12, 34, 56, 255]);
    }
    #[test]
    fn recognition_bounds_preserve_aspect_and_reject_empty_regions() {
        let pixels = prepare(RgbaImage::new(8000, 100)).unwrap();
        assert_eq!(pixels.dimensions(), (4000, 50));
        assert!(prepare(RgbaImage::new(1, 10)).is_err());
    }

    #[test]
    fn too_small_selection_returns_an_error_without_initializing_native_ocr() {
        assert!(
            recognize(RgbaImage::new(1, 10))
                .unwrap_err()
                .contains("larger area")
        );
    }

    #[test]
    fn timed_out_native_call_cannot_accumulate_more_workers() {
        let busy = Arc::new(AtomicBool::new(false));
        let (release, wait) = mpsc::channel();
        let result = supervise(
            RgbaImage::new(2, 2),
            Arc::new(AtomicBool::new(false)),
            Duration::from_millis(20),
            busy.clone(),
            move |_, _| {
                wait.recv().unwrap();
                Ok("Late result")
            },
        );
        assert_eq!(result.unwrap_err(), TIMED_OUT);
        assert!(busy.load(Ordering::Acquire));
        let second = supervise::<()>(
            RgbaImage::new(2, 2),
            Arc::new(AtomicBool::new(false)),
            Duration::from_secs(1),
            busy.clone(),
            |_, _| panic!("a second native worker must not start"),
        );
        assert!(second.unwrap_err().contains("still stopping"));
        release.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(1);
        while busy.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!busy.load(Ordering::Acquire));
        assert_eq!(
            supervise(
                RgbaImage::new(2, 2),
                Arc::new(AtomicBool::new(false)),
                Duration::from_secs(1),
                busy,
                |_, _| Ok("Fresh result"),
            )
            .unwrap(),
            "Fresh result"
        );
    }

    #[test]
    fn cancellation_returns_promptly_and_discards_late_results() {
        let canceled = Arc::new(AtomicBool::new(false));
        let cancel = canceled.clone();
        let busy = Arc::new(AtomicBool::new(false));
        let (release, wait) = mpsc::channel();
        let result = supervise(
            RgbaImage::new(2, 2),
            canceled.clone(),
            Duration::from_secs(1),
            busy.clone(),
            move |_, control| {
                cancel.store(true, Ordering::Release);
                wait.recv().unwrap();
                assert_eq!(control.check().unwrap_err(), CANCELED);
                Ok("Canceled text must never be delivered")
            },
        );
        assert_eq!(result.unwrap_err(), CANCELED);
        assert!(busy.load(Ordering::Acquire));
        release.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(1);
        while busy.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!busy.load(Ordering::Acquire));
        assert_eq!(
            supervise::<()>(
                RgbaImage::new(2, 2),
                canceled,
                Duration::from_secs(1),
                busy,
                |_, _| panic!("an already canceled request must not start"),
            )
            .unwrap_err(),
            CANCELED
        );
    }
}
