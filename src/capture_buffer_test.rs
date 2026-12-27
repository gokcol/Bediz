//! Opt-in graphical regression in a debug Bediz process with isolated demo settings.
use super::{DesktopEvent, MyImageApp, egui};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::PathBuf,
    process::{self, Command},
    sync::OnceLock,
    time::{Duration, Instant},
};

const MIB: u64 = 1024 * 1024;

pub(super) fn output_dir() -> Option<&'static PathBuf> {
    static DIRECTORY: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIRECTORY
        .get_or_init(|| {
            if !std::env::args_os().any(|arg| arg == "--demo") {
                return None;
            }
            std::env::var_os("BEDIZ_CAPTURE_TEST_DIR").map(PathBuf::from)
        })
        .as_ref()
}

enum Phase {
    Starting,
    Capturing,
    Settling {
        next_measurement: Instant,
        samples: usize,
    },
}

struct Check {
    phase: Phase,
    since: Instant,
    editor: Drawables,
    completed: usize,
    previous: Option<PathBuf>,
    captures: usize,
}

pub(super) fn advance(app: &mut MyImageApp, ctx: &egui::Context) {
    thread_local! {
        static CHECK: RefCell<Check> = RefCell::new(Check {
            phase: Phase::Starting,
            since: Instant::now(),
            editor: Drawables::default(),
            completed: 0,
            previous: None,
            captures: std::env::var("BEDIZ_CAPTURE_TEST_COUNT")
                .ok().and_then(|n| n.parse::<usize>().ok()).unwrap_or(5).clamp(1, 100),
        });
    }
    let result = CHECK.with_borrow_mut(|check| check.tick(app, ctx));
    match result {
        Ok(false) => ctx.request_repaint_after(Duration::from_millis(75)),
        Ok(true) => process::exit(0),
        Err(error) => {
            eprintln!("Capture buffer regression: {error}");
            process::exit(1);
        }
    }
}

impl Check {
    fn tick(&mut self, app: &mut MyImageApp, ctx: &egui::Context) -> Result<bool, String> {
        let elapsed = self.since.elapsed();
        if let Some(error) = &app.error {
            return Err(error.clone());
        }
        if elapsed > Duration::from_secs(10) {
            return Err(format!("Timed out on capture {}", self.completed + 1));
        }
        match &mut self.phase {
            Phase::Starting if elapsed >= Duration::from_secs(1) => {
                self.editor = display_buffers()?;
                if self.editor.full_size.is_empty() {
                    return Err("The editor did not present a Metal drawable".into());
                }
                println!("Editor at launch: {}", self.editor.summary());
                self.editor.check_settled(&self.editor)?;
                app.settings.capture_on_release = true;
                self.start_capture(app, ctx)?;
            }
            Phase::Capturing => {
                if let Some(session) = app.selection.as_ref()
                    && let Some(screen) = session.screens.first()
                    && let Some(shown) =
                        crate::capture_window::overlay_revealed_at(session.screens.len())
                    && shown.elapsed() >= Duration::from_millis(500)
                {
                    let latency = shown.duration_since(self.since);
                    println!(
                        "Capture {} command to native reveal: {} ms",
                        self.completed + 1,
                        latency.as_millis()
                    );
                    // Performance runs use an optimized debug bundle. Ordinary
                    // debug builds can spend much longer converting pixels.
                    if let Ok(limit) = std::env::var("BEDIZ_CAPTURE_MAX_MS") {
                        let limit = limit.parse::<u64>().map_err(|e| e.to_string())?;
                        if latency > Duration::from_millis(limit) {
                            return Err(format!("Overlay took {latency:?}, exceeding {limit} ms"));
                        }
                    }
                    let during = display_buffers()?;
                    println!(
                        "Capture {} visible: {}",
                        self.completed + 1,
                        during.summary()
                    );
                    during.check_capturing(&self.editor, session.screens.len())?;
                    DRAG.set(Some((screen.display.id, 0)));
                    crate::runtime::wake_root(ctx);
                    self.since = Instant::now();
                    self.phase = Phase::Settling {
                        next_measurement: self.since + Duration::from_millis(900),
                        samples: 0,
                    };
                }
            }
            Phase::Settling {
                next_measurement,
                samples,
                // Recents stops growing after 24 items. Long runs must wait
                // for the newly saved file at the front of the strip instead.
            } if !app.settings.recent_files.is_empty()
                && app.settings.recent_files.first() != self.previous.as_ref()
                && Instant::now() >= *next_measurement =>
            {
                let after = display_buffers()?;
                println!(
                    "Capture {} after return: {}",
                    self.completed + 1,
                    after.summary()
                );
                // Check consecutive frames. One good measurement just before
                // the editor fills its drawable pool can miss an extra surface.
                if let Err(error) = after.check_settled(&self.editor) {
                    if elapsed >= Duration::from_secs(5) {
                        return Err(error);
                    }
                    *samples = 0;
                } else {
                    *samples += 1;
                }
                if *samples < 2 {
                    *next_measurement = Instant::now() + Duration::from_millis(450);
                    return Ok(false);
                }
                self.completed += 1;
                if self.completed == self.captures {
                    return Ok(true);
                }
                self.start_capture(app, ctx)?;
            }
            _ => {}
        }
        Ok(false)
    }

