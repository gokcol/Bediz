//! A user-started, visible walkthrough recorder. No keyboard or text events
//! are collected. Mouse state is sampled only while the controls are on screen.
use super::*;
use crate::{album, capture_window, document::AnnotationKind};
use std::time::Instant;

#[derive(Default)]
pub(super) struct Steps {
    pub setup: bool,
    pub quit_when_done: bool,
    title: String,
    display: Option<u32>,
    session: Option<Session>,
    manual: bool,
    delay_ms: u64,
}
type StepFrame = (image::RgbaImage, Option<Vec2>, DateTime<Local>);

struct Session {
    display: DisplayInfo,
    manual: bool,
    delay_ms: u64,
    pending: Option<(Instant, Option<Vec2>)>,
    frames: u8,
    ready: Instant,
    down: bool,
    paused: bool,
    finishing: bool,
    writes: Option<mpsc::SyncSender<StepFrame>>,
    captured: Option<mpsc::Receiver<Result<StepFrame, String>>>,
    events: mpsc::Receiver<Result<PathBuf, String>>,
    count: u32,
    skipped: u32,
    path: Option<PathBuf>,
    error: Option<String>,
}
impl Steps {
    pub fn active(&self) -> bool {
        self.session.is_some()
    }
    pub fn stop(&mut self) {
        if let Some(s) = &mut self.session {
            s.pending = None;
            s.finishing = true;
        }
    }
    pub fn pause(&mut self) {
        if let Some(s) = &mut self.session {
            s.pending = None;
            s.paused = !s.paused;
        }
    }
}
fn marked(image: image::RgbaImage, position: Vec2, n: u32) -> Document {
    let size = Vec2::new(image.width() as f32, image.height() as f32);
    let diameter = (size.y * 0.05).clamp(32., 96.).min(size.min_elem());
    let click = position * size;
    // Offset the number so the control under the click remains readable.
    let direction = if position.x < 0.5 { 1. } else { -1. };
    let center = (click + Vec2::new(direction * (diameter + 10.), 0.)).clamp(
        Vec2::splat(diameter * 0.5),
        size - Vec2::splat(diameter * 0.5),
    );
    let rect = Rect::from_center_size(center.to_pos2(), Vec2::splat(diameter));
    let mut marker = crate::templates::annotation(
        AnnotationKind::Step,
        [rect.left(), rect.top(), diameter, diameter],
    );
    marker.color = [224, 57, 44, 245];
    marker.step_number = n;
    marker.layer.name = format!("Click {n}");
    let mut ring = crate::templates::annotation(
        AnnotationKind::Ellipse,
        [
            click.x - diameter * 0.5,
            click.y - diameter * 0.5,
            diameter,
            diameter,
        ],
    );
    ring.fill = false;
    ring.color = [255, 174, 34, 255];
    ring.stroke_width = 4.;
    ring.layer.name = "Click highlight".into();
    Document {
        image: Arc::new(image),
        annotations: vec![ring, marker],
        geometry: Default::default(),
    }
}

