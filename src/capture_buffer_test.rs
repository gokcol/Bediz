//! Opt-in graphical regression in a debug Bediz process with isolated demo settings.
use super::{MyImageApp, egui, selection};
use std::{
    cell::RefCell,
    path::PathBuf,
    process::{self, Command},
    sync::OnceLock,
    time::{Duration, Instant},
};

const CAPTURES: usize = 5;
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
    Capturing { shown: Option<Instant> },
    Settling { next_measurement: Instant },
}

struct Check {
    phase: Phase,
    since: Instant,
    baseline: u64,
    completed: usize,
}

pub(super) fn advance(app: &mut MyImageApp, ctx: &egui::Context) {
    thread_local! {
        static CHECK: RefCell<Check> = RefCell::new(Check {
            phase: Phase::Starting,
            since: Instant::now(),
            baseline: 0,
            completed: 0,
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
                self.baseline = display_buffer_bytes()?;
                if self.baseline == 0 {
                    return Err("The editor did not present a Metal drawable".into());
                }
                println!(
                    "Baseline: {:.1} MiB in Metal display buffers",
                    self.baseline as f64 / MIB as f64
                );
                self.start_capture(app, ctx);
            }
            Phase::Capturing { shown } => {
                let ready = app.selection.as_ref().is_some_and(|session| {
                    session
                        .screens
                        .iter()
                        .all(|screen| screen.reveal_time.is_some())
                });
                if ready
                    && shown.get_or_insert_with(Instant::now).elapsed()
                        >= Duration::from_millis(500)
                {
                    let during = display_buffer_bytes()?;
                    if during <= self.baseline + MIB {
                        return Err(
                            "The capture overlay never presented full-size drawables".into()
                        );
                    }
                    let mut session = app.selection.take().unwrap();
                    session.close(ctx);
                    let screen = session.screens.remove(0);
                    let rect = selection::PixelRect {
                        x: screen.image.width() / 2,
                        y: screen.image.height() / 2,
                        width: 96,
                        height: 96,
                    };
                    app.accept_selection(ctx, screen, rect);
                    self.since = Instant::now();
                    self.phase = Phase::Settling {
                        next_measurement: self.since + Duration::from_millis(900),
                    };
                }
            }
            Phase::Settling { next_measurement }
                if app.settings.recent_files.len() > self.completed
                    && Instant::now() >= *next_measurement =>
            {
                let after = display_buffer_bytes()?;
                // Allow small auxiliary surfaces and vmmap's rounded display units.
                if after > self.baseline + MIB {
                    if elapsed < Duration::from_secs(5) {
                        *next_measurement = Instant::now() + Duration::from_millis(500);
                        return Ok(false);
                    }
                    return Err(format!(
                        "Capture {} left {:.1} MiB in Metal display buffers (baseline {:.1} MiB)",
                        self.completed + 1,
                        after as f64 / MIB as f64,
                        self.baseline as f64 / MIB as f64
                    ));
                }
                self.completed += 1;
                println!(
                    "Capture {}: {:.1} MiB after closing the overlay",
                    self.completed,
                    after as f64 / MIB as f64
                );
                if self.completed == CAPTURES {
                    return Ok(true);
                }
                self.start_capture(app, ctx);
            }
            _ => {}
        }
        Ok(false)
    }

    fn start_capture(&mut self, app: &mut MyImageApp, ctx: &egui::Context) {
        app.begin_capture(ctx);
        self.phase = Phase::Capturing { shown: None };
        self.since = Instant::now();
    }
}

fn display_buffer_bytes() -> Result<u64, String> {
    let output = Command::new("/usr/bin/vmmap")
        .args(["-wide", "-noCoalesce", &process::id().to_string()])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| {
            line.starts_with("IOSurface ") && line.contains("'CAMetalLayer Display Drawable'")
        })
        .map(|line| {
            let size = line
                .split_once('[')
                .and_then(|(_, columns)| columns.split_whitespace().next())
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
            Ok((number * scale as f64).round() as u64)
        })
        .sum()
}