    fn start_capture(&mut self, app: &mut MyImageApp, ctx: &egui::Context) -> Result<(), String> {
        self.previous = app.settings.recent_files.first().cloned();
        self.since = Instant::now();
        app.desktop_tx
            .send(DesktopEvent::Capture)
            .map_err(|e| e.to_string())?;
        crate::runtime::wake_root(ctx);
        self.phase = Phase::Capturing;
        Ok(())
    }
}

thread_local! {
    static DRAG: std::cell::Cell<Option<(u32, u8)>> = const { std::cell::Cell::new(None) };
}

// Feed the actual Region handler across multiple presentations, without
// moving the system cursor or sending events to any other window.
pub(super) fn drive_drag(ctx: &egui::Context, display: u32, events: &mut Vec<egui::Event>) {
    let Some((target, step)) = DRAG.get() else {
        return;
    };
    if display != target {
        return;
    }
    const END: u8 = 12;
    let pos =
        ctx.content_rect().center() + egui::vec2(140., 85.) * (step as f32 / END as f32 - 0.5);
    events.clear();
    events.push(egui::Event::PointerMoved(pos));
    if step == 0 || step == END {
        events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: step == 0,
            modifiers: egui::Modifiers::NONE,
        });
    }
    DRAG.set((step < END).then_some((target, step + 1)));
    crate::runtime::wake_root(ctx);
}

#[derive(Default)]
struct Drawables {
    resident: u64,
    full_size: BTreeMap<String, usize>,
}

impl Drawables {
    fn summary(&self) -> String {
        format!(
            "{:.1} MiB resident, buffers by size {:?}",
            self.resident as f64 / MIB as f64,
            self.full_size
        )
    }

    fn check_capturing(&self, editor: &Self, screens: usize) -> Result<(), String> {
        if self.resident <= editor.resident + MIB {
            return Err("The capture overlay never presented full-size drawables".into());
        }
        // If a display matches the editor, vmmap combines their counts.
        // Only attribute a buffer to the hidden editor when sizes are distinct.
        if self.full_size.len() == screens + 1
            && editor
                .full_size
                .keys()
                .any(|size| self.full_size.get(size).is_some_and(|n| *n > 3))
        {
            return Err(format!(
                "Hidden editor retained a fourth drawable. {}",
                self.summary()
            ));
        }
        Ok(())
    }