impl Session {
    fn start(display: DisplayInfo, folder: PathBuf, name: String) -> Self {
        // At most one screen waiting for encoding. Append each completed
        // step atomically so stopping or a later error preserves earlier work.
        let (writes, rx) = mpsc::sync_channel(1);
        let (tx, events) = mpsc::channel();
        std::thread::spawn(move || {
            let mut path = None;
            for (i, (pixels, point, at)) in rx.into_iter().enumerate() {
                let result = (|| {
                    let n = i as u32 + 1;
                    let doc = match point {
                        Some(point) => marked(pixels, point, n),
                        None => Document {
                            image: Arc::new(pixels),
                            annotations: vec![],
                            geometry: Default::default(),
                        },
                    };
                    if path.is_none() {
                        path = Some(album::create_step_recording(&folder, &name)?);
                    }
                    let dest = path.as_ref().unwrap();
                    album::append_capture(dest, &doc, at)?;
                    Ok(dest.clone())
                })();
                let failed = result.is_err();
                if tx.send(result).is_err() || failed {
                    break;
                }
            }
        });
        Self {
            display,
            manual: false,
            delay_ms: 0,
            pending: None,
            frames: 0,
            ready: Instant::now() + Duration::from_secs(3),
            down: true,
            paused: false,
            finishing: false,
            writes: Some(writes),
            captured: None,
            events,
            count: 0,
            skipped: 0,
            path: None,
            error: None,
        }
    }
    fn tick(&mut self) -> bool {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Ok(path) => {
                    self.count += 1;
                    self.path = Some(path);
                }
                Err(e) => {
                    self.error = Some(e);
                    self.finishing = true;
                }
            }
        }
        if let Some(rx) = &self.captured {
            match rx.try_recv() {
                Ok(Ok(frame)) => {
                    self.captured = None;
                    if let Some(tx) = &self.writes
                        && tx.try_send(frame).is_err()
                    {
                        self.skipped += 1;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                other => {
                    self.error = Some(if let Ok(Err(e)) = other {
                        e
                    } else {
                        "Screen capture was interrupted.".into()
                    });
                    self.captured = None;
                    self.finishing = true;
                }
            }
        }
        if self.finishing && self.captured.is_none() {
            self.writes = None;
            match self.events.try_recv() {
                Err(mpsc::TryRecvError::Disconnected) => return true,
                Ok(Ok(path)) => {
                    self.count += 1;
                    self.path = Some(path);
                }
                Ok(Err(e)) => self.error = Some(e),
                _ => {}
            }
        }
        false
    }
    fn schedule(&mut self, now: Instant, point: Option<Vec2>) {
        if self.paused || self.finishing || now < self.ready {
            return;
        }
        if self.pending.is_some() || self.captured.is_some() {
            self.skipped += 1;
            return;
        }
        self.pending = Some((now + Duration::from_millis(self.delay_ms), point));
    }
    fn due(&mut self, now: Instant, visible: bool) -> Option<Option<Vec2>> {
        if !visible || self.paused || self.finishing {
            self.pending = None;
        }
        if self.pending.is_some_and(|(deadline, _)| now >= deadline) {
            return self.pending.take().map(|(_, p)| p);
        }
        None
    }
    fn sample(&mut self, point: Option<Vec2>) {
        if self.captured.is_some() {
            self.skipped += 1;
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.captured = Some(rx);
        let display = self.display.clone();
        let at = Local::now();
        std::thread::spawn(move || {
            let result = capture::displays().and_then(|screens| {
                if !screens.iter().any(|d| {
                    d.id == display.id
                        && (d.x, d.y, d.width, d.height)
                            == (display.x, display.y, display.width, display.height)
                }) {
                    return Err(
                        "The selected display changed. Start a new walkthrough.".to_string()
                    );
                }
                capture::capture_display(display.id, false).map(|p| (p, point, at))
            });
            let _ = tx.send(result);
        });
    }
}

impl MyImageApp {
    pub(super) fn step_setup_ui(&mut self, ctx: &egui::Context) {
        if !self.steps.setup {
            return;
        }
        let mut open = true;
        let mut start = None;
        let response = Dialog::new("Step Recorder", "Create an editable walkthrough", Icon::List, 460.).modal_closable(ctx, egui::Id::new("step-setup"), &mut open, |ui| {
            ui.label("Album title");
            ui.add(egui::TextEdit::singleline(&mut self.steps.title).hint_text("Walkthrough").char_limit(100).desired_width(f32::INFINITY));
            let id = self.steps.display;
            if !self.displays.iter().any(|d| Some(d.id) == id) {
                self.steps.display = self.displays.iter().find(|d| d.is_primary).or(self.displays.first()).map(|d| d.id);
            }
            ui.label("Record clicks on");
            for (i, d) in self.displays.iter().enumerate() {
                ui.radio_value(&mut self.steps.display, Some(d.id), format!("{} · {} ({} × {})", i + 1, d.name, d.width, d.height));
            }
            if dialogs::secondary(ui, "Refresh displays", Icon::Refresh).clicked() {
                self.refresh_displays(ctx);
            }
            ui.separator();
            ui.horizontal_wrapped(|ui|{
                ui.selectable_value(&mut self.steps.manual,false,"On click");
                ui.selectable_value(&mut self.steps.manual,true,"Manual");
            });
            ui.label(if self.steps.manual {"After the countdown, use Add step to save a full screenshot without a click marker. Other clicks are ignored."}else{"Every primary click saves a full screenshot with an editable step number. You can also add an unmarked step. Rapid clicks may be skipped."});
            ui.horizontal_wrapped(|ui|{
                ui.label("Wait before each step");
                for (ms,label) in [(0,"None"),(350,"0.35 s"),(1000,"1 s"),(3000,"3 s")]{ui.selectable_value(&mut self.steps.delay_ms,ms,label);}
            });
            ui.weak("Recording starts in 3 seconds. Pause or Done cancels a waiting step.");
            ui.strong("Close sensitive windows and notifications first. Pause before entering private information.");
            ui.weak("Saved locally in Albums. Use Done to review, add captions, remove steps or export PDF. The capture hotkey pauses and resumes.");
            dialogs::actions(ui, |ui| {
                if dialogs::secondary(ui, "Cancel", Icon::Close).clicked() {
                    ui.close();
                }
                if let Some(d) = self.displays.iter().find(|d| Some(d.id) == self.steps.display)
                    && dialogs::primary(ui, "Start recording", Icon::Play).clicked()
                {
                    start = Some(d.clone());
                }
            });
        });
        self.steps.setup = open && !response.should_close();
        if self.steps.setup
            && let Some(display) = start
        {
            self.steps.setup = false;
            if !capture::screen_capture_permission()
                && !capture::request_screen_capture_permission()
            {
                self.error = Some("Allow Bediz to capture the screen, then try again.".into());
                return;
            }
            let name = if self.steps.title.trim().is_empty() {
                Local::now()
                    .format("Walkthrough %Y-%m-%d %H-%M")
                    .to_string()
            } else {
                std::mem::take(&mut self.steps.title)
            };
            self.finish_edit();
            self.hide_during_capture(ctx);
            let mut session =
                Session::start(display, self.settings.output_dir.join("Albums"), name);
            session.manual = self.steps.manual;
            session.delay_ms = self.steps.delay_ms;
            self.steps.session = Some(session);
            ctx.request_repaint();
        }
    }

    pub(super) fn step_ui(&mut self, ctx: &egui::Context) {
        let Some(s) = &mut self.steps.session else {
            return;
        };
        if s.tick() {
            let s = self.steps.session.take().unwrap();
            self.restore_window(ctx, false);
            self.status = format!("{} steps saved · {} skipped", s.count, s.skipped);
            if std::mem::take(&mut self.steps.quit_when_done) && s.error.is_none() {
                self.request_quit(ctx);
                return;
            }
            if let Some(path) = s.path {
                self.library.refresh();
                self.remember_recent(path.clone());
                self.begin_open_album(ctx, path);
            }
            if let Some(error) = s.error {
                self.error = Some(error);
            }
            return;
        }
        let d = &s.display;
        let scale = ctx.zoom_factor() * if cfg!(windows) { d.scale_factor } else { 1. };
        let screen = Rect::from_min_size(
            Pos2::new(d.x as f32, d.y as f32) / scale,
            Vec2::new(d.width as f32, d.height as f32) / scale,
        );
        let controls = Rect::from_center_size(
            screen.center_top() + Vec2::new(0., 72.),
            Vec2::new(595_f32.min(screen.width()), 56.),
        );
        let mut snapshot = false;
        let placing = s.frames < 4;
        let mut visible = false;
        let mut actual = controls;
        let seconds = s
            .ready
            .saturating_duration_since(Instant::now())
            .as_secs_f32()
            .ceil() as u32;
        capture_session::show_scroll_viewport(ctx, 0, controls, placing, false, |child| {
            if child.input(|i| i.viewport().close_requested()) {
                s.finishing = true;
            }
            if let Some(rect) = child.input(|i| i.viewport().inner_rect) {
                actual = rect;
                visible =
                    rect.is_positive() && !child.input(|i| i.viewport().minimized.unwrap_or(false));
            }

            egui::CentralPanel::default().show(child, |ui| {
                ui.horizontal_centered(|ui| {
                    let (label, tone) = if s.finishing {
                        ("Saving", Color32::GRAY)
                    } else if s.paused {
                        ("Paused", Color32::from_rgb(220, 148, 20))
                    } else if s.pending.is_some() {
                        ("Waiting", Color32::from_rgb(218, 142, 30))
                    } else if seconds > 0 {
                        ("Ready", Color32::GRAY)
                    } else {
                        ("REC", Color32::from_rgb(224, 58, 48))
                    };
                    ui.colored_label(tone, egui::RichText::new(label).strong());
                    if seconds > 0 {
                        ui.label(format!("{seconds}s"));
                    } else {
                        ui.label(format!("{} steps", s.count));
                    }
                    if s.skipped > 0 {
                        ui.small(format!("{} skipped", s.skipped));
                    }
                    if !s.finishing {
                        if appearance::action_button(
                            ui,
                            "Add step",
                            Icon::Create,
                            !s.paused
                                && seconds == 0
                                && s.pending.is_none()
                                && s.captured.is_none(),
                            s.manual,
                        )
                        .hover_hint("Save a full screen without a click marker")
                        .clicked()
                        {
                            snapshot = true;
                        }
                        if dialogs::secondary(
                            ui,
                            if s.paused { "Resume" } else { "Pause" },
                            if s.paused { Icon::Play } else { Icon::Pause },
                        )
                        .clicked()
                        {
                            s.paused = !s.paused;
                        }
                        if dialogs::primary(ui, "Done", Icon::Stop).clicked() {
                            s.finishing = true;
                        }
                    }
                });
            });
        });
        if placing {
            ctx.request_repaint();
        } else if s.frames == 4 {
            s.ready = Instant::now() + Duration::from_secs(3);
        } else if !visible {
            s.paused = true;
        }
        if s.frames == 4
            && let Err(e) = capture_window::exclude_scroll_controls()
        {
            s.error = Some(e);
            s.finishing = true;
        }
        s.frames = s.frames.saturating_add(1);
        if snapshot && visible && s.frames > 5 {
            s.schedule(Instant::now(), None);
        }
        if let Some(p) = s.due(Instant::now(), visible) {
            s.sample(p);
        }
        if s.manual || s.paused || s.finishing {
            s.down = true;
            ctx.request_repaint_after(Duration::from_millis(40));
            return;
        }
        let d = &s.display;
        let Some(down) = capture_window::primary_button_down() else {
            s.error = Some("Bediz could not read the primary button state.".into());
            s.finishing = true;
            ctx.request_repaint();
            return;
        };
        let pressed = down && !s.down;
        s.down = down;
        if pressed
            && visible
            && s.frames > 5
            && !placing
            && !s.paused
            && !s.finishing
            && seconds == 0
            && let Some(pointer) = capture_window::desktop_pointer()
            && !actual.expand(3.).contains(pointer / scale)
            && let Some(point) = capture_session::display_pointer_fraction(pointer, d)
        {
            s.schedule(Instant::now(), Some(point));
            if let Some(p) = s.due(Instant::now(), visible) {
                s.sample(p);
            }
        }
        ctx.request_repaint_after(Duration::from_millis(12));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_manual_steps_cancel_on_pause_and_save_without_click_layers() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::start(
            DisplayInfo {
                id: 1,
                name: "demo".into(),
                x: 0,
                y: 0,
                width: 80,
                height: 80,
                scale_factor: 1.,
                is_primary: true,
            },
            dir.path().into(),
            "Manual".into(),
        );
        let at = s.ready;
        s.delay_ms = 350;
        s.schedule(at, None);
        assert!(s.due(at, true).is_none());
        s.paused = true;
        assert!(s.due(at + Duration::from_secs(1), true).is_none());
        s.paused = false;
        s.schedule(at, Some(Vec2::ZERO));
        assert!(s.due(at, false).is_none());
        s.schedule(at, None);
        let step = s.due(at + Duration::from_millis(350), true).unwrap();
        assert!(step.is_none());
        s.writes
            .take()
            .unwrap()
            .send((image::RgbaImage::new(80, 80), step, Local::now()))
            .unwrap();
        let path = s
            .events
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        let mut a = album::Reader::open(&path).unwrap();
        assert!(
            a.document(a.album.entries[0].id)
                .unwrap()
                .annotations
                .is_empty()
        );
    }
    #[test]
    fn walkthrough_roundtrips_editable_click_layers_and_preserves_earlier_steps() {
        let dir = tempfile::tempdir().unwrap();
        let display = DisplayInfo {
            id: 1,
            name: "test".into(),
            x: -100,
            y: 0,
            width: 100,
            height: 80,
            scale_factor: 2.,
            is_primary: false,
        };
        let mut session = Session::start(display, dir.path().into(), "Demo".into());
        let at = Local::now() - chrono::Duration::days(1);
        for pos in [Vec2::splat(0.5), Vec2::ZERO] {
            session
                .writes
                .as_ref()
                .unwrap()
                .send((image::RgbaImage::new(200, 160), Some(pos), at))
                .unwrap();
        }
        session.finishing = true;
        let deadline = Instant::now() + Duration::from_secs(10);
        while !session.tick() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(session.count, 2, "{:?}", session.error);
        let path = session.path.unwrap();
        assert_eq!(album::step_recording_title(&path).as_deref(), Some("Demo"));
        let mut reader = album::Reader::open(&path).unwrap();
        for i in 0..2 {
            let entry = &reader.album.entries[i];
            assert_eq!(entry.title, format!("Step {}", i + 1));
            assert_eq!(entry.capture_date(), Some(at.date_naive()));
            assert_eq!(
                entry.capture_time(),
                Some(at.format("%H:%M:%S").to_string())
            );
            let id = entry.id;
            let doc = reader.document(id).unwrap();
            assert_eq!(doc.annotations[1].step_number, i as u32 + 1);
            assert_eq!(doc.annotations[0].kind, AnnotationKind::Ellipse);
        }
    }
}