    fn check_settled(&self, editor: &Self) -> Result<(), String> {
        // A Retina editor at 1200 × 800 points uses 14.9 MiB per drawable.
        // Check the count at the actual display scale, even if a fourth
        // drawable was already resident at launch.
        if editor.full_size.len() != 1
            || self.full_size.len() != 1
            || self.resident > editor.resident + MIB
            || !self
                .full_size
                .iter()
                .all(|(size, count)| editor.full_size.contains_key(size) && *count <= 3)
        {
            return Err(format!(
                "Expected the editor baseline, at most three buffers and no overlay. Launch {}. Now {}",
                editor.summary(),
                self.summary()
            ));
        }
        Ok(())
    }
}

fn display_buffers() -> Result<Drawables, String> {
    let output = Command::new("/usr/bin/vmmap")
        .args(["-wide", "-noCoalesce", &process::id().to_string()])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    parse_drawables(&String::from_utf8_lossy(&output.stdout))
}

fn parse_drawables(text: &str) -> Result<Drawables, String> {
    let mut result = Drawables::default();
    for line in text.lines().filter(|line| {
        line.starts_with("IOSurface ") && line.contains("'CAMetalLayer Display Drawable'")
    }) {
        let size = line
            .split_once('[')
            // vmmap columns start with virtual, resident, dirty, swapped.
            .and_then(|(_, columns)| columns.split_whitespace().nth(1))
            .ok_or_else(|| format!("Missing drawable size: {line}"))?;
        let (number, unit) = size.split_at(size.len().saturating_sub(1));
        let scale = match unit {
            "K" => 1024,
            "M" => MIB,
            "G" => 1024 * MIB,
            _ => return Err(format!("Unknown drawable size: {size}")),
        };
        let number: f64 = number
            .parse()
            .map_err(|_| format!("Invalid drawable size: {size}"))?;
        let bytes = (number * scale as f64).round() as u64;
        if bytes == 0 {
            continue;
        }
        let dimensions = line
            .split_once("SurfaceID:")
            .and_then(|(_, fields)| fields.split_whitespace().nth(1))
            .ok_or_else(|| format!("Missing drawable dimensions: {line}"))?;
        result.resident += bytes;
        // Retiring a capture layer leaves a 1 × 1 placeholder.
        if dimensions != "1x1" {
            *result.full_size.entry(dimensions.to_owned()).or_default() += 1;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(dimensions: &str, resident: &str) -> String {
        format!(
            "IOSurface  x-y [ 14.9M {resident} 0K 0K] rw- SurfaceID: 0x123 {dimensions} (&BGA) 'CAMetalLayer Display Drawable'\n"
        )
    }

    #[test]
    fn tracks_resident_drawables_and_rejects_extra_editor_or_overlay_buffers() {
        let editor = row("2400x1600", "14.9M");
        let launch = parse_drawables(&editor.repeat(3)).unwrap();
        let settled =
            parse_drawables(&(editor.repeat(3) + &row("1x1", "16K") + &row("3024x1986", "0K")))
                .unwrap();
        assert!(settled.check_settled(&launch).is_ok());
        assert_eq!(
            settled.resident,
            3 * (14.9 * MIB as f64).round() as u64 + 16 * 1024
        );
        let extra = parse_drawables(&editor.repeat(4)).unwrap();
        assert!(extra.check_settled(&launch).is_err());
        assert!(extra.check_settled(&extra).is_err());
        let overlay = parse_drawables(&(editor.repeat(2) + &row("3024x1986", "23.3M"))).unwrap();
        assert!(overlay.check_settled(&launch).is_err());
        assert!(overlay.check_capturing(&launch, 1).is_ok());
        let hidden = parse_drawables(&(editor.repeat(4) + &row("3024x1986", "23.3M"))).unwrap();
        assert!(hidden.check_capturing(&launch, 1).is_err());
        let same_size = parse_drawables(&editor.repeat(5)).unwrap();
        assert!(same_size.check_capturing(&launch, 1).is_ok());
        let smaller_launch = parse_drawables(&editor.repeat(2)).unwrap();
        assert!(settled.check_settled(&smaller_launch).is_err());
        assert!(Drawables::default().check_settled(&launch).is_err());
    }
}
